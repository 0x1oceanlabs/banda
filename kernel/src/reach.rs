//! The path guard (ADR 0073, decision 14): where a path a call names
//! really is, and whether its caller may reach it.
//!
//! A relative path starts at the Project's folder. A path outside it is
//! the machine's own, its OS user's files: only a Person who administers
//! the machine names one, absolute or not ([`Call::reaches_whole`]). A
//! member's call, a viewer's, a guest machine's and an Agent's reach only
//! inside the Project's folder: the path is read as the system reads it,
//! links and `..` followed, and refused at its first step outside, in the
//! same words whatever is there, also when it would come back. One who
//! only reads reaches nothing inside a `.git` folder of the Project, the
//! repository's own, wherever the path leads there (#3418). A path
//! that is not there yet, as one about to be written, is read through the
//! nearest folder above it that is, and none of the names after it is one
//! the host refuses: Windows would read `.git.` or `.git::$DATA` as `.git`
//! (ADR 0090, decision 3).

use crate::{Call, Refusal, Right};
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

/// Why a path outside a Project's folder is refused.
const OUTSIDE: &str = "Only an admin of this machine names a path outside a Project's folder, and not through an Agent.";

/// How many links one path goes through, as Linux follows them.
const LINKS: usize = 40;

/// How long a path is, in bytes, as the system takes one: each of its
/// steps is looked at.
const LONGEST: usize = if cfg!(windows) { 32 * 1024 } else { 4096 };

/// How many steps one path takes, those of its links with them.
const STEPS: usize = 4096;

/// How often a path is followed anew when it changed as it was.
const TRIES: usize = 3;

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
    /// One who only reads reaches nothing inside a `.git` folder of it,
    /// the repository's own, wherever the path leads there (#3418).
    pub fn of(call: &Call, asked: impl AsRef<Path>) -> Result<Reach, Refusal> {
        let asked = asked.as_ref();
        let reach = Reach::resolve(&call.project().folder(), asked, !call.reaches_whole())?;
        let reads = || call.allows(Right::Write, false).is_err();
        if reads() && Reach::held_to(call).is_some_and(|folder| in_git(&reach.path, &folder)) {
            return Err(Refusal::forbidden(format!(
                "{} is in the repository's own folder, which one who only reads does not open.",
                asked.display()
            )));
        }
        Ok(reach)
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
        let path = match walled {
            true => held(&folder, &joined),
            false => real(&joined),
        };
        let path = path.map_err(|why| why.refusal(asked))?;
        let inside = crate::host::within(&path, &folder);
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

/// Whether `path`, as the system reads it, is inside a `.git` folder of
/// `folder`, resolved.
fn in_git(path: &Path, folder: &Path) -> bool {
    crate::host::within(path, folder)
        && (path.components().skip(folder.components().count()))
            .any(|part| crate::host::same_name(part.as_os_str(), ".git".as_ref()))
}

/// Why a path cannot be read as the system reads it.
enum Amiss {
    /// A folder on the way is not there, and `..` goes past it.
    Missing,
    /// A link that leads nowhere, which an Agent may not write through.
    Dangling,
    /// A step of it leaves the folder it is held to.
    Outside,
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
            Amiss::Outside => Refusal::forbidden(format!(
                "{asked} is outside the Project's folder. {OUTSIDE}"
            )),
            Amiss::Refused(why) => Refusal::invalid(format!("{asked}: {why}")),
        }
    }
}

/// `path`, absolute, as the system reads it: the nearest part of it that
/// is there, its links and `..` followed, and the names after it that are
/// not there yet, none the host refuses ([`crate::host::refused_name`]).
fn real(path: &Path) -> Result<PathBuf, Amiss> {
    let mut missing: Vec<OsString> = Vec::new();
    let mut at = path;
    loop {
        // Of a link to nothing, the Person names the link itself.
        if let Ok(mut found) = dunce::canonicalize(at) {
            found.extend(missing.iter().rev());
            return Ok(found);
        }
        let (Some(parent), Some(name)) = (at.parent(), at.file_name()) else {
            return Err(Amiss::Missing);
        };
        missing.push(allowed(name)?);
        at = parent;
    }
}

/// `path`, absolute, as [`real`], held inside `folder`.
fn held(folder: &Path, path: &Path) -> Result<PathBuf, Amiss> {
    if path.as_os_str().len() > LONGEST {
        return Err(Amiss::Missing);
    }
    for _ in 0..TRIES {
        let (at, missing) = followed(folder, path)?;
        // Read once more for its names as the disk has them.
        let mut at = match dunce::canonicalize(&at) {
            Ok(real) if crate::host::within(&real, folder) => real,
            // The folder itself is not there.
            Err(_) if at == folder => at,
            // It changed meanwhile: where it leads now is not told.
            _ => continue,
        };
        at.extend(missing);
        return Ok(at);
    }
    Err(Amiss::Outside)
}

