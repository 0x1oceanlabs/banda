//! The CLI's one voice (ADR 0171, decisions 5 and 6): what a command
//! prints, and how the program ends. Every command is a filter: stdout
//! holds only its result, a line each; a refusal goes to stderr as
//! `{"error": {"code", "message"}}`; and the exit code says why. Nothing
//! else in the CLI prints a result or ends the program.

use banda_kernel::{Code, CommandId, Refusal};
use serde_json::{Value, json};
use std::fmt::Display;
use std::io::Write;
use std::process::ExitCode;

/// Prints one line of a command's result, written as `println!` takes it.
#[macro_export]
macro_rules! say {
    ($($said:tt)*) => {
        $crate::said::line(format_args!($($said)*))
    };
}

/// Prints one line of a command's result on stdout. A reader that went
/// away, as `head` does, ends the program quietly: what it took is all it
/// asked for.
pub fn line(result: impl Display) {
    write(format_args!("{result}\n"));
}

/// Prints a result that brings its own line ends, as a report does.
pub fn text(result: impl Display) {
    write(format_args!("{result}"));
}

/// Prints one line of a result, for a command that holds what it must let
/// go of before it ends: an error where its reader went away.
pub fn told(result: impl Display) -> std::io::Result<()> {
    put(format_args!("{result}\n"))
}

fn put(said: std::fmt::Arguments<'_>) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    out.write_fmt(said).and_then(|()| out.flush())
}

fn write(said: std::fmt::Arguments<'_>) {
    match put(said) {
        Ok(()) => {}
        Err(gone) if gone.kind() == std::io::ErrorKind::BrokenPipe => std::process::exit(0),
        // A result that could not be written is no success.
        Err(error) => {
            aside(format_args!("stdout: {error}"));
            std::process::exit(2);
        }
    }
}

/// Says a refusal on stderr, for a command that goes on after it.
pub fn refused(refusal: &Refusal) {
    whole(format_args!("{}", Failure::said(refusal)));
}

/// Says in plain words, on stderr, what is no result: what the program
/// does meanwhile, or why it could not do its part.
pub fn aside(words: impl Display) {
    whole(format_args!("banda: {words}"));
}

/// Writes a line to stderr whole, in one write: stderr keeps nothing
/// back, so a line written in parts takes another program's words in
/// its middle, as ssh's under `--host`, and is JSON no more (#2461).
fn whole(line: impl Display) {
    let _ = std::io::stderr().write_all(format!("{line}\n").as_bytes());
}

/// Why the program did not do its job, and how it exits.
pub enum Failure {
    /// The engine, or the CLI before it, refused: JSON on stderr, and the
    /// exit code of its [`Code`].
    Refused(Refusal),
    /// This program could not do its part: plain words on stderr, exit 2.
    Broken(String),
    /// No engine answers: plain words on stderr, exit 69, sysexits'
    /// `EX_UNAVAILABLE`.
    Away(String),
    /// Nothing to do yet, for a caller that tries again later: plain words
    /// on stderr, exit 75, sysexits' `EX_TEMPFAIL`. Only `banda start
    /// --with-parent` over ssh says it, while no engine runs where it
    /// starts none, as on a Mac with nobody logged in at its screen, or
    /// once the Mac's job stops as the Person logs out at its screen.
    Later(String),
    /// The engine stopped as it was asked to, but not by Quit Banda: plain
    /// words on stderr, exit 3. Only `banda start --with-parent` for a
    /// window here says it: that window stays, says the engine is stopped,
    /// and starts it again when the Person says (ADR 0124, decision 9).
    Stopped(String),
}

impl Failure {
    pub fn broken(error: impl Display) -> Failure {
        Failure::Broken(error.to_string())
    }

    /// What went wrong, in plain words.
    pub fn words(self) -> String {
        match self {
            Failure::Refused(refusal) => refusal.message,
            Failure::Broken(words)
            | Failure::Away(words)
            | Failure::Later(words)
            | Failure::Stopped(words) => words,
        }
    }

    /// A call of `method` that broke off may have run. One that keeps a
    /// `receipt`, a command, is repeated safely under the same ID; any
    /// other is not, and its caller looks before calling it again (#3372).
    pub fn cut_short(self, method: &str, command: CommandId, receipt: bool) -> Failure {
        match self {
            Failure::Broken(words) if receipt => Failure::Broken(format!(
                "{words} The call may have run: repeat it safely with --command {command}"
            )),
            Failure::Broken(words) => Failure::Broken(may_have_run(method, &words)),
            other => other,
        }
    }

    /// A refusal as the CLI prints it.
    pub fn said(refusal: &Refusal) -> Value {
        json!({ "error": refusal })
    }

