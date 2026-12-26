//! An Agent brings a file of another Project into its own (`files.bring`,
//! ADR 0162, decision 7): where its Person trusts its Project, by its
//! rights there, walled in each Project, of this machine or of another
//! of the Person's network. Its pieces are asked of that Project alone
//! (`files.piece`), which nothing calls by itself.

use banda_files::Files;
use banda_files::model::{Done, Job};
use banda_kernel::{
    AgentId, Caller, Code, CommandId, DeviceId, Error, Kernel, ModuleProject, Participant,
    PersonId, ProjectId, Refusal,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

/// A module of the machine: with one, a Project reaches the others.
struct Desk;

#[async_trait::async_trait]
impl banda_kernel::Module for Desk {
    fn name(&self) -> &'static str {
        "desk"
    }

    fn scope(&self) -> banda_kernel::Scope {
        banda_kernel::Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<banda_kernel::Right> {
        None
    }

    fn kind(&self, _: &str) -> Option<banda_kernel::Kind> {
        None
    }

    async fn call(&self, _: banda_kernel::Call, _: &str, _: Value) -> Result<Value, Refusal> {
        Err(Refusal::invalid("No such method."))
    }
}

/// Who began every Agent's Task of a machine, as its engine says it.
struct Began(PersonId);

#[async_trait::async_trait]
impl banda_kernel::Starters for Began {
    fn module(&self) -> &'static str {
        "files"
    }

    async fn acts_for(
        &self,
        _: &ModuleProject,
        _: AgentId,
        _: Option<Uuid>,
    ) -> Result<Option<(Uuid, Vec<Option<PersonId>>, bool)>, Error> {
        Ok(Some((Uuid::now_v7(), vec![Some(self.0); 2], false)))
    }
}

/// A machine: its kernel with Files, and its owner.
struct Machine {
    kernel: Arc<Kernel>,
    owner: PersonId,
    root: PathBuf,
}

impl Machine {
    async fn open(root: &Path, owner: PersonId) -> Machine {
        Machine::open_with_tasks_of(root, owner, owner).await
    }

    /// The same, its Agents' Tasks begun by `person`.
    async fn open_with_tasks_of(root: &Path, owner: PersonId, person: PersonId) -> Machine {
        let files = Files::new()
            .config_in(root.join("config"))
            .thumbs_in(root.join(".cache"), Some(root.join(".thumbnails")));
        let kernel = Kernel::builder(root, root.join(".data"), owner)
            .module(files)
            .module(Desk)
            .starters(Began(person))
            .machine(root.join("machine"))
            .open()
            .await
            .unwrap();
        Machine {
            kernel,
            owner,
            root: root.to_path_buf(),
        }
    }

    /// A Project its Person does not trust yet, and its folder, resolved.
    async fn project(&self, name: &str) -> (ProjectId, PathBuf) {
        let person = Participant::Person(self.owner);
        let create = json!({ "name": name, "trusted": false });
        let made = (self.kernel)
            .call(
                person,
                "projects.create",
                None,
                Some(CommandId::new()),
                create,
            )
            .await
            .unwrap();
        let id: ProjectId = serde_json::from_value(made["id"].clone()).unwrap();
        let folder = self.kernel.project(id).await.unwrap().folder();
        (id, dunce::canonicalize(folder).unwrap())
    }

    async fn trust(&self, project: ProjectId) {
        let person = Participant::Person(self.owner);
        let trust = json!({ "project": project, "trusted": true });
        let trusted = self.kernel.call(
            person,
            "projects.trust",
            None,
            Some(CommandId::new()),
            trust,
        );
        trusted.await.unwrap();
    }

    /// An Agent at work in `project`.
    fn agent(&self, project: ProjectId) -> Caller {
        Caller::agent(AgentId::new(), project)
    }

    /// What `files.bring` said, as `caller` hears it, until it ended.
    async fn bring(&self, caller: Caller, params: Value) -> Result<Vec<Job>, Refusal> {
        let mut stream = self
            .kernel
            .stream(caller, "files.bring", None, params)
            .await?;
        let mut heard = Vec::new();
        loop {
            let piece = tokio::time::timeout(Duration::from_secs(20), stream.recv());
            match piece.await.expect("files.bring said nothing within 20 s") {
                Some(piece) => heard.push(serde_json::from_value(piece).unwrap()),
                None => return Ok(heard),
            }
        }
    }

    /// The copies an engine keeps on their way, in every Project's data.
    fn kept(&self) -> Vec<PathBuf> {
        let mut kept = Vec::new();
        let data = self.root.join(".data/projects");
        assert!(data.is_dir(), "the Projects' data is in {}", data.display());
        for project in std::fs::read_dir(&data).into_iter().flatten().flatten() {
            let copies = project.path().join("copies");
            for copy in std::fs::read_dir(copies).into_iter().flatten().flatten() {
                kept.push(copy.path());
            }
        }
        kept
    }
}

