//! The git module through the kernel, as a Pane uses it, on repositories
//! the `git` program makes: each test's own, configured in the repository
//! alone, never in the Person's global config.

mod act;
mod checkpoints;
mod read;
mod stage;

use banda_environments::{Asks, How, Local, Recorded};
use banda_git::Git;
use banda_git::model::{
    Change, Changed, Commit, Contents, Diff, Done, Progress, Ref, Status, Step,
};
use banda_kernel::{
    AgentId, Call, Code, CommandId, EventFilter, Kernel, Kind, Module, Participant, PersonId,
    ProjectId, Refusal, Right, Scope, Whose,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// The agents module as git hears it: a turn begins and ends, a Thread
/// goes back, as the test says.
struct Agents;

#[async_trait::async_trait]
impl Module for Agents {
    fn name(&self) -> &'static str {
        "agents"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<Right> {
        Some(Right::Write)
    }

    fn kind(&self, _: &str) -> Option<Kind> {
        Some(Kind::Command)
    }

    /// `say { kind, thread, turn }` writes the fact `kind` about `thread`.
    async fn call(&self, call: Call, _: &str, fact: Value) -> Result<Value, Refusal> {
        let by = call.participant();
        call.command(move |tx| {
            let (kind, thread) = (fact["kind"].as_str().unwrap(), fact["thread"].as_str());
            tx.say(Raw(kind, &fact), thread, by)?;
            Ok(())
        })
        .await?;
        Ok(Value::Null)
    }
}

/// A module of the machine: with one, the machine keeps who its members
/// are as its engine stops.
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
        Err(Refusal::invalid("No such method."))
    }
}

struct World {
    kernel: Arc<Kernel>,
    owner: PersonId,
    project: ProjectId,
    folder: PathBuf,
    /// What the Projects' environment was asked to start, on the host.
    asks: Asks,
    _root: tempfile::TempDir,
}

impl World {
    /// The engine on `root`'s data, with git or without it, and what its
    /// environment is asked.
    async fn engine(root: &std::path::Path, owner: PersonId, git: bool) -> (Arc<Kernel>, Asks) {
        let environment = Recorded::new(Local);
        let asks = environment.asks();
        let builder = Kernel::builder(root, root.join(".data"), owner)
            .machine(root.join(".data/machine"))
            .environment(environment)
            .copier(banda_git::copy::Worktrees);
        let builder = if git {
            builder.module(Git::new())
        } else {
            builder
        };
        (
            builder.module(Agents).module(Desk).open().await.unwrap(),
            asks,
        )
    }

    /// A Project whose folder is no repository yet.
    async fn bare() -> World {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let (kernel, asks) = World::engine(root.path(), owner, true).await;
        let project = kernel
            .call(
                Participant::Person(owner),
                "projects.create",
                None,
                Some(CommandId::new()),
                json!({ "name": "Work" }),
            )
            .await
            .unwrap();
        let project: ProjectId = serde_json::from_value(project["id"].clone()).unwrap();
        let folder = kernel
            .project(project)
            .await
            .unwrap()
            .folder()
            .to_path_buf();
        World {
            kernel,
            owner,
            project,
            folder,
            asks,
            _root: root,
        }
    }

