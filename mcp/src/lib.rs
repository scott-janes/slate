//! slate-mcp: the `slate mcp` stdio server, a thin layer over slate-core.
//! Each tool loads what it needs from slate-core on every call, so edits to
//! the Spaces config are seen without restarting the server.

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::service::RequestContext;
use rmcp::{Json, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use std::sync::{Arc, Mutex};

use slate_core::sync::Locked;
use std::time::Duration;

use slate_core::clock::Clock;
use slate_core::embedding;
use slate_core::grill_wait::WaitUntil;
use slate_core::history::{AutoCommit, By as Who};
use slate_core::links::{Link, RandomUids};
use slate_core::page_cards::{Column, PageEdit};
use slate_core::pages::{Author, PagePath, Written};
use slate_core::plans::NewRound;
use slate_core::presence::SessionPresence;
use slate_core::search::SearchIndex;
use slate_core::semantic::SemanticIndex;
use slate_core::spaces::{McpAccess, Space, Spaces, SpacesConfig};
use slate_core::start_run::{ARRIVES_WITHIN, StartRun};
use slate_core::templates::{NewPage, TemplateSource};

mod agent_name;
mod given;
mod listing;
mod making;
mod schema;
mod sync;
mod types;

pub use making::*;
pub use types::*;

/// Runs the MCP server on stdin/stdout until the client disconnects.
pub async fn serve_stdio(
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
) -> Result<(), Box<dyn std::error::Error>> {
    let server = SlateServer::new(config, clock);
    let history = server.history.clone();
    let syncing = sync::Syncing::start(server.config.clone());
    // Commits this session's writes once their quiet period has passed.
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ticker = {
        let history = history.clone();
        let stop = stop.clone();
        let soon = syncing.asker();
        std::thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if report(history.locked().due(slate_core::history::now())) {
                    soon.ask();
                }
            }
        })
    };
    let service = server.serve(rmcp::transport::stdio()).await?;
    let waited = service.waiting().await;
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = ticker.join();
    // The client is gone: commit what is still waiting.
    report(history.locked().flush());
    syncing.finish();
    waited?;
    Ok(())
}

/// Auto-commit failures go to stderr (the client's log); a Space that isn't
/// a git repository is no failure. Whether anything was committed.
fn report(flushed: Vec<slate_core::history::Flushed>) -> bool {
    let mut committed = false;
    for f in flushed {
        match f.result {
            Ok(made) => committed |= made.is_some(),
            Err(slate_core::history::HistoryError::NotARepo(_)) => {}
            Err(e) => eprintln!("slate mcp: can't commit in `{}`: {e}", f.space),
        }
    }
    committed
}

