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
| `totals.projection` | object, optional | Only with `--requests-per-day`; see below |

`totals.projection` scales the run's waste to a daily request count over a 30-day month:

| Field | Type | Meaning |
|---|---|---|
| `requests_per_day` | number | The `--requests-per-day` value |
| `days_per_month` | number | Always `30` |
| `monthly_wasted_usd` | number | `wasted_usd / requests * requests_per_day * 30`, rounded to cents; `0` when no request was read |
| `monthly_lost_tokens` | number | `lost_tokens` scaled the same way, rounded to a whole token |
| `formula` | string | The formula above, as text |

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

## SARIF

`prompt-cache-lint --format sarif` prints a [SARIF 2.1.0](https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html)
log for GitHub code scanning and other SARIF viewers. It holds one run:

- `tool.driver.rules[]`: the five rules, with descriptions and a default level
  (`prefix-changed` is a warning, the others errors).
- `results[]`: one per finding, in report order. `level` is the finding's severity;
  `message.text` names the segment, the changed bytes and the estimated cost;
  `locations[0]` points at the file and the line and column where the request starts, and
  names the request and segment as a logical location; `properties` holds the finding as
  it appears in the JSON report.
- `invocations[0].workingDirectory`: the directory Thrift ran in, so a viewer can turn
  absolute paths into repository paths. Relative input paths stay relative.
- `properties.prices` and `properties.totals`: as in the JSON report.

The log does not set `partialFingerprints`; GitHub's `upload-sarif` action computes them
from the files. The exit code follows `--fail-on`, as with the other formats.

## HTML

`prompt-cache-lint --format html` prints one self-contained page: the site's stylesheets and
script are inlined, so it opens from disk, from a CI artifact or from a web server without
other files. Only the fonts are loaded by URL, from `fonts/` beside the page; without them
the page uses system fonts. It shows:

- the totals, with the projection and its formula when `--requests-per-day` is given;
- a table of findings (severity, rule, request, segment, tokens lost, estimated cost) that
  sorts by any column and filters by text;
- each finding with its message and the changed bytes as a diff;
- the JSON report as a folding tree.

Everything read from the recordings is HTML-escaped. The page makes no network requests
besides the fonts, and it does not change between runs over the same input. The live site
publishes the page for the broken fixtures at
[`/report.html`](https://prompt-cache-lint.mr-issam-yahiaoui.workers.dev/report.html). The
exit code follows `--fail-on`, as with the other formats.
