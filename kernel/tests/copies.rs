//! A Project's Copies through the kernel's interface (ADR 0145, decision
//! 7): the kernel keeps them, a port makes and removes them, and a call
//! that names one sees the Copy's folder as its Project's.

use banda_kernel::{
    AgentId, Call, Caller, Code, CommandId, Copier, Environment, Kernel, Kind, Lost, Made, Module,
    Participant, PersonId, ProjectCopy, ProjectId, Reach, Refusal, Right, Scope,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Says where its call's Project is: `where.folder`.
#[derive(Clone)]
struct Where;

#[async_trait::async_trait]
impl Module for Where {
    fn name(&self) -> &'static str {
        "where"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        (method == "folder").then_some(Right::Read)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        (method == "folder").then_some(Kind::Call)
    }

    async fn call(&self, call: Call, _: &str, _: Value) -> Result<Value, Refusal> {
        let project = call.project();
        Ok(json!({
            "folder": project.folder(),
            "own": project.own_folder(),
            "copy": project.copy().map(|copy| copy.name.clone()),
        }))
    }
}

/// A module of the machine, which is in no Project: `here.at` says where
/// a path its caller names is.
#[derive(Clone)]
struct Here;

#[async_trait::async_trait]
impl Module for Here {
    fn name(&self) -> &'static str {
        "here"
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn passes_reach(&self, method: &str) -> bool {
        method == "at"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        (method == "at").then_some(Right::Read)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        (method == "at").then_some(Kind::Call)
    }

    async fn call(&self, call: Call, _: &str, params: Value) -> Result<Value, Refusal> {
        let asked = params["path"].as_str().unwrap_or_default();
        Ok(json!(Reach::of_machine(&call, asked).await?.path()))
    }
}

/// Makes a Copy as a folder with a note of where it came from; a file
/// `work` in it is work that is nowhere else. It copies no folder that
/// holds a file `plain`.
struct Folders;

#[async_trait::async_trait]
impl Copier for Folders {
    async fn takes(&self, of: &Path, _: Arc<dyn Environment>) -> Result<(), Refusal> {
        match of.join("plain").exists() {
            true => Err(Refusal::invalid("A Copy needs git here, for now.")),
            false => Ok(()),
        }
    }

    async fn make(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        folder: &Path,
        name: &str,
    ) -> Result<Made, Refusal> {
        self.takes(of, environment).await?;
        std::fs::create_dir(folder).unwrap();
        std::fs::write(folder.join("of"), of.display().to_string()).unwrap();
        Ok(Made {
            branch: Some(format!("banda/{name}")),
            base: Some("abc".to_owned()),
            from: None,
        })
    }

    async fn again(
        &self,
        of: &Path,
        _: Arc<dyn Environment>,
        copy: &ProjectCopy,
    ) -> Result<(), Refusal> {
        std::fs::create_dir_all(&copy.folder).unwrap();
        std::fs::write(copy.folder.join("of"), of.display().to_string()).unwrap();
        Ok(())
    }

    async fn lost(&self, copy: &ProjectCopy, _: Arc<dyn Environment>) -> Result<Lost, Refusal> {
        let changed = u32::from(copy.folder.join("work").exists());
        Ok(Lost {
            changed,
            commits: 0,
        })
    }

    async fn remove(
        &self,
        _: &Path,
        _: Arc<dyn Environment>,
        copy: &ProjectCopy,
        _: bool,
    ) -> Result<(), Refusal> {
        std::fs::remove_dir_all(&copy.folder).unwrap();
        Ok(())
    }
}

struct World {
    _root: tempfile::TempDir,
    root: PathBuf,
    kernel: Arc<Kernel>,
    person: Participant,
    project: ProjectId,
    folder: PathBuf,
}

impl World {
    async fn new() -> World {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_owned();
        let owner = PersonId::new();
        let kernel = Kernel::builder(&root, root.join(".data"), owner)
            .machine(root.join(".machine"))
            .module(Where)
            .module(Here)
            .copier(Folders)
            .open()
            .await
            .unwrap();
        let person = Participant::Person(owner);
        let made = kernel
            .call(
                person,
                "projects.create",
                None,
                Some(CommandId::new()),
                json!({ "name": "Work" }),
            )
            .await
            .unwrap();
        World {
            _root: dir,
            root,
            kernel,
            person,
            project: serde_json::from_value(made["id"].clone()).unwrap(),
            folder: PathBuf::from(made["folder"].as_str().unwrap()),
        }
    }

    async fn own(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        let command = Some(CommandId::new());
        self.kernel
            .call(self.person, method, None, command, params)
            .await
    }

    async fn copy(&self, name: &str) -> Result<ProjectCopy, Refusal> {
        let made = (self.own(
            "projects.copy",
            json!({ "project": self.project, "name": name }),
        ))
        .await?;
        Ok(serde_json::from_value(made).unwrap())
    }

