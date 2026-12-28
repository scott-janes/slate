#!/usr/bin/env bash
# Deletes the object files killed builds leave in target/*/deps.
# rustc deletes its .o files once it links; a build that is stopped partway
# (an agent's timeout, Ctrl-C) leaves them behind, and they pile up by the
# hundred thousand. Tests that start a real file watcher run 100x slower
# beside them (a 0.6s binary took 70s), and they fill the disk.
# Only files older than an hour go, so a build running now is left alone.
# `make tidy` and the start of `make check`; the full reset is `cargo clean`.
set -euo pipefail
cd "$(dirname "$0")/.."

removed=0
for deps in target/*/deps; do
  [ -d "$deps" ] || continue
  n=$(find "$deps" -maxdepth 1 -type f -name '*.o' -mmin +60 -print -delete | wc -l)
  removed=$((removed + n))
done
echo "tidy-target: removed $removed stray object files"

size=$(du -sk target 2>/dev/null | cut -f1 || echo 0)
if [ "${size:-0}" -gt $((30 * 1024 * 1024)) ]; then
  echo "tidy-target: target/ is still $((size / 1024 / 1024)) GB; run \`cargo clean\` when no build is running"
fi
