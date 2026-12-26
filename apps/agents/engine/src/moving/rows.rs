//! A Task whole, as the module's tables hold it, for its move to another
//! Project or machine (ADR 0098, decision 14; ADR 0116): its rows, read,
//! carried and written again, and its images' rows apart. The context
//! `moving`'s own (P5-2, #3118); which tables hold a Task is the store's
//! [`THREAD_TABLES`], which deleting reads too.

mod others;
mod unsaid;

use crate::model::{Body, Image, ItemId, ThreadId};
use crate::store::{self, THREAD_TABLES, json};
use banda_kernel::{Error, Participant, ProjectId};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A Thread whole, as the module's tables hold it: each table's rows of
/// it, in the order they were written, with the columns' names. Every
/// Project's store has the same columns, as each ran the same migrations,
/// so a Thread moves to another Project as these rows (ADR 0098,
/// decision 14).
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadRows(Vec<TableRows>);

#[derive(Clone, Debug)]
struct TableRows {
    table: &'static str,
    columns: Vec<String>,
    rows: Vec<Vec<rusqlite::types::Value>>,
}

impl PartialEq for TableRows {
    /// A table with no rows holds the same whatever its columns are, as one
    /// that joined the others since the rows were kept.
    fn eq(&self, other: &Self) -> bool {
        self.table == other.table
            && self.rows == other.rows
            && (self.rows.is_empty() || self.columns == other.columns)
    }
}

/// The table of each Person's marks of a Thread.
const VIEWS: &str = "agents_views";

impl TableRows {
    /// Where its column `name` is.
    fn at(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|named| named == name)
    }

    /// Every row must name this value in the given column.
    fn only(&self, column: &str, value: &rusqlite::types::Value) -> bool {
        self.only_in(column, std::slice::from_ref(value))
    }

    fn only_in(&self, column: &str, values: &[rusqlite::types::Value]) -> bool {
        self.at(column)
            .is_some_and(|at| self.rows.iter().all(|row| values.contains(&row[at])))
    }
}

/// A Thread's rows as another machine's engine reads them (ADR 0116,
/// decision 4): each table by its name, its columns, and each value by
/// its kind, a blob in base64.
#[derive(Serialize, Deserialize)]
struct CarriedTable {
    table: String,
    columns: Vec<String>,
    rows: Vec<Vec<CarriedValue>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CarriedValue {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(String),
}

impl Serialize for ThreadRows {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        use base64::Engine as _;
        use rusqlite::types::Value;
        let carried = |value: &Value| match value {
            Value::Null => CarriedValue::Null,
            Value::Integer(n) => CarriedValue::Integer(*n),
            Value::Real(n) => CarriedValue::Real(*n),
            Value::Text(text) => CarriedValue::Text(text.clone()),
            Value::Blob(bytes) => {
                CarriedValue::Blob(base64::engine::general_purpose::STANDARD.encode(bytes))
            }
        };
        let tables: Vec<CarriedTable> = (self.0.iter())
            .map(|table| CarriedTable {
                table: table.table.to_owned(),
                columns: table.columns.clone(),
                rows: (table.rows.iter())
                    .map(|row| row.iter().map(carried).collect())
                    .collect(),
            })
            .collect();
        tables.serialize(to)
    }
}

impl<'de> Deserialize<'de> for ThreadRows {
    /// Only the tables a Thread has here, in their order: rows of any
    /// other shape are no Thread this engine keeps. Those kept before a
    /// table joined them, last, have no rows in it ([`super::came`]).
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        use base64::Engine as _;
        use rusqlite::types::Value;
        use serde::de::Error as _;
        let carried = Vec::<CarriedTable>::deserialize(from)?;
        if carried.len() > THREAD_TABLES.len() {
            return Err(D::Error::custom("not a Task's tables"));
        }
        let mut tables = Vec::with_capacity(THREAD_TABLES.len());
        for (carried, (table, _)) in carried.into_iter().zip(THREAD_TABLES) {
            if carried.table != table {
                return Err(D::Error::custom("not a Task's tables"));
            }
            let width = carried.columns.len();
            let mut rows = Vec::with_capacity(carried.rows.len());
            for row in carried.rows {
                if row.len() != width {
                    return Err(D::Error::custom("a row of another width"));
                }
                let row = row.into_iter().map(|value| {
                    Ok(match value {
                        CarriedValue::Null => Value::Null,
                        CarriedValue::Integer(n) => Value::Integer(n),
                        CarriedValue::Real(n) => Value::Real(n),
                        CarriedValue::Text(text) => Value::Text(text),
                        CarriedValue::Blob(text) => Value::Blob(
                            (base64::engine::general_purpose::STANDARD.decode(text))
                                .map_err(D::Error::custom)?,
                        ),
                    })
                });
                rows.push(row.collect::<Result<Vec<_>, D::Error>>()?);
            }
            tables.push(TableRows {
                table,
                columns: carried.columns,
                rows,
            });
        }
        for (table, _) in &THREAD_TABLES[tables.len()..] {
            tables.push(TableRows {
                table,
                columns: Vec::new(),
                rows: Vec::new(),
            });
        }
        Ok(ThreadRows(tables))
    }
}

/// What gives the copy of a move back ([`super::came`]): the Project it is of, and its rows as they were
/// written, to tell whether it went on since.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum Came {
    /// Exactly as written, including the notice and any message which
    /// the Person might edit before the move is given back.
    Together {
        from: ProjectId,
        /// The machine that Project is on, where it is not this one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        machine: Option<String>,
        members: Vec<(ThreadId, ThreadRows)>,
    },
    /// A landing from before version 4, kept for up to one day.
    Earlier {
        from: ProjectId,
        rows: ThreadRows,
        #[serde(default)]
        words: bool,
    },
}

/// `table` as it is compared where its Person's `words` for a move
/// landed: without what they touched ([`TOUCHED`]).
fn untouched(table: &TableRows, words: bool) -> std::borrow::Cow<'_, TableRows> {
    use std::borrow::Cow;
    let touched: Vec<usize> = (TOUCHED.iter())
        .filter_map(|column| table.at(column))
        .collect();
    if !words || touched.is_empty() {
        return Cow::Borrowed(table);
    }
    let mut table = table.clone();
    for row in &mut table.rows {
        for &at in &touched {
            row[at] = rusqlite::types::Value::Null;
        }
    }
    Cow::Owned(table)
}

