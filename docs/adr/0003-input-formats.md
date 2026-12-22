# 3. Tolerant readers for request logs and tapes

Date: 2026-12-01. Status: accepted.

## Context

Recorded requests arrive as raw request bodies, JSON arrays, JSON Lines, or tapes written
by `llm-replay-proxy`. When this reader was first written the tape schema could not be
checked, so the tape shape was inferred; it was checked against real tapes on 2026-12-22
(see below).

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

`llm-replay-proxy` tapes (checked 2026-12-22 against its tape format version 1 and the
tapes its own record scripts commit): each tape is one file holding `version`, `sequence`,
`recorded_at`, a `request` with `method`, `path` and the JSON `body`, and a `response`. The
file name is a hash of the request, so name order is not call order, and one file alone
never forms a pair. `FileSource` therefore treats a file that is exactly one such object as
a single-exchange tape and joins the tapes of one directory into one stream, sorted by
`recorded_at` (fraction padded to nanoseconds so text order is time order), then
`sequence`, then path. Each directory is its own stream, which matches the proxy's scopes
(one subdirectory per scope). With `--group-by` the key split is applied per tape and the
pieces with the same key are joined, so conversations stay apart. Request ids keep the tape
file name, so findings point at the file to open. Real tapes are committed in
`fixtures/tapes/` and linted in a test.

## Consequences

Most logging setups work without configuration. A tape directory is linted as one
recording without flags. Tapes from different runs in the same directory are compared
across the run boundary; recording each run into its own scope avoids that.
