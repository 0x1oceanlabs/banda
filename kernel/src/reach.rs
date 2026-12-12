//! The path guard (ADR 0073, decision 14): where a path a call names
//! really is, and whether its caller may reach it.
//!
//! A relative path starts at the Project's folder. A path outside it is
//! the machine's own, its OS user's files: only a Person who administers
//! the machine names one, absolute or not ([`Call::reaches_whole`]). A
//! member's call, a viewer's, a guest machine's and an Agent's reach only
//! inside the Project's folder: the path is read as the system reads it,
//! links and `..` followed, and refused when it lands outside. A path
//! that is not there yet, as one about to be written, is read through the
//! nearest folder above it that is, and none of the names after it is one
//! the host refuses: Windows would read `.git.` or `.git::$DATA` as `.git`
//! (ADR 0090, decision 3).

use crate::{Call, Refusal};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Why a path outside a Project's folder is refused.
const OUTSIDE: &str = "Only an admin of this machine names a path outside a Project's folder, and not through an Agent.";

/// A path a call may reach, as the system reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    path: PathBuf,
    inside: bool,
}

impl Reach {
    /// The path `asked` of `call`: from its Project's folder when it is
    /// relative, and held inside that folder unless its caller reaches
    /// the machine's own.
    pub fn of(call: &Call, asked: impl AsRef<Path>) -> Result<Reach, Refusal> {
        Reach::resolve(&call.project().folder(), asked, !call.reaches_whole())
    }

    /// The folder `call` is held to, resolved: its Project's, or none
    /// when its caller reaches the machine's own
    /// ([`Call::reaches_whole`]).
    pub fn held_to(call: &Call) -> Option<PathBuf> {
        (!call.reaches_whole()).then(|| {
            let folder = call.project().folder();
            dunce::canonicalize(&folder).unwrap_or(folder)
        })
    }

    /// The path `asked` of a call to a module of this machine, which has
    /// no Project's folder of its own. An Agent's call reaches only inside
    /// the folder of the Project its pass walls it in, where a relative
    /// path starts. A Person who administers the machine names any path,
    /// whole; no one else names one.
    pub async fn of_machine(call: &Call, asked: impl AsRef<Path>) -> Result<Reach, Refusal> {
        let asked = asked.as_ref();
        if call.wall().is_some() {
            let folder = call.walled_folder().await.ok_or_else(|| {
                Refusal::not_found("The Project this Agent works in is not on this machine.")
            })?;
            return Reach::resolve(&folder, asked, true);
        }
        if !call.reaches_whole() {
            return Err(Refusal::forbidden(
                "Only an admin of this machine names a path to it.",
            ));
        }
        if !asked.is_absolute() {
            return Err(Refusal::invalid(format!(
                "{} is not a whole path: name it from the root.",
                asked.display()
            )));
        }
        // Whole, it starts nowhere: it is read as the system reads it.
        Reach::resolve(asked, asked, false)
    }

    /// The path `asked`, from `folder` when it is relative. `walled` holds
    /// it inside `folder`, as an Agent's call is.
    pub fn resolve(folder: &Path, asked: impl AsRef<Path>, walled: bool) -> Result<Reach, Refusal> {
        let asked = asked.as_ref();
        let folder = dunce::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        let joined = folder.join(asked);
        let path = real(&joined, walled).map_err(|why| why.refusal(asked))?;
        let inside = crate::host::within(&path, &folder);
        if walled && !inside {
            return Err(Refusal::forbidden(format!(
                "{} is outside the Project's folder. {OUTSIDE}",
                asked.display()
            )));
        }
        Ok(Reach { path, inside })
    }

    /// Where it is: absolute, its links followed.
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn into_path(self) -> PathBuf {
        self.path
    }

    /// Whether it is inside the Project's folder, or is that folder.
    pub fn inside(&self) -> bool {
        self.inside
    }
}