/// The tables of what a Thread says as it arrives: its notice, an item
/// and its Agent's note.
const SAID: [&str; 2] = ["agents_items", "agents_notices"];

/// The tables of its Person's words for a move, which land with it: the
/// message, and its turn that waits (#4779).
const WORDS: [&str; 2] = ["agents_items", "agents_turns"];

/// What a message touches of its Thread as it comes (`writer::touched`):
/// when it changed, and its archive, everyone's and each Person's.
const TOUCHED: [&str; 3] = ["updated_at", "archived", "hidden"];

impl ThreadRows {
    /// The tables a Thread's rows are in here and each one's columns, in
    /// their order: two engines that say the same keep a Thread the same
    /// way, so one's rows go into the other's store (ADR 0116, decision
    /// 3).
    pub fn shape(sql: &Connection) -> Result<Vec<(String, Vec<String>)>, Error> {
        let mut shape = Vec::with_capacity(THREAD_TABLES.len());
        for (table, _) in THREAD_TABLES {
            let statement = sql.prepare(&format!("SELECT * FROM {table} LIMIT 0"))?;
            let columns = statement.column_names().map(str::to_owned).collect();
            shape.push((table.to_owned(), columns));
        }
        Ok(shape)
    }

    /// `thread`'s rows, or none for a Thread there is not.
    pub fn read(sql: &Connection, thread: ThreadId) -> Result<Option<ThreadRows>, Error> {
        let mut tables = Vec::with_capacity(THREAD_TABLES.len());
        for (table, whose) in THREAD_TABLES {
            let mut statement = sql.prepare(&format!(
                "SELECT * FROM {table} WHERE {whose} ORDER BY rowid"
            ))?;
            let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();
            let width = columns.len();
            let rows = statement.query_map(params![thread], |row| {
                (0..width).map(|at| row.get(at)).collect()
            })?;
            let rows = rows.collect::<rusqlite::Result<Vec<Vec<_>>>>()?;
            tables.push(TableRows {
                table,
                columns,
                rows,
            });
        }
        let found = tables.first().is_some_and(|own| !own.rows.is_empty());
        // Where it stands, and what a Person may do in it, is said again
        // where it comes (ADR 0169, ADR 0170): what was said of it here is
        // no row of its own to carry.
        Ok(found.then(|| {
            ThreadRows(tables)
                .with_own_or_none("stands", None)
                .with_own_or_none("said", None)
        }))
    }

    /// The artefact names the Task and its side chats. Check those names
    /// against the rows themselves before inserting them. The tables have
    /// already been checked when reading the rows.
    pub fn belongs_to(
        &self,
        id: ThreadId,
        parent: Option<ThreadId>,
        shape: &[(String, Vec<String>)],
    ) -> bool {
        use rusqlite::types::Value;
        let id = Value::Text(id.to_string());
        let parent = parent.map_or(Value::Null, |id| Value::Text(id.to_string()));
        let waits = crate::waits::TRAVEL.map(|w| Value::Text(w.to_owned()));
        let agent = Value::Text(self.own("agent").unwrap_or_default().to_owned());
        self.0.len() == shape.len()
            && self.0.iter().zip(shape).all(|(table, (name, columns))| {
                if table.table != name || &table.columns != columns {
                    return false;
                }
                if table.table == "agents_threads" {
                    let [own] = table.rows.as_slice() else {
                        return false;
                    };
                    return table.at("id").is_some_and(|at| own[at] == id)
                        && table.at("side_of").is_some_and(|at| own[at] == parent);
                }
                // Mirror THREAD_TABLES. A turn alone identifies each
                // asker, and of the tab's waits only its times and an Arc's
                // Tasks travel with it.
                if table.table == "agents_askers" {
                    return self.owns_askers(table);
                }
                // Its session has the pass of the Agent a turn names.
                table.only("thread", &id)
                    && (table.table != "agents_turns" || table.only("agent", &agent))
                    && (table.table != "agents_waits" || table.only_in("source", &waits))
            })
    }

    /// An asker may only name a turn in this very tab.
    fn owns_askers(&self, askers: &TableRows) -> bool {
        use rusqlite::types::Value;
        if askers.rows.is_empty() {
            return true;
        }
        let Some(turns) = self.0.iter().find(|table| table.table == "agents_turns") else {
            return false;
        };
        let (Some(id), Some(at)) = (turns.at("id"), askers.at("turn")) else {
            return false;
        };
        let mut asked = std::collections::HashSet::new();
        for row in &askers.rows {
            let Value::Text(turn) = &row[at] else {
                return false;
            };
            asked.insert(turn);
        }
        for row in &turns.rows {
            if let Value::Text(turn) = &row[id] {
                asked.remove(turn);
            }
        }
        asked.is_empty()
    }

    /// Writes the rows in another Project's store, in the order they were
    /// written, so each list reads as it did.
    pub fn insert(&self, sql: &Connection) -> Result<(), Error> {
        for TableRows {
            table,
            columns,
            rows,
        } in &self.0
        {
            let marks = vec!["?"; columns.len()].join(", ");
            let mut statement = sql.prepare(&format!(
                "INSERT INTO {table} ({}) VALUES ({marks})",
                columns.join(", ")
            ))?;
            for row in rows {
                statement.execute(rusqlite::params_from_iter(row))?;
            }
        }
        Ok(())
    }

