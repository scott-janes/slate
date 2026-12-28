// One grill round's questions and what can be done to them, shared by
// BOARD's answer split and WRITE's grill form: the question in hand, a draft
// answer per question, and accept / save / reopen / rephrase, each through
// slate-core (`answer_grill`, `reopen_grill`, `rephrase_grill`) as a core
// edit of the round's Page, so the open Page shows the write in place.
import { api, type Question } from "../api";
import { message } from "../pageSession.svelte";

export interface GrillHost {
  /** The Space the round is in. */
  space: () => string;
  /** The round's Page. */
  path: () => string;
  report: (error: string | null) => void;
  /** Runs a write as a core edit of the round's Page (`ModeContext.coreEdit`). */
  coreEdit: <T>(paths: string[], run: () => Promise<T>) => Promise<T | undefined>;
  /** A write landed: the round's questions as they are now. */
  written?: (questions: Question[]) => void;
}

/** What a write did. `done`: no question is left open. */
export type WriteResult = "failed" | "written" | "done";

export class GrillRound {
  questions = $state<Question[]>([]);
  /** The question in hand. */
  index = $state(0);
  /** Draft answers by question id. */
  drafts = $state<Record<string, string>>({});
  #host: GrillHost;

  constructor(host: GrillHost) {
    this.#host = host;
  }

  get question(): Question | null {
    return this.questions[this.index] ?? null;
  }

  get open(): number {
    return this.questions.filter((q) => q.state === "open").length;
  }

  /** Shows `questions`, keeping the question in hand (by id) when it is still there. */
  set(questions: Question[]) {
    const id = this.question?.id;
    this.questions = questions;
    const at = questions.findIndex((q) => q.id === id);
    this.index = at >= 0 ? at : Math.min(this.index, Math.max(0, questions.length - 1));
  }

  /** Takes up the first open question (else the first). */
  firstOpen() {
    this.index = Math.max(0, this.questions.findIndex((q) => q.state === "open"));
  }

  move(by: 1 | -1) {
    if (!this.questions.length) return;
    this.index = (this.index + by + this.questions.length) % this.questions.length;
  }

  /** Saves the draft answer of the question in hand, then ticks it. */
  save(): Promise<WriteResult> {
    const q = this.question;
    if (!q) return Promise.resolve("failed");
    if (q.state !== "open") return this.#say(`${q.id} is already answered: o reopens it`);
    const text = (this.drafts[q.id] ?? "").trim();
    if (!text) return this.#say("Type an answer first, or <c-y> to accept the suggestion");
    return this.#answer(q, text);
  }

  /** Accepts the suggestion of the question in hand (ticks it). */
  accept(): Promise<WriteResult> {
    const q = this.question;
    if (!q) return Promise.resolve("failed");
    if (q.state !== "open") return this.#say(`${q.id} is already answered: o reopens it`);
    if (!q.suggestion) return this.#say(`${q.id} has no suggestion to accept; type an answer`);
    return this.#answer(q, null);
  }

  /** Unticks the question in hand; its answer comes back as the draft. */
  async reopen(): Promise<WriteResult> {
    const q = this.question;
    if (!q) return "failed";
    if (q.state === "open") return this.#say(`${q.id} is already open`);
    const result = await this.#write((space, path) => api.reopenGrill(space, path, q.id));
    if (result !== "failed") this.drafts[q.id] = q.answer;
    return result;
  }

  /** Asks Claude to reword the question in hand (`rephrase: please`); never ticks it. */
  rephrase(): Promise<WriteResult> {
    const q = this.question;
    if (!q) return Promise.resolve("failed");
    if (q.state !== "open") return this.#say(`${q.id} is already answered: o reopens it first`);
    return this.#write((space, path) => api.rephraseGrill(space, path, q.id));
  }

  async #answer(q: Question, text: string | null): Promise<WriteResult> {
    const result = await this.#write((space, path) => api.answerGrill(space, path, q.id, text));
    if (result === "failed") return result;
    delete this.drafts[q.id];
    // On to the next open question after this one.
    const at = this.questions.findIndex((n) => n.id === q.id);
    const after = [...this.questions.slice(at + 1), ...this.questions.slice(0, at + 1)];
    const next = after.find((n) => n.state === "open");
    if (next) this.index = this.questions.indexOf(next);
    return next ? "written" : "done";
  }

  async #write(run: (space: string, path: string) => Promise<Question[]>): Promise<WriteResult> {
    const space = this.#host.space();
    const path = this.#host.path();
    try {
      const after = await this.#host.coreEdit([path], () => run(space, path));
      if (!after) return "failed";
      this.set(after);
      this.#host.report(null);
      this.#host.written?.(after);
      return this.open ? "written" : "done";
    } catch (e) {
      this.#host.report(message(e));
      return "failed";
    }
  }

  #say(error: string): Promise<WriteResult> {
    this.#host.report(error);
    return Promise.resolve("failed");
  }
}
