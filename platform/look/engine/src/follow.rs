//! Following the look's files on disk and keeping the last good [`Look`]
//! when a file is left out whole.

use crate::{Hyprland, Look, Places, Resolved, SettingsFile, keys, resolve};
use std::path::PathBuf;
use std::time::Duration;

/// Prints the look, then again each time a file it reads, or one in
/// `also`, changes or Hyprland reloads, until `emit` says to stop. A
/// broken file keeps the last good look in force, with the new problems.
pub fn follow(
    places: &Places,
    hyprland: Option<Hyprland>,
    also: &[SettingsFile],
    manifests: &keys::Manifests,
    mut emit: impl FnMut(&Look) -> bool,
) {
    // One reload waiting is as good as many: the look is read once.
    let (tell, changes) = std::sync::mpsc::sync_channel(1);
    if let Some(hyprland) = &hyprland {
        hyprland.on_reload(move || {
            let _ = tell.try_send(());
        });
    }
    let windows = || hyprland.as_ref().and_then(|h| h.windows().ok());
    let mut good: Option<Look> = None;
    let mut last: Option<Look> = None;
    let mut files = Files::default();
    loop {
        let look = files.read(|| resolve(places, &windows, also, manifests));
        let shown = kept(&mut good, look);
        if last.as_ref() != Some(&shown) {
            if !emit(&shown) {
                return;
            }
            last = Some(shown);
        }
        loop {
            match changes.recv_timeout(Duration::from_millis(250)) {
                Ok(()) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                // No Hyprland: only the files can change.
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(Duration::from_millis(250))
                }
            }
            if files.changed() {
                break;
            }
        }
    }
}

/// The files a follower last read the look from, and what they held then.
#[derive(Default)]
pub(crate) struct Files {
    pub(crate) watched: Vec<PathBuf>,
    pub(crate) followed: Vec<PathBuf>,
    seen: State,
}

impl Files {
    /// The look `resolve` reads now, and its files kept as they were
    /// before they were read: a save while they are read, or before the
    /// look is out, is still a change to come. Files it did not know
    /// before are kept as never seen, so they are read once more: what
    /// they held is known only after this read, which a save may have
    /// come in the midst of.
    pub(crate) fn read(&mut self, resolve: impl FnOnce() -> Resolved) -> Look {
        let before = state(&self.watched, &self.followed);
        let resolved = resolve();
        self.seen = if resolved.watched == self.watched && resolved.followed == self.followed {
            before
        } else {
            State::default()
        };
        self.watched = resolved.watched;
        self.followed = resolved.followed;
        resolved.look
    }

    /// Whether they hold something else than as they were read.
    pub(crate) fn changed(&self) -> bool {
        state(&self.watched, &self.followed) != self.seen
    }
}

/// What a follower shows of `look`: a value that does not read is left
/// out and the rest applies; a file left out whole keeps `good`, the last
/// good look, with the new problems.
pub(crate) fn kept(good: &mut Option<Look>, look: Look) -> Look {
    let whole = look.problems.iter().any(|problem| problem.left_out);
    match (&*good, whole) {
        (Some(good), true) => Look {
            problems: look.problems,
            ..good.clone()
        },
        _ => {
            *good = Some(look.clone());
            look
        }
    }
}

/// What tells the files a look was read from changed: those `watched` by
/// what they hold ([`fingerprint`]), those `followed` by where they lead
/// ([`targets`]).
type State = (
    Vec<Option<u64>>,
    Vec<Option<(PathBuf, u64, Option<std::time::SystemTime>)>>,
);

fn state(watched: &[PathBuf], followed: &[PathBuf]) -> State {
    (fingerprint(watched), targets(followed))
}

/// What tells a file changed: its bytes, or for a folder the names in it,
/// hashed; none if it is not there. Not its time and size: two quick saves
/// of the same length can share both. Reading a few small files costs
/// nothing, and survives editors that save by renaming and Omarchy
/// replacing its whole theme folder.
fn fingerprint(paths: &[PathBuf]) -> Vec<Option<u64>> {
    use std::hash::{Hash, Hasher};
    paths
        .iter()
        .map(|path| {
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            if path.is_dir() {
                let mut names: Vec<_> = std::fs::read_dir(path)
                    .ok()?
                    .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
                    .collect();
                names.sort();
                names.hash(&mut hash);
            } else {
                std::fs::read(path).ok()?.hash(&mut hash);
            }
            Some(hash.finish())
        })
        .collect()
}

/// Where each link goes, links followed, and that file's size and time;
/// none if it goes nowhere. A picture rewritten in place is a change too.
fn targets(links: &[PathBuf]) -> Vec<Option<(PathBuf, u64, Option<std::time::SystemTime>)>> {
    links
        .iter()
        .map(|link| {
            let target = dunce::canonicalize(link).ok()?;
            let meta = std::fs::metadata(&target).ok()?;
            Some((target, meta.len(), meta.modified().ok()))
        })
        .collect()
}
