//! slate-mcp: the `slate mcp` stdio server, a thin layer over slate-core.
//! Each tool loads what it needs from slate-core on every call, so edits to
//! the Spaces config are seen without restarting the server.

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{Json, Peer, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slate_core::cards::{CardEdit, CardFilter, CardStatus};
use slate_core::clock::Clock;
use slate_core::grill_wait::WaitUntil;
use slate_core::history::{AutoCommit, By as Who};
use slate_core::links::{Link, RandomUids};
use slate_core::minilm;
use slate_core::page_cards::{Column, PageEdit};
use slate_core::pages::{Author, PagePath, Written};
use slate_core::presence::SessionPresence;
use slate_core::search::SearchIndex;
use slate_core::semantic::SemanticIndex;
use slate_core::spaces::{McpAccess, Space, Spaces, SpacesConfig};
use slate_core::templates::{NewPage, TemplateSource};

mod types;

pub use types::*;

/// Locks `m`, recovering it if a thread panicked while holding it, so one
/// failed tool call doesn't stop every later write being noted.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Runs the MCP server on stdin/stdout until the client disconnects.
pub async fn serve_stdio(
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
) -> Result<(), Box<dyn std::error::Error>> {
    let server = SlateServer::new(config, clock);
    let history = server.history.clone();
    // Commits this session's writes once their quiet period has passed.
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ticker = {
        let history = history.clone();
        let stop = stop.clone();
        std::thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(500));
                report(lock(&history).due(slate_core::history::now()));
            }
        })
    };
    let service = server.serve(rmcp::transport::stdio()).await?;
    let waited = service.waiting().await;
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = ticker.join();
    // The client is gone: commit what is still waiting.
    report(lock(&history).flush());
    waited?;
    Ok(())
}

