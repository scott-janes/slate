// Views a window doesn't need at start-up (TICK-016): Settings, Help,
// REVIEW (and its Code view) and INSIGHTS load the first time they open, each a chunk of its
// own, so the start-up chunk stays under Vite's 500 kB warning. Each
// loader imports once; later calls get the same promise.
/**
 * A loader that imports `load` the first time it is called, then hands
 * back the same component. A load that fails isn't kept: the next call
 * tries again.
 */
export function once<T>(load: () => Promise<{ default: T }>): () => Promise<T> {
  let loaded: Promise<T> | undefined;
  return () =>
    (loaded ??= load().then(
      (m) => m.default,
      (e: unknown) => {
        loaded = undefined;
        throw e;
      },
    ));
}

export const loadSettings = once(() => import("./Settings.svelte"));
export const loadHelp = once(() => import("./help/Help.svelte"));
export const loadReview = once(() => import("./review/Review.svelte"));
export const loadCodeReview = once(() => import("./review/code/CodeReview.svelte"));
export const loadInsights = once(() => import("./insights/Insights.svelte"));