/// Why a path cannot be read as the system reads it.
enum Amiss {
    /// A folder on the way is not there, and `..` goes past it.
    Missing,
    /// A link that leads nowhere, which an Agent may not write through.
    Dangling,
    /// A name not there yet that the host refuses, and why.
    Refused(&'static str),
}

impl Amiss {
    fn refusal(self, asked: &Path) -> Refusal {
        let asked = asked.display();
        match self {
            Amiss::Missing => {
                Refusal::not_found(format!("{asked} goes through a folder that is not there."))
            }
            Amiss::Dangling => Refusal::forbidden(format!("{asked} is a link that leads nowhere.")),
            Amiss::Refused(why) => Refusal::invalid(format!("{asked}: {why}")),
        }
    }
}

/// `path`, absolute, as the system reads it: the nearest part of it that
/// is there, its links and `..` followed, and the names after it that are
/// not there yet, none the host refuses ([`crate::host::refused_name`]).
fn real(path: &Path, walled: bool) -> Result<PathBuf, Amiss> {
    let mut missing: Vec<OsString> = Vec::new();
    let mut at = path;
    loop {
        if at.symlink_metadata().is_ok() {
            match dunce::canonicalize(at) {
                Ok(found) => {
                    return Ok(missing
                        .iter()
                        .rev()
                        .fold(found, |path, name| path.join(name)));
                }
                // A link to nothing: the Person names the link itself.
                Err(_) if !walled => {}
                Err(_) => return Err(Amiss::Dangling),
            }
        }
        let (Some(parent), Some(name)) = (at.parent(), at.file_name()) else {
            return Err(Amiss::Missing);
        };
        if let Some(why) = name.to_str().and_then(crate::host::refused_name) {
            return Err(Amiss::Refused(why));
        }
        missing.push(name.to_owned());
        at = parent;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Code;

    /// A Project's folder, `work`, beside a folder outside it, `other`.
    fn places() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let base = dunce::canonicalize(root.path()).unwrap();
        let (work, other) = (base.join("work"), base.join("other"));
        std::fs::create_dir_all(work.join("src")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(work.join("src/main.rs"), "").unwrap();
        std::fs::write(other.join("secret.txt"), "").unwrap();
        (root, work, other)
    }

    #[test]
    fn a_relative_path_starts_at_the_projects_folder() {
        let (_root, work, _) = places();
        let reach = Reach::resolve(&work, "src/main.rs", true).unwrap();
        assert_eq!(reach.path(), work.join("src/main.rs"));
        assert!(reach.inside());
        let reach = Reach::resolve(&work, "", true).unwrap();
        assert_eq!(reach.path(), work);
        assert!(reach.inside());
    }

    #[test]
    fn a_name_not_there_yet_that_the_host_refuses_is_refused() {
        let (_root, work, _) = places();
        for name in ["new.", "trailing ", "a?b", ".git::$DATA"] {
            let reached = Reach::resolve(&work, Path::new(name).join("x"), false);
            let refused = reached.err().map(|refused| refused.code);
            assert_eq!(refused, cfg!(windows).then_some(Code::Invalid), "{name}");
        }
    }

    #[test]
    fn the_person_reaches_any_path() {
        let (_root, work, other) = places();
        let reach = Reach::resolve(&work, other.join("secret.txt"), false).unwrap();
        assert_eq!(reach.path(), other.join("secret.txt"));
        assert!(!reach.inside());
        let reach = Reach::resolve(&work, "../other", false).unwrap();
        assert_eq!(reach.path(), other);
    }

    #[test]
    fn an_agent_is_held_inside_the_projects_folder() {
        let (_root, work, other) = places();
        let refused = Reach::resolve(&work, other.join("secret.txt"), true).unwrap_err();
        assert_eq!(refused.code, Code::Forbidden);
        assert!(refused.message.contains("outside"), "{}", refused.message);
        // An absolute path inside is fine.
        assert!(Reach::resolve(&work, work.join("src"), true).is_ok());
    }

    #[test]
    fn dot_dot_that_leaves_the_folder_is_refused_and_one_that_stays_is_not() {
        let (_root, work, _) = places();
        for asked in [
            "..",
            "../other/secret.txt",
            "src/../../other",
            "new/../../x",
        ] {
            let refused = Reach::resolve(&work, asked, true).unwrap_err();
            assert!(
                matches!(refused.code, Code::Forbidden | Code::NotFound),
                "{asked}: {refused:?}"
            );
        }
        let reach = Reach::resolve(&work, "src/../src/main.rs", true).unwrap();
        assert_eq!(reach.path(), work.join("src/main.rs"));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_out_of_the_folder_is_refused() {
        let (_root, work, other) = places();
        std::os::unix::fs::symlink(&other, work.join("out")).unwrap();
        std::os::unix::fs::symlink(other.join("secret.txt"), work.join("leak.txt")).unwrap();
        for asked in ["out", "out/secret.txt", "leak.txt", "out/new.txt"] {
            let refused = Reach::resolve(&work, asked, true).unwrap_err();
            assert_eq!(refused.code, Code::Forbidden, "{asked}");
        }
        // The Person follows it.
        let reach = Reach::resolve(&work, "out/secret.txt", false).unwrap();
        assert_eq!(reach.path(), other.join("secret.txt"));
        assert!(!reach.inside());
        // A link inside that stays inside is fine.
        std::os::unix::fs::symlink(work.join("src"), work.join("code")).unwrap();
        let reach = Reach::resolve(&work, "code/main.rs", true).unwrap();
        assert_eq!(reach.path(), work.join("src/main.rs"));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_nothing_is_no_way_through_for_an_agent() {
        let (_root, work, other) = places();
        std::os::unix::fs::symlink(other.join("gone.txt"), work.join("dangling")).unwrap();
        let refused = Reach::resolve(&work, "dangling", true).unwrap_err();
        assert_eq!(refused.code, Code::Forbidden);
        let reach = Reach::resolve(&work, "dangling", false).unwrap();
        assert_eq!(reach.path(), work.join("dangling"));
    }

    #[test]
    fn a_path_not_there_yet_is_read_through_its_folder() {
        let (_root, work, _) = places();
        let reach = Reach::resolve(&work, "src/new/deeper.txt", true).unwrap();
        assert_eq!(reach.path(), work.join("src/new/deeper.txt"));
        assert!(reach.inside());
    }
}
