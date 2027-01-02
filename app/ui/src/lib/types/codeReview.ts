// Code reviews (slate-core `code_review`, `code_diff`): the Pages waiting
// for one, what a build changed in a project's repository and what is said
// about it. Types only, as the app's commands send them; `lib/api.ts`
// re-exports them.
import type { Hunk } from "./history";

/** The commits a build made (slate-core `code_review::ReviewRange`), as its Page says. */
export interface ReviewRange {
  /** `review_base:`, the commit before its first. */
  base: string | null;
  /** `review_head:`, its last. */
  head: string;
}

/** A ticket, or a plan built with none, waiting for its code review (slate-core `code_review::CodeEntry`). */
export interface CodeEntry {
  path: string;
  title: string;
  kind: "ticket" | "plan";
  /** The `plan.md` it is listed under (a plan: itself), and its title. */
  plan: string | null;
  plan_title: string | null;
  project: string | null;
  range: ReviewRange;
}

/** One changed file (slate-core `code_diff::CodeFile`). */
export interface CodeFile {
  path: string;
  /** Where a renamed file was. */
  old_path: string | null;
  status: "added" | "modified" | "deleted" | "renamed";
  added: number;
  removed: number;
  /** Its text at each end (empty where it didn't exist, or with `no_text`). */
  base: string;
  head: string;
  hunks: Hunk[];
  /** Why its text isn't shown. */
  no_text: "binary" | "symlink" | "submodule" | "too-big" | null;
}

/** What changed between two commits, in full SHAs (slate-core `code_diff::CodeDiff`). */
export interface CodeDiff {
  base: string;
  head: string;
  files: CodeFile[];
}

/** A file of the change, or a line of it (slate-core `code_review::Location`). */
export interface CodeLocation {
  path: string;
  /** 1-based; null: the whole file. */
  line: number | null;
  /** A removed line, counted in the file as it was. */
  old: boolean;
}

/** A comment and its replies (slate-core `code_review::Comment`). */
export interface CodeComment {
  /** `<line>:<hash>`, naming it in an edit. The hash alone stays while other lines of the Page move it. */
  id: string;
  /** null: on the whole change. */
  location: CodeLocation | null;
  /** What it says, a nit's `NBD:` and a finding's `check:` left out. */
  text: string;
  /** A finding of check's, and how bad; null: the user's comment. */
  check: "hard" | "soft" | null;
  /** A suggestion (`NBD:`). */
  nit: boolean;
  /** It holds up Approve. */
  blocking: boolean;
  /** Request changes sends it: open, no finding, and the last word on it is the user's. */
  for_agent: boolean;
  /** The line it was made on, as it read then. */
  quote: string | null;
  /** The commit its line is counted in. */
  at: string | null;
  resolved: boolean;
  replies: { by: string; text: string }[];
}

/** What is said in a code review, on its own Page (slate-core `code_review::ReviewPage`). */
export interface ReviewPage {
  /** null until the first comment or viewed file. */
  path: string | null;
  comments: CodeComment[];
  viewed: CodeViewed[];
  /** Another for another tour; left out: it has none. */
  tour_mark?: string;
}

/** The tour of a code review that another model writes (`app/src/app/tour.rs`' `TourView`). */
export interface TourView {
  writing: boolean;
  /** Why there is none. */
  failed: string | null;
  /** Another for each time one is asked for. */
  run: number;
}

/** A file ticked as viewed, and the commit it was read at (slate-core `code_review::Viewed`). */
export interface CodeViewed {
  path: string;
  at: string | null;
}

/** One change to it (slate-core `code_review::ReviewEdit`). */
export type ReviewEdit =
  | { kind: "comment"; location: CodeLocation | null; quote: string | null; at: string; text: string }
  | { kind: "reply"; id: string; text: string }
  | { kind: "keep" | "dismiss"; id: string }
  | { kind: "resolve"; id: string; resolved: boolean }
  | { kind: "viewed"; path: string; viewed: boolean; at: string };

