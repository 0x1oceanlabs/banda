//! What a path names itself, for the calls that change it.

use banda_kernel::{Call, Reach, Refusal};
use banda_system::host;
use std::path::{Path, PathBuf};

/// What is at `asked` itself, not where its link leads: its folder goes
/// through the guard, then its name. On Windows a name it refuses is
/// refused here too, as `.git.` opens `.git`; and an entry there is named
/// as the system names it, as `GIT~1`, a short name, is `.git`, so the
/// fence sees what the name opens.
pub fn entry(call: &Call, asked: &str) -> Result<PathBuf, Refusal> {
    let path = Path::new(asked);
    let (Some(name), Some(folder)) = (path.file_name(), path.parent()) else {
        return Err(Refusal::invalid(format!(
            "{asked} names no file nor folder."
        )));
    };
    if let Some(why) = host::refused_name(&name.to_string_lossy()) {
        return Err(Refusal::invalid(format!("{asked}: {why}")));
    }
    Ok(long_named(Reach::of(call, folder)?.into_path().join(name)))
}

/// `path`, when it is there and no link, with the name Windows keeps for
/// it, not a short one it was asked by; as it is elsewhere.
fn long_named(path: PathBuf) -> PathBuf {
    let plain = |path: &Path| std::fs::symlink_metadata(path).is_ok_and(|meta| !meta.is_symlink());
    if !cfg!(windows) || !plain(&path) {
        return path;
    }
    match dunce::canonicalize(&path)
        .ok()
        .as_deref()
        .and_then(Path::file_name)
    {
        Some(name) => path.with_file_name(name),
        None => path,
    }
}