    /// Whether these rows, a Thread's in the Project it moved to, are
    /// `came`, the rows it moved with, and the one notice that says it
    /// came, kept for its Agent; and, where its Person's `words` for the
    /// move landed with it (#4779), the message they are and its turn,
    /// which touched the Thread as a message does: nothing of it went on
    /// there since, but for a Person who looked at it.
    pub fn came_with(&self, came: &ThreadRows, words: bool) -> bool {
        let unseen = |views: TableRows| ThreadRows(vec![views]).unseen();
        self.0.len() == came.0.len()
            && self.0.iter().zip(&came.0).all(|(here, came)| {
                let (here, came) = (untouched(here, words), untouched(came, words));
                if (here.table, came.table) == (VIEWS, VIEWS) {
                    return unseen(here.into_owned()) == unseen(came.into_owned());
                }
                let said = usize::from(SAID.contains(&here.table))
                    + usize::from(words && WORDS.contains(&here.table));
                here.table == came.table
                    && here.rows.len() == came.rows.len() + said
                    && here.rows.starts_with(&came.rows)
            })
    }

    /// The folders of kept files beneath `kept`, a Project's
    /// ([`crate::kept::folder`]), its Person's messages in these rows name:
    /// each by its name, a UUID, as a message names a file in one by its
    /// absolute path. Only a Person keeps a file for a message
    /// (`agents.keep`), so what an Agent wrote names none that goes.
    pub fn kept_in(&self, kept: &Path) -> Vec<String> {
        let [_, way] = beneath(kept);
        let mut named = std::collections::BTreeSet::new();
        for text in self.persons_messages() {
            for (at, _) in text.match_indices(&way) {
                let id = text.get(at + way.len()..at + way.len() + 36);
                // Named as the folder is, which is how it is named there.
                let named_so =
                    |id: &&str| uuid::Uuid::try_parse(id).is_ok_and(|u| u.to_string() == *id);
                if let Some(id) = id.filter(named_so) {
                    named.insert(id.to_owned());
                }
            }
        }
        named.into_iter().collect()
    }

    /// These rows, each path they name in one of `kept`, folders of kept
    /// files beneath `from`, the Project's they leave, named beneath `to`
    /// instead, the one's they move to.
    pub fn kept_moved(mut self, from: &Path, to: &Path, kept: &[String]) -> ThreadRows {
        if kept.is_empty() {
            return self;
        }
        let ways: Vec<(String, String)> = (beneath(from).into_iter().zip(beneath(to)))
            .flat_map(|(from, to)| {
                let named = |name: &String| (format!("{from}{name}"), format!("{to}{name}"));
                kept.iter().map(named).collect::<Vec<_>>()
            })
            .collect();
        let values = self.0.iter_mut().flat_map(|table| &mut table.rows);
        for value in values.flatten() {
            if let rusqlite::types::Value::Text(text) = value {
                for (from, to) in &ways {
                    if text.contains(from.as_str()) {
                        *text = text.replace(from.as_str(), to);
                    }
                }
            }
        }
        self
    }

    /// These rows, the Thread's own row's `column` `text` instead.
    pub fn with_own(self, column: &str, text: String) -> ThreadRows {
        self.with_own_or_none(column, Some(text))
    }

    /// These rows, the Thread's own row's `column` `text` instead, or
    /// nothing.
    pub fn with_own_or_none(mut self, column: &str, text: Option<String>) -> ThreadRows {
        use rusqlite::types::Value;
        if let Some(own) = self.0.first_mut()
            && let Some(at) = own.at(column)
            && let Some(row) = own.rows.first_mut()
        {
            row[at] = text.map_or(Value::Null, Value::Text);
        }
        self
    }

    /// These rows without what each Person saw of the Thread (#3425): a
    /// row of marks that held only that is none.
    pub fn unseen(mut self) -> ThreadRows {
        use rusqlite::types::Value;
        if let Some(views) = self.views()
            && let Some(seen) = views.at("seen")
        {
            let others = ["later", "cleared_at", "pinned"].map(|name| views.at(name));
            views
                .rows
                .iter_mut()
                .for_each(|row| row[seen] = Value::Null);
            let marked =
                |row: &Vec<Value>| others.iter().flatten().any(|&at| row[at] != Value::Null);
            views.rows.retain(marked);
        }
        self
    }

    /// The rows of [`VIEWS`].
    fn views(&mut self) -> Option<&mut TableRows> {
        self.0.iter_mut().find(|table| table.table == VIEWS)
    }

    /// These rows with the Thread's queue held by its move
    /// ([`store::HELD_BY_MOVE`]), when a turn waits in it and no one else
    /// held it, or its Person's `words` for the move come with it (#4779),
    /// which let their own hold go; and whether they are so. A Thread
    /// arrives so where it moves: the turns that wait start only once it
    /// left where it was, as its queue is let go there, and a Person lets
    /// it go when that word never came. One that moves on before it came
    /// is held so still.
    pub fn held_while_carried(mut self, words: bool) -> (ThreadRows, bool) {
        use rusqlite::types::Value;
        let queued = Value::Text(store::queued_word());
        let waits = words
            || self.0.iter().any(|table| {
                let state = table.at("state");
                table.table == "agents_turns"
                    && state.is_some_and(|at| table.rows.iter().any(|row| row[at] == queued))
            });
        let by_move = Value::Integer(store::HELD_BY_MOVE);
        let mut held = false;
        if waits
            && let Some(own) = self.0.first_mut()
            && let Some(at) = own.at("held")
            && let Some(row) = own.rows.first_mut()
            // The words let a queue its Person held go, as a message of
            // theirs does, once the Task left where it was.
            && (words || row[at] == Value::Integer(0) || row[at] == by_move)
        {
            row[at] = by_move;
            held = true;
        }
        (self, held)
    }

