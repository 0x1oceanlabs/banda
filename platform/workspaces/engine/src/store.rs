//! Keeping each device's arrangement in SQLite and emitting its change facts.

use crate::agent::{no_such_pane, seen};
use crate::fact::{Aside, Change, Changed, Fact};
use crate::kept::{load_aside, parsed};
use crate::model::{self, Arrangement, PaneId, Seed};
use crate::{Done, Workspaces, stood};
use banda_kernel::{Call, DeviceId, Error, Participant, Refusal, Tx, Wall};
use rusqlite::OptionalExtension;
use serde::{Serialize, de::DeserializeOwned};

/// How a change's event says it.
#[derive(Clone, Copy)]
pub(crate) enum Say {
    /// The whole arrangement after it.
    Whole,
    /// Only this Pane's new args.
    Args(PaneId),
    /// Only what this Pane said it shows.
    Named(PaneId),
    /// The whole arrangement after it, and what is set aside now.
    Aside,
}

/// Whose arrangement it is: a device's, or with none this machine's own
/// window's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Whose(pub(crate) Option<DeviceId>);

impl Whose {
    /// This machine's own window's.
    pub(crate) const HERE: Whose = Whose(None);

    /// What its row is kept under.
    pub(crate) fn row(self) -> String {
        self.0
            .map_or_else(|| "here".to_owned(), |device| device.to_string())
    }

    /// Whose arrangement the row kept under `row` is; none for a key that
    /// is no device's.
    pub(crate) fn of_row(row: &str) -> Option<Whose> {
        if row == "here" {
            return Some(Whose::HERE);
        }
        row.parse().ok().map(|device| Whose(Some(device)))
    }
}