    /// Ends a command another machine runs here over ssh, its window's
    /// `start`, `status` and `stop` and its `banda pair`'s `devices`, as it
    /// always ended: the refusal on stdout with
    /// exit 1, and 2 for no engine too. What runs it may be of an
    /// older build, and reads the line and the code: they are a wire between
    /// machines, which changes only with what reads it.
    pub fn exit_on_the_wire(self) -> ExitCode {
        match self {
            Failure::Refused(refusal) => {
                line(Failure::said(&refusal));
                ExitCode::FAILURE
            }
            Failure::Away(words) => Failure::Broken(words).exit(),
            other => other.exit(),
        }
    }

    /// Ends the program: says why on stderr, and exits by it.
    pub fn exit(self) -> ExitCode {
        let code = match self {
            Failure::Refused(refusal) => {
                refused(&refusal);
                exit_code(&refusal.code)
            }
            Failure::Broken(words) => {
                aside(words);
                2
            }
            Failure::Away(words) => {
                aside(words);
                69
            }
            Failure::Later(words) => {
                aside(words);
                75
            }
            Failure::Stopped(words) => {
                aside(words);
                3
            }
        };
        ExitCode::from(code)
    }
}

/// The exit code of a refusal (ADR 0171, decision 6): a caller reads it,
/// or the refusal's `code`, never its words.
fn exit_code(code: &Code) -> u8 {
    match code {
        Code::NotFound => 4,
        Code::Forbidden => 5,
        Code::Conflict => 6,
        Code::MayHaveRun | Code::Unknown(_) => 7,
        Code::Invalid
        | Code::Expired
        | Code::AppUnavailable
        | Code::Protocol
        | Code::Revoked
        | Code::Busy
        | Code::Internal => 1,
    }
}

/// What a call of `method` that keeps no receipt and broke off as `broke`
/// says, in the CLI and in MCP alike: it was not sent again.
pub fn may_have_run(method: &str, broke: &str) -> String {
    format!(
        "{method} may have run: Banda's answer to it did not come whole, and \
         it was not sent again, as it keeps no receipt and a second send \
         could run it twice. Look before you call it again. How it broke: \
         {broke}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_call_is_said_safe_to_repeat_only_of_a_command() {
        let broke = || Failure::Broken("The engine closed the connection.".into());
        let command = CommandId::new();
        let cut = |method| {
            let receipt = crate::methods::keeps_receipt(method, None);
            broke().cut_short(method, command, receipt).words()
        };
        let again = cut("agents.send");
        assert!(
            again.contains(&format!("safely with --command {command}")),
            "{again}"
        );
        for method in ["git.act", "an.app_of_its_own"] {
            let said = cut(method);
            assert!(!said.contains("safely"), "{said}");
            assert!(said.contains("Look before you call it again"), "{said}");
        }
    }

    /// The files that print a result with no word to this module, each
    /// with its reason. The list only falls.
    // list: engine-prints-itself
    const PRINTS_ITSELF: &[&str] = &[
        // An export is a stream of many files' lines, or a folder.
        "export.rs",
        // A list written whole under one lock: the modules, the skill, a
        // schema, the keys and the look.
        "main.rs",
        // It speaks JSON-RPC on stdout, which is no command's result.
        "mcp.rs",
        // The engine's first line, where it listens, for the window that
        // started it: a pipe that closed must not end the engine quietly.
        "serve.rs",
        // `status --follow` writes a line a change until its reader goes.
        "status.rs",
    ];

    #[test]
    fn nothing_but_this_module_prints_a_result() {
        fn sources(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                match path.is_dir() {
                    true => sources(&path, found),
                    false if path.extension().is_some_and(|rs| rs == "rs") => found.push(path),
                    false => {}
                }
            }
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        sources(&src, &mut found);
        let prints = |text: &str| {
            let stdout =
                |call: &str| (text.match_indices(call)).any(|(at, _)| !text[..at].ends_with('e'));
            stdout("println!(") || stdout("print!(") || text.contains("stdout()")
        };
        let mut printing: Vec<String> = (found.iter())
            .filter(|path| !path.ends_with("said.rs"))
            .filter(|path| prints(&std::fs::read_to_string(path).unwrap()))
            .map(|path| path.strip_prefix(&src).unwrap().display().to_string())
            .collect();
        printing.sort();
        assert_eq!(printing, PRINTS_ITSELF, "print a result with `say!`");
    }

    #[test]
    fn a_refusal_exits_by_its_code_and_apart_from_a_wrong_command_line_and_no_engine() {
        let codes = [
            (Code::Invalid, 1),
            (Code::NotFound, 4),
            (Code::Forbidden, 5),
            (Code::Conflict, 6),
            (Code::MayHaveRun, 7),
            (Code::Internal, 1),
            (Code::Unknown("asleep".to_owned()), 7),
        ];
        for (code, exit) in codes {
            assert_eq!(exit_code(&code), exit, "{code}");
            // 2 is clap's and this program's own, 3, 69 and 75 the engine's.
            assert!(![2, 3, 69, 75].contains(&exit_code(&code)));
        }
    }
}