    /// The text of the Thread's own row's `column`, if it has one.
    pub fn own(&self, column: &str) -> Option<&str> {
        let own = self.0.first()?;
        let at = own.at(column)?;
        match own.rows.first()?.get(at)? {
            rusqlite::types::Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// These rows, all a Person wrote or asked in them `person`'s
    /// instead: each machine is its own Person, so a Thread that comes
    /// from another is this one's here (ADR 0116, decision 5). What an
    /// Agent wrote stays its own. So do the Persons an item's body names:
    /// who answered a Question, and who changed a message (#3407). So does
    /// whose a Task, a turn, a wait or what is held is (#5369); the marks
    /// are joined ([`ThreadRows::views_as`]). One that says of
    /// nobody whose it is is `person`'s too: no Task or Agent here that these
    /// rows name, as a parent or an author, says it.
    pub fn persons_as(mut self, person: Participant) -> Result<ThreadRows, Error> {
        use rusqlite::types::Value;
        let here = json(&person)?;
        let whole = serde_json::to_value(person).map_err(Error::from)?;
        let one = match person {
            Participant::Person(one) => Some(one),
            _ => None,
        };
        for table in &mut self.0 {
            let (author, body) = (table.at("author"), table.at("body"));
            // Whose a row is, as a Thread an Agent began (`starters::keep`), a
            // turn or a wait; its marks are of who reads.
            let whose = table.at("person").filter(|_| table.table != VIEWS);
            for row in &mut table.rows {
                if let Some(Value::Text(author)) = author.and_then(|at| row.get_mut(at))
                    && matches!(serde_json::from_str(author), Ok(Participant::Person(_)))
                {
                    author.clone_from(&here);
                }
                if let (Some(Value::Text(kept)), Some(one)) =
                    (whose.and_then(|at| row.get_mut(at)), one)
                {
                    *kept = one.to_string();
                }
                if let Some(Value::Text(body)) = body.and_then(|at| row.get_mut(at))
                    && let Some(named) = named_as(body, &whole)
                {
                    *body = named;
                }
            }
        }
        if let Some(one) = one {
            unsaid::said(&mut self.0, one)?;
            self.views_as(one);
        }
        Ok(self)
    }

    /// These rows are `thread`'s as they are kept, a copy that landed from
    /// another machine. What a version before this one left in it as it came
    /// is said to be `by`'s, whose move it was, as [`ThreadRows::persons_as`]
    /// says it now. Another's copy stays as it is.
    pub fn say_whose(
        &self,
        sql: &Connection,
        thread: ThreadId,
        by: Participant,
    ) -> Result<(), Error> {
        let items = self.0.iter().find(|table| table.table == "agents_items");
        // The last it says is the line of its landing, by who brought it.
        let brought = items.and_then(|items| items.rows.last()?.get(items.at("author")?));
        let Participant::Person(one) = by else {
            return Ok(());
        };
        if brought != Some(&rusqlite::types::Value::Text(json(&by)?)) {
            return Ok(());
        }
        let mut now = self.0.clone();
        unsaid::said(&mut now, one)?;
        unsaid::write(sql, thread, &self.0, &now)
    }

    /// Refused where these rows, of a Thread that is not here, name another's.
    pub fn names_no_others(&self, sql: &Connection) -> Result<(), Error> {
        others::none(sql, self.own("agent"), &self.0)
    }

    /// Each Person's marks in these rows `person`'s (#3425), as
    /// [`ThreadRows::persons_as`] names them: one row, each mark the first
    /// one kept, and what they saw the latest turn, in the order
    /// [`store::ended_turn`] says: any that ran, then the newest.
    fn views_as(&mut self, person: banda_kernel::PersonId) {
        use rusqlite::types::Value;
        let order = self.in_order().unwrap_or_default();
        let place = |turn: &Value| order.iter().position(|id| id == turn);
        let Some(views) = self.views() else { return };
        let (Some(whose), Some(seen)) = (views.at("person"), views.at("seen")) else {
            return;
        };
        let mut rows = std::mem::take(&mut views.rows).into_iter();
        let Some(mut one) = rows.next() else { return };
        for row in rows {
            for (column, value) in row.into_iter().enumerate() {
                let newer = column == seen && place(&value) > place(&one[seen]);
                if newer || one[column] == Value::Null {
                    one[column] = value;
                }
            }
        }
        one[whose] = Value::Text(person.to_string());
        views.rows.push(one);
    }

    /// The IDs of the turns in these rows, in that order: those stopped as
    /// they waited, then those that ran.
    fn in_order(&self) -> Option<Vec<rusqlite::types::Value>> {
        let turns = self.0.iter().find(|table| table.table == "agents_turns")?;
        let id = turns.at("id")?;
        let mut rows: Vec<_> = turns.rows.iter().collect();
        rows.sort_by_key(|row| !turns.never_ran(row));
        Some(rows.into_iter().map(|row| row[id].clone()).collect())
    }

    /// These rows, come `from` another machine to this one, `here`, each
    /// other Task they name naming its machine as this one says it
    /// ([`named_anew`]): the sender of a word held for their Person's yes
    /// (#3142), and who asked a turn, what the Task sent and who wrote to
    /// it (#3960).
    pub fn seen_from(
        mut self,
        from: &str,
        here: Option<&str>,
        moving: &[ThreadId],
    ) -> Result<ThreadRows, Error> {
        use rusqlite::types::Value;
        for table in &mut self.0 {
            // Where each row names another Task: by its path in a held
            // word and an asker.
            let (column, path) = match table.table {
                "agents_held" => ("held", "/asked/asker"),
                "agents_askers" => ("asker", ""),
                _ => continue,
            };
            let Some(at) = table.at(column) else {
                continue;
            };
            for row in &mut table.rows {
                let Some(Value::Text(text)) = row.get_mut(at) else {
                    continue;
                };
                // One this engine cannot read refuses the move, as its
                // own readers would.
                let mut read: serde_json::Value = serde_json::from_str(text)?;
                let named = read
                    .pointer_mut(path)
                    .and_then(serde_json::Value::as_object_mut);
                if named.is_some_and(|named| named_anew(named, "machine", Some(from), here)) {
                    *text = read.to_string();
                }
            }
        }
        // And in an item, by its kind.
        self.items(&["sent", "message"], |_, body| {
            let key = match body["kind"] == "sent" {
                true => "to",
                false => "from",
            };
            let named = body.get_mut(key).and_then(serde_json::Value::as_object_mut);
            named.is_some_and(|named| {
                !travels(named, moving) && named_anew(named, "machine", Some(from), here)
            })
        });
        Ok(self)
    }

    /// These rows, each word they hold for their Person's yes asking its
    /// Question again in words that name its sender as its row does now
    /// ([`crate::held::asks_again`], #3960): after [`ThreadRows::seen_from`].
    pub fn held_asked_again(mut self) -> ThreadRows {
        use rusqlite::types::Value;
        let held = self.0.iter().filter(|table| table.table == "agents_held");
        let titles: Vec<(Value, String)> = held
            .flat_map(|table| {
                let (item, held) = (table.at("item"), table.at("held"));
                table.rows.iter().filter_map(move |row| {
                    let Value::Text(held) = row.get(held?)? else {
                        return None;
                    };
                    Some((row.get(item?)?.clone(), crate::held::asks_again(held)?))
                })
            })
            .collect();
        if titles.is_empty() {
            return self;
        }
        self.items(&["question"], |id, body| {
            let title = titles.iter().find(|(item, _)| item == id);
            let (Some((_, title)), Some(was)) = (title, body.get_mut("title")) else {
                return false;
            };
            *was = title.as_str().into();
            true
        });
        self
    }

    /// These rows, what an Arc asked to be told of other Tasks asked at no
    /// time: since when it asked says which Tasks are news to it (ADR 0220),
    /// and the other machine's clock may be ahead. So it catches up anew
    /// here, with what came to its turn while it was carried (#4778).
    pub fn tasks_asked_before(mut self) -> ThreadRows {
        use rusqlite::types::Value;
        for table in self.0.iter_mut().filter(|t| t.table == "agents_waits") {
            let (Some(source), Some(at)) = (table.at("source"), table.at("set_at")) else {
                continue;
            };
            let tasks = Value::Text(crate::waits::TASKS.to_owned());
            for row in table.rows.iter_mut().filter(|row| row[source] == tasks) {
                row[at] = Value::Integer(0);
            }
        }
        self
    }

    /// These rows, come from the Project `left` to the one they land in,
    /// `here`: a message the Task sent a Task of the Project it left names
    /// that Project, and one to a Task of this one names none, as one it
    /// sends now does ([`named_anew`], #3960). The keys are
    /// [`crate::sent::SentTo`]'s.
    pub fn in_project(
        mut self,
        left: (ProjectId, &str),
        here: ProjectId,
        moving: &[ThreadId],
    ) -> ThreadRows {
        let (left_id, here) = (left.0.to_string(), here.to_string());
        self.items(&["sent"], |_, body| {
            let Some(to) = body
                .get_mut("to")
                .and_then(serde_json::Value::as_object_mut)
            else {
                return false;
            };
            if travels(to, moving) || !named_anew(to, "project", Some(&left_id), Some(&here)) {
                return false;
            }
            match to.contains_key("project") {
                true => to.insert("project_name".into(), left.1.into()),
                false => to.remove("project_name"),
            };
            true
        });
        self
    }

    /// Changes the body of each item of one of `kinds` that `change` says
    /// it changed, given its ID; one no longer read is shown as it was.
    fn items(
        &mut self,
        kinds: &[&str],
        mut change: impl FnMut(&rusqlite::types::Value, &mut serde_json::Value) -> bool,
    ) {
        use rusqlite::types::Value;
        let quoted: Vec<String> = kinds.iter().map(|kind| format!("\"{kind}\"")).collect();
        let items = self
            .0
            .iter_mut()
            .filter(|table| table.table == "agents_items");
        for table in items {
            let (Some(id), Some(body)) = (table.at("id"), table.at("body")) else {
                continue;
            };
            for row in &mut table.rows {
                let Value::Text(text) = &row[body] else {
                    continue;
                };
                // Most items are of another kind, and are read no further. One
                // with a letter written as its number may hide its kind.
                if !quoted.iter().any(|kind| text.contains(kind)) && !hides(text) {
                    continue;
                }
                let Ok(mut read) = serde_json::from_str::<serde_json::Value>(text) else {
                    continue;
                };
                if !kinds.iter().any(|kind| read["kind"] == *kind) {
                    continue;
                }
                if change(&row[id], &mut read) {
                    row[body] = Value::Text(read.to_string());
                }
            }
        }
    }

    /// The text of each message its Person wrote in these rows.
    fn persons_messages(&self) -> impl Iterator<Item = String> + '_ {
        use rusqlite::types::Value;
        let items = self.0.iter().filter(|table| table.table == "agents_items");
        items.flat_map(|table| {
            let (author, body) = (table.at("author"), table.at("body"));
            table.rows.iter().filter_map(move |row| {
                let text = |at: Option<usize>| match row.get(at?)? {
                    Value::Text(text) => Some(text.as_str()),
                    _ => None,
                };
                let by: Participant = serde_json::from_str(text(author)?).ok()?;
                if by.agent().is_some() {
                    return None;
                }
                match serde_json::from_str(text(body)?).ok()? {
                    Body::Message { text, .. } => Some(text),
                    _ => None,
                }
            })
        })
    }
}

/// How a row's text names a path beneath `folder`: as a JSON string
/// writes it, as an item's body does, then as it is.
fn beneath(folder: &Path) -> [String; 2] {
    let plain = folder.join("").display().to_string();
    let json = serde_json::Value::from(plain.as_str()).to_string();
    [json[1..json.len() - 1].to_owned(), plain]
}

/// An image a Thread's items name, as the store keeps it, for another
/// Project's store as the Thread moves there: with the item that carries
/// it when that is one of the Thread's. A fork's items name their
/// source's images, whose items stay the source's (ADR 0027).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageRow {
    pub image: Image,
    author: String,
    added_at: i64,
    pub(crate) item: Option<ItemId>,
}