#[derive(Debug, Clone)]
pub struct SlateServer {
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
    /// This server's session: one `slate mcp` process per client. The id
    /// is `SLATE_AGENT_SESSION` when slate started the agent (so presence
    /// matches the plan's session), else a fresh one.
    session_id: String,
    /// The agent slate started (`SLATE_AGENT`: `claude`, `opencode`), which
    /// names this session over whatever the client calls itself.
    started_agent: Option<String>,
    /// The Pages this session wrote, published for the app (`presence`).
    presence: Arc<Mutex<Option<SessionPresence>>>,
    /// This session's writes waiting to be committed as Claude's.
    history: Arc<Mutex<AutoCommit>>,
    /// The text of each Page this session read or wrote: what `write` may
    /// replace.
    given: Arc<Mutex<given::Given>>,
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl SlateServer {
    pub fn new(config: SpacesConfig, clock: Arc<dyn Clock>) -> Self {
        let session_id = std::env::var("SLATE_AGENT_SESSION")
            .ok()
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(slate_core::agents::new_session_id);
        Self {
            config,
            clock,
            session_id,
            started_agent: std::env::var("SLATE_AGENT").ok(),
            presence: Arc::new(Mutex::new(None)),
            history: Arc::new(Mutex::new(AutoCommit::default())),
            given: Arc::default(),
            tool_router: schema::standard_formats(Self::tool_router()),
        }
    }

    #[tool(
        description = "List the configured slate Spaces (name, folder path, which is the default, and whether MCP may write there: `mcp` is `read-write` or `read-only`). Other tools take an optional `space` name and use the default when it is left out."
    )]
    async fn spaces(&self) -> Result<Json<SpacesList>, String> {
        let spaces = self.config.load().map_err(|e| e.to_string())?;
        Ok(Json(SpacesList {
            default: spaces.default_space().name().to_string(),
            spaces: spaces
                .list()
                .iter()
                .map(|s| SpaceInfo {
                    name: s.name().to_string(),
                    path: s.path().display().to_string(),
                    default: s.is_default(),
                    mcp: s.mcp_access().into(),
                })
                .collect(),
        }))
    }

    #[tool(
        description = "Read a Page (a markdown file) by its Space-relative path, e.g. `plans/v1/plan.md`. Returns the Page's whole text; when the Page shows images (`![](assets/…)`), a second part lists them with their absolute paths, so you can open them. `<!-- claude: … -->` comments in a Page are instructions for you."
    )]
    async fn read(&self, Parameters(args): Parameters<ReadArgs>) -> Result<CallToolResult, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        let page = space.read(path.as_str()).map_err(|e| e.to_string())?;
        self.given.locked().read(space, &page);
        let images = space.page_images(page.path()).map_err(|e| e.to_string())?;
        let mut content = vec![ContentBlock::text(page.text())];
        if !images.is_empty() {
            let list: Vec<String> = images
                .iter()
                .map(|i| format!("- {}: {}", i.path, i.file.display()))
                .collect();
            content.push(ContentBlock::text(format!(
                "Images in this Page (open them to see them):\n{}",
                list.join("\n")
            )));
        }
        Ok(CallToolResult::success(content))
    }

    #[tool(
        description = "Write a whole Page by Space-relative path (`.md`), creating it and its folders if needed. Replaces any existing text; for a small change use `edit`. `read` an existing Page first: if it changed since, or you never read it, nothing is written and the error says what changed."
    )]
    async fn write(
        &self,
        Parameters(args): Parameters<WriteArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<WriteResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        self.writable(space)?;
        let by = self.agent(&context);
        let written = self.given.locked().write(space, &path, &args.text, by)?;
        self.seen(&context, &written);
        Ok(Json(written.into()))
    }

    #[tool(
        description = "Edit a Page by replacing `old` with `new`. `old` must appear in the Page exactly once, matching exactly (whitespace included); include surrounding lines to make it unique."
    )]
    async fn edit(
        &self,
        Parameters(args): Parameters<EditArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<WriteResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        self.writable(space)?;
        let written = space
            .edit(path.as_str(), &args.old, &args.new, self.agent(&context))
            .map_err(|e| e.to_string())?;
        self.seen(&context, &written);
        Ok(Json(written.into()))
    }

    #[tool(
        description = "List tasks (task lines with a status: `* [ ] … [status: in-progress]`) in one Space, or every Space when `space` is left out. Filter by status, project, agent, kind, priority, done (`open`, `this-week`, `last-week`, `done`) and personal (true: the user's own todos, i.e. every task on the Space's `todo.md` plus tasks with status `todo`; false: agent tasks). A grill round is one task (kind `grill`) with open/total question counts; answer it with `answer_grill`. Tasks with a priority come first. The Board's cards (one per Page) are `cards`."
    )]
    async fn tasks(
        &self,
        Parameters(args): Parameters<TasksArgs>,
    ) -> Result<Json<TasksResult>, String> {
        Ok(Json(TasksResult {
            tasks: self.list_tasks(args)?,
        }))
    }

    #[tool(
        description = "Change one task by its `id` from `tasks`: set `status` (awaiting-you, in-progress, blocked, todo), `priority` (1-3), or `done` (true ticks it with today's Done date, false unticks it). Only the task's line changes. Fails if the line changed since `tasks` read it: list the tasks again. A grill round's task changes through `answer_grill`."
    )]
    async fn set_task(
        &self,
        Parameters(args): Parameters<SetTaskArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<SetTaskResult>, String> {
        let (written, task) = self.edit_task(args, &context)?;
        Ok(Json(SetTaskResult { written, task }))
    }

    #[tool(
        description = "List cards: the app's agent Board, by the Board rule: plans, specs, tickets, grill rounds and any Page with a frontmatter `status:`, in one Space or every Space when `space` is left out. A ticket in To do or Done is counted on its plan's card (`tickets`: open/total and each) instead of listed, unless `rolled_up: true`; a card in Done is listed while its `done:` is this week (since Monday). Each has its Board column from its frontmatter `status:` (`awaiting-you`, `todo`, `doing`, `blocked`, `done`; an older Page's `state:` is still read), its `stage` (a plan's or spec's lifecycle: draft, grilling, grilled, specced; ready), title (a grill round's `Grill: <plan> #n`), kind, project, plan, priority, Done date, progress (open/total task lines; a grill round's questions) and, in Awaiting you, its `action` (`Answer 3 questions`, `Approve spec`, `Review TICK-011`). Filter by `status` (the column), project and kind. Move one with `set_page`. Tasks (task lines with a status) are `tasks`."
    )]
    async fn cards(
        &self,
        Parameters(args): Parameters<CardsArgs>,
    ) -> Result<Json<CardsResult>, String> {
        Ok(Json(CardsResult {
            cards: self.list_cards(args)?,
        }))
    }

    #[tool(
        description = "Move a card (see `cards`) to a Board column, set its priority, or tick it Done, in its frontmatter `status:` (the column word, the same for every type: awaiting-you, todo, doing, blocked, done). An older Page's `state:` line is rewritten to `status:`/`stage:` first; `state:` is never written. Done adds today's `done:`; leaving Done removes it. Any change of column sets `since:` (today). With `status: blocked`, `reason` writes why as `blocked_reason:`; leaving Blocked removes it. Only those frontmatter lines change. A grill round is refused: it moves to Done when its questions are answered (`answer_grill`)."
    )]
    async fn set_page(
        &self,
        Parameters(args): Parameters<SetPageArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<SetPageResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        self.writable(space)?;
        let column = args
            .status
            .as_deref()
            .map(str::parse::<Column>)
            .transpose()
            .map_err(|e| e.to_string())?;
        let edit = PageEdit {
            column,
            priority: args.priority,
            done: args.done,
            reason: args.reason,
        };
        let edited = space
            .set_page(
                path.as_str(),
                &edit,
                self.agent(&context),
                self.clock.today(),
            )
            .map_err(|e| e.to_string())?;
        self.seen(&context, &edited.written);
        Ok(Json(SetPageResult {
            written: edited.written.into(),
            card: edited.card.into(),
        }))
    }

    #[tool(
        description = "Answer a question in a grill round Page. Leave out `answer` to accept the question's suggestion (ticks it); give `answer` to write it on the question's `answer:` line and tick it. When every question is ticked the round becomes `answered`."
    )]
    async fn answer_grill(
        &self,
        Parameters(args): Parameters<AnswerGrillArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<AnswerGrillResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        self.writable(space)?;
        let written = space
            .answer_grill(
                path.as_str(),
                &args.question,
                args.answer.as_deref(),
                self.agent(&context),
                self.clock.today(),
            )
            .map_err(|e| e.to_string())?;
        self.seen(&context, &written);
        let page = space.read(written.path()).map_err(|e| e.to_string())?;
        let round = slate_core::grill::parse_round(page.text())
            .ok_or_else(|| format!("`{}` is no longer a grill round", written.path()))?;
        Ok(Json(AnswerGrillResult {
            written: written.into(),
            round: RoundInfo {
                status: round.status.clone(),
                open: round.open(),
                total: round.questions.len(),
            },
        }))
    }

    #[tool(
        description = "Find a Page from a path, Page UID or `slate://` link: its Space, path, name, UID and link. With `copy_link: true` (like the app's Copy link) the Page gets a `uid:` if it has none, and `link` is the stable `slate://<space>/page/<uid>`, which survives renames; use it to link Pages from elsewhere."
    )]
    async fn resolve(
        &self,
        Parameters(args): Parameters<ResolveArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<ResolveResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        let page = match space.read(path.as_str()) {
            Ok(page) => Some(page),
            Err(slate_core::pages::PageError::NotFound { .. }) if !args.copy_link => None,
            Err(e) => return Err(e.to_string()),
        };
        let mut uid = page.as_ref().and_then(|p| p.uid());
        let mut written = None;
        if args.copy_link && uid.is_none() {
            self.writable(space)?;
            let ensured = space
                .ensure_uid(path.as_str(), &mut RandomUids, self.agent(&context))
                .map_err(|e| e.to_string())?;
            written = ensured.written;
            if let Some(w) = &written {
                self.seen(&context, w);
            }
            uid = Some(ensured.uid);
        }
        let link = match &uid {
            Some(uid) => Link::page(space.name(), uid),
            None => Link::open(space.name(), path.as_str()),
        };
        Ok(Json(ResolveResult {
            space: space.name().to_string(),
            path: path.as_str().to_string(),
            name: path.name().to_string(),
            uid,
            link: link.to_string(),
            exists: page.is_some(),
            uid_added: written.is_some(),
            by: written.map(|w| WriteResult::from(w).by),
        }))
    }

    #[tool(
        description = "Search one Space's Pages. `mode: text` (the default) is full-text: every word must match, in any case; `\"a phrase\"`, `-word` to leave Pages out, `title:`/`path:` to look only there, `fm:` to search the frontmatter (plain words never match it). `mode: semantic` finds Pages by meaning (a local embedding model, per paragraph; off until the user turns it on in slate's Settings, an error says so). Returns the best Pages first, each with its title and the line that best shows the match (number and text), and how many matched in all. Kept current as files change; read a hit with `read`."
    )]
    async fn search(
        &self,
        Parameters(args): Parameters<SearchArgs>,
    ) -> Result<Json<SearchInfo>, String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?.clone();
        let config = self.config.clone();
        let limit = args.limit.unwrap_or(20).clamp(1, 100);
        let query = args.query;
        let semantic = args.mode == Some(SearchMode::Semantic);
        let results = tokio::task::spawn_blocking(move || {
            let results = if semantic {
                let settings = config.load_settings().map_err(|e| e.to_string())?;
                let embedder =
                    embedding::embedder(&config, &settings.semantic, embedding::fake_from_env())
                        .map_err(|e| e.to_string())?;
                SemanticIndex::open(&config, &space, embedder)
                    .and_then(|index| index.search(&query, limit))
                    .map_err(|e| e.to_string())?
            } else {
                SearchIndex::open(&config, &space)
                    .and_then(|index| index.search(&query, limit))
                    .map_err(|e| e.to_string())?
            };
            Ok::<_, String>((space.name().to_string(), results))
        })
        .await
        .map_err(|e| e.to_string())??;
        let (space, results) = results;
        Ok(Json(SearchInfo {
            space,
            total: results.total,
            hits: results
                .hits
                .into_iter()
                .map(|h| SearchHitInfo {
                    path: h.path,
                    title: h.title,
                    line: h.line,
                    snippet: h.snippet,
                })
                .collect(),
        }))
    }

    #[tool(
        description = "List the templates a Space offers: the built-ins (Plan, Grill round, Spec, Ticket, Review, Retro, Handoff, ADR) and the Space's own Pages in `templates/` with `type: template`, which override a built-in of the same name. Create a Page from one with `create_from_template`."
    )]
    async fn templates(
        &self,
        Parameters(args): Parameters<TemplatesArgs>,
    ) -> Result<Json<TemplatesResult>, String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?;
        let templates = space.templates().map_err(|e| e.to_string())?;
        Ok(Json(TemplatesResult {
            templates: templates
                .iter()
                .map(|t| TemplateInfo {
                    name: t.name().to_string(),
                    source: match t.source() {
                        TemplateSource::BuiltIn => "built-in",
                        TemplateSource::Space => "space",
                    }
                    .to_string(),
                    path: t.path().map(str::to_string),
                    page_type: t.page_type().map(str::to_string),
                })
                .collect(),
        }))
    }

    #[tool(
        description = "Create a Page from a template (see `templates`), filling `{{title}}`, `{{date}}` (today), `{{project}}` and any `values` (other `{{placeholders}}`; unfilled ones stay as written). Goes to the Space's Inbox unless `path` gives a `.md` path or a folder. Never replaces an existing Page."
    )]
    async fn create_from_template(
        &self,
        Parameters(args): Parameters<CreateFromTemplateArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<WriteResult>, String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?;
        self.writable(space)?;
        let new = NewPage {
            template: args.template,
            title: args.title,
            project: args.project,
            values: args.values,
            path: args.path,
        };
        let written = space
            .create_from_template(&new, self.clock.today(), self.agent(&context))
            .map_err(|e| e.to_string())?;
        self.seen(&context, &written);
        Ok(Json(written.into()))
    }

    #[tool(
        description = "Make a plan's tickets, all in one call. Give only what each says; slate numbers them and writes paths, frontmatter, links, branch names and checkboxes, lists them under `## Tickets` on the spec (or the plan), and moves the spec to Done and the plan to `specced`. Put blockers first. Everything is checked before anything is written."
    )]
    async fn create_tickets(
        &self,
        Parameters(args): Parameters<CreateTicketsArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<CreateTicketsResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, plan) = locate_about(&spaces, &args.plan, args.space.as_deref())?;
        self.writable(space)?;
        let tickets: Vec<_> = args.tickets.into_iter().map(Into::into).collect();
        let made = space
            .create_tickets(
                &plan,
                args.spec.as_deref(),
                &tickets,
                self.agent(&context),
                self.clock.today(),
            )
            .map_err(|e| e.to_string())?;
        for written in &made.written {
            self.seen(&context, written);
        }
        Ok(Json(made.into()))
    }

    #[tool(
        description = "Ask the user questions in slate: makes the next grill round from them. Give only the questions; slate numbers the round and writes its path, frontmatter and the lines the answers go on. Then call `wait_for_answers` with the `path` it returns."
    )]
    async fn create_grill_round(
        &self,
        Parameters(args): Parameters<CreateGrillRoundArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<CreateGrillRoundResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, about) = locate_about(&spaces, &args.about, args.space.as_deref())?;
        self.writable(space)?;
        let round = NewRound {
            about,
            ..args.into()
        };
        let made = space
            .create_grill_round(&round, self.agent(&context))
            .map_err(|e| e.to_string())?;
        self.seen(&context, &made.written);
        Ok(Json(CreateGrillRoundResult {
            path: made.written.path().to_string(),
            round: made.round,
        }))
    }

    #[tool(
        description = "Wait for the user to answer a grill round in slate, instead of asking them to say `next`. Blocks until every question of the round at `path` is answered (or, with `until: any`, any question is), or a question asks for a rephrase (a `rephrase:` line), then returns the outcome (`answered`, `rephrase`, `changed`), the open/total counts, every answer (an accepted suggestion as its text, `accepted: true`), the questions answered meanwhile, and those asking for a rephrase. Returns at once if that is already so. Gives up after `timeout_seconds` (default 240, at most 1800) with outcome `timeout`: just call it again. Nothing is spent while it waits."
    )]
    async fn wait_for_answers(
        &self,
        Parameters(args): Parameters<WaitArgs>,
    ) -> Result<Json<WaitInfo>, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        let space = space.clone();
        let timeout = Duration::from_secs(args.timeout_seconds.unwrap_or(240).clamp(1, 1800));
        let until = match args.until {
            Some(UntilArg::Any) => WaitUntil::Any,
            _ => WaitUntil::All,
        };
        let path = path.as_str().to_string();
        let result = tokio::task::spawn_blocking(move || {
            space.wait_for_answers(
                &path,
                until,
                timeout,
                slate_core::watcher::DEBOUNCE,
                Arc::new(slate_core::watcher::RealTiming::default()),
            )
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
        Ok(Json(result.into()))
    }

    #[tool(
        description = "Start a step (a sw skill) that slate sent to this computer: call it first, with exactly what the prompt gives. Waits up to 60 seconds until this computer's copy of the notes has the newest ticket, checks that the ticket is still claimed for this run, and returns the Space (`space`, `folder`), the Page (`path`), the skill file to read (`skill`), the argument to follow it with (`argument`), the project's slug, its repo folder here, base branch and flow (use these, don't look them up again). Changes nothing. On an error, change nothing either: reply with the error and stop."
    )]
    async fn start_run(
        &self,
        Parameters(args): Parameters<StartRunArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<StartRunInfo>, String> {
        let run = StartRun {
            page: args.page,
            step: args.step,
            commit: args.commit,
            claim: args.claim,
        };
        let config = self.config.clone();
        let started = tokio::task::spawn_blocking(move || {
            run.start(&config, ARRIVES_WITHIN, || context.ct.is_cancelled())
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
        Ok(Json(started.into()))
    }

    /// The connected agent's name: the one slate started, else the client's
    /// name from `initialize` or, on the stateless protocol (no
    /// `initialize`), from this request's `_meta`.
    fn agent_name(&self, context: &RequestContext<RoleServer>) -> String {
        let client = context.client_info().map(|info| info.name);
        agent_name::agent_name(self.started_agent.as_deref(), client.as_deref())
    }

    fn agent(&self, context: &RequestContext<RoleServer>) -> Author {
        Author::Agent(self.agent_name(context))
    }

    /// Notes a write by the connected client: its text, as known to the
    /// agent (`given`), and the Page in this session's presence,
    /// published for the app. Presence is best effort: a failure
    /// to publish never fails the write.
    fn seen(&self, context: &RequestContext<RoleServer>, written: &Written) {
        self.given.locked().wrote(written);
        let client = self.agent_name(context);
        let mut presence = self.presence.locked();
        let session =
            presence.get_or_insert_with(|| SessionPresence::new(&self.session_id, &client));
        session.client = client;
        session.wrote(
            written.space(),
            written.path(),
            slate_core::presence::now_seconds(),
        );
        let _ = session.publish(&self.config.presence_dir());
        drop(presence);
        self.to_commit(written);
    }

    /// Notes a write to be committed as Claude's (`slate (claude): …`) once
    /// its quiet period has passed, unless auto-commit is off for its Space.
    fn to_commit(&self, written: &Written) {
        let history = self.config.load_settings().unwrap_or_default().history;
        if !history.auto_commit(written.space()) {
            return;
        }
        let Ok(spaces) = self.config.load() else {
            return;
        };
        let Ok(space) = spaces.get(Some(written.space())) else {
            return;
        };
        let mut waiting = self.history.locked();
        waiting.set_quiet(history.quiet());
        waiting.note(
            space,
            written.path(),
            Who::Claude,
            slate_core::history::now(),
        );
    }

    fn load_spaces(&self) -> Result<Spaces, String> {
        self.config.load().map_err(|e| e.to_string())
    }

    /// Refuses a write in a Space whose Spaces config says `mcp = "read-only"`.
    fn writable(&self, space: &Space) -> Result<(), String> {
        match space.mcp_access() {
            McpAccess::ReadWrite => Ok(()),
            McpAccess::ReadOnly => Err(format!(
                "Space `{}` is read-only for MCP (`mcp = \"read-only\"` in the Spaces config {}); \
                 reading works, but to write here set `mcp = \"read-write\"` for it",
                space.name(),
                self.config.file().display()
            )),
        }
    }
}

fn space<'a>(spaces: &'a Spaces, name: Option<&str>) -> Result<&'a Space, String> {
    spaces.get(name).map_err(|e| e.to_string())
}

