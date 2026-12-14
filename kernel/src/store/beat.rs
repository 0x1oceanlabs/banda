//! The store's beat: when this process last stepped or copied a store, a
//! beat that moves inside a step that runs long too (#3373).

use rusqlite::Connection;
use std::sync::atomic::{AtomicI64, Ordering};

/// When this process last stepped or copied a store, in milliseconds
/// since the epoch; 0 before it did.
static STEPPED: AtomicI64 = AtomicI64::new(0);

/// How many of SQLite's steps of work go between two beats of a step
/// that runs long, as one that rewrites a table: some thousands a
/// millisecond.
const EVERY: std::ffi::c_int = 100_000;

/// A store is stepped or copied now.
pub(super) fn beat() {
    STEPPED.store(crate::now_ms(), Ordering::Relaxed);
}

/// Runs `steps` on `sql` beating every [`EVERY`] of SQLite's steps of
/// work, inside one long statement too.
pub(super) fn along<T>(
    sql: &mut Connection,
    steps: impl FnOnce(&mut Connection) -> T,
) -> Result<T, crate::Error> {
    sql.progress_handler(
        EVERY,
        Some(|| {
            beat();
            false
        }),
    )?;
    let stepped = steps(sql);
    sql.progress_handler(0, None::<fn() -> bool>)?;
    Ok(stepped)
}

/// When this process last stepped a store, or copied one before its steps,
/// if it did: inside one long step too.
pub fn stepped_at() -> Option<i64> {
    let at = STEPPED.load(Ordering::Relaxed);
    (at > 0).then_some(at)
}
