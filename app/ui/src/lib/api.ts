// The app's Tauri commands (app/src/app/commands/), typed. Everything the UI asks
// of slate-core goes through here; component tests fake it with mockIPC.
// The types the commands send are in `types/`, by area, re-exported here.
import { invoke } from "@tauri-apps/api/core";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { Activity, AgentEvent, AgentKind, AgentRun, AgentsView, ConnectStatus, LiveSession, ModelOptions, NextStep, PlanSessions, Presence, ProjectRepo, RunMode, RunOptions, RunPlace, StartNotice, TicketRun, TranscriptTurn } from "./types/agents";
import type { Board, BoardFilter, Card, CardEdit, DoneWindow, GrillRound, PageEdit, Pipeline, Plan, Project, Question, RecentPage, RepoStatus, SpaceToday, StackTicket, TodoList, NoProjectPage } from "./types/board";
import type { ChangesAsked, ChangesSent, CodeCommits, CodeDiff, CodeEntry, CodeHeld, CodeReview, CodeSeen, ReviewEdit, ReviewPage, TourView } from "./types/codeReview";
import type { Commit, CommitDiff, GitState, HistoryInfo, Hunk, LineBlame, LogEntry, OpenCounts, ReviewDiff, ReviewEntry, ProjectPrivacy, ServerKey, ServerLogin, SyncOutcome } from "./types/history";
import type { Insights, WeeklyReview } from "./types/insights";
import type { CodeServers, Definition, HoverPart, LanguageServer } from "./types/languageServers";
import type { Backlink, McpAccess, Mention, UnlinkedMentions, PageChanges, Saved, SearchResults, SemanticModelRow, SemanticStatus, SpaceInfo, SpaceView, Template, ToggledTask } from "./types/pages";
import type { UpdateView } from "./types/updates";
import type { AppMode, Capture, CaptureTarget, Density, NotificationSettings, Settings, SettingsView } from "./types/settings";

export * from "./types/settings";
export * from "./types/agents";
export * from "./types/pages";
export * from "./types/history";
export * from "./types/codeReview";
export * from "./types/board";
export * from "./types/insights";
export * from "./types/languageServers";
export * from "./types/updates";

/** The Tauri event the app sends each debounced batch of outside changes on. */
export const PAGE_CHANGES_EVENT = "page-changes";

/** The event a window gets when a `slate://` link for its Space was followed: the Page's path (`OPEN_LINK` in `app/src/app/mod.rs`). */
export const OPEN_LINK_EVENT = "open-link";

/** The Tauri event every window gets each batch of changes in any Space on (for Today). */
export const SPACE_CHANGES_EVENT = "space-changes";

/** The event every window gets when slate committed in a Space: the Space's name (`HISTORY_EVENT` in app/src/app/mod.rs). */
export const HISTORY_EVENT = "history-changed";
/** Sent to the window whose server is being set up, or asked for a Space: the step under way (`SERVER_STEP_EVENT` in app/src/app/mod.rs). */
export const SERVER_STEP_EVENT = "server-step";
/** Sent to every window while the semantic model downloads: `[bytes so far, of]` (`SEMANTIC_PROGRESS_EVENT` in app/src/app/mod.rs). */
export const SEMANTIC_PROGRESS_EVENT = "semantic-progress";

/** The event agent runs are reported on (`AGENT_EVENT` in app/src/app/mod.rs). */
export const AGENT_EVENT = "agent-event";

/** The event a window opens quick capture on, when the system-wide shortcut is pressed (`QUICK_CAPTURE` in app/src/app/mod.rs). */
export const QUICK_CAPTURE_EVENT = "quick-capture";

/** Sent to every window when a newer slate is found (`UPDATE_EVENT` in app/src/app/updates.rs). */
export const UPDATE_EVENT = "update-found";
/** Sent to every window when another model starts writing the tour of a code review, and when it ends (`CODE_TOUR_EVENT` in app/src/app/mod.rs). */
export const CODE_TOUR_EVENT = "code-tour";
/** Asks every window to save its Page before slate restarts, with the asking's number (`SAVE_PAGES_EVENT` there). */
export const SAVE_PAGES_EVENT = "save-pages";