/** One commit of a code review (slate-core `code_diff::Commit`). */
export interface CodeCommit {
  sha: string;
  /** What it is compared with; null: it is a history's first. */
  parent: string | null;
  /** It brought other commits in; its files aren't shown. */
  merge: boolean;
  subject: string;
  /** Seconds since 1970. */
  time: number;
}

/** A line, or a whole file, in one commit's change (slate-core `code_review::CommitPlace`). */
export interface CodeCommitPlace {
  commit: string;
  location: CodeLocation;
}

/** A line of the change, and the commit it is counted in (slate-core `code_review::Held`). */
export interface CodeHeld {
  location: CodeLocation;
  at: string;
}

/** The commits of the range shown (slate-core `code_review::ReviewCommits`). */
export interface CodeCommits {
  /** Oldest first. */
  commits: CodeCommit[];
  /** How many newer ones are left out. */
  more: number;
  /** Where each comment on a file is, by `CodeComment.id`; null: in none of them. */
  homes: Record<string, CodeCommitPlace | null>;
  /** Where the line asked for is. */
  held: CodeCommitPlace | null;
}

/** What the user had before them when they approved (slate-core `code_review::Seen`). */
export interface CodeSeen {
  range: ReviewRange;
  /** The ids of the blocking comments they approved in spite of. */
  comments: string[];
}

/** What Request changes sends (slate-core `code_review::Asked`). */
export interface ChangesAsked {
  range: ReviewRange;
  /** On the whole change; may be empty. */
  note: string;
}

/** What it did, once the comments are saved and the ticket is in Doing (the app's `ChangesSent`). */
export interface ChangesSent {
  /** "Claude" */
  agent: string;
  /** What the agent is told. */
  prompt: string;
  /** Why no agent was started; null: it was. */
  held: string | null;
}

/** Which round is open (slate-core `code_review::Round`). */
export interface CodeRound {
  /** The last commit of the user's last round, when there are others since. */
  since: string | null;
  /** The diff starts there, not at `review_base:`. */
  only_new: boolean;
  /** The commit of the last round, when the repo hasn't got it. */
  lost: string | null;
}

/** Where a comment on a file is now (slate-core `code_review::Anchor`). */
export interface CodeAnchor {
  /** `CodeComment.id`. */
  id: string;
  /** The file as it is named now; the line as it was made, unless it is `here`. */
  location: CodeLocation;
  /** `elsewhere`: a removed line only the other range shows. */
  state: "here" | "elsewhere" | "outdated";
}

/** A hunk a step of the tour covers (slate-core `code_review::TourHunk`). */
export interface TourHunk {
  /** Its file's (`CodeFile.path`). */
  path: string;
  /** Its place in `CodeFile.hunks`; null: the file has none to show. */
  hunk: number | null;
}

/** A step of the walk through the change that its build wrote (slate-core `code_review::ShownStep`). */
export interface TourStep {
  title: string;
  /** Markdown, as written: anybody's text. */
  text: string;
  /** What its writer wasn't sure of. */
  unsure: string | null;
  /** What its `hunks:` name. `changed`: since the step was written; `unread`: slate can't read it. */
  refs: { text: string; state: "here" | "changed" | "gone" | "unread" }[];
  /** Which hunks of the change shown that covers. */
  hunks: TourHunk[];
}

export interface CodeReview {
  entry: CodeEntry;
  /** The whole change, or what is new since the last review. */
  diff: CodeDiff;
  page: ReviewPage;
  round: CodeRound;
  anchors: CodeAnchor[];
  /** The ticks of `page` whose file is still the same. */
  viewed: CodeViewed[];
  /** null: none was written. */
  tour: { steps: TourStep[] } | null;
  check: CheckReport | null;
}

/** Check's report on the code (slate-core `code_review::CheckReport`). */
export interface CheckReport {
  path: string;
  /** null: it doesn't count them. */
  findings: { hard: number; soft: number } | null;
}
