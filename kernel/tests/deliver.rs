//! A command a module carries to another Project of this machine
//! (`ModuleProject::deliver`, ADR 0166, decision 6): it arrives once, only
//! at a method that takes it, walled in the Project it reaches, by the
//! rights its author has there. A call that reads there arrives so too,
//! with no receipt (`ModuleProject::read_everywhere`, decision 4).

use banda_kernel::access::GuestFor;
use banda_kernel::{
    AgentId, Call, Code, CommandId, Error, Kernel, Kind, Module, ModuleProject, Participant,
    PersonId, ProjectId, ProjectSummary, Refusal, Right, Scope, decode,
};
use futures::future::BoxFuture;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

mod roles;
use roles::{write_member, write_role};

/// Mail: `send` carries its text to `take` in the Project `to`, under the
/// command `id`, or with `ask` asks the call `at` of `to` alone; `take` keeps what arrives, with where it came from and
/// the Project it is walled in, and `news` the same as news; `keep` takes nothing from elsewhere.
/// `count`, a call, says where it runs, and `who` as whom, as `whom` does
/// as news, the read of whom to wake; `whose` and `to_wake`, the same two, and `own`, a command,
/// say whose own the caller reads; `neighbours`, the other Projects;
/// `gather` reads `at` in every other Project, here and on the other
/// machines. As the engine starts, `starting` says which Project reads
/// `count` everywhere as it opens, and which opens slowly.
#[derive(Clone, Default)]
struct Mail {
    taken: Arc<Mutex<Vec<Value>>>,
    starting: Arc<Mutex<Starting>>,
    tasks: Arc<Mutex<Tasks>>,
    /// Whose turn an Agent works on, where that is not who began its Task.
    turns: Arc<Mutex<BTreeMap<AgentId, PersonId>>>,
    /// Whose own the Agent of each `news` it took reads.
    news: Arc<Mutex<Vec<Option<PersonId>>>>,
    /// Whose turn of the Agent begins as `whose` is read, and is learned.
    next: Arc<Mutex<Option<(AgentId, PersonId)>>>,
    /// How often whom an Agent works for was read.
    asked: Arc<Mutex<usize>>,
}

/// Whom each Agent's Task is for: who began it, then who wrote in it, an
/// Agent's own ID the subject's. `None` in place of them all: that read
/// fails.
type Tasks = BTreeMap<AgentId, Option<Vec<Option<PersonId>>>>;

#[async_trait::async_trait]
impl banda_kernel::Starters for Mail {
    fn module(&self) -> &'static str {
        "mail"
    }

    async fn acts_for(
        &self,
        _: &ModuleProject,
        agent: AgentId,
        _: Option<Uuid>,
    ) -> Result<Option<(Uuid, Vec<Option<PersonId>>, bool)>, Error> {
        *self.asked.lock().unwrap() += 1;
        let task = agent.to_string().parse().unwrap();
        match self.tasks.lock().unwrap().get(&agent) {
            Some(Some(persons)) => {
                let turn = self.turns.lock().unwrap().get(&agent).copied();
                let works_for = turn.or(persons.first().copied().flatten());
                let persons = std::iter::once(works_for).chain(persons.clone());
                Ok(Some((task, persons.collect(), false)))
            }
            Some(None) => Err(Error::Closed),
            None => Ok(None),
        }
    }
}

/// What [`Mail`] does as the engine starts: `reader` reads every Project
/// once it opened, by an Agent, and keeps what it read in `read`; `slow`
/// takes its time to open. The reader first sends to each of `sends`, and
/// keeps how each was `refused`.
#[derive(Default)]
struct Starting {
    reader: Option<ProjectId>,
    slow: Option<(ProjectId, Duration)>,
    read: Option<Value>,
    sends: Vec<ProjectId>,
    refused: Vec<Refusal>,
}

/// What `read_everywhere` read here, as JSON: the answers, and which gave
/// none.
fn read_here(read: banda_kernel::ReadEverywhere) -> Value {
    json!({ "here": read.here, "unanswered": read.unanswered })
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
            "send" | "take" | "own" | "news" | "keep" | "stood" | "peek" => Some(Right::Write),
            "count" | "neighbours" | "gather" | "who" | "whom" | "whose" | "changes"
            | "to_wake" => Some(Right::Read),
            _ => None,
        }
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "send" | "take" | "own" | "news" | "keep" | "stood" => Some(Kind::Command),
            "count" | "neighbours" | "gather" | "who" | "whom" | "whose" | "changes"
            | "to_wake" | "peek" => Some(Kind::Call),
            _ => None,
        }
    }

    fn arrives(&self, method: &str) -> banda_kernel::Arrives {
        match method {
            "take" | "own" | "count" | "who" | "whose" | "changes" | "peek" => {
                banda_kernel::Arrives::FromProjects
            }
            "news" | "whom" | "to_wake" => banda_kernel::Arrives::NewsFromProjects,
            "stood" => banda_kernel::Arrives::FromMachines,
            _ => banda_kernel::Arrives::Not,
        }
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), banda_kernel::Error> {
        let (reader, slow) = {
            let starting = self.starting.lock().unwrap();
            (starting.reader, starting.slow)
        };
        let id = project.id();
        if reader == Some(id) {
            // As an effect does: apart from the opening it waits for.
            let starting = self.starting.clone();
            tokio::spawn(async move {
                let agent = Participant::Agent(AgentId::new());
                let sends = std::mem::take(&mut starting.lock().unwrap().sends);
                for to in sends {
                    let sent =
                        project.deliver(to, CommandId::new(), "take", agent, None, Value::Null);
                    if let Err(banda_kernel::Undelivered::Refused(refused)) = sent.await {
                        starting.lock().unwrap().refused.push(refused);
                    }
                }
                let read = project.read_everywhere("count", agent, Value::Null).await;
                starting.lock().unwrap().read = Some(read_here(read));
            });
        }
        if let Some((_, took)) = slow.filter(|(slow, _)| *slow == id) {
            tokio::time::sleep(took).await;
        }
        Ok(())
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        match method {
            "send" => {
                let to: ProjectId = decode(params["to"].clone())?;
                let id: Option<CommandId> = decode(params["id"].clone())?;
                let at = params["at"].as_str().unwrap_or("take").to_owned();
                let text = params["text"].clone();
                // Or as someone else, as a module may name the author.
                let author = match (params.get("as"), params.get("as_machine")) {
                    (Some(person), _) => Participant::Person(decode(person.clone())?),
                    (_, Some(machine)) => Participant::Machine(decode(machine.clone())?),
                    _ => match params.get("as_agent") {
                        Some(agent) => Participant::Agent(decode(agent.clone())?),
                        None => call.participant(),
                    },
                };
                // With no ID, it reads every other Project of this machine,
                // or asks `to` alone.
                let ask = params["ask"] == json!(true);
                // Or says which Projects gave no answer too.
                let whole = params["whole"] == json!(true);
                // Or how many other machines did, and why none was asked.
                let machines = params["machines"] == json!(true);
                // Or of one that waited, whose it is.
                let whose: Option<PersonId> = decode(params["whose"].clone())?;
                let params = json!({ "text": text });
                match id {
                    Some(id) => Ok(call
                        .project()
                        .deliver(to, id, &at, author, whose, params)
                        .await?),
                    None if ask => call.project().ask(to, &at, author, params).await,
                    None => {
                        let read = call.project().read_everywhere(&at, author, params).await;
                        Ok(if machines {
                            let (asked, shut) = match read.elsewhere {
                                Ok(asked) => (asked, None),
                                Err(shut) => (Vec::new(), Some(shut.code)),
                            };
                            let said: Vec<_> = asked.iter().map(|one| &one.read).collect();
                            let asked = asked.len();
                            json!({
                                "here": read.here, "elsewhere": asked, "said": said, "shut": shut,
                            })
                        } else if whole {
                            read_here(read)
                        } else {
                            json!(read.here)
                        })
                    }
                }
            }
            "count" => Ok(json!({ "here": call.project().id(), "from": call.delivered_from() })),
            "neighbours" => Ok(json!(call.project().neighbours().await)),
            "who" | "whom" | "peek" => Ok(json!(call.participant())),
            "whose" | "own" | "to_wake" => {
                let next = self.next.lock().unwrap().take();
                if let Some(((agent, now), from)) = next.zip(call.delivered_from()) {
                    self.turns.lock().unwrap().insert(agent, now);
                    let agent = Participant::Agent(agent);
                    let read = call.project().ask(from, "whose", agent, Value::Null);
                    assert_eq!(read.await, Ok(json!(now)));
                }
                Ok(json!(call.own(Right::Read).await.ok()))
            }
            "changes" => Ok(json!(call.own(Right::Write).await.ok())),
            "gather" => {
                let at = params["at"].as_str().unwrap_or("count").to_owned();
                let read = (call.project()).read_everywhere(&at, call.participant(), Value::Null);
                let read = read
                    .await
                    .elsewhere
                    .into_iter()
                    .flatten()
                    .flat_map(|one| one.read);
                Ok(json!(read.flatten().collect::<Vec<_>>()))
            }
            _ => {
                let taken = json!({
                    "text": params["text"],
                    "from": call.delivered_from(),
                    "here": call.project().id(),
                    "author": call.participant(),
                });
                if method == "news" {
                    let whose = call.own(Right::Read).await.ok();
                    self.news.lock().unwrap().push(whose);
                }
                self.taken.lock().unwrap().push(taken.clone());
                Ok(json!(self.taken.lock().unwrap().len()))
            }
        }
    }
}

