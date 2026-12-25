#!/bin/sh
# Fails when a source file (*.rs, *.ts, *.svelte, tracked or new) is over
# MAX lines and isn't on the allowlist (scripts/file-size-allow.txt), and
# when an allowlisted file has no reason or is back under the limit.
# Run by `make check`. Split a big file by area rather than allowlisting it.
set -eu

MAX=1000
cd "$(dirname "$0")/.."
ALLOW=scripts/file-size-allow.txt

fail=0
files=$(git ls-files --cached --others --exclude-standard '*.rs' '*.ts' '*.svelte')
for f in $files; do
  [ -f "$f" ] || continue
  n=$(wc -l < "$f" | tr -d ' ')
  entry=$(grep -E "^$f[[:space:]]" "$ALLOW" || true)
  if [ "$n" -gt "$MAX" ] && [ -z "$entry" ]; then
    echo "$f: $n lines, over $MAX: split it by area (or allowlist it in $ALLOW with a reason)"
    fail=1
  fi
done

# Every allowlist line is `<path>  <reason>`, and names a file still over.
while IFS= read -r line; do
  case "$line" in '' | '#'*) continue ;; esac
  path=${line%%[[:space:]]*}
  reason=$(printf '%s' "${line#"$path"}" | sed 's/^[[:space:]]*//')
  if [ -z "$reason" ]; then
    echo "$ALLOW: $path has no reason"
    fail=1
  elif [ ! -f "$path" ]; then
    echo "$ALLOW: $path doesn't exist: take it off"
    fail=1
  elif [ "$(wc -l < "$path" | tr -d ' ')" -le "$MAX" ]; then
    echo "$ALLOW: $path is $MAX lines or fewer now: take it off"
    fail=1
  fi
done < "$ALLOW"

exit "$fail"
