#!/usr/bin/env bash
# Assemble site/dist for Cloudflare: docs page, playground (WebAssembly), demo,
# walkthrough and a sample report (text, JSON, SARIF and HTML). Expects
# `prompt-cache-lint` on PATH and the wasm32-unknown-unknown target installed
# (`make site` arranges both).
set -euo pipefail
cd "$(dirname "$0")/.."
out=site/dist
rm -rf "$out" && mkdir -p "$out/playground/presets"

cp -R site/fonts "$out/"
cp site/ink.css site/ink.js site/thrift.css site/site.js site/favicon.svg "$out/"
cp assets/demo.gif assets/demo.png docs/walkthrough.mp4 "$out/"
cp site/playground/playground.js "$out/playground/"

# Playground examples, served as files and loaded on click.
for name in tool-order system-changed volatile-early; do
  cp "fixtures/broken/$name.jsonl" "$out/playground/presets/"
done
cp fixtures/clean/anthropic-conversation.jsonl "$out/playground/presets/clean.jsonl"

cargo build --quiet --release --locked --manifest-path playground/Cargo.toml --target wasm32-unknown-unknown
cp playground/target/wasm32-unknown-unknown/release/thrift_playground.wasm "$out/playground/thrift.wasm"

prompt-cache-lint fixtures/broken --no-color --fail-on never > "$out/report.txt"
prompt-cache-lint fixtures/broken --format json --fail-on never > "$out/report.json"
prompt-cache-lint fixtures/broken --format sarif --fail-on never > "$out/report.sarif"
prompt-cache-lint fixtures/broken --format html --fail-on never > "$out/report.html"
version="$(prompt-cache-lint --version | awk '{print $2}')"
prices="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["prices"]["version"])' "$out/report.json")"

python3 - "$out" "$version" "$prices" <<'PY'
import html, sys
out, version, prices = sys.argv[1:4]
read = lambda path: open(path, encoding="utf-8").read()
fill = {
    "__VERSION__": version,
    "__PRICES__": prices,
    "__REPORT__": html.escape(read(f"{out}/report.txt")),
    "__REPORT_JSON__": html.escape(read(f"{out}/report.json")),
    "__DEFAULT__": html.escape(read(f"{out}/playground/presets/tool-order.jsonl")),
}
for page in ["index.html", "404.html", "playground/index.html"]:
    text = read(f"site/{page}")
    for key, value in fill.items():
        text = text.replace(key, value)
    open(f"{out}/{page}", "w", encoding="utf-8").write(text)
PY
echo "site built in $out"
