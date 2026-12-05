//! Banda's shell integration (#1833): the files that mark a shell's
//! prompts and commands (OSC 133), written into a folder of the engine's
//! own, and how a terminal's bash, zsh or fish is started to read them.
//! Each reads the Person's own files first, as that shell would, and puts
//! back what it was started with, so a shell started in it starts as
//! ever. Another shell, or one started with arguments, is left as it is.

use banda_kernel::Program;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ZSH: &str = include_str!("../shell/banda.zsh");
const BASH: &str = include_str!("../shell/banda.bash");
const FISH: &str = include_str!("../shell/banda.fish");

/// The folder the integration's files are written in.
#[derive(Clone, Debug)]
pub struct Integration {
    folder: PathBuf,
}

impl Integration {
    /// Writes the files into `folder`, as this engine has them.
    pub fn written_in(folder: PathBuf) -> io::Result<Integration> {
        let integration = Integration { folder };
        for (file, text) in [
            (integration.zsh().join(".zshenv"), ZSH),
            (integration.bash(), BASH),
            (
                integration.fish().join("fish/vendor_conf.d/banda.fish"),
                FISH,
            ),
        ] {
            if let Some(parent) = file.parent() {
                fs::create_dir_all(parent)?;
            }
            if fs::read_to_string(&file).ok().as_deref() != Some(text) {
                fs::write(&file, text)?;
            }
        }
        Ok(integration)
    }

    /// `program` started so it reads the integration, when it is a bash,
    /// zsh or fish started with no arguments; whether it is.
    #[cfg_attr(
        not(unix),
        expect(dead_code, reason = "Windows starts no terminal yet (ADR 0090)")
    )]
    pub fn into(&self, program: &mut Program) -> bool {
        if !program.args.is_empty() {
            return false;
        }
        let name = Path::new(&program.program).file_name();
        match name.and_then(|name| name.to_str()) {
            Some("zsh") => {
                put_back(program, "ZDOTDIR", "BANDA_ZDOTDIR");
                let ours = self.zsh().display().to_string();
                program.env.insert("ZDOTDIR".to_owned(), ours);
            }
            Some("bash") => {
                let ours = self.bash().display().to_string();
                program.args = vec!["--rcfile".to_owned(), ours];
            }
            Some("fish") => {
                put_back(program, "XDG_DATA_DIRS", "BANDA_XDG_DATA_DIRS");
                // Where fish looks when none is said, after Banda's own.
                let theirs = started_with(program, "XDG_DATA_DIRS")
                    .filter(|dirs| !dirs.is_empty())
                    .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
                let ours = format!("{}:{theirs}", self.fish().display());
                program.env.insert("XDG_DATA_DIRS".to_owned(), ours);
            }
            _ => return false,
        }
        true
    }

    fn zsh(&self) -> PathBuf {
        self.folder.join("zsh")
    }

    fn bash(&self) -> PathBuf {
        self.folder.join("bash/banda.bash")
    }

    fn fish(&self) -> PathBuf {
        self.folder.join("fish")
    }
}

/// Keeps `variable` as the shell would have started with it in `kept`,
/// which the shell's file puts back; with none, the file takes `variable`
/// away.
#[cfg_attr(
    not(unix),
    expect(dead_code, reason = "Windows starts no terminal yet (ADR 0090)")
)]
fn put_back(program: &mut Program, variable: &str, kept: &str) {
    if let Some(value) = started_with(program, variable) {
        program.env.insert(kept.to_owned(), value);
    }
}

/// `variable` as `program` would start with it: what it is given, else
/// the engine's own.
fn started_with(program: &Program, variable: &str) -> Option<String> {
    let given = program.env.get(variable).cloned();
    given.or_else(|| std::env::var(variable).ok())
}