/// A module of the machine: with one, a Project reaches the others.
/// `desk.say` says `desk.stood` in the machine's own name to the machine
/// that has the Project `to`, which answers where it ran and as whom.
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

    fn right(&self, method: &str) -> Option<Right> {
        matches!(method, "say" | "stood").then_some(Right::Write)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        matches!(method, "say" | "stood").then_some(Kind::Command)
    }

    fn arrives(&self, method: &str) -> banda_kernel::Arrives {
        match method {
            "stood" => banda_kernel::Arrives::FromMachines,
            _ => banda_kernel::Arrives::Not,
        }
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        match method {
            "say" => {
                let to: ProjectId = decode(params["to"].clone())?;
                let machine = Participant::Machine(banda_kernel::DeviceId::new());
                let said =
                    call.project()
                        .deliver(to, CommandId::new(), "stood", machine, None, json!({}));
                Ok(said.await?)
            }
            "stood" => Ok(json!({
                "here": call.project().id(),
                "author": call.participant(),
                "machine": call.delivered_from_machine(),
            })),
            _ => Ok(Value::Null),
        }
    }
}

async fn open(root: &Path, owner: PersonId, mail: &Mail) -> Arc<Kernel> {
    builder(root, owner, mail).open().await.unwrap()
}

fn builder(root: &Path, owner: PersonId, mail: &Mail) -> banda_kernel::KernelBuilder {
    Kernel::builder(root, root.join(".data"), owner)
        .module(mail.clone())
        .module(Desk)
        .starters(mail.clone())
        .machine(root.join("machine"))
        .sealer(NoFiles)
}

/// A sealer that seals and opens no file: a machine that hands its
/// Projects on by its host key alone.
struct NoFiles;

impl banda_kernel::Sealer for NoFiles {
    fn seal(
        &self,
        _: PersonId,
        _: &[PersonId],
        _: Box<dyn std::io::Write + Send>,
    ) -> Result<Box<dyn banda_kernel::Sealing>, Refusal> {
        Err(Refusal::invalid("No files here."))
    }

    fn host_key(&self) -> String {
        "host-here".into()
    }

    fn open(
        &self,
        _: Box<dyn std::io::Read + Send>,
        _: &banda_kernel::Opening,
    ) -> Result<Box<dyn std::io::Read + Send>, Refusal> {
        Err(Refusal::invalid("No files here."))
    }

    fn wrapped(
        &self,
        _: Box<dyn std::io::Read + Send>,
    ) -> Result<Vec<banda_kernel::Wrapped>, Refusal> {
        Err(Refusal::invalid("No files here."))
    }

    fn machine_key(&self) -> Result<String, Refusal> {
        Err(Refusal::invalid("No files here."))
    }

    fn seal_to(
        &self,
        _: &str,
        _: Box<dyn std::io::Write + Send>,
    ) -> Result<Box<dyn banda_kernel::Sealing>, Refusal> {
        Err(Refusal::invalid("No files here."))
    }
}

