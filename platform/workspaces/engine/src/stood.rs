//! Where each Pane stands in a device's arrangement here, said as shared
//! facts after each change (P1-8 of the refactoring plan): what lets go
//! of what a Pane shows hears them, as the terminal does of its shell.
//! A device removed takes its arrangement, and its Panes leave with it;
//! so do those another machine said stand here, as that machine goes.

use super::{Done, Whose, load, load_aside};
use banda_kernel::{
    Call, CommandId, DeviceId, Error, Listener, ModuleProject, Outcome, Participant, ProjectId,
    Refusal, Tx, Undelivered,
};
use banda_tiling::model::{self, Arrangement, PaneId, Shown};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A Pane stands in a device's arrangement here, as it is placed or its
/// kind or args change, shown or set aside.
pub const SHOWN: &str = "pane.shown";

/// A Pane no longer stands in a device's arrangement here as its
/// Project's: it closed, its arrangement was reset, it went with its
/// device, or it shows another Project's now, as beside a Task that moved
/// there. Moved within the arrangement, it stays.
pub const LEFT: &str = "pane.left";

/// The Panes of other machines that stand here as each said it
/// ([`hear`]), each with its last word, so they leave as their machine is
/// removed. By its Project too: a Pane that went to another of this
/// machine's Projects is said to stand in the one and to leave the other,
/// in either order.
pub(crate) const THEIRS: &str = "CREATE TABLE workspaces_theirs (
   machine TEXT NOT NULL,
   device TEXT NOT NULL,
   pane TEXT NOT NULL,
   project TEXT NOT NULL,
   word TEXT NOT NULL,
   PRIMARY KEY (machine, device, pane, project)
)";

/// What `pane.shown` and `pane.left` say: whose arrangement, which Pane,
/// and what it shows; for `pane.left`, what it showed last. `machine` is
/// another machine's, whose arrangement it is, as its key proved it
/// (ADR 0182); none for this machine's own.
#[derive(Serialize)]
struct Stood<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    machine: Option<DeviceId>,
    device: Option<DeviceId>,
    pane: PaneId,
    #[serde(flatten)]
    shows: &'a Shown,
}

/// The kind of the effect that carries a word of where a Pane stands to
/// the machine of its Project ([`Word`]).
pub(crate) const CARRY: &str = "stood.carry";

/// Where a Pane of this machine's arrangement stands, as this machine
/// says it to the machine of the Pane's Project (`workspaces.stood`, ADR
/// 0182): that machine says `pane.shown` or `pane.left` there, for this
/// one. To a Project of this machine it goes nowhere.
#[derive(Clone, Debug, Serialize, Deserialize, ts_rs::TS, schemars::JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Word {
    pub device: Option<DeviceId>,
    pub pane: PaneId,
    pub shows: Shown,
    /// It no longer stands.
    #[serde(default)]
    pub left: bool,
}

/// What the effect [`CARRY`] holds: the word, its Project's, and the
/// command it is delivered under, so a try again runs it once. Read back,
/// the word stays as it was written.
#[derive(Serialize, Deserialize)]
pub(crate) struct Carry<W = serde_json::Value> {
    pub command: CommandId,
    pub to: ProjectId,
    pub word: W,
}

/// How long a word waits for the machine of its Project: as a close that
/// waited on a device did (ADR 0106, decision 4).
pub(crate) const KEPT: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 60 * 60);

/// Carries the word an effect [`CARRY`] holds to the machine of its
/// Project (ADR 0182), said again on any refusal, for [`KEPT`]: while
/// that machine is away or busy. One whose Banda knows no `stood` yet
/// holds it until it is updated (ADR 0183, decision 5). A word to this
/// machine's own Project goes nowhere.
pub(crate) async fn carry(project: ModuleProject, payload: serde_json::Value) -> Outcome {
    let Ok(Carry { command, to, word }) = serde_json::from_value::<Carry>(payload) else {
        return Outcome::Fail("not a word of where a Pane stands".into());
    };
    if project
        .neighbours()
        .await
        .iter()
        .any(|(here, _)| *here == to)
    {
        return Outcome::Done;
    }
    // The receiver names the machine by the key its door proved.
    let machine = Participant::Machine(DeviceId::default());
    match project.deliver(to, command, "stood", machine, word).await {
        Ok(_) => Outcome::Done,
        Err(Undelivered::Held(older)) => Outcome::Held(older),
        Err(Undelivered::Refused(refused)) => Outcome::Retry(refused.message),
    }
}

/// `workspaces.stood`: says `word` of another machine here, as its key
/// proved it, and keeps the Pane while it stands; refused to any other
/// caller.
pub(crate) async fn hear(call: Call, word: Word) -> Result<Done, Refusal> {
    let author = call.participant();
    let (Some(machine), Participant::Machine(_)) = (call.delivered_from_machine(), author) else {
        return Err(Refusal::forbidden(
            "Only another machine says where its Panes stand.",
        ));
    };
    call.command(move |tx| {
        word.say(tx, machine, author)?;
        let (machine, device) = (machine.to_string(), Whose(word.device).row());
        let (pane, project) = (word.pane.to_string(), word.shows.project.to_string());
        tx.sql().execute(
            "DELETE FROM workspaces_theirs
             WHERE machine = ?1 AND device = ?2 AND pane = ?3 AND project = ?4",
            (&machine, &device, &pane, &project),
        )?;
        if !word.left {
            let kept = serde_json::to_string(&word)?;
            tx.sql().execute(
                "INSERT INTO workspaces_theirs (machine, device, pane, project, word)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                (&machine, &device, &pane, &project, &kept),
            )?;
        }
        Ok(())
    })
    .await?;
    Ok(Done {})
}

