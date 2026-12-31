#!/bin/sh
# Installs slate on a Linux server with no desktop, where your agents run:
#
#   curl -fsSL https://github.com/scott-janes/slate/releases/latest/download/install-server.sh | sh
#
# slate goes in ~/.local/lib/slate and the `slate` command in ~/.local/bin.
# No sudo, nothing else is changed. `slate update` updates it. SLATE_TARBALL
# installs a file you have instead of downloading one.
set -eu

fail() { echo "slate: $*" >&2; exit 1; }

[ "$(uname -s)" = Linux ] ||
  fail "this is for Linux servers. For the app: https://github.com/scott-janes/slate/releases"
case "$(uname -m)" in
  x86_64) arch=x64 ;;
  aarch64 | arm64) arch=arm64 ;;
  *) fail "there is no slate for $(uname -m)" ;;
esac
command -v git >/dev/null 2>&1 || fail "git isn't installed: slate needs it (sudo apt install git)"

lib="$HOME/.local/lib"
bin="$HOME/.local/bin"
link="$bin/slate"
# Only a link to what this script installed is replaced.
if [ -e "$link" ] || [ -L "$link" ]; then
  [ "$(readlink "$link" || true)" = "$lib/slate/slate" ] ||
    fail "$link is another slate: remove it first if you want this one"
fi

mkdir -p "$lib" "$bin"
new=$(mktemp -d "$lib/.slate-new.XXXXXX")
trap 'rm -rf "$new"' EXIT
file="${SLATE_TARBALL:-}"
if [ -z "$file" ]; then
  file="$new/slate.tar.gz"
  url="https://github.com/scott-janes/slate/releases/latest/download/slate-server-linux-$arch.tar.gz"
  echo "Downloading slate"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL -o "$file" "$url" || fail "couldn't download $url"
  else
    wget -qO "$file" "$url" || fail "couldn't download $url"
  fi
fi
tar -xzf "$file" -C "$new" || fail "$file isn't a slate download"
version=$("$new/slate/slate" --version) || fail "the downloaded slate doesn't run here"

# A slate that is running keeps the files it has open.
if [ -d "$lib/slate" ]; then mv "$lib/slate" "$new/old"; fi
mv "$new/slate" "$lib/slate"
ln -sfn "$lib/slate/slate" "$link"

echo "Installed $version in $lib/slate"
case ":$PATH:" in
  *":$bin:"*) slate=slate ;;
  *) slate="$link"
    echo "$bin isn't on your PATH: add it, or type $link" ;;
esac
cat <<NEXT

Next, bring your notes here (chalk is the Space's name):
  $slate get chalk                       your slate server is this computer
  $slate get chalk --from <its address>  it is another one
Then give slate to the agents on this computer:
  $slate connect
NEXT
