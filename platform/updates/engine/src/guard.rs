//! What `banda-update run` keeps beside the engine's copies (ADR 0131,
//! decision 2): the copies that did not start, which nothing takes again,
//! and the state of its last look, which the engine reads. And the guard
//! of a move: once the engine moved onto a copy, that copy must answer on
//! its version within [`GRACE_MS`], or it is put back. A copy that says
//! it still steps its stores ([`Opening`]) has longer, while its beat
//! moves (#3373).

use crate::UpdateState;
use banda_system::host::write_private_unsynced;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// How long a copy the engine moved onto has to answer on its version.
pub const GRACE_MS: i64 = 2 * 60 * 1000;

/// A move older than this is history: what runs now came some other way,
/// as a window's newer app. And the longest a copy that still steps its
/// stores is waited for.
const HISTORY_MS: i64 = 30 * 60 * 1000;

/// How long the beat of a copy that steps its stores may stand still
/// before it is taken as hung. A step that rewrites a 4 GB store's table
/// took 80 s on devbox's disk (#3373), and it beats inside that step.
const STILL_MS: i64 = 60 * 1000;

/// The file in the state folder, beside `engine.json`, where a copy says
/// it opens.
const OPENING: &str = "opening.json";

/// What a copy says while it opens, before it answers on its version: its
/// version, and when the kernel last stepped or copied a store in it
/// ([`banda_kernel::stepped_at`]).
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Opening {
    version: String,
    beat: i64,
}

/// What `opening.json` in `state` says.
pub fn opening(state: &Path) -> Option<Opening> {
    serde_json::from_slice(&std::fs::read(state.join(OPENING)).ok()?).ok()
}

/// Says `opening` in `state`: whole or not at all.
fn keep_opening(state: &Path, opening: &Opening) -> std::io::Result<()> {
    write_private_unsynced(&state.join(OPENING), &serde_json::to_vec(opening)?)
}

/// Says in `state` each 5 s, while the engine that runs `version` opens
/// and until it is dropped, when the kernel last stepped or copied a
/// store, once that moved: nothing while no store steps.
pub async fn say_opening(state: std::path::PathBuf, version: &str) {
    let mut every = tokio::time::interval(std::time::Duration::from_secs(5));
    let mut said = Opening {
        version: version.to_owned(),
        beat: 0,
    };
    loop {
        every.tick().await;
        let Some(beat) = banda_kernel::stepped_at().filter(|beat| *beat != said.beat) else {
            continue;
        };
        said.beat = beat;
        if let Err(error) = keep_opening(&state, &said) {
            tracing::warn!(%error, "that the engine opens is not said");
        }
    }
}

/// The stores the kernel set aside in `folders` as an engine came back
/// from `to`, as `kernel/README.md` names them ("Going back a build"):
/// `project.sqlite3.from-<to>-<time>`, with `<to>` cleaned as a version
/// is, and without their `-wal` and `-shm`.
pub fn kept_aside(folders: impl IntoIterator<Item = PathBuf>, to: &str) -> Vec<PathBuf> {
    let to: String = (to.chars())
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
        .take(64)
        .collect();
    let start = format!("project.sqlite3.from-{to}-");
    let mut kept: Vec<PathBuf> = (folders.into_iter())
        .filter_map(|folder| folder.read_dir().ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.starts_with(&start) && !name.ends_with("-wal") && !name.ends_with("-shm")
                })
        })
        .collect();
    kept.sort();
    kept
}

/// The file in `engine/` that lists the versions that did not start, one a
/// line.
const BAD: &str = "bad";

/// The file in `engine/` that keeps the last look's state.
const STATE: &str = "state.json";

/// The versions that did not start, as `engine/bad` lists them, but for
/// the one the Person chose: that is tried, and its choice goes if it
/// does not start (`mark_bad`).
pub fn bad(engine: &Path) -> Vec<String> {
    let chosen = crate::chosen(engine);
    let mut listed = listed(engine);
    listed.retain(|one| Some(one) != chosen.as_ref());
    listed
}

