// Integrity, the window's side: opening each Page of the fixture Space
// (app/tests/fixtures/space: CRLF lines, odd frontmatter, no trailing
// newline) in the editor and leaving it writes nothing back. The Rust side
// of opening a Space is app/src/app/tests/integrity.rs; MCP reads are
// app/tests/mcp_stdio/integrity.rs.
import { render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { SAVE_DELAY_MS } from "./lib/autosave";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: '<svg data-testid="diagram"></svg>' }) },
}));

const ROOT = "../../tests/fixtures/space/";
const PAGES: Record<string, string> = Object.fromEntries(
  Object.entries(import.meta.glob<string>("../../tests/fixtures/space/**/*.md", { query: "?raw", import: "default", eager: true })).map(([path, text]) => [path.slice(ROOT.length), text]),
);
/** The commands that change a Page. */
const WRITES = ["save_page", "toggle_task", "create_page", "move_page", "delete_page", "keep_conflict", "set_page", "set_card", "answer_grill"];

describe("opening a Page", () => {
  it("the fixture has its odd Pages", () => {
    expect(Object.keys(PAGES).length).toBeGreaterThanOrEqual(8);
    expect(Object.values(PAGES).some((t) => t.includes("\r\n"))).toBe(true);
  });

  it.each(Object.keys(PAGES))("%s, then leaving it, writes nothing", async (path) => {
    const backend = fakeBackend({ ...PAGES }, { page: path });
    render(App);

    await waitFor(() => expect(document.querySelector(".cm-content")).not.toBeNull());
    await new Promise((r) => setTimeout(r, SAVE_DELAY_MS * 2));

    expect(backend.of("read_page").map((c) => c.args.path)).toContain(path);
    expect(backend.calls.filter((c) => WRITES.includes(c.cmd))).toEqual([]);
    expect(backend.pages).toEqual(PAGES);
    expect(screen.queryByText("Edited")).toBeNull();
  });
});
