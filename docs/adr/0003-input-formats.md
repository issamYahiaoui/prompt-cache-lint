# 3. Tolerant readers for request logs and tapes

Date: 2026-12-01. Status: accepted.

## Context

Recorded requests arrive as raw request bodies, JSON arrays, JSON Lines, or tapes written
by `llm-replay-proxy`. The tape repository is not readable from the session that built
this, so its exact schema could not be checked.

## Decision

One reader (`adapters::readers::records`) accepts, per file: a single body, an array, JSON
Lines, or an object holding `interactions`, `entries` or `requests`. An entry is a body or
an object whose `request` has a `body` (object or JSON string) and optionally `url`, `uri`
or `path`. Entries without an LLM request body are skipped. Bodies are deserialised into
typed `serde` structs, which is the validation at the boundary. The provider comes from
the URL when present (`/messages`, `/chat/completions`), otherwise from the body's shape,
and `--provider` overrides both.

## Consequences

Most logging setups work without configuration. Verifying the reader against real
`llm-replay-proxy` tapes is the first backlog item.
