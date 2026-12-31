# Sets up (or finds) this server's Forgejo for slate, and gives one computer's
# key access to one Space's repository. slate sends it over SSH to `sh -s`,
# after lines setting: WANT (create|get), REPO, KEY, TITLE, WEB (open or empty).
# Safe to run again: what is there already is kept.
#
# It answers in lines slate reads: `slate-step: …` as it goes, then
# `slate-ready: <ssh port>` and `slate-host-key: <key>`, or `slate-error: …`.
umask 077
PATH="$PATH:/usr/local/bin:/snap/bin:/opt/bin"
NAME=slate-forgejo
IMAGE=codeberg.org/forgejo/forgejo:15

step() { echo "slate-step: $*"; }
fail() { echo "slate-error: $*"; exit 1; }

command -v docker >/dev/null 2>&1 ||
  fail "Docker isn't installed on the server. Install it (docs.docker.com/engine/install), then try again."
DOCKER=docker
if ! said=$(docker info 2>&1 >/dev/null); then
  if sudo -n docker info >/dev/null 2>&1; then
    DOCKER="sudo -n docker"
  else
    case "$said" in
      *"ermission denied"*)
        fail "$(id -un) isn't allowed to use Docker on the server. Run there: sudo usermod -aG docker $(id -un), then try again." ;;
      *) fail "Docker isn't running on the server: $(echo "$said" | tail -n 1)" ;;
    esac
  fi
fi

there() { $DOCKER container inspect "$NAME" >/dev/null 2>&1; }
# The port of the server that `$1` (in the container) is on.
port_of() { $DOCKER port "$NAME" "$1/tcp" 2>/dev/null | head -n 1 | sed 's/.*://'; }

# Starts a new container over the volume, on the first free ports from the
# ones given. $1: ssh, $2: web, $3: the address the web page answers on.
start() {
  ssh_port=$1 web_port=$2 tries=0
  while :; do
    if said=$($DOCKER run -d --name "$NAME" --restart unless-stopped \
      -p "$ssh_port:22" -p "$3:$web_port:3000" \
      -v "$NAME:/data" \
      -e FORGEJO__security__INSTALL_LOCK=true \
      -e FORGEJO__service__DISABLE_REGISTRATION=true \
      -e FORGEJO__service__REQUIRE_SIGNIN_VIEW=true \
      -e FORGEJO__database__DB_TYPE=sqlite3 \
      -e FORGEJO__actions__ENABLED=false \
      "$IMAGE" 2>&1); then
      return
    fi
    $DOCKER rm -f "$NAME" >/dev/null 2>&1
    tries=$((tries + 1))
    [ "$tries" -lt 20 ] || fail "No free port on the server for Forgejo: $said"
    case "$said" in
      *"already allocated"* | *"already in use"*)
        case "$said" in
          *":$ssh_port"*) ssh_port=$((ssh_port + 1)) ;;
          *) web_port=$((web_port + 1)) ;;
        esac ;;
      *) fail "Forgejo couldn't start: $(echo "$said" | tail -n 1)" ;;
    esac
  done
}

if there; then
  step "Found slate's Forgejo on the server"
  $DOCKER start "$NAME" >/dev/null 2>&1
  if [ "$WEB" = open ] && $DOCKER port "$NAME" 3000/tcp | grep -q '^127\.'; then
    step "Opening Forgejo's web page to the network"
    ssh_port=$(port_of 22) web_port=$(port_of 3000)
    $DOCKER rm -f "$NAME" >/dev/null || fail "Forgejo couldn't be restarted."
    start "$ssh_port" "$web_port" 0.0.0.0
  fi
elif [ "$WANT" = get ]; then
  fail "slate hasn't been set up on this server yet. Set it up from the computer that has your notes first."
else
  step "Downloading Forgejo (a few minutes the first time)"
  said=$($DOCKER pull "$IMAGE" 2>&1) ||
    fail "Forgejo couldn't be downloaded: $(echo "$said" | tail -n 1)"
  step "Starting Forgejo"
  if [ "$WEB" = open ]; then start 2222 3000 0.0.0.0; else start 2222 3000 127.0.0.1; fi