/// What a job ended with.
fn done(heard: &[Job]) -> &Done {
    match heard.last() {
        Some(Job::Done(done)) => done,
        other => panic!("not done: {other:?}"),
    }
}

/// Bytes no two pieces share, longer than two pieces.
fn bytes() -> Vec<u8> {
    (0..1_300_000u32).map(|at| (at % 251) as u8).collect()
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

#[tokio::test]
async fn an_agent_brings_a_file_of_another_project_whole_where_its_person_trusts_its_own() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let ((here, folder), (there, theirs)) = (
        machine.project("here").await,
        machine.project("there").await,
    );
    machine.trust(here).await;
    write(&theirs.join("notes/big.bin"), &bytes());
    std::fs::create_dir_all(folder.join("in")).unwrap();

    let agent = machine.agent(here);
    let ask =
        json!({ "project": there, "path": "notes/big.bin", "into": "in", "name": "copy.bin" });
    let heard = machine.bring(agent.clone(), ask).await.unwrap();
    let landed = folder.join("in").join("copy.bin");
    assert_eq!(
        done(&heard).paths,
        vec![landed.to_string_lossy().into_owned()]
    );
    assert_eq!(std::fs::read(&landed).unwrap(), bytes());
    let pieces = heard
        .iter()
        .filter(|job| matches!(job, Job::Progress { .. }))
        .count();
    assert!(pieces >= 3, "a piece at a time: {heard:?}");
    assert!(machine.kept().is_empty(), "its pieces went as it landed");

    // Its own name, where none is asked; and a name taken is asked about.
    let ask = json!({ "project": there, "path": theirs.join("notes/big.bin"), "into": "" });
    let heard = machine.bring(agent.clone(), ask.clone()).await.unwrap();
    assert_eq!(std::fs::read(folder.join("big.bin")).unwrap(), bytes());
    assert!(done(&heard).failed.is_none());
    let heard = machine.bring(agent.clone(), ask).await.unwrap();
    assert!(
        matches!(heard.last(), Some(Job::Clashes { .. })),
        "{heard:?}"
    );
    assert!(machine.kept().is_empty());

    // A window's carry of the same job's name keeps its pieces.
    let person = Participant::Person(machine.owner);
    let piece = json!({ "job": "same", "at": 0, "data": "dGhlcmU=" });
    let take = machine.kernel.call(
        person,
        "files.take_piece",
        Some(here),
        Some(CommandId::new()),
        piece,
    );
    take.await.unwrap();
    let ask = json!({ "project": there, "path": "notes/big.bin", "into": "in", "job": "same" });
    let heard = machine.bring(agent, ask).await.unwrap();
    assert!(done(&heard).failed.is_none(), "{heard:?}");
    let kept = machine.kept();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(std::fs::read(kept[0].join("part")).unwrap(), b"there");
}

#[tokio::test]
async fn an_agent_of_a_project_not_trusted_brings_nothing_and_nothing_asks_a_piece_by_itself() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let ((here, folder), (there, theirs)) = (
        machine.project("here").await,
        machine.project("there").await,
    );
    write(&theirs.join("a.txt"), b"there");
    let ask = json!({ "project": there, "path": "a.txt", "into": "" });

    let agent = machine.agent(here);
    let refused = machine.bring(agent, ask.clone()).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert_eq!(
        refused.message,
        "An Agent changes this only where its Person trusts its Project."
    );
    assert!(!folder.join("a.txt").exists());

    // The Person's window carries one itself: the road is an Agent's.
    machine.trust(here).await;
    let person = Caller::from(Participant::Person(machine.owner));
    let mut asked = ask.clone();
    asked["project"] = json!(there);
    let refused = (machine.kernel)
        .stream(person, "files.bring", Some(here), asked)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);

    // A piece is what `bring` asks of another Project, never a call of
    // its own: not an Agent's of its Project, nor the Person's.
    let piece = json!({ "path": "a.txt", "at": 0 });
    let agent = machine.agent(there);
    let refused = (machine.kernel)
        .call(agent, "files.piece", None, None, piece.clone())
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    let person = Participant::Person(machine.owner);
    let refused = (machine.kernel)
        .call(person, "files.piece", Some(there), None, piece)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
}