/// `path` followed a step at a time from where it comes into `folder`,
/// each link read and followed there: how far it is there, and the names
/// after that. A step out is refused before what is there is looked at.
fn followed(folder: &Path, path: &Path) -> Result<(PathBuf, Vec<OsString>), Amiss> {
    let (mut at, mut ahead) = entered(folder, path)?;
    // How many steps are ahead once those of a link are taken.
    let (mut own, mut links, mut taken) = (usize::MAX, 0, 0);
    while let Some(step) = ahead.pop() {
        taken += 1;
        if taken > STEPS {
            return Err(Amiss::Dangling);
        }
        if step == ".." {
            if crate::host::same(&at, folder) {
                return Err(Amiss::Outside);
            }
            if !at.is_dir() {
                return Err(Amiss::Missing);
            }
            at.pop();
            continue;
        }
        // On Windows a name may start anew, as `D:` does.
        let next = at.join(&step);
        if !crate::host::within(&next, folder) {
            return Err(Amiss::Outside);
        }
        let Ok(is) = next.symlink_metadata() else {
            if ahead.len() >= own {
                return Err(Amiss::Dangling);
            }
            ahead.push(step);
            break;
        };
        if !is.is_symlink() {
            at = next;
            continue;
        }
        links += 1;
        let to = match std::fs::read_link(&next) {
            Ok(to) if links <= LINKS => to,
            _ => return Err(Amiss::Dangling),
        };
        own = own.min(ahead.len());
        let (place, steps) = entered(folder, &at.join(to))?;
        at = place;
        ahead.extend(steps);
    }
    let missing = ahead.iter().rev().map(|name| match name == ".." {
        true => Err(Amiss::Missing),
        false => allowed(name),
    });
    Ok((at, missing.collect::<Result<_, _>>()?))
}

/// Where `path`, absolute, comes into `folder`, by its name or by another,
/// as a link to it or to a folder in it: the place, real, and the steps
/// from there, the next one last. One that goes by `..` before it does
/// comes in nowhere, and one on another machine is not looked at.
fn entered(folder: &Path, path: &Path) -> Result<(PathBuf, Vec<OsString>), Amiss> {
    let path = match cfg!(windows) {
        true => &folded(path),
        false => path,
    };
    let mut ahead = path.components();
    if crate::host::within(path, folder) {
        let steps = steps(ahead.skip(folder.components().count()));
        return Ok((folder.to_path_buf(), steps));
    }
    if !crate::host::on_this_machine(path) {
        return Err(Amiss::Outside);
    }
    let mut at = PathBuf::new();
    while let Some(step) = ahead.next() {
        if step == Component::ParentDir {
            break;
        }
        at.push(step);
        // Windows reads a drive alone as the folder it was last in.
        if !at.has_root() {
            continue;
        }
        match dunce::canonicalize(&at) {
            Ok(real) if crate::host::within(&real, folder) => return Ok((real, steps(ahead))),
            // Windows opens a folder in one it may not look at.
            Err(error) if error.kind() != std::io::ErrorKind::PermissionDenied => break,
            _ => {}
        }
    }
    Err(Amiss::Outside)
}

/// The steps `ahead`, the next one last.
fn steps<'p>(ahead: impl Iterator<Item = Component<'p>>) -> Vec<OsString> {
    let mut steps: Vec<OsString> = ahead.map(|step| step.as_os_str().to_owned()).collect();
    steps.reverse();
    steps
}

/// `path` with each `..` taken out with the name before it, as Windows
/// reads a path before it looks at the disk, whatever that name is.
fn folded(path: &Path) -> PathBuf {
    let mut folded = PathBuf::new();
    for step in path.components() {
        match step {
            Component::ParentDir => {
                folded.pop();
            }
            step => folded.push(step),
        }
    }
    folded
}

