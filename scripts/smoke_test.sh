#!/usr/bin/env bash
# Fail loudly unless the deployed site serves its page, playground, demo, video and sample report.
# The release workflow then drives the live playground with the Playwright tests in e2e/.
set -euo pipefail
url="${1:?usage: smoke_test.sh <url>}"
page="$(mktemp)"
trap 'rm -f "$page"' EXIT
for attempt in 1 2 3 4 5; do
  if curl -fsS "$url/" -o "$page"; then break; fi
  echo "attempt $attempt failed; retrying"; sleep $((attempt * 5))
done
grep -q "Thrift" "$page" || { echo "page does not mention Thrift"; exit 1; }
curl -fsS "$url/playground/" | grep -q "Playground" || { echo "playground page missing"; exit 1; }
for path in demo.gif walkthrough.mp4 report.txt report.json ink.css ink.js playground/playground.js playground/thrift.wasm playground/presets/clean.jsonl; do
  curl -fsS -o /dev/null "$url/$path" || { echo "missing $path"; exit 1; }
done
echo "smoke test passed: $url"