#[tokio::test]
async fn what_is_brought_stays_inside_the_project_it_is_read_in_and_the_one_it_goes_to() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let ((here, folder), (there, theirs)) = (
        machine.project("here").await,
        machine.project("there").await,
    );
    machine.trust(here).await;
    let outside = dunce::canonicalize(root.path()).unwrap().join("outside");
    write(&outside.join("secret.txt"), b"secret");
    write(&theirs.join("a.txt"), b"there");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.join("secret.txt"), theirs.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(&outside, folder.join("away")).unwrap();
    }

    let agent = machine.agent(here);
    let mut asked = vec![
        json!({ "project": there, "path": "../outside/secret.txt", "into": "" }),
        json!({ "project": there, "path": outside.join("secret.txt"), "into": "" }),
        json!({ "project": there, "path": "a.txt", "into": ".." }),
        json!({ "project": there, "path": "a.txt", "into": outside }),
    ];
    if cfg!(unix) {
        asked.push(json!({ "project": there, "path": "link.txt", "into": "" }));
        asked.push(json!({ "project": there, "path": "a.txt", "into": "away" }));
    }
    for ask in asked {
        let refused = machine.bring(agent.clone(), ask.clone()).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{ask}: {refused:?}");
        assert!(
            refused.message.contains("is outside the Project's folder"),
            "{ask}: {refused:?}"
        );
    }
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);
    assert!(!folder.join("secret.txt").exists() && !folder.join("link.txt").exists());
    assert!(machine.kept().is_empty());
}

/// The road between two machines of one test: what one brings arrives at
/// the other's door as a machine of the network.
struct Road {
    to: Arc<Kernel>,
    owner: PersonId,
    as_device: DeviceId,
}

#[async_trait::async_trait]
impl banda_kernel::Machines for Road {
    async fn bring(
        &self,
        bring: banda_kernel::Bring,
        _: u32,
    ) -> Result<Value, banda_kernel::NotBrought> {
        let caller = Caller {
            carried: Some(bring.carried),
            ..Caller::from(Participant::Person(self.owner))
                .on(self.as_device)
                .as_guest(ProjectId::new(), banda_kernel::access::GuestFor::Network)
        };
        let answer = (self.to).answer_in(
            caller,
            &bring.method,
            Some(bring.to),
            None,
            bring.command,
            None,
            bring.params,
        );
        answer.await.map(|answer| answer.value).map_err(Into::into)
    }

    async fn gather(&self, _: banda_kernel::Gather, _: u32) -> Vec<banda_kernel::Gathered> {
        Vec::new()
    }
}

#[tokio::test]
async fn an_agent_brings_a_file_of_a_project_of_another_machine_by_the_road() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let on_arc = Machine::open(arc.path(), owner).await;
    let on_mac = Machine::open(mac.path(), owner).await;
    let (here, folder) = on_arc.project("here").await;
    let (there, theirs) = on_mac.project("there").await;
    on_arc.trust(here).await;
    write(&theirs.join("notes/big.bin"), &bytes());
    let road = Road {
        to: on_mac.kernel.clone(),
        owner,
        as_device: DeviceId::new(),
    };
    on_arc.kernel.reaches(Arc::new(road));

    let agent = on_arc.agent(here);
    let ask = json!({ "project": there, "path": "notes/big.bin", "into": "" });
    let heard = on_arc.bring(agent.clone(), ask).await.unwrap();
    assert!(done(&heard).failed.is_none(), "{heard:?}");
    assert_eq!(std::fs::read(folder.join("big.bin")).unwrap(), bytes());
    assert!(on_arc.kept().is_empty() && on_mac.kept().is_empty());

    // Walled there too, and refused there as it is here.
    let outside = dunce::canonicalize(mac.path()).unwrap().join("outside");
    write(&outside.join("secret.txt"), b"secret");
    let ask = json!({ "project": there, "path": "../outside/secret.txt", "into": "" });
    let refused = on_arc.bring(agent, ask).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(!folder.join("secret.txt").exists());
}

/// An Agent of a Task another member of its machine began brings no
/// file of another machine of the owner's where that member is no member:
/// that machine judges the Persons its Task is for (ADR 0179, decision 10;
/// ADR 0166, decision 6, amended 2026-12-22).
#[tokio::test]
async fn an_agent_of_another_members_task_brings_no_file_of_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, ann) = (PersonId::new(), PersonId::new());
    let on_arc = Machine::open_with_tasks_of(arc.path(), owner, ann).await;
    let on_mac = Machine::open(mac.path(), owner).await;
    let (here, folder) = on_arc.project("here").await;
    let (there, theirs) = on_mac.project("there").await;
    on_arc.trust(here).await;
    write(&theirs.join("plan.txt"), b"plan");
    on_arc.kernel.reaches(Arc::new(Road {
        to: on_mac.kernel.clone(),
        owner,
        as_device: DeviceId::new(),
    }));

    let ask = json!({ "project": there, "path": "plan.txt", "into": "" });
    let refused = on_arc.bring(on_arc.agent(here), ask).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(refused.message.contains("is no member of"), "{refused:?}");
    assert!(!folder.join("plan.txt").exists());
}