/// Drops `kernel` and waits until nothing holds the Projects under
/// `root`: an effect still running lets go a moment later.
async fn let_go(kernel: Arc<Kernel>, root: &Path) {
    drop(kernel);
    let data = root.join(".data").join("projects");
    let locks: Vec<_> = (std::fs::read_dir(data).unwrap().flatten())
        .map(|entry| entry.path().join("project.lock"))
        .collect();
    let free = |lock: &std::path::PathBuf| {
        std::fs::File::open(lock).is_ok_and(|file| file.try_lock().is_ok()) || !lock.exists()
    };
    for _ in 0..500 {
        if locks.iter().all(free) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("a Project was never let go");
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
    assert_eq!(read, Ok(json!([{ "here": there.id, "from": here.id }])));
    // `deliver` carries a command, and `read_everywhere` a call: neither
    // the other.
    let amiss = send(&kernel, agent, &here, to("count", Some(CommandId::new()))).await;
    assert_eq!(amiss.unwrap_err().code, banda_kernel::Code::Invalid);
    // A Project that refuses gives null in its place, so the reader knows.
    let amiss = send(&kernel, agent, &here, to("take", None)).await;
    assert_eq!(amiss, Ok(json!([null])));
    assert!(mail.taken.lock().unwrap().is_empty());
}

/// Whom an Agent works for is read once for all the Projects its call
/// reads, and not where there is no other (#5369).
#[tokio::test]
async fn a_read_of_every_project_asks_once_whom_its_agent_works_for() {
    let root = tempfile::tempdir().unwrap();
    let (owner, agent, mail) = (PersonId::new(), AgentId::new(), Mail::default());
    let kernel = open(root.path(), owner, &mail).await;
    let here = create(&kernel, owner, "here").await;
    let reads = async || {
        *mail.asked.lock().unwrap() = 0;
        let read = send(
            &kernel,
            agent,
            &here,
            json!({ "to": here.id, "at": "count" }),
        )
        .await;
        let read = read.unwrap().as_array().unwrap().len();
        (read, *mail.asked.lock().unwrap())
    };
    assert_eq!(reads().await, (0, 0));
    create(&kernel, owner, "there").await;
    create(&kernel, owner, "beside").await;
    assert_eq!(reads().await, (2, 1));
}

/// A read of every Project waits for this machine's first opening to end,
/// within its bound, and says which Projects gave no answer: one whose
/// folder is missing, and one not open yet when the bound ran out
/// (#3186).
#[tokio::test]
async fn a_read_of_every_project_waits_for_the_first_opening_and_names_who_gave_none() {
    let root = tempfile::tempdir().unwrap();
    let (owner, mail) = (PersonId::new(), Mail::default());
    let kernel = open(root.path(), owner, &mail).await;
    let mut made = Vec::new();
    for name in ["one", "two", "three"] {
        made.push(create(&kernel, owner, name).await);
    }
    // The engine opens its Projects in the order of their IDs.
    made.sort_by_key(|project| project.id.to_string());
    let [reader, slow, gone] = [0, 1, 2].map(|at| made[at].id);
    let_go(kernel, root.path()).await;
    std::fs::remove_dir_all(&made[2].folder).unwrap();
    let start = |took: Duration| {
        let mut starting = mail.starting.lock().unwrap();
        *starting = Starting {
            reader: Some(reader),
            slow: Some((slow, took)),
            ..Starting::default()
        };
    };
    let read = || async {
        for _ in 0..1000 {
            if let Some(read) = mail.starting.lock().unwrap().read.take() {
                return read;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the read as the engine started never ended");
    };

    // A Project slow to open is read once it opened.
    start(Duration::from_millis(300));
    let kernel = open(root.path(), owner, &mail).await;
    let answered = json!({ "here": slow, "from": reader });
    let want = json!({ "here": [answered, null], "unanswered": [gone] });
    assert_eq!(read().await, want);
    let_go(kernel, root.path()).await;

    // One that opens past the bound gave none.
    start(Duration::from_secs(2));
    let kernel = open(root.path(), owner, &mail).await;
    let read = read().await;
    assert_eq!(read["here"], json!([null, null]));
    let unanswered: BTreeSet<ProjectId> = decode(read["unanswered"].clone()).unwrap();
    assert_eq!(unanswered, BTreeSet::from([slow, gone]));
    drop(kernel);
}

/// What is sent to a Project this machine has and has not opened yet, as it
/// starts, is refused for now: only one it does not have is final (#4952).
#[tokio::test]
async fn a_command_to_a_project_not_opened_yet_is_refused_for_now() {
    let root = tempfile::tempdir().unwrap();
    let (owner, mail) = (PersonId::new(), Mail::default());
    let kernel = open(root.path(), owner, &mail).await;
    let mut made = Vec::new();
    for name in ["one", "two"] {
        made.push(create(&kernel, owner, name).await.id);
    }
    made.sort_by_key(ToString::to_string);
    let_go(kernel, root.path()).await;
    let gone = ProjectId::new();
    *mail.starting.lock().unwrap() = Starting {
        reader: Some(made[0]),
        slow: Some((made[1], Duration::from_millis(300))),
        sends: vec![made[1], gone],
        ..Starting::default()
    };
    let _kernel = open(root.path(), owner, &mail).await;
    for _ in 0..1000 {
        if mail.starting.lock().unwrap().refused.len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let refused = std::mem::take(&mut mail.starting.lock().unwrap().refused);
    assert_eq!(refused[0].code, banda_kernel::Code::AppUnavailable);
    assert!(!refused[0].code.is_final(), "{refused:?}");
    assert_eq!(refused[1], banda_kernel::no_project());
}

/// A Project handed on to another machine is not read here, nor named a
/// neighbour: its new host answers for it (#3186).
#[tokio::test]
async fn a_project_handed_on_is_read_only_where_it_went() {
    let root = tempfile::tempdir().unwrap();
    let (owner, agent, mail) = (PersonId::new(), AgentId::new(), Mail::default());
    let kernel = open(root.path(), owner, &mail).await;
    let (here, there) = (
        create(&kernel, owner, "here").await,
        create(&kernel, owner, "there").await,
    );
    let person = Participant::Person(owner);
    let handed = kernel.hand_off(there.id, "host-mac".into(), "mac".into(), person);
    handed.await.unwrap();
    let read = json!({ "to": there.id, "at": "count", "whole": true });
    let read = send(&kernel, agent, &here, read).await;
    assert_eq!(read, Ok(json!({ "here": [], "unanswered": [] })));
    let caller = banda_kernel::Caller::agent(agent, here.id);
    let neighbours = kernel.call(caller, "mail.neighbours", Some(here.id), None, Value::Null);
    assert_eq!(neighbours.await, Ok(json!([])));
}

#[tokio::test]
async fn an_agent_asks_one_other_project_a_call_that_arrives_so_and_nothing_else() {
    let root = tempfile::tempdir().unwrap();
    let (owner, agent, mail) = (PersonId::new(), AgentId::new(), Mail::default());
    let kernel = open(root.path(), owner, &mail).await;
    let (here, there) = (
        create(&kernel, owner, "here").await,
        create(&kernel, owner, "there").await,
    );
    let ask = |at: &str| json!({ "to": there.id, "at": at, "ask": true });
    let read = send(&kernel, agent, &here, ask("count")).await;
    assert_eq!(read, Ok(json!({ "here": there.id, "from": here.id })));
    // As the Agent there, never its Person nor the machine's owner.
    let who = send(&kernel, agent, &here, ask("who")).await;
    assert_eq!(who, Ok(json!(Participant::Agent(agent))));
    // Only a call its module says arrives from Projects.
    let unmarked = send(&kernel, agent, &here, ask("neighbours")).await;
    assert_eq!(
        unmarked.unwrap_err().message,
        "mail.neighbours takes nothing from another Project."
    );
    let command = send(&kernel, agent, &here, ask("take")).await;
    assert_eq!(
        command.unwrap_err().message,
        "There is no call \"mail.take\"."
    );
    // A call that needs more than Read is never asked so (ADR 0166,
    // decision 6, amended 2026-12-11): every role reads, and no more.
    let more = send(&kernel, agent, &here, ask("peek")).await.unwrap_err();
    assert_eq!(more.code, banda_kernel::Code::Forbidden, "{more:?}");
    assert!(more.message.contains("needs more than Read"), "{more:?}");
    // Never the Project it comes from, and an Agent's alone.
    let mut own = ask("count");
    own["to"] = json!(here.id);
    let own = send(&kernel, agent, &here, own).await.unwrap_err();
    assert_eq!(own.message, "That is the Project it comes from.");
    let mut person = ask("count");
    person["as"] = json!(owner);
    let person = send(&kernel, agent, &here, person).await.unwrap_err();
    assert_eq!(person.code, banda_kernel::Code::Forbidden);
}

/// The road between two kernels of one test: what one brings runs in
/// the other, as a machine of the network that came to its door by the
/// device `as_device`. It keeps what it was asked to bring.
struct Road {
    to: Arc<Kernel>,
    owner: PersonId,
    nowhere: ProjectId,
    as_device: banda_kernel::DeviceId,
    brought: Arc<Mutex<Vec<ProjectId>>>,
    /// The newest protocol the other machine speaks: what needs a newer
    /// one is not brought to it.
    speaks: u32,
}

impl Road {
    /// Comes to the other kernel's door as a machine of the network, and
    /// calls `method` there, carried from `carried`.
    async fn door(
        &self,
        method: &str,
        to: Option<ProjectId>,
        command: Option<CommandId>,
        carried: banda_kernel::Carried,
        params: Value,
    ) -> Result<Value, Refusal> {
        let caller = banda_kernel::Caller {
            carried: Some(carried),
            ..banda_kernel::Caller::from(Participant::Person(self.owner))
                .on(self.as_device)
                .as_guest(self.nowhere, GuestFor::Network)
        };
        let answer = self
            .to
            .answer_in(caller, method, to, None, command, None, params);
        answer.await.map(|answer| answer.value)
    }
}

#[async_trait::async_trait]
impl banda_kernel::Machines for Road {
    async fn bring(
        &self,
        bring: banda_kernel::Bring,
        speaks: u32,
    ) -> Result<Value, banda_kernel::NotBrought> {
        if speaks > self.speaks {
            return Err(Refusal::forbidden(OLDER).into());
        }
        self.brought.lock().unwrap().push(bring.to);
        let (to, command) = (Some(bring.to), bring.command);
        let brought = self.door(&bring.method, to, command, bring.carried, bring.params);
        Ok(brought.await?)
    }

    async fn gather(
        &self,
        gather: banda_kernel::Gather,
        speaks: u32,
    ) -> Vec<banda_kernel::Gathered> {
        let read = if speaks > self.speaks {
            None
        } else {
            let read = self.door(&gather.method, None, None, gather.carried, gather.params);
            match read.await {
                Ok(Value::Array(read)) => Some(read),
                _ => None,
            }
        };
        let machine = "mac".to_owned();
        vec![banda_kernel::Gathered { machine, read }]
    }
}

/// What another machine carries for `author` of `from`, naming `persons`,
/// as it says it on the wire.
fn carried(from: ProjectId, author: AgentId, persons: &[PersonId]) -> banda_kernel::Carried {
    let said = json!({ "from": from, "author": author, "persons": persons });
    serde_json::from_value(said).unwrap()
}

/// Whom the Agent `agent` of `from` reads as on the other machines, by
/// the read of whom to wake.
async fn whom(kernel: &Kernel, from: ProjectId, agent: AgentId) -> Result<Value, Refusal> {
    let caller = banda_kernel::Caller::agent(agent, from);
    let params = json!({ "at": "whom" });
    (kernel.call(caller, "mail.gather", Some(from), None, params)).await
}

/// What the road says of a word for a machine whose Banda is older.
const OLDER: &str = "Banda on mac is older.";

/// The newest protocol this build speaks.
const NEWEST: u32 = banda_kernel::devices::PROTOCOLS.max;

#[tokio::test]
async fn a_command_for_a_project_of_another_machine_goes_by_the_road_and_its_answer_back_to_it() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, agent) = (PersonId::new(), AgentId::new());
    let (mail_arc, mail_mac) = (Mail::default(), Mail::default());
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let here = create(&on_arc, owner, "here").await;
    let there = create(&on_mac, owner, "there").await;
    let (arc_device, mac_device) = (banda_kernel::DeviceId::new(), banda_kernel::DeviceId::new());
    let road = |to: &Arc<Kernel>, as_device| Road {
        to: to.clone(),
        owner,
        nowhere: ProjectId::new(),
        as_device,
        brought: Default::default(),
        speaks: NEWEST,
    };
    let (to_mac, to_arc) = (road(&on_mac, arc_device), road(&on_arc, mac_device));
    let (went, came) = (to_mac.brought.clone(), to_arc.brought.clone());
    on_arc.reaches(Arc::new(to_mac));
    on_mac.reaches(Arc::new(to_arc));

    // arc has no such Project: an Agent's command goes by the road, and
    // runs on the Mac as that Agent's, from arc's Project, once.
    let id = CommandId::new();
    let params = json!({ "to": there.id, "id": id, "text": "hello" });
    assert_eq!(
        send(&on_arc, agent, &here, params.clone()).await,
        Ok(json!(1))
    );
    assert_eq!(send(&on_arc, agent, &here, params).await, Ok(json!(1)));
    assert_eq!(
        *mail_mac.taken.lock().unwrap(),
        vec![json!({
            "text": "hello",
            "from": here.id,
            "here": there.id,
            "author": Participant::Agent(agent),
        })]
    );
    assert_eq!(*went.lock().unwrap(), vec![there.id, there.id]);

    // What the Mac's Project answers goes back by the road too.
    let back = json!({ "to": here.id, "id": CommandId::new(), "text": "hi" });
    assert_eq!(send(&on_mac, agent, &there, back).await, Ok(json!(1)));
    assert_eq!(*came.lock().unwrap(), vec![here.id]);
    assert_eq!(mail_arc.taken.lock().unwrap()[0]["from"], json!(there.id));

    // A Person's word goes to no other machine: there is no such Project.
    let person = json!({ "to": there.id, "id": CommandId::new(), "text": "x", "as": owner });
    let refused = send(&on_arc, agent, &here, person).await.unwrap_err();
    assert_eq!(refused.code, banda_kernel::Code::NotFound, "{refused:?}");

    // An Agent's call asked of the Mac's Project alone goes by the road
    // too, and reads there as a call: only one that arrives so.
    let ask = |at: &str| json!({ "to": there.id, "at": at, "ask": true });
    let read = send(&on_arc, agent, &here, ask("count")).await;
    assert_eq!(read, Ok(json!({ "here": there.id, "from": here.id })));
    let who = send(&on_arc, agent, &here, ask("who")).await;
    assert_eq!(
        who,
        Ok(json!(Participant::Agent(agent))),
        "the Agent's there too"
    );
    let more = send(&on_arc, agent, &here, ask("peek")).await.unwrap_err();
    assert!(more.message.contains("needs more than Read"), "{more:?}");
    // The Mac holds it too, from an engine that asks it anyway; and a
    // device that is no machine of the network reaches no call there.
    let carried = || carried(here.id, agent, &[]);
    let at_door = |of: GuestFor, method: &'static str| {
        let caller = banda_kernel::Caller {
            carried: Some(carried()),
            ..banda_kernel::Caller::from(Participant::Person(owner))
                .on(arc_device)
                .as_guest(ProjectId::new(), of)
        };
        let to = Some(there.id);
        on_mac.answer_in(caller, method, to, None, None, None, json!({}))
    };
    let more = at_door(GuestFor::Network, "mail.peek").await.unwrap_err();
    assert!(more.message.contains("needs more than Read"), "{more:?}");
    let outside = at_door(GuestFor::Module, "mail.count").await.unwrap_err();
    assert_eq!(
        outside.message,
        "Only a machine of the Person's network brings a command of its Projects."
    );
    let unmarked = send(&on_arc, agent, &here, ask("neighbours")).await;
    assert_eq!(
        unmarked.unwrap_err().message,
        "mail.neighbours takes nothing from another Project."
    );
    assert_eq!(
        mail_mac.taken.lock().unwrap().len(),
        1,
        "a call took nothing"
    );
}

/// An Agent whose Task another member began or wrote in reaches the
/// owner's other machines only as the Persons its Task is for, which
/// each judges by its own members: where one of them is no member, it is
/// refused there (ADR 0179, decision 10; ADR 0166, decision 6, amended
/// 2026-12-22). One whose Task's beginner is not known reaches none of
/// them. News goes back whoever's it is, and the read of whom to wake is
/// for who began the Task alone, where that is known (#5302); whom it acts
/// for is read as it goes, with no call of the Agent's before it.
#[tokio::test]
async fn only_an_agent_of_the_owner_s_own_task_reaches_the_owner_s_other_machines() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, ann) = (PersonId::new(), PersonId::new());
    let (mail_arc, mail_mac) = (Mail::default(), Mail::default());
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let here = create(&on_arc, owner, "here").await;
    let beside = create(&on_arc, owner, "beside").await;
    let there = create(&on_mac, owner, "there").await;
    reaching(&on_arc, &on_mac, owner, NEWEST);
    let one = |persons: Option<Vec<Option<PersonId>>>| {
        let agent = AgentId::new();
        mail_arc.tasks.lock().unwrap().insert(agent, persons);
        agent
    };
    let owners = one(Some(vec![Some(owner)]));
    let answered = one(Some(vec![Some(owner), None]));
    let anns = one(Some(vec![Some(ann)]));
    let shared = one(Some(vec![Some(owner), Some(ann)]));
    let nameless = one(Some(vec![None]));
    let unread = one(None);
    let of_no_task = AgentId::new();
    let take = |to: ProjectId, at: &str| json!({ "to": to, "id": CommandId::new(), "at": at, "text": "x" });
    let ask = json!({ "to": there.id, "at": "count", "ask": true });
    let everywhere = json!({ "to": there.id, "at": "count", "machines": true });

    // One member: whoever is not known is the owner's, and an Agent of
    // one who is a member no more is not. One that could not be read may
    // be either, and is tried again.
    for agent in [owners, answered, nameless, of_no_task] {
        let went = send(&on_arc, agent, &here, take(there.id, "take")).await;
        assert!(went.is_ok(), "{went:?}");
    }
    // Ann is no member of the Mac, which judges her there.
    let gone = send(&on_arc, anns, &here, take(there.id, "take")).await;
    let gone = gone.unwrap_err();
    assert_eq!(gone.message, NO_MEMBER, "{gone:?}");
    let busy = send(&on_arc, unread, &here, take(there.id, "take")).await;
    assert_eq!(busy.unwrap_err().code, Code::Busy);

    // Ann is a member of arc alone. Nothing was learned since it opened.
    let_go(on_arc, arc.path()).await;
    write_role(&arc.path().join("machine"), owner, ann, json!("member"));
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    reaching(&on_arc, &on_mac, owner, NEWEST);
    let before = mail_mac.taken.lock().unwrap().len();
    for agent in [owners, answered] {
        let went = send(&on_arc, agent, &here, take(there.id, "take")).await;
        assert!(went.is_ok(), "{went:?}");
        let read = send(&on_arc, agent, &here, ask.clone()).await;
        assert_eq!(read, Ok(json!({ "here": there.id, "from": here.id })));
        let read = send(&on_arc, agent, &here, everywhere.clone())
            .await
            .unwrap();
        assert_eq!(read["elsewhere"], 1, "{read}");
        assert!(read["shut"].is_null(), "{read}");
    }
    assert_eq!(mail_mac.taken.lock().unwrap().len(), before + 2);
    // Ann's Agent goes as Ann, and the Mac, where she is no one,
    // refuses it; what one there asked for goes back to it all the same.
    for agent in [anns, shared] {
        let refused = send(&on_arc, agent, &here, take(there.id, "take")).await;
        assert_eq!(refused.unwrap_err().message, NO_MEMBER);
        let asked = send(&on_arc, agent, &here, ask.clone()).await;
        assert_eq!(asked.unwrap_err().message, NO_MEMBER);
        let read = send(&on_arc, agent, &here, everywhere.clone())
            .await
            .unwrap();
        assert_eq!(read["here"].as_array().unwrap().len(), 1, "{read}");
        assert!(read["shut"].is_null(), "{read}");
        let news = send(&on_arc, agent, &here, take(there.id, "news")).await;
        assert!(news.is_ok(), "{news:?}");
        // Whom to wake is read for the owner, who began the one, whoever
        // wrote in it; for Ann there is no one there to read for.
        let read = whom(&on_arc, here.id, agent).await;
        let there = [json!(Participant::Agent(agent))];
        let there = if agent == shared { &there[..] } else { &[] };
        assert_eq!(read, Ok(json!(there)));
    }
    let refused = [
        (nameless, Code::Forbidden),
        (of_no_task, Code::Forbidden),
        // Tried again, as an effect is, never let go of.
        (unread, Code::Busy),
    ];
    let kept = refused.len();
    for (agent, code) in refused {
        let refused = send(&on_arc, agent, &here, take(there.id, "take")).await;
        let refused = refused.unwrap_err();
        assert_eq!(refused.code, code, "{refused:?}");
        if code == Code::Forbidden {
            assert!(refused.message.contains("cannot reach other machines"));
        }
        let asked = send(&on_arc, agent, &here, ask.clone()).await;
        assert_eq!(asked.unwrap_err().code, code);
        // Its own machine's Projects are read, and why no other says.
        let read = send(&on_arc, agent, &here, everywhere.clone())
            .await
            .unwrap();
        assert_eq!(read["here"].as_array().unwrap().len(), 1, "{read}");
        assert_eq!(read["elsewhere"], 0, "{read}");
        assert_eq!(read["shut"], json!(code), "{read}");
        // Whose word it is, the Project beside is told: not while that is
        // not read.
        let near = send(&on_arc, agent, &here, take(beside.id, "take")).await;
        match code {
            Code::Busy => assert_eq!(near.unwrap_err().code, code),
            _ => assert!(near.is_ok(), "{near:?}"),
        }
        // A Project no machine has is refused in the same words.
        let nowhere = send(&on_arc, agent, &here, take(ProjectId::new(), "take")).await;
        assert_eq!(nowhere.unwrap_err(), refused);
        // What one there asked for goes back to it. Whom to wake is asked
        // of no other machine, as who began the Task is not known.
        let news = send(&on_arc, agent, &here, take(there.id, "news")).await;
        assert!(news.is_ok(), "{news:?}");
        assert_eq!(whom(&on_arc, here.id, agent).await, Ok(json!([])));
    }
    assert_eq!(
        mail_mac.taken.lock().unwrap().len(),
        before + 2 + 2 + kept,
        "news alone went"
    );
}

