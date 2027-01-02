//! Command receipts, idempotency, in-flight resend waiting, and command
//! answers (`Answer`, `Receipt`, `Begun`, `Running`).

use super::Tx;
use crate::events::Source;
use crate::{CommandId, Error, Participant, Refusal, now_ms};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

/// What a command's run answered, for the resends that wait on it: `None`
/// while it runs.
pub(super) type Ended = Option<Result<Answer, Refusal>>;

/// The commands running in this engine, by ID: see [`Running`].
pub(super) type Runs = Arc<Mutex<HashMap<CommandId, watch::Receiver<Ended>>>>;

/// What a method answered: its value and, for a command that wrote a fact
/// with its change, its place in the log, `at`: the last fact it wrote, so
/// a view current there shows it (ADR 0082, decision 4). One that wrote no
/// fact has none: there is nothing in the log to wait to hear (#880).
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub value: Value,
    pub at: Option<i64>,
}

/// Where a command stands once [`super::Store::begin`] looked.
pub(crate) enum Begun {
    /// Nothing answered it yet: the caller runs it, then settles it.
    Run(Running),
    /// What it answers without running.
    Answered(Result<Answer, Refusal>),
}

/// A command running in this engine. A resend waits for its answer. Let go
/// of without [`super::Store::settle`], it leaves its receipt unanswered.
pub(crate) struct Running {
    pub(super) receipt: Receipt,
    runs: Runs,
    pub(super) ended: watch::Sender<Ended>,
}

impl Running {
    fn new(runs: Runs, receipt: Receipt) -> Running {
        let (ended, waits) = watch::channel(None);
        lock(&runs).insert(receipt.command, waits);
        Running {
            receipt,
            runs,
            ended,
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut runs = lock(&self.runs);
        // Once a passing answer forgot the receipt, a resend may have begun
        // a run of its own under the same ID: that one stays.
        let ours = self.ended.subscribe();
        if (runs.get(&self.receipt.command)).is_some_and(|waits| waits.same_channel(&ours)) {
            runs.remove(&self.receipt.command);
        }
    }
}

pub(super) fn lock(
    runs: &Runs,
) -> std::sync::MutexGuard<'_, HashMap<CommandId, watch::Receiver<Ended>>> {
    runs.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Whether a receipt keeps an answer for as long as it is kept
/// ([`super::KEPT`]): a value, or a final refusal.
fn is_kept(answer: &Result<Value, Refusal>) -> bool {
    answer
        .as_ref()
        .err()
        .is_none_or(|refusal| refusal.code.is_final())
}

/// What a receipt keeps for a run that left no answer to keep: cut short,
/// or, once its change was written, ended by a passing refusal.
pub(super) fn unanswered(written: bool) -> Refusal {
    Refusal::may_have_run(if written {
        "This command ran, but its answer was lost: look at what it did."
    } else {
        "This command ended before it answered, and may have run: look before you ask again."
    })
}

/// What a command's receipt holds now.
pub(super) enum Kept {
    /// Another call under the same command ID.
    Other,
    /// No answer yet; `written` once [`Call::command`](crate::Call::command)
    /// wrote its change.
    Begun { written: bool },
    /// Its answer, and its place in the log: its last fact, if it wrote one.
    Answered(Result<Value, Refusal>, Option<i64>),
}

/// Why a command is refused whose ID a receipt keeps for another call.
const OTHER_CALL: &str = "This command ID was already used for another call.";

/// A command's receipt: which call it answers, who made it, and a hash of
/// its params.
#[derive(Clone)]
pub(crate) struct Receipt {
    pub(crate) command: CommandId,
    pub(crate) module: &'static str,
    /// The name the receipt is kept under: see
    /// [`kept`](crate::tables::kept).
    pub(crate) kept: &'static str,
    pub(crate) method: String,
    pub(crate) author: Participant,
    /// [`Receipt::hash`] of its params.
    pub(crate) params: String,
    /// Where the command came from (ADR 0190).
    pub(crate) source: Source,
}

impl Receipt {
    /// SHA-256 of the params' JSON with each object's keys sorted, in hex:
    /// the same params hash alike however their fields are ordered.
    pub(crate) fn hash(params: &Value) -> String {
        let mut sorted = params.clone();
        sorted.sort_all_objects();
        format!("{:x}", Sha256::digest(sorted.to_string()))
    }

