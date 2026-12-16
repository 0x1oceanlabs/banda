//! A log followed: who may follow which, and which of its events they are
//! told. The machine's log holds every Person's and every Project's facts,
//! so of it one who only reads is told what its modules give readers
//! ([`crate::listens`], #3418).

use super::guest_only;
use crate::access::{self, Caller, Held, Members, Right};
use crate::kernel::Kernel;
use crate::listens::Readers;
use crate::project::Project;
use crate::scopes::outside_machine;
use crate::{DeviceId, Event, Participant, ProjectId, Refusal};
use std::collections::HashMap;
use std::sync::Arc;

/// Which events of a log its follower is told: all, but of the machine's
/// one who only reads those its modules give readers. Asked at each event,
/// as a role may change meanwhile.
pub(crate) struct Told {
    /// Of the machine's log alone.
    readers: Option<Arc<HashMap<&'static str, Readers>>>,
    members: Arc<Members>,
    participant: Participant,
    device: Option<DeviceId>,
}

impl Told {
    pub(crate) fn is_told(&self, event: &Event) -> bool {
        let Some(readers) = &self.readers else {
            return true;
        };
        (self.members.allows(&self.participant, Right::Write, false)).is_ok()
            || (readers.get(event.module.as_str())).is_some_and(|of| of.hear(event, self.device))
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
        Ok(self.follow_held(caller.into(), project).await?.0)
    }

    /// The Project [`Kernel::follow`] answers, the right its caller follows
    /// it by, as [`Kernel::stream_in`] answers a stream's, and which events
    /// of its log they are told.
    pub(crate) async fn follow_held(
        &self,
        caller: Caller,
        project: ProjectId,
    ) -> Result<(Arc<Project>, Held, Told), Refusal> {
        let Caller {
            participant,
            device,
            only,
            guest,
            ..
        } = caller;
        guest_only(guest.is_some(), false, "A Project's log")?;
        let (project, readers) = match &self.machine {
            Some(machine) if machine.id() == project => {
                // Its log holds every Project's Panes: no pass follows it.
                if only.is_some() {
                    return Err(outside_machine());
                }
                (machine.clone(), Some(self.readers.clone()))
            }
            _ => {
                access::within(only, Some(project))?;
                (self.project(project).await?, None)
            }
        };
        // Reading needs no trust.
        let held = self.members.hold(&participant, Right::Read, false)?;
        let told = Told {
            readers,
            members: self.members.clone(),
            participant,
            device,
        };
        Ok((project, held, told))
    }
}
