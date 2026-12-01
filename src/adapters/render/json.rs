//! Machine-readable report.

use crate::application::lint::Report;

/// Pretty JSON, stable field names (see `docs/report-schema.md`).
pub fn render(report: &Report) -> String {
    // `Report` holds only strings, numbers and lists, so serialisation cannot fail.
    serde_json::to_string_pretty(report).expect("report serialises") + "\n"
}