/// What an Agent's effect takes to a Project beside its own, with no call
/// before it, goes by whom the Agent works for, read then: refused for one
/// who is no member, and tried again where that is not read. What one there
/// asked for goes back to it all the same (#5369), and whom to wake is read
/// for who began the Task, whoever's turn it works on (#5429).
#[tokio::test]
async fn an_agent_s_word_to_a_project_beside_goes_as_its_person_s_and_an_answer_whoever_s() {
    let root = tempfile::tempdir().unwrap();
    let (owner, mail) = (PersonId::new(), Mail::default());
    let_go(open(root.path(), owner, &mail).await, root.path()).await;
    let (gone, ann) = (PersonId::new(), PersonId::new());
    for (person, role) in [
        (gone, json!("member")),
        (gone, Value::Null),
        (ann, json!("member")),
    ] {
        write_role(&root.path().join("machine"), owner, person, role);
    }
    let kernel = open(root.path(), owner, &mail).await;
    let here = create(&kernel, owner, "here").await;
    let beside = create(&kernel, owner, "beside").await;
    let of = |persons: Option<Vec<Option<PersonId>>>| {
        let agent = AgentId::new();
        mail.tasks.lock().unwrap().insert(agent, persons);
        agent
    };
    let carries = async |agent, at: &str| {
        let word = json!({
            "to": beside.id, "id": CommandId::new(), "at": at, "text": "x", "as_agent": agent,
        });
        send(&kernel, AgentId::new(), &here, word).await.map(drop)
    };
    let agents = [
        (of(Some(vec![Some(owner)])), None),
        (of(Some(vec![Some(PersonId::new())])), Some(Code::Forbidden)),
        (of(None), Some(Code::Busy)),
    ];
    for (agent, refused) in agents {
        // Before anything read whom it works for, and since.
        assert_eq!(carries(agent, "news").await, Ok(()));
        let took = carries(agent, "take").await;
        assert_eq!(took.err().map(|refused| refused.code), refused);
        assert_eq!(carries(agent, "news").await, Ok(()));
    }

    let reads = async |agent, at: &str| {
        let read = json!({ "to": beside.id, "at": at, "as_agent": agent });
        send(&kernel, AgentId::new(), &here, read).await.unwrap()
    };
    let agent = of(Some(vec![Some(owner)]));
    mail.turns.lock().unwrap().insert(agent, gone);
    assert_eq!(reads(agent, "whose").await, json!([null]));
    assert_eq!(reads(agent, "to_wake").await, json!([owner]));
    let agent = of(Some(vec![Some(gone)]));
    mail.turns.lock().unwrap().insert(agent, owner);
    assert_eq!(
        reads(agent, "to_wake").await,
        json!([null]),
        "none of theirs"
    );
    // Another's turn that begins on the way changes no word before it.
    let agent = of(Some(vec![Some(owner)]));
    mail.turns.lock().unwrap().insert(agent, ann);
    *mail.next.lock().unwrap() = Some((agent, owner));
    assert_eq!(reads(agent, "whose").await, json!([ann]));
    assert_eq!(reads(agent, "whose").await, json!([owner]));
    // One that waited goes as whose it is, whoever's turn runs by now.
    let waited = async |agent, whose: PersonId| {
        let word = json!({
            "to": beside.id, "id": CommandId::new(), "at": "own", "text": "x",
            "as_agent": agent, "whose": whose,
        });
        send(&kernel, AgentId::new(), &here, word).await
    };
    let agent = of(Some(vec![Some(owner)]));
    mail.turns.lock().unwrap().insert(agent, gone);
    assert_eq!(
        carries(agent, "take").await.unwrap_err().code,
        Code::Forbidden
    );
    assert_eq!(waited(agent, owner).await, Ok(json!(owner)));
    mail.turns.lock().unwrap().insert(agent, owner);
    assert_eq!(waited(agent, gone).await.unwrap_err().code, Code::Forbidden);
    // Never an answer that reads as whole.
    let unread = of(None);
    let whole = json!({ "to": beside.id, "at": "to_wake", "whole": true, "as_agent": unread });
    let read = send(&kernel, AgentId::new(), &here, whole).await.unwrap();
    assert_eq!(
        read["unanswered"].as_array().map(Vec::len),
        Some(1),
        "{read}"
    );
}

