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
  /** What it says, a nit's `NBD:` left out. */
  text: string;
  /** A suggestion (`NBD:`). */
  nit: boolean;
  /** It holds up Approve. */
  blocking: boolean;
  /** Request changes sends it: open, and the last word on it is the user's. */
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
  viewed: string[];
}

/** One change to it (slate-core `code_review::ReviewEdit`). */
export type ReviewEdit =
  | { kind: "comment"; location: CodeLocation | null; quote: string | null; at: string; text: string }
  | { kind: "reply"; id: string; text: string }
  | { kind: "resolve"; id: string; resolved: boolean }
  | { kind: "viewed"; path: string; viewed: boolean };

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

export interface CodeReview {
  entry: CodeEntry;
  diff: CodeDiff;
  page: ReviewPage;
}
