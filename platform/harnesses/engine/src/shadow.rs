//! Codex's accounts share their sessions (ADR 0078, decision 3).
//!
//! Each Codex account signs in in a home of its own, its `CODEX_HOME`.
//! Banda makes that home a shadow of the Harness's shared one: every entry
//! of the shared home is linked into it, but the account's own sign-in
//! and what Codex writes of it ([`own`]). So every account reads and
//! writes the same `sessions`, and any of them goes on with a Thread's
//! session, as T3 Code does.
//!
//! Codex's hidden reasoning is sealed for the account that wrote it. A
//! session that moves to another account forgets it ([`forget_reasoning`]),
//! else the new account's first request is refused with
//! `invalid_encrypted_content`.

use banda_system::host::{read_beneath, write_beneath};
use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// The variable that names Codex's home.
pub const VARIABLE: &str = crate::kinds::CODEX.home.unwrap();

/// Whether a home can shadow another here: not where links need the
/// Person's leave, Windows, where each Codex account keeps its sessions and
/// a Thread moves to none (`Harness::sessions`).
pub const LINKS: bool = cfg!(unix);

/// What the shared home holds for every account, made there first when it
/// is not yet, so no account's Codex makes one of its own.
#[cfg(unix)]
const SHARED: [&str; 2] = ["sessions", "archived_sessions"];

/// Whether an entry of a Codex home is the account's own and never
/// shared: its sign-in and its lock, the models its sign-in may use, and
/// what Codex keeps of one process, as T3 Code keeps them.
#[cfg(unix)]
fn own(name: &str) -> bool {
    matches!(
        name,
        "auth.json" | "auth.lock" | "log" | "tmp" | "memories" | ".DS_Store"
    ) || name.starts_with("models_cache")
}

/// The Codex home `env` names: its `CODEX_HOME`, else the engine's own,
/// else `~/.codex`.
pub fn home(env: &BTreeMap<String, String>) -> Option<PathBuf> {
    crate::kinds::CODEX.home(env, dirs::home_dir().as_deref())
}

/// Whether two folders are one.
#[cfg(unix)]
fn same(a: &Path, b: &Path) -> bool {
    let real = |path: &Path| dunce::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    real(a) == real(b)
}

/// Makes `home` a shadow of `shared`: each entry of `shared` linked into
/// it but the account's [`own`].
///
/// An entry `home` has of its own stays, the account's: its own
/// `config.toml`, say. Its own `sessions` and `archived_sessions` are moved
/// into the shared ones, file by file, so a Thread that ran on the account
/// before goes on; what could not move is set aside as
/// `<name>.before-banda`, and the link takes its place.
#[cfg(unix)]
pub fn make(home: &Path, shared: &Path) -> io::Result<()> {
    use std::os::unix::fs::symlink;
    if same(home, shared) {
        return Ok(());
    }
    std::fs::create_dir_all(home)?;
    for name in SHARED {
        std::fs::create_dir_all(shared.join(name))?;
    }
    for entry in std::fs::read_dir(shared)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_str().is_none_or(own) {
            continue;
        }
        let (there, here) = (entry.path(), home.join(&name));
        match std::fs::symlink_metadata(&here) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => symlink(&there, &here)?,
            Err(error) => return Err(error),
            Ok(found) if found.file_type().is_symlink() => {
                if std::fs::read_link(&here)? != there {
                    std::fs::remove_file(&here)?;
                    symlink(&there, &here)?;
                }
            }
            Ok(found) if found.is_dir() && SHARED.iter().any(|s| name == *s) => {
                merge(&here, &there)?;
                if std::fs::remove_dir(&here).is_err() {
                    std::fs::rename(&here, aside(&here))?;
                }
                symlink(&there, &here)?;
            }
            // The account's own.
            Ok(_) => {}
        }
    }
    Ok(())
}

/// Moves each file under `from` to the same place under `to`, where none
/// is yet, and removes each folder it empties.
#[cfg(unix)]
fn merge(from: &Path, to: &Path) -> io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (here, there) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type()?.is_dir() {
            std::fs::create_dir_all(&there)?;
            merge(&here, &there)?;
            let _ = std::fs::remove_dir(&here);
        } else if std::fs::symlink_metadata(&there).is_err() {
            std::fs::rename(&here, &there)?;
        }
    }
    Ok(())
}