    /// What `where.folder` answers a call that names `copy`.
    async fn at(&self, copy: Option<&str>) -> Result<Value, Refusal> {
        let project = Some(self.project);
        let answer = (self.kernel)
            .answer_in(
                self.person,
                "where.folder",
                project,
                copy,
                None,
                None,
                Value::Null,
            )
            .await?;
        Ok(answer.value)
    }
}

#[tokio::test]
async fn a_project_keeps_its_copies_and_a_call_that_names_one_is_in_its_folder() {
    let world = World::new().await;
    let made = world.copy("quiet-sounds-3f2a").await.unwrap();
    // A folder of its own, outside the Project's, under the root's copies.
    assert!(
        made.folder.starts_with(world.root.join("copies")),
        "{made:?}"
    );
    assert!(made.folder.ends_with("quiet-sounds-3f2a"));
    assert!(!made.folder.starts_with(&world.folder));
    assert_eq!(made.branch.as_deref(), Some("banda/quiet-sounds-3f2a"));
    let of = std::fs::read_to_string(made.folder.join("of")).unwrap();
    assert_eq!(
        Path::new(&of),
        world.folder,
        "made from the Project's folder"
    );

    let listed = (world.own("projects.copies", json!({ "project": world.project })))
        .await
        .unwrap();
    assert_eq!(listed, json!([made]));

    // A call that names none is in the Project's folder; one that names
    // the Copy is in the Copy's, of the same Project.
    let plain = world.at(None).await.unwrap();
    assert_eq!(
        plain,
        json!({ "folder": world.folder, "own": world.folder, "copy": null })
    );
    let there = world.at(Some("quiet-sounds-3f2a")).await.unwrap();
    assert_eq!(
        there,
        json!({ "folder": made.folder, "own": world.folder, "copy": "quiet-sounds-3f2a" })
    );
    let none = world.at(Some("other")).await.unwrap_err();
    assert_eq!(none.code, Code::NotFound, "{none:?}");
}

#[tokio::test]
async fn a_copy_is_named_once_and_plainly_and_only_of_a_folder_its_copier_takes() {
    let world = World::new().await;
    world.copy("one").await.unwrap();
    let twice = world.copy("one").await.unwrap_err();
    assert_eq!(twice.code, Code::Conflict, "{twice:?}");
    for bad in ["", "A b", "../x", "a/b"] {
        let refused = world.copy(bad).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{bad:?}: {refused:?}");
    }
    // What its copier refuses, it says, before anyone asks and after,
    // and keeps no Copy of.
    let may = || world.own("projects.may_copy", json!({ "project": world.project }));
    assert_eq!(may().await.unwrap(), json!({}));
    std::fs::write(world.folder.join("plain"), "").unwrap();
    assert_eq!(
        may().await.unwrap(),
        json!({ "why": "A Copy needs git here, for now." })
    );
    let refused = world.copy("two").await.unwrap_err();
    assert_eq!(refused.message, "A Copy needs git here, for now.");
    let listed = (world.own("projects.copies", json!({ "project": world.project })))
        .await
        .unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_copy_is_removed_only_when_nothing_is_lost_unless_all_is_said() {
    let world = World::new().await;
    let made = world.copy("worked").await.unwrap();
    let ask = |all: bool| json!({ "project": world.project, "name": "worked", "all": all });
    let lost = || {
        world.own(
            "projects.copy_lost",
            json!({ "project": world.project, "name": "worked" }),
        )
    };
    assert_eq!(lost().await.unwrap(), json!({ "changed": 0, "commits": 0 }));

    std::fs::write(made.folder.join("work"), "mine").unwrap();
    assert_eq!(lost().await.unwrap(), json!({ "changed": 1, "commits": 0 }));
    let refused = world.own("projects.uncopy", ask(false)).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(
        refused.message.contains("1 file changed, not committed"),
        "{refused:?}"
    );
    assert!(made.folder.is_dir(), "nothing went");

    world.own("projects.uncopy", ask(true)).await.unwrap();
    assert!(!made.folder.exists());
    let listed = (world.own("projects.copies", json!({ "project": world.project })))
        .await
        .unwrap();
    assert_eq!(listed, json!([]));

    // One whose folder is gone already is only forgotten.
    let gone = world.copy("gone").await.unwrap();
    std::fs::remove_dir_all(&gone.folder).unwrap();
    let ask = json!({ "project": world.project, "name": "gone" });
    world.own("projects.uncopy", ask).await.unwrap();
}

#[tokio::test]
async fn a_copy_whose_folder_was_removed_by_hand_is_made_again() {
    let world = World::new().await;
    let made = world.copy("lost").await.unwrap();
    std::fs::write(made.folder.join("work"), "mine").unwrap();
    let project = world.kernel.project(world.project).await.unwrap();
    // Its folder there, it is as it is.
    project.copy_again("lost").await.unwrap();
    assert!(made.folder.join("work").is_file(), "nothing was made over");
    // Gone, it is made again in the same place, and kept as it was.
    std::fs::remove_dir_all(made.folder.parent().unwrap()).unwrap();
    let again = project.copy_again("lost").await.unwrap();
    assert_eq!(again, made);
    assert!(made.folder.join("of").is_file(), "made again");
    let refused = project.copy_again("never").await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound, "{refused:?}");
}

