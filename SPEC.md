# Spec: prompt-cache-lint

Read `STANDARDS.md` first; it applies to everything here.

## `prompt-cache-lint` — 🧹 Thrift

**Pitch.** Find what breaks your prompt cache, offline, in CI, and put a price on it.

**Why it exists.** Providers now report cache misses, but only live, only the first
difference, and with no cost. Existing linters are tied to specific tools or runtimes. Nothing
is an offline, provider-neutral single binary over recorded requests.

**Stack.** Rust, single static binary.

**Scope.**
- Input: recorded requests, including `llm-replay-proxy` tapes and plain JSON request logs.
- Rules: volatile content early in the prompt (timestamps, ids), unstable tool ordering, system prompt changing between consecutive calls, cache breakpoints placed after volatile content.
- For each finding: the exact changed bytes between consecutive requests, and the estimated wasted spend from a versioned price table.
- Output: terminal report, JSON, and exit codes for CI. GitHub Action wrapper.

**Out of scope.** Live proxying, automatic prompt rewriting.

**Acceptance.**
- Fixture requests for each rule, with expected findings.
- A clean fixture set exits zero; a broken one exits non-zero with a readable report.
- README states the price table's date and how to update it.

**Milestones**
- [ ] M1 Request model, tape and JSON readers, first two rules, CI
- [ ] M2 Remaining rules, byte-level diff, cost estimate
- [ ] M3 Reports, exit codes, GitHub Action, README, logo and banner, ADRs
