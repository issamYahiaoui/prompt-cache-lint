# Backlog

Ranked, top first. One item per session, delivered with tests and docs, then ticked.
New ideas go at the bottom.

- [ ] **Verify the tape reader against real `llm-replay-proxy` tapes.** Why: the tape shape was inferred (ADR 3). Check: a tape recorded by the current `llm-replay-proxy` release is committed under `fixtures/` and linted with the expected findings in a test. Blocked on 2026-12-02: the `llm-replay-proxy` repository is not reachable from the build session.
- [ ] **Price OpenAI models.** Why: OpenAI findings report lost tokens but no spend. Check: a dated table with current OpenAI input and cached-input prices from the official page; the `volatile-early` fixture on a GPT model reports `wasted_usd`. Blocked on 2026-12-02: OpenAI's pricing page is not reachable from the build session.
- [x] **Minimum cacheable length per model.** Why: prompts below a provider's minimum are never cached, so losses below it are not real. Check: price table carries `min_cache_tokens`; a short-prompt fixture reports no lost tokens; ADR 2 updated.
- [ ] **OpenAI Responses API bodies.** Why: newer OpenAI clients send `input` and `instructions`, which are skipped today. Check: a Responses fixture parses with instructions as the system region and triggers `system-changed`.
- [ ] **Inline suppressions and a config file.** Why: teams need to accept a known date in a prompt without `--fail-on never`. Check: `.thrift.toml` with `ignore = [{ rule, location }]` silences a fixture's warning; documented in the README.
- [ ] **SARIF output for GitHub code scanning.** Why: findings show up in the pull request's Security tab and annotations. Check: `--format sarif` validates against the SARIF 2.1.0 schema in a test; the action uploads it when asked.
- [ ] **Conversation keys instead of file order.** Why: interleaved sessions in one log pair the wrong requests. Check: `--group-by <json-pointer>` (for example `/metadata/user_id`) pairs within each group; an interleaved fixture gives the same findings as the split one.
- [ ] **1-hour cache writes.** Why: `cache_control.ttl = "1h"` writes cost more, so a miss wastes more. Check: breakpoints with `ttl: 1h` are priced at the 1-hour write price; unit test and fixture.
- [ ] **Bedrock and Vertex envelopes.** Why: Anthropic models on those platforms wrap the body differently and use other model ids. Check: one fixture per platform parses and prices through id aliases.
- [ ] **Projected monthly waste.** Why: per-recording dollars are small; teams decide on monthly numbers. Check: `--requests-per-day N` adds a projected monthly figure to the totals, with the formula in the report and README.
- [ ] **HTML report page on the live site.** Why: a visitor sees findings with highlighted bytes without a terminal. Check: `--format html` writes a self-contained page; the deploy publishes it and the smoke test fetches it.
