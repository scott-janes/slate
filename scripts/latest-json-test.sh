#!/usr/bin/env bash
# Tests scripts/latest-json.sh on made-up release folders. The signatures
# have the form of real ones, with no real signing (CI checks no more than
# the form either: slate itself checks them, core/tests/update.rs).
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail() { echo "latest-json-test: FAIL: $*" >&2; exit 1; }
dir="$tmp/release"

sign() { # file version [key id: slate's unless given]
  python3 - "$@" <<'PY'
import base64, json, sys
file, version = sys.argv[1:3]
if len(sys.argv) > 3:
    key = sys.argv[3].encode()
else:
    pub = base64.b64decode(json.load(open("app/tauri.conf.json"))["plugins"]["updater"]["pubkey"]).decode()
    key = base64.b64decode(pub.splitlines()[1])[2:10]
b64 = lambda b: base64.b64encode(b).decode()
text = f"untrusted comment: x\n{b64(b'ED' + key + bytes(64))}\ntrusted comment: timestamp:1\tfile:x\tversion:{version}\n{b64(bytes(64))}\n"
open(file + ".sig", "w").write(b64(text.encode()))
PY
}
release() {
  rm -rf "$dir"
  mkdir -p "$dir"
  for f in slate_1.2.3_aarch64.app.tar.gz slate_1.2.3_x64-setup.exe slate_1.2.3_amd64.AppImage \
    slate-server-linux-x64.tar.gz slate-server-linux-arm64.tar.gz; do
    echo "$f" >"$dir/$f"
    sign "$dir/$f" 1.2.3
  done
}
refused() { # what it must say
  scripts/latest-json.sh "$dir" 1.2.3 >"$tmp/said" 2>&1 && fail "it took a release with: $1"
  grep -q "$1" "$tmp/said" || fail "expected '$1', got: $(cat "$tmp/said")"
  [ ! -e "$dir/latest.json" ] || fail "it wrote a list all the same"
}

release
scripts/latest-json.sh "$dir" 1.2.3 >/dev/null
python3 - "$dir/latest.json" <<'PY' || fail "the list is wrong"
import json, sys
got = json.load(open(sys.argv[1]))
assert got["version"] == "1.2.3"
assert sorted(got["platforms"]) == ["darwin-aarch64", "linux-x86_64", "slate-server-linux-arm64", "slate-server-linux-x64", "windows-x86_64"], got
linux = got["platforms"]["linux-x86_64"]
assert linux["url"] == "https://github.com/scott-janes/slate/releases/download/v1.2.3/slate_1.2.3_amd64.AppImage"
assert linux["signature"] == open(sys.argv[1].replace("latest.json", "slate_1.2.3_amd64.AppImage.sig")).read()
PY

release; rm "$dir/slate_1.2.3_x64-setup.exe"
refused "windows-x86_64: no slate_1.2.3_x64-setup.exe"
release; rm "$dir/slate-server-linux-arm64.tar.gz.sig"
refused "slate-server-linux-arm64: no slate-server-linux-arm64.tar.gz.sig"
release; sign "$dir/slate_1.2.3_amd64.AppImage" 1.2.3 otherkey
refused "by another key"
release; sign "$dir/slate_1.2.3_amd64.AppImage" 1.2.2
refused "isn't for 1.2.3"
release; echo nonsense >"$dir/slate_1.2.3_amd64.AppImage.sig"
refused "isn't a signature"
echo "latest-json-test: ok"
