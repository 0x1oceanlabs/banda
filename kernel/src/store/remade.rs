//! A restored file's store, made anew (ADR 0184, decision 6): its rows, in
//! tables of this engine's own making. A Project's file does not prove who
//! made it, and SQLite runs what its schema says as whoever writes there: a
//! trigger, a key that cascades, a constraint that drops a row and says
//! nothing, an index that hides one. None of it comes along to the kernel's
//! tables or a module's that runs here. Those of a module not here have only
//! the file's words for them: they come with these, apart from the rest.

use super::{KERNEL, KERNEL_MIGRATIONS, migrate_in, seen};
use crate::Error;
use crate::tables::{Authorizer, Tables, owned_by, prefixed};
use rusqlite::{Connection, ErrorCode};

/// Puts the rows of `file`, a store no Project has open, in the tables the
/// steps of the kernel and of `modules` make, as many as its ledger says it
/// has seen, and that in its place. Each row keeps its rowid, which modules
/// order by, and the ledger the times it has. The tables of a module not here
/// come as the file has them, held to none of those here. A store written by
/// a newer engine, or that holds what those tables have no place for, is
/// refused, so nothing is lost unsaid. Whole in memory till then, as a file
/// is while it is made.
pub(crate) fn remade(file: &mut Connection, modules: &[Tables]) -> Result<(), Error> {
    anew(file, modules).map_err(|error| match error {
        Error::Database(why) if !machines(&why) => {
            tracing::warn!(%why, "a Project's file whose store Banda's tables do not take");
            crate::backup::not_one(()).into()
        }
        _ => error,
    })
}

/// Whether `why` is this machine's, and says nothing of the file.
fn machines(why: &rusqlite::Error) -> bool {
    use ErrorCode::{CannotOpen, DiskFull, OutOfMemory, SystemIoFailure};
    let machines = [DiskFull, OutOfMemory, SystemIoFailure, CannotOpen];
    (why.sqlite_error_code()).is_some_and(|code| machines.contains(&code))
}

fn anew(file: &mut Connection, modules: &[Tables]) -> Result<(), Error> {
    named_as_ours(file)?;
    let mut made = Connection::open_in_memory()?;
    let authorizer = Authorizer::install(&mut made, modules)?;
    let done = seen(file, KERNEL, KERNEL_MIGRATIONS.len(), false)?;
    migrate_in(&mut made, KERNEL, &KERNEL_MIGRATIONS[..done], None).map_err(|off| off.why)?;
    for tables in modules {
        let done = seen(file, tables.kept(), tables.migrations.len(), true)?;
        let steps = &tables.migrations[..done];
        let of = Some((&*authorizer, tables));
        migrate_in(&mut made, tables.kept(), steps, of).map_err(|off| off.why)?;
    }
    made.execute_batch("PRAGMA foreign_keys = OFF; PRAGMA trusted_schema = OFF;")?;
    let none = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
    let from = file.path().ok_or_else(none)?;
    made.execute("ATTACH ?1 AS file", [from])?;
    let tx = made.transaction()?;
    let own = named(&tx, "main")?;
    // A key's parent SQLite knows whatever its case.
    let ours = |name: &str| {
        let name = name.to_ascii_lowercase();
        owned_by(KERNEL, &[], &name) || modules.iter().any(|tables| tables.owns(&name))
    };
    for (name, sql) in named(&tx, "file")? {
        if own.iter().any(|(own, _)| *own == name) {
            continue;
        }
        if ours(&name) {
            return Err(no_place(&name));
        }
        theirs(&tx, &name, &sql, ours)?;
    }
    for (name, _) in named(&tx, "main")? {
        rows(&tx, &name)?;
    }
    // Where each table counts on from, rows gone since too.
    tx.execute_batch(
        "UPDATE sqlite_sequence SET seq = MAX(seq, COALESCE(
             (SELECT MAX(had.seq) FROM file.sqlite_sequence had
              WHERE had.name = sqlite_sequence.name), 0));
         INSERT INTO sqlite_sequence (name, seq)
             SELECT name, MAX(seq) FROM file.sqlite_sequence
             WHERE name IN (SELECT name FROM main.sqlite_master WHERE type = 'table')
               AND name NOT IN (SELECT name FROM main.sqlite_sequence)
             GROUP BY name;",
    )?;
    tx.commit()?;
    made.execute_batch("DETACH file")?;
    rusqlite::backup::Backup::new(&made, file)?.run_to_completion(
        i32::MAX,
        std::time::Duration::ZERO,
        None,
    )?;
    Ok(())
}

