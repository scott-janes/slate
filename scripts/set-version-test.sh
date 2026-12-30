#!/bin/sh
# Tests scripts/set-version.sh on a copy of the four version files in a
# temp dir (no Cargo.lock: SKIP_LOCK=1). Run by `make check`.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
script="$here/set-version.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failed=0

# space: a fresh copy at 1.4.2, with a dependency whose version must stay.
space() {
  rm -rf "$tmp/r"
  mkdir -p "$tmp/r/app" "$tmp/r/plugin/.claude-plugin"
  printf '[workspace]\nmembers = ["core"]\n\n[workspace.package]\nversion = "1.4.2"\n\n[workspace.dependencies]\nserde = { version = "1.4.2" }\n' > "$tmp/r/Cargo.toml"
  printf '{\n  "name": "slate-ui",\n  "version": "1.4.2",\n  "dependencies": {\n    "x": "1.4.2"\n  }\n}\n' > "$tmp/r/app/package.json"
  printf '{\n  "productName": "slate",\n  "version": "1.4.2"\n}\n' > "$tmp/r/app/tauri.conf.json"
  printf '{\n  "name": "sw",\n  "version": "1.4.2"\n}\n' > "$tmp/r/plugin/.claude-plugin/plugin.json"
}

# expect <arg> <version every file should say, or "fail">
expect() {
  space
  set +e
  out=$(SKIP_LOCK=1 "$script" "$1" "$tmp/r" 2>&1)
  code=$?
  set -e
  if [ "$2" = fail ]; then
    [ "$code" -ne 0 ] || { echo "FAIL $1: want a refusal, got: $out"; failed=1; }
    grep -q '"1.4.2"' "$tmp/r/app/package.json" || { echo "FAIL $1: a refusal changed a file"; failed=1; }
    return
  fi
  [ "$code" -eq 0 ] || { echo "FAIL $1: exit $code: $out"; failed=1; return; }
  grep -q "^version = \"$2\"$" "$tmp/r/Cargo.toml" || { echo "FAIL $1: Cargo.toml isn't $2"; failed=1; }
  for f in app/package.json app/tauri.conf.json plugin/.claude-plugin/plugin.json; do
    grep -q "^  \"version\": \"$2\"" "$tmp/r/$f" || { echo "FAIL $1: $f isn't $2"; failed=1; }
  done
  grep -q 'serde = { version = "1.4.2" }' "$tmp/r/Cargo.toml" || { echo "FAIL $1: a dependency's version changed"; failed=1; }
  grep -q '"x": "1.4.2"' "$tmp/r/app/package.json" || { echo "FAIL $1: a UI dependency changed"; failed=1; }
  ls "$tmp/r/app" | grep -q '\.bak$' && { echo "FAIL $1: left a .bak"; failed=1; }
  return 0
}

expect patch 1.4.3
expect minor 1.5.0
expect major 2.0.0
expect 3.1.4 3.1.4
expect 1.4 fail
expect "" fail
expect v2.0.0 fail

[ "$failed" -eq 0 ] && echo "set-version.sh: all cases pass"
exit "$failed"
