// WRITE's frontmatter pills: what the header shows of a Page's frontmatter
// while the YAML is hidden (type, status, stage, project, priority), each a
// button whose menu changes it. Status and priority write through the core
// (`set_page`, as the Board does); the others reveal the YAML at their line.
import type { MenuItem } from "../actions";
import { frontmatterFields } from "../frontmatter";
import type { PageColumn, PageEdit } from "../types/board";

export type PillKey = "type" | "status" | "stage" | "project" | "priority";

export interface Pill {
  key: PillKey;
  /** The frontmatter word. */
  value: string;
  /** What the pill says. */
  label: string;
  /** Its 1-based line in the file; null when the Page doesn't name it (a Page card's default). */
  line: number | null;
  /** Not in the frontmatter: the default shown (To do, No priority). */
  unset?: boolean;
  /** Its menu sets it through the core (a Page card's status or priority). */
  settable: boolean;
}

/** The Board's columns, in order, as `status:` words and their names. */
export const STATUS_WORDS: { word: PageColumn; label: string }[] = [
  { word: "awaiting-you", label: "Awaiting you" },
  { word: "todo", label: "To do" },
  { word: "doing", label: "Doing" },
  { word: "blocked", label: "Blocked" },
  { word: "done", label: "Done" },
];

export const PRIORITIES = [1, 2, 3] as const;

const CARD_TYPES = ["plan", "spec", "ticket", "grill-round"];

/** The pills for a Page's text, in header order; none without frontmatter. */
export function pillsOf(text: string): Pill[] {
  const f = frontmatterFields(text);
  if (!Object.keys(f).length) return [];
  const type = f.type?.value;
  const round = type === "grill-round";
  const card = !!f.status || CARD_TYPES.includes(type ?? "");
  const pills: Pill[] = [];
  const add = (key: PillKey, label: (v: string) => string, settable: boolean) => {
    const at = f[key];
    if (at) pills.push({ key, value: at.value, label: label(at.value), line: at.line, settable });
  };
  add("type", (v) => v, false);
  if (f.status) add("status", (v) => STATUS_WORDS.find((s) => s.word === v)?.label ?? v, !round);
  else if (card && !round) pills.push({ key: "status", value: "todo", label: "To do", line: null, unset: true, settable: true });
  add("stage", (v) => v, false);
  add("project", (v) => v, false);
  if (f.priority) add("priority", (v) => `P${v}`, card && !round);
  else if (card && !round) pills.push({ key: "priority", value: "", label: "No priority", line: null, unset: true, settable: true });
  return pills;
}

/** What a pill's menu items do: set through the core, or show the YAML at a line. */
export interface PillActions {
  set: (edit: PageEdit) => void;
  edit: (line: number | null) => void;
}

/**
 * A pill's menu: a Page card's status (the five columns) or priority (1 to
 * 3) through the core, the current one greyed; then, as for every pill,
 * Edit in frontmatter. Menu-only items (no keys), in the `frontmatter-pill` menu.
 */
export function pillMenu(p: Pill, act: PillActions): MenuItem[] {
  const edit: MenuItem = { action: "frontmatter-pill.edit", label: "Edit in frontmatter", run: () => act.edit(p.line) };
  if (!p.settable) return [edit];
  const choices: MenuItem[] =
    p.key === "status"
      ? STATUS_WORDS.map((s) => ({
          action: "frontmatter-pill.status",
          label: s.label,
          disabled: !p.unset && s.word === p.value,
          run: () => act.set({ column: s.word }),
        }))
      : PRIORITIES.map((n) => ({
          action: "frontmatter-pill.priority",
          label: `Priority ${n}${n === 1 ? " (top)" : n === 3 ? " (low)" : ""}`,
          disabled: p.value === String(n),
          run: () => act.set({ priority: n }),
        }));
  return [...choices, { ...edit, separator: true }];
}
