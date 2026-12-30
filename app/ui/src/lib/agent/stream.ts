// An agent's output lines as the Agent panel shows them. Claude Code's
// stream-json messages (`system` init, `assistant` text and tool calls,
// the turn's `result`) become short readable lines; OpenCode's `--format
// json` events show their text; T3 Code's `--wait --json` reply is one
// JSON line with its `threadId`; anything else shows as it came.

export type OutputKind = "text" | "tool" | "done" | "error" | "info" | "raw" | "link";

export interface OutputLine {
  kind: OutputKind;
  text: string;
  /** A `link` line's address. */
  url?: string;
}

/** The line slate adds for a live T3 run (its poller): the thread's page. */
const T3_THREAD = /^Open in T3 Code: (https?:\/\/\S+)$/;
/** The lines slate adds while T3 Code asks the user something, and when
 * Stop leaves a T3 turn running (its CLI can't stop one). */
const T3_NOTICES = [
  "T3 Code is waiting on you: answer it in T3 Code",
  "Stopped following: the turn keeps running in T3 Code, stop it there",
];

/** A tool call's name without the MCP prefix: `mcp__slate__write` → `slate write`. */
export function toolName(name: string): string {
  const m = /^mcp__([^_]+(?:_[^_]+)*)__(.+)$/.exec(name);
  return m ? `${m[1]} ${m[2]}` : name;
}

/** What a tool call was about: its path or pattern, when it has one.
 * Saved transcripts use the same rule (slate-core's `transcript::tool_target`). */
function toolTarget(input: Record<string, unknown> | undefined): string {
  const v = input?.path ?? input?.file_path ?? input?.pattern ?? input?.question ?? "";
  return typeof v === "string" ? v : "";
}

/** A tool call as one line: `slate write plans/v1/plan.md`. */
export function toolLine(name: string, target: string | null): string {
  return `${toolName(name)}${target ? ` ${target}` : ""}`;
}

/** T3 Code's one JSON line (`t3 thread … --wait --json`): the reply, or
 * why the run failed or waits. Its live mode streams plain message lines,
 * which need no parsing. */
function t3Lines(msg: Record<string, unknown>): OutputLine[] {
  const status = typeof msg.status === "string" ? msg.status : "";
  if (status === "failed") return [{ kind: "error", text: `Failed: ${String(msg.error ?? "T3 Code stopped the run")}` }];
  if (status === "waiting" || status === "needs-input")
    return [{ kind: "info", text: "Waiting for an answer: open the thread in T3 Code" }];
  const reply = typeof msg.reply === "string" ? msg.reply.trim() : "";
  return reply ? [{ kind: "text", text: reply }, { kind: "done", text: "Done" }] : [{ kind: "done", text: "Done" }];
}

/** The lines one line of output shows as (none for messages that say nothing to a person). */
export function describe(line: string): OutputLine[] {
  const link = T3_THREAD.exec(line);
  if (link) return [{ kind: "link", text: "Open in T3 Code", url: link[1] }];
  if (T3_NOTICES.includes(line)) return [{ kind: "info", text: line }];
  let msg: Record<string, unknown>;
  try {
    const parsed: unknown = JSON.parse(line);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return [{ kind: "raw", text: line }];
    msg = parsed as Record<string, unknown>;
  } catch {
    return line.trim() ? [{ kind: "raw", text: line }] : [];
  }
  if (typeof msg.threadId === "string") return t3Lines(msg);
  switch (msg.type) {
    case "system":
      return msg.subtype === "init"
        ? [{ kind: "info", text: `Session ${String(msg.session_id ?? "").slice(0, 8)} · ${String(msg.model ?? "")}`.trim() }]
        : [];
    case "assistant": {
      const content = (msg.message as { content?: unknown[] } | undefined)?.content ?? [];
      return content.flatMap((c): OutputLine[] => {
        const block = c as { type?: string; text?: string; name?: string; input?: Record<string, unknown> };
        if (block.type === "text" && block.text?.trim()) return [{ kind: "text", text: block.text.trim() }];
        if (block.type === "tool_use" && block.name) {
          return [{ kind: "tool", text: toolLine(block.name, toolTarget(block.input)) }];
        }
        return [];
      });
    }
    case "user":
      return [];
    case "result": {
      const secs = typeof msg.duration_ms === "number" ? ` in ${Math.round(msg.duration_ms / 1000)}s` : "";
      const cost = typeof msg.total_cost_usd === "number" ? ` · $${msg.total_cost_usd.toFixed(2)}` : "";
      return msg.is_error === true
        ? [{ kind: "error", text: `Failed${secs}: ${String(msg.result ?? msg.subtype ?? "")}` }]
        : [{ kind: "done", text: `Done${secs}${cost}` }];
    }
    default: {
      // OpenCode's events carry their text in `text` or `part.text`.
      const part = msg.part as { text?: string; type?: string; tool?: string } | undefined;
      const text = typeof msg.text === "string" ? msg.text : part?.text;
      if (typeof text === "string" && text.trim()) return [{ kind: "text", text: text.trim() }];
      if (part?.tool) return [{ kind: "tool", text: toolName(part.tool) }];
      if (msg.type === "error") return [{ kind: "error", text: String(msg.message ?? msg.error ?? line) }];
      return [];
    }
  }
}
