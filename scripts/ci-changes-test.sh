#!/bin/sh
# Tests scripts/ci-changes.sh on a throwaway git repo in a temp dir. Run by
# `make check` and CI.
set -eu
script="$(cd "$(dirname "$0")" && pwd)/ci-changes.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failed=0
cd "$tmp"
git init -q -b main .
git config user.name t
git config user.email t@example.com
git config commit.gpgsign false
git commit -q --allow-empty -m start
base=$(git rev-parse HEAD)

# check <code> <rust> <file…>: a branch changing those files.
check() {
  want="code=$1
rust=$2"
  shift 2
  git checkout -q -B branch "$base"
  for f in "$@"; do
    mkdir -p "$(dirname "$f")"
    echo x > "$f"
    git add "$f"
  done
  git commit -q -m change
  got=$("$script" "$base" HEAD "$tmp")
  [ "$got" = "$want" ] || {
    echo "ci-changes-test: FAIL: $*: $(echo "$got" | tr '\n' ' ')"
    failed=1
  }
}

check false false README.md docs/architecture.md
check true false app/ui/src/App.svelte
check true true core/src/lib.rs README.md
check true true docs/help/01-start-here.md
check true false site/index.html
check true false site/install.md
check true true plugin/skills/build/SKILL.md
check true true app/tauri.conf.json
check true true Cargo.lock
check true true .github/workflows/ci.yml

# main moving on isn't the branch's change.
git checkout -q -B main "$base"
mkdir -p core
echo y > core/new.rs
git add core/new.rs
git commit -q -m main
moved=$(git rev-parse HEAD)
git checkout -q -B branch "$base"
echo z > README.md
git add README.md
git commit -q -m docs
got=$("$script" "$moved" HEAD "$tmp" | tr '\n' ' ')
[ "$got" = "code=false rust=false " ] || { echo "ci-changes-test: FAIL: main moved: $got"; failed=1; }

for none in "" 0000000000000000000000000000000000000000; do
  got=$("$script" "$none" HEAD "$tmp" | tr '\n' ' ')
  [ "$got" = "code=true rust=true " ] || { echo "ci-changes-test: FAIL: base '$none': $got"; failed=1; }
done
exit $failed
