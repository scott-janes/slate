// In-app toasts, nvim-notify style: stacked in the window's top right,
// newest last, each going after a while (errors stay longer). They replace
// the alert bar and the one-off notices: save errors, refused ticks,
// changes made outside slate, where a dropped side was kept.

export type ToastKind = "error" | "info";

/** A button on a toast (Open plan): runs, then the toast goes. */
export interface ToastAction {
  label: string;
  run: () => void;
}

export interface Toast {
  id: number;
  kind: ToastKind;
  text: string;
  action?: ToastAction;
  /** A second, quieter button that leaves the toast there (What's new). */
  more?: ToastAction;
  /** It stays until a button or × answers it. */
  stay?: boolean;
}

/** How long a toast stays, by kind (ms); one with a button (Open plan) stays as long as an error. */
export const TOAST_MS: Record<ToastKind, number> = { error: 10_000, info: 5_000 };

/** The most toasts shown at once; the oldest goes first (one that stays, last). */
export const MAX_TOASTS = 4;

export class Toasts {
  list = $state<Toast[]>([]);
  #next = 1;
  readonly #timers = new Map<number, ReturnType<typeof setTimeout>>();

  /** Shows `text` as an error; null clears the errors shown (what was wrong is right again). */
  error(text: string | null) {
    if (text === null) this.#clear("error");
    else this.#push("error", text);
  }

  /** Shows `text` as a notice, with `action`'s button if given; null clears the notices shown, but those that stay. Its id (0: none), for `dismiss`. */
  info(text: string | null, action?: ToastAction, options: Pick<Toast, "more" | "stay"> = {}): number {
    if (text !== null) return this.#push("info", text, action, options);
    this.#clear("info");
    return 0;
  }

  #clear(kind: ToastKind) {
    for (const t of this.list.filter((t) => t.kind === kind && !t.stay)) this.dismiss(t.id);
  }

  dismiss(id: number) {
    clearTimeout(this.#timers.get(id));
    this.#timers.delete(id);
    this.list = this.list.filter((t) => t.id !== id);
  }

  /** Keeps a toast while the pointer is on it; `false` starts its time again. */
  hold(id: number, held: boolean) {
    const toast = this.list.find((t) => t.id === id);
    if (!toast) return;
    clearTimeout(this.#timers.get(id));
    if (!held) this.#time(toast);
  }

  #push(kind: ToastKind, text: string, action?: ToastAction, options: Pick<Toast, "more" | "stay"> = {}): number {
    // The same thing again: shown once, its time started again, moved last.
    const same = this.list.find((t) => t.kind === kind && t.text === text);
    if (same) this.dismiss(same.id);
    const toast: Toast = { id: this.#next++, kind, text, ...(action ? { action } : {}), ...options };
    this.list = [...this.list, toast];
    while (this.list.length > MAX_TOASTS) this.dismiss((this.list.find((t) => !t.stay) ?? this.list[0]).id);
    this.#time(toast);
    return toast.id;
  }

  #time(toast: Toast) {
    if (toast.stay) return;
    this.#timers.set(
      toast.id,
      setTimeout(() => this.dismiss(toast.id), toast.action ? TOAST_MS.error : TOAST_MS[toast.kind]),
    );
  }
}
