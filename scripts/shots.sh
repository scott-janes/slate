#!/bin/sh
# Screenshots of every screen (`make shots`): the UI over the test fakes and
# the fixture Space (app/ui/src/shots), served by Vite and rendered by
# headless Chrome at 1440x900, 2x, in a dark and a light theme, into
# target/shots/<screen>-<theme>.png.
#
#   scripts/shots.sh                 every screen, both themes
#   ONLY=board scripts/shots.sh      the screens whose name contains "board"
#   THEMES=slate-light scripts/shots.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/target/shots"
port=${SHOTS_PORT:-1437}
chrome=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
themes=${THEMES:-"tokyo-night-moon slate-light"}
only=${ONLY:-}

[ -x "$chrome" ] || { echo "no Chrome at $chrome: set CHROME"; exit 1; }
mkdir -p "$out"
profile=$(mktemp -d)
log="$out/vite.log"

if curl -s "http://localhost:$port/" >/dev/null 2>&1; then
  echo "port $port is in use: set SHOTS_PORT"
  exit 1
fi
cd "$root/app"
# Vite itself (not through pnpm), so the trap stops it.
node_modules/.bin/vite --port "$port" --strictPort >"$log" 2>&1 &
vite=$!
trap 'kill $vite 2>/dev/null || true; rm -rf "$profile"' EXIT INT TERM

i=0
until curl -sf "http://localhost:$port/shots.html" >/dev/null; do
  i=$((i + 1))
  [ $i -lt 100 ] || { echo "Vite didn't start: see $log"; exit 1; }
  sleep 0.2
done

V1=projects/slate/plans/2026-12-24-v1
BIG=projects/slate/plans/2026-12-26-v1

