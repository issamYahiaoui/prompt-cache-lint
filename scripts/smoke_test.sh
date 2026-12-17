#!/usr/bin/env bash
# Fail loudly unless the deployed site serves its page, playground, demo, video and sample report.
# The release workflow then drives the live playground with the Playwright tests in e2e/.
#
# Pages are saved to a file before searching them: `curl | grep -q` under pipefail fails when
# grep stops reading at the first match and curl is killed by SIGPIPE mid-download.
set -euo pipefail
url="${1:?usage: smoke_test.sh <url>}"
page="$(mktemp)"
trap 'rm -f "$page"' EXIT

# Fetch a path into $page, retrying while a fresh deploy propagates. Redirects are followed:
# Workers static assets answer `/report.html` with a 307 to its canonical `/report`.
fetch() {
  for attempt in 1 2 3 4 5; do
    if curl -fsSL "$url/$1" -o "$page"; then return 0; fi
    echo "GET /$1: attempt $attempt failed; retrying"; sleep $((attempt * 5))
  done
  return 1
}

# Fetch a page and require a word in it, retrying while an older version is still served.
expect() {
  for attempt in 1 2 3; do
    fetch "$1" || { echo "missing /$1"; exit 1; }
    if grep -q "$2" "$page"; then return 0; fi
    echo "/$1 does not mention $2 yet: attempt $attempt"; sleep $((attempt * 10))
  done
  echo "/$1 does not mention $2"; exit 1
}

expect "" "Thrift"
expect "playground/" "Playground"
expect "report.html" "Prompt cache report"
for path in demo.gif walkthrough.mp4 report.txt report.json report.sarif ink.css ink.js playground/playground.js playground/thrift.wasm playground/presets/clean.jsonl; do
  fetch "$path" || { echo "missing $path"; exit 1; }
done
echo "smoke test passed: $url"
