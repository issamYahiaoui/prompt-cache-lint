# 2. How cache reuse and wasted spend are estimated

Date: 2026-12-01. Status: accepted.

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
- A lost token costs `cache_write - cache_read` with explicit caching (a miss rewrites the
  cache) and `input - cache_read` with automatic caching. Totals are per observed request;
  nothing is extrapolated.
- The cost goes to the finding that explains the divergence. When no rule explains it, a
  `prefix-changed` warning carries it, so every lost token is accounted for.

## Consequences

Numbers are estimates with stated rules, good for ranking problems and for CI gates, not
for invoicing. Minimum cacheable lengths, the 1-hour cache, cache lookback windows and
OpenAI's 128-token granularity are not modelled yet (see `BACKLOG.md`).
