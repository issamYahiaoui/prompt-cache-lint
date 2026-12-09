# JSON report

`prompt-cache-lint --format json` prints one object. Fields are stable within a minor version.

| Field | Type | Meaning |
|---|---|---|
| `version` | string | Thrift version |
| `prices.version`, `prices.source` | string | Price table date and where it was read |
| `requests` | number | Requests read |
| `pairs` | number | Requests compared with a previous request for the same model |
| `findings[]` | array | See below |
| `totals.errors`, `totals.warnings` | number | Counts by severity |
| `totals.lost_tokens` | number | Estimated cached tokens lost over all findings |
| `totals.wasted_usd` | number | Estimated extra spend, priced models only |
| `totals.unpriced_models` | string[] | Models with lost tokens but no price |
| `totals.suppressed` | number | Findings accepted in the config file; left out of `findings[]` and every other total |

Each finding:

| Field | Type | Meaning |
|---|---|---|
| `rule` | string | `volatile-early`, `breakpoint-after-volatile`, `tool-order`, `system-changed`, `prefix-changed` |
| `severity` | string | `error` (the cache broke between two recorded requests) or `warning` (likely to break) |
| `request` | string | `file#entry`, 1-based |
| `line`, `column` | number | Where that entry starts in its file, 1-based; the column counts UTF-16 code units |
| `previous` | string, optional | The request it was compared with |
| `model` | string | Model id from the request |
| `location` | string | Segment label, such as `system[0]` or `tools` |
| `message` | string | What happened and what to do |
| `changed` | object, optional | `segment`, `offset` (byte in the prompt), `context`, `before`, `after` |
| `lost_tokens` | number | Cached tokens lost on this request because of this finding |
| `wasted_usd` | number, optional | Estimated extra spend; absent when the model has no price |

Exit codes: `0` nothing at or above `--fail-on`, `1` findings at or above it, `2` unreadable
input, bad price table, bad config file or bad arguments.
