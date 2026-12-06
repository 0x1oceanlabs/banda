//! A command a module carries to another Project of this machine
//! (`ModuleProject::deliver`, ADR 0166, decision 6): it arrives once, only
//! at a method that takes it, walled in the Project it reaches, by the
//! rights its author has there. A call that reads there arrives so too,
//! with no receipt (`ModuleProject::read_in`, decision 4).

use banda_kernel::{
    AgentId, Call, CommandId, Kernel, Kind, Module, Participant, PersonId, ProjectId,
    ProjectSummary, Refusal, Right, Scope, decode,
};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Mail: `send` carries its text to `take` in the Project `to`, under the
/// command `id`; `take` keeps what arrives, with where it came from and
/// the Project it is walled in; `keep` takes nothing from elsewhere.
/// `count`, a call, says where it runs; `neighbours`, the other Projects.
#[derive(Clone, Default)]
struct Mail {
    taken: Arc<Mutex<Vec<Value>>>,
}

#[async_trait::async_trait]
impl Module for Mail {
    fn name(&self) -> &'static str {
        "mail"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        match method {
            "send" | "take" | "keep" => Some(Right::Write),
            "count" | "neighbours" => Some(Right::Read),
            _ => None,
        }
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "send" | "take" | "keep" => Some(Kind::Command),
            "count" | "neighbours" => Some(Kind::Call),
            _ => None,
        }
    }

    fn arrives(&self, method: &str) -> bool {
        matches!(method, "take" | "count")
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        match method {
            "send" => {
                let to: ProjectId = decode(params["to"].clone())?;
                let id: Option<CommandId> = decode(params["id"].clone())?;
                let at = params["at"].as_str().unwrap_or("take").to_owned();
                let text = params["text"].clone();
                // Or as someone else, as a module may name the author.
                let author = match params.get("as") {
                    Some(person) => Participant::Person(decode(person.clone())?),
                    None => call.participant(),
                };
                // With no ID, it reads there.
                let params = json!({ "text": text });
                match id {
                    Some(id) => call.project().deliver(to, id, &at, author, params).await,
                    None => call.project().read_in(to, &at, author, params).await,
                }
            }
            "count" => Ok(json!({ "here": call.project().id(), "from": call.delivered_from() })),
            "neighbours" => Ok(json!(call.project().neighbours().await)),
            _ => {
                let taken = json!({
                    "text": params["text"],
                    "from": call.delivered_from(),
                    "here": call.project().id(),
                    "author": call.participant(),
                });
                self.taken.lock().unwrap().push(taken.clone());
                Ok(json!(self.taken.lock().unwrap().len()))
            }
        }
    }
}

/// A module of the machine: with one, a Project reaches the others.
struct Desk;

#[async_trait::async_trait]
impl Module for Desk {
    fn name(&self) -> &'static str {
        "desk"
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<Right> {
        None
    }

    fn kind(&self, _: &str) -> Option<Kind> {
        None
    }

    async fn call(&self, _: Call, _: &str, _: Value) -> Result<Value, Refusal> {
        Ok(Value::Null)
    }
}

async fn open(root: &Path, owner: PersonId, mail: &Mail) -> Arc<Kernel> {
    Kernel::builder(root, root.join(".data"), owner)
        .module(mail.clone())
        .module(Desk)
        .machine(root.join("machine"))
        .open()
        .await
        .unwrap()
}

async fn create(kernel: &Kernel, owner: PersonId, name: &str) -> ProjectSummary {
    let created = kernel
        .call(
            Participant::Person(owner),
            "projects.create",
            None,
            Some(CommandId::new()),
            json!({ "name": name }),
        )
        .await
        .unwrap();
    serde_json::from_value(created).unwrap()
}

async fn send(
    kernel: &Kernel,
    agent: AgentId,
    from: &ProjectSummary,
    params: Value,
) -> Result<Value, Refusal> {
    let caller = banda_kernel::Caller::agent(agent, from.id);
    kernel
        .call(
            caller,
            "mail.send",
            Some(from.id),
            Some(CommandId::new()),
            params,
        )
        .await
}