/// `body`, or a word held for its Person's yes, or a Later, each Person it
/// names, as who wrote, answered, closed, changed or reacted to it, or put it
/// off, being `person` instead, each once; none where it names no Person.
fn named_as(body: &str, person: &serde_json::Value) -> Option<String> {
    // Most bodies name no Person, and are read no further: a quote in their
    // text is escaped. One with a letter written as its number may be
    // another's bytes that hide such a name.
    if !(body.contains("\"person\"") || hides(body)) {
        return None;
    }
    let mut read: serde_json::Value = serde_json::from_str(body).ok()?;
    if !each_person(&mut read, person) {
        return None;
    }
    // Each Person is this one here: kept once, where the first was.
    if let Some(edited) = read.get_mut("edited_by").and_then(|all| all.as_array_mut()) {
        let mut first = true;
        edited.retain(|one| one != person || std::mem::take(&mut first));
    }
    // Each reaction of a Person is this one's here, each emoji once.
    if let Some(reactions) = read.get_mut("reactions").and_then(|all| all.as_array_mut()) {
        let mut kept = Vec::new();
        reactions.retain(|one| {
            if one["by"] != *person {
                return true;
            }
            let fresh = !kept.contains(&one["emoji"]);
            kept.push(one["emoji"].clone());
            fresh
        });
    }
    Some(read.to_string())
}

