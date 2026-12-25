//! A log followed: who may follow which, and which of its events they are
//! told. The machine's log holds every Person's and every Project's facts,
//! so of it one who only reads is told what its modules give readers
//! ([`crate::listens`], #3418). Of any log a Person's own facts are told
//! them alone (#3425).

use super::guest_only;
use crate::access::{self, Caller, Held, Right};
use crate::kernel::Kernel;
use crate::listens::Whose;
use crate::project::Project;
use crate::scopes::outside_machine;
use crate::{Code, Event, PersonId, ProjectId, Refusal};
use std::sync::{Arc, Weak};
use std::time::Duration;

/// How often it is asked whether a follower is told an event, and how long
/// apart, where who wrote to their Task cannot be read: a store slow for a
/// moment ends no follow.
const ASKED: usize = 4;
const ASKED_AGAIN: Duration = Duration::from_millis(500);

/// Which events of a log its follower is told: all but another Person's
/// own, and of the machine's one who only reads those its modules give
/// readers. Asked at each event, as a role, or who wrote to an Agent's
/// Task, may change meanwhile.
pub(crate) struct Told {
    /// Whether the log is the machine's.
    machines: bool,
    /// Who follows; an Agent's Task is read again by its pass.
    caller: Caller,
    /// Weak, so a follower its session left behind keeps no Projects.
    kernel: Weak<Kernel>,
}

impl Told {
    /// Refused as `busy` where who wrote to an Agent's Task cannot be read,
    /// asked [`ASKED`] times, or the kernel is gone: whether it is told is
    /// not known then.
    pub(crate) async fn is_told(&self, event: &Event) -> Result<bool, Refusal> {
        let mut asked = 1;
        loop {
            // Held for one ask alone, never over the wait.
            let kernel = self.kernel.upgrade().ok_or_else(access::unread)?;
            let told = self.asked(&kernel, event).await;
            if told.is_ok() || asked == ASKED {
                return told;
            }
            drop(kernel);
            tokio::time::sleep(ASKED_AGAIN).await;
            asked += 1;
        }
    }

    /// [`Told::is_told`], asked once.
    async fn asked(&self, kernel: &Kernel, event: &Event) -> Result<bool, Refusal> {
        let (module, caller) = (event.module.as_str(), &self.caller);
        let own = kernel.owns.get(module);
        let told = match own.map_or(Whose::Everyones, |own| own.whose(event)) {
            Whose::Everyones => true,
            Whose::Persons(person) => is_own(kernel, caller, person).await?,
            Whose::Unread => false,
        };
        if !told || !self.machines {
            return Ok(told);
        }
        let writes = (kernel.members).allows(&caller.participant, Right::Write, false);
        let readers = kernel.readers.get(module);
        Ok(writes.is_ok() || readers.is_some_and(|of| of.hear(event, caller.device)))
    }
}

/// Whether what is `person`'s own is `caller`'s to hear
/// ([`Members::is_own`](access::Members::is_own)). One it is not stays so.
/// Before an Agent hears it, who wrote to its Task is read anew, as one that
/// only follows makes no call that would: `busy` where that fails, also of
/// an Agent whose Task was never read, which is not known as anyone's.
async fn is_own(kernel: &Kernel, caller: &Caller, person: PersonId) -> Result<bool, Refusal> {
    let is_own = || kernel.members.is_own(&caller.participant, person);
    if matches!(is_own(), Ok(false)) {
        return Ok(false);
    }
    if !kernel.learned(caller).await {
        return Err(access::unread());
    }
    match is_own() {
        // Whose it is is not known: no one's own is told it.
        Err(refused) if refused.code == Code::Forbidden => Ok(false),
        told => told,
    }
}

impl Kernel {
    /// The Project `caller` follows, once the Project wall and the access
    /// decision allow it: its log whole, of which a session gives on what
    /// [`Kernel::follow_held`] says its caller is told.
    pub async fn follow(
        &self,
        caller: impl Into<Caller>,
        project: ProjectId,
    ) -> Result<Arc<Project>, Refusal> {
        Ok(self.followed(&caller.into(), project).await?.0)
    }

    /// The Project [`Kernel::follow`] answers, the right its caller follows
    /// it by, as [`Kernel::stream_in`] answers a stream's, and which events
    /// of its log they are told.
    pub(crate) async fn follow_held(
        self: &Arc<Self>,
        caller: Caller,
        project: ProjectId,
    ) -> Result<(Arc<Project>, Held, Told), Refusal> {
        let (project, held) = self.followed(&caller, project).await?;
        let machines = self.machine() == Some(project.id());
        let told = Told {
            machines,
            caller,
            kernel: Arc::downgrade(self),
        };
        Ok((project, held, told))
    }

    async fn followed(
        &self,
        caller: &Caller,
        project: ProjectId,
    ) -> Result<(Arc<Project>, Held), Refusal> {
        guest_only(caller.guest.is_some(), false, "A Project's log")?;
        let project = match &self.machine {
            // Its log holds every Project's Panes: no pass follows it.
            Some(machine) if machine.id() == project => match caller.only {
                Some(_) => return Err(outside_machine()),
                None => machine.clone(),
            },
            _ => {
                access::within(caller.only, Some(project))?;
                self.project(project).await?
            }
        };
        // Reading needs no trust.
        let gate = self.opens(caller, true).await?;
        let held = (self.members).hold(&caller.participant, Right::Read, false, gate)?;
        Ok((project, held))
    }
}
