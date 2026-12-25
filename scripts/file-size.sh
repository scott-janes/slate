#!/bin/sh
# Fails when a source file (*.rs, *.ts, *.svelte, *.css, *.js, tracked or
# new) is over MAX lines and isn't on the allowlist
# (scripts/file-size-allow.txt), and when an allowlisted file has no reason
# or is back under the limit. Allowlist lines are `<path>  <reason>`: two
# spaces (or a tab) end the path, which may hold single spaces.
# Run by `make check` on this repo (or on the repo given as $1:
# scripts/file-size-test.sh does). Split a big file by area rather than
# allowlisting it.
set -eu

MAX=1000
cd "${1:-$(dirname "$0")/..}"
ALLOW=scripts/file-size-allow.txt

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Lines, counting a last line that has no newline.
count() {
  awk 'END { print NR }' "$1"
}

# The allowlist as `<path><tab><reason>`, without comments and blank lines.
awk '
  /^[[:space:]]*(#|$)/ { next }
  {
    path = $0
    reason = ""
    if (match($0, /\t|  /)) {
      path = substr($0, 1, RSTART - 1)
      reason = substr($0, RSTART)
      sub(/^[[:space:]]+/, "", reason)
    }
    sub(/[[:space:]]+$/, "", path)
    print path "\t" reason
  }
' "$ALLOW" > "$tmp/allow"
cut -f1 "$tmp/allow" > "$tmp/allowed"

fail=0
git ls-files -z --cached --others --exclude-standard \
  '*.rs' '*.ts' '*.svelte' '*.css' '*.js' | tr '\0' '\n' > "$tmp/files"
while IFS= read -r f; do
  [ -f "$f" ] || continue
  n=$(count "$f")
  if [ "$n" -gt "$MAX" ] && ! grep -qFx -- "$f" "$tmp/allowed"; then
    echo "$f: $n lines, over $MAX: split it by area (or allowlist it in $ALLOW with a reason)"
    fail=1
  fi
done < "$tmp/files"

# Every allowlist line has a reason, and names a file still over.
tab=$(printf '\t')
while IFS="$tab" read -r path reason; do
  if [ -z "$reason" ]; then
    echo "$ALLOW: $path has no reason"
    fail=1
  elif [ ! -f "$path" ]; then
    echo "$ALLOW: $path doesn't exist: take it off"
    fail=1
  elif [ "$(count "$path")" -le "$MAX" ]; then
    echo "$ALLOW: $path is $MAX lines or fewer now: take it off"
    fail=1
  fi
done < "$tmp/allow"

exit "$fail"