/// Auto-commit failures go to stderr (the client's log); a Space that isn't
/// a git repository is no failure.
fn report(flushed: Vec<slate_core::history::Flushed>) {
    for f in flushed {
        match f.result {
            Err(slate_core::history::HistoryError::NotARepo(_)) | Ok(_) => {}
            Err(e) => eprintln!("slate mcp: can't commit in `{}`: {e}", f.space),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SlateServer {
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
    /// This server's session: one `slate mcp` process per client. The id
    /// is `SLATE_AGENT_SESSION` when slate started the agent (so presence
    /// matches the plan's session), else a fresh one.
    session_id: String,
    /// The Pages this session wrote, published for the app (`presence`).
    presence: Arc<Mutex<Option<SessionPresence>>>,
    /// This session's writes waiting to be committed as Claude's.
    history: Arc<Mutex<AutoCommit>>,
    tool_router: ToolRouter<Self>,
}

/// The connected agent, named by the client's `initialize` info.
fn agent(peer: &Peer<RoleServer>) -> Author {
    let name = peer
        .peer_info()
        .map(|info| info.client_info.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "unknown-agent".to_string());
    Author::Agent(name)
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
            presence: Arc::new(Mutex::new(None)),
            history: Arc::new(Mutex::new(AutoCommit::default())),
            tool_router: Self::tool_router(),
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
        description = "Write a whole Page by Space-relative path (`.md`), creating it and its folders if needed. Replaces any existing text; for a small change use `edit`."
    )]
    async fn write(
        &self,
        Parameters(args): Parameters<WriteArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<Json<WriteResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        self.writable(space)?;
        let written = space
            .write(path.as_str(), &args.text, agent(&peer))
            .map_err(|e| e.to_string())?;
        self.seen(&peer, &written);
        Ok(Json(written.into()))
    }

    #[tool(
        description = "Edit a Page by replacing `old` with `new`. `old` must appear in the Page exactly once, matching exactly (whitespace included); include surrounding lines to make it unique."
    )]
    async fn edit(
        &self,
        Parameters(args): Parameters<EditArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<Json<WriteResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        self.writable(space)?;
        let written = space
            .edit(path.as_str(), &args.old, &args.new, agent(&peer))
            .map_err(|e| e.to_string())?;
        self.seen(&peer, &written);
        Ok(Json(written.into()))
    }

    #[tool(
        description = "List Cards (task lines with a status) in one Space, or every Space when `space` is left out. Filter by status, project, agent, kind, priority, done (`open`, `this-week`, `last-week`, `done`) and personal (true: the user's own todos, i.e. every task on the Space's `todo.md` plus Cards with status `todo`; false: agent Cards). A grill round is one Card (kind `grill`) with open/total question counts; answer it with `answer_grill`. Cards with a priority come first."
    )]
    async fn cards(
        &self,
        Parameters(args): Parameters<CardsArgs>,
    ) -> Result<Json<CardsResult>, String> {
        let spaces = self.load_spaces()?;
        let filter = CardFilter {
            status: args.status,
            project: args.project,
            agent: args.agent,
            kind: args.kind,
            priority: args.priority,
            done: args.done.map(Into::into),
            personal: args.personal,
        };
        let today = self.clock.today();
        let cards = match args.space.as_deref() {
            Some(name) => space(&spaces, Some(name))?.cards(&filter, today),
            None => spaces.cards(&filter, today),
        }
        .map_err(|e| e.to_string())?;
        Ok(Json(CardsResult {
            cards: cards.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        description = "Change one Card by its `id` from `cards`: set `status` (awaiting-you, in-progress, blocked, todo), `priority` (1-3), or `done` (true ticks it with today's Done date, false unticks it). Only the Card's line changes. Fails if the line changed since `cards` read it: list the Cards again. Grill round Cards change through `answer_grill`."
    )]
    async fn set_card(
        &self,
        Parameters(args): Parameters<SetCardArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<Json<SetCardResult>, String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?;
        self.writable(space)?;
        let status = args
            .status
            .as_deref()
            .map(str::parse::<CardStatus>)
            .transpose()
            .map_err(|e| e.to_string())?;
        let edit = CardEdit {
            status,
            priority: args.priority,
            done: args.done,
            due: None,
        };
        let today = self.clock.today();
        let edited = spaces
            .set_card(Some(space.name()), &args.id, &edit, agent(&peer), today)
            .map_err(|e| e.to_string())?;
        self.seen(&peer, &edited.written);
        Ok(Json(SetCardResult {
            written: edited.written.into(),
            card: edited.card.into(),
        }))
    }

    #[tool(
        description = "List Page cards: the app's agent Board, by the Board rule: plans, specs, tickets, grill rounds and any Page with a frontmatter `status:`, in one Space or every Space when `space` is left out. A ticket in To do or Done is counted on its plan's card (`tickets`: open/total and each) instead of listed, unless `rolled_up: true`; a card in Done is listed until 7 days after its `done:`. Each has its Board column from its frontmatter (`status:` wins, else `state:`), title (a grill round's `Grill: <plan> #n`), kind, project, plan, priority, Done date, progress (open/total task lines; a grill round's questions) and, in Awaiting you, its `action` (`Answer 3 questions`, `Approve spec`, `Review TICK-011`). Filter by `status` (the column), project and kind. Move one with `set_page`. Line Cards (task lines with a status) are `cards`."
    )]
    async fn page_cards(
        &self,
        Parameters(args): Parameters<PageCardsArgs>,
    ) -> Result<Json<PageCardsResult>, String> {
        let spaces = self.load_spaces()?;
        let column = args
            .status
            .as_deref()
            .map(str::parse::<Column>)
            .transpose()
            .map_err(|e| e.to_string())?;
        let list: Vec<&Space> = match args.space.as_deref() {
            Some(name) => vec![space(&spaces, Some(name))?],
            None => spaces.list().iter().filter(|s| s.path().is_dir()).collect(),
        };
        let mut cards = Vec::new();
        for s in list {
            cards.extend(
                s.board_cards(self.clock.today(), args.rolled_up.unwrap_or(false))
                    .map_err(|e| e.to_string())?,
            );
        }
        let eq = |want: &Option<String>, got: Option<&str>| {
            want.as_deref().is_none_or(|w| Some(w) == got)
        };
        Ok(Json(PageCardsResult {
            cards: cards
                .into_iter()
                .filter(|c| {
                    column.is_none_or(|col| c.column == col)
                        && eq(&args.project, c.project.as_deref())
                        && eq(&args.kind, c.kind.as_deref())
                })
                .map(Into::into)
                .collect(),
        }))
    }

    #[tool(
        description = "Move a Page card (see `page_cards`) to a Board column, set its priority, or tick it Done, in its frontmatter: the Page's `status:` if it has one, else its `state:` in the type's own word (a ticket's todo/doing/blocked/done/review, a plan's draft/ready/active/paused/done, a spec's draft/ready/in-progress/done), else a new `status:`. Done adds today's `done:`; leaving Done removes it. Only those frontmatter lines change. A grill round is refused: it moves to Done when its questions are answered (`answer_grill`)."
    )]
    async fn set_page(
        &self,
        Parameters(args): Parameters<SetPageArgs>,
        peer: Peer<RoleServer>,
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
        };
        let edited = space
            .set_page(path.as_str(), &edit, agent(&peer), self.clock.today())
            .map_err(|e| e.to_string())?;
        self.seen(&peer, &edited.written);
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
        peer: Peer<RoleServer>,
    ) -> Result<Json<AnswerGrillResult>, String> {
        let spaces = self.load_spaces()?;
        let (space, path) = locate(&spaces, &args.path, args.space.as_deref())?;
        self.writable(space)?;
        let written = space
            .answer_grill(
                path.as_str(),
                &args.question,
                args.answer.as_deref(),
                agent(&peer),
                self.clock.today(),
            )
            .map_err(|e| e.to_string())?;
        self.seen(&peer, &written);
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
        peer: Peer<RoleServer>,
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
                .ensure_uid(path.as_str(), &mut RandomUids, agent(&peer))
                .map_err(|e| e.to_string())?;
            written = ensured.written;
            if let Some(w) = &written {
                self.seen(&peer, w);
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
        description = "Search one Space's Pages. `mode: text` (the default) is full-text: every word must match, in any case; `\"a phrase\"`, `-word` to leave Pages out, `title:`/`path:` to look only there. `mode: semantic` finds Pages by meaning (a local embedding model, per paragraph; off until the user turns it on in slate's Settings, an error says so). Returns the best Pages first, each with its title and the line that best shows the match (number and text), and how many matched in all. Kept current as files change; read a hit with `read`."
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
                    minilm::embedder(&config, &settings.semantic, minilm::fake_from_env())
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
        peer: Peer<RoleServer>,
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
            .create_from_template(&new, self.clock.today(), agent(&peer))
            .map_err(|e| e.to_string())?;
        self.seen(&peer, &written);
        Ok(Json(written.into()))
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

    /// Notes a write by the connected client in this session's presence
    /// and publishes it for the app. Presence is best effort: a failure
    /// to publish never fails the write.
    fn seen(&self, peer: &Peer<RoleServer>, written: &Written) {
        let client = match agent(peer) {
            Author::Agent(name) => name,
            _ => "unknown-agent".to_string(),
        };
        let mut presence = lock(&self.presence);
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
        let mut waiting = lock(&self.history);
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

#[tool_handler(router = self.tool_router)]
impl ServerHandler for SlateServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("slate", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "slate: read and edit the user's markdown Spaces. Start with `spaces` to see which Spaces exist. Pages are addressed by Space-relative path (`plans/v1/plan.md`, or `plans/v1/plan`), Page UID or `slate://` link: `read` one, `edit` it to change part of it, `write` to create or replace it, `resolve` to find it and get its link (`copy_link` for one that survives renames); `search` finds Pages by the words in them (or, with `mode: semantic` when the user has turned it on, by meaning). `templates` lists templates and `create_from_template` makes a Page from one. `cards` lists Cards (task lines with a status) across Spaces (`personal: true` for the user's own todos: the Space's `todo.md`); `set_card` changes one Card's status, priority or done; `answer_grill` answers a grill round's question, and `wait_for_answers` waits (instead of asking the user to say `next`) until the user has answered a round in slate. `page_cards` lists the app's agent Board (one card per plan, spec, ticket, grill round or Page with a `status:`, its column from the frontmatter) and `set_page` moves one (its `status:`/`state:`), sets its priority or ticks it Done. A Space set read-only for MCP refuses every write.",
            )
    }
}
