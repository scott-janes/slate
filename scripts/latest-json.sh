#!/usr/bin/env bash
# Writes latest.json for a release: the list slate's updates go by
# (docs/releasing.md). Usage: scripts/latest-json.sh <folder> <X.Y.Z>, the
# folder holding every file of the release, each update with its .sig.
# Fails, writing nothing, if a platform has no file, or a signature isn't by
# the key in app/tauri.conf.json or isn't for this version: no installed
# slate would take it.
set -euo pipefail
[ $# = 2 ] || { echo "usage: latest-json.sh <folder of the release's files> <X.Y.Z>" >&2; exit 2; }
conf="$(cd "$(dirname "$0")/.." && pwd)/app/tauri.conf.json"

python3 - "$1" "$2" "$conf" <<'PY'
import base64, datetime, json, pathlib, sys

folder, version, conf = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3]
# The app's names are Tauri's; the server's are slate-core's (update/server.rs).
PLATFORMS = {
    "darwin-aarch64": f"slate_{version}_aarch64.app.tar.gz",
    "windows-x86_64": f"slate_{version}_x64-setup.exe",
    "linux-x86_64": f"slate_{version}_amd64.AppImage",
    "slate-server-linux-x64": "slate-server-linux-x64.tar.gz",
    "slate-server-linux-arm64": "slate-server-linux-arm64.tar.gz",
}


def key_id(minisign):
    """The key a minisign key or signature is (by): bytes 2 to 10 of its second line."""
    return base64.b64decode(minisign.splitlines()[1])[2:10]


pubkey = json.load(open(conf))["plugins"]["updater"]["pubkey"]
ours = key_id(base64.b64decode(pubkey).decode())
platforms, wrong = {}, []
for platform, name in PLATFORMS.items():
    file, sig = folder / name, folder / (name + ".sig")
    if not file.is_file() or not sig.is_file():
        wrong.append(f"{platform}: no {name if not file.is_file() else sig.name}")
        continue
    signature = sig.read_text().strip()
    try:
        text = base64.b64decode(signature, validate=True).decode()
        by, comment = key_id(text), text.splitlines()[2]
    except (ValueError, IndexError):
        wrong.append(f"{platform}: {sig.name} isn't a signature")
        continue
    if by != ours:
        wrong.append(f"{platform}: {sig.name} is by another key than slate's")
    elif f"version:{version}" not in comment.split("\t"):
        wrong.append(f"{platform}: {sig.name} isn't for {version}")
    url = f"https://github.com/scott-janes/slate/releases/download/v{version}/{name}"
    platforms[platform] = {"signature": signature, "url": url}
if wrong:
    sys.exit("latest-json: " + "\nlatest-json: ".join(wrong))
listed = {
    "version": version,
    "notes": f"https://github.com/scott-janes/slate/releases/tag/v{version}",
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": platforms,
}
(folder / "latest.json").write_text(json.dumps(listed, indent=2) + "\n")
print(f"latest-json: slate {version} for {', '.join(platforms)}")
PY
