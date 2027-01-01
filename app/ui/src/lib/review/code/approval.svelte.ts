// Approving the code review that is open: straight through, or after the
// open comments that hold it up were listed (`Approve.svelte`). slate-core
// moves the Page to Done (`code_review/approve.rs`), and only for the
// commits and comments the user was shown, which are kept from when they
// asked.
import { api, type ReviewRange } from "../../api";
import { message } from "../../pageSession.svelte";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";
import { isBlank } from "./nit";
import type { Thread } from "./threads";

interface Asked {
  path: string;
  title: string;
  range: ReviewRange;
  comments: Thread[];
}

export class Approval {
  private asked = $state.raw<Asked | null>(null);
  /** The Page being approved, until slate-core has answered. */
  sending = $state<string | null>(null);

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  /** The comments to confirm over; null: nothing is asked. */
  get asking(): Thread[] | null {
    return this.asked?.path === this.code.selected ? (this.asked?.comments ?? null) : null;
  }

  /** `gA`: approves, asking first when comments hold it up. */
  async start(): Promise<void> {
    if (this.sending || this.asking) return;
    if (this.code.box && !isBlank(this.code.draft)) {
      this.deps.notice("Save the comment you're writing first, or cancel it");
      return;
    }
    await this.code.settled();
    const review = this.code.review;
    if (!review || this.sending) return;
    const { path, title, range } = review.entry;
    const asked = { path, title, range, comments: this.code.blocking };
    if (asked.comments.length) this.asked = asked;
    else await this.send(asked);
  }

  cancel(): void {
    this.asked = null;
  }

  /** Approve anyway. */
  async confirm(): Promise<void> {
    const asked = this.asked;
    this.asked = null;
    if (asked && asked.path === this.code.selected) await this.send(asked);
  }

  private async send({ path, title, range, comments }: Asked): Promise<void> {
    const space = this.deps.space();
    if (!space) return;
    this.sending = path;
    try {
      const seen = { range, comments: comments.map((t) => t.comment.id) };
      const card = await this.deps.coreEdit([path], () => api.approveCodeReview(space, path, seen));
      // Not done: the open Page has a conflict, which said so.
      if (!card) return;
      if (this.code.selected === path) this.code.close();
      this.deps.notice(`${title}: approved, and moved to Done`);
    } catch (e) {
      this.deps.report(message(e));
    } finally {
      this.sending = null;
    }
    // What waits now; refused, the commits or the comment it didn't show.
    if (this.deps.space() === space) await this.code.load();
  }
}