/// A name beside `path` for what is set aside: `<name>.before-banda`, or
/// with a count after it when that is taken.
#[cfg(unix)]
fn aside(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    (1..)
        .map(|n| match n {
            1 => path.with_file_name(format!("{name}.before-banda")),
            n => path.with_file_name(format!("{name}.before-banda.{n}")),
        })
        .find(|path| std::fs::symlink_metadata(path).is_err())
        .expect("a free name")
}

/// Takes Codex's hidden reasoning out of `session`'s rollout in `home`,
/// as the session moves to another account, which cannot read what the
/// first sealed: the visible conversation, its tool calls and their
/// results stay. Whether there was any to take.
pub fn forget_reasoning(home: &Path, session: &str) -> io::Result<bool> {
    let sessions = home.join("sessions");
    let Some(at) = rollout(&sessions, session)? else {
        return Ok(false);
    };
    let text = read(&sessions, &at, u64::MAX)?;
    let Some(text) = text.and_then(|bytes| String::from_utf8(bytes).ok()) else {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    };
    if !text.lines().any(reasoning) {
        return Ok(false);
    }
    write_beneath(&sessions, &at, unsealed(&text).as_bytes())?;
    Ok(true)
}

/// The rollout of `session` in `sessions`, a home's own or those that
/// wait in a Project's data ([`take_waiting`]), and where it is beneath them:
/// `2026/12/04/rollout-…-<session>.jsonl`. Codex finds a session's
/// rollout by that place, so it goes to another machine's home by it
/// (ADR 0150, decision 9). One Codex compressed is laid out plain first, as
/// Codex does before it goes on in it.
pub fn journal(sessions: &Path, session: &str) -> io::Result<Option<(PathBuf, PathBuf)>> {
    let Some(at) = rollout(sessions, session)? else {
        return Ok(None);
    };
    let file = sessions.join(&at);
    if !file.exists() {
        let Some(bytes) = read(sessions, &at, MOST_JOURNAL)? else {
            return Ok(None);
        };
        write_beneath(sessions, &at, &bytes)?;
    }
    Ok(Some((file, at)))
}

/// Copies to `under` in the folder `into`, for a Project's file, the
/// rollouts of the sessions each of the `homes` is asked for, each at its
/// place beneath the home's `sessions`. One that waits in `waiting`, where
/// the file of a Project left it, goes from there and from no home; of two
/// homes' the longer. One not read, or too large to be taken where it
/// lands, stays out, and the rest go; one `into` has no room for fails it.
pub fn pack(
    waiting: &Path,
    homes: &BTreeMap<PathBuf, HashSet<String>>,
    into: &Path,
    under: &Path,
) -> io::Result<()> {
    let copy = |sessions: &Path, wanted: &mut HashSet<&str>| -> io::Result<()> {
        let left = |error: io::Error| {
            let home = sessions.display();
            tracing::warn!(%error, %home, "a rollout does not go in the Project's file");
        };
        let mut found = Vec::new();
        rollouts(sessions, Path::new(""), wanted, &mut found).unwrap_or_else(left);
        for at in found {
            let bytes = read(sessions, &at, MOST_JOURNAL).unwrap_or_else(|error| {
                left(error);
                None
            });
            let to = under.join(at);
            let had = std::fs::metadata(into.join(&to)).map_or(0, |had| had.len());
            if let Some(bytes) = bytes.filter(|bytes| bytes.len() as u64 > had) {
                write_beneath(into, &to, &bytes)?;
            }
        }
        Ok(())
    };
    // None is taken to a home between the look and the copy.
    let taking = TAKING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut rest = homes.values().flatten().map(String::as_str).collect();
    copy(waiting, &mut rest)?;
    drop(taking);
    // The accounts' homes link to one folder of sessions.
    let mut folders: BTreeMap<PathBuf, HashSet<&str>> = BTreeMap::new();
    for (home, wanted) in homes {
        let sessions = home.join("sessions");
        let real = dunce::canonicalize(&sessions).unwrap_or(sessions);
        let wanted = wanted.iter().map(String::as_str);
        (folders.entry(real).or_default()).extend(wanted.filter(|one| rest.contains(one)));
    }
    for (sessions, mut wanted) in folders {
        copy(&sessions, &mut wanted)?;
    }
    Ok(())
}

