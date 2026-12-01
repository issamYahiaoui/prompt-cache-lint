#!/usr/bin/env bash
# Fail if any commit subject in RANGE is not a conventional commit.
# Usage: scripts/check_commits.sh <base>..<head>
set -euo pipefail
range="${1:?usage: check_commits.sh base..head}"
pattern='^(feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert)(\([a-z0-9._/-]+\))?!?: .+'
bad=0
while IFS= read -r subject; do
  if [[ "$subject" =~ ^Merge\  ]]; then continue; fi
  if ! [[ "$subject" =~ $pattern ]]; then
    echo "not a conventional commit: $subject"
    bad=1
  fi
done < <(git log --format=%s "$range")
exit "$bad"
