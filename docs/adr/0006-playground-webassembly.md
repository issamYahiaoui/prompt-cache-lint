# 6. A browser playground on WebAssembly

Date: 2026-12-03. Status: accepted.

## Context

People should be able to try Thrift in a few seconds, without installing a binary or
cloning the repository. The live site is static (Workers static assets), and a lint
must never send someone's prompts to a server.

## Decision

- `playground/` is a separate `cdylib` crate that depends on the main crate by path and is
  compiled to `wasm32-unknown-unknown`. It reuses the `TextSource` reader, the rules, the
  built-in price table and the plain terminal renderer, so the browser and the CLI give
  the same findings.
- The page talks to the module through three exported functions (`thrift_alloc`,
  `thrift_lint`, `thrift_output`) that pass UTF-8 in and JSON out. No glue generator such
  as `wasm-bindgen` is needed, and the CLI's dependency count does not change. The crate
  has its own lock file and stays out of the CLI's build and Docker image.
- Input is capped at 1 MB, in the page and in the module. Errors come back as readable
  messages; a trap re-creates the instance.
- No server code: the page loads its own files and nothing else. There is nothing to rate
  limit or log, and no provider key is asked for or accepted.
- Four examples ship as files beside the page; the first one is filled into the page at
  build time, so it opens with a result.
- Playwright tests in `e2e/` drive the default example, an edited input, an error and the
  theme switch. CI runs them against the built site, and the release workflow runs them
  against the live URL after each deploy.

## Consequences

The module is about 1.1 MB and loads once per visit. Every change to the rules reaches the
playground with the next release, because the site build compiles it from the same source.
