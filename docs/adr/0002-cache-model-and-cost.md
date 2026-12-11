# 2. How cache reuse and wasted spend are estimated

Date: 2026-12-01, amended 2026-12-02 and 2026-12-11. Status: accepted.

## Context

Providers cache the longest shared prompt prefix. Anthropic caches at explicit
`cache_control` breakpoints; OpenAI and compatible APIs cache automatically. A linter
working offline over recorded requests has no token counts and no cache headers, so it has
to estimate what a request should have read from cache and what it lost.

## Decision

- A request is an ordered list of segments in the order the provider renders them:
  tools, then system, then messages. Text blocks contribute their text, other blocks
  their canonical JSON with `cache_control` removed.
- Each request is compared with the previous request **for the same model in the same
  file**. The first differing byte is the divergence; the changed bytes are that segment
  with its common prefix and suffix trimmed.
- Two requests are in the same conversation when their first message is identical.
  Across conversations only the tools and system region can be shared.
- Explicit caching: the expected hit is the furthest previous breakpoint that is still in
  range; the actual hit is the furthest breakpoint before the divergence. Automatic
  caching: the expected hit is the previous prompt (same conversation) or its tools and
  system region (otherwise); the actual hit is the shared prefix.
- Tokens are estimated as bytes / 4, rounded up. No tokenizer is shipped.
- A prefix shorter than the model's minimum cacheable length (`min_cache_tokens` in the
  price table) is never cached: a breakpoint below it is not a candidate hit, and an
  automatically cached prefix below it counts as zero. A change inside such a prefix
  still raises its finding, with no lost tokens and a note saying why. Models without a
  minimum in the table use none.
- A lost token costs `cache_write - cache_read` with explicit caching (a miss rewrites the
  cache) and `input - cache_read` with automatic caching. A breakpoint with `ttl: "1h"`
  rewrites a 1-hour entry at `cache_write_1h`. With mixed lifetimes the provider bills
  everything from the last hit to the last 1-hour breakpoint as 1-hour writes and the rest
  as 5-minute writes; lost tokens are split the same way, using the current request's
  breakpoints, because that request pays for the rewrite. Totals are per observed request;
  nothing is extrapolated.
- The cost goes to the finding that explains the divergence. When no rule explains it, a
  `prefix-changed` warning carries it, so every lost token is accounted for.

## Consequences

Numbers are estimates with stated rules, good for ranking problems and for CI gates, not
for invoicing. Cache lookback windows and
OpenAI's 128-token granularity are not modelled yet. Because tokens are estimated from bytes, a prompt
close to its minimum may be judged on the wrong side of it.
