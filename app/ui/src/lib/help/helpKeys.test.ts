// Help names only keys slate has (TICK-037): every key and `SPC …` written
// in `docs/help/` is one the action registry (`lib/actions.ts`, read from
// the tables the keys run from) has, written the way its hints write it;
// Reference: keys names every key the registry has; each feature page keeps
// to five keys; every link between topics lands; and no page names the
// author's machine.
import { describe, expect, it } from "vitest";
import { defaultSettings, fakeCatalog } from "../../test-fakes";
import { allActions } from "../actions";
import { leaderLabels } from "../leader";
import { TOPICS, type HelpTopic, headingId } from "./topics";

/**
 * Keys Help may name that aren't slate's own, so no table of slate's has
 * them: Vim's (the editor is Vim), the picker's (Telescope's), and macOS's.
 */
const NOT_SLATES: Record<string, string> = {
  V: "Vim: visual line",
  gg: "Vim: the first line",
  sa: "Vim: surround",
  J: "Vim: move lines down (visual)",
  K: "Vim: move lines up (visual)",
  "<c-d>": "Vim and the picker: scroll down",
  "<c-u>": "Vim and the picker: scroll up",
  "<tab>": "the picker: mark; capture: Todo or Note",
  "<c-q>": "the picker: the marked Pages as the Buffers list",
  "⌘V": "macOS: paste",
  "⌘I": "a code review's comment box: Nit",
  "<c-x>": "Words: how a Control key is written",
  "⌘": "Words: the Command key",
};

/** Code spans that look like keys but aren't: a path, a wiki link's start, the GitHub CLI, a name's suffix. */
const NOT_KEYS = new Set(["~/", "[[", "gh", "-2", "-3"]);

const SHOWN: Record<string, string> = { Escape: "<esc>", Enter: "<cr>", "⌃C": "<c-c>" };

/** One registry key string as the single keys it stands for (`h/l` → `h`, `l`; `1-6` → `1` … `6`). */
function keysOf(written: string): string[] {
  if (written.startsWith("SPC ")) return [written];
  if (/^Arrow/.test(written)) return [];
  return written
    .split(/(?<=\S)\/(?=\S)| +/)
    .flatMap((k) => {
      const range = /^(\d)-(\d)$/.exec(k);
      if (range) return Array.from({ length: +range[2] - +range[1] + 1 }, (_, i) => String(+range[1] + i));
      return [SHOWN[k] ?? k];
    })
    .filter(Boolean);
}

/** Every key the registry has. */
const registry = new Set(allActions(leaderLabels(fakeCatalog()), defaultSettings().keys).flatMap((a) => a.keys.flatMap(keysOf)));

/** The code spans of `text` outside fenced blocks (a fence ends at one as long as it), with their line numbers. */
function spans(text: string): { span: string; line: number }[] {
  let fence: string | null = null;
  return text.split("\n").flatMap((line, i) => {
    const f = /^\s*(`{3,})/.exec(line)?.[1];
    if (f && (fence === null || f.length >= fence.length)) {
      fence = fence === null ? f : null;
      return [];
    }
    if (fence !== null) return [];
    return [...line.matchAll(/(`+)(.+?)\1/g)].map((m) => ({ span: m[2].trim(), line: i + 1 })).filter(({ span }) => !/^`*$/.test(span));
  });
}

/** The key a code span names (as Help writes it), or null when it isn't one. */
function keyIn(span: string): string | null {
  if (NOT_KEYS.has(span)) return null;
  if (/^SPC( \S+)+$/.test(span)) return span;
  if (/^<(cr|esc|tab|bs|space|[cC]-[^>]+)>$/.test(span)) return span;
  if (/^[⌘⌃⇧⌥]+\S+$/.test(span)) return span;
  if (/^F\d{1,2}$/.test(span)) return span;
  if (/^\S{1,2}$/.test(span)) return span;
  return null;
}

/** Each key a topic names: `file:line key`. */
const keysIn = (topic: HelpTopic) =>
  spans(topic.text).flatMap(({ span, line }) => {
    const key = keyIn(span);
    return key ? [{ key, at: `${topic.file}:${line}` }] : [];
  });

const reference = TOPICS.find((t) => t.id === "reference-keys")!;
const FEATURES = ["pages-cards-and-spaces", "the-board", "grill-rounds", "today-and-capture", "the-sw-skills", "running-agents", "review-and-history", "search"];

describe("the keys Help names", () => {
  it("reads keys the way Help writes them", () => {
    expect(["SPC f f", "<c-s>", "⌘⇧P", "F1", "gd", ">", "/", "1"].map(keyIn)).toEqual(["SPC f f", "<c-s>", "⌘⇧P", "F1", "gd", ">", "/", "1"]);
    expect(["make install", "status:", "/sw:grill", "todo.md", "~/", "<slug>", "<prompt>"].map(keyIn)).toEqual([null, null, null, null, null, null, null]);
    expect(spans("a `x` b\n````md\n```\n`no`\n```\n````\n`` ` `` `y`")).toEqual([
      { span: "x", line: 1 },
      { span: "y", line: 7 },
    ]);
    expect(keysOf("h/l")).toEqual(["h", "l"]);
    expect(keysOf("<c-j>/<c-k>")).toEqual(["<c-j>", "<c-k>"]);
    expect(keysOf("1-3")).toEqual(["1", "2", "3"]);
    expect(keysOf("[ ]")).toEqual(["[", "]"]);
    expect(keysOf("/")).toEqual(["/"]);
    expect(keysOf("SPC g d")).toEqual(["SPC g d"]);
    expect(keysOf("Escape")).toEqual(["<esc>"]);
  });

  it("are each a key slate has (or Vim's, the picker's or macOS's, named above); SPC y names the Copy group", () => {
    const group = (key: string) => key.startsWith("SPC ") && [...registry].some((k) => k.startsWith(`${key} `));
    const unknown = TOPICS.flatMap(keysIn).filter(({ key }) => !registry.has(key) && !(key in NOT_SLATES) && !group(key));
    expect(unknown.map(({ key, at }) => `${at} ${key}`)).toEqual([]);
  });

  it("use Mac glyphs only for the global ⌘ shortcuts; every other key is in vim notation", () => {
    const glyphs = TOPICS.flatMap((t) =>
      spans(t.text).flatMap(({ span, line }) => (/[⌃⌥⇧↩⌫]/.test(span) && !span.startsWith("⌘") ? [`${t.file}:${line} ${span}`] : [])),
    );
    const words = TOPICS.flatMap((t) =>
      t.text.split("\n").flatMap((l, i) => (/\b(Ctrl|Control-|Option-)|[⌃⌥]/.test(l) ? [`${t.file}:${i + 1}`] : [])),
    );
    expect([...glyphs, ...words]).toEqual([]);
  });

  it("are written as the hints write them: <c-s>, never ctrl-s or <C-s>; ⌘↩, never ⌘↵", () => {
    const wrong = TOPICS.flatMap((t) =>
      spans(t.text).flatMap(({ span, line }) => (/ctrl[-+]|<C-|Ctrl|⌘↵/.test(span) ? [`${t.file}:${line} ${span}`] : [])),
    );
    expect(wrong).toEqual([]);
  });

  it("Reference: keys names every key slate has", () => {
    const named = new Set(keysIn(reference).map(({ key }) => key));
    expect([...registry].filter((k) => !named.has(k)).sort()).toEqual([]);
  });

  it("each feature page names at most five keys; the rest are in Reference: keys", () => {
    const over = FEATURES.map((id) => TOPICS.find((t) => t.id === id)!).flatMap((t) => {
      const keys = [...new Set(keysIn(t).map(({ key }) => key))];
      return keys.length > 5 ? [`${t.file}: ${keys.join(" ")}`] : [];
    });
    expect(over).toEqual([]);
  });
});

