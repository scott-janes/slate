// The picker's sources: Pages (the quick switcher, and open/recent Pages),
// full-text search, slate's commands (the palette) and templates ("New
// from template").
import type { SearchResults, Template } from "../api";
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

/** Every slate action that is built (one not built yet isn't listed), with its keys; no preview. */
export function commandSource(commands: () => Command[]): PickerSource {
  const byId = () => new Map(commands().map((c) => [c.id, c]));
  return fuzzySource({
    title: "Commands",
    noun: "commands",
    placeholder: "Command…",
    empty: "No commands match.",
    items: () =>
      commands()
        .filter((c) => c.ready)
        .map((c) => ({ id: c.id, text: c.label, keys: c.keys })),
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

/**
 * Full-text search (`SPC f g`): slate-core finds the Pages; each lists with
 * the line that best shows the match, its words marked, and previews at that
 * line. One source per window keeps its query and selection for `SPC f r`.
 */
export function searchSource(spec: {
  search: (query: string) => Promise<SearchResults>;
  read: (path: string) => Promise<string>;
  open: (path: string, line: number, how: OpenHow) => void;
  openList?: (paths: string[]) => void;
}): PickerSource {
  /** The last hits by path: the line and words to preview and open at. */
  let shown = new Map<string, { line: number; words: string[] }>();
  const { openList } = spec;
  return {
    title: "Search all Pages",
    noun: "Pages",
    placeholder: 'Words, "a phrase", -word, title:, path:…',
    empty: (query) => (query.trim() ? "No Pages match." : 'Type to search every Page: words, "a phrase", -word, title:, path:'),
    memory: { query: "", active: 0 },
    async results(query) {
      if (!query.trim()) {
        shown = new Map();
        return { results: [], total: 0 };
      }
      const found = await spec.search(query);
      shown = new Map(
        found.hits.map((h) => {
          const chars = Array.from(h.snippet);
          const words = [...new Set(h.ranges.map(([from, to]) => chars.slice(from, to).join("").toLowerCase()))];
          return [h.path, { line: h.line, words }];
        }),
      );
      return {
        results: found.hits.map((h) => ({
          item: { id: h.path, text: h.path, detail: `line ${h.line}`, snippet: { text: h.snippet, ranges: h.ranges } },
          positions: [],
        })),
        total: found.total,
      };
    },
    async preview(item) {
      const hit = shown.get(item.id);
      const markdown = await spec.read(item.id);
      return hit ? { title: `${item.id}:${hit.line}`, markdown, line: hit.line, words: hit.words } : { title: item.id, markdown };
    },
    open: (item, how) => spec.open(item.id, shown.get(item.id)?.line ?? 1, how),
    openList: openList && ((items) => openList(items.map((i) => i.id))),
  };
}

/** `text` in parts, those in `ranges` (`[from, to)` in code points) marked as matches. */
export function rangeParts(text: string, ranges: [number, number][]): { text: string; match: boolean }[] {
  const chars = Array.from(text);
  const parts: { text: string; match: boolean }[] = [];
  let at = 0;
  for (const [from, to] of [...ranges].sort((a, b) => a[0] - b[0])) {
    if (from < at) continue;
    if (from > at) parts.push({ text: chars.slice(at, from).join(""), match: false });
    parts.push({ text: chars.slice(from, to).join(""), match: true });
    at = to;
  }
  if (at < chars.length) parts.push({ text: chars.slice(at).join(""), match: false });
  return parts;
}
