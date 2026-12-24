// The picker's sources: Pages (the quick switcher, and open/recent Pages),
// slate's commands (the palette) and templates ("New from template").
import type { Template } from "../api";
import { fuzzyFilter } from "../fuzzy";
import { type OpenHow, type PickerSource, fuzzySource } from "./source";

/** Pages by Space-relative path, previewed from their text. */
export function pageSource(spec: {
  title: string;
  /** In the order to list them with an empty query. */
  pages: () => string[];
  read: (path: string) => Promise<string>;
  open: (path: string, how: OpenHow) => void;
  /** Opens the marked Pages (<c-q>) as the Buffers list. */
  openList?: (paths: string[]) => void;
}): PickerSource {
  const { openList } = spec;
  return fuzzySource({
    title: spec.title,
    noun: "Pages",
    placeholder: "Page name…",
    empty: "No Pages match.",
    items: () => spec.pages().map((path) => ({ id: path, text: path })),
    preview: async (item) => ({ title: item.id, markdown: await spec.read(item.id) }),
    open: (item, how) => spec.open(item.id, how),
    openList: openList && ((items) => openList(items.map((i) => i.id))),
  });
}

/** One of slate's actions, as the command palette lists it. */
export interface Command {
  id: string;
  label: string;
  /** Its keys as shown: `SPC f f`, `⌘P`. */
  keys: string[];
  /** Built (has a handler); otherwise it shows "not yet" and doesn't run. */
  ready: boolean;
  about?: string;
  run: () => void;
}

/** Every slate action; those not built yet are listed but can't run. */
export function commandSource(commands: () => Command[]): PickerSource {
  const byId = () => new Map(commands().map((c) => [c.id, c]));
  return fuzzySource({
    title: "Commands",
    noun: "commands",
    placeholder: "Command…",
    empty: "No commands match.",
    items: () =>
      commands().map((c) => ({
        id: c.id,
        text: c.label,
        detail: c.ready ? c.keys.join("  ") : "not yet",
        disabled: !c.ready,
      })),
    preview: (item) => {
      const c = byId().get(item.id);
      if (!c) return null;
      const keys = c.keys.length ? c.keys.join(" or ") : "no keys bound";
      return { title: c.label, text: `${c.about ?? c.label}\n\nKeys: ${keys}${c.ready ? "" : "\n\nNot built yet."}` };
    },
    open: (item) => byId().get(item.id)?.run(),
  });
}

/** The Space's templates, previewed from their text; choosing one asks for the new Page's title. */
export function templateSource(templates: () => Promise<Template[]>, choose: (template: Template) => void): PickerSource {
  let loaded: Promise<Template[]> | null = null;
  const all = () => (loaded ??= templates());
  return {
    title: "New from template",
    noun: "templates",
    placeholder: "Template…",
    empty: "No templates match.",
    async results(query) {
      const list = await all();
      const ranked = fuzzyFilter(list, query, (t) => t.name);
      return {
        results: ranked.map(({ item, positions }) => ({
          item: { id: item.name, text: item.name, detail: item.path ?? "built-in" },
          positions,
        })),
        total: list.length,
      };
    },
    async preview(item) {
      const t = (await all()).find((t) => t.name === item.id);
      return t ? { title: t.path ?? `${t.name} (built-in)`, markdown: t.text } : null;
    },
    open(item) {
      void all().then((list) => {
        const t = list.find((t) => t.name === item.id);
        if (t) choose(t);
      });
    },
  };
}