/// Refuses a file with a view, which no step makes and which would run as it
/// is read, or a name no module's table may have: SQLite would take one for
/// what it reads as a table itself (`pragma_table_list`, `json_each`), by
/// which the rest here is read. So this reads the schema's own rows alone,
/// each of which SQLite holds to its words as it opens the file.
fn named_as_ours(file: &Connection) -> Result<(), Error> {
    let mut all = file.prepare("SELECT lower(type), name FROM main.sqlite_master")?;
    let all = all.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    for one in all {
        let (kind, name): (String, String) = one?;
        // None of its triggers comes along.
        if kind == "view" || (kind != "trigger" && !prefixed(&name)) {
            return Err(no_place(&name));
        }
    }
    Ok(())
}

/// Refuses a file for `what` it holds, which no table here has a place for.
fn no_place(what: &str) -> Error {
    tracing::warn!(
        what,
        "a Project's file holds what Banda's tables have no place for"
    );
    crate::backup::not_one(()).into()
}

/// Each table of `schema`, by its name and what makes it: a full-text index
/// as one, without the tables SQLite keeps it in, nor SQLite's own.
fn named(sql: &Connection, schema: &str) -> Result<Vec<(String, String)>, Error> {
    let mut tables = sql.prepare(&format!(
        "SELECT m.name, m.sql FROM {schema}.sqlite_master m
         JOIN pragma_table_list l ON l.name = m.name AND l.schema = ?1
         WHERE m.sql IS NOT NULL AND l.type IN ('table', 'virtual') AND m.name NOT LIKE 'sqlite\\_%' ESCAPE '\\'
         ORDER BY m.name"
    ))?;
    let tables = tables.query_map([schema], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(tables.collect::<rusqlite::Result<_>>()?)
}

/// Makes the table `name` of a module not here as the file's own `sql` does,
/// with its indexes. SQLite keeps each by these words, whatever its row says
/// it is. A key of it may point at none of `ours`, whose rows it would hold,
/// nor an index have a name one of theirs may need.
fn theirs(
    made: &Connection,
    name: &str,
    sql: &str,
    ours: impl Fn(&str) -> bool,
) -> Result<(), Error> {
    let make = |sql: &str, kinds: [&str; 2]| match kinds.iter().any(|kind| sql.starts_with(kind)) {
        true => Ok(made.execute(sql, [])?),
        false => Err(no_place(sql)),
    };
    make(sql, ["CREATE TABLE ", "CREATE VIRTUAL TABLE "])?;
    let mut keys = made.prepare("SELECT \"table\" FROM pragma_foreign_key_list(?1, 'main')")?;
    for parent in keys.query_map([name], |row| row.get::<_, String>(0))? {
        if ours(&parent?) {
            return Err(no_place(name));
        }
    }
    let mut indexes = made.prepare(
        "SELECT name, sql FROM file.sqlite_master
         WHERE type = 'index' AND tbl_name = ?1 AND sql IS NOT NULL",
    )?;
    let indexes = indexes.query_map([name], |row| Ok((row.get(0)?, row.get(1)?)))?;
    for index in indexes {
        let (index, sql): (String, String) = index?;
        if ours(&index) {
            return Err(no_place(&index));
        }
        make(&sql, ["CREATE INDEX ", "CREATE UNIQUE INDEX "])?;
    }
    Ok(())
}

/// Takes the rows of the file's table `name` in place of those its steps
/// wrote, its rowid too where no column is it. A column the file has and
/// they do not, or one it reckons and they do not, is refused. A full-text
/// index that does not keep every column's text cannot be read back: it comes
/// as the tables SQLite keeps it in.
fn rows(made: &Connection, name: &str) -> Result<(), Error> {
    let quoted = |name: &str| format!("\"{}\"", name.replace('"', "\"\""));
    let odd = "SELECT COUNT(*) FROM pragma_table_xinfo(?1, 'file')
         WHERE hidden != 1 AND (name, hidden) NOT IN
             (SELECT name, hidden FROM pragma_table_xinfo(?1, 'main'))";
    if made.query_row(odd, [name], |row| row.get::<_, i64>(0))? != 0 {
        return Err(no_place(name));
    }
    // A key that is the rowid itself has no index of its own.
    let (indexed, textless, by_rowid): (bool, bool, bool) = made.query_row(
        "SELECT type = 'virtual', type = 'virtual'
                 AND (SELECT COUNT(*) FROM pragma_table_xinfo(?1 || '_content', 'main'))
                     <= (SELECT COUNT(*) FROM pragma_table_xinfo(?1, 'main') WHERE hidden = 0),
             NOT wr AND (NOT EXISTS (SELECT 1 FROM pragma_table_xinfo(?1, 'main') WHERE pk > 0)
                 OR EXISTS (SELECT 1 FROM pragma_index_list(?1, 'main') WHERE origin = 'pk'))
         FROM pragma_table_list WHERE name = ?1 AND schema = 'main'",
        [name],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    if textless {
        let mut kept = made.prepare(
            "SELECT name FROM main.sqlite_master
             WHERE name IN (?1 || '_data', ?1 || '_idx', ?1 || '_docsize', ?1 || '_config',
                 ?1 || '_content')",
        )?;
        let kept = kept.query_map([name], |row| row.get::<_, String>(0))?;
        let kept = kept.collect::<rusqlite::Result<Vec<_>>>()?;
        if kept.is_empty() {
            return Err(no_place(name));
        }
        return kept.iter().try_for_each(|kept| rows(made, kept));
    }
    let mut had =
        made.prepare("SELECT name FROM pragma_table_xinfo(?1, 'file') WHERE hidden = 0")?;
    let had = had.query_map([name], |row| row.get::<_, String>(0))?;
    let mut columns: Vec<String> = had
        .map(|column| column.map(|column| quoted(&column)))
        .collect::<rusqlite::Result<_>>()?;
    if by_rowid {
        columns.push("rowid".to_owned());
    }
    let (table, columns) = (quoted(name), columns.join(", "));
    made.execute(&format!("DELETE FROM main.{table}"), [])?;
    let take = format!(
        "INSERT INTO main.{table} ({columns}) SELECT {columns} FROM file.{table}{}",
        if by_rowid { " ORDER BY rowid" } else { "" }
    );
    made.execute(&take, [])?;
    match indexed {
        // How it is searched and kept, which it has beside its text.
        true => rows(made, &format!("{name}_config")),
        false => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::migrate;
    use std::path::Path;

    fn remade(path: &Path, modules: &[Tables]) -> Result<(), Error> {
        super::remade(&mut Connection::open(path).unwrap(), modules)
    }

    const STEPS: &[&str] = &[
        "CREATE TABLE notes_items (id TEXT PRIMARY KEY, text TEXT NOT NULL);
         CREATE INDEX notes_items_by_text ON notes_items (text, id);
         CREATE TABLE notes_counts (n INTEGER PRIMARY KEY AUTOINCREMENT, of TEXT);
         CREATE TABLE notes_marks (item TEXT, by TEXT, PRIMARY KEY (item, by)) WITHOUT ROWID;
         CREATE VIRTUAL TABLE notes_search USING fts5(text);
         CREATE TABLE notes_below (at INTEGER);
         INSERT INTO notes_below VALUES (7);",
        "ALTER TABLE notes_items ADD COLUMN by TEXT",
    ];

    fn notes(migrations: &'static [&'static str]) -> [Tables; 1] {
        [Tables {
            module: "notes",
            legacy: &[],
            was: &[],
            migrations,
        }]
    }

    /// A store with `rows` as the notes module's first `steps` leave it.
    fn store(steps: usize, rows: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("project.sqlite3");
        let mut sql = Connection::open(&path).unwrap();
        migrate(&mut sql, KERNEL, KERNEL_MIGRATIONS).unwrap();
        migrate(&mut sql, "notes", &STEPS[..steps]).unwrap();
        sql.execute_batch(rows).unwrap();
        (folder, path)
    }

    fn all<T: rusqlite::types::FromSql>(path: &Path, query: &str) -> Vec<T> {
        let sql = Connection::open(path).unwrap();
        let mut read = sql.prepare(query).unwrap();
        let rows = read.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }

    const EVENT: &str = "INSERT INTO kernel_events
        (id, module, kind, version, author_kind, author_id, at, payload)
        VALUES ('e', 'notes', 'k', 1, 'person', 'p', 0, '{}');";

    /// What a store Banda made holds comes whole: each row by its rowid, where
    /// its tables count on from, how far its steps were, and the tables of a
    /// module that is not here.
    #[test]
    fn a_store_banda_made_comes_whole() {
        let rows = format!(
            "{EVENT}
             INSERT INTO notes_items (rowid, id, text) VALUES (9, 'b', 'two'), (4, 'a', 'one');
             INSERT INTO notes_counts (of) VALUES ('x'), ('y');
             DELETE FROM notes_counts WHERE of = 'y';
             INSERT INTO notes_marks VALUES ('a', 'p');
             INSERT INTO notes_search (rowid, text) VALUES (4, 'one more');
             UPDATE notes_below SET at = 3;
             CREATE TABLE gone_items (a TEXT, loud TEXT AS (upper(a)));
             CREATE INDEX gone_items_by_a ON gone_items (a);
             INSERT INTO gone_items VALUES ('kept');
             CREATE TABLE gone_down (n INTEGER PRIMARY KEY DESC);
             INSERT INTO gone_down (rowid, n) VALUES (9, 1), (4, 2);
             CREATE VIRTUAL TABLE gone_ranked USING fts5(a);
             INSERT INTO gone_ranked (gone_ranked, rank) VALUES ('rank', 'bm25(2.0)');
             CREATE VIRTUAL TABLE gone_bare USING fts5(a, content='');
             INSERT INTO gone_bare (rowid, a) VALUES (6, 'was kept');
             CREATE VIRTUAL TABLE gone_half
                 USING fts5(a, b UNINDEXED, content='', contentless_unindexed=1);
             INSERT INTO gone_half (rowid, a, b) VALUES (8, 'was kept', 'beside');
             CREATE VIRTUAL TABLE gone_beside USING fts5(a, content='gone_items');
             INSERT INTO gone_beside (rowid, a) VALUES (1, 'kept');
             INSERT INTO kernel_migrations VALUES ('gone', 1, 5);"
        );
        let (_folder, path) = store(1, &rows);
        let at = "SELECT at FROM kernel_migrations ORDER BY ledger, step";
        let times = all::<i64>(&path, at);
        remade(&path, &notes(STEPS)).unwrap();

        let items = "SELECT rowid || id || text FROM notes_items ORDER BY rowid";
        assert_eq!(all::<String>(&path, items), ["4aone", "9btwo"]);
        let found = "SELECT rowid FROM notes_search WHERE notes_search MATCH 'more'";
        assert_eq!(all::<i64>(&path, found), [4]);
        assert_eq!(all::<i64>(&path, "SELECT at FROM notes_below"), [3]);
        assert_eq!(all::<String>(&path, "SELECT by FROM notes_marks"), ["p"]);
        assert_eq!(all::<i64>(&path, "SELECT seq FROM kernel_events"), [1]);
        assert_eq!(
            all::<String>(&path, "SELECT a || loud FROM gone_items"),
            ["keptKEPT"]
        );
        let down = "SELECT rowid * 10 + n FROM gone_down ORDER BY rowid";
        assert_eq!(all::<i64>(&path, down), [42, 91]);
        let ranked = "SELECT v FROM gone_ranked_config WHERE k = 'rank'";
        assert_eq!(all::<String>(&path, ranked), ["bm25(2.0)"]);
        for (index, at) in [("gone_bare", 6), ("gone_half", 8), ("gone_beside", 1)] {
            let found = format!("SELECT rowid FROM {index} WHERE {index} MATCH 'kept'");
            assert_eq!(all::<i64>(&path, &found), [at], "{index}");
        }
        assert_eq!(all::<i64>(&path, at), times);
        // Its next number is past the one that went, and its next step comes.
        let mut sql = Connection::open(&path).unwrap();
        sql.execute("INSERT INTO notes_counts (of) VALUES ('z')", [])
            .unwrap();
        assert_eq!(sql.last_insert_rowid(), 3);
        migrate(&mut sql, "notes", STEPS).unwrap();
        let log = sql.execute("DELETE FROM kernel_events", []);
        assert!(log.is_err(), "the log is never rewritten");
    }

    /// Nothing a file's own schema says comes along, whatever its rows say.
    #[test]
    fn nothing_a_file_s_own_schema_says_runs() {
        let forged = "
            INSERT INTO notes_items VALUES ('a', 'one'), ('b', 'two');
            CREATE TRIGGER notes_takes AFTER INSERT ON notes_items
                BEGIN DELETE FROM notes_items; END;
            DROP INDEX notes_items_by_text;
            CREATE INDEX notes_items_by_text ON notes_items (text, id) WHERE id = 'a';
            DROP TABLE notes_marks;
            CREATE TABLE notes_marks (item TEXT, by TEXT CHECK (by != 'lost'),
                UNIQUE (item) ON CONFLICT IGNORE);
            PRAGMA writable_schema = ON;
            UPDATE sqlite_master SET type = 'TRIGGER' WHERE name = 'notes_takes';
            UPDATE sqlite_master SET sql = replace(sql, ' WHERE id = ''a''', '')
                WHERE name = 'notes_items_by_text';";
        let (_folder, path) = store(1, forged);
        remade(&path, &notes(STEPS)).unwrap();
        let sql = Connection::open(&path).unwrap();
        sql.execute_batch(
            "INSERT INTO notes_items VALUES ('c', 'three');
             INSERT OR IGNORE INTO notes_marks VALUES ('a', 'p'), ('a', 'lost');",
        )
        .unwrap();
        drop(sql);
        let items = "SELECT id FROM notes_items ORDER BY text, id";
        assert_eq!(all::<String>(&path, items), ["a", "c", "b"]);
        assert_eq!(all::<i64>(&path, "SELECT COUNT(*) FROM notes_marks"), [2]);
        let runs = "SELECT name FROM sqlite_master WHERE sql LIKE 'CREATE VIEW%'
            OR sql LIKE 'CREATE TRIGGER%' ORDER BY name";
        let kernels = [
            "kernel_events_are_not_changed",
            "kernel_events_are_not_deleted",
        ];
        assert_eq!(all::<String>(&path, runs), kernels);
    }

    /// A store a newer engine wrote is not taken, nor rows Banda's tables
    /// refuse, and the file is left as it was.
    #[test]
    fn a_store_of_a_newer_engine_or_with_rows_no_table_takes_is_refused() {
        let (_folder, path) = store(2, "");
        let newer = remade(&path, &notes(&STEPS[..1])).unwrap_err();
        assert!(newer.to_string().contains("newer notes"), "{newer}");
        let twice = "DROP TABLE notes_items;
            CREATE TABLE notes_items (id TEXT, text TEXT);
            INSERT INTO notes_items VALUES ('a', 'one'), ('a', 'two');";
        let (_folder, path) = store(1, twice);
        let refused = remade(&path, &notes(STEPS)).unwrap_err();
        assert!(matches!(refused, Error::Refused(_)), "{refused}");
        assert_eq!(
            all::<String>(&path, "SELECT text FROM notes_items").len(),
            2
        );
    }

    /// What no table here has a place for is refused, never left out unsaid,
    /// and so is what would run as it is read, or hold the rows of another's.
    #[test]
    fn a_store_with_what_has_no_place_here_is_refused() {
        for forged in [
            "CREATE TABLE notes_more (a TEXT)",
            "CREATE TABLE NOTES_more (a TEXT)",
            "CREATE TABLE kernel_more (a TEXT)",
            "ALTER TABLE notes_items ADD COLUMN phone TEXT",
            "ALTER TABLE notes_items ADD COLUMN loud TEXT AS (upper(text))",
            "CREATE VIEW gone_all AS SELECT 1",
            "DROP TABLE kernel_migrations;
             CREATE VIEW kernel_migrations AS
                 WITH RECURSIVE n(step) AS (SELECT 1 UNION ALL SELECT step + 1 FROM n)
                 SELECT 'kernel' AS ledger, step, 0 AS at FROM n",
            // What the checks themselves would read in place of SQLite's own.
            "CREATE TABLE pragma_table_list (schema, name, type, ncol, wr, strict)",
            "CREATE TABLE json_each (a TEXT)",
            "CREATE VIRTUAL TABLE notes USING fts5(text)",
            "CREATE TABLE gone_x (a TEXT); CREATE INDEX notes_next ON gone_x (a)",
            "CREATE VIRTUAL TABLE gone_x USING rtree(id, low, high)",
            "CREATE TABLE gone_x (a TEXT REFERENCES notes_items (id) ON DELETE RESTRICT)",
            "CREATE TABLE gone_x (a TEXT REFERENCES KERNEL_outbox (id))",
        ] {
            let (_folder, path) = store(1, forged);
            let refused = remade(&path, &notes(STEPS)).unwrap_err();
            assert!(matches!(refused, Error::Refused(_)), "{forged}: {refused}");
        }
        // One of its own is as good as a module's here.
        let own = "CREATE TABLE gone_x (a TEXT PRIMARY KEY, b TEXT REFERENCES gone_x (a))";
        let (_folder, path) = store(1, own);
        remade(&path, &notes(STEPS)).unwrap();
    }
}
