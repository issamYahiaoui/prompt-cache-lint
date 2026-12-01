//! `RequestSource` over files and directories on disk.

use std::fs;
use std::path::{Path, PathBuf};

use super::{body, records};
use crate::application::ports::{RequestSource, RequestStream, SourceError};
use crate::domain::request::Provider;

const EXTENSIONS: [&str; 3] = ["json", "jsonl", "ndjson"];

/// Reads every `.json`, `.jsonl` and `.ndjson` file under the given paths; each file is
/// one stream.
pub struct FileSource {
    pub paths: Vec<PathBuf>,
    /// Force a provider instead of detecting it per request.
    pub provider: Option<Provider>,
}

fn io_error(path: &Path, source: std::io::Error) -> SourceError {
    SourceError::Io {
        path: path.display().to_string(),
        source,
    }
}

fn collect(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), SourceError> {
    if !path.is_dir() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    let mut children: Vec<PathBuf> = fs::read_dir(path)
        .map_err(|e| io_error(path, e))?
        .map(|e| e.map(|e| e.path()).map_err(|err| io_error(path, err)))
        .collect::<Result<_, _>>()?;
    children.sort();
    for child in children {
        let wanted = child.is_dir()
            || child
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| EXTENSIONS.contains(&e));
        if wanted {
            collect(&child, out)?;
        }
    }
    Ok(())
}

impl FileSource {
    fn read(&self, path: &Path) -> Result<RequestStream, SourceError> {
        let name = path.display().to_string();
        let text = fs::read_to_string(path).map_err(|e| io_error(path, e))?;
        let parse_error = |message: String| SourceError::Parse {
            path: name.clone(),
            message,
        };
        let recs = records::parse_records(&text).map_err(parse_error)?;
        let requests = recs
            .into_iter()
            .map(|r| {
                let provider = self
                    .provider
                    .unwrap_or_else(|| body::detect(r.url.as_deref(), &r.body));
                body::parse(format!("{name}#{}", r.index), provider, r.body)
                    .map_err(|e| parse_error(format!("entry {}: {e}", r.index)))
            })
            .collect::<Result<_, _>>()?;
        Ok(RequestStream { name, requests })
    }
}

impl RequestSource for FileSource {
    fn load(&self) -> Result<Vec<RequestStream>, SourceError> {
        let mut files = Vec::new();
        for p in &self.paths {
            collect(p, &mut files)?;
        }
        files.iter().map(|f| self.read(f)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_directory_in_name_order_and_reports_bad_entries() {
        let dir = tempfile::tempdir().expect("tempdir");
        let body = r#"{"model":"m","messages":[{"role":"user","content":"hi"}]}"#;
        fs::write(dir.path().join("b.jsonl"), format!("{body}\n{body}\n")).expect("write");
        fs::write(dir.path().join("a.json"), body).expect("write");
        fs::write(dir.path().join("notes.txt"), "ignored").expect("write");
        let source = FileSource {
            paths: vec![dir.path().to_path_buf()],
            provider: None,
        };
        let streams = source.load().expect("loads");
        assert_eq!(streams.len(), 2);
        assert!(streams[0].name.ends_with("a.json"));
        assert_eq!(streams[1].requests.len(), 2);
        assert!(streams[1].requests[1].id.ends_with("b.jsonl#2"));

        fs::write(
            dir.path().join("c.json"),
            r#"{"model":"m","messages":[{"content":"x"}]}"#,
        )
        .expect("write");
        let err = source.load().expect_err("bad entry");
        assert!(err.to_string().contains("entry 1"), "{err}");
    }

    #[test]
    fn missing_file_is_an_io_error() {
        let source = FileSource {
            paths: vec!["/nonexistent/x.json".into()],
            provider: None,
        };
        assert!(matches!(source.load(), Err(SourceError::Io { .. })));
    }
}
