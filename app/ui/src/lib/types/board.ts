// Cards, Page cards and the Board (slate-core `cards`, `page_cards`,
// `board`, `todos`, `plans`, `filing`, `pipeline`, `repo_status`, `grill`).
// The types the app's commands send, and the Card statuses; `lib/api.ts` re-exports them.

/** The statuses a Card can be set to (slate-core `cards::CardStatus::ALL`); `todo` is a personal todo. */
export const CARD_STATUSES = ["awaiting-you", "in-progress", "blocked", "todo"] as const;

/** A status a Card can be set to (slate-core `cards::CardStatus`). */
export type CardStatus = (typeof CARD_STATUSES)[number];

/** Whether a status as written is one a Card can be set to. */
export const isCardStatus = (status: string): status is CardStatus =>
  (CARD_STATUSES as readonly string[]).includes(status);

/** A Card (slate-core `cards::Card`): a task line with a status, or a whole grill round. */
export interface Card {
  /** `<path>:<line>:<hash>`; edits by id fail if the line has changed since. */
  id: string;
  space: string;
  path: string;
  /** 1-based line in the file. */
  line: number;
  title: string;
  /** The box is ticked. */
  done: boolean;
  /** As written: usually a `CardStatus` (a grill round's is `answered` once done). */
  status: string;
  project: string | null;
  kind: string | null;
  agent: string;
  priority: 1 | 2 | 3 | null;
  /** `YYYY-MM-DD`. */
  done_date: string | null;
  /** `YYYY-MM-DD`: the day a todo is for (`[due: …]`). */
  due: string | null;
  /** On `todo.md`: the heading the todo is under. */
  group: string | null;
  /** A personal todo (on `todo.md`, or `status: todo`) rather than an agent Card. */
  personal: boolean;
  /** For a grill round's Card: its open and total questions. */
  round: { open: number; total: number } | null;
  /** A Page card (the agent Board's one card per Page): its own fields. Its `id` is its path, `line` 1, `status` its column. */
  page?: PageInfo;
}

/** The columns a Page card can be in (slate-core `page_cards::Column`): its `status:` words. */
export type PageColumn = "awaiting-you" | "todo" | "doing" | "blocked" | "done";

/** What a Page card has beyond a Card's fields (slate-core `page_cards::PageCard`). */
export interface PageInfo {
  column: PageColumn;
  /** Its frontmatter `type:`. */
  type: string | null;
  /** Frontmatter `status:` as written. */
  status: string | null;
  /** Its stage (frontmatter `stage:`, else an old `state:`'s): a plan's draft/grilling/grilled/specced, a spec's draft/ready. Never its column. */
  stage: string | null;
  /** Open and total task lines (a grill round: its questions). */
  progress: { open: number; total: number };
  /** In Awaiting you: its one action, in plain words (slate-core `page_cards::Action`). */
  action: PageAction | null;
  /** A ticket's, grill round's or spec's plan: its `plan.md`. */
  plan: string | null;
  /** That plan's title. */
  plan_title: string | null;
  /** A plan's tickets, counted (open: not in Done) and each with its state. */
  tickets: Rollup | null;
  /** Counted on its plan's card instead of shown as its own. */
  rolled_up: boolean;
  /** A plan's Jira badge (frontmatter `ticket:`); absent or null without one. */
  jira?: Jira | null;
  /** Its next step when that is an agent's ("Write spec", "Make tickets", "Build"): the card's run icon. */
  run?: string | null;
  /** Why its next step can't run yet (the review gate: "Review first: …"); set instead of `run`. */
  blocked_run?: string | null;
  /** The in-progress guard: a ticket of its plan is in progress (set instead of `run`). */
  guard?: Guard | null;
  /** Frontmatter `since:`: the day it entered its column. */
  since?: string | null;
  /** Whole days in its column (from `since:`, else its file's last change), counted by slate-core. */
  age_days?: number | null;
  /** While Blocked: why (frontmatter `blocked_reason:`). */
  blocked_reason?: string | null;
  /** While Doing: the computer that builds it (frontmatter `building:`), in a Space that syncs. */
  building?: string | null;
}

/** A plan's Jira issue (slate-core `pipeline::Jira`): slate never calls Jira. */
export interface Jira {
  key: string;
  /** `ticket_type:` (Story, Bug, …). */
  type: string | null;
  /** The link in the plan's `## Ticket` section. */
  url: string | null;
}

/** A plan's stages, in order (slate-core `pipeline::StageId`). */
export type StageId = "idea" | "grill" | "spec" | "tickets" | "build" | "check" | "done";