/// Held while a rollout that waits is taken, or copied. A Task and its fork
/// name one session, and may start together: one takes it, before either's
/// Codex writes in it.
static TAKING: Mutex<()> = Mutex::new(());

/// Takes the rollout of `session` that waits in `waiting` to `home`, for
/// the session to go on here, and it waits no more. Whether it goes on
/// here: not where the home cannot take it, nor where its own went on, from
/// it or another way: that one knows turns the Project's file does not. One
/// that went on from it still has the reply a Thread `forks` it at. The one
/// that came waits still then, for another Thread that names it to learn
/// the same, and so does one not written, which fails.
pub fn take_waiting(home: &Path, waiting: &Path, session: &str, forks: bool) -> io::Result<bool> {
    let _taking = TAKING.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((file, at)) = journal(waiting, session)? else {
        return Ok(true);
    };
    let why = match place(home, &at, &file, session, true)? {
        Placed::Here => {
            banda_system::host::remove_left(&file)?;
            // With the folders it leaves empty, so a turn finds at once
            // that none waits.
            for above in at.ancestors().skip(1) {
                if std::fs::remove_dir(waiting.join(above)).is_err() {
                    break;
                }
            }
            return Ok(true);
        }
        Placed::Behind if forks => return Ok(true),
        Placed::Behind => "the rollout there is ahead",
        Placed::Not(why) => why,
    };
    tracing::warn!(
        session,
        why,
        "a session does not go on from the Project's file"
    );
    Ok(false)
}

