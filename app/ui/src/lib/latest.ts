// Reads that can overlap (a filter change while the watcher's reload is in
// flight) must not let an older answer replace a newer one. `latest()`
// numbers each read; only the newest one's answer is used.

/** A counter of reads: `start()` begins one and returns whether it is still the newest. */
export function latest() {
  let count = 0;
  return {
    start(): () => boolean {
      const mine = ++count;
      return () => mine === count;
    },
  };
}
