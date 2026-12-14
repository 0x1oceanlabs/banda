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

/// Has `sql` beat while a statement runs on it, or no longer.
pub(super) fn along(sql: &mut Connection, on: bool) -> Result<(), crate::Error> {
    let beating = on.then_some(|| {
        beat();
        false
    });
    Ok(sql.progress_handler(if on { EVERY } else { 0 }, beating)?)
}

/// When this process last stepped a store, or copied one before its steps,
/// if it did. The engine shows it as it opens, so an update's guard tells
/// a copy still stepping a large store from one that hangs.
pub fn stepped_at() -> Option<i64> {
    let at = STEPPED.load(Ordering::Relaxed);
    (at > 0).then_some(at)
}