describe("Help's links and words", () => {
  it("every link to a topic names one there is, and its #heading one the topic has", () => {
    const broken = TOPICS.flatMap((t) =>
      [...t.text.matchAll(/\]\(([^)\s]+\.md)(?:#([^)\s]+))?\)/g)].flatMap(([, file, anchor]) => {
        const to = TOPICS.find((x) => x.file === file);
        if (!to) return [`${t.file} → ${file}`];
        if (anchor && !to.headings.some((h) => h.id === anchor)) return [`${t.file} → ${file}#${anchor}`];
        return [];
      }),
    );
    expect(broken).toEqual([]);
  });

  it("no page names the author's machine", () => {
    const personal = TOPICS.flatMap((t) =>
      t.text.split("\n").flatMap((l, i) => (/git\/personal|\/Users\/scott/.test(l) ? [`${t.file}:${i + 1}`] : [])),
    );
    expect(personal).toEqual([]);
  });

  it("Words defines slate's terms and its key notation", () => {
    const words = TOPICS.find((t) => t.id === "words")!;
    const terms = ["Space", "Page", "card", "task", "checklist line", "status", "stage", "plan", "spec", "ticket", "grill", "grill round", "Inbox", "No project", "uid", "backlink", "unlinked mention", "sw skills", "session", "leader"];
    const defined = (term: string) => new RegExp(`^\\*\\*${term}\\*\\*`, "im").test(words.text);
    expect(terms.filter((t) => !defined(t))).toEqual([]);
    for (const key of ["`<cr>`", "`<esc>`", "`<tab>`", "`<bs>`", "`SPC`", "`<c-x>`", "`⌘`", "NORMAL", "INSERT"]) expect(words.text).toContain(key);
  });

  it("Start here points at the Vim keybindings toggle, and Help says what NORMAL and INSERT are", () => {
    expect(TOPICS[0].text).toContain("Vim keybindings");
    expect(TOPICS[0].text).toContain("(15-words.md#normal-and-insert)");
    const words = TOPICS.find((t) => t.id === "words")!;
    expect(words.headings.map((h) => h.id)).toContain("normal-and-insert");
  });

  it("Start here fits on one screen of Help (the 1440×900 window: about 40 lines)", () => {
    const start = TOPICS[0];
    expect(start.id).toBe("start-here");
    expect(start.text.trimEnd().split("\n").length).toBeLessThanOrEqual(40);
  });

  it("names each heading once per page, so every #link lands on one place", () => {
    const twice = TOPICS.flatMap((t) => {
      const ids = t.headings.map((h) => h.id);
      return ids.filter((id, i) => ids.indexOf(id) !== i).map((id) => `${t.file}#${id}`);
    });
    expect(twice).toEqual([]);
    expect(headingId("Reference: keys")).toBe("reference-keys");
  });
});