    /// What its command answers as it arrives, or its run to wait for. Once
    /// nothing answers it, the receipt is written as begun.
    pub(super) fn look(
        &self,
        sql: &Connection,
        runs: Runs,
    ) -> Result<Result<Begun, watch::Receiver<Ended>>, Error> {
        let answered = |answer: Result<Answer, Refusal>| Ok(Ok(Begun::Answered(answer)));
        match self.kept(sql)? {
            Some(Kept::Other) => return answered(Err(Refusal::conflict(OTHER_CALL))),
            Some(Kept::Answered(answer, seq)) if is_kept(&answer) => {
                return answered(answer.map(|value| Answer { value, at: seq }));
            }
            // A passing refusal kept before ADR 0082 is no answer.
            Some(Kept::Answered(..)) => self.forget(sql)?,
            Some(Kept::Begun { written }) => {
                if let Some(run) = lock(&runs).get(&self.command) {
                    return Ok(Err(run.clone()));
                }
                let refusal = unanswered(written);
                self.keep(sql, Err(&refusal))?;
                return answered(Err(refusal));
            }
            None => {}
        }
        self.insert(sql, None)?;
        Ok(Ok(Begun::Run(Running::new(runs, self.clone()))))
    }

    /// Writes the receipt: begun, or answered with `ok` at its place in
    /// the log, if it has one.
    fn insert(&self, sql: &Connection, ok: Option<(&Value, Option<i64>)>) -> Result<(), Error> {
        let (answered, seq) = (ok.is_some(), ok.and_then(|(_, seq)| seq));
        // A receipt is its command: its source names none (ADR 0190).
        let source = Source {
            command: None,
            ..self.source.clone()
        };
        sql.execute(
            "INSERT INTO kernel_receipts
                 (command, module, method, author_kind, author_id, params, answered, ok, seq, at, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                self.command,
                self.kept,
                self.method,
                self.author.kind(),
                self.author.id(),
                self.params,
                answered,
                ok.map(|(value, _)| value.to_string()),
                seq,
                now_ms(),
                serde_json::json!(source).to_string()
            ],
        )?;
        Ok(())
    }

    /// What this command's receipt holds. One for another call, by someone
    /// else or with other params, is [`Kept::Other`]; one kept before
    /// params were hashed matches any.
    pub(super) fn kept(&self, sql: &Connection) -> Result<Option<Kept>, Error> {
        let stored = sql
            .query_row(
                "SELECT module, method, author_kind, author_id, params, answered, ok, refusal, seq,
                        written
                 FROM kernel_receipts WHERE command = ?1",
                params![self.command],
                |row| {
                    Ok(Stored {
                        module: row.get(0)?,
                        method: row.get(1)?,
                        author_kind: row.get(2)?,
                        author_id: row.get(3)?,
                        params: row.get(4)?,
                        answered: row.get(5)?,
                        ok: row.get(6)?,
                        refusal: row.get(7)?,
                        seq: row.get(8)?,
                        written: row.get(9)?,
                    })
                },
            )
            .optional()?;
        let Some(stored) = stored else {
            return Ok(None);
        };
        let author = Participant::from_parts(&stored.author_kind, &stored.author_id);
        let same = stored.module == self.kept
            && stored.method == self.method
            && author == Some(self.author)
            && (stored.params.as_ref()).is_none_or(|params| *params == self.params);
        if !same {
            return Ok(Some(Kept::Other));
        }
        if !stored.answered {
            return Ok(Some(Kept::Begun {
                written: stored.written,
            }));
        }
        let answer = match (stored.ok, stored.refusal) {
            (Some(ok), _) => Ok(serde_json::from_str(&ok)?),
            (None, Some(refusal)) => Err(serde_json::from_str(&refusal)?),
            (None, None) => Ok(Value::Null),
        };
        Ok(Some(Kept::Answered(answer, stored.seq)))
    }

