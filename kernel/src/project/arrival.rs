//! What comes to a Project from another, on this machine or another of the
//! Person's (ADR 0166, decision 4): by what right it arrives, and how it runs.

use super::beside;
use crate::methods::Kind;
use crate::module::{Call, Module, Wall};
use crate::store::Receipt;
use crate::{CommandId, DeviceId, Participant, PersonId, ProjectId, Refusal};
use serde_json::Value;
use std::sync::Arc;

/// What comes to a Project from another: `method` of `module`, named
/// without its prefix, by `author`, from the Project `from`, which is on
/// `machine` when that is another machine of the Person's network; a
/// command with its ID, a call with none.
pub(crate) struct Coming<'a> {
    pub(crate) from: ProjectId,
    pub(crate) machine: Option<DeviceId>,
    /// Who began its Agent's Task, as that machine says.
    pub(crate) began: Option<PersonId>,
    /// It comes from a call that stands as a member at most, and stands
    /// so there too.
    pub(crate) at_most_member: bool,
    pub(crate) module: &'a str,
    pub(crate) method: &'a str,
    pub(crate) author: Participant,
    pub(crate) params: &'a Value,
    pub(crate) command: Option<CommandId>,
}

/// The way of what comes to the Project `reached` holds, of `projects`:
/// only a method its module says arrives so, by `author`'s rights there
/// with no trust, walled there, and saying where it came from.
pub(crate) fn arrive(
    projects: crate::kernel::Projects,
    reached: crate::kernel::Reached,
    coming: Coming<'_>,
) -> Result<Arrival, Refusal> {
    let Coming {
        from,
        machine,
        began,
        at_most_member,
        module: named,
        method,
        author,
        params,
        command,
    } = coming;
    let to = reached.project.id;
    let there = reached.project.clone();
    let module = there.serving(named).ok_or_else(|| {
        Refusal::app_unavailable(format!("{named} does not run in that Project."))
    })?;
    let name = format!("{named}.{method}");
    let (wanted, what) = match command {
        Some(_) => (Kind::Command, "command"),
        None => (Kind::Call, "call"),
    };
    let (Some(right), Some(kind)) = (module.right(method), module.kind(method)) else {
        return Err(Refusal::invalid(format!("There is no {what} \"{name}\".")));
    };
    if kind != wanted {
        return Err(Refusal::invalid(format!("There is no {what} \"{name}\".")));
    }
    let machine_says = crate::access::arrives(module.arrives(method), &author, &name)?;
    let scope = beside(there.clone(), module.name())?.at_most_member(at_most_member);
    let allowed = if machine_says {
        Ok(())
    } else {
        crate::access::at_most_member(at_most_member, right, &name)
            .and_then(|()| there.members().allows(&author, right, false))
    };
    let wall = Wall {
        project: to,
        sees_others: there.sees_others(),
    };
    let receipt = command.map(|command| scope.receipt(command, &name, author, params));
    let call = Call::new(author, scope, name, receipt.clone(), Some(wall), None, None)
        .delivered(from, machine, began)
        .reaching(projects);
    Ok(Arrival {
        reached,
        module,
        allowed,
        call,
        receipt,
    })
}

/// A call [`ModuleProject::arrival`] made in another Project, with what
/// holds that Project while it runs.
pub(crate) struct Arrival {
    reached: crate::kernel::Reached,
    module: Arc<dyn Module>,
    allowed: Result<(), Refusal>,
    call: Call,
    receipt: Option<Receipt>,
}

impl Arrival {
    /// This, refused first where `judged` refuses: so the Persons another
    /// machine named for its Agent judged it ([`Members::judge`]). A
    /// command that ran before still gets its answer, as any refused at
    /// the access rule does.
    ///
    /// [`Members::judge`]: crate::access::Members::judge
    pub(crate) fn judged(mut self, judged: Result<(), Refusal>) -> Arrival {
        self.allowed = judged.and(self.allowed);
        self
    }

    /// Answers the call `method`, named without its module's prefix, by
    /// the access rule, under no receipt.
    pub(crate) async fn read(self, method: &str, params: Value) -> Result<Value, Refusal> {
        let Arrival {
            reached: _held,
            module,
            allowed,
            call,
            ..
        } = self;
        allowed?;
        module.call(call, method, params).await
    }

    /// Runs the command `method`, named without its module's prefix,
    /// under its receipt: once, however often it arrives. `first` is a
    /// refusal that goes before the access rule's, as one past its time.
    pub(crate) async fn run(
        self,
        method: &str,
        params: Value,
        first: Result<(), Refusal>,
    ) -> Result<Value, Refusal> {
        let Arrival {
            reached,
            module,
            allowed,
            call,
            receipt,
        } = self;
        let receipt = receipt.ok_or_else(Refusal::internal)?;
        let run = || async move { module.call(call, method, params).await };
        let store = reached.project.store();
        let answer = store.run_command(receipt, first.and(allowed), run).await;
        answer.map(|answer| answer.value)
    }
}
