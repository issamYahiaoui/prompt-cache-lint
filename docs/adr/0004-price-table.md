# 4. A dated price table compiled into the binary

Date: 2026-12-01. Status: accepted.

## Context

Wasted spend needs prices, prices change, and a linter in CI must not fetch them.

## Decision

`prices/<date>.json` holds input, output, cache-write (5-minute) and cache-read prices per
million tokens, with the date read and the source URL. The newest file is compiled into
the binary with `include_str!`; `--prices <file>` replaces it. A model matches its exact
id or the longest id that prefixes it followed by `-`, so dated ids such as
`claude-haiku-4-5-20251001` resolve. Unpriced models are listed in the report instead of
being counted as free.

Platform ids (added 2026-12-14) are reduced to the Claude API id before the lookup, rather
than listed in the table: the inference profile ARN keeps its last path segment, the
Bedrock routing prefix (`global.`, `us.`, ...) and `anthropic.` go, a `-v1` or `-v1:0`
suffix goes, and Vertex AI's `@` before a snapshot date becomes `-`. One rule covers every
current and future model, and the table stays one row per model. Platform calls are priced
at Claude API prices, which equal the global endpoints; regional endpoints cost 10 percent
more on Claude 4.5 and later, which the estimate does not add.

The first table lists Anthropic models, read from the official pricing page on
2026-12-01. OpenAI's pricing page was not reachable at the time, so OpenAI
models are not priced yet; their findings still report lost tokens.

## Consequences

Every report states which table it used. Updating prices is a reviewed pull request
(`prices/README.md`).