/// What [`place`] did with a rollout.
enum Placed {
    Here,
    /// The one here goes on from it, and stays.
    Behind,
    /// It is refused, and why.
    Not(&'static str),
}

/// Whether `at` is where a rollout of `session` is beneath a home's
/// `sessions`: plain names all the way, the rollout's own last, and a
/// session named by an ID, in letters, digits and dashes.
pub fn journal_at(at: &Path, session: &str) -> bool {
    let plain = (at.components()).all(|part| matches!(part, std::path::Component::Normal(_)));
    let name = at.file_name().unwrap_or_default().to_string_lossy();
    let id = (1..=64).contains(&session.len())
        && session
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-');
    plain && id && name.starts_with("rollout-") && name.ends_with(&format!("-{session}.jsonl"))
}

/// The most a rollout that comes from another machine may hold: one
/// larger stays there, and the session's history is handed instead.
const MOST_JOURNAL: u64 = 256 * 1024 * 1024;

/// Puts the rollout `from`, carried from another machine, at `at` beneath
/// `home`'s `sessions`, for `session` to go on here.
///
/// - A rollout another account sealed its reasoning in comes without
///   it, as this one cannot read it: the account is the one `home` is
///   signed in to.
/// - One read as Codex wrote it may end in half a line, which stays out.
/// - One there already is the session as this machine has it. The one
///   that comes takes its place only where it goes on from it, as a
///   session that left and comes back. Any other is refused, and
///   nothing is written: no rollout here is another machine's to
///   change.
pub fn take_journal(home: &Path, at: &Path, from: &Path, session: &str) -> io::Result<()> {
    let refused = |why| Err(io::Error::new(io::ErrorKind::InvalidInput, why));
    match place(home, at, from, session, false)? {
        Placed::Here => Ok(()),
        Placed::Behind => refused("the rollout there is ahead"),
        Placed::Not(why) => refused(why),
    }
}

/// [`take_journal`], and which way it went. Where the home's says the same,
/// it stays as it is when the one that comes `waited` here: Codex may hold
/// it open, and would lose what it writes next.
fn place(home: &Path, at: &Path, from: &Path, session: &str, waited: bool) -> io::Result<Placed> {
    if !journal_at(at, session) {
        return Ok(Placed::Not("no rollout's place"));
    }
    if std::fs::metadata(from)?.len() > MOST_JOURNAL {
        return Ok(Placed::Not("a rollout too large to take"));
    }
    let Some(text) = whole_lines(std::fs::read(from)?) else {
        return Ok(Placed::Not("no rollout's text"));
    };
    let ours = sealed_by(&text).is_some() && sealed_by(&text) == signed_in(home);
    let coming = if ours {
        text
    } else {
        let kept = unsealed(&text);
        drop(text);
        kept
    };
    let sessions = home.join("sessions");
    std::fs::create_dir_all(&sessions)?;
    let here = match read(&sessions, at, MOST_JOURNAL) {
        // No later try reads it either.
        Err(error) if matches!(error.kind(), TOO_LARGE | BROKEN) || linked(&error) => {
            return Ok(Placed::Not("the rollout there is not read"));
        }
        here => here?,
    };
    if let Some(here) = here {
        let Some(here) = whole_lines(here) else {
            return Ok(Placed::Not("another rollout is there"));
        };
        let (mut new, mut old) = (said(&coming), said(&here));
        loop {
            match (new.next(), old.next()) {
                (Some(new), Some(old)) if new == old => {}
                (Some(_), Some(_)) => return Ok(Placed::Not("another rollout is there")),
                (None, Some(_)) => return Ok(Placed::Behind),
                (None, None) if waited || ours || !here.lines().any(reasoning) => {
                    return Ok(Placed::Here);
                }
                (_, None) => break,
            }
        }
    }
    match write_beneath(&sessions, at, coming.as_bytes()) {
        Err(error) if linked(&error) => {
            return Ok(Placed::Not("its place is behind a link"));
        }
        written => written?,
    }
    // On the disk before the one that came is removed. Windows syncs no
    // file opened to read.
    #[cfg(unix)]
    {
        let landed = sessions.join(at);
        std::fs::File::open(&landed)?.sync_all()?;
        std::fs::File::open(landed.parent().unwrap_or(&sessions))?.sync_all()?;
    }
    Ok(Placed::Here)
}

/// What Codex adds to the name of a rollout it compressed, as it does with
/// one at rest for a week. Where both are there, the plain one is the
/// session's.
const COMPRESSED: &str = ".zst";

/// What [`read`] fails with for a rollout of more than it may hold, and for
/// a compressed one that is none.
const TOO_LARGE: io::ErrorKind = io::ErrorKind::FileTooLarge;
const BROKEN: io::ErrorKind = io::ErrorKind::InvalidData;

/// Whether `host` refused a link on the way, and not the system a right the
/// Person may give yet.
fn linked(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied && error.raw_os_error().is_none()
}

/// The rollout `at` its place beneath `sessions`, plain or compressed, of
/// `most` bytes: none where neither is there.
fn read(sessions: &Path, at: &Path, most: u64) -> io::Result<Option<Vec<u8>>> {
    let past = most.saturating_add(1);
    let mut bytes = read_beneath(sessions, at, past)?;
    if bytes.is_none() {
        let mut compressed = at.as_os_str().to_owned();
        compressed.push(COMPRESSED);
        if let Some(packed) = read_beneath(sessions, Path::new(&compressed), past)? {
            let mut plain = Vec::new();
            zstd::Decoder::new(&packed[..])
                .and_then(|text| text.take(past).read_to_end(&mut plain))
                .map_err(|error| io::Error::new(BROKEN, error))?;
            bytes = Some(plain);
        }
    }
    if (bytes.as_ref()).is_some_and(|bytes| bytes.len() as u64 > most) {
        let why = format!("{} is too large", at.display());
        return Err(io::Error::new(TOO_LARGE, why));
    }
    Ok(bytes)
}

/// The lines of a rollout, without a last one Codex had not written whole;
/// none where they are no text.
fn whole_lines(mut rollout: Vec<u8>) -> Option<String> {
    let end = rollout.iter().rposition(|byte| *byte == b'\n');
    rollout.truncate(end.map_or(0, |at| at + 1));
    String::from_utf8(rollout).ok()
}

/// A rollout's lines but its reasoning.
fn said(rollout: &str) -> impl Iterator<Item = &str> {
    rollout.lines().filter(|line| !reasoning(line))
}

/// The text of what a rollout [`said`].
fn unsealed(rollout: &str) -> String {
    said(rollout).flat_map(|line| [line, "\n"]).collect()
}

/// The account a rollout was written by, as its first line says.
fn sealed_by(rollout: &str) -> Option<String> {
    let first: serde_json::Value = serde_json::from_str(rollout.lines().next()?).ok()?;
    let account = first.get("payload")?.get("creator_account_id")?.as_str()?;
    Some(account.to_owned())
}

/// The account `home` is signed in to, as its `auth.json` names it.
fn signed_in(home: &Path) -> Option<String> {
    let said = std::fs::read(home.join("auth.json")).ok()?;
    let said: serde_json::Value = serde_json::from_slice(&said).ok()?;
    let account = said.get("tokens")?.get("account_id")?.as_str()?;
    Some(account.to_owned())
}

/// Whether a rollout's line is a reasoning item.
fn reasoning(line: &str) -> bool {
    if !line.contains("\"reasoning\"") {
        return false;
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
        return false;
    };
    value["type"] == "response_item" && value["payload"]["type"] == "reasoning"
}

/// Where the rollout of `session` is beneath `sessions` ([`rollouts`]).
fn rollout(sessions: &Path, session: &str) -> io::Result<Option<PathBuf>> {
    let mut found = Vec::new();
    let mut wanted = HashSet::from([session]);
    let read = rollouts(sessions, Path::new(""), &mut wanted, &mut found);
    match found.pop() {
        Some(at) => Ok(Some(at)),
        None => read.map(|()| None),
    }
}

/// Moves the sessions of `wanted` that have a rollout in the folder `under`
/// beneath `sessions` to `found`, as their places beneath `sessions`, each
/// named `rollout-<time>-<session>.jsonl` in a folder of its day, a
/// [`COMPRESSED`] one as its plain one would be: the newest days first, as
/// a session that moves is mostly a recent one. A folder that is not read
/// fails it once the others are.
fn rollouts(
    sessions: &Path,
    under: &Path,
    wanted: &mut HashSet<&str>,
    found: &mut Vec<PathBuf>,
) -> io::Result<()> {
    let mut entries = match std::fs::read_dir(sessions.join(under)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?.collect::<io::Result<Vec<_>>>()?,
    };
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.file_name()));
    let mut read = Ok(());
    for entry in entries {
        if wanted.is_empty() {
            break;
        }
        let name = entry.file_name();
        if entry.file_type()?.is_dir() {
            read = read.and(rollouts(sessions, &under.join(name), wanted, found));
            continue;
        }
        let name = name.to_string_lossy();
        let name = name.strip_suffix(COMPRESSED).unwrap_or(&name);
        let Some(stem) = name.strip_suffix(".jsonl") else {
            continue;
        };
        let its = |one: &&&str| (stem.strip_suffix(**one)).is_some_and(|b| b.ends_with('-'));
        if let Some(session) = wanted.iter().find(its).copied() {
            wanted.remove(session);
            found.push(under.join(name));
        }
    }
    read
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;

    const THOUGHT: &str =
        r#"{"type":"response_item","payload":{"type":"reasoning","encrypted_content":"x"}}"#;

    #[test]
    fn an_accounts_home_links_the_shared_one_but_its_own_sign_in() {
        let dir = tempfile::tempdir().unwrap();
        let (shared, home) = (dir.path().join("codex"), dir.path().join("personal"));
        fs::create_dir_all(shared.join("sessions/2026/11/09")).unwrap();
        for file in [
            "auth.json",
            "config.toml",
            "state_5.sqlite",
            "models_cache.json",
        ] {
            fs::write(shared.join(file), "shared").unwrap();
        }
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join("auth.json"), "personal").unwrap();
        fs::write(home.join("config.toml"), "personal's own").unwrap();

        make(&home, &shared).unwrap();

        assert_eq!(
            fs::read_to_string(home.join("auth.json")).unwrap(),
            "personal"
        );
        assert!(
            !home.join("models_cache.json").exists(),
            "the account's own"
        );
        assert_eq!(
            fs::read_to_string(home.join("config.toml")).unwrap(),
            "personal's own",
            "what the account has of its own stays"
        );
        assert_eq!(
            fs::read_link(home.join("sessions")).unwrap(),
            shared.join("sessions")
        );
        assert_eq!(
            fs::read_link(home.join("state_5.sqlite")).unwrap(),
            shared.join("state_5.sqlite")
        );
        assert!(
            shared.join("archived_sessions").is_dir(),
            "made shared first"
        );
        assert_eq!(
            fs::read_link(home.join("archived_sessions")).unwrap(),
            shared.join("archived_sessions")
        );
        make(&home, &shared).unwrap();
        assert_eq!(
            fs::read_link(home.join("sessions")).unwrap(),
            shared.join("sessions")
        );
    }

    #[test]
    fn an_accounts_own_sessions_move_into_the_shared_ones() {
        let dir = tempfile::tempdir().unwrap();
        let (shared, home) = (dir.path().join("codex"), dir.path().join("work"));
        let day = "sessions/2026/11/08";
        fs::create_dir_all(shared.join(day)).unwrap();
        fs::write(shared.join(day).join("rollout-a.jsonl"), "shared").unwrap();
        fs::create_dir_all(home.join(day)).unwrap();
        fs::write(home.join(day).join("rollout-a.jsonl"), "work's a").unwrap();
        fs::write(home.join(day).join("rollout-b.jsonl"), "work's b").unwrap();

        make(&home, &shared).unwrap();

        let read = |path: PathBuf| fs::read_to_string(path).unwrap();
        assert_eq!(read(shared.join(day).join("rollout-b.jsonl")), "work's b");
        assert_eq!(read(shared.join(day).join("rollout-a.jsonl")), "shared");
        assert_eq!(
            read(home.join("sessions.before-banda/2026/11/08/rollout-a.jsonl")),
            "work's a",
            "what could not move is set aside"
        );
        assert_eq!(
            fs::read_link(home.join("sessions")).unwrap(),
            shared.join("sessions")
        );
    }

    #[test]
    fn the_shared_home_itself_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("sessions")).unwrap();
        make(dir.path(), dir.path()).unwrap();
        assert!(
            !fs::symlink_metadata(dir.path().join("sessions"))
                .unwrap()
                .is_symlink()
        );
    }

    #[test]
    fn a_moved_session_forgets_its_reasoning_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let day = dir.path().join("sessions/2026/11/09");
        fs::create_dir_all(&day).unwrap();
        let lines = [
            r#"{"ordinal":0,"type":"session_meta","payload":{"id":"s1"}}"#,
            r#"{"ordinal":1,"type":"response_item","payload":{"type":"reasoning","encrypted_content":"sealed"}}"#,
            r#"{"ordinal":2,"type":"response_item","payload":{"type":"message","role":"assistant"}}"#,
            r#"{"ordinal":3,"type":"event_msg","payload":{"type":"task_complete"}}"#,
        ];
        let file = day.join("rollout-2026-11-09T10-00-00-s1.jsonl");
        fs::write(&file, lines.join("\n") + "\n").unwrap();

        assert!(forget_reasoning(dir.path(), "s1").unwrap());
        let left = fs::read_to_string(&file).unwrap();
        assert_eq!(left, [lines[0], lines[2], lines[3]].join("\n") + "\n");
        assert!(!forget_reasoning(dir.path(), "s1").unwrap(), "none left");
        assert!(
            !forget_reasoning(dir.path(), "s2").unwrap(),
            "no such session"
        );
    }

    #[test]
    fn a_rollout_goes_to_another_home_by_its_place_and_forgets_reasoning_another_account_sealed() {
        let (dir, session) = (
            tempfile::tempdir().unwrap(),
            "01a242a9-f61c-7a03-af72-856ec2d51574",
        );
        let (ours, theirs, other) = (
            dir.path().join("ours"),
            dir.path().join("theirs"),
            dir.path().join("other"),
        );
        let name = format!("2026/12/04/rollout-2026-12-04T21-06-04-{session}.jsonl");
        let at = Path::new(&name);
        let meta = r#"{"type":"session_meta","payload":{"creator_account_id":"acct-1"}}"#;
        let thought = THOUGHT;
        let said = r#"{"type":"response_item","payload":{"type":"message","role":"user"}}"#;
        fs::create_dir_all(ours.join("sessions").join(at).parent().unwrap()).unwrap();
        let text = format!("{meta}\n{thought}\n{said}\n");
        fs::write(ours.join("sessions").join(at), &text).unwrap();
        // Found in its home, with its place beneath the sessions.
        let (file, found) = journal(&ours.join("sessions"), session).unwrap().unwrap();
        assert_eq!(found, at);
        assert!(
            journal(&ours.join("sessions"), "another")
                .unwrap()
                .is_none()
        );

        // A home signed in to the same account takes it whole.
        let signed = |home: &Path, account: &str| {
            fs::create_dir_all(home).unwrap();
            let auth = format!(r#"{{"tokens":{{"account_id":"{account}"}}}}"#);
            fs::write(home.join("auth.json"), auth).unwrap();
        };
        signed(&theirs, "acct-1");
        take_journal(&theirs, at, &file, session).unwrap();
        let read = |home: &Path| fs::read_to_string(home.join("sessions").join(at)).unwrap();
        assert_eq!(read(&theirs), text);
        // The session went on there and comes back: it takes the place
        // of the one this home kept. One that does not go on from it is
        // refused, and this home's stays.
        let more = format!("{text}{said}\n");
        fs::write(&file, &more).unwrap();
        take_journal(&theirs, at, &file, session).unwrap();
        assert_eq!(read(&theirs), more);
        fs::write(&file, format!("{meta}\nanother\n")).unwrap();
        take_journal(&theirs, at, &file, session).unwrap_err();
        assert_eq!(read(&theirs), more);
        fs::write(&file, &text).unwrap();

        // Another account cannot read what the first sealed: it keeps
        // the conversation, and forgets the reasoning.
        signed(&other, "acct-2");
        take_journal(&other, at, &file, session).unwrap();
        assert_eq!(read(&other), format!("{meta}\n{said}\n"));

        // A place that is no rollout's of that session is refused, and
        // a session named in more than letters, digits and dashes.
        let bad = [
            format!("../rollout-x-{session}.jsonl"),
            format!("/tmp/rollout-x-{session}.jsonl"),
            "2026/rollout-x-other.jsonl".to_owned(),
            format!("2026/notes-{session}.jsonl"),
        ];
        for bad in &bad {
            assert!(
                take_journal(&theirs, Path::new(bad), &file, session).is_err(),
                "{bad}"
            );
        }
        let odd = Path::new("2026/rollout-x-a.b.jsonl");
        assert!(take_journal(&theirs, odd, &file, "a.b").is_err());
    }

    /// For a Project's file: each home's once, but one that waits in its
    /// data, which a turn takes and which is gone from there then.
    #[test]
    fn the_rollouts_of_a_project_s_sessions_wait_in_its_data_until_a_turn_takes_them() {
        let dir = tempfile::tempdir().unwrap();
        let [shared, account, waiting, there] =
            ["shared", "account", "waiting", "there"].map(|name| dir.path().join(name));
        let place =
            |session: &str| format!("2026/12/04/rollout-2026-12-04T21-06-04-{session}.jsonl");
        let put = |sessions: &Path, session: &str, text: &str| {
            let file = sessions.join(place(session));
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        for session in ["a-1", "a-2", "a-3"] {
            put(&shared.join("sessions"), session, "{}\n");
        }
        put(&waiting, "a-3", "{}\n{}\n{\"cut");
        fs::create_dir_all(&account).unwrap();
        make(&account, &shared).unwrap();

        // The one that waits goes from there, whatever a home has.
        let wanted: HashSet<String> = ["a-1", "a-3", "none"].map(str::to_owned).into();
        let homes = [shared, account, dir.path().join("gone")].map(|home| (home, wanted.clone()));
        let into = dir.path().join("into");
        let under = Path::new("under");
        fs::create_dir(&into).unwrap();
        pack(&dir.path().join("none"), &BTreeMap::new(), &into, under).unwrap();
        assert!(!into.join(under).exists(), "no folder for none");
        pack(&waiting, &homes.into(), &into, under).unwrap();
        let read = |session: &str| fs::read_to_string(into.join(under).join(place(session)));
        assert_eq!(read("a-1").unwrap(), "{}\n");
        assert_eq!(read("a-3").unwrap(), "{}\n{}\n{\"cut");
        assert!(read("a-2").is_err(), "no other session's");
        // Two homes that have it each its own way keep no file from being made.
        let homes = [("one", "{}\n"), ("two", "[]\n[]\n")].map(|(home, text)| {
            put(&dir.path().join(home).join("sessions"), "a-4", text);
            (dir.path().join(home), HashSet::from(["a-4".to_owned()]))
        });
        pack(&waiting, &homes.into(), &into, under).unwrap();
        assert_eq!(read("a-4").unwrap(), "[]\n[]\n");

        // Whole lines alone, and what the home has already goes on.
        let landed = there.join("sessions").join(place("a-3"));
        for _ in 0..2 {
            assert!(take_waiting(&there, &waiting, "a-3", false).unwrap());
            assert_eq!(fs::read_to_string(&landed).unwrap(), "{}\n{}\n");
            assert!(!waiting.exists(), "nor the folders it was in");
        }
        // One with nothing new leaves the home's file as it is, where a
        // Codex may write.
        let meta = r#"{"type":"session_meta","payload":{"creator_account_id":"acct-1"}}"#;
        let (ours, said) = (format!("{meta}\n{THOUGHT}\n"), format!("{meta}\n"));
        fs::write(&landed, &ours).unwrap();
        put(&waiting, "a-3", &said);
        assert!(take_waiting(&there, &waiting, "a-3", false).unwrap());
        assert_eq!(fs::read_to_string(&landed).unwrap(), ours);
        // Codex compresses one at rest for a week, and reads the plain one
        // where both are.
        let press = |file: &Path| {
            let text = zstd::encode_all(&fs::read(file).unwrap()[..], 0).unwrap();
            fs::write(file.with_extension("jsonl.zst"), text).unwrap();
            fs::remove_file(file).unwrap();
        };
        fs::write(&landed, "{}\n{}\n").unwrap();
        press(&landed);
        let packed = Path::new("packed");
        let homes = [(there.clone(), HashSet::from(["a-3".to_owned()]))];
        pack(&dir.path().join("none"), &homes.into(), &into, packed).unwrap();
        let text = fs::read_to_string(into.join(packed).join(place("a-3"))).unwrap();
        assert_eq!(text, "{}\n{}\n");
        put(&waiting, "a-3", "{}\n");
        assert!(!take_waiting(&there, &waiting, "a-3", false).unwrap());
        assert!(!landed.exists(), "the home's is ahead, compressed too");
        let (file, _) = journal(&there.join("sessions"), "a-3").unwrap().unwrap();
        assert_eq!(fs::read_to_string(file).unwrap(), "{}\n{}\n");
        fs::write(&landed, &ours).unwrap();
        press(&landed);
        assert!(forget_reasoning(&there, "a-3").unwrap());
        assert_eq!(fs::read_to_string(&landed).unwrap(), said);
        // One that is none is no session to go on in, now or later.
        press(&landed);
        fs::write(landed.with_extension("jsonl.zst"), "no zstd").unwrap();
        assert!(!take_waiting(&there, &waiting, "a-3", false).unwrap());

        // One the home's own went on from knows less than that one, whose
        // turns its Thread never had.
        fs::write(&landed, "{}\n{}\n").unwrap();
        put(&waiting, "a-3", "{}\n");
        assert!(!take_waiting(&there, &waiting, "a-3", false).unwrap());
        assert!(take_waiting(&there, &waiting, "a-3", true).unwrap());
        assert_eq!(fs::read_to_string(&landed).unwrap(), "{}\n{}\n");
        assert!(waiting.join(place("a-3")).exists());
        // A half line of the home's own is not another way.
        fs::write(&landed, "{}\n{\"cut").unwrap();
        put(&waiting, "a-3", "{}\n{}\n");
        assert!(take_waiting(&there, &waiting, "a-3", false).unwrap());
        assert_eq!(fs::read_to_string(&landed).unwrap(), "{}\n{}\n");
        // One that went another way does not go on here.
        put(&waiting, "a-3", "{}\n[]\n");
        assert!(!take_waiting(&there, &waiting, "a-3", false).unwrap());
        assert_eq!(fs::read_to_string(&landed).unwrap(), "{}\n{}\n");
        assert!(waiting.join(place("a-3")).exists());
        // One whose day is behind a link in the home is not taken there.
        let elsewhere = dir.path().join("elsewhere");
        fs::rename(there.join("sessions/2026"), &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, there.join("sessions/2026")).unwrap();
        for session in ["a-1", "a-3"] {
            put(&waiting, session, "{}\n");
            assert!(!take_waiting(&there, &waiting, session, false).unwrap());
        }
        // One that cannot be written waits for the next try.
        put(&waiting, "a-1", "{}\n");
        fs::remove_dir_all(there.join("sessions")).unwrap();
        fs::write(there.join("sessions"), "in the way").unwrap();
        take_waiting(&there, &waiting, "a-1", false).unwrap_err();
        assert!(waiting.join(place("a-1")).exists());
    }
}
