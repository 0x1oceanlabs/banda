//! An Arc starts a Task of another Project (#4670; Roma, 2026-12-21:
//! «Только Arc», «Arc может выбрать агента»): here, what its engine says
//! of the Arc before it goes ([`reaches`]; `talk::start_in` sends it); there, whom
//! the Task stands as and whether it may start ([`starts_for`]), and the
//! Task written with its first message, in one `asked` ([`start`]).

use super::{Asked, Door, door, from_elsewhere, named};
use crate::model::ThreadId;
use crate::sending::{Start, start_new};
use crate::{rules, sent, starters, store, wakes};
use banda_kernel::{
    Call, Code, Error, Fence, Participant, PersonId, ProjectId, Refusal, Tx, Undelivered,
};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a Task an Arc starts in another Project starts on: a Harness of
/// that machine, as its `tasks` names them (Roma, 2026-12-21: «Arc может
/// выбрать агента»). The rest is that Project's own, as a Task its Person
/// starts there: its mode, its access, its Copy.
#[derive(Clone, Debug, Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct StartIn {
    pub(crate) harness: String,
}

/// Refused unless the call's Agent is an Arc of this Project, trusted, that
/// hears `to` as its row keeps it now, and its Person names not `to` as
/// one whose words they hold or refuse (ADR 0207): what an Arc's engine
/// says of it before it reaches another Project, which trusts it there.
/// `only` tells any other Agent what it may do instead.
pub(crate) async fn reaches(call: &Call, to: ProjectId, only: &str) -> Result<(), Refusal> {
    let (here, agent) = (call.project(), call.participant().agent());
    if !here.trusted() {
        let not = "This Project is not trusted: its Arc reaches no Task of another.";
        return Err(Refusal::forbidden(not));
    }
    // One that is no Agent is no Arc's.
    let (arc, named) = here
        .read(move |sql| {
            let arc = wakes::reading(sql, agent)?;
            let hears = arc
                .map(|arc| starters::hears_project(sql, arc, to))
                .transpose()?;
            Ok((hears, named(sql, to)?))
        })
        .await?;
    match arc {
        None => return Err(Refusal::forbidden(only)),
        Some(false) => {
            let not = "Your Arc does not hear that Project: its Person sets which it hears.";
            return Err(Refusal::forbidden(not));
        }
        Some(true) => {}
    }
    if named {
        let not = "Your Person holds or refuses that Project's words by name: your Arc does not \
                   reach its Tasks.";
        return Err(Refusal::forbidden(not));
    }
    Ok(())
}

/// What an Arc is told of a Task it starts that did not arrive as
/// `undelivered` says, in words of its own: its machine away, or a Banda
/// there from before, which takes no new Task and finds no such Task.
pub(super) fn not_started(undelivered: Undelivered) -> Refusal {
    match undelivered {
        Undelivered::Refused(refused) if refused == banda_kernel::machine_away() => Refusal::new(
            refused.code,
            "That Project's machine is not reachable now: no Task was started there. Ask again \
             when it is on.",
        ),
        Undelivered::Refused(refused) if sent::unsure(&refused) => Refusal::new(
            Code::MayHaveRun,
            "The Task may have started there: look in `tasks` before you ask again.",
        ),
        Undelivered::Refused(refused) if refused.code != Code::NotFound => refused,
        Undelivered::Refused(_) | Undelivered::Held(_) => Refusal::conflict(
            "Banda on that Project's machine is older and starts no Task for an Arc of another \
             Project: update it there.",
        ),
    }
}

/// A Task an Arc of another Project starts here (#4670): the Person it
/// stands as, as a Task they start here does, and its Harness and what
/// that starts it with.
pub struct New {
    pub(crate) person: PersonId,
    pub(crate) harness: String,
    pub(crate) start: Box<Start>,
}

/// Whom the Task `asked` starts here stands as: the Person whose Agent
/// asked, as this machine knows them, who may write here
/// ([`starters::alone`]): it is theirs whose turn runs, though another
/// admin wrote in the Arc, or, where they are the machine's one member, an
/// Agent of another Project not known there, as one that answered it.
/// Its engine said the Agent is an Arc that hears this Project, trusted
/// by its Person ([`reaches`]): it is trusted to, the same Person's.
/// Refused a call not carried from that Project, in a Project not
/// trusted, and as [`may_start`] says, before a Copy is made for it; also
/// where that Person is not known, as on a machine of more than one
/// member: who began the Agent's Task is said there for reads alone.
pub async fn starts_for(call: &Call, asked: &Asked) -> Result<PersonId, Refusal> {
    from_elsewhere(call, Some(asked.asker.place.project))?;
    let here = call.project();
    if !here.trusted() {
        let not = "That Project is not trusted: no Arc of another starts a Task in it.";
        return Err(Refusal::forbidden(not));
    }
    let (name, from, thread) = (here.name(), asked.asker.place.project, asked.thread);
    let trusted = asked.trusted;
    here.read(move |sql| may_start(sql, (from, trusted), thread, &name))
        .await?;
    starters::alone(call).await.map_err(|refused| {
        Refusal::new(
            refused.code,
            format!("No Task was started there: {}", refused.message),
        )
    })
}

/// Refused unless this Project, named `here`, lets in the words of `from`,
/// trusted by its Person or not, as a held word waits only in a Task that
/// has run (`held::hold`); and over `thread`, a Task there is.
fn may_start(
    sql: &Connection,
    (from, trusted): (ProjectId, bool),
    thread: ThreadId,
    here: &str,
) -> Result<(), Error> {
    if door(sql, Some(from), Some(trusted))? != Door::In {
        let why = if trusted {
            "its Person holds or refuses your Project's words"
        } else {
            "it starts one only for a Project its Person trusts"
        };
        return Err(Refusal::forbidden(format!(
            "The Project \"{here}\" starts no Task for yours: {why}."
        ))
        .into());
    }
    if store::thread(sql, thread)?.is_some() {
        return Err(Refusal::conflict("That Task is there already.").into());
    }
    Ok(())
}

/// Writes the Task `asked` starts, `new`, in this Project named `here`,
/// in `fence`, empty, for its message to come in at once, as
/// [`may_start`] lets it now. The Arc's Task is its parent, as an Agent's
/// new Task names its own.
pub(super) fn start(
    tx: &mut Tx<'_>,
    New {
        person,
        harness,
        start,
    }: New,
    asked: &Asked,
    (here, fence): (&str, &Fence),
) -> Result<(), Error> {
    let from = (asked.asker.place.project, asked.trusted);
    may_start(tx.sql(), from, asked.thread, here)?;
    let title = rules::message::title(&asked.text, &[]);
    let of = (asked.thread, title, Some(asked.asker.place.thread));
    let author = Participant::Person(person);
    start_new(tx, author, (harness, &start), of, None, fence)?;
    Ok(())
}
