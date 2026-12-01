# 1. Ports and adapters in one crate, rules as strategies

Date: 2026-12-01. Status: accepted.

## Context

Thrift is a single static binary of under 2,000 lines. The series standard asks for
`domain`, `application`, `adapters` and a thin transport layer, with dependencies pointing
inward, and names patterns only where they remove a real problem.

## Decision

- One crate, four modules: `domain` (request model, volatile detection, byte diff, cache
  analysis, cost, rules; no I/O), `application` (the `lint` use case and the
  `RequestSource` port), `adapters` (file readers, price tables, terminal and JSON
  renderers), `cli` (clap parsing, exit codes).
- Rules use the **strategy** pattern behind a `Rule` trait, and a **registry**
  (`domain::rules::registry`) fixes the order they run and report in. Adding a rule is one
  file and one registry line.
- Input sits behind the `RequestSource` port, so a future reader (an HTTP log, a proxy
  database) is an adapter and the use case does not change.
- Errors are typed with `thiserror` inside (`SourceError`, `PriceError`) and mapped to a
  message and exit code 2 at the CLI.

## Consequences

No workspace or extra crates to maintain. The domain is tested without files; the CLI is
tested end to end over committed fixtures.
