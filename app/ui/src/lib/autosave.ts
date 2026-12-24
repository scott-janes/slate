// Saves the editor's text through the core as you type: one save per pause
// in typing, always with the latest text.

/** How long typing must pause before the Page is saved. */
export const SAVE_DELAY_MS = 400;

export interface Autosave {
  /** The Page at `path` now reads `text`; save it once typing pauses. */
  change(path: string, text: string): void;
  /** Save any pending change now, and wait for a save already under way (e.g. before opening another Page). */
  flush(): Promise<void>;
  /** Drop any pending change without saving it (e.g. reloading from disk). */
  cancel(): void;
}

export function createAutosave(
  save: (path: string, text: string) => Promise<void>,
  delayMs: number,
  onError: (error: unknown) => void = () => {},
): Autosave {
  let pending: { path: string; text: string } | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** The save under way, if any: saves run one at a time. */
  let saving: Promise<void> = Promise.resolve();

  function flush(): Promise<void> {
    clearTimeout(timer);
    timer = undefined;
    const change = pending;
    pending = null;
    if (change) {
      saving = saving.then(async () => {
        try {
          await save(change.path, change.text);
        } catch (error) {
          onError(error);
        }
      });
    }
    return saving;
  }

  return {
    change(path, text) {
      if (pending && pending.path !== path) void flush();
      pending = { path, text };
      clearTimeout(timer);
      timer = setTimeout(() => void flush(), delayMs);
    },
    flush,
    cancel() {
      clearTimeout(timer);
      timer = undefined;
      pending = null;
    },
  };
}
