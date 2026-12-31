/// <reference types="vite/client" />
// Help's topics: the markdown in the slate repo's `docs/help/` (bundled
// into the app with `?raw`, so Help works offline), in file-name order.
// A topic's id is its file name without the number and `.md`
// (`02-modes-and-keys.md` is `modes-and-keys`); its title is its `# `
// heading; its headings (`##`, `###`) make the on-page table of contents.

import { keysHere } from "../platform";

const FILES = import.meta.glob("../../../../../docs/help/*.md", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

export interface HelpHeading {
  level: 2 | 3;
  text: string;
  /** The heading's element id in the rendered topic. */
  id: string;
}

export interface HelpTopic {
  id: string;
  /** The file name, e.g. `02-modes-and-keys.md` (links between topics use it). */
  file: string;
  title: string;
  text: string;
  headings: HelpHeading[];
}

/** A heading's text as an element id: lower case, runs of anything else one `-`. */
export function headingId(text: string): string {
  return text
    .toLowerCase()
    .replace(/[`*_]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

/** The `##` and `###` headings outside code blocks, in order. */
export function headingsOf(text: string): HelpHeading[] {
  const out: HelpHeading[] = [];
  let fenced = false;
  for (const line of text.split("\n")) {
    if (line.startsWith("```")) fenced = !fenced;
    const m = !fenced && /^(#{2,3}) (.+)$/.exec(line);
    if (m) {
      const label = m[2].replace(/`/g, "").trim();
      out.push({ level: m[1].length as 2 | 3, text: label, id: headingId(label) });
    }
  }
  return out;
}

/** Makes topics from `{ path: text }` (any folder), ordered by file name. */
export function topicsOf(files: Record<string, string>): HelpTopic[] {
  return Object.entries(files)
    .map(([path, text]) => {
      const file = path.slice(path.lastIndexOf("/") + 1);
      return {
        file,
        id: file.replace(/^\d+-/, "").replace(/\.md$/, ""),
        title: /^# (.+)$/m.exec(text)?.[1].trim() ?? file,
        text,
        headings: headingsOf(text),
      };
    })
    .sort((a, b) => a.file.localeCompare(b.file));
}

/** The bundled topics, their keys as this system writes them. */
export const TOPICS: HelpTopic[] = topicsOf(Object.fromEntries(Object.entries(FILES).map(([path, text]) => [path, keysHere(text)])));

/**
 * Topics that went (TICK-037 rewrote Help), by their old id, and the topic
 * each one's content went to: an old id, or a link to its old file, opens
 * that topic instead.
 */
export const MOVED: Record<string, string> = {
  "getting-started": "start-here",
  "modes-and-keys": "reference-keys",
  "from-idea-to-done": "your-first-plan",
  "a-day-with-slate": "your-first-plan",
  "board-and-cards": "the-board",
  "todos-and-today": "today-and-capture",
  "links-and-copy-for-claude": "pages-cards-and-spaces",
  settings: "reference-settings-and-files",
  "driving-from-claude": "reference-extras",
  agents: "running-agents",
  sessions: "running-agents",
  "history-and-review": "review-and-history",
  insights: "reference-extras",
};

/** The topic `idOrFile` names: a topic's id or file name, or (through `moved`) one that went. */
export function findTopic(topics: HelpTopic[], idOrFile: string, moved: Record<string, string> = MOVED): HelpTopic | undefined {
  const id = idOrFile.replace(/^\d+-/, "").replace(/\.md$/, "");
  return topics.find((t) => t.id === id || t.file === idOrFile) ?? topics.find((t) => t.id === moved[id]);
}

export interface HelpHit {
  topic: HelpTopic;
  /** The first matching line (or the title), as plain text. */
  snippet: string;
}

/**
 * The topics matching `query` (every word, any case, in the title or text),
 * title matches first; each with the first line that matches.
 */
export function searchHelp(topics: HelpTopic[], query: string): HelpHit[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const plain = (line: string) => line.replace(/[#*`|>[\]]/g, "").replace(/\s+/g, " ").trim();
  const hits: (HelpHit & { rank: number })[] = [];
  for (const topic of topics) {
    const all = `${topic.title}\n${topic.text}`.toLowerCase();
    if (!words.every((w) => all.includes(w))) continue;
    const inTitle = words.every((w) => topic.title.toLowerCase().includes(w));
    const lines = topic.text.split("\n").slice(1);
    const line =
      lines.find((l) => words.every((w) => l.toLowerCase().includes(w))) ??
      lines.find((l) => words.some((w) => l.toLowerCase().includes(w)));
    hits.push({ topic, snippet: line ? plain(line) : topic.title, rank: inTitle ? 0 : 1 });
  }
  return hits.sort((a, b) => a.rank - b.rank).map(({ topic, snippet }) => ({ topic, snippet }));
}