/// The Space and path a Page address (path, UID or link) names.
fn locate<'a>(
    spaces: &'a Spaces,
    address: &str,
    space: Option<&str>,
) -> Result<(&'a Space, PagePath), String> {
    spaces.locate(address, space).map_err(|e| e.to_string())
}

/// The Space a plan or Page is in and its address there: a link names its
/// own Space; anything else (a plan's folder name too) is left to the core.
fn locate_about<'a>(
    spaces: &'a Spaces,
    address: &str,
    name: Option<&str>,
) -> Result<(&'a Space, String), String> {
    if address.starts_with("slate://") {
        let (space, path) = locate(spaces, address, name)?;
        return Ok((space, path.as_str().to_string()));
    }
    Ok((space(spaces, name)?, address.to_string()))
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for SlateServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("slate", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "slate: read and edit the user's markdown Spaces. Start with `spaces` to see which Spaces exist. Pages are addressed by Space-relative path (`plans/v1/plan.md`, or `plans/v1/plan`), Page UID or `slate://` link: `read` one, `edit` it to change part of it, `write` to create or replace it, `resolve` to find it and get its link (`copy_link` for one that survives renames); `search` finds Pages by the words in them (or, with `mode: semantic` when the user has turned it on, by meaning). `templates` lists templates and `create_from_template` makes a Page from one. Make a plan's tickets with `create_tickets` and a grill round with `create_grill_round`, not `write`: you give what they say, slate does the rest. `tasks` lists tasks (task lines with a status) across Spaces (`personal: true` for the user's own todos: the Space's `todo.md`); `set_task` changes one task's status, priority or done; `answer_grill` answers a grill round's question, and `wait_for_answers` waits (instead of asking the user to say `next`) until the user has answered a round in slate. `cards` lists the app's agent Board (one card per plan, spec, ticket, grill round or Page with a `status:`, its column from the frontmatter) and `set_page` moves one (its `status:`), sets its priority or ticks it Done. `start_run` starts a step slate sent to this computer. A Space set read-only for MCP refuses every write.",
            )
    }
}
