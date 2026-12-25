// The Copy actions for one window, all on the Page open in WRITE: Copy
// link (SPC y y, the palette) gives the Page a uid through the core if it
// has none (a core edit, so it shows in place), then copies its stable
// `slate://` link; Copy for Claude (SPC c) saves the Page, then copies the
// core's `/sw:` command for it. For an agent's context (as in Takuya
// Matsuyama's agentic Neovim setup): SPC y f copies `<absolute path>#L<n>`
// (`#L<a>-L<b>` for a visual selection), SPC y c the selected lines as a
// fenced block headed `<absolute path>:<a>-<b>`, its language from the
// file's extension.
import { type AppMode, api } from "./api";
import { message, type PageSession } from "./pageSession.svelte";

export interface CopyHost {
  session: Pick<PageSession, "coreEdit" | "flush" | "page">;
  space(): string | null;
  mode(): AppMode;
  /** Shows an error, or clears it with null. */
  report(error: string | null): void;
  /** Says what was copied. */
  notice(text: string): void;
  /** The Space's folder (absolute). */
  root(): string | null;
  /** The editor's selected lines (or the cursor's line) and their text; leaves visual mode. */
  takeSelection(): { from: number; to: number; visual: boolean; text: string } | null;
}

/** Fenced-code languages by file extension. */
const LANGUAGES: Record<string, string> = {
  md: "markdown",
  markdown: "markdown",
  ts: "ts",
  js: "js",
  rs: "rust",
  py: "python",
  sh: "sh",
  toml: "toml",
  json: "json",
  yaml: "yaml",
  yml: "yaml",
};

/** The fenced-code language for a file path, from its extension ("" if unknown). */
export function languageOf(path: string): string {
  const ext = /\.([^./]+)$/.exec(path)?.[1]?.toLowerCase() ?? "";
  return LANGUAGES[ext] ?? ext;
}

/** `text` fenced, the fence longer than any backtick run at a line start in it. */
export function fenced(text: string, lang: string): string {
  const longest = Math.max(0, ...Array.from(text.matchAll(/^ {0,3}(`{3,})/gm), (m) => m[1].length));
  const fence = "`".repeat(Math.max(3, longest + 1));
  return `${fence}${lang}\n${text}\n${fence}\n`;
}

export function createCopyActions(host: CopyHost) {
  /** The open Page, or null (and says so) when none is open in WRITE. */
  function pageToCopy(what: "link" | "for Claude" | "a reference" | "code"): { space: string; path: string } | null {
    const space = host.space();
    const path = host.session.page?.path;
    if (!space || !path) {
      host.report(`Open a Page to copy ${what === "link" ? "its link" : what === "for Claude" ? "it for Claude" : what}`);
      return null;
    }
    if (host.mode() !== "write") {
      host.report(`Copy ${what} works on the Page open in WRITE (SPC 1)`);
      return null;
    }
    return { space, path };
  }

  async function copied(text: string) {
    await api.setClipboardText(text);
    host.report(null);
    host.notice(`Copied: ${text}`);
  }

  /** A Page of this Space other than (or as well as) the open one: its link (adding its `uid:`), saved first if open. */
  async function linkOf(path: string) {
    const space = host.space();
    if (!space) return;
    try {
      const link = await host.session.coreEdit([path], () => api.copyLink(space, path));
      if (link !== undefined) await copied(link);
    } catch (e) {
      host.report(message(e));
    }
  }

  /** Copy for Claude on any Page of this Space (a card's, a row's). */
  async function forClaudeOf(path: string) {
    const space = host.space();
    if (!space) return;
    try {
      await host.session.flush();
      await copied(await api.forClaude(space, path));
    } catch (e) {
      host.report(message(e));
    }
  }

  return {
    linkOf,
    forClaudeOf,
    async copyLink() {
      const page = pageToCopy("link");
      if (!page) return;
      try {
        const link = await host.session.coreEdit([page.path], () => api.copyLink(page.space, page.path));
        if (link !== undefined) await copied(link);
      } catch (e) {
        host.report(message(e));
      }
    },

    /** SPC y f: `<absolute path>#L<line>`, or `#L<a>-L<b>` for a visual selection. */
    async copyFileRef() {
      const page = pageToCopy("a reference");
      const root = host.root();
      const lines = page && root ? host.takeSelection() : null;
      if (!page || !root || !lines) return;
      const at = lines.visual && lines.from !== lines.to ? `L${lines.from}-L${lines.to}` : `L${lines.from}`;
      try {
        await copied(`${root}/${page.path}#${at}`);
      } catch (e) {
        host.report(message(e));
      }
    },

    /** SPC y c: the selected lines (or the cursor's) fenced, headed `<absolute path>:<a>-<b>`. */
    async copyCode() {
      const page = pageToCopy("code");
      const root = host.root();
      const lines = page && root ? host.takeSelection() : null;
      if (!page || !root || !lines) return;
      const text = `${root}/${page.path}:${lines.from}-${lines.to}\n${fenced(lines.text, languageOf(page.path))}`;
      try {
        await api.setClipboardText(text);
        host.report(null);
        host.notice(`Copied lines ${lines.from}-${lines.to} as a code block`);
      } catch (e) {
        host.report(message(e));
      }
    },

    async copyForClaude() {
      const page = pageToCopy("for Claude");
      if (!page) return;
      try {
        await host.session.flush();
        await copied(await api.forClaude(page.space, page.path));
      } catch (e) {
        host.report(message(e));
      }
    },
  };
}
