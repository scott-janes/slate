// What the grill keys do in a view of a round, one wiring for BOARD's answer
// split and WRITE's grill form: the actions over a `GrillRound` (move,
// save, accept, rephrase, reopen, Copy next), each ending in a view hook
// (where focus goes, what the notice says), and the grill keys over them
// (`keys.ts`). The palette runs the same actions on WRITE's form.
import { api } from "../api";
import { message } from "../pageSession.svelte";
import { type GrillAction, grillKeys } from "./keys";
import { planOfRound } from "./next";
import type { GrillRound, WriteResult } from "./round.svelte";

/** What a view does around the round's actions. */
export interface GrillView {
  /** The Space, its Pages and the round's Page, for Copy next. */
  space(): string;
  coreEdit<T>(paths: string[], run: () => Promise<T>): Promise<T | undefined>;
  pages(): readonly string[];
  path(): string;
  /** The question in hand moved: focus follows. */
  moved(): void;
  /** An answer or accept landed (or failed). */
  answered(result: WriteResult): void;
  /** A question was reopened: its old answer is now the draft. */
  reopened(): void;
  /** Focus the answer box of the question in hand. */
  focusAnswer(): void;
  /** Focus the view, off the answer box. */
  focusView(): void;
  /** `l` on a folded question: open it up; left out (one question at a time), the key isn't taken. */
  expand?(): boolean;
  /** <esc> off the answer box; left out, the key isn't taken. */
  leave?(): void;
  notice(text: string | null): void;
  report(error: string | null): void;
  /** "Send answers": the plan's agent session continues the grill; left out, <c-cr> isn't taken. */
  sendAnswers?(): void;
  /** An agent is already carrying on the round: Send answers (<c-cr> too) isn't offered. */
  carryingOn?(): boolean;
  /** 1–9 off the answer box: picks that option of the question in hand; false if it has none. */
  pick?(n: number): boolean;
}

export function grillControls(round: GrillRound, view: GrillView) {
  async function copyNext() {
    const space = view.space();
    const plan = planOfRound(view.path(), view.pages());
    try {
      // The sw grill skill re-reads the round when told `next`; with the plan
      // known, the grill step on it resumes from a fresh session too.
      const command = plan ? await view.coreEdit([plan], () => api.copyForAgent(space, plan, "grill")) : "next";
      if (command === undefined) return;
      await api.setClipboardText(command);
      view.notice(`Copied: ${command}`);
      view.report(null);
    } catch (e) {
      view.report(message(e));
    }
  }

  const answered = async (result: Promise<WriteResult>) => view.answered(await result);

  const actions: Record<GrillAction, (() => boolean | void) | undefined> = {
    next: () => {
      round.move(1);
      view.moved();
    },
    prev: () => {
      round.move(-1);
      view.moved();
    },
    save: () => void answered(round.save()),
    accept: () => void answered(round.accept()),
    rephrase: () => void round.rephrase(),
    reopen: () =>
      void round.reopen().then((r) => {
        if (r !== "failed") view.reopened();
      }),
    "copy-next": () => void copyNext(),
    expand: view.expand ? () => view.expand?.() : undefined,
    "send-answers": view.sendAnswers
      ? () => {
          if (!round.questions.length || round.open > 0) {
            view.report(`Send answers waits for every question: ${round.open} still open`);
            return;
          }
          if (view.carryingOn?.()) {
            view.report("Sent already: the agent is carrying on");
            return;
          }
          view.sendAnswers?.();
        }
      : undefined,
    answer: () => view.focusAnswer(),
    normal: () => view.focusView(),
    leave: view.leave,
  };

  return {
    /** The grill keys over these actions. */
    keys: grillKeys(() => actions, (n) => view.pick?.(n) ?? false),
    /** Runs `action` (from a button or the palette); false if the view has none. */
    run(action: GrillAction): boolean {
      const run = actions[action];
      run?.();
      return !!run;
    },
  };
}
