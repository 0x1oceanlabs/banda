//! A Project's Copies through the kernel's interface (ADR 0145, decision
//! 7): the kernel keeps them, a port makes and removes them, and a call
//! that names one sees the Copy's folder as its Project's.

use banda_kernel::{
    AgentId, Call, Caller, Code, CommandId, Copier, Environment, Kernel, Kind, Lost, Made, Module,
    Participant, PersonId, ProjectCopy, ProjectId, Refusal, Right,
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
            .module(Where)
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
