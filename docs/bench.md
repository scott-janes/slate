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
| save | a Page saved as the editor saves it (`write_over`): the median of 25; the slowest, and a bare sync of the same text on the same disk, are printed beside it | none: it is the disk's time |
| 1k-file watcher burst | 1,000 Pages written at once until the watcher's batches (150 ms debounce) report all of them and the index has followed | none yet |

A save waits for two syncs (the file, then its folder: `durable.rs`), so its
time is the disk's: on one busy ZFS disk the median went from 0.3 ms without
them to 17-25 ms with them, and a single sync there has taken from 9 ms to
over 4 s. A budget would test the machine. What is held to instead is that
nobody waits for it: a save is off the main thread and under no lock a read
needs, and opening another Page waits at most 300 ms for it (`SAVE_WAIT_MS`).
slate's own share is what the save takes on a disk in memory (`/tmp` often
is): 0.1 ms. `cargo run --release -p slate-core --example bench -- save` times
only the saves, in seconds; `TMPDIR=<a folder>` picks the disk.

The first index build is printed too, unbudgeted (it happens once per
Space). The budgets are also in TESTING.md.
