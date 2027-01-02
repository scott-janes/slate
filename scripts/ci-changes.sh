#!/bin/sh
# Which of CI's jobs a change needs. Usage: ci-changes.sh <base> <head>
# [root]. Prints `code=` (the checks) and `rust=` (Rust on other systems
# too), true or false, for $GITHUB_OUTPUT. With no base, or one git hasn't
# got (a branch's first push), both are true.
set -eu
base="${1:-}"
head="${2:-HEAD}"
cd "${3:-$(dirname "$0")/..}"

code=false
rust=false
if [ -z "$base" ] || ! git cat-file -e "$base^{commit}" 2>/dev/null; then
  code=true
  rust=true
else
  # Where the branches parted, so main's own newer commits don't count.
  from=$(git merge-base "$base" "$head")
  files=$(git diff --name-only "$from" "$head")
  while IFS= read -r file; do
    case "$file" in
      "") ;;
      # Bundled into the app and read by tests of both kinds.
      docs/help/* | docs/space-format/*) code=true rust=true ;;
      site/*.md) code=true ;;
      docs/* | *.md)
        case "$file" in
          # The skills slate ships, and the tests' fixture Pages.
          plugin/* | app/* | core/* | mcp/*) code=true rust=true ;;
        esac ;;
      LICENSE | .gitignore) ;;
      # The website: the UI job builds it.
      site/* | scripts/site.mjs | .github/workflows/pages.yml) code=true ;;
      app/ui/* | app/pnpm-lock.yaml | app/vite.config.ts) code=true ;;
      *) code=true rust=true ;;
    esac
  done <<LIST
$files
LIST
fi
echo "code=$code"
echo "rust=$rust"