export type StageState = "active" | "done" | "skipped" | "waiting";

/** One Page in a stage (slate-core `pipeline::StageItem`). */
export interface StageItem {
  path: string;
  title: string;
  /** A ticket's id, else the file name (the plan: its title). */
  label: string;
  state: string | null;
  /** A grill round's open questions, a review's open fixes. */
  open: number | null;
}

export interface Stage {
  id: StageId;
  label: string;
  state: StageState;
  items: StageItem[];
}

/** A plan's pipeline (slate-core `pipeline::Pipeline`). */
export interface Pipeline {
  plan: string;
  title: string;
  state: string | null;
  jira: Jira | null;
  stages: Stage[];
  /** Its tickets, done of all, counted as its card counts them; null without any. */
  tickets: { done: number; total: number } | null;
}

/** A ticket in its plan's stack (slate-core `pipeline::StackTicket`). */
export interface StackTicket {
  path: string;
  id: string;
  title: string;
  state: string | null;
  /** Its Board column: its dot's colour. */
  column: PageColumn;
  branch: string | null;
  blocked_by: string[];
  /** Ids in `blocked_by` no ticket of the plan has. */
  missing: string[];
  /** 0 with no blockers, else one more than its deepest blocker. */
  depth: number;
  /** Its wave (1 first) while open (slate-core `waves`). */
  wave: number | null;
  /** Why an open ticket has no wave. */
  wave_issue: WaveIssue | null;
}

/**
 * The in-progress guard (slate-core `in_progress::Guard`): while a ticket of
 * a plan is in progress (Doing, or its agent working or waiting), the rest
 * of the plan waits for it (depends on it) or finds the checkout busy.
 */
export interface Guard {
  kind: "in-progress" | "waits-for" | "busy";
  /** In progress: its agent's activity; none for Doing with nothing heard (Build anyway). */
  activity?: "working" | "waiting";
  /** Waits for / busy: the ticket in progress. */
  id?: string;
  /** The other computer that builds the ticket in progress, if one does. */
  computer?: string;
  /** Why it can't build, in words ("waits for TICK-004 (building)"); null in progress. */
  reason: string | null;
}

/** Why an open ticket has no wave (slate-core `waves::WaveIssue`): the ids behind it. */
export interface WaveIssue {
  kind: "missing" | "cycle" | "waits";
  ids: string[];
}

/** A commit as a card shows it. */
export interface CommitLine {
  short: string;
  subject: string;
  /** Seconds since the epoch. */
  time: number;
}

/** A ticket's pull request, from `gh` (slate-core `repo_status::PrStatus`). */
export interface PrStatus {
  number: number;
  state: "open" | "draft" | "merged" | "closed";
  url: string;
  checks: "passing" | "failing" | "pending" | "none";
}

/** A ticket's repo status (slate-core `repo_status::RepoStatus`). */
export interface RepoStatus {
  repo: string;
  flow: "trunk" | "stacked";
  base: string;
  /** The ticket's branch (stacked), or the base branch (trunk). */
  branch: string | null;
  exists: boolean;
  checked_out: boolean;
  ahead: number;
  behind: number;
  /** Uncommitted files, while the branch is checked out. */
  dirty: number;
  last_commit: CommitLine | null;
  /** Trunk: the ticket's `TICK-NNN:` commits on the base branch, newest first. */
  commits: CommitLine[];
  pr: PrStatus | null;
}

/** What Enter does on a card in Awaiting you. */
export interface PageAction {
  kind: "answer" | "approve" | "review" | "code-review" | "open";
  /** "Answer 3 questions", "Approve spec", "Review TICK-011", "Review TICK-011's code". */
  label: string;
}

/** A plan card's tickets (slate-core `rollup::Rollup`), listed open work first. */
export interface Rollup {
  open: number;
  total: number;
  tickets: RolledTicket[];
}

/** Where a plan card lists a ticket (slate-core `rollup::TicketGroup`), in list order. */
export type TicketGroup = "doing" | "awaiting-you" | "next" | "blocked" | "done";

/** One ticket on its plan's card (slate-core `rollup::RolledTicket`). */
export interface RolledTicket {
  path: string;
  id: string;
  title: string;
  stage: string | null;
  column: PageColumn;
  group: TicketGroup;
  priority: 1 | 2 | 3 | null;
  /** The plan's tickets it waits on that are not yet in Done. */
  blocked_by: string[];
  /** Its wave (1 first) while open (slate-core `waves`). */
  wave: number | null;
  /** Why an open ticket has no wave. */
  wave_issue: WaveIssue | null;
  /** Its in-progress guard while a ticket of the plan is in progress. */
  guard?: Guard | null;
}