/// An Agent's pass keeps it in its own Project: it reads no other's
/// Copies, nor what removing one would lose (ADR 0019, decision 2).
#[tokio::test]
async fn an_agents_pass_reads_only_its_own_projects_copies() {
    let world = World::new().await;
    world.copy("mine").await.unwrap();
    let other = (world.own("projects.create", json!({ "name": "Other" })))
        .await
        .unwrap();
    let other: ProjectId = serde_json::from_value(other["id"].clone()).unwrap();
    let agent = || Caller::agent(AgentId::new(), other);
    for (method, params) in [
        ("projects.copies", json!({ "project": world.project })),
        (
            "projects.copy_lost",
            json!({ "project": world.project, "name": "mine" }),
        ),
    ] {
        let refused = (world.kernel.call(agent(), method, None, None, params))
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{method}: {refused:?}");
    }
    let own = json!({ "project": other });
    let listed = world
        .kernel
        .call(agent(), "projects.copies", None, None, own);
    assert_eq!(listed.await.unwrap(), json!([]));
}

/// An Agent whose pass names a Copy acts there with no word of its own
/// (ADR 0145, decision 7): a call of its that names none is in its Copy's
/// folder, and it names no other Copy. A pass that names none may name
/// any Copy of its Project. The kernel's own methods take either.
#[tokio::test]
async fn a_call_under_a_pass_that_names_a_copy_is_held_in_that_copy() {
    let world = World::new().await;
    let mine = world.copy("mine").await.unwrap();
    let other = world.copy("other").await.unwrap();
    let in_mine = || Caller::agent(AgentId::new(), world.project).in_copy("mine");
    let in_folder = || Caller::agent(AgentId::new(), world.project);
    let at = async |caller: Caller, copy: Option<&'static str>| {
        let project = Some(world.project);
        let answer = (world.kernel)
            .answer_in(
                caller,
                "where.folder",
                project,
                copy,
                None,
                None,
                Value::Null,
            )
            .await;
        answer.map(|answer| answer.value["folder"].clone())
    };
    assert_eq!(at(in_mine(), None).await.unwrap(), json!(mine.folder));
    assert_eq!(
        at(in_mine(), Some("mine")).await.unwrap(),
        json!(mine.folder)
    );
    let refused = at(in_mine(), Some("other")).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    // One that works in the Project's folder, as its Harness's shells.
    assert_eq!(at(in_folder(), None).await.unwrap(), json!(world.folder));
    assert_eq!(
        at(in_folder(), Some("other")).await.unwrap(),
        json!(other.folder)
    );

    let ask = json!({ "project": world.project });
    let listed = world
        .kernel
        .call(in_mine(), "projects.copies", None, None, ask);
    assert_eq!(listed.await.unwrap().as_array().unwrap().len(), 2);
    // Its Copy removed since: its call says so, and acts nowhere else.
    let gone = json!({ "project": world.project, "name": "mine" });
    world.own("projects.uncopy", gone).await.unwrap();
    assert_eq!(at(in_mine(), None).await.unwrap_err().code, Code::NotFound);
}

