// The grill keys, one table for BOARD's answer split and WRITE's grill form
// so the two can't drift apart. Off the answer box (normal): `]q` `[q`
// move between questions, `i`/`a`/Enter go to the answer box, `l` opens up
// a folded (answered) question, `o` reopens a ticked question, `gn` copies
// "next", <esc> leaves. On it: Enter or <c-s>
// saves (Shift+Enter is a new line), <c-n>/<c-p> move, <esc> leaves it.
// Both: <c-s> save, <c-y> accept the suggestion, <c-c> ask Claude to
// rephrase. <c-cr> on a fully answered round sends the answers to
// the agent (when slate runs one).

export type GrillAction =
  | "next"
  | "prev"
  | "save"
  | "accept"
  | "rephrase"
  | "reopen"
  /** `l` (and <cr> in WRITE's form) on a folded, answered question: open it up. */
  | "expand"
  | "copy-next"
  /** <c-cr> on a fully answered round: the agent continues (the agent runner). */
  | "send-answers"
  | "answer"
  /** <esc> on the answer box: back to normal. */
  | "normal"
  /** <esc> off it. */
  | "leave";

/** What each action does; an action left out (or returning false) doesn't take its key. */
export type GrillHandlers = Partial<Record<GrillAction, () => boolean | void>>;

/** One grill key: as hints write it, its action, what it is called; `nav` ones show in the footer. */
export interface GrillKey {
  keys: string;
  action: GrillAction | "option";
  label: string;
  nav?: boolean;
}

/**
 * The grill keys off the answer box (`<c-n>`/`<c-p>` also move on it):
 * the footer shows the `nav` ones, the buttons and the grill menu the rest.
 */
export const GRILL_KEYS: GrillKey[] = [
  { keys: "]q", action: "next", label: "next", nav: true },
  { keys: "[q", action: "prev", label: "prev", nav: true },
  { keys: "1-3", action: "option", label: "pick an option", nav: true },
  { keys: "i", action: "answer", label: "answer", nav: true },
  { keys: "o", action: "reopen", label: "reopen", nav: true },
  { keys: "l", action: "expand", label: "open up an answered question" },
  { keys: "gn", action: "copy-next", label: "copy next", nav: true },
  { keys: "<c-s>", action: "save", label: "save" },
  { keys: "<c-y>", action: "accept", label: "accept suggestion" },
  { keys: "<c-c>", action: "rephrase", label: "rephrase" },
  { keys: "<c-cr>", action: "send-answers", label: "send answers" },
  { keys: "<esc>", action: "leave", label: "leave" },
];

/** The footer hints both views show, in order: [keys, label]. The buttons show the rest (save, accept, skip, rephrase). */
export const GRILL_NAV_HINTS: [string, string][] = GRILL_KEYS.filter((k) => k.nav).map((k) => [k.keys, k.label]);

/** The keys of `action`, as hints write them. */
export const grillKeysOf = (action: GrillAction) => GRILL_KEYS.find((k) => k.action === action)?.keys ?? "";

const CTRL: Record<string, GrillAction> = Object.fromEntries(
  GRILL_KEYS.flatMap((k) => {
    const m = /^<c-(\w)>$/.exec(k.keys);
    return m && k.action !== "option" ? [[m[1], k.action]] : [];
  }),
);
const SEQUENCES: Record<string, GrillAction> = Object.fromEntries(
  GRILL_KEYS.flatMap((k) => (/^[\]\[g][a-z]$/.test(k.keys) && k.action !== "option" ? [[k.keys, k.action]] : [])),
);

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
        case "l":
          return run("expand");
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
