// How a code review names a changed file: its folder and name apart, the
// letter, word and colour of what happened to it, its open comments, and why
// it has no diff.
import type { CodeFile } from "../../api";

export const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);
/** Its folder, with the slash; empty at the root. */
export const dirOf = (path: string) => path.slice(0, path.lastIndexOf("/") + 1);

const STATUS: Record<CodeFile["status"], { letter: string; label: string; color: string }> = {
  added: { letter: "A", label: "added", color: "var(--diff-add)" },
  modified: { letter: "M", label: "modified", color: "var(--diff-change)" },
  deleted: { letter: "D", label: "deleted", color: "var(--diff-del)" },
  renamed: { letter: "R", label: "renamed", color: "var(--chrome-accent)" },
};

/** "1 hunk", "2 hunks" */
export const many = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

/** "3 open comments, 1 a nit" */
export function openTitle({ open, blocking }: { open: number; blocking: number }): string {
  const nits = open - blocking;
  return `${many(open, "open comment")}${nits ? `, ${nits} ${nits === 1 ? "a nit" : "nits"}` : ""}`;
}

export const statusOf = (file: CodeFile) => STATUS[file.status];

const NO_TEXT = {
  binary: "A binary file: slate doesn't show it.",
  symlink: "A symlink: slate doesn't follow it.",
  submodule: "A submodule now at another commit.",
  "too-big": "Too big to show here.",
} as const;

/** What to say instead of a diff, when there is none. */
export function noteOf(file: CodeFile): string | null {
  if (file.no_text) return NO_TEXT[file.no_text];
  if (file.hunks.length) return null;
  if (file.status === "renamed") return "Renamed, with nothing in it changed.";
  if (file.status !== "modified") return "An empty file.";
  return "No line changed: only its mode or line endings.";
}
