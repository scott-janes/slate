// WRITE's frontmatter pills: what the header shows of a Page's frontmatter
// while the YAML is hidden (type, status, stage, project, priority), each a
// button whose menu changes it. Status and priority write through the core
// (`set_page`, as the Board does), type and stage too (`set_page_type`,
// `set_page_stage`: that line only); the project pill runs Move to project
// where a Page can move (a plan.md, or a Page in the Inbox). Every menu
// ends with Edit in frontmatter (the YAML at its line). The stage pill
// hides while the stage is its default, `draft`.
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
  /** Its 1-based line in the file; null when the Page doesn't name it (a card's default). */
  line: number | null;
  /** Not in the frontmatter: the default shown (To do, No priority). */
  unset?: boolean;
  /** Its menu sets it through the core (or, for the project, moves the Page). */
  settable: boolean;
  /** The stage pill's choices: its type's lifecycle. */
  choices?: readonly string[];
}

/** Whether Move to project can move the Page: a plan.md (with its folder) or a Page in the Inbox. */
export const movable = (path: string) => path.endsWith("/plan.md") || /^[iI]nbox\//.test(path);

/** A Page's type as slate-core reads it (`status::kind`): `type:`, a template's `page_type:`, else a plan.md is a plan. */
function kindOf(f: ReturnType<typeof frontmatterFields>, path: string): string | undefined {
  const type = f.type?.value;
  if (type === "template") return f.page_type?.value;
  return type ?? (path === "plan.md" || path.endsWith("/plan.md") ? "plan" : undefined);
}

/** The types the type pill offers (slate-core `lifecycle::PAGE_TYPES`). */
export const PAGE_TYPES = ["plan", "spec", "ticket", "note"] as const;

/** A type's lifecycle, the stage pill's choices (slate-core `lifecycle::stages_of`): the first is the default. */
export function stagesOf(kind: string | undefined): readonly string[] {
  return kind === "plan" ? ["draft", "grilling", "grilled", "specced"] : kind === "spec" ? ["draft", "ready"] : [];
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

/** The pills for a Page's text (at `path`), in header order; none without frontmatter. */
export function pillsOf(text: string, path = ""): Pill[] {
  const f = frontmatterFields(text);
  if (!Object.keys(f).length) return [];
  const type = f.type?.value;
  const round = type === "grill-round";
  const card = !!f.status || CARD_TYPES.includes(type ?? "");
  const pills: Pill[] = [];
  const add = (key: PillKey, label: (v: string) => string, settable: boolean, choices?: readonly string[]) => {
    const at = f[key];
    if (at) pills.push({ key, value: at.value, label: label(at.value), line: at.line, settable, ...(choices && { choices }) });
  };
  // A grill round's or an ADR's type isn't the header's to change.
  add("type", (v) => v, PAGE_TYPES.some((t) => t === type));
  if (f.status) add("status", (v) => STATUS_WORDS.find((s) => s.word === v)?.label ?? v, !round);
  else if (card && !round) pills.push({ key: "status", value: "todo", label: "To do", line: null, unset: true, settable: true });
  const stages = stagesOf(kindOf(f, path));
  // At its default (`draft`) the stage says nothing: hidden.
  if (!stages.length || f.stage?.value !== stages[0]) add("stage", (v) => v, stages.length > 0, stages);
  add("project", (v) => v, movable(path));
  if (f.priority) add("priority", (v) => `P${v}`, card && !round);
  else if (card && !round) pills.push({ key: "priority", value: "", label: "No priority", line: null, unset: true, settable: true });
  return pills;
}

/** What a pill's menu items do: set through the core, move the Page, or show the YAML at a line. */
export interface PillActions {
  set: (edit: PageEdit) => void;
  setType: (kind: string) => void;
  setStage: (stage: string) => void;
  /** Move to project (the project pill). */
  move: () => void;
  edit: (line: number | null) => void;
}

/**
 * A pill's menu: a card's status (the five columns) or priority (1 to 3),
 * the type (plan, spec, ticket, note) or the stage (the type's lifecycle)
 * through the core, the current one greyed; the project's Move to
 * project; then, as for every pill, Edit in frontmatter. Menu-only items
 * (no keys), in the `frontmatter-pill` menu.
 */
export function pillMenu(p: Pill, act: PillActions): MenuItem[] {
  const edit: MenuItem = { action: "frontmatter-pill.edit", label: "Edit in frontmatter", run: () => act.edit(p.line) };
  if (!p.settable) return [edit];
  const choices: MenuItem[] =
    p.key === "type"
      ? PAGE_TYPES.map((t) => ({ action: "frontmatter-pill.type", label: t, disabled: t === p.value, run: () => act.setType(t) }))
      : p.key === "stage"
        ? (p.choices ?? []).map((s) => ({ action: "frontmatter-pill.stage", label: s, disabled: s === p.value, run: () => act.setStage(s) }))
        : p.key === "project"
          ? [{ action: "frontmatter-pill.move", label: "Move to project…", run: () => act.move() }]
          : p.key === "status"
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
