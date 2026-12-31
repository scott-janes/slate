# Bench

`make bench` (`core/examples/bench.rs`, release build) generates a Space of
10k Pages and 50k tasks in a temp dir (200 plans with a ticket each, the
rest notes with wiki links; five tasks per Page) and times slate-core on it.
It exits non-zero when a budget is missed. It is not part of `make check`:
timings depend on the machine and its load.

| Step | What it times | Budget |
|---|---|---|
| cold start | config load, the Page list, opening the built search index and catching it up, Today across Spaces | < 1 s |
| search | median of four full-text queries | < 100 ms |
| Board build | as the app builds it: the review gate (REVIEW's pending changes, read from git: the Space is committed a month ago, then 20 tickets changed by Claude; the gate is also printed on its own, and once more with every Page in another computer's list of reviewed ones) and `page_board_gated` with the default filter | < 200 ms |
| 1k-file watcher burst | 1,000 Pages written at once until the watcher's batches (150 ms debounce) report all of them and the index has followed | none yet |

The first index build is printed too, unbudgeted (it happens once per
Space). The budgets are also in TESTING.md.
