// Asking the agent for changes to the code review that is open: a box with an
// optional note (`RequestChanges.svelte`), then slate-core saves the round
// (`code_review/changes.rs`) and slate resumes the session that built it. When
// that wasn't started, its prompt stays to be copied (`CopyPrompt.svelte`)
// until the user closes it, also once the review is gone.
import { api, type ChangesSent, type ReviewRange } from "../../api";
import { message } from "../../pageSession.svelte";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";

export class Changes {
  private asked = $state.raw<{ path: string; range: ReviewRange } | null>(null);
  /** The notes not sent yet, by Space and Page. */
  private notes = $state<Record<string, string>>({});
  /** The Page being sent back, until slate has answered. */
  sending = $state<string | null>(null);
  /** What no agent was started for. */
  held = $state.raw<(ChangesSent & { title: string }) | null>(null);

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  /** The box is open. */
  get asking(): boolean {
    return !!this.asked && this.asked.path === this.code.selected;
  }

  private get key(): string {
    return [this.deps.space(), this.code.selected].join("\n");
  }

  get note(): string {
    return this.notes[this.key] ?? "";
  }
  set note(text: string) {
    this.notes[this.key] = text;
  }

  /** `gR`: opens the box, for the commits shown now. */
  start(): void {
    if (this.code.leaving || this.asking || this.code.approval.asking || this.code.unsaved()) return;
    const entry = this.code.review?.entry;
    if (entry) this.asked = { path: entry.path, range: entry.range };
  }

  /** Closes the box, keeping the note. */
  cancel(): void {
    this.asked = null;
  }

  async send(): Promise<void> {
    const [space, asked, review] = [this.deps.space(), this.asked, this.code.review];
    if (!space || !asked || !review || !this.asking || this.code.leaving) return;
    const { key, note } = this;
    const { path, range } = asked;
    const { title } = review.entry;
    this.sending = path;
    this.asked = null;
    try {
      await this.code.settled();
      const sent = await this.deps.coreEdit([path], () => api.requestCodeChanges(space, path, { range, note }));
      // Not sent: the open Page has a conflict, which said so.
      if (!sent) return;
      delete this.notes[key];
      if (this.code.selected === path) this.code.close();
      if (sent.held === null) this.deps.notice(`${title}: sent to ${sent.agent}`);
      else this.held = { ...sent, title };
    } catch (e) {
      this.deps.report(message(e));
    } finally {
      this.sending = null;
    }
    if (this.deps.space() === space) await this.code.load();
  }

  async copy(): Promise<void> {
    if (!this.held) return;
    try {
      await api.setClipboardText(this.held.prompt);
      this.deps.notice("Prompt copied");
    } catch (e) {
      this.deps.report(message(e));
    }
  }

  dismiss(): void {
    this.held = null;
  }
}