export const api = {
  /** This window's Space. */
  space: () => invoke<SpaceView>("space"),
  spaces: () => invoke<SpaceInfo[]>("spaces"),
  /** Opens a Space in its own window (the one showing it, or a new one). */
  openSpace: (name: string) => invoke<void>("open_space", { name }),
  /** Shows a Space in this window; null if another window showed it and came forward. */
  switchSpace: (name: string) => invoke<SpaceView | null>("switch_space", { name }),
  /** Creates this window's Space folder and `git init`s it. */
  createSpace: () => invoke<SpaceView>("create_space"),
  /** Clones a remote as this window's Space folder, which isn't there yet. */
  cloneMissingSpace: (url: string) => invoke<SpaceView>("clone_missing_space", { url }),
  addSpace: (name: string, path: string) => invoke<SpaceInfo[]>("add_space", { name, path }),
  setMcpAccess: (name: string, access: McpAccess) => invoke<SpaceInfo[]>("set_mcp_access", { name, access }),
  /** The system folder picker; null if cancelled. */
  /** The system folder picker titled `title`; null if cancelled. */
  pickFolder: (title: string) => invoke<string | null>("pick_folder", { title }),
  /** The folder picker for a project's repo (Connect's and Which project?'s Browse…). */
  pickRepo: (project: string) => invoke<string | null>("pick_folder", { title: `Choose the repo for ${project}` }),
  /** Records the Page open in this window, for the next session. */
  setOpenPage: (path: string | null) => invoke<void>("set_open_page", { path }),
  /** Records this window's app mode, for the next session. */
  setMode: (mode: AppMode) => invoke<void>("set_mode", { mode }),
  /** This window's Board density, from the session. */
  boardDensity: () => invoke<Density>("board_density"),
  /** Records this window's Board density, for the next session. */
  setBoardDensity: (density: Density) => invoke<void>("set_board_density", { density }),
  // The Page commands name the Space they mean: the app refuses them if
  // the window shows another Space by the time they arrive.
  readPage: (space: string, path: string) => invoke<string>("read_page", { space, path }),
  /** Saves `text` unless the Page on disk no longer reads `base`, the text the edits were made from. */
  savePage: (space: string, path: string, base: string, text: string) =>
    invoke<Saved>("save_page", { space, path, base, text }),
  /** Ticks or unticks the task on 1-based `line`, which must still read `text`. */
  toggleTask: (space: string, path: string, line: number, text: string) =>
    invoke<ToggledTask>("toggle_task", { space, path, line, text }),
  /** Makes a new, empty Page; refused if one is there. */
  createPage: (space: string, path: string) => invoke<void>("create_page", { space, path }),
  /** Renames or moves a Page; refused onto a Page that is there. */
  movePage: (space: string, from: string, to: string) => invoke<void>("move_page", { space, from, to }),
  /** Deletes a Page, keeping a copy in the Space's data folder (`trash/`); returns where. */
  deletePage: (space: string, path: string) => invoke<string>("delete_page", { space, path }),
  createFolder: (space: string, path: string) => invoke<void>("create_folder", { space, path }),
  /** Keeps `text`, a conflict's side about to be dropped, in the Space's data folder; returns the file. */
  keepConflict: (space: string, path: string, text: string) =>
    invoke<string>("keep_conflict", { space, path, text }),
  /** The pipeline of the plan holding the Page at `path`. */
  planPipeline: (space: string, path: string) => invoke<Pipeline>("plan_pipeline", { space, path }),
  /** The tickets of the plan holding the Page at `path`, in stack (`blocked_by`) order. */
  planStack: (space: string, path: string) => invoke<StackTicket[]>("plan_stack", { space, path }),
  /** A ticket's repo status (git, and gh for its PR); null when its project has no repo. Kept a short while; `refresh` reads again. */
  repoStatus: (space: string, path: string, refresh = false) =>
    invoke<RepoStatus | null>("repo_status", { space, path, refresh }),
  /** This window's Space's git branch and uncommitted Pages; null when it isn't a git repo. */
  gitState: () => invoke<GitState | null>("git_state"),
  /** Whether the Space is a git repository, has a remote, and is auto-committed. */
  historyInfo: (space: string) => invoke<HistoryInfo>("history_info", { space }),
  /** `git init` in a Space that isn't a repository yet. */
  gitInit: (space: string) => invoke<void>("git_init", { space }),
  /** Pushes the Space's branch to its remote. */
  push: (space: string) => invoke<void>("push", { space }),
  /** Syncs a Space, any Space: fast-forward pull, then push. */
  sync: (space: string) => invoke<SyncOutcome>("sync", { space }),
  /** The Space's remote URL (null when it has none). */
  spaceRemote: (space: string) => invoke<string | null>("space_remote", { space }),
  /** Points the Space's remote at `url` (creating it when there is none). */
  setSpaceRemote: (space: string, url: string) => invoke<void>("set_space_remote", { space, url }),
  /** Is `url` reachable (`git ls-remote`)? Rejects with the git error. */
  testSpaceRemote: (space: string, url: string) => invoke<void>("test_space_remote", { space, url }),
  /** Clones `url` into `folder` and adds it as the Space `name`. */
  cloneSpace: (name: string, folder: string, url: string) => invoke<SpaceInfo[]>("clone_space", { name, folder, url }),
  /** The Space's projects, and which stay on this computer. */
  projectPrivacy: (space: string) => invoke<ProjectPrivacy[]>("project_privacy", { space }),
  /** Keeps a project on this computer, out of what the Space syncs, or shares it again; the projects after it. */
  setProjectPrivate: (space: string, project: string, on: boolean) => invoke<ProjectPrivacy[]>("set_project_private", { space, project, on }),
  /** The fingerprint the server at `address` shows, to confirm before logging in. */
  serverKey: (address: string) => invoke<ServerKey>("server_key", { address }),
  /** Sets the user's own server up (Forgejo in Docker) and uploads the Space to it. */
  uploadToServer: (space: string, login: ServerLogin, openWeb: boolean) => invoke<void>("upload_to_server", { space, login, openWeb }),
  /** Gets the Space `from` off the user's own server as this window's missing one. */
  getFromServer: (from: string, login: ServerLogin) => invoke<SpaceView>("get_from_server", { from, login }),
  /** Gets the Space `from` off the user's own server into `folder`, as the new Space `name`. */
  getNewFromServer: (name: string, folder: string, from: string, login: ServerLogin) =>
    invoke<SpaceInfo[]>("get_new_from_server", { name, folder, from, login }),
  /** What the two above are doing, as they go. */
  onServerStep: (handler: (step: string) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<string>(SERVER_STEP_EVENT, (e) => handler(e.payload)),
  /** The commits that changed a Page, newest first. */
  pageHistory: (space: string, path: string) => invoke<Commit[]>("page_history", { space, path }),
  /** The Space's latest commits, newest first. */
  spaceHistory: (space: string) => invoke<LogEntry[]>("space_history", { space }),
  /** What commit `hash` changed in a Page. */
  commitDiff: (space: string, path: string, hash: string) => invoke<CommitDiff>("commit_diff", { space, path, hash }),
  /** The Page's text at its last commit (null: not committed), for the gutter marks. */
  pageHead: (space: string, path: string) => invoke<string | null>("page_head", { space, path }),
  /** Who last changed each line outside slate (Claude's and outside commits). */
  pageBlame: (space: string, path: string) => invoke<LineBlame[]>("page_blame", { space, path }),
  /** Writes the Page back to its text at `hash`, as a new commit. */
  restorePage: (space: string, path: string, hash: string) => invoke<Commit>("restore_page", { space, path, hash }),
  /** REVIEW's list: Pages changed outside slate this week, newest first. */
  reviewList: (space: string) => invoke<ReviewEntry[]>("review_list", { space }),
  reviewDiff: (space: string, path: string) => invoke<ReviewDiff>("review_diff", { space, path }),
  /** The Pages waiting for a code review. */
  codeReviews: (space: string) => invoke<CodeEntry[]>("code_reviews", { space }),
  /** Opens the code review of the Page at `path`: what changed in its project's repository since the last round, or the `whole` change. */
  codeReview: (space: string, path: string, whole: boolean) => invoke<CodeReview>("code_review", { space, path, whole }),
  /** The commits of that change, and which one each comment, and the line `held`, belongs to. */
  codeReviewCommits: (space: string, path: string, whole: boolean, held: CodeHeld | null) => invoke<CodeCommits>("code_review_commits", { space, path, whole, held }),
  /** What the commit `sha`, one of those, changed. */
  codeReviewCommit: (space: string, path: string, whole: boolean, sha: string) => invoke<CodeDiff>("code_review_commit", { space, path, whole, sha }),
  /** Its comments and viewed files alone, without reading git. */
  codeReviewPage: (space: string, path: string) => invoke<ReviewPage>("code_review_page", { space, path }),
  /** Whether another model is writing the tour of the code review of the Page at `path`, and why the last one isn't there. */
  codeTour: (space: string, path: string) => invoke<TourView>("code_tour", { space, path }),
  /** Has it written, in the background. */
  writeCodeTour: (space: string, path: string) => invoke<void>("write_code_tour", { space, path }),
  onCodeTour: (handler: (of: { space: string; path: string }) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<{ space: string; path: string }>(CODE_TOUR_EVENT, (e) => handler(e.payload)),
  /** Comments, replies, resolves or ticks a file as viewed; returns them as they are after. */
  editCodeReview: (space: string, path: string, edit: ReviewEdit) => invoke<ReviewPage>("edit_code_review", { space, path, edit }),
  /** Moves the Page at `path` to Done, if its commits and blocking comments are those `seen`; its card after. */
  approveCodeReview: (space: string, path: string, seen: CodeSeen) => invoke<Card>("approve_code_review", { space, path, seen }),
  /** Saves the round and sends its comments to the agent that built the Page at `path`, which goes to Doing. */
  requestCodeChanges: (space: string, path: string, asked: ChangesAsked) => invoke<ChangesSent>("request_code_changes", { space, path, asked }),
  /** Starts the language servers of the code review this window shows (the range `codeReview` was asked for). */
  openCodeServers: (space: string, path: string, whole: boolean) => invoke<CodeServers>("open_code_servers", { space, path, whole }),
  /** This window shows no code review any more: they stop. */
  closeCodeServers: () => invoke<void>("close_code_servers"),
  /** What a symbol of a file of that review is, as it is now: `line` from 1, `column` a string offset. */
  codeHover: (path: string, line: number, column: number) => invoke<HoverPart[]>("code_hover", { path, line, column }),
  /** Where that symbol is defined, and the text of its file: one that can then be asked about too. */
  codeDefinition: (path: string, line: number, column: number) => invoke<Definition>("code_definition", { path, line, column }),
  /** Settings → Agents: the language servers slate knows, and which are on this computer. */
  languageServers: () => invoke<LanguageServer[]>("language_servers"),
  /** Conflict Compare: slate-core's line diff of the disk's text against the editor's. */
  diffTexts: (disk: string, mine: string) => invoke<Hunk[]>("diff_texts", { old: disk, new: mine }),
  /** `ga` on hunk `hunk` (0-based), or `gA` the whole file (null). */
  reviewAccept: (space: string, path: string, hunk: number | null) =>
    invoke<ReviewDiff>("review_accept", { space, path, hunk }),
  /** `gr` on hunk `hunk` (0-based), or the whole file (null): written back as your change. */
  /** `reviewed` is the Page's text the shown hunks were made from; a Page changed since is refused. */
  reviewRevert: (space: string, path: string, hunk: number | null, reviewed: string) =>
    invoke<ReviewDiff>("review_revert", { space, path, hunk, reviewed }),
  /** The open Cards and grill questions in `text`, the Page at `path`. */
  pageCounts: (path: string, text: string) => invoke<OpenCounts>("page_counts", { path, text }),
  /** The system clipboard's text. */
  clipboardText: () => invoke<string>("clipboard_text"),
  setClipboardText: (text: string) => invoke<void>("set_clipboard_text", { text }),
  /** "Copy link": gives the Page a uid if it has none (a core write); returns `slate://<space>/page/<uid>`. */
  copyLink: (space: string, path: string) => invoke<string>("copy_link", { space, path }),
  /** "Copy for agent": the prompt for the Page's next step (or `step`) with its `slate://` link, for the agent that step runs with; adds a uid as copyLink does. */
  copyForAgent: (space: string, path: string, step: string | null = null) => invoke<string>("copy_for_agent", { space, path, step }),
  /** Saves an image (`data`, base64, of kind `ext`) beside the Page through the core; its link from the Page, `assets/<page-slug>-<n>.<ext>`. */
  saveImage: (space: string, path: string, ext: string, data: string) =>
    invoke<string>("save_image", { space, path, ext, data }),
  /** The Page's image `link` as a `data:` URL (only image files inside the Space). */
  pageImage: (space: string, path: string, link: string) => invoke<string>("page_image", { space, path, link }),
  /** Opens a `slate://` link: the window showing its Space, or a new one. */
  openLink: (link: string) => invoke<void>("open_link", { link }),
  /** Opens an http(s) or mailto link in the default browser or mail app. */
  openExternal: (url: string) => invoke<void>("open_external", { url }),
  /** The Board: the Space's cards and todos matching `filter`, in columns. */
  board: (space: string, filter: BoardFilter) => invoke<Board>("board", { space, filter }),
  /** The plans tree: every folder holding a plan.md. */
  /** The plans tree, each saying whether it is still on the Board with Done window `done`. */
  plans: (space: string, done: DoneWindow = "this-week") => invoke<Plan[]>("plans", { space, done }),
  /** No project: the Inbox's plans and notes no project holds yet. */
  noProject: (space: string) => invoke<NoProjectPage[]>("no_project", { space }),
  /** The folders in `projects/`, with their plan counts. */
  projects: (space: string) => invoke<Project[]>("projects", { space }),
  /** Files the plan at `plan` to `project` (its folder moves into the project); its plan.md's new path. */
  filePlan: (space: string, plan: string, project: string) => invoke<string>("file_plan", { space, plan, project }),
  /** The `limit` most recently modified Pages. */
  recentPages: (space: string, limit: number) => invoke<RecentPage[]>("recent_pages", { space, limit }),
  /** Moves a card, sets its priority or ticks it, in its frontmatter; returns it as it is now. */
  setPage: (space: string, path: string, edit: PageEdit) => invoke<Card>("set_page", { space, path, edit }),
  /** Approves a spec: `status: todo`, `stage: ready` (slate-core `approve_spec`). */
  approveSpec: (space: string, path: string) => invoke<Card>("approve_spec", { space, path }),
  /** WRITE's type pill: `type:` only (plan, spec, ticket or note). */
  setPageType: (space: string, path: string, kind: string) => invoke<void>("set_page_type", { space, path, kind }),
  /** WRITE's stage pill: `stage:` only, from the type's lifecycle. */
  setPageStage: (space: string, path: string, stage: string) => invoke<void>("set_page_stage", { space, path, stage }),
  /** The Board's `a` in the Agent view: a new card (a Page) in the Inbox; returns its path. */
  addCard: (space: string, title: string) => invoke<string>("add_card", { space, title }),
  /** Changes one task (only its line); returns it as it is now. */
  setTask: (space: string, id: string, edit: CardEdit) => invoke<Card>("set_task", { space, id, edit }),
  /** A grill round's questions. */
  grillQuestions: (space: string, path: string) => invoke<Question[]>("grill_questions", { space, path }),
  /** Answers a question (no `answer`: accepts its suggestion); returns the questions as they are now. */
  answerGrill: (space: string, path: string, question: string, answer: string | null) =>
    invoke<Question[]>("answer_grill", { space, path, question, answer }),
  /** Unticks a ticked question (an answered round goes back to awaiting you). */
  reopenGrill: (space: string, path: string, question: string) =>
    invoke<Question[]>("reopen_grill", { space, path, question }),
  /** Asks Claude to reword an open question (a `rephrase: please` bullet). */
  rephraseGrill: (space: string, path: string, question: string) =>
    invoke<Question[]>("rephrase_grill", { space, path, question }),
  /** The grill round in a Page's text, or null when it isn't one. */
  grillRound: (text: string) => invoke<GrillRound | null>("grill_round", { text }),
  /** Adds a task, awaiting you, to the Space's `<inbox>/cards.md`; returns that Page. */
  addTask: (space: string, title: string) => invoke<string>("add_task", { space, title }),
  /** Today's date from the app's clock (`SLATE_TODAY` fixes it), `YYYY-MM-DD`. */
  todayDate: () => invoke<string>("today_date"),
  /** INSIGHTS over every Space (`space` null) or one, for the last `days` days (7, 14, 30 or 90). */
  insights: (days: number, space: string | null) => invoke<Insights>("insights", { days, space }),
  /** `SPC t w`: writes this week's review page in the Space unless it is there; where it is. */
  weeklyReview: (space: string) => invoke<WeeklyReview>("weekly_review", { space }),
  /** Today across every Space. */
  today: () => invoke<SpaceToday[]>("today"),
  /** Every Space's todos: today's, upcoming and done today. */
  todos: () => invoke<TodoList[]>("todos"),
  /** Appends a plain task to the Space's `todo.md` (made if missing); returns `todo.md`. */
  addTodo: (space: string, title: string) => invoke<string>("add_todo", { space, title }),
  /** Sets a todo due tomorrow; returns it as it is now. */
  pushTodo: (space: string, id: string) => invoke<Card>("push_todo", { space, id }),
  /** Deletes a todo (only its line). */
  deleteTodo: (space: string, id: string) => invoke<void>("delete_todo", { space, id }),
  /** Makes an Inbox plan from a todo (Plan template) and ticks the todo, its text now a link; returns the plan's path. */
  makePlan: (space: string, id: string) => invoke<string>("make_plan", { space, id }),
  /** A ticket in the plan whose folder is `plan`, from the Ticket template; returns its path. */
  addTicket: (space: string, plan: string, title: string) => invoke<string>("add_ticket", { space, plan, title }),
  /** The plan's next grill round, from the Grill round template; returns its path. */
  addGrillRound: (space: string, plan: string) => invoke<string>("add_grill_round", { space, plan }),
  /** Sets the next state of the plan (`plan.md`) or ticket at `path`; returns the state. */
  cycleState: (space: string, path: string) => invoke<string>("cycle_state", { space, path }),
  /** The Space's templates: the built-ins (or their overrides), then its own. */
  templates: (space: string) => invoke<Template[]>("templates", { space }),
  /** A Page titled `title` from `template`, in the Inbox unless `path` (a `.md` path or a folder) is given; returns its path. */
  createFromTemplate: (space: string, template: string, title: string, path: string | null = null) =>
    invoke<string>("create_from_template", { space, template, title, path }),
  /** A new Space template, `templates/<name>.md` with `type: template`; returns its path. */
  createTemplate: (space: string, name: string) => invoke<string>("create_template", { space, name }),
  /** The Pages linking to the Page at `path` (wiki links and relative `.md` links). */
  backlinks: (space: string, path: string) => invoke<Backlink[]>("backlinks", { space, path }),
  /** The other Pages naming the Page at `path`'s title without linking it. */
  unlinkedMentions: (space: string, path: string) => invoke<UnlinkedMentions>("unlinked_mentions", { space, path }),
  /** "link it": that mention becomes `[[<target>|<text as written>]]`. */
  linkMention: (space: string, mention: Mention, target: string) => invoke<null>("link_mention", { space, mention, target }),
  /** Full-text search of the Space's Pages (words, "phrases", -word, title:, path:; the last word as a prefix). */
  search: (space: string, query: string, limit?: number) => invoke<SearchResults>("search", { space, query, limit }),
  /** Whether the Space's full-text index (`semantic`: its vectors) is being built, so a search waits on it. */
  searchIndexing: (space: string, semantic: boolean) => invoke<boolean>("search_indexing", { space, semantic }),
  /** Semantic search: the Pages closest in meaning to `query` (an error while it is off). */
  semanticSearch: (space: string, query: string, limit?: number) =>
    invoke<SearchResults>("semantic_search", { space, query, limit }),
  /** The Pages most like the Page at `path` (an error while semantic search is off). */
  similarPages: (space: string, path: string, limit?: number) => invoke<SearchResults>("similar_pages", { space, path, limit }),
  semanticStatus: () => invoke<SemanticStatus>("semantic_status"),
  /** Turns semantic search on: downloads the model first if needed (see `onSemanticProgress`). */
  enableSemantic: () => invoke<SemanticStatus>("enable_semantic"),
  /** Turns semantic search off (the model stays in the cache). */
  disableSemantic: () => invoke<SemanticStatus>("disable_semantic"),
  /** Every embedder model with its size, download state and which one is active (Settings → Search). */
  semanticModelList: () => invoke<SemanticModelRow[]>("semantic_model_list"),
  /** Downloads an embedder model into the cache (`semantic-progress` events, like `enableSemantic`). */
  semanticModelDownload: (id: string) => invoke<SemanticStatus>("semantic_model_download", { id }),
  /** Deletes a model's files; the active model is refused (the error is the toast). */
  semanticModelDelete: (id: string) => invoke<SemanticStatus>("semantic_model_delete", { id }),
  /** The Space's Harpoon pins, in order (kept beside the config, not in the Space). */
  pins: (space: string) => invoke<string[]>("pins", { space }),
  /** Pins a Page after the others (at most four); returns the pins. */
  pinPage: (space: string, path: string) => invoke<string[]>("pin_page", { space, path }),
  /** Replaces the pins (reordered, or some removed); returns them. */
  setPins: (space: string, pins: string[]) => invoke<string[]>("set_pins", { space, pins }),
  settings: () => invoke<SettingsView>("settings"),
  saveSettings: (settings: Settings) => invoke<SettingsView>("save_settings", { settings }),
  /** Calls `handler` with each batch of Pages changed outside slate in this window's Space (sent to this window only). */
  onPageChanges: (handler: (changes: PageChanges) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<PageChanges>(PAGE_CHANGES_EVENT, (e) => handler(e.payload)),
  /** Calls `handler` with each batch of changes in any Space (slate's own included). */
  onOpenLink: (handler: (path: string) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<string>(OPEN_LINK_EVENT, (e) => handler(e.payload)),

  onSpaceChanges: (handler: (changes: PageChanges) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<PageChanges>(SPACE_CHANGES_EVENT, (e) => handler(e.payload)),
  /** Calls `handler` with a Space's name each time slate commits there. */
  onHistory: (handler: (space: string) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<string>(HISTORY_EVENT, (e) => handler(e.payload)),
  /** The semantic model's download, as it comes: bytes so far, of how many. */
  onSemanticProgress: (handler: (got: number, of: number) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<[number, number]>(SEMANTIC_PROGRESS_EVENT, (e) => handler(e.payload[0], e.payload[1])),

  // The agent runner: an alternative to Copy for agent, never a replacement.
  /** Settings → Agents: the agents, their CLIs and the exact commands. */
  agents: () => invoke<AgentsView>("agents"),
  /** "Test": runs the agent's `--version` and nothing else. */
  agentVersion: (agent: AgentKind) => invoke<string>("agent_version", { agent }),
  /** Connect: what is set up for `agent` (read-only). */
  agentConnect: (agent: AgentKind) => invoke<ConnectStatus>("agent_connect", { agent }),
  /** Runs the fix for one Connect check (after the user confirmed its command). */
  agentConnectFix: (agent: AgentKind, check: string) => invoke<ConnectStatus>("agent_connect_fix", { agent, check }),
  /** Settings → Agents' model picker: the models to choose from (the command may not exist in older builds). */
  agentModelOptions: (agent: AgentKind) => invoke<ModelOptions>("agent_model_options", { agent }),
  /** What slate says once on start about its sw plugin; later windows get none. */
  swPluginNotices: () => invoke<StartNotice[]>("sw_plugin_notices"),
  /** Runs the Page's next sw step with `agent` (else the default), headless or in a terminal (else the step's default). */
  /** Runs the Page's next step; refused while the in-progress guard holds it, unless `anyway` (Build anyway). */
  agentRun: (space: string, path: string, agent?: AgentKind | null, mode?: RunMode | null, anyway = false) =>
    invoke<AgentRun>("agent_run", { space, path, agent: agent ?? null, mode: mode ?? null, anyway }),
  /** What the plan of `path`'s Run does now: its best Ticket Run Plan and the label. */
  ticketRunPlan: (space: string, path: string) => invoke<TicketRun>("ticket_run_plan", { space, path }),
  /** Run with options…: the plan's best run and its open tickets to pick from. */
  ticketRunOptions: (space: string, path: string) => invoke<RunOptions>("ticket_run_options", { space, path }),
  /** Run with options…'s Run: the run picked (checked by slate-core), started as Run starts the best one. */
  agentRunOptions: (space: string, run: Omit<TicketRun, "label">) => invoke<AgentRun[]>("agent_run_options", { space, run }),
  /** Run on a plan: a parallel run of its ready tickets (each in its own worktree), a continuous run in order, else one ticket's build. */
  agentRunPlan: (space: string, path: string, agent?: AgentKind | null) =>
    invoke<AgentRun[]>("agent_run_plan", { space, path, agent: agent ?? null }),
  /** Build in a worktree: the ready ticket in its own worktree, terminal and session, beside the one in progress. */
  agentRunWorktree: (space: string, path: string, agent?: AgentKind | null) =>
    invoke<AgentRun>("agent_run_worktree", { space, path, agent: agent ?? null }),
  /** "Send answers": the grill skill again on the round's plan, in its session. */
  agentSendAnswers: (space: string, path: string) => invoke<AgentRun>("agent_send_answers", { space, path }),
  /** Stop: ends the plan's process; its session is kept for the next run. */
  agentStop: (space: string, path: string) => invoke<boolean>("agent_stop", { space, path }),
  /** New session: stops the plan's process and drops its current session. */
  agentNewSession: (space: string, path: string) => invoke<void>("agent_new_session", { space, path }),
  /** Open in terminal: the plan's session, interactively. */
  agentOpenTerminal: (space: string, path: string, session?: string | null) =>
    invoke<AgentRun>("agent_open_terminal", { space, path, session: session ?? null }),
  /** The run buttons' label: the Page's next step with `agent` (else the default). Fails when it has none. */
  nextStep: (space: string, path: string, agent?: AgentKind | null) =>
    invoke<NextStep>("next_step", { space, path, agent: agent ?? null }),
  /** Where a run on the Page starts, or what Run must ask first (its plan's project, the project's repo). */
  runPlace: (space: string, path: string) => invoke<RunPlace>("run_place", { space, path }),
  /** Settings → Agents → Connect's Projects, each with its repo. */
  projectRepos: (space: string) => invoke<ProjectRepo[]>("project_repos", { space }),
  /** Connect's Browse… (a repo) and Clear (null) on a project's `_config.md` row. */
  setProjectRepo: (space: string, project: string, repo: string | null) => invoke<null>("set_project_repo", { space, project, repo }),
  /** Run's picker: the plan's `project:` and (given) the project's repo row in `_config.md`. */
  setRunProject: (space: string, path: string, project: string, repo: string | null) =>
    invoke<RunPlace>("set_run_project", { space, path, project, repo }),
  /** The Sessions view: the sessions of the plan holding `path`. */
  planSessions: (space: string, path: string) => invoke<PlanSessions>("plan_sessions", { space, path }),
  /** Make current: the plan's current session becomes `session` (`<agent>:<id>`). */
  sessionMakeCurrent: (space: string, path: string, session: string) =>
    invoke<void>("session_make_current", { space, path, session }),
  /** Forget: the session's runs leave the plan's log. */
  sessionForget: (space: string, path: string, session: string) => invoke<void>("session_forget", { space, path, session }),
  /** View conversation: the agent's own transcript, read-only. */
  sessionTranscript: (space: string, path: string, session: string) =>
    invoke<TranscriptTurn[]>("session_transcript", { space, path, session }),
  /** The BOARD sidebar's Agents tab: the sessions at work in `space`. */
  liveSessions: (space: string) => invoke<LiveSession[]>("live_sessions", { space }),
  /** This slate's runs, oldest first. */
  agentHistory: () => invoke<AgentRun[]>("agent_history"),
  /** The agent sessions writing Pages lately. */
  presence: () => invoke<Presence[]>("presence"),
  agentActivity: () => invoke<Activity[]>("agent_activity"),
  onAgentEvent: (handler: (event: AgentEvent) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<AgentEvent>(AGENT_EVENT, (e) => handler(e.payload)),

  /** Settings → Updates: the version running, and a newer one if one was found. */
  updateView: () => invoke<UpdateView>("update_view"),
  /** Looks for a newer slate now. */
  checkForUpdates: () => invoke<UpdateView>("check_for_updates"),
  /** Restart to update: slate ends before this answers, or it is what the restart would close (nothing is done, unless `anyway`). */
  installUpdate: (anyway: boolean) => invoke<string | null>("install_update", { anyway }),
  /** This window's answer to `onSavePages`: `unsaved` is a Page it couldn't save. */
  pagesSaved: (asking: number, unsaved: string | null) => invoke<void>("pages_saved", { asking, unsaved }),
  onUpdateFound: (handler: (view: UpdateView) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<UpdateView>(UPDATE_EVENT, (e) => handler(e.payload)),
  onSavePages: (handler: (asking: number) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<number>(SAVE_PAGES_EVENT, (e) => handler(e.payload)),

  /** Whether slate was started by `slate capture`: true once, for the first window that asks. */
  takeCapture: () => invoke<boolean>("take_capture"),
  /** Where quick capture would save `capture` (the default Space). */
  captureTarget: (capture: Capture) => invoke<CaptureTarget>("capture_target", { capture }),
  /** Saves `capture` into the default Space; where it went. */
  capture: (capture: Capture) => invoke<CaptureTarget>("capture", { capture }),
  /** Calls `handler` when the system-wide quick-capture shortcut brings this window forward. */
  onQuickCapture: (handler: () => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen(QUICK_CAPTURE_EVENT, () => handler()),
};

/** The notification settings, defaults filled. */
export const defaultNotifications = (): NotificationSettings => ({
  enabled: true,
  muted_spaces: [],
  quiet_hours: false,
  quiet_from: "22:00",
  quiet_to: "08:00",
  priority_one_only: false,
  agent_runs: true,
});

/** The CSS generic family for the system monospace font (matches slate-core). */
export const SYSTEM_MONOSPACE = "ui-monospace";
