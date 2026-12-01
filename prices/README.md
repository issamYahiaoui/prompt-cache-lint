# Price tables

`2026-12-01.json` is compiled into the binary. Prices are USD per million tokens, read from
<https://platform.claude.com/docs/en/about-claude/pricing> on 2026-12-01.

| Field | Meaning |
|---|---|
| `input` | Base input price |
| `cache_write` | 5-minute cache write |
| `cache_read` | Cache hit and refresh |
| `output` | Output price |

Haiku 5.5 uses its price for prompts up to 100,000 tokens.

## Updating

1. Copy the newest file to `prices/<today>.json` and edit the prices from the provider's
   official page; set `version` to today's date and `source` to the page URL.
2. Point `BUILTIN` in `src/adapters/prices.rs` and the version test at the new file.
3. Open a pull request with `fix(prices): ...` so the change gets a release.

To use other prices without a release, pass `--prices my-prices.json` with the same shape.