impl Workspaces {
    /// A change about one thing, which answers nothing of its own.
    pub(crate) async fn done(
        &self,
        call: &Call,
        kind: fn(Changed) -> Fact,
        subject: impl ToString,
        say: Say,
        how: impl FnOnce(&mut Arrangement, &mut Tx<'_>, &Seed) -> Result<(), Error> + Send + 'static,
    ) -> Result<Done, Refusal> {
        let subject = Some(subject.to_string());
        self.change(call, kind, subject, say, how).await?;
        Ok(Done {})
    }

    /// Runs a command on its caller's arrangement, and keeps and says it
    /// when it changed; one no change touched says nothing of it, so the
    /// kernel answers it with no place in the log, unless `how` said a
    /// fact of its own, as `open_pane` says that its Agent asked. What it
    /// makes takes IDs derived from its command's ID, and one whose IDs
    /// the arrangement holds already ran.
    pub(crate) async fn change<T>(
        &self,
        call: &Call,
        kind: fn(Changed) -> Fact,
        subject: Option<String>,
        say: Say,
        how: impl FnOnce(&mut Arrangement, &mut Tx<'_>, &Seed) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Refusal>
    where
        T: Serialize + DeserializeOwned + Send + 'static,
    {
        let changing = Changing::of(call, kind, subject, say)?;
        let whose = self.whose(call);
        call.command(move |tx| {
            let before = begun(tx, whose)?;
            changing.seed.unused(&before)?;
            let aside = load_aside(tx.sql(), whose)?;
            let mut list = before.clone();
            let answer = how(&mut list, tx, &changing.seed)?;
            changing.keep(tx, whose, (&before, &aside), list)?;
            Ok(answer)
        })
        .await
    }
}

/// One command's change of the arrangements: how each that changed is
/// said, and what the command makes by.
pub(crate) struct Changing {
    kind: fn(Changed) -> Fact,
    subject: Option<String>,
    say: Say,
    author: Participant,
    seed: Seed,
}

impl Changing {
    pub(crate) fn of(
        call: &Call,
        kind: fn(Changed) -> Fact,
        subject: Option<String>,
        say: Say,
    ) -> Result<Changing, Refusal> {
        Ok(Changing {
            kind,
            subject,
            say,
            author: call.participant(),
            seed: Seed::of(&call.command_id()?.to_string()),
        })
    }

    /// Keeps `list` as the arrangement of `whose` and says it, when it is
    /// not as it stood `before`.
    pub(crate) fn keep(
        &self,
        tx: &mut Tx<'_>,
        whose: Whose,
        (before, aside): (&Arrangement, &Arrangement),
        list: Arrangement,
    ) -> Result<(), Error> {
        if list == *before {
            return Ok(());
        }
        tx.sql().execute(
            "UPDATE workspaces_arrangements SET workspaces = ?2 WHERE device = ?1",
            [whose.row(), serde_json::to_string(&list)?],
        )?;
        // Where each Pane stands after the change, said before it, so the
        // change is the last event its command is answered at (P1-8).
        let aside_now = load_aside(tx.sql(), whose)?;
        stood::say(
            tx,
            whose.0,
            self.author,
            [before, aside],
            [&list, &aside_now],
        )?;
        let change = match self.say {
            Say::Args(pane) => Change::Args {
                pane,
                args: model::args_of(&list, pane).cloned().unwrap_or_default(),
            },
            Say::Named(pane) => Change::Named {
                pane,
                named: model::named_of(&list, pane).cloned(),
            },
            Say::Whole => Change::Whole { workspaces: list },
            Say::Aside => Change::Aside {
                aside: Aside::of(&aside_now),
                workspaces: list,
            },
        };
        let said = Changed {
            change,
            device: whose.0,
        };
        let subject = self.subject.as_deref();
        tx.say(&(self.kind)(said), subject, self.author)?;
        Ok(())
    }

    /// Runs the command on each of `all` in turn, inside its one change,
    /// and keeps and says each arrangement it changed, with an event of
    /// its own that names its device. One `how` refuses, or whose IDs the
    /// command made already, stays as it was: each answers for itself,
    /// in the order of `all`.
    pub(crate) fn each<T>(
        &self,
        tx: &mut Tx<'_>,
        all: &[(Whose, Arrangement)],
        mut how: impl FnMut(Whose, &mut Arrangement, &Seed) -> Result<T, Refusal>,
    ) -> Result<Vec<Result<T, Refusal>>, Error> {
        let mut answers = Vec::with_capacity(all.len());
        for (whose, before) in all {
            let mut list = before.clone();
            let unused = self.seed.unused(before);
            let answer = unused.and_then(|()| how(*whose, &mut list, &self.seed));
            if answer.is_ok() {
                let aside = load_aside(tx.sql(), *whose)?;
                self.keep(tx, *whose, (before, &aside), list)?;
            }
            answers.push(answer);
        }
        Ok(answers)
    }
}

/// The arrangement of `whose` as a command finds it. A device's first
/// command here makes its row, for what is kept beside the arrangement;
/// one known by another ID now makes none ([`stood::stands`]).
pub(crate) fn begun(tx: &mut Tx<'_>, whose: Whose) -> Result<Arrangement, Error> {
    stood::stands(tx, whose)?;
    let before = load(tx.sql(), whose)?;
    tx.sql().execute(
        "INSERT OR IGNORE INTO workspaces_arrangements (device, workspaces)
         VALUES (?1, ?2)",
        [whose.row(), serde_json::to_string(&before)?],
    )?;
    Ok(before)
}

/// As `all`, for a command: the row of `whose` is made.
pub(crate) fn all_begun(tx: &mut Tx<'_>, whose: Whose) -> Result<Vec<(Whose, Arrangement)>, Error> {
    begun(tx, whose)?;
    all(tx.sql(), whose)
}

/// Every arrangement this engine keeps: the one of `whose` first, then
/// each other one that has a row, by its key. Another's that cannot be
/// read is left out, so it keeps no command from the rest.
pub(crate) fn all(
    sql: &rusqlite::Connection,
    whose: Whose,
) -> Result<Vec<(Whose, Arrangement)>, Error> {
    let mut all = vec![(whose, load(sql, whose)?)];
    let mut rows = sql.prepare(
        "SELECT device, workspaces FROM workspaces_arrangements WHERE device != ?1
         ORDER BY device",
    )?;
    let rows = rows.query_map([whose.row()], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (device, text) = row?;
        if let (Some(other), Ok(list)) = (Whose::of_row(&device), parsed(&text)) {
            all.push((other, list));
        }
    }
    Ok(all)
}

/// The first of `all` that shows `pane` to a caller behind `wall`;
/// refused when none does.
pub(crate) fn anywhere(
    all: &[(Whose, Arrangement)],
    wall: Wall,
    pane: PaneId,
) -> Result<usize, Refusal> {
    (all.iter())
        .position(|(_, list)| seen(list, wall, pane).is_ok())
        .ok_or_else(no_such_pane)
}

/// The arrangement of `whose`. A device that changed nothing here yet has
/// one empty workspace, whose ID is derived from the device's, so it holds
/// from the first read with nothing written.
pub(crate) fn load(sql: &rusqlite::Connection, whose: Whose) -> Result<Arrangement, Error> {
    let text: Option<String> = (sql)
        .query_row(
            "SELECT workspaces FROM workspaces_arrangements WHERE device = ?1",
            [whose.row()],
            |row| row.get(0),
        )
        .optional()?;
    match text {
        Some(text) => parsed(&text),
        None => Ok(model::start_from(&Seed::of(&whose.row()))),
    }
}