impl Word {
    /// Says it here, as `machine`'s.
    fn say(&self, tx: &mut Tx<'_>, machine: DeviceId, author: Participant) -> Result<(), Error> {
        let kind = if self.left { LEFT } else { SHOWN };
        let said = Stood {
            machine: Some(machine),
            device: self.device,
            pane: self.pane,
            shows: &self.shows,
        };
        tx.emit(kind, 1, Some(&self.pane.to_string()), author, &said)
            .map(drop)
    }
}

/// Every Pane that stands in the list or in the aside, set aside to come
/// back, with what it shows.
fn standing([list, aside]: [&Arrangement; 2]) -> BTreeMap<PaneId, &Shown> {
    // The list's last, so it wins where a Pane is in both.
    (model::panes(aside).chain(model::panes(list)))
        .map(|pane| (pane.id, &pane.shows))
        .collect()
}

/// Says each Pane of `device`'s arrangement, its list and aside, that
/// stands `after` and did not `before`, or shows another thing, and each
/// that stood and stands no more, or stands as another Project's.
pub(crate) fn say(
    tx: &mut Tx<'_>,
    device: Option<DeviceId>,
    author: Participant,
    before: [&Arrangement; 2],
    after: [&Arrangement; 2],
) -> Result<(), Error> {
    let (stood, stands) = (standing(before), standing(after));
    let mut say = |kind: &str, pane: PaneId, shows: &Shown| {
        let said = Stood {
            machine: None,
            device,
            pane,
            shows,
        };
        tx.emit(kind, 1, Some(&pane.to_string()), author, &said)?;
        // And to the machine of its Project, if another: in order, by Pane
        // and Project, so one machine away holds back no word to another.
        let word = Word {
            device,
            pane,
            shows: shows.clone(),
            left: kind == LEFT,
        };
        let carry = Carry {
            command: CommandId::new(),
            to: shows.project,
            word,
        };
        tx.enqueue(CARRY, &format!("{pane} {}", shows.project), &carry)
    };
    for (pane, shows) in &stands {
        if stood.get(pane) != Some(shows) {
            say(SHOWN, *pane, shows)?;
        }
    }
    for (pane, shows) in &stood {
        if (stands.get(pane)).is_none_or(|now| now.project != shows.project) {
            say(LEFT, *pane, shows)?;
        }
    }
    Ok(())
}

/// Says that each Pane `machine` said stands here left, by `author`, and
/// keeps them no more: that machine is removed, and says nothing again.
fn leave(tx: &mut Tx<'_>, machine: DeviceId, author: Participant) -> Result<(), Error> {
    let words: Vec<String> = (tx.sql())
        .prepare("DELETE FROM workspaces_theirs WHERE machine = ?1 RETURNING word")?
        .query_map([machine.to_string()], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for word in words {
        // One no longer read keeps none of the others, nor the removal.
        match serde_json::from_str::<Word>(&word) {
            Ok(word) => Word { left: true, ..word }.say(tx, machine, author)?,
            Err(error) => {
                tracing::warn!(%error, "a removed machine's Pane was not said to leave");
            }
        }
    }
    Ok(())
}

/// Lets go of what is kept for each device removed, as the devices say it
/// (ADR 0127, decision 3): its arrangement, with its Undo and what is set
/// aside, and what it placed through. Each once, acked in the change
/// that lets go. This machine's own window's is kept under no device's
/// ID, so it never goes. No page is left to follow a removed device's,
/// but each of its Panes is said to leave (`pane.left`), for whoever
/// keeps what they show, as the terminal does. A machine removed is said
/// as a device is, and takes the Panes it said stand here.
pub(crate) async fn forget(mut heard: Listener) {
    loop {
        let removed = match heard.next().await {
            Ok(Some(removed)) => removed,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "the workspaces stopped hearing the devices removed");
                return;
            }
        };
        let Some(project) = heard.project() else {
            return;
        };
        let ack = heard.ack(&removed);
        let device =
            (removed.subject.as_deref()).and_then(|device| device.parse::<DeviceId>().ok());
        let by = removed.author;
        let gone = project.write(move |tx| {
            if let Some(device) = device {
                let whose = Whose(Some(device));
                let before = [load(tx.sql(), whose)?, load_aside(tx.sql(), whose)?];
                say(
                    tx,
                    whose.0,
                    by,
                    [&before[0], &before[1]],
                    [&vec![], &vec![]],
                )?;
                let row = whose.row();
                for kept in ["workspaces_arrangements", "workspaces_placed"] {
                    let gone = format!("DELETE FROM {kept} WHERE device = ?1");
                    tx.sql().execute(&gone, [&row])?;
                }
                leave(tx, device, by)?;
            }
            tx.ack(&ack)
        });
        if let Err(error) = gone.await {
            tracing::warn!(%error, "a removed device's arrangement was not let go");
        }
    }
}
