//! `.thrift.toml`: the project's accepted findings.
//!
//! ```toml
//! [[ignore]]
//! rule = "volatile-early"
//! location = "system[0]"   # optional; without it the rule is silenced everywhere
//! reason = "The docs date changes once a release."   # optional, for reviewers
//! ```

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::domain::finding::RuleId;
use crate::domain::suppression::{Suppression, UnknownRule};

/// File name looked up in the current directory when `--config` is not given.
pub const DEFAULT_NAME: &str = ".thrift.toml";

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read config {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid config {path}: {message}")]
    Invalid { path: String, message: String },
    #[error("invalid config {path}: {source}")]
    UnknownRule {
        path: String,
        #[source]
        source: UnknownRule,
    },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    #[serde(default)]
    ignore: Vec<IgnoreEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IgnoreEntry {
    rule: String,
    location: Option<String>,
    // Read so a typo in the key is caught, but only for people reading the file.
    #[allow(dead_code)]
    reason: Option<String>,
}

fn parse(path: &str, text: &str) -> Result<Vec<Suppression>, ConfigError> {
    let file: ConfigFile = toml::from_str(text).map_err(|e| ConfigError::Invalid {
        path: path.to_string(),
        message: e.message().to_string(),
    })?;
    file.ignore
        .into_iter()
        .map(|e| {
            let rule = e
                .rule
                .parse::<RuleId>()
                .map_err(|source| ConfigError::UnknownRule {
                    path: path.to_string(),
                    source,
                })?;
            Ok(Suppression {
                rule,
                location: e.location,
            })
        })
        .collect()
}

/// Suppressions from a config file that must exist.
pub fn from_file(path: &Path) -> Result<Vec<Suppression>, ConfigError> {
    let name = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: name.clone(),
        source,
    })?;
    parse(&name, &text)
}

/// The explicit file when given, else `.thrift.toml` in `dir` when it exists, else none.
pub fn load(explicit: Option<&Path>, dir: &Path) -> Result<Vec<Suppression>, ConfigError> {
    let path = match explicit {
        Some(p) => p.to_path_buf(),
        None => {
            let found: PathBuf = dir.join(DEFAULT_NAME);
            if !found.is_file() {
                return Ok(Vec::new());
            }
            found
        }
    };
    from_file(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rules_locations_and_reasons() {
        let s = parse(
            "t",
            r#"
            [[ignore]]
            rule = "volatile-early"
            location = "system[0]"
            reason = "docs date"

            [[ignore]]
            rule = "tool-order"
            "#,
        )
        .expect("valid");
        assert_eq!(
            s,
            vec![
                Suppression {
                    rule: RuleId::VolatileEarly,
                    location: Some("system[0]".into()),
                },
                Suppression {
                    rule: RuleId::ToolOrder,
                    location: None,
                },
            ]
        );
    }

    #[test]
    fn inline_array_form_is_accepted() {
        let s = parse("t", r#"ignore = [{ rule = "system-changed" }]"#).expect("valid");
        assert_eq!(s.len(), 1);
        assert!(parse("t", "").expect("empty is valid").is_empty());
    }

    #[test]
    fn unknown_rule_and_unknown_key_are_errors() {
        let err = parse("t", r#"ignore = [{ rule = "volatile" }]"#).expect_err("rule");
        assert!(matches!(err, ConfigError::UnknownRule { .. }), "{err}");
        let err =
            parse("t", r#"ignore = [{ rule = "tool-order", where = "x" }]"#).expect_err("key");
        assert!(matches!(err, ConfigError::Invalid { .. }), "{err}");
        assert!(matches!(
            parse("t", "ignore = ["),
            Err(ConfigError::Invalid { .. })
        ));
    }

    #[test]
    fn default_file_is_optional_but_explicit_file_is_required() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(load(None, dir.path()).expect("no file").is_empty());
        let missing = dir.path().join("nope.toml");
        assert!(matches!(
            load(Some(&missing), dir.path()),
            Err(ConfigError::Io { .. })
        ));
        std::fs::write(
            dir.path().join(DEFAULT_NAME),
            "[[ignore]]\nrule = \"tool-order\"\n",
        )
        .expect("write");
        assert_eq!(load(None, dir.path()).expect("found").len(), 1);
    }
}
