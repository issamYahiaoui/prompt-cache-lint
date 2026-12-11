//! Price tables: the versioned table built into the binary, or one read from disk.

use std::path::Path;

use crate::domain::cost::PriceTable;

/// The table shipped with this version. Update it with `prices/README.md`.
const BUILTIN: &str = include_str!("../../prices/2026-12-11.json");

#[derive(Debug, thiserror::Error)]
pub enum PriceError {
    #[error("cannot read price table {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid price table {path}: {source}")]
    Invalid {
        path: String,
        #[source]
        source: serde_json::Error,
    },
}

fn parse(path: &str, text: &str) -> Result<PriceTable, PriceError> {
    serde_json::from_str(text).map_err(|source| PriceError::Invalid {
        path: path.to_string(),
        source,
    })
}

/// The built-in table.
pub fn builtin() -> PriceTable {
    // The file is compiled in and covered by a test, so this cannot fail at run time.
    parse("builtin", BUILTIN).expect("built-in price table is valid")
}

/// A table from a JSON file with the same shape as `prices/*.json`.
pub fn from_file(path: &Path) -> Result<PriceTable, PriceError> {
    let name = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|source| PriceError::Io {
        path: name.clone(),
        source,
    })?;
    parse(&name, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_table_is_valid_and_dated() {
        let t = builtin();
        assert_eq!(t.version, "2026-12-11");
        assert_eq!(t.min_cache_tokens("claude-sonnet-5-5"), 512);
        assert_eq!(t.min_cache_tokens("claude-haiku-4-5-20251001"), 4096);
        assert!(t.models.iter().all(|m| m.min_cache_tokens.is_some()));
        assert!(
            t.models
                .iter()
                .all(|m| m.cache_write_1h.is_some_and(|w| w > m.cache_write))
        );
        assert!(t.lookup("claude-sonnet-5-5").is_some());
        assert!(
            t.models
                .iter()
                .all(|m| m.cache_read < m.input && m.cache_write >= m.input)
        );
    }

    #[test]
    fn invalid_file_is_reported() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("p.json");
        std::fs::write(&path, "{}").expect("write");
        assert!(matches!(from_file(&path), Err(PriceError::Invalid { .. })));
    }
}
