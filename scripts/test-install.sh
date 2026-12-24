#!/bin/sh
# Tests `make install` and `make uninstall` with APP_DIR and BIN_DIR in a
# temp dir, so nothing is installed into /Applications or ~/.local/bin.
# Builds a release first unless SKIP_BUILD=1 (then target/release must
# already hold slate.app). Exits non-zero on the first failure.
set -eu
cd "$(dirname "$0")/.."

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
apps="$tmp/Applications"
bin="$tmp/bin"
fail() { echo "test-install: FAIL: $*" >&2; exit 1; }

if [ "${SKIP_BUILD:-}" = 1 ]; then
  make install-app APP_DIR="$apps" BIN_DIR="$bin"
else
  make install APP_DIR="$apps" BIN_DIR="$bin"
fi

[ -x "$apps/slate.app/Contents/MacOS/slate" ] || fail "no $apps/slate.app"
[ -L "$bin/slate" ] || fail "$bin/slate isn't a link"
[ "$(readlink "$bin/slate")" = "$apps/slate.app/Contents/MacOS/slate" ] || fail "$bin/slate links to $(readlink "$bin/slate")"

# The linked binary runs: an unknown command prints the usage and exits 2.
status=0
"$bin/slate" --not-a-command 2>"$tmp/usage" || status=$?
[ "$status" = 2 ] || fail "slate exited $status, not 2"
grep -q "slate mcp" "$tmp/usage" || fail "no usage: $(cat "$tmp/usage")"

# Installing again replaces both.
make install-app APP_DIR="$apps" BIN_DIR="$bin" >/dev/null
[ -L "$bin/slate" ] || fail "reinstall lost the link"

# Uninstall leaves a `slate` in BIN_DIR that isn't its link alone.
make uninstall APP_DIR="$apps" BIN_DIR="$bin"
[ ! -e "$apps/slate.app" ] || fail "slate.app is still there"
[ ! -e "$bin/slate" ] && [ ! -L "$bin/slate" ] || fail "$bin/slate is still there"
echo "#!/bin/sh" >"$bin/slate"
make uninstall APP_DIR="$apps" BIN_DIR="$bin" >/dev/null
[ -f "$bin/slate" ] || fail "uninstall removed a slate it didn't install"

echo "test-install: ok"
