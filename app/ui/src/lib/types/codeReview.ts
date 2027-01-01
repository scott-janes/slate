// Code reviews (slate-core `code_review`, `code_diff`): the Pages waiting
// for one and what a build changed in a project's repository. Types only,
// as the app's commands send them; `lib/api.ts` re-exports them.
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

export interface CodeReview {
  entry: CodeEntry;
  diff: CodeDiff;
}
