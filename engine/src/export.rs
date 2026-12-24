//! `banda export`: what an App keeps in a Project, as lines anyone can
//! read (ADR 0085, decision 10). It asks the engine's apps module for the
//! export, a stream of pieces, and prints each line as one JSON line,
//! `{"file", "line"}`, and last `{"done"}` with each file's count; or,
//! with `--to`, writes the export's files in a folder:
//!
//! ```text
//! <to>/<app>/app.json          its id, version and ledger, each table's CREATE
//! <to>/<app>/events.ndjson     its events, in the log's order
//! <to>/<app>/<table>.ndjson    one row a line
//! <to>/<app>/done.json         {"done"}, written last
//! ```
//!
//! A folder is whole where its `done.json` holds the counts: a cut export
//! has none, or an empty one of a full disk. It is the export's alone: one
//! that holds something already is refused, as what an export before left
//! there would read as this one's.
//!
//! An export the engine did not say `done` of was cut short, and one with
//! a line that could not be written is not whole: it fails, and says so.
//! Only a reader of the printed one that went away, as `| head`, ends it
//! with no word. An App's files are not in it yet.

use crate::Failure;
use crate::client::Client;
use crate::places::Places;
use banda_kernel::ProjectId;
use banda_kernel::api::EngineFrame;
use serde_json::{Value, json};
use std::fs::File;
use std::io::{BufWriter, Error, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Prints the export of `app` in `project`, or writes it under `to`.
pub async fn export(
    places: &Places,
    app: String,
    project: ProjectId,
    to: Option<PathBuf>,
) -> Result<(), Failure> {
    let mut out = match to {
        Some(to) => Out::Files {
            folder: to.join(&app),
            open: None,
        },
        None => Out::Printed(BufWriter::new(std::io::stdout())),
    };
    let mut client = Client::connect(places).await?;
    let params = json!({ "project": project, "app": app });
    let stream = client.stream_with("apps.export", params).await?;
    let mut done = None;
    loop {
        match client.heard().await? {
            EngineFrame::Piece { stream: of, data } if of == stream => match data.get("done") {
                Some(counts) => done = Some(counts.clone()),
                None => match out.write(&data) {
                    Ok(()) => {}
                    Err(error) if out.left(&error) => return Ok(()),
                    Err(error) => return Err(unwritten(&error)),
                },
            },
            EngineFrame::Result {
                id,
                error: Some(refusal),
                ..
            } if id == stream => return Err(Failure::Refused(refusal)),
            EngineFrame::Ended { stream: of } if of == stream => break,
            _ => {}
        }
    }
    let Some(done) = done else {
        let words =
            "The export was cut short: the engine's log says why. What was written is not whole.";
        return Err(Failure::Broken(words.to_owned()));
    };
    match out.end(done) {
        Err(error) if out.left(&error) => Ok(()),
        ended => ended.map_err(|error| unwritten(&error)),
    }
}

/// Why an export is not whole, `error` naming its file where it has one.
fn unwritten(error: &Error) -> Failure {
    Failure::Broken(format!("The export is not whole: {error}"))
}

/// `error`, of the file at `path`, which it names.
fn of(path: &Path, error: &Error) -> Error {
    Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// Ends the file at `path`, handed to the disk before the next is made: so
/// `done.json`, the last, is there only once all it counts is. A disk that
/// knows no such wait fails nothing, and on Windows none is asked for yet,
/// as in the kernel's own (#4847).
fn kept(path: &Path, file: &mut BufWriter<File>) -> std::io::Result<()> {
    file.flush().map_err(|error| of(path, &error))?;
    // Not `sync_all`, which on a Mac asks what a network's disk refuses.
    #[cfg(unix)]
    if let Err(error) = rustix::fs::fsync(file.get_ref()).map_err(Error::from)
        && !matches!(
            error.kind(),
            ErrorKind::Unsupported | ErrorKind::InvalidInput
        )
    {
        return Err(of(path, &error));
    }
    Ok(())
}

/// Makes `folder`, or takes an empty one. Asked once the engine has said
/// `app.json`, so a slip of `--app` neither makes one nor speaks of one.
fn begin(folder: &Path) -> std::io::Result<()> {
    let mut held = std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::read_dir(folder))
        .map_err(|error| of(folder, &error))?;
    if held.next().is_some() {
        return Err(Error::other(format!(
            "{} holds something already. Export into another folder.",
            folder.display()
        )));
    }
    Ok(())
}

/// The file of an export's folder that says it is whole.
const DONE: &str = "done.json";

/// Where an export goes: printed, or the files of its folder.
enum Out {
    Printed(BufWriter<std::io::Stdout>),
    Files {
        folder: PathBuf,
        /// The file its pieces go in now: each file's come together.
        open: Option<(PathBuf, BufWriter<File>)>,
    },
}

impl Out {
    /// Whether `error` is of a reader of what is printed that went away.
    fn left(&self, error: &Error) -> bool {
        matches!(self, Out::Printed(_)) && error.kind() == ErrorKind::BrokenPipe
    }

    /// Writes one piece's lines: each printed with its file, or in the
    /// file the piece names, made as it is first named, `app.json` whole.
    fn write(&mut self, piece: &Value) -> std::io::Result<()> {
        let name = piece["file"].as_str().unwrap_or_default();
        let lines = piece["lines"].as_array().into_iter().flatten();
        match self {
            Out::Printed(out) => {
                for line in lines {
                    writeln!(out, "{}", json!({ "file": name, "line": line }))?;
                }
            }
            Out::Files { folder, open } => {
                let path = folder.join(name);
                if open.as_ref().is_none_or(|(now, _)| *now != path) {
                    // A file of the export's folder, by a plain name.
                    let plain = banda_kernel::plain_name(name).is_some_and(|plain| plain == name);
                    if !plain {
                        let named = format!("the export names a file {name:?}");
                        return Err(Error::other(named));
                    }
                    match open {
                        Some((before, file)) => kept(before, file)?,
                        None => begin(folder)?,
                    }
                    // A new one: two exports at once write no file together.
                    let made = File::create_new(&path).map_err(|error| of(&path, &error))?;
                    *open = Some((path, BufWriter::new(made)));
                }
                let (path, file) = open.as_mut().expect("just opened");
                for line in lines {
                    match name {
                        "app.json" => writeln!(file, "{}", serde_json::to_string_pretty(line)?),
                        _ => writeln!(file, "{line}"),
                    }
                    .map_err(|error| of(path, &error))?;
                }
            }
        }
        Ok(())
    }

    /// Ends it, whole: what it holds, by file, as the engine counted it.
    fn end(&mut self, done: Value) -> std::io::Result<()> {
        let said = json!({ "done": done });
        if let Out::Printed(out) = self {
            writeln!(out, "{said}")?;
            return out.flush();
        }
        self.write(&json!({ "file": DONE, "lines": [said] }))?;
        if let Out::Files {
            folder,
            open: Some((path, last)),
        } = self
        {
            kept(path, last)?;
            crate::say!("{}", json!({ "folder": folder, "done": done }));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that cannot be written fails the export and is named (#3122),
    /// and the folder does not say that it is whole (#5400).
    #[test]
    fn a_cut_folder_names_the_file_and_holds_no_done() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("habits");
        let new = || Out::Files {
            folder: folder.clone(),
            open: None,
        };
        let piece = |file: &str| json!({ "file": file, "lines": [{ "id": 1 }] });
        let mut out = new();
        out.write(&piece("app.json")).unwrap();
        // A folder has its name.
        std::fs::create_dir(folder.join("events.ndjson")).unwrap();
        let error = out.write(&piece("events.ndjson")).unwrap_err();
        assert!(error.to_string().contains("events.ndjson"), "{error}");
        assert!(folder.join("app.json").exists());
        assert!(!folder.join(DONE).exists());
        // What was cut is not written over.
        let error = new().write(&piece("app.json")).unwrap_err();
        assert!(error.to_string().contains("holds something"), "{error}");
    }
}