/// Whether the JSON `text` may write a small letter as its number, and so hide
/// a word: no engine writes one so, and what a terminal says has others.
fn hides(text: &str) -> bool {
    text.contains("\\u006") || text.contains("\\u007")
}

/// Has each Person named in `value` be `person`, and says whether there was
/// one: wherever it stands, and in whichever form the engine would read it.
fn each_person(value: &mut serde_json::Value, person: &serde_json::Value) -> bool {
    // No text, number or null is one.
    let may = value.is_object() || value.is_array();
    if may
        && matches!(
            Participant::deserialize(&*value),
            Ok(Participant::Person(_))
        )
    {
        value.clone_from(person);
        return true;
    }
    let named = |any, one| each_person(one, person) || any;
    match value {
        serde_json::Value::Array(all) => all.iter_mut().fold(false, named),
        serde_json::Value::Object(all) => all.values_mut().fold(false, named),
        _ => false,
    }
}

impl ImageRow {
    /// This image, a Person's `person`'s instead, as
    /// [`ThreadRows::persons_as`] has a Thread's rows.
    pub fn persons_as(mut self, person: Participant) -> Result<ImageRow, Error> {
        if matches!(
            serde_json::from_str(&self.author),
            Ok(Participant::Person(_))
        ) {
            self.author = json(&person)?;
        }
        Ok(self)
    }
}

