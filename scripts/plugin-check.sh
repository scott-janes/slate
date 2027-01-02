#!/usr/bin/env bash
# The sw plugin's guardrail (plugin/): manifest, skill names, adapter boundaries, cross-links.
set -euo pipefail
cd "$(dirname "$0")/../plugin"
fail=0
err() { echo "plugin-check: $*" >&2; fail=1; }

for f in .claude-plugin/plugin.json .claude-plugin/marketplace.json; do
  python3 -m json.tool "$f" >/dev/null 2>&1 || err "$f is not valid JSON"
done

listed=$(python3 -c 'import json;print("\n".join(json.load(open(".claude-plugin/plugin.json"))["skills"]))')
for p in $listed; do
  d=${p#./}
  [ -f "$d/SKILL.md" ] || { err "plugin.json lists $p but $d/SKILL.md is missing"; continue; }
  name=$(sed -n 's/^name: *//p' "$d/SKILL.md" | head -1)
  [ "$name" = "$(basename "$d")" ] || err "$d/SKILL.md has name '$name', expected '$(basename "$d")'"
done
for d in skills/*/; do
  d=${d%/}
  grep -qx "./$d" <<<"$listed" || err "$d is not listed in plugin.json"
done

# Only the adapters (notebook, jira) may name backend tools.
if grep -nE 'mcp__|set_page|set_task|answer_grill|create_from_template|create_tickets|create_grill_round|getJiraIssue|createJiraIssue|getAccessibleAtlassianResources' \
    skills/*/SKILL.md | grep -vE '^skills/(notebook|jira)/'; then
  err "backend tool names outside skills/notebook and skills/jira (above)"
fi

# ../<skill>/SKILL.md links must resolve.
while IFS=: read -r file _ ref; do
  target="$(dirname "$file")/$ref"
  [ -f "$target" ] || err "$file links $ref, which does not exist"
done < <(grep -noE '\.\./[a-z-]+/SKILL\.md' skills/*/SKILL.md || true)

# hooks/hooks.json: each of Claude Code's turn hooks runs `slate hook <event>`
# (agent activity), and can never fail Claude.
if [ ! -f hooks/hooks.json ]; then
  err "hooks/hooks.json is missing"
elif ! python3 -m json.tool hooks/hooks.json >/dev/null 2>&1; then
  err "hooks/hooks.json is not valid JSON"
else
  for event in UserPromptSubmit Stop SessionEnd; do
    cmd=$(python3 -c 'import json,sys
h=json.load(open("hooks/hooks.json"))["hooks"].get(sys.argv[1],[])
print("\n".join(x["command"] for m in h for x in m.get("hooks",[]) if x.get("type")=="command"))' "$event")
    grep -q "slate hook $event" <<<"$cmd" || err "hooks/hooks.json: $event doesn't run 'slate hook $event'"
    grep -q '|| true' <<<"$cmd" || err "hooks/hooks.json: $event's command can fail (end it with '|| true')"
  done
fi

[ $fail -eq 0 ] && echo "plugin-check: ok"
exit $fail
