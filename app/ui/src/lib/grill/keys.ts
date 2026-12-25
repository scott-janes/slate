// The grill keys, one table for PLAN's answer split and WRITE's grill form
// so the two can't drift apart. Off the answer box (normal): `]q` `[q`
// move between questions, `i`/`a`/Enter go to the answer box, `o` reopens a
// ticked question, `gn` copies "next", <esc> leaves. On it: Enter or <c-s>
// saves (Shift+Enter is a new line), <c-n>/<c-p> move, <esc> leaves it.
// Both: <c-s> save, <c-y> accept the suggestion, <c-c> ask Claude to
// rephrase. <c-enter> on a fully answered round sends the answers to
// the agent (when slate runs one).

export type GrillAction =
  | "next"
  | "prev"
  | "save"
  | "accept"
  | "rephrase"
  | "reopen"
  | "copy-next"
  /** <c-enter> on a fully answered round: the agent continues (the agent runner). */
  | "send-answers"
  | "answer"
  /** <esc> on the answer box: back to normal. */
  | "normal"
  /** <esc> off it. */
  | "leave";

/** What each action does; an action left out (or returning false) doesn't take its key. */
export type GrillHandlers = Partial<Record<GrillAction, () => boolean | void>>;

/** The footer hints both views show, in order: [keys, label]. The buttons show the rest (save, accept, skip, rephrase). */
export const GRILL_NAV_HINTS: [string, string][] = [
  ["]q", "next"],
  ["[q", "prev"],
  ["1-3", "pick an option"],
  ["i", "answer"],
  ["o", "reopen"],
  ["gn", "copy next"],
];

const CTRL: Record<string, GrillAction> = { s: "save", y: "accept", c: "rephrase" };
const SEQUENCES: Record<string, GrillAction> = { "]q": "next", "[q": "prev", gn: "copy-next" };

/** The grill keys over `handlers`, with their own pending `]` `[` `g`; `pick` takes 1–9 (an option of the question in hand). */
export function grillKeys(handlers: () => GrillHandlers, pick: (n: number) => boolean = () => false) {
  let pending: string | null = null;

  const run = (action: GrillAction | undefined) => {
    const handler = action ? handlers()[action] : undefined;
    return !!handler && handler() !== false;
  };

  return {
    /** A key off the answer box; true if taken. */
    normal(e: KeyboardEvent): boolean {
      if (e.metaKey || e.altKey) return false;
      if (e.ctrlKey && e.key === "Enter") return run("send-answers");
      if (e.ctrlKey) {
        pending = null;
        return run(CTRL[e.key]);
      }
      if (pending) {
        const sequence = pending + e.key;
        pending = null;
        run(SEQUENCES[sequence]);
        return true;
      }
      if (/^[1-9]$/.test(e.key)) return pick(Number(e.key));
      switch (e.key) {
        case "]":
        case "[":
        case "g":
          pending = e.key;
          return true;
        case "i":
        case "a":
        case "Enter":
          return run("answer");
        case "o":
          return run("reopen");
        case "Escape":
          return run("leave");
      }
      return false;
    },
    /** A key on the answer box; true if taken (the caller prevents its default). */
    line(e: KeyboardEvent): boolean {
      if (e.metaKey || e.altKey) return false;
      if (e.ctrlKey && e.key === "Enter") return run("send-answers");
      if (e.ctrlKey) {
        if (e.key === "n") return run("next");
        if (e.key === "p") return run("prev");
        return run(CTRL[e.key]);
      }
      if (e.key === "Enter" && !e.shiftKey) return run("save");
      if (e.key === "Escape") return run("normal");
      return false;
    },
  };
}
