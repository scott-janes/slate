import { describe as group, expect, it } from "vitest";
import { describe, toolName } from "./stream";

group("describe", () => {
  it("shows Claude's text, tool calls and the turn's result", () => {
    expect(describe(JSON.stringify({ type: "system", subtype: "init", session_id: "0f8e2c1a-5b7d", model: "opus" }))).toEqual([
      { kind: "info", text: "Session 0f8e2c1a · opus" },
    ]);
    expect(
      describe(
        JSON.stringify({
          type: "assistant",
          message: {
            content: [
              { type: "text", text: "Writing round 2.\n" },
              { type: "tool_use", name: "mcp__slate__write", input: { path: "plans/v1/grill/round-02.md" } },
            ],
          },
        }),
      ),
    ).toEqual([
      { kind: "text", text: "Writing round 2." },
      { kind: "tool", text: "slate write plans/v1/grill/round-02.md" },
    ]);
    expect(describe(JSON.stringify({ type: "user", message: { content: [] } }))).toEqual([]);
    expect(describe(JSON.stringify({ type: "result", is_error: false, duration_ms: 41_500, total_cost_usd: 0.123 }))).toEqual([
      { kind: "done", text: "Done in 42s · $0.12" },
    ]);
    expect(describe(JSON.stringify({ type: "result", is_error: true, result: "boom" }))).toEqual([
      { kind: "error", text: "Failed: boom" },
    ]);
  });

  it("shows OpenCode's text and anything else as it came", () => {
    expect(describe(JSON.stringify({ type: "text", part: { text: "hello" } }))).toEqual([{ kind: "text", text: "hello" }]);
    expect(describe("plain stderr line")).toEqual([{ kind: "raw", text: "plain stderr line" }]);
    expect(describe("")).toEqual([]);
  });

  it("shows T3 Code's `--wait --json` reply, and why it failed or waits", () => {
    expect(describe(JSON.stringify({ threadId: "mcp:42", runId: "run:1", status: "completed", reply: "Spec written.\n" }))).toEqual([
      { kind: "text", text: "Spec written." },
      { kind: "done", text: "Done" },
    ]);
    expect(describe(JSON.stringify({ threadId: "mcp:42", status: "failed", error: "provider exited", reply: null }))).toEqual([
      { kind: "error", text: "Failed: provider exited" },
    ]);
    expect(describe(JSON.stringify({ threadId: "mcp:42", status: "waiting" }))).toEqual([
      { kind: "info", text: "Waiting for an answer: open the thread in T3 Code" },
    ]);
    // A completed run that said nothing is just done; live mode's plain lines come through untouched.
    expect(describe(JSON.stringify({ threadId: "mcp:42", status: "completed", reply: null }))).toEqual([{ kind: "done", text: "Done" }]);
    expect(describe("the agent wrote a line")).toEqual([{ kind: "raw", text: "the agent wrote a line" }]);
  });

  it("makes a T3 run's thread link a link, and its waiting and stopped lines notices", () => {
    expect(describe("Open in T3 Code: https://app.t3.codes/threads/p/mcp%3A1")).toEqual([
      { kind: "link", text: "Open in T3 Code", url: "https://app.t3.codes/threads/p/mcp%3A1" },
    ]);
    expect(describe("T3 Code is waiting on you: answer it in T3 Code")).toEqual([
      { kind: "info", text: "T3 Code is waiting on you: answer it in T3 Code" },
    ]);
    expect(describe("Stopped following: the turn keeps running in T3 Code, stop it there")).toEqual([
      { kind: "info", text: "Stopped following: the turn keeps running in T3 Code, stop it there" },
    ]);
  });

  it("names MCP tools by server and tool", () => {
    expect(toolName("mcp__slate__wait_for_answers")).toBe("slate wait_for_answers");
    expect(toolName("Read")).toBe("Read");
  });
});
