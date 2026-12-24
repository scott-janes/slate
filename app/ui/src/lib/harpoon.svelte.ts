// Harpoon-style pins for one window: up to four Pages of its Space to
// jump straight to (SPC h 1–4), pinned with SPC h a and reordered or
// removed in the pin menu (SPC h h). Kept per Space by slate-core beside the
// config, not in the Space; shown in TODAY's Harpoon panel and WRITE's
// sidebar. Refusals (a fifth pin) are reported.
import { api } from "./api";
import { latest } from "./latest";

export const MAX_PINS = 4;

export interface HarpoonHost {
  /** Shows an error, or clears it with null. */
  report(error: string | null): void;
  /** Says what happened (a Page pinned). */
  notice(text: string): void;
}

export class Harpoon {
  pins = $state<string[]>([]);
  /** The Space the pins are of. */
  space = $state<string | null>(null);

  readonly #host: HarpoonHost;
  readonly #reads = latest();

  constructor(host: HarpoonHost) {
    this.#host = host;
  }

  /** Reads `space`'s pins (or none without a Space). */
  async load(space: string | null) {
    const newest = this.#reads.start();
    this.space = space;
    if (!space) {
      this.pins = [];
      return;
    }
    try {
      const pins = await api.pins(space);
      if (newest()) this.pins = pins;
    } catch (e) {
      this.#host.report(message(e));
    }
  }

  /** Pins the Page at `path` after the others. */
  async add(path: string | null) {
    const space = this.space;
    if (!space) return;
    if (!path) {
      this.#host.report("Open a Page to pin it");
      return;
    }
    try {
      const pins = await api.pinPage(space, path);
      if (this.space !== space) return;
      this.pins = pins;
      this.#host.notice(`Pinned ${path} as ${pins.indexOf(path) + 1}`);
    } catch (e) {
      this.#host.report(message(e));
    }
  }

  /** Replaces the pins (reordered, or some removed). */
  async set(pins: string[]) {
    const space = this.space;
    if (!space) return;
    const before = this.pins;
    this.pins = pins;
    try {
      const now = await api.setPins(space, pins);
      if (this.space === space) this.pins = now;
    } catch (e) {
      if (this.space === space) this.pins = before;
      this.#host.report(message(e));
    }
  }

  /** The Page pinned at 1-based `n`. */
  at(n: number): string | null {
    return this.pins[n - 1] ?? null;
  }
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