    /// The engine stopped, and started again on the same data, with git or
    /// without it, its Project open again.
    async fn restart(self, git: bool) -> World {
        let data = self._root.path().join(".data");
        let locks = [
            data.join(format!("projects/{}/project.lock", self.project)),
            data.join("machine/project.lock"),
        ];
        drop(self.kernel);
        let free = || {
            let free = |lock| std::fs::File::open(lock).is_ok_and(|file| file.try_lock().is_ok());
            locks.iter().all(free)
        };
        // A slow machine lets them go late, macOS's runners some seconds
        // on (#4045): the engine opens again once they are free.
        for tried in 0.. {
            if free() {
                break;
            }
            assert!(tried < 6000, "the engine never let its Project go");
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let (kernel, asks) = World::engine(self._root.path(), self.owner, git).await;
        for _ in 0..500 {
            if kernel.project(self.project).await.is_ok() {
                return World {
                    kernel,
                    asks,
                    ..self
                };
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the Project never opened again");
    }

    /// A Project whose folder is a repository with no commits, on `main`.
    async fn new() -> World {
        let world = World::bare().await;
        repository(&world.folder);
        world
    }

    /// Another Project of the same engine, named `name`, whose folder is a
    /// repository with no commits, on `main`.
    #[cfg(unix)]
    async fn project(&self, name: &str) -> (ProjectId, PathBuf) {
        let made = (self.kernel)
            .call(
                Participant::Person(self.owner),
                "projects.create",
                None,
                Some(CommandId::new()),
                json!({ "name": name }),
            )
            .await
            .unwrap();
        let project: ProjectId = serde_json::from_value(made["id"].clone()).unwrap();
        let folder = self
            .kernel
            .project(project)
            .await
            .unwrap()
            .folder()
            .to_path_buf();
        repository(&folder);
        (project, folder)
    }

    /// Makes `.git/hooks/<name>` run `script`.
    #[cfg(unix)]
    fn hook(&self, name: &str, script: &str) {
        executable(&self.folder.join(".git/hooks").join(name), script);
    }

    /// A repository with one commit on `main`: `a.txt`, `b.txt`, `d.txt`.
    async fn committed() -> World {
        let world = World::new().await;
        world.write("a.txt", "one\ntwo\nthree\n");
        world.write("b.txt", "bee\nbee\nbee\nbee\nbee\n");
        world.write("d.txt", "doomed\n");
        world.commit("first");
        world
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        let person = Participant::Person(self.owner);
        self.kernel
            .call(person, method, Some(self.project), None, params)
            .await
    }

    /// The engine started again as another's machine: the one who had it is
    /// a viewer of it now, whose calls this world's are from here.
    async fn read_only(mut self) -> World {
        let viewer = std::mem::replace(&mut self.owner, PersonId::new());
        let mut world = self.restart(true).await;
        let lower = json!({ "person": viewer, "role": "viewer" });
        let (by, command) = (Participant::Person(world.owner), Some(CommandId::new()));
        let call = world.kernel.call(by, "members.role", None, command, lower);
        call.await.unwrap();
        world.owner = viewer;
        world
    }

    /// The agents module says `kind` about turn `turn` of Thread `thread`.
    async fn say(&self, kind: &str, thread: &str, turn: &str) {
        self.tell(json!({ "kind": kind, "thread": thread, "turn": turn }))
            .await;
    }

    /// The agents module says `kind` about Thread `thread` as a whole, as
    /// `thread.deleted` does: the fact names no turn.
    async fn say_of_thread(&self, kind: &str, thread: &str) {
        self.tell(json!({ "kind": kind, "thread": thread })).await;
    }

    /// The agents module writes `fact`, which names its kind and Thread.
    async fn tell(&self, fact: Value) {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .call(
                person,
                "agents.say",
                Some(self.project),
                Some(CommandId::new()),
                fact,
            )
            .await
            .unwrap();
    }

    /// The checkpoints kept, once git has kept `count`.
    async fn checkpoints(&self, count: usize) -> Vec<String> {
        for _ in 0..500 {
            let refs = self.git(&["for-each-ref", "--format=%(refname)", "refs/banda/"]);
            let refs: Vec<String> = refs.lines().map(str::to_owned).collect();
            if refs.len() == count {
                return refs;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("git kept no {count} checkpoints");
    }

    async fn ask<T: DeserializeOwned>(&self, method: &str, params: Value) -> T {
        let answer = self.call(method, params).await.unwrap();
        serde_json::from_value(answer).unwrap()
    }

    async fn status(&self) -> Status {
        self.ask("git.status", json!({})).await
    }

    async fn diff(&self, ask: Value) -> Diff {
        self.ask("git.diff", ask).await
    }

    /// Runs git in the Project's folder, as the Person would, and says what
    /// it printed.
    fn git(&self, args: &[&str]) -> String {
        run_git(&self.folder, args)
    }

    /// A stream's pieces until it says how it ended, or for `within`.
    async fn stream(&self, method: &str, params: Value, within: u64) -> Vec<Value> {
        let person = Participant::Person(self.owner);
        let mut heard = self
            .kernel
            .stream(person, method, Some(self.project), params)
            .await
            .unwrap();
        let mut pieces = Vec::new();
        let end = tokio::time::Instant::now() + std::time::Duration::from_secs(within);
        while let Ok(Some(piece)) = tokio::time::timeout_at(end, heard.recv()).await {
            let ended = matches!(piece["kind"].as_str(), Some("done" | "failed"));
            pieces.push(piece);
            if ended {
                break;
            }
        }
        pieces
    }

    /// What git told the Thread `thread`'s Agent it did, in its facts
    /// `git.acted`, the first first.
    async fn acted(&self, thread: &str) -> Vec<String> {
        let project = self.kernel.project(self.project).await.unwrap();
        let filter = EventFilter {
            module: Some("git".into()),
            subject: Some(thread.into()),
            kinds: Some(vec!["git.acted".into()]),
        };
        let events = project.events_after(0, filter, usize::MAX).await.unwrap();
        events
            .into_iter()
            .map(|e| e.payload["notice"].as_str().unwrap().to_owned())
            .collect()
    }

    /// What `git.act` said as it went.
    async fn act(&self, ask: Value) -> Vec<Progress> {
        let pieces = self.stream("git.act", ask, 60).await;
        pieces
            .into_iter()
            .map(|p| serde_json::from_value(p).unwrap())
            .collect()
    }

    /// A bare repository beside the Project's folder, as its `origin`, with
    /// `main` pushed and followed.
    fn remote(&self) -> PathBuf {
        let remote = self._root.path().join("remote.git");
        run_git(
            self._root.path(),
            &[
                "init",
                "--quiet",
                "--bare",
                "--initial-branch=main",
                "remote.git",
            ],
        );
        self.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
        self.git(&["push", "--quiet", "-u", "origin", "main"]);
        remote
    }

    /// Another clone of the remote, as another Person's, which commits
    /// `path` on `branch` and pushes it.
    fn theirs(&self, branch: &str, path: &str) {
        let root = self._root.path();
        if !root.join("theirs").exists() {
            run_git(root, &["clone", "--quiet", "remote.git", "theirs"]);
            let theirs = root.join("theirs");
            run_git(&theirs, &["config", "user.name", "Bo"]);
            run_git(&theirs, &["config", "user.email", "bo@example.com"]);
            run_git(&theirs, &["config", "commit.gpgsign", "false"]);
        }
        let theirs = root.join("theirs");
        run_git(&theirs, &["checkout", "--quiet", "-B", branch]);
        std::fs::write(theirs.join(path), "theirs\n").unwrap();
        run_git(&theirs, &["add", "--all"]);
        run_git(&theirs, &["commit", "--quiet", "-m", "theirs"]);
        run_git(&theirs, &["push", "--quiet", "origin", branch]);
    }

    fn write(&self, path: &str, text: &str) {
        let file = self.folder.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// Commits all there is, and says the commit's sha.
    fn commit(&self, message: &str) -> String {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn index(&self) -> (Vec<u8>, std::time::SystemTime) {
        let index = self.folder.join(".git/index");
        let about = std::fs::metadata(&index).unwrap();
        (std::fs::read(&index).unwrap(), about.modified().unwrap())
    }
}

/// Makes `folder` a repository with no commits, on `main`, configured in
/// it alone.
fn repository(folder: &std::path::Path) {
    run_git(
        folder,
        &["-c", "init.defaultBranch=main", "init", "--quiet"],
    );
    run_git(folder, &["config", "user.name", "Ann"]);
    run_git(folder, &["config", "user.email", "ann@example.com"]);
    run_git(folder, &["config", "commit.gpgsign", "false"]);
}

/// Writes `text` to `file`, a program anyone may run.
#[cfg(unix)]
fn executable(file: &std::path::Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(file, text).unwrap();
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Makes the git the engine runs take every repository for another
/// user's, as git's own tests do; the git a test runs itself does not.
const OTHER_OWNER: &str = "GIT_TEST_ASSUME_DIFFERENT_OWNER";

/// Runs git in `folder`, and says what it printed.
fn run_git(folder: &std::path::Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(folder)
        .env_remove("GIT_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_WORK_TREE")
        .env_remove(OTHER_OWNER)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim_end().to_owned()
}

/// How `git.act` ended.
fn ended(said: &[Progress]) -> &Progress {
    said.last().expect("git.act said something")
}

fn failed(said: &[Progress]) -> &str {
    match ended(said) {
        Progress::Failed { message } => message,
        other => panic!("it did not fail: {other:?}"),
    }
}

fn done(said: &[Progress]) -> &Done {
    match ended(said) {
        Progress::Done { done } => done,
        other => panic!("it did not end well: {other:?}"),
    }
}

fn file<'a>(files: &'a [Changed], path: &str) -> &'a Changed {
    files
        .iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| panic!("{path} in {files:?}"))
}

fn paths(diff: &Diff) -> Vec<&str> {
    let mut paths: Vec<&str> = diff.files.iter().map(|f| f.path.as_str()).collect();
    paths.sort();
    paths
}

/// What the Diff sends to change the `n`th hunk of `path` in `diff`: the
/// hunk's lines and the file's objects, read from the patch as the Pane
/// reads them.
/// The patch of `path` in `diff`, and its objects from its `index` line.
fn patch_of<'a>(diff: &'a Diff, path: &str) -> (&'a str, &'a str, &'a str) {
    let start = (diff.patch.match_indices("diff --git "))
        .map(|(at, _)| at)
        .find(|at| {
            let line = diff.patch[*at..].lines().next().unwrap();
            line.ends_with(&format!(" b/{path}"))
        })
        .unwrap_or_else(|| panic!("{path} in {}", diff.patch));
    let file = &diff.patch[start..];
    let file = match file[1..].find("\ndiff --git ") {
        Some(end) => &file[..end + 1],
        None => file,
    };
    let ids = file
        .lines()
        .find_map(|line| line.strip_prefix("index "))
        .unwrap()
        .split(' ')
        .next()
        .unwrap();
    let (old_id, new_id) = ids.split_once("..").unwrap();
    (file, old_id, new_id)
}

fn hunk_of(diff: &Diff, path: &str, n: usize) -> Value {
    let (file, old_id, new_id) = patch_of(diff, path);
    let header = file
        .lines()
        .filter(|l| l.starts_with("@@ "))
        .nth(n)
        .unwrap();
    let ranges: Vec<u32> = header
        .trim_start_matches("@@ -")
        .split(" @@")
        .next()
        .unwrap()
        .split([' ', ',', '+'])
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect();
    let [old_start, old_lines, new_start, new_lines] = ranges[..] else {
        panic!("{header}")
    };
    let mut files = vec![path.to_owned()];
    files.extend(
        file.lines()
            .find_map(|line| line.strip_prefix("rename from "))
            .map(str::to_owned),
    );
    json!({
        "files": files,
        "hunk": {
            "old_start": old_start, "old_lines": old_lines,
            "new_start": new_start, "new_lines": new_lines,
            "old_id": old_id, "new_id": new_id,
        },
    })
}

/// A file of ten lines, to change at either end.
const TEN: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n";

/// The objects of `path` as `diff` drew it, as a file's revert sends them.
fn objects(diff: &Diff, path: &str) -> Value {
    let (_, old_id, new_id) = patch_of(diff, path);
    json!({ "old_id": old_id, "new_id": new_id })
}