fi

step "Waiting for Forgejo"
tries=0
until $DOCKER exec "$NAME" curl -fsS -o /dev/null http://localhost:3000/api/healthz 2>/dev/null; do
  tries=$((tries + 1))
  [ "$tries" -lt 90 ] || fail "Forgejo started but isn't answering. Look at: docker logs $NAME"
  sleep 1
done

step "Preparing $REPO"
# In the container, as Forgejo's own user. The account's password and token
# stay in its volume, readable by that user only.
$DOCKER exec -i -u git -e WANT="$WANT" -e REPO="$REPO" -e KEY="$KEY" -e TITLE="$TITLE" "$NAME" sh -s <<'INSIDE' || exit 1
umask 077
fail() { echo "slate-error: $*"; exit 1; }
dir=/data/gitea/slate
mkdir -p "$dir" || fail "Forgejo's data folder can't be written."
if ! forgejo admin user list 2>/dev/null | awk '$2 == "slate" { found = 1 } END { exit !found }'; then
  said=$(forgejo admin user create --admin --username slate --email slate@localhost \
    --random-password --must-change-password=false 2>&1) ||
    fail "Forgejo's account couldn't be made: $(echo "$said" | tail -n 1)"
  echo "$said" | sed -n "s/.*random password is '\(.*\)'.*/slate \1/p" >"$dir/web-login"
fi
new_token() {
  said=$(forgejo admin user generate-access-token --username slate --token-name "slate-$(date +%s)" \
    --scopes write:repository,write:user --raw 2>&1) ||
    fail "Forgejo gave no access token: $(echo "$said" | tail -n 1)"
  echo "$said" | tail -n 1 >"$dir/token"
}
# api METHOD PATH [JSON]: prints the status, leaves the answer in $answer.
# The token goes in on stdin, out of sight of the process list.
answer=$(mktemp)
trap 'rm -f "$answer"' EXIT
api() {
  printf 'header = "Authorization: token %s"\n' "$(cat "$dir/token")" |
    curl -sS -K - -o "$answer" -w '%{http_code}' -X "$1" -H 'Content-Type: application/json' \
      ${3:+--data "$3"} "http://localhost:3000/api/v1$2"
}
[ -s "$dir/token" ] || new_token
status=$(api GET "/repos/slate/$REPO")
if [ "$status" = 401 ]; then
  new_token
  status=$(api GET "/repos/slate/$REPO")
fi
if [ "$status" = 404 ]; then
  if [ "$WANT" = get ]; then
    api GET "/user/repos?limit=50" >/dev/null
    has=$(grep -o '"full_name":"slate/[^"]*"' "$answer" | sed 's/.*slate\///; s/"//' | sort -u | tr '\n' ' ' | sed 's/ $//; s/ /, /g')
    fail "The server has no Space called $REPO. It has: ${has:-none yet}."
  fi
  status=$(api POST /user/repos "{\"name\":\"$REPO\",\"private\":true}")
  [ "$status" = 201 ] || fail "Forgejo couldn't make $REPO ($status)."
elif [ "$status" != 200 ]; then
  fail "Forgejo couldn't look up $REPO ($status)."
fi
status=$(api POST "/repos/slate/$REPO/keys" "{\"title\":\"$TITLE\",\"key\":\"$KEY\",\"read_only\":false}")
case "$status" in
  201) ;;
  # 422: this key is there from an earlier time.
  422) ;;
  *) fail "Forgejo didn't take this computer's key ($status)." ;;
esac
INSIDE

ssh_port=$(port_of 22)
host_key=$($DOCKER exec "$NAME" cat /data/ssh/ssh_host_ed25519_key.pub | cut -d ' ' -f 1,2)
[ -n "$ssh_port" ] && [ -n "$host_key" ] || fail "Forgejo is running but its SSH isn't."
echo "slate-host-key: $host_key"
echo "slate-ready: $ssh_port"