/// An Agent whose call names nothing it works on has no Person's own once the
/// machine had another member, though it was heard for whom it works; with one
/// member ever it has theirs. A call another Project delivers says itself whose
/// it is.
#[tokio::test]
async fn an_agent_whose_call_names_no_subject_has_no_one_s_own_once_another_was_here() {
    for another in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let (owner, mail) = (PersonId::new(), Mail::default());
        let_go(open(root.path(), owner, &mail).await, root.path()).await;
        if another {
            let gone = PersonId::new();
            for role in [json!("member"), Value::Null] {
                write_role(&root.path().join("machine"), owner, gone, role);
            }
        }
        let kernel = open(root.path(), owner, &mail).await;
        let here = create(&kernel, owner, "here").await;
        let beside = create(&kernel, owner, "beside").await;
        let agent = AgentId::new();
        let persons = Some(vec![Some(owner)]);
        mail.tasks.lock().unwrap().insert(agent, persons);
        let unnamed = banda_kernel::Caller::agent(agent, here.id);
        let named = unnamed.clone().in_thread(Uuid::now_v7());
        let whose = async |caller: &banda_kernel::Caller| {
            let ask = (caller.clone(), "mail.whose", Some(here.id));
            let read = kernel.call(ask.0, ask.1, ask.2, None, json!({}));
            read.await.unwrap()
        };
        assert_eq!(whose(&named).await, json!(owner));
        let unnamed = whose(&unnamed).await;
        assert_eq!(unnamed, json!((!another).then_some(owner)), "{another}");
        let read = json!({ "to": beside.id, "at": "whose" });
        let delivered = send(&kernel, agent, &here, read).await.unwrap();
        assert_eq!(delivered, json!([owner]), "{another}");
    }
}

