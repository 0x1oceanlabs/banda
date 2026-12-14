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
    along_by(sql, beat, steps)
}

/// [`along`], each beat by `beating`.
fn along_by<T>(
    sql: &mut Connection,
    beating: fn(),
    steps: impl FnOnce(&mut Connection) -> T,
) -> Result<T, crate::Error> {
    sql.progress_handler(
        EVERY,
        Some(move || {
            beating();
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// #3528: one long statement beats while it runs, and a statement
    /// after the steps does not. Its own count, as another test's store
    /// may beat meanwhile.
    #[test]
    fn a_long_statement_beats_inside_it_and_none_after() {
        static BEATS: AtomicUsize = AtomicUsize::new(0);
        fn counted() {
            BEATS.fetch_add(1, Ordering::Relaxed);
        }
        let sql = &mut Connection::open_in_memory().unwrap();
        let long = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n \
                    WHERE i < 300000) SELECT COUNT(*) FROM n";
        let count =
            |sql: &Connection| -> i64 { sql.query_row(long, [], |row| row.get(0)).unwrap() };
        assert_eq!(along_by(sql, counted, |sql| count(sql)).unwrap(), 300_000);
        let inside = BEATS.load(Ordering::Relaxed);
        assert!(inside > 1, "{inside} beats inside one statement");
        count(sql);
        assert_eq!(BEATS.load(Ordering::Relaxed), inside, "none after");
    }
}
