//! The folder a Project is in, as a Person writes it: from the home
//! folder or whole, there or not made yet, and what to pick from as they
//! type.

use super::BrowsedFolder;
use crate::{Error, Refusal};
use std::path::{Component, Path, PathBuf};

/// The most folders `projects.browse` answers.
const BROWSED: usize = 200;

/// The folder at `folder`, resolved: refused when there is none.
pub(crate) fn folder_found(folder: &Path) -> Result<PathBuf, Refusal> {
    let canonical = match dunce::canonicalize(folder) {
        Ok(canonical) => canonical,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let there = format!("There is no folder {}.", folder.display());
            return Err(Refusal::not_found(there));
        }
        Err(error) => return Err(Error::from(error).into()),
    };
    if !canonical.is_dir() {
        let what = format!("{} is not a folder.", folder.display());
        return Err(Refusal::invalid(what));
    }
    Ok(canonical)
}

/// The folder at `folder`, resolved; or, when it is not made yet, where it
/// will be: the nearest folder above it, resolved, with the rest as given.
/// A `..` after one that is not there leaves it, and that is never made.
pub(crate) fn folder_to_be(folder: &Path) -> Result<PathBuf, Refusal> {
    let mut to = PathBuf::new();
    for part in folder.components() {
        if part == Component::ParentDir {
            // Back from a link is where the link leads, but on Windows,
            // which reads a `..` before it follows any.
            if cfg!(unix) {
                to = dunce::canonicalize(&to).unwrap_or(to);
            }
            to.pop();
        } else {
            to.push(part);
        }
    }
    let Some(there) = (to.ancestors()).find(|dir| dir.exists()) else {
        return folder_found(&to);
    };
    match to.strip_prefix(there) {
        Ok(rest) if !rest.as_os_str().is_empty() => Ok(folder_found(there)?.join(rest)),
        _ => folder_found(&to),
    }
}

/// `~` or `~/…` from the home folder; any other path must be absolute.
pub(crate) fn from_home(path: &str) -> Result<PathBuf, Refusal> {
    let home = || dirs::home_dir().ok_or_else(|| Refusal::not_found("There is no home folder."));
    let path = match path.trim() {
        "~" => home()?,
        path => match path.strip_prefix("~/") {
            // `~/~/x` is a path typed again over the field's `~/`: no
            // folder named `~` is made of it.
            Some(rest) if rest == "~" || rest.starts_with("~/") => {
                return Err(Refusal::invalid(format!("{path} starts at ~ twice.")));
            }
            Some(rest) => home()?.join(rest),
            None => PathBuf::from(path),
        },
    };
    if !path.is_absolute() {
        return Err(Refusal::invalid(format!(
            "{} is not a whole path: start it at / or ~.",
            path.display()
        )));
    }
    Ok(path)
}

/// The subfolders of `parent` whose names start with `prefix`, any case,
/// by name, and its files whose names end in `.` and `ending` where it
/// says one; hidden ones only when `prefix` starts with a dot. A folder
/// that cannot be read has none.
pub(super) fn subfolders(parent: &Path, prefix: &str, ending: Option<&str>) -> Vec<BrowsedFolder> {
    let Ok(read) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let prefix = prefix.to_lowercase();
    let ending = ending.map(|ending| format!(".{}", ending.to_lowercase()));
    let mut entries: Vec<BrowsedFolder> = read
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_lowercase();
            let shown =
                lower.starts_with(&prefix) && (prefix.starts_with('.') || !name.starts_with('.'));
            if !shown {
                return None;
            }
            // The listing says what each is; only a link is looked through.
            let path = entry.path();
            let kind = entry.file_type().ok()?;
            let folder = kind.is_dir() || (kind.is_symlink() && path.is_dir());
            let file = match folder {
                true => None,
                false => {
                    ending.as_deref().filter(|ending| lower.ends_with(ending))?;
                    Some(path.metadata().ok().filter(|found| found.is_file())?)
                }
            };
            Some(BrowsedFolder {
                path: path.display().to_string(),
                name,
                size: file.as_ref().map(|file| file.len()),
                modified: file.and_then(|file| file.modified().ok()).map(crate::ms_of),
            })
        })
        .collect();
    entries.sort_by_cached_key(|entry| entry.name.to_lowercase());
    entries.truncate(BROWSED);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_from_home_starts_at_it_once() {
        let home = dirs::home_dir().unwrap();
        assert_eq!(from_home("~/code").unwrap(), home.join("code"));
        assert_eq!(from_home("~").unwrap(), home);
        assert!(from_home("~/~/code").is_err());
        assert!(from_home("~/~").is_err());
        assert!(from_home("code").is_err());
    }

    #[test]
    fn a_folder_to_be_that_goes_back_is_where_it_comes_to() {
        let root = tempfile::tempdir().unwrap();
        let there = dunce::canonicalize(root.path()).unwrap();
        std::fs::create_dir(there.join("work")).unwrap();
        for (given, to) in [
            ("work", "work"),
            ("new/deep", "new/deep"),
            ("new/../work", "work"),
            ("new/../work/new", "work/new"),
            ("new/deep/../../other", "other"),
            (&("new/../".repeat(4000) + "work"), "work"),
        ] {
            let found = folder_to_be(&root.path().join(given)).unwrap();
            assert_eq!(found, there.join(to), "{given}");
        }
        #[cfg(unix)]
        {
            std::fs::create_dir(there.join("work/in")).unwrap();
            std::os::unix::fs::symlink(there.join("work/in"), there.join("link")).unwrap();
            let found = folder_to_be(&root.path().join("new/../link/../other")).unwrap();
            assert_eq!(found, there.join("work/other"));
        }
    }
}