#[tokio::test]
async fn a_command_carried_to_another_project_arrives_once_walled_there() {
    let root = tempfile::tempdir().unwrap();
    let (owner, agent, mail) = (PersonId::new(), AgentId::new(), Mail::default());
    let kernel = open(root.path(), owner, &mail).await;
    let (here, there) = (
        create(&kernel, owner, "here").await,
        create(&kernel, owner, "there").await,
    );
    let id = CommandId::new();
    let params = json!({ "to": there.id, "id": id, "text": "hello" });
    assert_eq!(
        send(&kernel, agent, &here, params.clone()).await,
        Ok(json!(1))
    );
    // Run again, as an effect cut short is: its receipt there answers.
    assert_eq!(send(&kernel, agent, &here, params).await, Ok(json!(1)));
    let taken = mail.taken.lock().unwrap().clone();
    assert_eq!(
        taken,
        vec![json!({
            "text": "hello",
            "from": here.id,
            "here": there.id,
            "author": Participant::Agent(agent),
        })]
    );
}

#[tokio::test]
async fn only_a_method_that_takes_it_and_another_project_get_a_carried_command() {
    let root = tempfile::tempdir().unwrap();
    let (owner, agent, mail) = (PersonId::new(), AgentId::new(), Mail::default());
    let kernel = open(root.path(), owner, &mail).await;
    let (here, there) = (
        create(&kernel, owner, "here").await,
        create(&kernel, owner, "there").await,
    );
    let to = |project: &ProjectSummary, at: &str| json!({ "to": project.id, "id": CommandId::new(), "text": "x", "at": at });
    let kept = send(&kernel, agent, &here, to(&there, "keep")).await;
    assert_eq!(
        kept.unwrap_err().message,
        "mail.keep takes nothing from another Project."
    );
    let own = send(&kernel, agent, &here, to(&here, "take")).await;
    assert_eq!(
        own.unwrap_err().message,
        "That is the Project it comes from."
    );
    let gone = json!({ "to": ProjectId::new(), "id": CommandId::new(), "text": "x" });
    let gone = send(&kernel, agent, &here, gone).await.unwrap_err();
    assert_eq!(gone.message, "There is no such Project on this computer.");
    // Its author's rights there decide: another Person has none.
    let mut stranger = to(&there, "take");
    stranger["as"] = json!(PersonId::new());
    let refused = send(&kernel, agent, &here, stranger).await.unwrap_err();
    assert_eq!(refused.code, banda_kernel::Code::Forbidden);
    assert!(mail.taken.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_call_reads_in_another_project_of_its_person_with_no_receipt() {
    let root = tempfile::tempdir().unwrap();
    let (owner, agent, mail) = (PersonId::new(), AgentId::new(), Mail::default());
    let kernel = open(root.path(), owner, &mail).await;
    let (here, there) = (
        create(&kernel, owner, "here").await,
        create(&kernel, owner, "there").await,
    );
    let caller = banda_kernel::Caller::agent(agent, here.id);
    let neighbours = kernel.call(caller, "mail.neighbours", Some(here.id), None, Value::Null);
    assert_eq!(neighbours.await, Ok(json!([[there.id, "there"]])));
    let to = |at: &str, id: Option<CommandId>| json!({ "to": there.id, "id": id, "at": at });
    let read = send(&kernel, agent, &here, to("count", None)).await;
    assert_eq!(read, Ok(json!({ "here": there.id, "from": here.id })));
    // `deliver` carries a command, and `read_in` a call: neither the other.
    for (at, id) in [("count", Some(CommandId::new())), ("take", None)] {
        let amiss = send(&kernel, agent, &here, to(at, id)).await.unwrap_err();
        assert_eq!(amiss.code, banda_kernel::Code::Invalid, "{at}");
    }
    assert!(mail.taken.lock().unwrap().is_empty());
}
