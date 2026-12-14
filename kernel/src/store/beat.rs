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

#[cfg(test)]
mod tests {
    use super::*;

    /// One long statement beats while it runs: SQLite calls back at
    /// [`EVERY`] inside it, which a count of its calls shows, as another
    /// test's store may beat meanwhile.
    #[test]
    fn a_long_statement_beats_while_it_runs() {
        let sql = &mut Connection::open_in_memory().unwrap();
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = calls.clone();
        let counting = move || {
            counted.fetch_add(1, Ordering::Relaxed);
            false
        };
        sql.progress_handler(EVERY, Some(counting)).unwrap();
        let long = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n \
                    WHERE i < 300000) SELECT COUNT(*) FROM n";
        let count =
            |sql: &Connection| -> i64 { sql.query_row(long, [], |row| row.get(0)).unwrap() };
        assert_eq!(count(sql), 300_000);
        assert!(calls.load(Ordering::Relaxed) > 0, "no call inside it");
        let before = crate::now_ms();
        along(sql, true).unwrap();
        count(sql);
        along(sql, false).unwrap();
        assert!(stepped_at().unwrap() >= before);
    }
}