# <name> <query>: one screen. Steps are comma separated (see harness.ts).
SCREENS="
01-today|mode=today
02-write|mode=write&page=$V1/plan.md&steps=focus:editor,key:j,key:j,key:j,key:j,key:j
02b-write-pills|mode=write&page=$V1/tickets/TICK-009-board-filters.md&steps=focus:editor
02c-write-pill-menu|mode=write&page=$V1/tickets/TICK-009-board-filters.md&steps=click:%5Bdata-pill%3Dstatus%5D,wait:300
03-board|mode=plan&steps=focus:view,key:SPACE,key:e,key:l,key:j
03i-board-compact|mode=plan&density=compact&many=1&steps=focus:view,key:l,key:l
03j-board-comfortable-many|mode=plan&many=1&steps=focus:view,key:l,key:l
03b-board-sidebar|mode=plan&steps=focus:view,key:j
03c-board-expanded|mode=plan&big=1&steps=click:%5Bdata-card%3D%22$BIG/plan.md%22%5D,focus:view,key:j,key:j
03m-board-expanded-done|mode=plan&big=1&steps=click:%5Bdata-card%3D%22$BIG/plan.md%22%5D,focus:view,key:j,key:j,key:j,key:j,key:j,key:j,key:j,key:l,wait:200
03d-board-empty-awaiting|mode=plan&steps=select:%5Baria-label%3DProject%5D=budget-app,focus:view
03f-board-pipeline|mode=plan&steps=focus:view,key:l,key:l,key:i,wait:400
03g-board-stack|mode=plan&steps=focus:view,key:l,key:l,key:s,wait:400
03h-board-next-steps|mode=plan
03e-board-done|mode=plan&steps=focus:view,key:l,key:l,key:l,key:l,key:l,key:l,key:l
03k-board-filters-set|mode=plan&steps=select:%5Baria-label%3DProject%5D=slate,focus:view,key:d,wait:300
03l-board-filters-open|mode=plan&steps=click:%5Baria-controls%3Dboard-filters%5D,wait:300
04-grill|mode=write&page=$V1/grill/round-02.md
04c-grill-answered|mode=write&page=$V1/grill/round-02.md&steps=focus:%5Bdata-testid%3Dgrill-form%5D,key:2,key:ctrl%2Bs,wait:300,type:Five%20columns,key:ctrl%2Bs,wait:300
04b-grill-plan|mode=plan&steps=focus:view,key:j,key:j,key:j,key:CR,wait:300
05b-search|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,key:f,key:g,wait:300,type:grill,wait:400
05c-search-semantic|mode=write&page=$V1/plan.md&semantic=1&steps=focus:editor,key:SPACE,key:f,key:g,wait:300,type:how%20do%20agents%20ask%20me%20questions,key:ctrl%2Bs,wait:400
05-picker|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,key:f,key:f,wait:300,type:plan
06-whichkey|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,wait:900
07-settings|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,key:COMMA,wait:300
08-help|mode=plan&steps=focus:view,key:SPACE,key:?,wait:300
09-file|mode=write&page=inbox/csv-import.md&steps=click:[data-unfiled]
10-palette|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,key::,wait:300
11-zen|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,key:z
12-agent-panel|mode=write&page=$V1/plan.md&agents=1&presence=1&steps=focus:editor,key:SPACE,key:a,key:a,wait:300,agent:demo
14-capture|mode=today&steps=focus:view,key:meta%2Bshift%2BSPACE,wait:300,type:Plan%20a%20CSV%20import%20for%20the%20budget%20app,wait:400
15-settings-notifications|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,key:COMMA,wait:300,click:%5Bdata-section%3Dnotifications%5D,wait:400
15b-settings-search|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,key:COMMA,wait:300,click:%5Bdata-section%3Dsearch%5D,wait:400
11b-similar|mode=write&page=$V1/plan.md&semantic=1&steps=click:%5Bdata-source%3Dsimilar%5D,wait:400
16-review|mode=review&steps=focus:view,key:],key:c,wait:300
16b-review-inline|mode=review&steps=focus:view,key:SPACE,key:g,key:d,wait:300
16d-review-code|mode=review&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:1,wait:300,key:],key:c,wait:300
16f-review-code-hunks|mode=review&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:g,key:w,wait:300,key:a,key:s,wait:300
16i-review-code-hunks-nit|mode=review&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:g,key:w,wait:300,key:a,key:n,wait:300
16j-review-code-summary|mode=review&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:g,key:w,wait:300,key:a,key:s,click:.bar%20.flex-1%20%2B%20button,wait:300
16k-review-code-tour|mode=review&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:g,key:w,wait:300,key:3,wait:300
16l-review-code-tour-unsure|mode=review&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:g,key:w,wait:300,key:3,key:j,wait:300
16m-review-code-tour-writer|mode=review&writer=1&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:g,key:w,wait:300,key:3,wait:300
16g-review-code-split|mode=review&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:1,wait:300,key:SPACE,key:g,key:d,wait:600
16h-review-code-commits|mode=review&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:1,wait:300,key:g,key:w,wait:300,key:g,key:c,wait:600
16e-review-code-comment|mode=review&steps=click:%5Bdata-kind%3Dcode%5D,wait:600,key:1,wait:300,key:j,key:c,type:Say%20why%20in%20the%20commit.,wait:300
16c-write-gitsigns|mode=write&page=$V1/plan.md&steps=focus:editor,key:j,key:j,key:j,key:j,key:j,key:j,key:j,key:j,wait:300
20-insights|mode=insights&steps=focus:view,wait:400
20b-insights-drill|mode=insights&steps=focus:view,key:5,key:CR,wait:400
20c-settings-insights|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,key:COMMA,wait:300,click:%5Bdata-section%3Dinsights%5D,wait:400
17-run-button|mode=write&page=$V1/tickets/TICK-009-board-filters.md&steps=focus:editor
17b-run-menu|mode=write&page=$V1/tickets/TICK-009-board-filters.md&steps=click:%5Baria-label%3D%22More%20ways%20to%20run%22%5D,wait:300
17c-sessions|mode=write&page=$V1/plan.md&sessions=1&steps=click:%5Bdata-testid%3Dsession-chip%5D,wait:400,key:l,wait:200
17d-sessions-conversation|mode=write&page=$V1/plan.md&sessions=1&steps=click:%5Bdata-testid%3Dsession-chip%5D,wait:400,key:v,wait:400
17e-board-run|mode=plan&steps=focus:view,key:l,key:l
17f-agents-tab|mode=plan&sessions=1&steps=click:%5Baria-label%3DSources%5D%20%5Brole%3Dtab%5D:nth-child(4),wait:400
18-card-menu|mode=plan&steps=contextmenu:%5Bdata-card%3D%22$V1/plan.md%22%5D,wait:300
18b-tree-menu|mode=write&page=$V1/plan.md&steps=contextmenu:%5Baria-label%3DSidebar%5D%20%5Bdata-path%3D%22$V1/plan.md%22%5D,wait:300
15c-settings-spaces|mode=write&page=$V1/plan.md&synced=1&steps=focus:editor,key:SPACE,key:COMMA,wait:300,click:%5Bdata-section%3Dspaces%5D,wait:600,scroll:fieldset:has(%5Baria-label%3D%22Remote%20URL%20for%20chalk%22%5D),wait:200
13b-settings-agents-tour|mode=write&page=$V1/plan.md&writer=1&steps=focus:editor,key:SPACE,key:COMMA,wait:300,click:%5Bdata-section%3Dagents%5D,wait:600,scroll:%5Bdata-step%3Dtour%5D,wait:300
13-settings-agents|mode=write&page=$V1/plan.md&steps=focus:editor,key:SPACE,key:COMMA,wait:300,click:%5Bdata-section%3Dagents%5D,wait:400
30-start-1-create|start=0
30-start-2-connect|start=1&steps=focus:view,key:meta%2BCOMMA,wait:300,click:%5Bdata-section%3Dagents%5D,wait:600
30-start-3-add-todo|start=1&steps=focus:view,key:a,wait:300,type:Word%20count%20in%20the%20status%20bar,wait:200
30-start-4-todo|start=1&steps=focus:view,key:a,wait:300,type:Word%20count%20in%20the%20status%20bar,key:CR,wait:400
30-start-5-plan-made|start=1&steps=focus:view,key:a,wait:300,type:Word%20count%20in%20the%20status%20bar,key:CR,wait:400,focus:view,key:P,wait:500
30-start-6-plan-open|start=2
30-start-7-run-project|start=2&steps=click:%5Bdata-action%3Dagent-run%5D,wait:500
30-start-8-round|start=3&steps=focus:%5Bdata-testid%3Dgrill-form%5D,key:ctrl%2By,wait:400
30-start-9-build|start=4&steps=focus:view
30-start-10-today|start=5
"

echo "$SCREENS" | while IFS='|' read -r name query; do
  [ -n "$name" ] || continue
  case "$name" in *"$only"*) ;; *) continue ;; esac
  for theme in $themes; do
    short=$(echo "$theme" | sed 's/^tokyo-night-//; s/^slate-//')
    file="$out/$name-$short.png"
    "$chrome" --headless=new --disable-gpu --hide-scrollbars --window-size=1440,900 \
      --force-device-scale-factor=2 --virtual-time-budget=8000 --user-data-dir="$profile" \
      --screenshot="$file" "http://localhost:$port/shots.html?theme=$theme&$query" >/dev/null 2>&1
    echo "$file"
  done
done
