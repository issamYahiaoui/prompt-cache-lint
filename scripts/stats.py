#!/usr/bin/env python3
"""Generate the README "By the numbers" table.

  python3 scripts/stats.py           measure everything, write bench/stats.json, update README
  python3 scripts/stats.py --check   recompute the deterministic numbers and fail if
                                     bench/stats.json or the README table is out of date

Performance rows come from bench/results.json, written by `make bench`.
"""
import json
import os
import re
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STATS = os.path.join(ROOT, "bench", "stats.json")
RESULTS = os.path.join(ROOT, "bench", "results.json")
README = os.path.join(ROOT, "README.md")
START, END = "<!-- NUMBERS:START -->", "<!-- NUMBERS:END -->"
TARGET = "x86_64-unknown-linux-musl"


def sh(*cmd, capture=True):
    out = subprocess.run(cmd, cwd=ROOT, check=True, text=True, capture_output=capture)
    return out.stdout if capture else ""


def inline_test_lines():
    """Code lines inside `#[cfg(test)]` modules under src/ (to the end of the file)."""
    total = 0
    for base, _, files in os.walk(os.path.join(ROOT, "src")):
        for name in files:
            if not name.endswith(".rs"):
                continue
            lines = open(os.path.join(base, name), encoding="utf-8").read().splitlines()
            idx = next((i for i, l in enumerate(lines) if l.strip() == "#[cfg(test)]"), None)
            if idx is not None:
                total += sum(1 for l in lines[idx:] if l.strip() and not l.strip().startswith("//"))
    return total


def rust_code(*paths):
    data = json.loads(sh("tokei", *paths, "--output", "json"))
    return data.get("Rust", {}).get("code", 0)


def size():
    inline = inline_test_lines()
    return {"source_lines": rust_code("src") - inline, "test_lines": rust_code("tests", "benches") + inline}


def test_count():
    listed = sh("cargo", "test", "--quiet", "--", "--list")
    return sum(1 for line in listed.splitlines() if line.endswith(": test"))


def direct_deps():
    meta = json.loads(sh("cargo", "metadata", "--format-version", "1", "--no-deps"))
    return sum(1 for d in meta["packages"][0]["dependencies"] if d["kind"] is None)


def deterministic():
    return {**size(), "tests": test_count(), "direct_dependencies": direct_deps()}


def measured():
    sh("cargo", "test", "--quiet", "--no-run")
    start = time.monotonic()
    sh("cargo", "test", "--quiet")
    wall = time.monotonic() - start
    cov = json.loads(sh("cargo", "llvm-cov", "--quiet", "--summary-only", "--json"))
    sh("cargo", "build", "--quiet", "--release", "--target", TARGET)
    binary = os.path.getsize(os.path.join(ROOT, "target", TARGET, "release", "prompt-cache-lint"))
    return {
        "test_wall_seconds": round(wall, 2),
        "line_coverage_percent": round(cov["data"][0]["totals"]["lines"]["percent"], 1),
        "binary_bytes": binary,
    }


def table(stats, bench):
    mb = stats["binary_bytes"] / 1_000_000
    rows = [
        ("Source", f"{stats['source_lines']:,} lines of Rust",
         "`tokei` code lines in `src/`, inline `#[cfg(test)]` modules excluded"),
        ("Tests", f"{stats['test_lines']:,} lines; {stats['tests']} tests, "
         f"{stats['line_coverage_percent']} % line coverage, {stats['test_wall_seconds']} s",
         "`cargo test` (wall time after build), `cargo llvm-cov`"),
        ("Dependencies", f"{stats['direct_dependencies']} direct runtime crates", "`cargo metadata`"),
        ("Binary", f"{mb:.1f} MB, static", f"`cargo build --release --target {TARGET}`"),
        ("Throughput", f"p50 {bench['p50']:,.0f} requests/s; p95 {bench['p95_slowest']:,.0f} requests/s",
         f"`make bench`: {bench['corpus']['requests']:,} requests, {bench['warmup_runs']} warm-up + "
         f"{bench['runs']} runs (p95 = slowest 5 %), {bench['machine']}, commit `{bench['commit']}`, {bench['date']}"),
    ]
    lines = ["| Metric | Value | How it was measured |", "|---|---|---|"]
    lines += [f"| {a} | {b} | {c} |" for a, b, c in rows]
    return "\n".join(lines)


HEAD_START, HEAD_END = "<!-- HEADLINE:START -->", "<!-- HEADLINE:END -->"


def headline(stats, bench):
    return (f"Thrift lints **{bench['p50']:,.0f} recorded requests per second** (p50, parsing included, "
            f"one thread) from a static binary of {stats['binary_bytes'] / 1_000_000:.1f} MB.")


def replace_block(text, start, end, body):
    block = f"{start}\n{body}\n{end}"
    return re.sub(re.escape(start) + ".*?" + re.escape(end), lambda _: block, text, flags=re.S)


def render(readme, stats, bench):
    readme = replace_block(readme, HEAD_START, HEAD_END, headline(stats, bench))
    return replace_block(readme, START, END, table(stats, bench))


def main():
    bench = json.load(open(RESULTS))
    readme = open(README, encoding="utf-8").read()
    if "--check" in sys.argv:
        stats = json.load(open(STATS))
        fresh = deterministic()
        stale = {k: (stats.get(k), v) for k, v in fresh.items() if stats.get(k) != v}
        if stale:
            sys.exit(f"bench/stats.json is out of date (recorded, actual): {stale}; run `make stats`")
        if render(readme, stats, bench) != readme:
            sys.exit("README 'By the numbers' table is out of date; run `make stats`")
        print("numbers are up to date")
        return
    stats = {**deterministic(), **measured()}
    with open(STATS, "w") as f:
        f.write(json.dumps(stats, indent=2) + "\n")
    with open(README, "w", encoding="utf-8") as f:
        f.write(render(readme, stats, bench))
    print(table(stats, bench))


if __name__ == "__main__":
    main()
