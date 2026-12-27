//! What a part asks of an installed App for an Agent (ADR 0226): a `call`
//! method of an App installed from a folder, by its name, in the Agent's
//! own Project, by the router's own checks.

use super::ModuleProject;
use crate::methods::Kind;
use crate::module::{Call, Wall};
use crate::{AgentId, Code, Participant, Refusal, Right};
use serde_json::Value;

impl ModuleProject {
    /// Asks `method`, `<app>.<name>`, with `params`, as `agent`: a call
    /// that reads, of an App installed from a folder that is on in this
    /// Project. As the router takes the Agent's own call
    /// ([`Kernel::answer`]): whom it acts for is read first, its right
    /// judged now, the call walled in this Project, seen in the folder
    /// this is seen in, and under no receipt.
    ///
    /// A command, a view, a call that needs more than to read, a method
    /// of a part of Banda's, or of an App that is not on here, is refused
    /// as no method there is, by its name in `unknown`
    /// ([`methods::none`]): an Agent reads those as facts, and Banda runs
    /// nothing that changes by itself. While the Project moves, or an App
    /// is put in another's place, it is refused `busy`, and nothing ran:
    /// it waits for neither, as the call it is asked in may hold them
    /// off. Only `agents` asks so, for what waits on a change in what the
    /// App answers.
    ///
    /// [`Kernel::answer`]: crate::Kernel::answer
    /// [`methods::none`]: crate::methods::none
    pub async fn ask_app(
        &self,
        agent: AgentId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let none = || crate::methods::none(method);
        let (app, rest) = method.split_once('.').ok_or_else(none)?;
        let project = &self.project;
        // As a call the router holds: no module is put in its place, and
        // the Project does not move, while it runs.
        let Ok(_moving) = project.moving.try_read() else {
            let words = "This Project is changing: nothing ran. Try it again.";
            return Err(Refusal::new(Code::Busy, words));
        };
        let module = project.running.installed(app).ok_or_else(none)?;
        let (Some(right @ Right::Read), Some(Kind::Call)) = (module.right(rest), module.kind(rest))
        else {
            return Err(none());
        };
        let by = Participant::Agent(agent);
        if !(self.learns(by).await || project.members().had_one()) {
            return Err(crate::access::unread());
        }
        project.members().allows(&by, right, project.trusted())?;
        // The App's own scope, seen as this one is.
        project.available(module.name())?;
        let scope = ModuleProject {
            module: module.name(),
            taken: None,
            ..self.clone()
        };
        let wall = Wall {
            project: project.id,
            sees_others: project.sees_others(),
        };
        let call = Call::new(by, scope, method.to_owned(), None, Some(wall), None, None);
        let call = match self.machine_projects() {
            Some(projects) => call.reaching(projects),
            None => call,
        };
        module.call(call, rest, params).await
    }
}