/// A module of the machine is seen in no Project's Copy, so a pass that
/// names one still reaches it; a path its Agent names there starts at its
/// Copy's folder, and is held in it. A pass that names none, as a
/// Harness's shells', starts its paths in the Copy its call names, where
/// its Project has one of that name.
#[tokio::test]
async fn a_module_of_the_machine_takes_a_pass_that_names_a_copy_and_starts_its_paths_there() {
    let world = World::new().await;
    let mine = world.copy("mine").await.unwrap();
    let in_mine = || Caller::agent(AgentId::new(), world.project).in_copy("mine");
    let in_folder = || Caller::agent(AgentId::new(), world.project);
    let at = async |caller: Caller, path: &str, copy: Option<&'static str>| {
        let ask = json!({ "path": path });
        let answer = (world.kernel).answer_in(caller, "here.at", None, copy, None, None, ask);
        answer.await.map(|answer| answer.value)
    };
    let real = |path: &Path| dunce::canonicalize(path).unwrap();
    let there = at(in_mine(), "of", None).await.unwrap();
    assert_eq!(there, json!(real(&mine.folder).join("of")));
    let here = at(in_folder(), "a.txt", None).await.unwrap();
    assert_eq!(here, json!(real(&world.folder).join("a.txt")));
    // Held in its Copy: the Project's own folder is outside it.
    let outside = world.folder.join("a.txt");
    let refused = at(in_mine(), outside.to_str().unwrap(), None)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    // Its shells say the Copy they run in: their paths start there, and
    // are held in it.
    let named = at(in_folder(), "a.txt", Some("mine")).await.unwrap();
    assert_eq!(named, json!(real(&mine.folder).join("a.txt")));
    let refused = at(in_folder(), outside.to_str().unwrap(), Some("mine"))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    // A Copy its Project has not: where it was.
    let none = at(in_folder(), "a.txt", Some("gone")).await.unwrap();
    assert_eq!(none, json!(real(&world.folder).join("a.txt")));
    // A pass that names a Copy keeps to it.
    let held = at(in_mine(), "of", Some("gone")).await.unwrap_err();
    assert_eq!(held.code, Code::Forbidden, "{held:?}");
}

/// A Project says whether what starts in it starts in a Copy: its Person
/// sets it, its summary says it, and a scratch Project takes none.
#[tokio::test]
async fn a_project_says_whether_what_starts_in_it_starts_in_a_copy() {
    let world = World::new().await;
    let set = |project: ProjectId, to: bool| {
        world.own(
            "projects.update",
            json!({ "project": project, "starts_in_copy": to }),
        )
    };
    assert_eq!(
        set(world.project, true).await.unwrap()["starts_in_copy"],
        true
    );
    let listed = world.own("projects.list", Value::Null).await.unwrap();
    assert_eq!(listed[0]["starts_in_copy"], true);
    let off = set(world.project, false).await.unwrap();
    assert_eq!(off.get("starts_in_copy"), None, "left out when it is off");

    let scratch = (world.own("projects.create", json!({ "scratch": true })))
        .await
        .unwrap();
    let scratch: ProjectId = serde_json::from_value(scratch["id"].clone()).unwrap();
    assert_eq!(set(scratch, true).await.unwrap_err().code, Code::Invalid);
}

/// The root's own folders are no Project's: one named as they are would
/// take every Project's Copies, or the scratch Projects, as its own work.
#[tokio::test]
async fn no_project_is_made_in_the_roots_own_folders() {
    let world = World::new().await;
    for name in ["copies", "Copies", "scratch", "SCRATCH"] {
        let refused = (world.own("projects.create", json!({ "name": name })))
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{name}: {refused:?}");
    }
    world
        .own("projects.create", json!({ "name": "copies of mine" }))
        .await
        .unwrap();
}

/// A Project with Copies is not removed: forgotten with it, nothing would
/// find their folders again. And a method that acts in no Project's
/// folder takes no Copy.
#[tokio::test]
async fn a_project_with_copies_is_not_removed_and_the_kernels_own_methods_take_no_copy() {
    let world = World::new().await;
    world.copy("kept").await.unwrap();
    let ask = || json!({ "project": world.project });
    let refused = world.own("projects.remove", ask()).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("kept"), "{refused:?}");
    let gone = json!({ "project": world.project, "name": "kept" });
    world.own("projects.uncopy", gone).await.unwrap();
    world.own("projects.remove", ask()).await.unwrap();

    let named = (world.kernel)
        .answer_in(
            world.person,
            "projects.list",
            None,
            Some("kept"),
            None,
            None,
            Value::Null,
        )
        .await
        .unwrap_err();
    assert_eq!(named.code, Code::Invalid, "{named:?}");
}

#[tokio::test]
async fn a_projects_copies_are_kept_across_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (root, owner) = (dir.path().to_owned(), PersonId::new());
    let open = || async {
        Kernel::builder(&root, root.join(".data"), owner)
            .module(Where)
            .copier(Folders)
            .open()
            .await
            .unwrap()
    };
    let person = Participant::Person(owner);
    let kernel = open().await;
    let made = kernel
        .call(
            person,
            "projects.create",
            None,
            Some(CommandId::new()),
            json!({ "name": "Work" }),
        )
        .await
        .unwrap();
    let ask = json!({ "project": made["id"], "name": "kept" });
    let copy = kernel
        .call(person, "projects.copy", None, Some(CommandId::new()), ask)
        .await
        .unwrap();
    drop(kernel);
    let kernel = open().await;
    let listed = kernel
        .call(
            person,
            "projects.copies",
            None,
            None,
            json!({ "project": made["id"] }),
        )
        .await
        .unwrap();
    assert_eq!(listed, json!([copy]));
}
