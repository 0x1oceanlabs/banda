//! What comes to a Project from another, on this machine or another of the
//! Person's (ADR 0166, decision 4): by what right it arrives, and how it runs.

use super::{ModuleProject, beside};
use crate::methods::Kind;
use crate::module::{Call, Module, Wall};
use crate::store::Receipt;
use crate::{Arrives, CommandId, DeviceId, Participant, PersonId, ProjectId, Refusal};
use serde_json::Value;
use std::sync::Arc;

/// What comes to a Project from another: `method` of `module`, named
/// without its prefix, by `author`, from the Project `from`, which is on
/// `machine` when that is another machine of the Person's network; a
/// command with its ID, a call with none.
pub(crate) struct Coming<'a> {
    pub(crate) from: ProjectId,
    pub(crate) machine: Option<DeviceId>,
    /// Whose own it reads, where that is not whom its Agent works for now:
    /// who began its Task, as that machine says or for news, or whose turn
    /// wrote the word, as that machine names them first or as it waited.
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

impl ModuleProject {
    /// The way [`ModuleProject::deliver`] and [`ModuleProject::read_everywhere`]
    /// take to `method` in `to`: a command with its ID, a call with none.
    /// `author` stands there by whom it works for as `learned` reads it
    /// ([`ModuleProject::learns`]), refused as `busy` where that fails and
    /// there is or was another member; the module's own news by who began
    /// its Task ([`ModuleProject::news_of`]).
    pub(crate) async fn arrival(
        &self,
        to: ProjectId,
        method: &str,
        (author, whose): (Participant, Option<PersonId>),
        params: &Value,
        command: Option<CommandId>,
        learned: impl Future<Output = bool>,
    ) -> Result<Arrival, Refusal> {
        let from = self.id();
        if to == from {
            return Err(Refusal::invalid("That is the Project it comes from."));
        }
        let projects = (self.machine_projects())
            .ok_or_else(|| Refusal::invalid("This machine reaches no other Project."))?;
        // Held without waiting: the call that delivers holds its own
        // Project's, and two Projects that deliver to each other while
        // both change would each wait for the other.
        let peers = self.machine().peers.as_deref();
        let reached = crate::kernel::reach_carried(&projects, peers, to).await?;
        let news = (self.itself())
            .is_ok_and(|module| module.arrives(method) == crate::Arrives::NewsFromProjects);
        let began = match author {
            Participant::Agent(agent) if news => {
                self.news_of(agent, command.is_none(), learned).await
            }
            // By the name this machine knows them by: `to`'s rows may know
            // no other of theirs. Where none is said, theirs whom it works
            // for as it was read: another's turn may begin on the way.
            _ if learned.await || self.project.members().had_one() => {
                let members = self.project.members();
                let now = || members.acting_for(author.agent()?);
                Ok(whose.or_else(now).map(|whose| members.named(whose)))
            }
            _ => Err(crate::access::unread()),
        };
        let coming = Coming {
            from,
            machine: None,
            began: began.as_ref().ok().copied().flatten(),
            at_most_member: self.at_most_member,
            module: self.module,
            method,
            author,
            params,
            command,
        };
        Ok(arrive(projects, reached, coming)?.judged(began.map(drop)))
    }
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
    // Its module's own news from a Project beside it, or its read of whom to
    // wake, is judged by who began the Task alone, as by the road (#5429): it
    // goes whoever its Agent works for, as an answer is its asker's.
    let news = machine.is_none()
        && matches!(author, Participant::Agent(_))
        && module.arrives(method) == Arrives::NewsFromProjects;
    let allowed = if machine_says {
        Ok(())
    } else {
        crate::access::at_most_member(at_most_member, right, &name).and_then(|()| match news {
            true => Ok(()),
            // Another machine's was judged by the Persons it named.
            false => {
                (there.members()).allows_as(&author, began.filter(|_| machine.is_none()), right)
            }
        })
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
    /// machine named for its Agent judged it ([`Members::judge`]), and so
    /// where whom an Agent of this one works for could not be read. A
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