/// A member of two of the owner's machines reaches the other by her
/// Agent, as she stands there: it judges the Persons her Task is for by
/// its own members (ADR 0166, decision 6, amended 2026-12-22). A machine
/// whose Banda judges no Persons takes none but the owner's own and news:
/// nothing else is brought to it, and the Agent hears to update it.
#[tokio::test]
async fn an_agent_of_a_member_of_both_machines_goes_between_them_as_she_stands_there() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, ann) = (PersonId::new(), PersonId::new());
    let (mail_arc, mail_mac) = (Mail::default(), Mail::default());
    let (on_arc, on_mac) = (
        open(arc.path(), owner, &mail_arc).await,
        open(mac.path(), owner, &mail_mac).await,
    );
    let here = create(&on_arc, owner, "here").await;
    let there = create(&on_mac, owner, "there").await;
    // Ann is a member of arc, and a viewer of the Mac.
    let_go(on_arc, arc.path()).await;
    let_go(on_mac, mac.path()).await;
    write_role(&arc.path().join("machine"), owner, ann, json!("member"));
    write_role(&mac.path().join("machine"), owner, ann, json!("viewer"));
    // The road holds the Mac it leads to: each is opened again with it.
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    reaching(&on_arc, &on_mac, owner, NEWEST);
    let one = |persons: Vec<PersonId>| {
        let agent = AgentId::new();
        let persons = persons.into_iter().map(Some).collect();
        mail_arc.tasks.lock().unwrap().insert(agent, Some(persons));
        agent
    };
    let (owners, anns, shared) = (one(vec![owner]), one(vec![ann]), one(vec![owner, ann]));
    let take = || json!({ "to": there.id, "id": CommandId::new(), "at": "take", "text": "x" });
    let who = json!({ "to": there.id, "at": "who", "ask": true });
    let as_agent = |agent| json!(Participant::Agent(agent));

    // A viewer there: her Agent reads, and changes nothing.
    for agent in [anns, shared] {
        let refused = send(&on_arc, agent, &here, take()).await.unwrap_err();
        assert_eq!(
            refused.message, "A viewer of this machine reads, and changes nothing.",
            "{refused:?}"
        );
        let read = send(&on_arc, agent, &here, who.clone()).await;
        assert_eq!(read, Ok(as_agent(agent)));
        assert_eq!(
            whom(&on_arc, here.id, agent).await,
            Ok(json!([as_agent(agent)]))
        );
    }

    // A member there too: it goes as hers.
    let_go(on_arc, arc.path()).await;
    let_go(on_mac, mac.path()).await;
    write_role(&mac.path().join("machine"), owner, ann, json!("member"));
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    reaching(&on_arc, &on_mac, owner, NEWEST);
    for agent in [owners, anns, shared] {
        let went = send(&on_arc, agent, &here, take()).await;
        assert!(went.is_ok(), "{went:?}");
    }
    let taken = mail_mac.taken.lock().unwrap().clone();
    let authors: Vec<_> = taken.iter().map(|taken| taken["author"].clone()).collect();
    assert_eq!(authors, [owners, anns, shared].map(as_agent));
    // A command that ran there, brought again once one who is no member
    // there wrote in its Task, gets the answer it had; a new one, none.
    let road = Road {
        to: on_mac.clone(),
        owner,
        nowhere: ProjectId::new(),
        as_device: banda_kernel::DeviceId::new(),
        brought: Default::default(),
        speaks: NEWEST,
    };
    let (id, text, stranger) = (CommandId::new(), json!({ "text": "once" }), PersonId::new());
    let bring = |id, persons: &[PersonId]| {
        let carried = carried(here.id, anns, persons);
        road.door("mail.take", Some(there.id), Some(id), carried, text.clone())
    };
    let first = bring(id, &[ann]).await.unwrap();
    assert_eq!(bring(id, &[ann, stranger]).await, Ok(first));
    let refused = bring(CommandId::new(), &[ann, stranger]).await;
    assert_eq!(refused.unwrap_err().message, NO_MEMBER);

    // A Mac whose Banda judges no Persons: only the owner's own is
    // brought, and the read of whom to wake for a Task the owner began.
    let_go(on_arc, arc.path()).await;
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    reaching(
        &on_arc,
        &on_mac,
        owner,
        banda_kernel::devices::PROTOCOLS.min,
    );
    for agent in [anns, shared] {
        let refused = send(&on_arc, agent, &here, take()).await.unwrap_err();
        assert_eq!(refused.message, OLDER);
        let read = whom(&on_arc, here.id, agent).await;
        let there = if agent == shared {
            vec![as_agent(agent)]
        } else {
            Vec::new()
        };
        assert_eq!(read, Ok(json!(there)));
    }
    let went = send(&on_arc, owners, &here, take()).await;
    assert!(went.is_ok(), "{went:?}");
    let read = whom(&on_arc, here.id, owners).await;
    assert_eq!(read, Ok(json!([as_agent(owners)])));
}

