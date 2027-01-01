// The findings of check's in the code review that is open: the ones it left
// as comments wait, dimmed, for the user to keep (then it is their own
// comment) or dismiss. Until then they hold up nothing and aren't counted
// with the open comments. slate-core says which comments are findings
// (`code_review/page.rs`).
import type { CodeComment } from "../../api";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";
import type { Thread } from "./threads";

export const undecided = (comment: CodeComment): boolean => comment.check !== null && !comment.resolved;

export class Findings {
  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  /** The ones to decide, in the Page's order. */
  get open(): Thread[] {
    return this.code.threads.filter((t) => undecided(t.comment));
  }

  /** `gk` / `gx`: the first one on the line in hand, else in its file, which then shows. */
  decideInHand(keep: boolean): void {
    const inFile = this.open.filter((t) => t.file === this.code.file);
    const onLine = inFile.find((t) => t.row !== null && t.row === this.code.row);
    const thread = onLine ?? inFile[0];
    if (!thread) return this.deps.notice("Check left no finding in this file to keep or dismiss");
    if (!onLine) void this.code.showThread(thread);
    void this.decide(thread, keep);
  }

  async decide(thread: Thread, keep: boolean): Promise<void> {
    await this.code.change(thread, (id) => ({ kind: keep ? "keep" : "dismiss", id }));
  }

  /** Shows the first one left. */
  show(): void {
    const [first] = this.open;
    if (first) void this.code.showThread(first);
  }
}