    /// Marks, in the change's transaction, that the command's change was
    /// written, and its place in the log: the last fact it wrote, kept from
    /// an earlier change of the same command when this one wrote none.
    pub(super) fn written(&self, tx: &Tx<'_>) -> Result<(), Error> {
        tx.kernel().execute(
            "UPDATE kernel_receipts SET written = 1, seq = COALESCE(?2, seq)
             WHERE command = ?1 AND answered = 0",
            params![self.command, tx.last_fact()],
        )?;
        Ok(())
    }

    /// Keeps the answer the run ended with, and returns its place in the
    /// log. A passing refusal is not kept: the receipt is forgotten, or,
    /// once the change was written, answers `may_have_run`.
    pub(super) fn settle(
        &self,
        sql: &Connection,
        answer: &Result<Value, Refusal>,
    ) -> Result<Option<i64>, Error> {
        if is_kept(answer) {
            return self.keep(sql, answer.as_ref());
        }
        match self.kept(sql)? {
            Some(Kept::Begun { written: true }) => self.keep(sql, Err(&unanswered(true))),
            _ => self.forget(sql).map(|()| None),
        }
    }

    /// Keeps an answer, from now for [`super::KEPT`], and returns its place in the
    /// log: the last fact its command wrote, or none.
    fn keep(
        &self,
        sql: &Connection,
        answer: Result<&Value, &Refusal>,
    ) -> Result<Option<i64>, Error> {
        let (ok, refusal) = match answer {
            Ok(value) => (Some(value.to_string()), None),
            Err(refusal) => (None, Some(serde_json::to_string(refusal)?)),
        };
        let seq = sql.query_row(
            "UPDATE kernel_receipts SET answered = 1, ok = ?2, refusal = ?3, at = ?4
             WHERE command = ?1
             RETURNING seq",
            params![self.command, ok, refusal, now_ms()],
            |row| row.get(0),
        );
        Ok(seq.optional()?.flatten())
    }

    /// In the transaction of a reaction across scopes
    /// ([`Listener::once`](crate::Listener::once)): whether its command ran
    /// already, and so writes nothing again. Another call under its ID is
    /// refused as `conflict`.
    pub(crate) fn ran(&self, sql: &Connection) -> Result<bool, Error> {
        match self.kept(sql)? {
            None => Ok(false),
            Some(Kept::Other) => Err(Refusal::conflict(OTHER_CALL).into()),
            Some(Kept::Begun { .. } | Kept::Answered(..)) => Ok(true),
        }
    }

    /// Keeps, in that reaction's transaction once it wrote its change, that
    /// its command ran, answered with nothing, at the last fact it wrote.
    pub(crate) fn ran_now(&self, tx: &Tx<'_>) -> Result<(), Error> {
        self.insert(&tx.kernel(), Some((&Value::Null, tx.last_fact())))
    }

    /// Forgets the receipt, so a resend runs.
    fn forget(&self, sql: &Connection) -> Result<(), Error> {
        sql.execute(
            "DELETE FROM kernel_receipts WHERE command = ?1",
            params![self.command],
        )?;
        Ok(())
    }
}

/// A receipt's row.
struct Stored {
    module: String,
    method: String,
    author_kind: String,
    author_id: String,
    params: Option<String>,
    answered: bool,
    ok: Option<String>,
    refusal: Option<String>,
    seq: Option<i64>,
    written: bool,
}