/** A change to a Page card (slate-core `page_cards::PageEdit`), written to its frontmatter. */
export interface PageEdit {
  column?: PageColumn;
  priority?: 1 | 2 | 3;
  done?: boolean;
}

/** Whose Cards the Board shows (slate-core `board::BoardView`). */
export type BoardView = "agent" | "personal" | "all";

/** One Space's todos as TODAY shows them (slate-core `todos::TodoList`). */
export interface TodoList {
  space: string;
  /** `todo.md` (it may not exist yet). */
  path: string;
  /** Open, with no due date or due today or earlier: `todo.md`'s in file order first. */
  today: Card[];
  /** Open and due after today, soonest first. */
  upcoming: Card[];
  /** Ticked today. */
  done_today: Card[];
}

export type DoneWindow = "this-week" | "last-week" | "all";

/** What the Board shows (slate-core `board::BoardFilter`); null matches anything. */
export interface BoardFilter {
  project: string | null;
  agent: string | null;
  kind: string | null;
  done: DoneWindow;
  view: BoardView;
}

/**
 * The Board in columns (slate-core `board::PageBoard`): Page cards in the
 * Agent view, todos (line Cards) in Personal, both in All.
 */
export interface Board {
  /** Page cards to do, then (Personal, All) open todos not in progress. */
  todo: Card[];
  /** Priority order. */
  awaiting: Card[];
  in_progress: Card[];
  blocked: Card[];
  /** Newest Done date first. */
  done: Card[];
  /** Open Cards from the most recently modified Pages first. */
  recent: Card[];
  facets: { projects: string[]; agents: string[]; kinds: string[] };
  /** When each Page with a Card on the Board was last modified (seconds since the epoch), by path. */
  modified: Record<string, number>;
}

/** A plan folder (slate-core `board::Plan`). */
export interface Plan {
  folder: string;
  /** Its plan.md. */
  path: string;
  title: string;
  state: string | null;
  /** Its plan.md's Board column. */
  column: PageColumn;
  /** Its plan.md's `done:` date (YYYY-MM-DD), if any. */
  done_date: string | null;
  /** Whether it still has a card on the Board: open, or done inside the Done window asked for. */
  on_board: boolean;
  specs: { path: string; title: string }[];
  rounds: { path: string; title: string; status: string; open: number; total: number }[];
  tickets: { path: string; id: string; title: string; state: string | null; column: PageColumn }[];
}

/** An Inbox Page no project holds yet (slate-core `filing::Unfiled`). */
export interface NoProjectPage {
  path: string;
  title: string;
  /** `plan` or `note`. */
  kind: string;
  state: string | null;
  /** Its Board column (a plan, or a Page with a `status:`), else null: its dot's colour. */
  column: PageColumn | null;
}

/** A folder in `projects/` (slate-core `filing::Project`). */
export interface Project {
  name: string;
  folder: string;
  /** How many plans it holds. */
  plans: number;
}

/** One Space's part of Today (slate-core `board::SpaceToday`). */
export interface SpaceToday {
  space: string;
  /** Page cards in the Awaiting you column (slate-core `page_cards`), priorities first. */
  pages: Card[];
  /** Page cards in the Board's Doing and Blocked columns (the Board rule), priorities first. */
  pages_in_progress: Card[];
  pages_blocked: Card[];
  /** Open line Cards; Doing and Blocked leave out those on the Page of a Page card shown here. */
  awaiting: Card[];
  in_progress: Card[];
  blocked: Card[];
}

/** A Page and when it was last modified (seconds since the epoch). */
export interface RecentPage {
  path: string;
  modified: number;
}

/** A grill round's question (slate-core `grill::Question`). */
export interface Question {
  /** `Q1`, `Q2`, … */
  id: string;
  text: string;
  state: "open" | "accepted" | "answered";
  suggestion: string | null;
  answer: string;
  /** Other nested bullets (`options: …`, `why: …`) as written. */
  notes: string[];
  /** A `rephrase:` bullet asks Claude to reword it. */
  rephrase: boolean;
  line: number;
}

/** A grill round in a Page's text (app `GrillRoundView`). */
export interface GrillRound {
  /** `awaiting-you`, or `answered` once every question is ticked. */
  status: string;
  questions: Question[];
}

/** A change to a Card (slate-core `cards::CardEdit`): fields left out stay as they are. */
export interface CardEdit {
  status?: CardStatus;
  priority?: 1 | 2 | 3;
  done?: boolean;
}
