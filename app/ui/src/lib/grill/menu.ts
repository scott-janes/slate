// A grill question's right-click menu: accept, skip, rephrase, reopen and
// save, each with its key, running the same action the key does (the
// view's `grillControls`).
import type { MenuItem } from "../actions";
import type { Question } from "../api";
import { type GrillAction, grillKeysOf } from "./keys";

const ITEMS: { action: GrillAction; label: string }[] = [
  { action: "accept", label: "Accept suggestion" },
  { action: "next", label: "Skip" },
  { action: "rephrase", label: "Ask Claude to rephrase" },
  { action: "reopen", label: "Reopen" },
  { action: "save", label: "Save answer" },
];

/** The menu for `question` (the one in hand); `run` is the view's `controls.run`. */
export function grillMenu(question: Question, run: (action: GrillAction) => void): MenuItem[] {
  const open = question.state === "open";
  const disabled: Partial<Record<GrillAction, boolean>> = {
    accept: !open || !question.suggestion,
    rephrase: !open || !!question.rephrase,
    reopen: open,
    save: !open,
  };
  return ITEMS.map(({ action, label }) => ({
    action: `grill.${action}`,
    label,
    keys: grillKeysOf(action),
    disabled: disabled[action] ?? false,
    run: () => run(action),
  }));
}