/// A machine of more members answers another's Agent for the Person who
/// began its Task (#5302): the owner too, whose Agent's word names no
/// Persons to judge, and in the read of whom to wake and in news whoever
/// else wrote in it. A word that does not say who began it, as an engine's
/// from before, is answered as before: for the owner on a machine of one
/// member, for no one on one of more.
#[tokio::test]
async fn a_machine_of_more_members_answers_an_agent_for_who_began_its_task() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, ann, bob) = (PersonId::new(), PersonId::new(), PersonId::new());
    let (mail_arc, mail_mac) = (Mail::default(), Mail::default());
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let here = create(&on_arc, owner, "here").await;
    let there = create(&on_mac, owner, "there").await;
    let word = async |on_mac: &Arc<Kernel>, agent: AgentId, began: Option<PersonId>, method| {
        let road = Road {
            to: on_mac.clone(),
            owner,
            nowhere: ProjectId::new(),
            as_device: banda_kernel::DeviceId::new(),
            brought: Default::default(),
            speaks: NEWEST,
        };
        let mut word = serde_json::to_value(carried(here.id, agent, &[])).unwrap();
        if let Some(began) = began {
            word["began"] = json!(began);
        }
        let word = serde_json::from_value(word).unwrap();
        road.door(method, None, None, word, Value::Null).await
    };
    // Said by no engine from before: read as before.
    let unsaid =
        async |on_mac: &Arc<Kernel>, method| word(on_mac, AgentId::new(), None, method).await;
    for method in ["mail.whose", "mail.to_wake"] {
        assert_eq!(unsaid(&on_mac, method).await, Ok(json!([owner])));
    }

    // Ann is a member of both, Bob of arc alone.
    let_go(on_arc, arc.path()).await;
    let_go(on_mac, mac.path()).await;
    let member = || json!("member");
    write_role(&arc.path().join("machine"), owner, ann, member());
    write_role(&arc.path().join("machine"), owner, bob, member());
    write_role(&mac.path().join("machine"), owner, ann, member());
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    reaching(&on_arc, &on_mac, owner, NEWEST);
    for method in ["mail.whose", "mail.to_wake"] {
        assert_eq!(unsaid(&on_mac, method).await, Ok(json!([null])));
    }
    // It answers each word for whom that word says, whatever one before it
    // said, and lets the Agent change no Person's own.
    let agent = AgentId::new();
    for began in [Some(ann), None, Some(owner), Some(bob), Some(ann)] {
        let whose = began.filter(|began| *began != bob);
        assert_eq!(
            word(&on_mac, agent, began, "mail.whose").await,
            Ok(json!([whose])),
            "{began:?}"
        );
        let changes = word(&on_mac, agent, began, "mail.changes").await;
        assert_eq!(changes, Ok(json!([null])), "{began:?}");
    }
    let one = |persons: Option<Vec<PersonId>>| {
        let agent = AgentId::new();
        let persons = persons.map(|persons| persons.into_iter().map(Some).collect());
        mail_arc.tasks.lock().unwrap().insert(agent, persons);
        agent
    };
    let read = async |on_arc: &Kernel, agent, at: &str| {
        let params = json!({ "to": there.id, "at": at, "machines": true });
        let read = send(on_arc, agent, &here, params).await.unwrap();
        (read["said"].clone(), read["shut"].clone())
    };
    let news = async |on_arc: &Kernel, agent| {
        let news = json!({ "to": there.id, "id": CommandId::new(), "at": "news", "text": "x" });
        send(on_arc, agent, &here, news).await.unwrap();
        *mail_mac.news.lock().unwrap().last().unwrap()
    };
    let said = |whose: &[PersonId]| (json!([whose]), Value::Null);
    let tasks = [
        // Who it is for; whom each read answers for; whom news is of.
        (vec![owner], Some(owner), Some(owner)),
        (vec![owner, ann], Some(owner), Some(owner)),
        (vec![ann], Some(ann), Some(ann)),
        (vec![ann, owner], Some(ann), Some(ann)),
        // Bob is no member of the Mac.
        (vec![owner, bob], None, Some(owner)),
        (vec![ann, bob], None, Some(ann)),
        (vec![bob], None, None),
    ];
    for (persons, whose, began) in tasks {
        let agent = one(Some(persons.clone()));
        let (whose, began) = (whose.as_slice().to_vec(), began.as_slice().to_vec());
        assert_eq!(
            read(&on_arc, agent, "whose").await,
            said(&whose),
            "{persons:?}"
        );
        // One of its own each, as one read tells the Mac of the next.
        let agent = one(Some(persons.clone()));
        assert_eq!(
            read(&on_arc, agent, "to_wake").await,
            said(&began),
            "{persons:?}"
        );
        let agent = one(Some(persons.clone()));
        assert_eq!(
            news(&on_arc, agent).await,
            began.first().copied(),
            "{persons:?}"
        );
    }
    // Another's turn in a Task is theirs, though the Task is not (#5369): it
    // is answered for them, and for Ann in none of it, who is a member
    // there; it goes as Bob's, who is none. News, and the read of whom to
    // wake, is Ann's all the same, whose Task it is.
    for (turn, whose) in [(owner, Some(owner)), (bob, None)] {
        let of = || {
            let agent = one(Some(vec![ann, turn]));
            mail_arc.turns.lock().unwrap().insert(agent, turn);
            agent
        };
        let whose = whose.as_slice().to_vec();
        assert_eq!(read(&on_arc, of(), "whose").await, said(&whose), "{turn}");
        assert_eq!(read(&on_arc, of(), "to_wake").await, said(&[ann]), "{turn}");
        assert_eq!(news(&on_arc, of()).await, Some(ann), "{turn}");
        let take = json!({ "to": there.id, "id": CommandId::new(), "at": "take", "text": "x" });
        let went = send(&on_arc, of(), &here, take).await;
        assert_eq!(went.is_ok(), turn == owner, "{went:?}");
    }
    // A word that waited goes as whose it was, by the owner's turn by now
    // too, whose Task names her nowhere: never as the owner's own.
    let agent = one(Some(vec![owner]));
    for whose in [ann, owner] {
        let word = json!({
            "to": there.id, "id": CommandId::new(), "at": "own", "text": "x",
            "as_agent": agent, "whose": whose,
        });
        let went = send(&on_arc, AgentId::new(), &here, word).await;
        assert_eq!(went, Ok(json!(whose)));
    }
    // Whom it is for could not be read: asked again, for no one meanwhile.
    let unread = one(None);
    let shut = (json!([]), json!("busy"));
    assert_eq!(read(&on_arc, unread, "to_wake").await, shut);
    assert_eq!(news(&on_arc, unread).await, None, "news goes all the same");

    // A viewer there: the read of whom to wake takes no news from her.
    let_go(on_arc, arc.path()).await;
    let_go(on_mac, mac.path()).await;
    write_role(&mac.path().join("machine"), owner, ann, json!("viewer"));
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    reaching(&on_arc, &on_mac, owner, NEWEST);
    let anns = one(Some(vec![ann]));
    assert_eq!(read(&on_arc, anns, "to_wake").await, said(&[ann]));
    assert_eq!(news(&on_arc, anns).await, Some(ann));

    // A Mac whose Banda is from before all this is asked for the owner as
    // ever, and gives no answer for Ann, which is no empty one.
    let_go(on_arc, arc.path()).await;
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    let oldest = banda_kernel::devices::PROTOCOLS.min;
    reaching(&on_arc, &on_mac, owner, oldest);
    let owners = one(Some(vec![owner]));
    assert_eq!(read(&on_arc, owners, "to_wake").await, said(&[owner]));
    let anns = one(Some(vec![ann]));
    let none = (json!([null]), Value::Null);
    assert_eq!(read(&on_arc, anns, "to_wake").await, none);
}

/// What a machine says of an Agent whose Task is for a Person who is no
/// member of it.
const NO_MEMBER: &str = "This Agent works for a Person who is no member of this machine.";

/// A member is taken by the root of the network that brought her (#2771):
/// a word another machine carries for her names it, and goes only to a
/// machine that compares it. Her record there with the same root takes
/// it; one with another root, or with none where the word names one, or
/// the other way round, refuses it as for one who is no member; and a
/// machine that names Persons but no roots is brought none that names one.
#[tokio::test]
async fn a_member_is_taken_by_the_root_of_the_network_that_brought_her() {
    const NAMES_PERSONS: u32 = 2;
    let cases = [
        (Some("ann"), Some("ann"), NEWEST, None),
        (Some("bob"), Some("ann"), NEWEST, Some(NO_MEMBER)),
        (None, Some("ann"), NEWEST, Some(NO_MEMBER)),
        (Some("ann"), None, NEWEST, Some(NO_MEMBER)),
        (None, None, NEWEST, None),
        (Some("ann"), Some("ann"), NAMES_PERSONS, Some(OLDER)),
        (None, None, NAMES_PERSONS, None),
    ];
    for (here, there, speaks, refused) in cases {
        let went = as_her(here, there, speaks).await;
        let said = (here, there, speaks);
        match refused {
            None => assert!(went.is_ok(), "{said:?}: {went:?}"),
            Some(words) => assert_eq!(went.unwrap_err().message, words, "{said:?}"),
        }
    }
}

/// What an Agent of Ann's Task on arc asks of the Mac, she a member of
/// both, by the root `here` on arc and `there` on the Mac, the Mac
/// speaking `speaks`.
async fn as_her(here: Option<&str>, there: Option<&str>, speaks: u32) -> Result<Value, Refusal> {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, ann) = (PersonId::new(), PersonId::new());
    let (mail_arc, mail_mac) = (Mail::default(), Mail::default());
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let from = create(&on_arc, owner, "here").await;
    let to = create(&on_mac, owner, "there").await;
    let_go(on_arc, arc.path()).await;
    let_go(on_mac, mac.path()).await;
    let member = json!("member");
    write_member(
        &arc.path().join("machine"),
        owner,
        ann,
        member.clone(),
        here,
    );
    write_member(&mac.path().join("machine"), owner, ann, member, there);
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    reaching(&on_arc, &on_mac, owner, speaks);
    let agent = AgentId::new();
    mail_arc
        .tasks
        .lock()
        .unwrap()
        .insert(agent, Some(vec![Some(ann)]));
    let take = json!({ "to": to.id, "id": CommandId::new(), "at": "take", "text": "x" });
    send(&on_arc, agent, &from, take).await
}

/// Leads `on_arc` to `on_mac`, both `owner`'s, the Mac speaking `speaks`.
fn reaching(on_arc: &Arc<Kernel>, on_mac: &Arc<Kernel>, owner: PersonId, speaks: u32) {
    on_arc.reaches(Arc::new(Road {
        to: on_mac.clone(),
        owner,
        nowhere: ProjectId::new(),
        as_device: banda_kernel::DeviceId::new(),
        brought: Default::default(),
        speaks,
    }));
}

/// The road of a machine that is alone in its network.
struct Alone;

#[async_trait::async_trait]
impl banda_kernel::Machines for Alone {
    async fn bring(
        &self,
        _: banda_kernel::Bring,
        _: u32,
    ) -> Result<Value, banda_kernel::NotBrought> {
        panic!("a road that leads nowhere is not taken")
    }

