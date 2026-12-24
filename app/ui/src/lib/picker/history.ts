// The picker's prompt history (Telescope's `cycle_history_prev/next`): the
// prompts results were opened from, oldest first, shared by every picker in
// the window. <c-p> goes back through them, <c-n> forward.

const MAX = 50;

export const pickerHistory = {
  entries: [] as string[],

  /** Records `query` as the newest prompt (once: an older copy is dropped). */
  add(query: string) {
    const q = query.trim();
    if (!q) return;
    this.entries = [...this.entries.filter((e) => e !== q), q].slice(-MAX);
  },

  clear() {
    this.entries = [];
  },
};
