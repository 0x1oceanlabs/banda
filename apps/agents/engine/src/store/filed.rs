//! What says whose a message is where its Person does not. The file its Project
//! came in (`between::restored`), of its messages and of those the Agents of its
//! Tasks write since: whoever made it says whose they are. Or an App, or Banda,
//! that says what a Person answered (`asks::told`): where one not known may have
//! written, the words may be theirs (`starters::works_for`). Changed by a
//! Person, one is so still, as they change not all its Agent reads: its images,
//! what it quotes, which Task it is from. And which Tasks have the file's
//! words, as their messages may go (`rewinding.rs`).

use crate::model::{ItemId, ThreadId};
use banda_kernel::{Error, Participant};
use rusqlite::{Connection, params};

/// Who says whose a message is.
pub enum SaidBy {
    File,
    App,
}

/// Every Task here came in the file, and every message, whatever that says of
/// it. Most are Agents' and open no turn: left out, where the Agent's Task came
/// too, as that says whose they are (`starters::wrote::from_a_file`). One whose
/// Task did not may yet have it come. Nor has a move begun to land, with words
/// to say for its Person once its Task leaves (`moving::left`).
pub fn all_from_file(sql: &Connection) -> Result<(), Error> {
    // By the one way an Agent is written, so none written another way is left
    // out.
    sql.execute_batch(
        "UPDATE agents_threads SET from_file = 1;
         UPDATE agents_moves SET arriving = 0;
         UPDATE agents_moves SET landings = '[]' WHERE asked ->> '$.there' IS NULL;
         UPDATE agents_items SET said_by = 'file'
             WHERE id IN (SELECT message FROM agents_turns) OR author NOT IN
                 (SELECT json_object('kind', 'agent', 'id', agent) FROM agents_threads);",
    )?;
    Ok(())
}

/// Whether `thread` came in its Project's file, or an Agent of one that did
/// wrote in it.
pub fn from_file(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let came = "SELECT 1 FROM agents_threads WHERE id = ?1 AND from_file <> 0";
    Ok(sql.prepare_cached(came)?.exists(params![thread])?)
}

/// `to`, forked from the Task `from` or beside it, came in it as that one did.
pub fn keep_from_file(sql: &Connection, to: ThreadId, from: ThreadId) -> Result<(), Error> {
    let keep = "UPDATE agents_threads SET from_file = 1 WHERE id = ?1 AND EXISTS
        (SELECT 1 FROM agents_threads WHERE id = ?2 AND from_file <> 0)";
    sql.execute(keep, params![to, from])?;
    Ok(())
}

/// `author` wrote the message `item`, or changed it: an Agent whose Task came in
/// the file, and it is the file's word, wherever it goes, as to the Project a
/// restored copy is of, which has its own Agent by that ID. Its Task has it
/// from then on, though the message go.
pub fn keep_said_by_file(
    sql: &Connection,
    item: ItemId,
    author: &Participant,
) -> Result<(), Error> {
    let Participant::Agent(author) = author else {
        return Ok(());
    };
    let keep = "UPDATE agents_items SET said_by = 'file' WHERE id = ?1 AND EXISTS
        (SELECT 1 FROM agents_threads WHERE agent = ?2 AND from_file <> 0)";
    if sql.prepare_cached(keep)?.execute(params![item, author])? > 0 {
        let keep = "UPDATE agents_threads SET from_file = 1
            WHERE id = (SELECT thread FROM agents_items WHERE id = ?1)";
        sql.execute(keep, params![item])?;
    }
    Ok(())
}

/// Keeps that an App, or Banda, says what the message `item` does.
pub fn keep_said_by_app(sql: &Connection, item: ItemId) -> Result<(), Error> {
    let keep = "UPDATE agents_items SET said_by = 'app' WHERE id = ?1";
    sql.execute(keep, params![item])?;
    Ok(())
}

/// Who says whose the message `item` is; none where its Person does.
pub fn said_by(sql: &Connection, item: ItemId) -> Result<Option<SaidBy>, Error> {
    let by = "SELECT said_by = 'app' FROM agents_items WHERE id = ?1";
    let app: Option<bool> = (sql.prepare_cached(by)?).query_row(params![item], |row| row.get(0))?;
    Ok(app.map(|app| if app { SaidBy::App } else { SaidBy::File }))
}