/// `name`, not there yet, unless the host refuses it.
fn allowed(name: &OsStr) -> Result<OsString, Amiss> {
    match name.to_str().and_then(crate::host::refused_name) {
        Some(why) => Err(Amiss::Refused(why)),
        None => Ok(name.to_owned()),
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

    /// A path is refused at its first step out, in the same words whatever
    /// is there, also when it would come back in.
    #[test]
    fn a_path_that_leaves_the_folder_is_refused_in_the_same_words_whatever_is_there() {
        let (_root, work, other) = places();
        let refused = |asked: &str| {
            let refused = Reach::resolve(&work, asked, true).unwrap_err();
            let said = refused.message.replace(asked, "it");
            assert_eq!(refused.code, Code::Forbidden, "{asked}: {said}");
            said
        };
        let said = refused("../other");
        for there in ["other", "gone"] {
            for way in ["", "/../x", "/../work/src", "/../work/src/main.rs"] {
                // Windows takes `there/..` out before it looks.
                if cfg!(windows) && way.starts_with("/../work") {
                    continue;
                }
                assert_eq!(refused(&format!("../{there}{way}")), said);
                let whole = other.with_file_name(there).display().to_string();
                assert_eq!(refused(&format!("{whole}{way}")), said);
            }
        }
        // One that stays in is read as it was: what is not there is said.
        for through in ["gone/../src", "src/main.rs/../main.rs"] {
            let missing = Reach::resolve(&work, through, true).map_err(|why| why.code);
            match cfg!(windows) {
                true => assert!(missing.is_ok(), "{through}"),
                false => assert_eq!(missing, Err(Code::NotFound), "{through}"),
            }
        }
        let long = format!("{}src", "src/../".repeat(LONGEST));
        let too_long = Reach::resolve(&work, long, true).unwrap_err();
        assert_eq!(too_long.code, Code::NotFound);
        assert_eq!(folded(Path::new("/a/l/../../b/./c")), Path::new("/b/c"));
        #[cfg(unix)]
        for (link, to) in [
            ("there", "../other"),
            ("gone", "../gone"),
            ("whole", other.to_str().unwrap()),
            ("back", "../other/../work/src"),
            ("again", "../gone/../work/src"),
            ("above", ".."),
            ("base", work.parent().unwrap().to_str().unwrap()),
            ("chain", "there"),
        ] {
            std::os::unix::fs::symlink(to, work.join(link)).unwrap();
            assert_eq!(refused(link), said);
            for way in ["x", "work/src", "../x"] {
                assert_eq!(refused(&format!("src/../{link}/{way}")), said);
            }
            // Nor by another name of the folder, as a process's root.
            let root = format!("/proc/self/root{}", work.join(link).display());
            assert_eq!(refused(&root), said);
        }
    }

    /// A junction, which Windows' programs make where Unix's make a link,
    /// is followed as one, by whichever name it leads to the folder.
    #[cfg(windows)]
    #[test]
    fn a_junction_is_followed_as_a_link() {
        let (_root, work, other) = places();
        let junction = |at: &Path, to: &Path| {
            let made = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .args([at, to])
                .status();
            assert!(made.unwrap().success());
        };
        let named = other.join("named");
        junction(&named, &work);
        junction(&work.join("code"), &named.join("src"));
        junction(&work.join("out"), &other);
        for asked in [work.join("code/main.rs"), named.join("code/main.rs")] {
            let reach = Reach::resolve(&work, &asked, true).unwrap();
            assert_eq!(reach.path(), work.join("src/main.rs"), "{asked:?}");
        }
        for asked in ["out", "out/secret.txt", "out/gone.txt"] {
            let refused = Reach::resolve(&work, asked, true).unwrap_err();
            assert!(refused.message.contains("is outside"), "{refused:?}");
        }
    }

    /// The folder's own name for the Project, as a link to it, is a way in.
    #[cfg(unix)]
    #[test]
    fn a_folder_reached_by_a_link_holds_the_paths_named_by_either_name() {
        let (_root, work, other) = places();
        let (named, else_named) = (other.join("named"), other.join("else"));
        for link in [&named, &else_named] {
            std::os::unix::fs::symlink(&work, link).unwrap();
        }
        std::os::unix::fs::symlink(named.join("src"), work.join("code")).unwrap();
        for asked in [&work, &named, &else_named] {
            for (inside, at) in [
                ("src/main.rs", "src/main.rs"),
                ("new.txt", "new.txt"),
                ("code/main.rs", "src/main.rs"),
                ("src/../code/../new.txt", "new.txt"),
            ] {
                let reach = Reach::resolve(&named, asked.join(inside), true).unwrap();
                assert_eq!(reach.path(), work.join(at), "{asked:?}");
            }
        }
        // Where the folder is gone, its paths are in it still.
        let gone = work.join("gone");
        let reach = Reach::resolve(&gone, "a/b.txt", true).unwrap();
        assert_eq!(reach.path(), gone.join("a/b.txt"));
        // A link that goes round is followed to no end.
        std::os::unix::fs::symlink("round", work.join("round")).unwrap();
        let refused = Reach::resolve(&work, "round", true).unwrap_err();
        assert_eq!(refused.code, Code::Forbidden);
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
        // One inside leads nowhere too; a new name in one that leads to a
        // folder is as any other.
        std::os::unix::fs::symlink("src/gone.txt", work.join("inside")).unwrap();
        let refused = Reach::resolve(&work, "inside", true).unwrap_err();
        assert!(refused.message.contains("leads nowhere"), "{refused:?}");
        std::os::unix::fs::symlink("src", work.join("code")).unwrap();
        let reach = Reach::resolve(&work, "code/a/new.txt", true).unwrap();
        assert_eq!(reach.path(), work.join("src/a/new.txt"));
    }

    #[test]
    fn a_path_not_there_yet_is_read_through_its_folder() {
        let (_root, work, _) = places();
        let reach = Reach::resolve(&work, "src/new/deeper.txt", true).unwrap();
        assert_eq!(reach.path(), work.join("src/new/deeper.txt"));
        assert!(reach.inside());
    }
}
