//! The copy of a store as it was before an update's steps (#3215): the
//! way back to the build before. A step changes a store for good, and an
//! older engine rightly refuses a store a newer one stepped. So before the
//! first step of an update, the kernel copies the whole store beside it,
//! and the next update with a step writes over that copy. No step runs
//! until the copy is whole. Going back a
//! build is: stop the engine, put the copy in the store's place with the
//! store's `-wal` and `-shm` deleted, start the older build; what was
//! written since is lost (`kernel/README.md`, "Going back a build").

use super::{Error, KERNEL, KERNEL_MIGRATIONS, Tables, copy_whole, steps};
use crate::Refusal;
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// What the copy beside a store is named after it: `project.sqlite3`'s is
/// `project.sqlite3.before-update`. A backup leaves it out, as it does
/// every name the store's starts.
const BEFORE: &str = ".before-update";

/// Copies the store at `path`, open on `sql`, beside it before a step of
/// the kernel's or of one of `modules` runs on it. A store new to every
/// ledger, one with no step to take, or one whose copy was taken before
/// the very steps it takes now (a step that failed is tried again at each
/// start) is left as it is. The copy is written whole under another name
/// and put in place in one step, so a copy cut short never takes its
/// name. One that cannot be made keeps the store as it is: no step runs,
/// and the store does not open, with why in words.
pub(super) fn keep(sql: &Connection, path: &Path, modules: &[Tables]) -> Result<(), Error> {
    let ledgers = [(KERNEL, KERNEL_MIGRATIONS.len())].into_iter();
    let ledgers = ledgers.chain(modules.iter().map(|t| (t.kept(), t.migrations.len())));
    sql.busy_timeout(Duration::from_secs(5))?;
    let seen = seen(sql, ledgers)?;
    // A store a newer kernel stepped is refused after this; its way back
    // stays as it is. A module a newer build stepped only turns off.
    let newer = (seen.iter()).any(|(ledger, done, known)| *ledger == KERNEL && done > known);
    let behind = seen
        .iter()
        .any(|(_, done, known)| *done > 0 && done < known);
    let copy = beside(path);
    if newer || !behind || taken(&copy, &seen) {
        return Ok(());
    }
    let began = Instant::now();
    let needs: i64 = sql.query_row(
        "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
        [],
        |row| row.get(0),
    )?;
    let needs = u64::try_from(needs).unwrap_or(0);
    if let Some(free) = free_room(path)
        && needs.saturating_add(HEADROOM) > free
    {
        return Err(Refusal::conflict(format!(
            "Banda did not update this store: keeping it as it was before the update and updating it take about {} MB, and its disk has {} MB free. Free some, then start Banda again.",
            (needs + HEADROOM).div_ceil(1 << 20),
            free >> 20
        ))
        .into());
    }
    let writing = named(&copy, crate::project::UNFINISHED);
    let unkept = |why: String| {
        Error::from(Refusal::conflict(format!(
            "Banda did not update this store: it could not keep it as it was before the update in {} ({why}). Start Banda again once that is put right.",
            writing.display()
        )))
    };
    copy_whole(sql, &writing).map_err(|error| unkept(error.to_string()))?;
    crate::host::rename(&writing, &copy).map_err(|error| unkept(error.to_string()))?;
    tracing::info!(
        copy = %copy.display(),
        bytes = needs,
        took_ms = began.elapsed().as_millis() as u64,
        "the store as it was before this update's steps is kept beside it"
    );
    Ok(())
}

/// What the disk must have free beyond the copy, for the steps after it.
const HEADROOM: u64 = 64 << 20;

/// The room free on the disk `path` is on; none where the system does
/// not say.
#[cfg(unix)]
fn free_room(path: &Path) -> Option<u64> {
    let disk = rustix::fs::statvfs(path.parent()?).ok()?;
    Some(disk.f_bavail.saturating_mul(disk.f_frsize))
}

/// The room free on the disk `path` is on, by the deepest mount that
/// holds it; none where the system does not say.
#[cfg(not(unix))]
fn free_room(path: &Path) -> Option<u64> {
    let folder = dunce::canonicalize(path.parent()?).ok()?;
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    (disks.iter())
        .filter(|disk| folder.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(|disk| disk.available_space())
}

/// Each ledger this engine knows, with how many of its steps the store
/// has seen and how many the engine knows; none for a store that never
/// took a step. A ledger the store never saw is a module new here, which
/// an older build does not read, and needs no way back.
fn seen<'a>(
    sql: &Connection,
    ledgers: impl Iterator<Item = (&'a str, usize)>,
) -> Result<Vec<(&'a str, usize, usize)>, Error> {
    let ledger_kept: bool = sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'kernel_migrations')",
        [],
        |row| row.get(0),
    )?;
    if !ledger_kept {
        return Ok(Vec::new());
    }
    (ledgers.map(|(ledger, known)| Ok((ledger, steps(sql, ledger)?, known)))).collect()
}

/// Whether the copy at `copy` is the store as it is but for the steps it
/// takes now: it has seen as many steps of every ledger as the store has,
/// so the store took none since (a step that failed is tried again at
/// each start), and an engine started again keeps the way back it had.
fn taken(copy: &Path, seen: &[(&str, usize, usize)]) -> bool {
    let Ok(sql) = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return false;
    };
    (seen.iter()).all(|(ledger, done, _)| steps(&sql, ledger).is_ok_and(|was| was == *done))
}

/// Where the copy of the store at `path` is kept.
pub(super) fn beside(path: &Path) -> PathBuf {
    named(path, BEFORE)
}

/// `path` with `suffix` after its name, as the copy's half-written one.
pub(super) fn named(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}
