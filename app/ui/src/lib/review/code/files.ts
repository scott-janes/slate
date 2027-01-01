// How a code review names a changed file: its folder and name apart, and
// the letter, word and colour of what happened to it.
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

export const statusOf = (file: CodeFile) => STATUS[file.status];
