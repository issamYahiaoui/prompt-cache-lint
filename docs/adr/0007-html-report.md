# 7. A self-contained HTML report

Date: 2026-12-16. Status: accepted.

## Context

The terminal report needs a terminal, and the JSON and SARIF reports need a tool to read
them. Someone reviewing a pull request, or visiting the live site, should be able to see
each finding with its changed bytes in a browser. The page must work as a single file: a
CI artifact is downloaded and opened from disk, with nothing beside it.

## Decision

- `--format html` is one more renderer in `adapters/render`, next to text, JSON and SARIF.
  It reads the same `Report`, so every format shows the same findings and totals.
- The site's stylesheets (`ink.css`, `thrift.css`) and script (`ink.js`) are compiled into
  the binary with `include_str!` and inlined into the page. The report then looks and
  behaves like the live site (themes, diff highlighting, a sortable table, a JSON tree)
  with no second copy of the styles to keep in sync. A test fails if an inlined file could
  close its own `<style>` or `<script>` tag.
- Fonts are not embedded: five font files would add about 100 KB to every report and to
  the binary. The stylesheet loads them from `fonts/` beside the page, which the live site
  serves; elsewhere the page falls back to system fonts.
- All recorded text is HTML-escaped, so a prompt that contains markup is shown, not run.
  The JSON report is embedded as escaped text and turned into a tree by the script.
- The release builds the page for the broken fixtures into the site as `/report.html`; the
  smoke test fetches it and the browser tests check its layout, sorting and filtering.

## Consequences

The binary grows by the size of the inlined files (about 27 KB). A change to the site's
styles reaches the HTML report with the next build. The page needs JavaScript only for
sorting, filtering, highlighting and the JSON tree; without it, every finding is still
readable.
