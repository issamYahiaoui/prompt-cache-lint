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
the URL when present (`/messages`, `/chat/completions`, `/responses`), otherwise from the
body's shape, and `--provider` overrides both.

OpenAI Responses bodies (added 2026-12-07) carry `input` instead of `messages`. Their
`instructions` string becomes a system segment placed after the tools and before the input
items, matching how the API inserts it as a system message; leading `system` and `developer`
items extend that region. Embeddings and moderation requests also send `model` and `input`,
so an `input` body is read only when its URL contains `/responses`, or when it has
`instructions` or a list of input items (objects). A bare `{"model", "input": "text"}` with
no URL is skipped as ambiguous.

Conversation keys (added 2026-12-10): `--group-by <json-pointer>` splits each file into one
stream per key value before linting, so the lint use case still pairs requests within a
stream and does not know about keys. The pointer is resolved in the body first, then in the
entry that wrapped it; the reader keeps that entry with the body taken out, so a large body
is not held twice. Requests without the key form their own stream rather than being dropped,
so a partly keyed log still reports everything. Keys are per file: two files are separate
recordings even when their keys match.

Bedrock and Vertex AI (added 2026-12-14): both platforms take the Messages body with the
model id moved into the URL and an `anthropic_version` in the body. A body with
`anthropic_version`, `messages` and no `model` gets its model id back from the recorded
URL (`/model/{id}/invoke[-with-response-stream]`, percent-decoded, or
`/publishers/anthropic/models/{id}:[stream]rawPredict`), else from a `modelId` beside the
body, else `unknown`; it is then read as an ordinary Anthropic request. The id is kept as
recorded, so the report names what was called and requests to different inference profiles
are not paired. Bedrock's `Converse` API has its own body shape and is out of scope.

## Consequences

Most logging setups work without configuration. Verifying the reader against real
`llm-replay-proxy` tapes is the first backlog item.