/// The images `thread`'s items name, as [`crate::store::drop_unsent_images`] reads
/// what an item names, and those its items carry.
pub fn thread_images(sql: &Connection, thread: ThreadId) -> Result<Vec<ImageRow>, Error> {
    const ITEMS: &str = "SELECT id FROM agents_items WHERE thread = ?1";
    let mut named = sql.prepare(&format!(
        "SELECT id, mime, name, size, author, added_at,
           CASE WHEN item IN ({ITEMS}) THEN item END
         FROM agents_images WHERE item IN ({ITEMS}) OR id IN (
           SELECT json_extract(image.value, '$.id')
           FROM agents_items, json_each(agents_items.body, '$.images') AS image
           WHERE agents_items.thread = ?1
           UNION
           SELECT json_extract(part.value, '$.image.id')
           FROM agents_items, json_each(agents_items.body, '$.content') AS part
           WHERE agents_items.thread = ?1 AND json_extract(part.value, '$.kind') = 'image'
         ) ORDER BY rowid"
    ))?;
    let rows = named.query_map(params![thread], |row| {
        Ok(ImageRow {
            image: Image {
                id: row.get(0)?,
                mime: row.get(1)?,
                name: row.get(2)?,
                size: row.get(3)?,
            },
            author: row.get(4)?,
            added_at: row.get(5)?,
            item: row.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Keeps `images`, a Thread's that came here whole, after its items. One
/// kept here already stays, given its item if it had none.
pub fn keep_images(sql: &Connection, images: &[ImageRow]) -> Result<(), Error> {
    let mut keep = sql.prepare(
        "INSERT INTO agents_images (id, mime, name, size, author, added_at, item)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (id) DO UPDATE SET item = COALESCE(agents_images.item, excluded.item)",
    )?;
    for ImageRow {
        image,
        author,
        added_at,
        item,
    } in images
    {
        keep.execute(params![
            image.id, image.mime, image.name, image.size, author, added_at, item
        ])?;
    }
    Ok(())
}

/// A local recipient who goes with the sender needs no other address.
fn travels(named: &serde_json::Map<String, serde_json::Value>, moving: &[ThreadId]) -> bool {
    !named.contains_key("project")
        && !named.contains_key("machine")
        && named
            .get("thread")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|id| id.parse::<ThreadId>().is_ok_and(|id| moving.contains(&id)))
}

/// Whether `named`, another Task a row of a moved Task names, names its
/// place by `key` anew as the place it lands in, `here`, says it: the
/// place it left, `from`, by its name, this one by none, and a third as it
/// was. Its machine (#3960), and the Project a message went to.
fn named_anew(
    named: &mut serde_json::Map<String, serde_json::Value>,
    key: &str,
    from: Option<&str>,
    here: Option<&str>,
) -> bool {
    let was = named.get(key).and_then(serde_json::Value::as_str);
    let seen = match was {
        None => from,
        Some(name) if Some(name) == here => None,
        Some(name) => Some(name),
    };
    if seen == was {
        return false;
    }
    match seen.map(str::to_owned) {
        Some(seen) => named.insert(key.into(), seen.into()),
        None => named.remove(key),
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::{AgentId, PersonId};

    /// How a Task landed before a table joined the others, last, is read with
    /// no rows in it, so its copy is given back still.
    #[test]
    fn rows_kept_before_a_table_joined_are_read_with_none_in_it() {
        let sql = crate::starters::tests::migrated();
        let person = Participant::Person(PersonId::new());
        let thread = crate::starters::tests::task(&sql, person, AgentId::new());
        let here = ThreadRows::read(&sql, thread).unwrap().unwrap();
        let mut kept = serde_json::to_value(&here).unwrap();
        let last = kept.as_array_mut().unwrap().pop().unwrap();
        assert_eq!(last["table"], "agents_asked");
        let came: ThreadRows = serde_json::from_value(kept.clone()).unwrap();
        assert_eq!(came, here);
        let shape = ThreadRows::shape(&sql).unwrap();
        assert!(here.belongs_to(thread, None, &shape));
        assert!(
            !came.belongs_to(thread, None, &shape),
            "one that comes has all"
        );
        kept.as_array_mut().unwrap().remove(1);
        assert!(serde_json::from_value::<ThreadRows>(kept).is_err());
    }

    /// Another Task a row names names its machine as the machine its Task
    /// lands on says it: the machine it left by its name, that one by
    /// none, and a third as it was.
    #[test]
    fn another_task_is_named_on_the_machine_as_the_one_its_task_lands_on_says_it() {
        let seen = |machine: Option<&str>, from, here| {
            let mut named = serde_json::Map::new();
            if let Some(machine) = machine {
                named.insert("machine".into(), machine.into());
            }
            named_anew(&mut named, "machine", from, here);
            named.get("machine").map(|m| m.as_str().unwrap().to_owned())
        };
        let (arc, mac) = (Some("arc"), Some("m1pro"));
        assert_eq!(seen(None, mac, arc).as_deref(), mac);
        assert_eq!(seen(arc, mac, arc), None);
        assert_eq!(seen(Some("devbox"), mac, arc).as_deref(), Some("devbox"));
        assert_eq!(seen(Some("devbox"), None, None).as_deref(), Some("devbox"));
        assert_eq!(seen(None, None, None), None);
    }

    #[test]
    fn a_thread_takes_the_files_kept_for_its_persons_messages_named_as_json_writes_them() {
        use rusqlite::types::Value;
        // A folder whose name JSON writes otherwise, as Windows' are.
        let (from, to) = (Path::new(r"/data\one/files"), Path::new(r"/data\two/files"));
        let (ours, theirs) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
        let path = |folder: &Path, id: uuid::Uuid| {
            let path = folder.join(id.to_string()).join("notes.md");
            path.display().to_string()
        };
        let said = |text: String| {
            let body = Body::Message {
                text,
                images: Vec::new(),
                answers: false,
                tells: false,
                from: None,
                question: None,
                replies: None,
                draft: None,
                reactions: Vec::new(),
                edited_by: Vec::new(),
                points: None,
            };
            Value::Text(json(&body).unwrap())
        };
        let tool = |title: String| {
            Value::Text(serde_json::json!({ "kind": "tool", "title": title }).to_string())
        };
        let by = |who: Participant| Value::Text(json(&who).unwrap());
        let person = by(Participant::Person(banda_kernel::PersonId::new()));
        let agent = by(Participant::Agent(AgentId::new()));
        // Its title, plain text, names a kept file; its Person's message
        // names it, which its Agent's tool reads; its Agent's message names
        // another Thread's.
        let rows = |folder: &Path| {
            let title = Value::Text(format!("About {}", path(folder, ours)));
            ThreadRows(vec![
                TableRows {
                    table: "agents_threads",
                    columns: vec!["title".to_owned(), "sessions".to_owned()],
                    rows: vec![vec![title, Value::Text("{}".to_owned())]],
                },
                TableRows {
                    table: "agents_items",
                    columns: vec!["author".to_owned(), "body".to_owned()],
                    rows: vec![
                        vec![
                            person.clone(),
                            said(format!("read @{}", path(folder, ours))),
                        ],
                        vec![agent.clone(), tool(format!("Read {}", path(folder, ours)))],
                        vec![agent.clone(), said(format!("see @{}", path(from, theirs)))],
                    ],
                },
            ])
        };
        let here = rows(from);
        let kept = here.kept_in(from);
        assert_eq!(kept, [ours.to_string()]);
        assert!(here.kept_in(to).is_empty());
        // There they name its copy, as JSON writes it and as plain text;
        // another Thread's stays named where it is, as it is not copied.
        let there = here.kept_moved(from, to, &kept);
        assert_eq!(there, rows(to));
        // The Thread's own row takes what it has there instead.
        let there = there.with_own("sessions", "[]".to_owned());
        assert_eq!(
            there.0[0].rows,
            [[
                Value::Text(format!("About {}", path(to, ours))),
                Value::Text("[]".to_owned())
            ]]
        );
    }

    /// A message from a Task of another machine says so, however its bytes
    /// are written.
    #[test]
    fn a_message_from_another_machine_says_so_however_it_is_written() {
        use rusqlite::types::Value;
        for kind in [
            r#""kind":"message""#,
            r#""kind" : "message""#,
            r#""kind":"m\u0065ssage""#,
        ] {
            let items = TableRows {
                table: "agents_items",
                columns: vec!["id".to_owned(), "body".to_owned()],
                rows: vec![vec![
                    Value::Null,
                    Value::Text(format!(r#"{{{kind},"from":{{"title":"Apples"}}}}"#)),
                ]],
            };
            let came = ThreadRows(vec![items]).seen_from("m1pro", None, &[]);
            let Value::Text(body) = &came.unwrap().0[0].rows[0][1] else {
                panic!("a body");
            };
            let body: serde_json::Value = serde_json::from_str(body).unwrap();
            assert_eq!(body["from"]["machine"], "m1pro", "{kind}");
        }
    }

    /// A Thread from another machine names its Persons as this one's: its
    /// authors, who answered its Questions, who changed its messages
    /// (#3407), who reacted to them (#2742, row 68), and whose its turns are
    /// (#5369). An Agent's stays its own.
    #[test]
    fn a_thread_from_another_machine_names_its_persons_as_this_ones() {
        use rusqlite::types::Value;
        let (there, other) = (banda_kernel::PersonId::new(), banda_kernel::PersonId::new());
        let agent = Participant::Agent(AgentId::new());
        let whose = banda_kernel::PersonId::new();
        let here = Participant::Person(whose);
        let text = |value: serde_json::Value| Value::Text(value.to_string());
        let person = |id| serde_json::json!({ "kind": "person", "id": id });
        let own = |whose: Value| TableRows {
            table: "agents_threads",
            columns: vec!["author".to_owned(), "person".to_owned()],
            rows: vec![vec![text(serde_json::json!(agent)), whose]],
        };
        let rows = |whose, items| ThreadRows(vec![items, own(whose)]);
        let items = TableRows {
            table: "agents_items",
            columns: vec!["author".to_owned(), "body".to_owned()],
            rows: vec![
                vec![
                    text(serde_json::json!(agent)),
                    text(serde_json::json!({
                        "kind": "message",
                        "text": "hi",
                        "edited_by": [person(there), agent, person(other)],
                        "reactions": [
                            { "by": person(there), "emoji": "👍", "at": 1 },
                            { "by": person(other), "emoji": "👍", "at": 2 },
                            { "by": person(other), "emoji": "🎉", "at": 3 },
                        ],
                    })),
                ],
                vec![
                    text(serde_json::json!(agent)),
                    text(serde_json::json!({
                        "kind": "question",
                        "answered_by": person(there),
                        "closed_by": person(other),
                    })),
                ],
                vec![
                    text(person(there)),
                    text(serde_json::json!({ "kind": "tool" })),
                ],
            ],
        };
        // A word held for its Person's yes, however its bytes are written.
        let held = person(there).to_string();
        let listed = serde_json::json!(["person", there]).to_string();
        for held in [held.clone(), held.replace("person", r"p\u0065rson"), listed] {
            let row = |held: String| TableRows {
                table: "agents_held",
                columns: vec!["held".to_owned()],
                rows: vec![vec![Value::Text(held)]],
            };
            let came = ThreadRows(vec![row(format!(r#"{{"author":{held}}}"#))]);
            let ours = row(serde_json::json!({ "author": here }).to_string());
            assert_eq!(came.persons_as(here).unwrap().0[0], ours);
        }
        // Who closed it, and who put it off.
        let closed = |by: banda_kernel::PersonId| TableRows {
            table: "agents_threads",
            columns: vec!["archived".to_owned(), "later".to_owned()],
            rows: vec![vec![
                text(serde_json::json!({ "at": 1, "by": by })),
                text(serde_json::json!({ "at": 1, "by": person(by) })),
            ]],
        };
        let came = ThreadRows(vec![closed(there)]).persons_as(here).unwrap();
        assert_eq!(came.0[0], closed(whose));
        // Whose one its Agent began is: this one's, though it says of nobody.
        let unknown = rows(Value::Null, items.clone()).persons_as(here).unwrap();
        assert_eq!(unknown.0[1], own(Value::Text(whose.to_string())));
        let moved = rows(Value::Text(there.to_string()), items);
        let moved = moved.persons_as(here).unwrap();
        assert_eq!(moved.0[1], own(Value::Text(whose.to_string())));
        let read = |row: usize, column: usize| match &moved.0[0].rows[row][column] {
            Value::Text(text) => serde_json::from_str::<serde_json::Value>(text).unwrap(),
            other => panic!("{other:?}"),
        };
        let here = serde_json::json!(here);
        assert_eq!(read(0, 0), serde_json::json!(agent));
        assert_eq!(read(0, 1)["edited_by"], serde_json::json!([here, agent]));
        // Each emoji once, as this machine's Person's.
        let reactions = serde_json::json!([
            { "by": here, "emoji": "👍", "at": 1 },
            { "by": here, "emoji": "🎉", "at": 3 },
        ]);
        assert_eq!(read(0, 1)["reactions"], reactions);
        assert_eq!(read(1, 1)["answered_by"], here);
        assert_eq!(read(1, 1)["closed_by"], here);
        assert_eq!(read(2, 0), here);
        assert_eq!(read(2, 1), serde_json::json!({ "kind": "tool" }));
    }

    /// The marks each Person kept of a Thread from another machine are this
    /// one's Person's (#3425): one row, each mark kept, and what they saw
    /// the newest turn.
    #[test]
    fn a_thread_from_another_machine_takes_its_persons_marks_as_this_ones() {
        use rusqlite::types::Value;
        let (there, other, here) = (PersonId::new(), PersonId::new(), PersonId::new());
        let (older, newer) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
        let text = |text: String| Value::Text(text);
        // Who put it off.
        let later = |by| {
            let by = Participant::Person(by);
            text(serde_json::json!({ "at": 1, "by": by }).to_string())
        };
        let thread = text(ThreadId::new().to_string());
        let rows = |rows| {
            ThreadRows(vec![TableRows {
                table: "agents_views",
                columns: ["thread", "person", "seen", "later", "cleared_at", "pinned"]
                    .map(str::to_owned)
                    .to_vec(),
                rows,
            }])
        };
        let turn = |id: uuid::Uuid, state, started| vec![text(id.to_string()), state, started];
        let turns = |rows| TableRows {
            table: "agents_turns",
            columns: ["id", "state", "started_at"].map(str::to_owned).to_vec(),
            rows,
        };
        let done = |id| turn(id, text("done".to_owned()), Value::Integer(1));
        let ran = turns(vec![done(older), done(newer)]);
        let mut came = rows(vec![
            vec![
                thread.clone(),
                text(there.to_string()),
                text(older.to_string()),
                later(there),
                Value::Null,
                Value::Null,
            ],
            vec![
                thread.clone(),
                text(other.to_string()),
                text(newer.to_string()),
                Value::Null,
                Value::Integer(5),
                Value::Integer(7),
            ],
        ]);
        came.0.push(ran.clone());
        let moved = came.persons_as(Participant::Person(here)).unwrap();
        let one = vec![
            thread,
            text(here.to_string()),
            text(newer.to_string()),
            later(here),
            Value::Integer(5),
            Value::Integer(7),
        ];
        let mut kept = rows(vec![one]);
        kept.0.push(ran);
        assert_eq!(moved, kept);

        let mark = |seen: uuid::Uuid| {
            let person = text(PersonId::new().to_string());
            let none = || Value::Null;
            vec![
                none(),
                person,
                text(seen.to_string()),
                none(),
                none(),
                none(),
            ]
        };
        // One stopped as it waited is before any that ran (#5355), and one
        // that waited while another was tried again is after that (#5456).
        let stopped = turn(newer, text(store::stopped_word()), Value::Null);
        let orders = [[done(older), stopped], [done(newer), done(older)]].map(Vec::from);
        for (order, marks) in orders
            .iter()
            .flat_map(|order| [[older, newer], [newer, older]].map(|marks| (order.clone(), marks)))
        {
            let mut came = rows(marks.map(mark).to_vec());
            came.0.push(turns(order));
            let moved = came.persons_as(Participant::Person(here)).unwrap();
            assert_eq!(moved.0[0].rows[0][2], text(older.to_string()));
        }
    }
}
