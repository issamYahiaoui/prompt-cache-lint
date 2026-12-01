#!/usr/bin/env bash
# Assemble site/dist for Cloudflare: page, demo, walkthrough and a sample report.
# Expects `prompt-cache-lint` on PATH (`make site` arranges that).
set -euo pipefail
cd "$(dirname "$0")/.."
out=site/dist
rm -rf "$out" && mkdir -p "$out"
cp site/404.html assets/logo-light.svg assets/logo-dark.svg assets/demo.gif assets/demo.png docs/walkthrough.mp4 "$out/"
prompt-cache-lint fixtures/broken --no-color --fail-on never > "$out/report.txt"
prompt-cache-lint fixtures/broken --format json --fail-on never > "$out/report.json"
version="$(prompt-cache-lint --version | awk '{print $2}')"
python3 - "$out" "$version" <<'PY'
import html, sys
out, version = sys.argv[1], sys.argv[2]
page = open("site/index.html", encoding="utf-8").read()
report = html.escape(open(f"{out}/report.txt", encoding="utf-8").read())
open(f"{out}/index.html", "w", encoding="utf-8").write(page.replace("__VERSION__", version).replace("__REPORT__", report))
PY
echo "site built in $out"
