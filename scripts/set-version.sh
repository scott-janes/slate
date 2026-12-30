#!/bin/sh
# Sets slate's version everywhere it is written: the Cargo workspace (every
# crate), the UI's package.json, tauri.conf.json and the sw plugin's
# plugin.json (an installed sw plugin updates when its version changes),
# then Cargo.lock. Usage: set-version.sh <X.Y.Z | patch | minor | major> [root]
# (`make version V=…`). SKIP_LOCK=1 leaves Cargo.lock (the tests).
set -eu

want="${1:-}"
root="${2:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$root"

files="Cargo.toml app/package.json app/tauri.conf.json plugin/.claude-plugin/plugin.json"
for f in $files; do
  [ -f "$f" ] || { echo "no $f in $root"; exit 1; }
done

current=$(sed -n 's/^version = "\([0-9][0-9.]*\)"$/\1/p' Cargo.toml | head -n 1)
[ -n "$current" ] || { echo "no workspace version in Cargo.toml"; exit 1; }

IFS=. read -r major minor patch <<EOF
$current
EOF
case "$want" in
  patch) next="$major.$minor.$((patch + 1))" ;;
  minor) next="$major.$((minor + 1)).0" ;;
  major) next="$((major + 1)).0.0" ;;
  "") echo "usage: make version V=<X.Y.Z | patch | minor | major> (now $current)"; exit 1 ;;
  *)
    if ! printf '%s' "$want" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
      echo "not a version: $want (want X.Y.Z, patch, minor or major)"
      exit 1
    fi
    next="$want"
    ;;
esac
if [ "$next" = "$current" ]; then
  echo "already $current"
  exit 0
fi

# Each file's own version line only (the first `version = ` in Cargo.toml
# is the workspace's; the JSON files' top-level "version").
sed -i.bak "s/^version = \"$current\"$/version = \"$next\"/" Cargo.toml
for f in app/package.json app/tauri.conf.json plugin/.claude-plugin/plugin.json; do
  sed -i.bak "s/^  \"version\": \"[^\"]*\"/  \"version\": \"$next\"/" "$f"
done
for f in $files; do rm -f "$f.bak"; done

# Every file must now say it: a hand-edited one the patterns missed fails.
for f in $files; do
  grep -q "\"$next\"" "$f" || { echo "$f wasn't set to $next: set it by hand"; exit 1; }
done

if [ "${SKIP_LOCK:-}" != 1 ]; then
  cargo update --workspace --quiet
  files="$files Cargo.lock"
fi
echo "slate $current -> $next: $files"
