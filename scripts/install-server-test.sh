#!/bin/sh
# Tests scripts/install-server.sh with a stand-in slate and HOME in a temp
# dir. Linux only: elsewhere the script refuses, which is all that is tested.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail() { echo "install-server-test: FAIL: $*" >&2; exit 1; }
export HOME="$tmp/home"
mkdir -p "$HOME"

pack() { # version
  rm -rf "$tmp/slate"
  mkdir -p "$tmp/slate/plugin"
  printf '#!/bin/sh\necho "slate %s"\n' "$1" >"$tmp/slate/slate"
  chmod +x "$tmp/slate/slate"
  tar -czf "$tmp/slate.tar.gz" -C "$tmp" slate
}
install() { SLATE_TARBALL="$tmp/slate.tar.gz" sh scripts/install-server.sh >"$tmp/said" 2>&1; }

pack 1.0.0
if [ "$(uname -s)" != Linux ]; then
  install && fail "it ran on $(uname -s)"
  echo "install-server-test: ok (refused here)"
  exit 0
fi

install || fail "a first install: $(cat "$tmp/said")"
slate="$HOME/.local/bin/slate"
[ "$("$slate" --version)" = "slate 1.0.0" ] || fail "slate doesn't run"
[ -d "$HOME/.local/lib/slate/plugin" ] || fail "no plugin beside it"

pack 2.0.0
install || fail "an update: $(cat "$tmp/said")"
[ "$("$slate" --version)" = "slate 2.0.0" ] || fail "it wasn't updated"
[ "$(ls -A "$HOME/.local/lib")" = slate ] || fail "it left files: $(ls -A "$HOME/.local/lib")"

# A download that isn't slate changes nothing.
echo nonsense >"$tmp/slate.tar.gz"
install && fail "nonsense was installed"
[ "$("$slate" --version)" = "slate 2.0.0" ] || fail "a bad download broke slate"

# Another slate is left alone.
pack 3.0.0
rm "$slate"
echo mine >"$slate"
install && fail "it replaced another slate"
[ "$(cat "$slate")" = mine ] || fail "it changed another slate"
echo "install-server-test: ok"
