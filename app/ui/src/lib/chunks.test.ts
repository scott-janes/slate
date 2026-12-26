import { describe, expect, it } from "vitest";
import { STARTUP_GROUPS, startupGroup } from "./chunks";

const pnpm = (pkg: string, file = "dist/index.js") => `/repo/app/node_modules/.pnpm/x@1/node_modules/${pkg}/${file}`;

describe("the build's start-up chunks", () => {
  it("put the editor, Svelte and markdown-it in chunks of their own, so no chunk passes Vite's 500 kB warning", () => {
    expect(startupGroup(pnpm("@codemirror/view"))).toBe("codemirror");
    expect(startupGroup(pnpm("@lezer/common"))).toBe("codemirror");
    expect(startupGroup(pnpm("@codemirror/lang-markdown"))).toBe("codemirror-markdown");
    expect(startupGroup(pnpm("@replit/codemirror-vim"))).toBe("vim");
    expect(startupGroup(pnpm("svelte", "src/internal/client/index.js"))).toBe("svelte");
    expect(startupGroup(pnpm("markdown-it", "lib/index.mjs"))).toBe("markdown-it");
    expect(STARTUP_GROUPS.map((g) => g.name)).toEqual(["svelte", "codemirror", "codemirror-markdown", "vim", "markdown-it"]);
  });

  it("leave what loads lazily alone: Mermaid, Shiki and the languages a code block loads", () => {
    for (const lazy of [pnpm("mermaid"), pnpm("@mermaid-js/core"), pnpm("shiki"), pnpm("@shikijs/core"), pnpm("@codemirror/lang-python"), pnpm("@lezer/python")])
      expect(startupGroup(lazy), lazy).toBeNull();
    expect(startupGroup("/repo/app/ui/src/lib/diagrams.ts")).toBeNull();
  });
});
