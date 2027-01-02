// The tour of the open code review when another model writes it (Settings →
// Agents → Steps → Tour): whether it is being written, and why the last one
// isn't there. slate-core and the app write it (`app/src/app/tour.rs`); the
// review opens without it, and takes it in when it comes. With the builder
// writing tours, the default, none of this shows.
import { api, type TourView } from "../../api";
import { message } from "../../pageSession.svelte";
import { latest } from "../../latest";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";

const NONE: TourView = { writing: false, failed: null, run: 0 };

export class TourWriter {
  private now = $state.raw<TourView>(NONE);
  private reads = latest();
  /** The failures the user was told of, by their run. */
  private told = new Set<number>();

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  /** Another model is set to write tours. */
  get on(): boolean {
    return this.deps.tourWriter();
  }

  get writing(): boolean {
    return this.on && this.now.writing;
  }

  /** Why there is none. */
  get failed(): string | null {
    return this.on ? this.now.failed : null;
  }

  /** Reads how it stands for the Page at `path`, which opens or is open. */
  async read(space: string, path: string): Promise<void> {
    const newest = this.reads.start();
    let now = NONE;
    try {
      if (this.on) now = await api.codeTour(space, path);
    } catch {
      // It isn't waiting any more: the review says so itself.
    }
    if (newest()) this.now = now;
  }

  /** It was asked for, or ended, for the Page at `path`. */
  async changed(space: string, path: string): Promise<void> {
    if (space !== this.deps.space() || path !== this.code.selected) return;
    const before = this.now;
    await this.read(space, path);
    if (path !== this.code.selected || this.now === before) return;
    if (!this.tell() && before.writing && !this.now.writing) await this.code.load();
  }

  /** Says once that it failed, and why; whether it did. */
  tell(): boolean {
    const { failed, now } = this;
    if (!failed || this.told.has(now.run)) return false;
    this.told.add(now.run);
    this.deps.report(`No tour: ${failed}`);
    return true;
  }

  /** **Write the tour**. */
  async write(): Promise<void> {
    const [space, path] = [this.deps.space(), this.code.selected];
    if (!space || !path || this.writing) return;
    this.now = { ...this.now, writing: true, failed: null };
    try {
      await api.writeCodeTour(space, path);
    } catch (e) {
      this.deps.report(message(e));
      await this.read(space, path);
    }
  }
}