    async fn gather(&self, _: banda_kernel::Gather, _: u32) -> Vec<banda_kernel::Gathered> {
        panic!("a road that leads nowhere is not taken")
    }

    fn leads(&self) -> bool {
        false
    }
}

/// The engine's road for moves, by which nothing moves here.
struct NoMoves;

#[async_trait::async_trait]
impl banda_kernel::Mover for NoMoves {
    fn until_left(&self, _: &Value) -> BoxFuture<'static, Refusal> {
        panic!("nothing moves here")
    }

    async fn carry(
        &self,
        _: &Value,
        _: &str,
        _: &Path,
        _: Value,
        _: BoxFuture<'static, Refusal>,
    ) -> Result<bool, (Refusal, bool)> {
        panic!("nothing moves here")
    }

    async fn ask(&self, _: &Value, _: &str, _: Value) -> Result<Value, Refusal> {
        panic!("nothing moves here")
    }
}

/// An engine gives its road to the other machines once its Projects are
/// open, and their outboxes run before it: what they carry to a Project of
/// another machine is refused for now, not for good (#4952).
#[tokio::test]
async fn before_the_road_is_given_a_project_not_here_is_refused_for_now() {
    let dir = tempfile::tempdir().unwrap();
    let (owner, agent) = (PersonId::new(), AgentId::new());
    let kernel = builder(dir.path(), owner, &Mail::default()).mover(NoMoves);
    let kernel = kernel.open().await.unwrap();
    let here = create(&kernel, owner, "here").await;
    let to = json!({ "to": ProjectId::new(), "id": CommandId::new(), "text": "hi" });
    let early = send(&kernel, agent, &here, to.clone()).await.unwrap_err();
    assert_eq!(early, banda_kernel::machine_away());
    kernel.reaches(Arc::new(Alone));
    let known = send(&kernel, agent, &here, to).await.unwrap_err();
    assert_eq!(known, banda_kernel::no_project());
}

/// With no other machine nothing is kept from an Agent, whoever's its Task
/// is: what it reads is whole, and a Project not here is no Project.
#[tokio::test]
async fn an_agent_of_a_machine_alone_is_kept_from_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (owner, agent) = (PersonId::new(), AgentId::new());
    let mail = Mail::default();
    (mail.tasks.lock().unwrap()).insert(agent, Some(vec![Some(PersonId::new())]));
    let kernel = open(dir.path(), owner, &mail).await;
    kernel.reaches(Arc::new(Alone));
    let here = create(&kernel, owner, "here").await;
    let nowhere = json!({ "to": ProjectId::new(), "id": CommandId::new(), "text": "x" });
    let sent = send(&kernel, agent, &here, nowhere).await;
    assert_eq!(sent, Err(banda_kernel::no_project()));
    let everywhere = json!({ "to": here.id, "at": "count", "machines": true });
    let read = send(&kernel, agent, &here, everywhere).await.unwrap();
    assert!(read["shut"].is_null(), "{read}");
}

/// A machine's own word goes only to another machine, which names it by
/// the key it came in with, not by what it says (ADR 0182).
#[tokio::test]
async fn a_machine_s_own_word_goes_only_to_another_machine_named_there_by_its_key() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, agent) = (PersonId::new(), AgentId::new());
    let (mail_arc, mail_mac) = (Mail::default(), Mail::default());
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let (here, beside) = (
        create(&on_arc, owner, "here").await,
        create(&on_arc, owner, "beside").await,
    );
    let there = create(&on_mac, owner, "there").await;
    let arc_device = banda_kernel::DeviceId::new();
    on_arc.reaches(Arc::new(Road {
        to: on_mac.clone(),
        owner,
        nowhere: ProjectId::new(),
        as_device: arc_device,
        brought: Default::default(),
        speaks: NEWEST,
    }));
    let said = |to: ProjectId, id: Option<CommandId>| json!({ "to": to, "id": id, "text": "left", "at": "stood", "as_machine": banda_kernel::DeviceId::new() });

    // To a Project of its own machine it goes nowhere, and reads nothing.
    let refused = send(
        &on_arc,
        agent,
        &here,
        said(beside.id, Some(CommandId::new())),
    );
    let refused = refused.await.unwrap_err();
    assert_eq!(
        refused.message,
        "A machine's own word goes only to another machine."
    );
    let read = send(&on_arc, agent, &here, said(beside.id, None)).await;
    assert_eq!(read, Ok(json!([])));
    assert!(mail_arc.taken.lock().unwrap().is_empty());

    // On the Mac it is arc's, by the key arc came in with.
    let went = send(
        &on_arc,
        agent,
        &here,
        said(there.id, Some(CommandId::new())),
    );
    assert_eq!(went.await, Ok(json!(1)));
    assert_eq!(
        *mail_mac.taken.lock().unwrap(),
        vec![json!({
            "text": "left",
            "from": here.id,
            "here": there.id,
            "author": Participant::Machine(arc_device),
        })]
    );
}

/// A module of the machine says its machine's word to another machine,
/// where it runs in that machine's own scope, as that machine names the
/// sender by its key, once the Project the word names is there.
#[tokio::test]
async fn a_machine_s_word_to_a_module_of_the_machine_runs_in_the_other_machine_s_own_scope() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let on_arc = open(arc.path(), owner, &Mail::default()).await;
    let on_mac = open(mac.path(), owner, &Mail::default()).await;
    let there = create(&on_mac, owner, "there").await;
    let arc_device = banda_kernel::DeviceId::new();
    on_arc.reaches(Arc::new(Road {
        to: on_mac.clone(),
        owner,
        nowhere: ProjectId::new(),
        as_device: arc_device,
        brought: Default::default(),
        speaks: NEWEST,
    }));
    let say = |to: ProjectId| {
        let (person, command) = (Participant::Person(owner), Some(CommandId::new()));
        on_arc.call(person, "desk.say", None, command, json!({ "to": to }))
    };
    let said = say(there.id).await.unwrap();
    assert_eq!(said["here"], json!(on_mac.machine().unwrap()), "{said}");
    assert_eq!(said["author"], json!(Participant::Machine(arc_device)));
    assert_eq!(said["machine"], json!(arc_device));
    // A Project no machine has: there is none.
    let none = say(ProjectId::new()).await.unwrap_err();
    assert_eq!(none.code, banda_kernel::Code::NotFound, "{none:?}");
}

/// An Agent reads every Project of the Person's other machines: each
/// answers by the module there, walled there, as from the Project that
/// reads; a Person's reading, and a command, get nothing.
#[tokio::test]
async fn an_agent_reads_every_project_of_the_other_machines() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, agent) = (PersonId::new(), AgentId::new());
    let (mail_arc, mail_mac) = (Mail::default(), Mail::default());
    let on_arc = open(arc.path(), owner, &mail_arc).await;
    let on_mac = open(mac.path(), owner, &mail_mac).await;
    let here = create(&on_arc, owner, "here").await;
    let (one, two) = (
        create(&on_mac, owner, "one").await,
        create(&on_mac, owner, "two").await,
    );
    let road = Road {
        to: on_mac.clone(),
        owner,
        nowhere: ProjectId::new(),
        as_device: banda_kernel::DeviceId::new(),
        brought: Default::default(),
        speaks: NEWEST,
    };
    on_arc.reaches(Arc::new(road));
    let gather = |who: Participant, at: &str| {
        let caller = match who {
            Participant::Agent(agent) => banda_kernel::Caller::agent(agent, here.id),
            person => banda_kernel::Caller::from(person),
        };
        let params = json!({ "at": at });
        on_arc.call(caller, "mail.gather", Some(here.id), None, params)
    };

    let read = gather(Participant::Agent(agent), "count").await.unwrap();
    let mut read: Vec<Value> = decode(read).unwrap();
    read.sort_by_key(|one| one["here"].to_string());
    let mut want = vec![
        json!({ "here": one.id, "from": here.id }),
        json!({ "here": two.id, "from": here.id }),
    ];
    want.sort_by_key(|one| one["here"].to_string());
    assert_eq!(read, want);
    let person = gather(Participant::Person(owner), "count").await.unwrap();
    assert_eq!(person, json!([]));
    let command = gather(Participant::Agent(agent), "take").await.unwrap();
    assert_eq!(command, json!([null, null]));
    assert!(mail_mac.taken.lock().unwrap().is_empty());
}
