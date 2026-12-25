#![allow(dead_code)]

//! The test world: a kernel with the files module, a Project in a
//! throwaway folder, and calls as the Person and as an Agent.

use banda_files::Files;
use banda_kernel::{
    AgentId, Caller, CommandId, Kernel, Participant, PersonId, ProjectId, Refusal, Stream,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct World {
    pub kernel: Arc<Kernel>,
    pub owner: PersonId,
    pub project: ProjectId,
    pub folder: PathBuf,
    pub root: tempfile::TempDir,
}

/// The engine on the Projects and data in `root`.
async fn open(root: &Path, owner: PersonId) -> Arc<Kernel> {
    let files = Files::new()
        .config_in(root.join("config"))
        .thumbs_in(root.join(".cache"), Some(root.join(".thumbnails")));
    (Kernel::builder(root, root.join(".data"), owner).module(files))
        .open()
        .await
        .unwrap()
}

impl World {
    pub async fn new() -> World {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let kernel = open(root.path(), owner).await;
        let made = (kernel.call(
            Participant::Person(owner),
            "projects.create",
            None,
            Some(CommandId::new()),
            json!({ "name": "Work" }),
        ))
        .await
        .unwrap();
        let project: ProjectId = serde_json::from_value(made["id"].clone()).unwrap();
        let folder = kernel.project(project).await.unwrap().folder();
        let folder = dunce::canonicalize(folder).unwrap();
        World {
            kernel,
            owner,
            project,
            folder,
            root,
        }
    }

    /// The engine starts again, after `meanwhile`.
    pub async fn restart(&mut self, meanwhile: impl FnOnce()) {
        let data = self.root.path().join("none");
        let none = Kernel::builder(&data, data.join(".data"), self.owner);
        let was = std::mem::replace(&mut self.kernel, none.open().await.unwrap());
        drop(was);
        meanwhile();
        // One the engine before holds a moment more is closed.
        for _ in 0..500 {
            self.kernel = open(self.root.path(), self.owner).await;
            let listed = self.kernel.projects().await;
            if listed.iter().all(|one| one.closed.is_none()) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the Projects never opened again");
    }

    pub fn write(&self, path: &str, text: &str) {
        let path = self.folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Banda's settings folder, as the engine gives it the module.
    pub fn config(&self) -> PathBuf {
        self.root.path().join("config")
    }

    /// Banda's cache of files' small pictures.
    pub fn cache(&self) -> PathBuf {
        self.root.path().join(".cache")
    }

    /// freedesktop's cache of them, as the engine is given it.
    pub fn shared(&self) -> PathBuf {
        self.root.path().join(".thumbnails")
    }

    /// A folder beside the Project's, outside it.
    pub fn outside(&self) -> PathBuf {
        let outside = dunce::canonicalize(self.root.path())
            .unwrap()
            .join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.txt"), "secret").unwrap();
        outside
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .call(person, method, Some(self.project), None, params)
            .await
    }

    /// The call as an Agent's, whose pass walls it in the Project.
    pub async fn call_as_agent(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        let agent = Caller::agent(AgentId::new(), self.project);
        self.kernel.call(agent, method, None, None, params).await
    }

    pub async fn ask<T: DeserializeOwned>(&self, method: &str, params: Value) -> T {
        serde_json::from_value(self.call(method, params).await.unwrap()).unwrap()
    }

    /// The Agent's command, which its pass walls in the Project.
    pub async fn command_as_agent(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        let agent = Caller::agent(AgentId::new(), self.project);
        (self.kernel)
            .call(agent, method, None, Some(CommandId::new()), params)
            .await
    }

    /// The Person's command, as the window sends it, with an ID of its own.
    pub async fn command(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        self.command_as(CommandId::new(), method, params).await
    }

    /// The Person's command under `command`, as a window sends one again.
    pub async fn command_as(
        &self,
        command: CommandId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .call(person, method, Some(self.project), Some(command), params)
            .await
    }

    /// A stream asked as the Person: refused before it starts, or its
    /// first piece.
    pub async fn first(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        let person = Participant::Person(self.owner);
        let mut stream = (self.kernel)
            .stream(person, method, Some(self.project), params)
            .await?;
        Ok(stream.recv().await.unwrap_or(Value::Null))
    }

    /// A stream asked as an Agent, whose pass walls it in the Project.
    pub async fn stream_as_agent(&self, method: &str, params: Value) -> Result<Stream, Refusal> {
        let agent = Caller::agent(AgentId::new(), self.project);
        self.kernel.stream(agent, method, None, params).await
    }
}
