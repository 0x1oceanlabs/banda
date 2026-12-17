//! How a Task came here by a move, kept a day: for the move's last words,
//! which name it by the move alone, and to give its copy back where it
//! stayed where it was (ADR 0116, decision 4; #3938). A row of the store,
//! written as the Task lands, so the store orders a landing and a
//! give-back: the copy of a move given back first never lands.

use super::rows::Came;
use crate::images::blocking;
use crate::model::ThreadId;
use crate::store;
use crate::to_machine::moves;
use banda_kernel::{Error, ModuleProject, Refusal, Tx};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use uuid::Uuid;

/// How long a landing is kept, in ms.
const KEPT: i64 = super::BACK_WITHIN.as_millis() as i64;

/// Lets go of what is kept no more, as a Project opens.
pub async fn opened(project: &ModuleProject) -> Result<(), Error> {
    from_files(project).await?;
    project.write(|tx| expire(tx)).await
}

/// Lets go of what is kept no more.
fn expire(tx: &Tx<'_>) -> Result<(), Error> {
    let before = tx.now() - KEPT;
    (tx.sql()).execute("DELETE FROM agents_landed WHERE at < ?1", params![before])?;
    Ok(())
}

/// Takes what the last Stable kept in a file of the move's folder,
/// `came.json`, as rows, once: a Task may have landed just before its
/// engine was updated.
// fallback: Stable 0.3763.0
async fn from_files(project: &ModuleProject) -> Result<(), Error> {
    #[derive(Deserialize)]
    struct Filed {
        thread: ThreadId,
        #[serde(flatten)]
        came: Came,
    }
    let folder = moves(project.data());
    let filed = blocking(move || {
        let Ok(found) = std::fs::read_dir(folder) else {
            return Ok(Vec::new());
        };
        let filed = found.flatten().filter_map(|one| {
            let id = Uuid::try_parse(one.file_name().to_str()?).ok()?;
            let file = one.path().join("came.json");
            let filed: Filed = serde_json::from_slice(&std::fs::read(&file).ok()?).ok()?;
            Some((file, id, filed))
        });
        Ok(filed.collect())
    });
    let filed = filed.await?;
    if filed.is_empty() {
        return Ok(());
    }
    let taken = project.write(move |tx| {
        let mut files = Vec::new();
        for (file, id, Filed { thread, came }) in filed {
            if store::agent_of(tx.sql(), thread)?.is_some() {
                tx.sql().execute(
                    "INSERT OR IGNORE INTO agents_landed (id, thread, came, at)
                       VALUES (?1, ?2, ?3, ?4)",
                    params![id.to_string(), thread, store::json(&came)?, tx.now()],
                )?;
            }
            files.push(file);
        }
        Ok(files)
    });
    let files = taken.await?;
    let removed = blocking(move || {
        let mut files = files.iter();
        files.try_for_each(|file| banda_system::host::remove_left(file))
    });
    if let Err(error) = removed.await {
        tracing::warn!(%error, "how a Task came could not be removed");
    }
    Ok(())
}

/// Keeps that `thread` lands as move `id`, as `came`; with none, from
/// another Project of this machine, it is given back no more. How it came
/// by an earlier move goes: that one's give-back, come late, is not its.
pub fn keep(tx: &mut Tx<'_>, id: Uuid, thread: ThreadId, came: Option<&Came>) -> Result<(), Error> {
    let (sql, now, id) = (tx.sql(), tx.now(), id.to_string());
    let given_back = sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_landed WHERE id = ?1 AND thread IS NULL)",
        params![id],
        |row| row.get::<_, bool>(0),
    )?;
    if given_back {
        return Err(Refusal::conflict("The Task stayed where it was.").into());
    }
    expire(tx)?;
    sql.execute(
        "DELETE FROM agents_landed WHERE thread = ?1",
        params![thread],
    )?;
    sql.execute(
        "INSERT INTO agents_landed (id, thread, came, at) VALUES (?1, ?2, ?3, ?4)",
        params![id, thread, came.map(store::json).transpose()?, now],
    )?;
    Ok(())
}

/// The Thread move `id` brought here, while that is kept.
pub fn of(sql: &Connection, id: Uuid) -> Result<Option<ThreadId>, Error> {
    let found = sql.query_row(
        "SELECT thread FROM agents_landed WHERE id = ?1 AND thread IS NOT NULL",
        params![id.to_string()],
        |row| row.get(0),
    );
    Ok(found.optional()?)
}

/// As [`of`], what gives its copy back.
pub fn kept(sql: &Connection, id: Uuid) -> Result<Option<Came>, Error> {
    let found = sql.query_row(
        "SELECT came FROM agents_landed WHERE id = ?1 AND came IS NOT NULL",
        params![id.to_string()],
        |row| store::column(row, 0),
    );
    Ok(found.optional()?)
}

/// The Thread to give back as move `id` is; with none here, that move
/// lands no more.
pub fn give_back(tx: &mut Tx<'_>, id: Uuid) -> Result<Option<ThreadId>, Error> {
    let found = of(tx.sql(), id)?;
    if found.is_none() {
        tx.sql().execute(
            "INSERT OR IGNORE INTO agents_landed (id, at) VALUES (?1, ?2)",
            params![id.to_string(), tx.now()],
        )?;
    }
    Ok(found)
}
