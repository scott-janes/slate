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

  it("names MCP tools by server and tool", () => {
    expect(toolName("mcp__slate__wait_for_answers")).toBe("slate wait_for_answers");
    expect(toolName("Read")).toBe("Read");
  });
});
