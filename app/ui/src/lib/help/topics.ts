/// <reference types="vite/client" />
// Help's topics: the markdown in the slate repo's `docs/help/` (bundled
// into the app with `?raw`, so Help works offline), in file-name order.
// A topic's id is its file name without the number and `.md`
// (`02-modes-and-keys.md` is `modes-and-keys`); its title is its `# `
// heading; its headings (`##`, `###`) make the on-page table of contents.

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

/** The bundled topics. */
export const TOPICS: HelpTopic[] = topicsOf(FILES);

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
