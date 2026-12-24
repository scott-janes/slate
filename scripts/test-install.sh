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

# install-app never replaces a `slate` in BIN_DIR that isn't a link (the
# user's own), and changes nothing when it refuses.
rm -f "$bin/slate"
echo "#!/bin/sh # mine" >"$bin/slate"
if make install-app APP_DIR="$apps" BIN_DIR="$bin" >"$tmp/out" 2>&1; then fail "install-app replaced a slate that isn't a link"; fi
grep -q "isn't a link" "$tmp/out" || fail "no reason given: $(cat "$tmp/out")"
grep -q "# mine" "$bin/slate" || fail "the user's slate was changed"
[ ! -e "$apps/slate.app" ] || fail "install-app installed slate.app after refusing"
rm "$bin/slate"

# An empty APP_DIR or BIN_DIR is refused before anything is removed.
for var in APP_DIR BIN_DIR; do
  if make install-app APP_DIR="$apps" BIN_DIR="$bin" "$var=" >"$tmp/out" 2>&1; then fail "install-app ran with an empty $var"; fi
  grep -q "$var is empty" "$tmp/out" || fail "no reason given for an empty $var: $(cat "$tmp/out")"
  if make uninstall APP_DIR="$apps" BIN_DIR="$bin" "$var=" >"$tmp/out" 2>&1; then fail "uninstall ran with an empty $var"; fi
done

# A slate.app in APP_DIR that isn't slate's bundle is never removed.
mkdir -p "$apps/slate.app/Contents"
cat >"$apps/slate.app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.example.other</string></dict></plist>
PLIST
if make install-app APP_DIR="$apps" BIN_DIR="$bin" >"$tmp/out" 2>&1; then fail "install-app replaced another app's slate.app"; fi
grep -q "com.example.other" "$tmp/out" || fail "no reason given: $(cat "$tmp/out")"
if make uninstall APP_DIR="$apps" BIN_DIR="$bin" >"$tmp/out" 2>&1; then fail "uninstall removed another app's slate.app"; fi
[ -f "$apps/slate.app/Contents/Info.plist" ] || fail "another app's slate.app was removed"

echo "test-install: ok"