/// What `engine/bad` lists.
fn listed(engine: &Path) -> Vec<String> {
    std::fs::read_to_string(engine.join(BAD))
        .map(|said| {
            said.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Lists `version` as one that did not start: whole or not at all. The
/// Person's choice of it goes then, or it is tried again and again, and
/// the looks take nothing newer.
pub fn mark_bad(engine: &Path, version: &str) -> std::io::Result<()> {
    if crate::chosen(engine).as_deref() == Some(version) {
        crate::drop_choice(engine);
    }
    let mut listed = listed(engine);
    if listed.iter().any(|one| one == version) {
        return Ok(());
    }
    listed.push(version.to_owned());
    list(engine, &listed)
}

/// Keeps `listed` in `engine/bad`, whole or not at all.
fn list(engine: &Path, listed: &[String]) -> std::io::Result<()> {
    let lines: String = listed.iter().map(|one| format!("{one}\n")).collect();
    write_private_unsynced(&engine.join(BAD), lines.as_bytes())
}

/// Whether the Person chose the copy `moved` went onto after that move:
/// what became of the move is history, and the copy is to be tried anew.
pub fn chosen_since(engine: &Path, moved: &Moved) -> bool {
    let kept = std::fs::metadata(engine.join(crate::CHOSEN)).and_then(|file| file.modified());
    let at = kept
        .ok()
        .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
    crate::chosen(engine).as_ref() == Some(&moved.to)
        && at.is_some_and(|at| at.as_millis() > u128::try_from(moved.at).unwrap_or_default())
}

/// Keeps `state` as the last look's, whole or not at all.
pub fn keep_state(engine: &Path, state: &UpdateState) {
    let Ok(text) = serde_json::to_vec(state) else {
        return;
    };
    if let Err(error) = write_private_unsynced(&engine.join(STATE), &text) {
        tracing::warn!(%error, "the updates' state is not kept");
    }
}

/// The last look's state, and when it was kept.
pub fn kept_state(engine: &Path) -> Option<(UpdateState, std::time::SystemTime)> {
    let path = engine.join(STATE);
    let when = std::fs::metadata(&path).ok()?.modified().ok()?;
    let state = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
    Some((state, when))
}

/// A move, as the engine keeps it in `engine/moved` before it moves.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Moved {
    pub to: String,
    pub from: String,
    pub at: i64,
    /// The copy moved onto ran for [`GRACE_MS`], and said so.
    #[serde(default)]
    pub arrived: bool,
}

/// The last move, as `engine/moved` says it.
pub fn moved(engine: &Path) -> Option<Moved> {
    serde_json::from_str(&std::fs::read_to_string(engine.join(crate::MOVED)).ok()?).ok()
}

/// The copy the engine that runs `version` moved onto and came back
/// from, at `now`: the last move went from `version`, less than
/// [`BACK_MS`] ago, and its copy never said it arrived. It crashed as it
/// started, or the guard put it back, and the copy before started again.
/// A move older than that is history: what runs now came some other way.
pub fn came_back(engine: &Path, version: &str, now: i64) -> Option<String> {
    let moved = moved(engine)?;
    let back = moved.from == version && moved.to != version && !moved.arrived;
    (back && now - moved.at < BACK_MS).then_some(moved.to)
}

/// How long after a move the copy before, started again, came back from
/// it: twice the longest the guard waits ([`HISTORY_MS`]), so one it put
/// back at the end of that wait is still a come-back.
const BACK_MS: i64 = 2 * HISTORY_MS;

/// Says in `engine/moved` that the copy that runs `version` arrived, when
/// the last move went onto it: whole or not at all. One that did not start
/// before is listed so no more.
pub fn keep_arrived(engine: &Path, version: &str) {
    let mut listed = listed(engine);
    if listed.iter().any(|one| one == version) {
        listed.retain(|one| one != version);
        if let Err(error) = list(engine, &listed) {
            tracing::warn!(%error, "a copy that arrived stays listed as one that did not start");
        }
    }
    let path = engine.join(crate::MOVED);
    let Some(mut said) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
    else {
        return;
    };
    if said["to"] != version || said["arrived"] == true {
        return;
    }
    said["arrived"] = true.into();
    if let Err(error) = write_private_unsynced(&path, said.to_string().as_bytes()) {
        tracing::warn!(%error, "that the engine arrived is not kept");
    }
}

/// Waits for any other look or take on `engine` to finish, and holds
/// `engine/.update.lock` until the file it answers is dropped: two never
/// take at once, `banda-update`'s service and one the engine asked. It
/// blocks while it waits.
pub fn lock(engine: &Path) -> Option<std::fs::File> {
    std::fs::create_dir_all(engine).ok()?;
    let file = std::fs::File::create(engine.join(".update.lock")).ok()?;
    file.lock().ok()?;
    Some(file)
}

/// What the guard does about a move.
#[derive(Debug, PartialEq, Eq)]
pub enum Guard {
    /// The copy answers on its version.
    Fine,
    /// It still has time.
    Wait,
    /// It did not answer in time: it is marked bad, and the copy it moved
    /// from starts again.
    PutBack,
}

/// What the guard does about `moved`, as the engine that answers says
/// `running`, and the copy that opens says `opening`, at `now`. A move
/// onto a copy already marked `bad` was put back, by the guard or by the
/// engine as it came back from it: put back again, it would stop the copy
/// before as it starts, again and again. A copy that arrived ran its
/// [`GRACE_MS`] already. Past [`GRACE_MS`], the copy moved onto that says
/// it steps its stores is waited for while its beat moves, up to
/// [`HISTORY_MS`] whole; a beat that stood still is no step, and a move
/// older than that with none is history (#3373).
pub fn guard(
    moved: &Moved,
    running: Option<&str>,
    bad: &[String],
    opening: Option<&Opening>,
    now: i64,
) -> Guard {
    let past = running
        .is_some_and(|running| running == moved.to || crate::feed::is_above(running, &moved.to));
    let stepping = opening.is_some_and(|said| {
        said.version == moved.to && said.beat >= moved.at && now - said.beat < STILL_MS
    });
    let waited = now - moved.at;
    if past || moved.arrived || bad.contains(&moved.to) || (waited >= HISTORY_MS && !stepping) {
        Guard::Fine
    } else if waited < GRACE_MS || (stepping && waited < HISTORY_MS) {
        Guard::Wait
    } else {
        Guard::PutBack
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_answers_in_time_is_fine_and_one_that_does_not_goes_back() {
        let moved = Moved {
            to: "0.1.0-dev.12".into(),
            from: "0.1.0-dev.11".into(),
            at: 1_000,
            arrived: false,
        };
        assert_eq!(
            guard(
                &moved,
                Some("0.1.0-dev.12"),
                &[],
                None,
                1_000 + GRACE_MS * 2
            ),
            Guard::Fine
        );
        assert_eq!(guard(&moved, None, &[], None, 1_000 + 5_000), Guard::Wait);
        assert_eq!(
            guard(&moved, Some("0.1.0-dev.11"), &[], None, 1_000 + 5_000),
            Guard::Wait
        );
        assert_eq!(
            guard(&moved, None, &[], None, 1_000 + GRACE_MS),
            Guard::PutBack
        );
        // Newer than the copy, or long ago: it came some other way.
        assert_eq!(
            guard(&moved, Some("0.1.0-dev.13"), &[], None, 1_000 + GRACE_MS),
            Guard::Fine
        );
        assert_eq!(
            guard(&moved, None, &[], None, 1_000 + 60 * 60 * 1000),
            Guard::Fine
        );
        assert_eq!(
            guard(&moved, Some("0.1.0-dev.11"), &[], None, 1_000 + GRACE_MS),
            Guard::PutBack
        );
        // Put back already: the copy before runs, or is starting, and
        // stays.
        let bad = ["0.1.0-dev.12".to_owned()];
        assert_eq!(
            guard(&moved, None, &bad, None, 1_000 + GRACE_MS),
            Guard::Fine
        );
        assert_eq!(
            guard(&moved, Some("0.1.0-dev.11"), &bad, None, 1_000 + GRACE_MS),
            Guard::Fine
        );
    }

    /// A copy that says it steps its stores is waited for while its beat
    /// moves, and no longer than the move's history (#3373).
    #[test]
    fn a_copy_that_steps_its_stores_is_waited_for_while_its_beat_moves() {
        let moved = Moved {
            to: "0.1.0-dev.12".into(),
            from: "0.1.0-dev.11".into(),
            at: 1_000,
            arrived: false,
        };
        let beat = |version: &str, beat| Opening {
            version: version.into(),
            beat,
        };
        let late = 1_000 + GRACE_MS * 3;
        let at = |said: &Opening, now| guard(&moved, None, &[], Some(said), now);
        assert_eq!(at(&beat("0.1.0-dev.12", late - 5_000), late), Guard::Wait);
        // Its beat stood still: it hangs.
        let still = beat("0.1.0-dev.12", late - STILL_MS);
        assert_eq!(at(&still, late), Guard::PutBack);
        // Another copy's word, or one from before this move, is no beat.
        assert_eq!(at(&beat("0.1.0-dev.11", late), late), Guard::PutBack);
        assert_eq!(at(&beat("0.1.0-dev.12", 500), late), Guard::PutBack);
        // Not past the whole of a move's wait, though it still beats.
        let end = 1_000 + HISTORY_MS;
        assert_eq!(at(&beat("0.1.0-dev.12", end - 1), end), Guard::PutBack);
        // Days on, a start whose beat stood still since is no hang: the
        // move is history. And a copy that arrived is fine whenever.
        let days = 1_000 + 3 * 24 * 60 * 60 * 1000;
        assert_eq!(at(&beat("0.1.0-dev.12", late), days), Guard::Fine);
        let arrived = Moved {
            arrived: true,
            ..moved.clone()
        };
        assert_eq!(guard(&arrived, None, &[], None, late), Guard::Fine);
        // Once it answers, it is fine.
        let said = beat("0.1.0-dev.12", late);
        assert_eq!(
            guard(&moved, Some("0.1.0-dev.12"), &[], Some(&said), late),
            Guard::Fine
        );
        let state = tempfile::tempdir().unwrap();
        assert_eq!(opening(state.path()), None);
        keep_opening(state.path(), &said).unwrap();
        assert_eq!(opening(state.path()), Some(said));
    }

    #[test]
    fn a_copy_the_engine_came_back_from_is_one_that_never_arrived() {
        let engine = tempfile::tempdir().unwrap();
        let (old, new) = ("0.1.0-dev.11", "0.1.0-dev.12");
        assert_eq!(came_back(engine.path(), old, 2_000), None, "it never moved");
        std::fs::write(
            engine.path().join(crate::MOVED),
            format!(r#"{{"to":"{new}","from":"{old}","at":1000,"idle":true}}"#),
        )
        .unwrap();
        assert_eq!(came_back(engine.path(), old, 2_000).as_deref(), Some(new));
        assert_eq!(
            came_back(engine.path(), new, 2_000),
            None,
            "the copy itself"
        );
        // The copy before says nothing for the one moved onto.
        keep_arrived(engine.path(), old);
        assert_eq!(came_back(engine.path(), old, 2_000).as_deref(), Some(new));
        keep_arrived(engine.path(), new);
        assert_eq!(
            came_back(engine.path(), old, 2_000),
            None,
            "it ran, and stopped"
        );
        let kept = moved(engine.path()).unwrap();
        assert!(kept.arrived);
        assert_eq!(
            (kept.to.as_str(), kept.from.as_str(), kept.at),
            (new, old, 1000)
        );
    }

    #[test]
    fn a_bad_version_is_listed_once() {
        let engine = tempfile::tempdir().unwrap();
        assert!(bad(engine.path()).is_empty());
        mark_bad(engine.path(), "0.1.0-dev.12").unwrap();
        mark_bad(engine.path(), "0.1.0-dev.12").unwrap();
        mark_bad(engine.path(), "0.1.0-dev.13").unwrap();
        assert_eq!(bad(engine.path()), ["0.1.0-dev.12", "0.1.0-dev.13"]);
    }

    #[test]
    fn a_version_that_did_not_start_is_tried_while_it_is_chosen_and_once() {
        let engine = tempfile::tempdir().unwrap();
        let chosen = engine.path().join(crate::CHOSEN);
        mark_bad(engine.path(), "0.1.0-dev.12").unwrap();
        std::fs::write(&chosen, "0.1.0-dev.12\n").unwrap();
        mark_bad(engine.path(), "0.1.0-dev.13").unwrap();
        assert_eq!(bad(engine.path()), ["0.1.0-dev.13"]);
        // The choice dropped, it is as it was.
        crate::drop_choice(engine.path());
        assert_eq!(bad(engine.path()), ["0.1.0-dev.12", "0.1.0-dev.13"]);
        // Chosen, and it did not start again: listed once, chosen no more.
        std::fs::write(&chosen, "0.1.0-dev.12\n").unwrap();
        mark_bad(engine.path(), "0.1.0-dev.12").unwrap();
        assert!(!chosen.exists());
        assert_eq!(bad(engine.path()), ["0.1.0-dev.12", "0.1.0-dev.13"]);
        // One that ran after all is listed no more.
        keep_arrived(engine.path(), "0.1.0-dev.12");
        assert_eq!(bad(engine.path()), ["0.1.0-dev.13"]);
    }

    #[test]
    fn the_state_is_kept_whole() {
        let engine = tempfile::tempdir().unwrap();
        let state = UpdateState {
            running: "0.1.0-dev.11".into(),
            ready: Some("0.1.0-dev.12".into()),
            ..UpdateState::default()
        };
        keep_state(engine.path(), &state);
        assert_eq!(kept_state(engine.path()).unwrap().0, state);
    }

    /// A module of the machine with `steps`: what a build before and a
    /// newer one step the machine's store by.
    struct Kept(&'static [&'static str]);

    #[async_trait::async_trait]
    impl banda_kernel::Module for Kept {
        fn name(&self) -> &'static str {
            "kept"
        }

        fn scope(&self) -> banda_kernel::Scope {
            banda_kernel::Scope::Machine
        }

        fn migrations(&self) -> &'static [&'static str] {
            self.0
        }

        fn right(&self, _: &str) -> Option<banda_kernel::Right> {
            None
        }

        fn kind(&self, _: &str) -> Option<banda_kernel::Kind> {
            None
        }

        async fn call(
            &self,
            _: banda_kernel::Call,
            _: &str,
            _: serde_json::Value,
        ) -> Result<serde_json::Value, banda_kernel::Refusal> {
            Err(banda_kernel::Refusal::not_found("Nothing here."))
        }
    }

    /// Opens a kernel whose machine is in `root`, its module at `steps`,
    /// coming back from `back`; then lets it go whole. Says whether it
    /// opened.
    async fn opened(root: &Path, steps: &'static [&'static str], back: Option<String>) -> bool {
        let owner = banda_kernel::PersonId::new();
        let builder = banda_kernel::Kernel::builder(root.join("banda"), root.join("data"), owner)
            .machine(root.join("machine"))
            .module(Kept(steps));
        let builder = match back {
            Some(from) => builder.back_from(from),
            None => builder,
        };
        let Ok(kernel) = builder.open().await else {
            return false;
        };
        drop(kernel);
        let lock = root.join("machine").join("project.lock");
        for _ in 0..500 {
            if std::fs::File::open(&lock).is_ok_and(|file| file.try_lock().is_ok()) {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the machine's store was never let go");
    }

    /// P2-9 (#3373): a move onto a build with a new step that never
    /// arrived, and the build before starting again. Only with the
    /// come-back the engine reads does the kernel set the stepped store
    /// aside, by the name the module then finds, whatever the version
    /// holds; and the copy from before is the store again.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_store_set_aside_as_it_comes_back_is_the_one_the_module_finds() {
        const ONE: &[&str] = &["CREATE TABLE kept_items (text TEXT)"];
        const TWO: &[&str] = &[ONE[0], "CREATE TABLE kept_pins (text TEXT)"];
        let root = tempfile::tempdir().unwrap();
        let (engine, machine) = (root.path().join("engine"), root.path().join("machine"));
        let to = "0.2.0-dev.3+odd/../x";
        std::fs::create_dir_all(&engine).unwrap();
        std::fs::write(
            engine.join(crate::MOVED),
            format!(r#"{{"to":"{to}","from":"0.1.0","at":1000}}"#),
        )
        .unwrap();
        assert!(opened(root.path(), ONE, None).await);
        assert!(opened(root.path(), TWO, None).await);
        assert!(machine.join("project.sqlite3.before-update").exists());
        // The build before refuses the store the newer one stepped.
        assert!(!opened(root.path(), ONE, None).await);
        assert_eq!(kept_aside([machine.clone()], to), Vec::<PathBuf>::new());
        assert_eq!(
            came_back(&engine, "0.1.0", 1_000 + BACK_MS),
            None,
            "history"
        );
        let back = came_back(&engine, "0.1.0", 2_000);
        assert_eq!(back.as_deref(), Some(to));
        assert!(opened(root.path(), ONE, back).await);
        let kept = kept_aside([machine.clone()], to);
        assert_eq!(kept.len(), 1, "{kept:?}");
        let name = kept[0].file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with("project.sqlite3.from-0.2.0-dev.3+odd..x-"),
            "{name}"
        );
        assert!(!machine.join("project.sqlite3.before-update").exists());
        assert_eq!(kept_aside([machine], "0.2.0-dev.4"), Vec::<PathBuf>::new());
    }
}
