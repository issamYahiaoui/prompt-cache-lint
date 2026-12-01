# 5. Releases, demos and the live site

Date: 2026-12-01. Status: accepted.

## Context

The series standard asks for semantic-release on `main`, versions below 1.0.0, demos
generated from scripts, and a Cloudflare deploy with a smoke test. Thrift makes no network
calls, so the OpenTelemetry and Grafana requirements (STANDARDS 4.7) have nothing to
instrument.

## Decision

- `semantic-release` runs after CI passes on `main`. A `v0.0.0` tag on the root commit is
  created once, and breaking changes map to a minor bump, so versions stay below 1.0.0.
  The `exec` plugin bumps `Cargo.toml` and regenerates the demo GIF and the walkthrough
  video; the `git` plugin commits them with `CHANGELOG.md`.
- Demos are VHS tapes in `demo/`: `demo.tape` (under 30 s) and `walkthrough.tape`
  (about 2 minutes, captions typed on screen).
- The live surface is a static site on Workers static assets (`wrangler.jsonc`): the demo,
  the walkthrough, and the report of the broken fixtures from that release. The deploy job
  is skipped with a notice without Cloudflare secrets, and a failed smoke test is
  appended to the release notes.
- crates.io publishing is written into the release workflow but disabled while the
  repository is private.
- No telemetry: the tool reads files and prints a report. If a future version talks to a
  network service, 4.7 applies from then on.

## Consequences

Every release has a changelog entry, a fresh demo and a deployed, smoke-tested page.
