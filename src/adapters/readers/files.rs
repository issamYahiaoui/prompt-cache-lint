//! `RequestSource` over files and directories on disk.

use std::fs;
use std::path::{Path, PathBuf};

use super::tape::{self, Stamp};
use super::text::TextSource;
use crate::application::ports::{RequestSource, RequestStream, SourceError};
use crate::domain::request::Provider;

const EXTENSIONS: [&str; 3] = ["json", "jsonl", "ndjson"];

/// Reads every `.json`, `.jsonl` and `.ndjson` file under the given paths; each file is
/// one stream, or one stream per conversation key with `group_by`. Single-exchange tapes
/// (one request per file) in the same directory form one stream instead, in the order they
/// were recorded.
pub struct FileSource {
    pub paths: Vec<PathBuf>,
    /// Force a provider instead of detecting it per request.
    pub provider: Option<Provider>,
    /// JSON Pointer to a conversation key inside each recorded request.
    pub group_by: Option<String>,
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

/// One file read from disk, kept until every file is known so that the tapes of a
/// directory can be joined.
enum Read {
    Streams(Vec<RequestStream>),
    Tapes(PathBuf, Vec<(Stamp, PathBuf, String)>),
}

/// Join the streams of one directory's tapes, in recording order. A stream keeps the key
/// suffix `group_by` gave it (`dir [key]`), so conversations stay apart across files.
fn join(dir: &Path, mut tapes: Vec<StreamsOf>) -> Vec<RequestStream> {
    if tapes.len() == 1 {
        return tapes.remove(0).streams;
    }
    tapes.sort_by(|a, b| (&a.stamp, &a.path).cmp(&(&b.stamp, &b.path)));
    let dir = match dir.display().to_string() {
        d if d.is_empty() => ".".to_string(),
        d => d,
    };
    let mut joined: Vec<RequestStream> = Vec::new();
    for tape in tapes {
        let file = tape.path.display().to_string();
        for stream in tape.streams {
            let name = format!("{dir}{}", stream.name.strip_prefix(&file).unwrap_or(""));
            match joined.iter_mut().find(|s| s.name == name) {
                Some(s) => s.requests.extend(stream.requests),
                None => joined.push(RequestStream {
                    name,
                    requests: stream.requests,
                }),
            }
        }
    }
    joined
}

/// The streams parsed from one tape file, with when it was recorded.
struct StreamsOf {
    stamp: Stamp,
    path: PathBuf,
    streams: Vec<RequestStream>,
}

impl FileSource {
    fn parse(&self, path: &Path, text: &str) -> Result<Vec<RequestStream>, SourceError> {
        TextSource {
            name: &path.display().to_string(),
            text,
            provider: self.provider,
            group_by: self.group_by.as_deref(),
        }
        .streams()
    }
}

impl RequestSource for FileSource {
    fn load(&self) -> Result<Vec<RequestStream>, SourceError> {
        let mut files = Vec::new();
        for p in &self.paths {
            collect(p, &mut files)?;
        }
        let mut reads: Vec<Read> = Vec::new();
        for f in files {
            let text = fs::read_to_string(&f).map_err(|e| io_error(&f, e))?;
            let Some(stamp) = tape::stamp(&text) else {
                reads.push(Read::Streams(self.parse(&f, &text)?));
                continue;
            };
            let dir = f.parent().unwrap_or(Path::new("")).to_path_buf();
            let tape = (stamp, f, text);
            match reads.iter_mut().find_map(|r| match r {
                Read::Tapes(d, tapes) if *d == dir => Some(tapes),
                _ => None,
            }) {
                Some(tapes) => tapes.push(tape),
                None => reads.push(Read::Tapes(dir, vec![tape])),
            }
        }
        let mut streams = Vec::new();
        for read in reads {
            match read {
                Read::Streams(s) => streams.extend(s),
                Read::Tapes(dir, tapes) => {
                    let parsed = tapes
                        .into_iter()
                        .map(|(stamp, path, text)| {
                            let streams = self.parse(&path, &text)?;
                            Ok(StreamsOf {
                                stamp,
                                path,
                                streams,
                            })
                        })
                        .collect::<Result<Vec<_>, SourceError>>()?;
                    streams.extend(join(&dir, parsed));
                }
            }
        }
        Ok(streams)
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
            group_by: None,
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
            group_by: None,
        };
        assert!(matches!(source.load(), Err(SourceError::Io { .. })));
    }

    fn tape(dir: &Path, name: &str, at: &str, user: &str) -> PathBuf {
        let path = dir.join(name);
        let text = format!(
            r#"{{"version":1,"sequence":1,"recorded_at":"{at}",
            "request":{{"method":"POST","path":"/v1/messages","body":{{"model":"m",
            "metadata":{{"user_id":"{user}"}},"messages":[{{"role":"user","content":"hi"}}]}}}},
            "response":{{"status":200}}}}"#
        );
        fs::write(&path, text).expect("write");
        path
    }

    fn ids(stream: &RequestStream) -> Vec<String> {
        stream.requests.iter().map(|r| r.id.clone()).collect()
    }

    #[test]
    fn tapes_of_one_directory_join_in_recording_order() {
        let dir = tempfile::tempdir().expect("tempdir");
        let late = tape(dir.path(), "a.json", "2026-12-01T12:00:02Z", "u");
        let early = tape(dir.path(), "b.json", "2026-12-01T12:00:01Z", "u");
        fs::write(
            dir.path().join("log.jsonl"),
            r#"{"model":"m","messages":[]}"#,
        )
        .expect("write");
        let scope = dir.path().join("checkout");
        fs::create_dir(&scope).expect("mkdir");
        let scoped = tape(&scope, "c.json", "2026-12-01T12:00:00Z", "u");
        let source = FileSource {
            paths: vec![dir.path().to_path_buf()],
            provider: None,
            group_by: None,
        };
        let streams = source.load().expect("loads");
        let names: Vec<String> = streams.iter().map(|s| s.name.clone()).collect();
        let root = dir.path().display().to_string();
        assert_eq!(
            names,
            vec![
                root.clone(),
                format!("{}", scoped.display()),
                format!("{root}/log.jsonl")
            ]
        );
        let id = |p: &Path| format!("{}#1", p.display());
        assert_eq!(ids(&streams[0]), vec![id(&early), id(&late)]);
    }

    #[test]
    fn group_by_keeps_conversations_apart_across_tapes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a1 = tape(dir.path(), "1.json", "2026-12-01T12:00:01Z", "alice");
        let b1 = tape(dir.path(), "2.json", "2026-12-01T12:00:02Z", "bob");
        let a2 = tape(dir.path(), "3.json", "2026-12-01T12:00:03Z", "alice");
        let source = FileSource {
            paths: vec![dir.path().to_path_buf()],
            provider: None,
            group_by: Some("/metadata/user_id".into()),
        };
        let streams = source.load().expect("loads");
        let root = dir.path().display().to_string();
        let names: Vec<String> = streams.iter().map(|s| s.name.clone()).collect();
        assert_eq!(
            names,
            vec![format!("{root} [alice]"), format!("{root} [bob]")]
        );
        let id = |p: &Path| format!("{}#1", p.display());
        assert_eq!(ids(&streams[0]), vec![id(&a1), id(&a2)]);
        assert_eq!(ids(&streams[1]), vec![id(&b1)]);
    }
}
