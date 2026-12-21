//! The git module through the kernel, as a Pane uses it, on repositories
//! the `git` program makes: each test's own, configured in the repository
//! alone, never in the Person's global config.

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

#[tokio::test]
async fn projects_share_only_an_opaque_key_for_the_same_network_origin() {
    let world = World::bare().await;
    let mut keys = Vec::new();
    for remote in [
        "git@example.org:org/r.git",
        "https://example.org/org/r",
        "https://example.org/other/r",
        "",
    ] {
        let folder = tempfile::tempdir().unwrap();
        repository(folder.path());
        if !remote.is_empty() {
            run_git(folder.path(), &["remote", "add", "origin", remote]);
        }
        let added = world
            .kernel
            .call(
                Participant::Person(world.owner),
                "projects.add",
                None,
                Some(CommandId::new()),
                json!({"folder":folder.path()}),
            )
            .await
            .unwrap();
        assert!(!added.to_string().contains("example.org"));
        keys.push(added["source"].clone());
    }
    assert!(keys[0].is_string());
    assert_eq!(keys[0], keys[1]);
    assert_ne!(keys[1], keys[2]);
    assert!(keys[3].is_null());
}

/// A sidebar subscribed to Projects must hear a change even if no git
/// pane is open. The repository itself appears after its Project.
#[tokio::test]
async fn origin_changes_refresh_the_open_project_and_its_linked_worktree() {
    let world = World::committed().await;
    let linked = tempfile::tempdir().unwrap();
    let path = linked.path().join("checkout");
    world.git(&["worktree", "add", "--detach", path.to_str().unwrap()]);
    let person = Participant::Person(world.owner);
    world
        .kernel
        .call(
            person,
            "projects.add",
            None,
            Some(CommandId::new()),
            json!({"folder": path}),
        )
        .await
        .unwrap();
    let list = async || {
        world
            .kernel
            .call(person, "projects.listed", None, None, Value::Null)
            .await
            .unwrap()
    };
    let before = list().await;
    assert_eq!(before["projects"].as_array().unwrap().len(), 2);
    let mut at = before["at"].as_i64().unwrap();
    let mut last = Value::Null;
    let changed = async |at: i64, last: Value| {
        tokio::time::timeout(std::time::Duration::from_secs(15), async {
            loop {
                let listed = list().await;
                let now = listed["at"].as_i64().unwrap();
                let projects = &listed["projects"];
                let key = &projects[0]["source"];
                if now >= at + 2 && key != &last && key == &projects[1]["source"] {
                    return (now, key.clone());
                }
                tokio::time::sleep(std::time::Duration::from_millis(40)).await;
            }
        })
        .await
        .expect("both source changes were published")
    };
    world.git(&["remote", "add", "origin", "git@github.com:org/banda.git"]);
    (at, last) = changed(at, last).await;
    assert!(last.is_string());
    world.git(&[
        "remote",
        "set-url",
        "origin",
        "git@github.com:org/other.git",
    ]);
    (at, last) = changed(at, last).await;
    let other = last.clone();
    assert!(other.is_string());
    // Both watches must survive a broken config until it is repaired.
    let config = world.folder.join(".git/config");
    let valid = std::fs::read(&config).unwrap();
    std::fs::write(&config, "[unfinished\n").unwrap();
    (at, last) = changed(at, last).await;
    assert!(last.is_null());
    std::fs::write(config, valid).unwrap();
    (at, last) = changed(at, last).await;
    assert_eq!(last, other);
    world.git(&["remote", "remove", "origin"]);
    assert!(changed(at, last).await.1.is_null());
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

#[tokio::test]
async fn a_clean_repository_has_its_branch_and_head_and_no_changes() {
    let world = World::committed().await;
    let status = world.status().await;
    assert!(status.repo);
    assert_eq!(status.branch.as_deref(), Some("main"));
    assert_eq!(status.head, Some(world.git(&["rev-parse", "HEAD"])));
    assert_eq!(status.default_branch.as_deref(), Some("main"));
    assert_eq!(
        (status.upstream, status.ahead, status.behind),
        (None, None, None)
    );
    assert!(status.files.is_empty());
    assert_eq!((status.added, status.removed), (0, 0));
}

#[tokio::test]
async fn a_dirty_repository_says_each_change_with_its_lines() {
    let world = World::committed().await;
    world.write("a.txt", "one\n2\nthree\nfour\n");
    world.git(&["mv", "b.txt", "c.txt"]);
    std::fs::remove_file(world.folder.join("d.txt")).unwrap();
    world.write("new.txt", "fresh\n");
    world.write("staged.txt", "in\nthe\nindex\n");
    world.git(&["add", "staged.txt"]);

    let status = world.status().await;
    let a = file(&status.files, "a.txt");
    assert_eq!(
        (a.status, a.staged, a.added, a.removed),
        (Change::Modified, Some(false), 2, 1)
    );
    let c = file(&status.files, "c.txt");
    assert_eq!(
        (c.status, c.old_path.as_deref()),
        (Change::Renamed, Some("b.txt"))
    );
    assert_eq!((c.staged, c.added, c.removed), (Some(true), 0, 0));
    let d = file(&status.files, "d.txt");
    assert_eq!(
        (d.status, d.staged, d.removed),
        (Change::Deleted, Some(false), 1)
    );
    let new = file(&status.files, "new.txt");
    assert_eq!((new.status, new.added), (Change::Untracked, 1));
    let staged = file(&status.files, "staged.txt");
    assert_eq!(
        (staged.status, staged.staged, staged.added),
        (Change::Added, Some(true), 3)
    );
    assert_eq!(status.files.len(), 5);
    assert_eq!((status.added, status.removed), (6, 2));
}

#[tokio::test]
async fn untracked_files_count_with_their_lines_as_uncommitted_shows_them() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    world.write("new/one.txt", "1\n2\n");
    world.write("new/deep/two.txt", "no newline at its end");
    std::fs::write(world.folder.join("logo.png"), b"\x89PNG\0\0\0").unwrap();

    let status = world.status().await;
    // Each file of a new folder is one of its own.
    let one = file(&status.files, "new/one.txt");
    assert_eq!((one.status, one.added), (Change::Untracked, 2));
    assert_eq!(file(&status.files, "new/deep/two.txt").added, 1);
    assert_eq!(file(&status.files, "logo.png").added, 0);
    assert_eq!(status.files.len(), 4);
    assert_eq!((status.added, status.removed), (4, 1));
    // As many as the Diff of what is not committed has.
    let diff = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(diff.files.len(), 4);
    let lines: u32 = diff.files.iter().map(|f| f.added).sum();
    assert_eq!(lines, status.added);
}

#[tokio::test]
async fn a_branch_with_an_upstream_is_ahead_and_behind_it() {
    let world = World::committed().await;
    let first = world.git(&["rev-parse", "HEAD"]);
    world.write("a.txt", "theirs\n");
    world.commit("theirs");
    world.git(&["remote", "add", "origin", "../nowhere"]);
    world.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    world.git(&["reset", "--quiet", "--hard", &first]);
    world.git(&["config", "branch.main.remote", "origin"]);
    world.git(&["config", "branch.main.merge", "refs/heads/main"]);
    world.write("e.txt", "ours\n");
    world.commit("ours");
    world.write("f.txt", "ours too\n");
    world.commit("ours too");

    let status = world.status().await;
    assert_eq!(status.upstream.as_deref(), Some("origin/main"));
    assert_eq!((status.ahead, status.behind), (Some(2), Some(1)));
}

#[tokio::test]
async fn the_default_checked_out_with_no_upstream_is_compared_with_the_remote_copy() {
    let world = World::committed().await;
    world.git(&["branch", "master"]);
    world.git(&["remote", "add", "origin", "../nowhere"]);
    world.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    world.write("e.txt", "ours\n");
    world.commit("ours");

    let changes = world.diff(json!({ "scope": { "kind": "changes" } })).await;
    // As the status counts it: not `master`, the next name tried.
    let base = changes.base.as_ref().map(|base| base.name.as_str());
    assert_eq!(base, Some("origin/main"));
    assert_eq!(paths(&changes), ["e.txt"]);
    assert_eq!(world.status().await.ahead_of_default, Some(1));
}

#[tokio::test]
async fn a_branch_that_only_started_from_the_remotes_default_is_not_pushed_yet() {
    // As a Copy's branch is made (ADR 0145): it follows `origin/main`,
    // which then moves on.
    let world = World::committed().await;
    world.git(&["remote", "add", "origin", "../nowhere"]);
    world.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    world.git(&["switch", "--quiet", "-c", "banda/c"]);
    world.git(&["branch", "--quiet", "--set-upstream-to=origin/main"]);
    world.write("e.txt", "ours\n");
    world.commit("ours");
    world.git(&["switch", "--quiet", "main"]);
    world.write("g.txt", "theirs\n");
    world.commit("theirs");
    world.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    world.git(&["switch", "--quiet", "banda/c"]);

    let status = world.status().await;
    assert_eq!(status.upstream, None, "not its own name: not pushed");
    assert_eq!((status.ahead, status.behind), (None, None));
    assert_eq!(status.ahead_of_default, Some(1));
}

#[tokio::test]
async fn a_branch_never_pushed_counts_its_commits_past_the_default() {
    let world = World::committed().await;
    world.remote();
    assert_eq!(world.status().await.ahead_of_default, None);
    world.git(&["switch", "--quiet", "-c", "fresh"]);
    assert_eq!(world.status().await.ahead_of_default, Some(0));
    world.write("e.txt", "ours\n");
    world.commit("ours");
    assert_eq!(world.status().await.ahead_of_default, Some(1));
}

#[tokio::test]
async fn a_repository_with_no_commits_has_a_branch_but_no_head() {
    let world = World::new().await;
    world.write("first.txt", "hello\nworld\n");
    world.write("later.txt", "later\n");
    world.git(&["add", "first.txt"]);

    let status = world.status().await;
    assert!(status.repo);
    assert_eq!(
        (status.branch.as_deref(), status.head),
        (Some("main"), None)
    );
    assert_eq!(status.default_branch, None);
    let first = file(&status.files, "first.txt");
    assert_eq!((first.status, first.added), (Change::Added, 2));
    assert_eq!(file(&status.files, "later.txt").status, Change::Untracked);

    let uncommitted = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(paths(&uncommitted), ["first.txt", "later.txt"]);
    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    assert_eq!(paths(&staged), ["first.txt"]);
    assert!(staged.patch.contains("+hello"), "{}", staged.patch);
    let changes = world.diff(json!({ "scope": { "kind": "changes" } })).await;
    assert_eq!(paths(&changes), ["first.txt", "later.txt"]);
    assert_eq!(changes.base, None);
    let commits: Vec<Commit> = world.ask("git.commits", json!({})).await;
    assert!(commits.is_empty());
    let refs: Vec<Ref> = world.ask("git.refs", json!({})).await;
    assert!(refs.is_empty());
}

#[tokio::test]
async fn changes_compare_a_feature_branch_and_its_work_with_where_it_left_main() {
    let world = World::committed().await;
    world.git(&["switch", "--quiet", "-c", "feature"]);
    world.write("feature.txt", "a feature\n");
    world.commit("a feature");
    world.git(&["switch", "--quiet", "main"]);
    world.write("main.txt", "main moves on\n");
    let left = world.git(&["merge-base", "main", "feature"]);
    world.commit("main moves on");
    world.git(&["switch", "--quiet", "feature"]);
    world.write("a.txt", "one\ntwo\nthree\nand more\n");
    world.write("untracked.txt", "not yet added\n");
    let before = world.git(&["status", "--porcelain"]);

    let changes = world.diff(json!({ "scope": { "kind": "changes" } })).await;
    let base = changes.base.as_ref().unwrap();
    assert_eq!(
        (base.name.as_str(), base.sha.as_str()),
        ("main", left.as_str())
    );
    assert_eq!(paths(&changes), ["a.txt", "feature.txt", "untracked.txt"]);
    assert!(!changes.truncated);
    assert!(
        changes
            .patch
            .contains("diff --git a/untracked.txt b/untracked.txt")
    );
    assert!(changes.patch.contains("+and more"));
    assert!(
        !changes.patch.contains("main.txt"),
        "main's own commit is not the branch's"
    );

    let uncommitted = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(paths(&uncommitted), ["a.txt", "untracked.txt"]);
    assert_eq!(uncommitted.base, None);

    let named = world
        .diff(json!({ "scope": { "kind": "changes", "base": "main" } }))
        .await;
    assert_eq!(paths(&named), paths(&changes));
    assert_eq!(
        world.git(&["status", "--porcelain"]),
        before,
        "the index is as it was"
    );

    let commits: Vec<Commit> = world.ask("git.commits", json!({})).await;
    let subjects: Vec<&str> = commits.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["a feature"]);
    let commit = &commits[0];
    assert_eq!(commit.sha, world.git(&["rev-parse", "HEAD"]));
    assert!(commit.sha.starts_with(&commit.short));
    assert_eq!(commit.author, "Ann");
    assert!(commit.time > 1_700_000_000);

    let unknown = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "changes", "base": "nowhere" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(unknown.code, Code::NotFound);
}

#[tokio::test]
async fn a_short_sha_names_its_commit_on_github_where_the_folder_has_it_and_a_remote_there() {
    let world = World::committed().await;
    let head = world.git(&["rev-parse", "HEAD"]);
    let tree = world.git(&["rev-parse", "HEAD^{tree}"]);
    let asked = json!({ "shas": [&head[..7], "0000000", "not-a-sha", &tree[..12], &head] });

    // No remote on github.com: nothing is a link.
    let none: Vec<Option<String>> = world.ask("git.named", asked.clone()).await;
    assert_eq!(none, [None, None, None, None, None]);

    world.git(&["remote", "add", "origin", "git@github.com:octo/app.git"]);
    let named: Vec<Option<String>> = world.ask("git.named", asked).await;
    let address = Some(format!("https://github.com/octo/app/commit/{head}"));
    // A commit by its start or whole; never a tree, nor a word.
    assert_eq!(named, [address.clone(), None, None, None, address]);
}

#[tokio::test]
async fn staged_is_the_index_against_head() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    world.git(&["add", "a.txt"]);
    world.write("b.txt", "unstaged\n");
    world.write("untracked.txt", "no\n");

    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    assert_eq!(paths(&staged), ["a.txt"]);
    assert_eq!((staged.files[0].added, staged.files[0].removed), (1, 1));
    assert!(staged.patch.contains("+TWO"));
}

#[tokio::test]
async fn a_repository_of_sha256_objects_is_compared_with_its_own_empty_tree() {
    let world = World::bare().await;
    world.git(&["init", "--quiet", "--object-format=sha256"]);
    world.write("first.txt", "hello\nworld\n");
    world.git(&["add", "first.txt"]);

    let status = world.status().await;
    assert_eq!(file(&status.files, "first.txt").added, 2);
    let first = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    assert_eq!(paths(&first), ["first.txt"]);
    assert!(first.patch.contains("+hello"), "{}", first.patch);
}

#[tokio::test]
async fn a_commit_is_compared_with_its_parent_and_the_first_with_nothing() {
    let world = World::committed().await;
    let root = world.git(&["rev-parse", "HEAD"]);
    world.write("a.txt", "one\ntwo\nthree\nfour\n");
    let second = world.commit("second");
    world.write("a.txt", "later work\n");

    let commit = world
        .diff(json!({ "scope": { "kind": "commit", "sha": second } }))
        .await;
    assert_eq!(paths(&commit), ["a.txt"]);
    assert_eq!((commit.files[0].added, commit.files[0].removed), (1, 0));
    assert!(commit.patch.contains("+four") && !commit.patch.contains("later work"));

    let first = world
        .diff(json!({ "scope": { "kind": "commit", "sha": root[..12] } }))
        .await;
    assert_eq!(paths(&first), ["a.txt", "b.txt", "d.txt"]);
    assert!(first.patch.contains("new file mode"));

    let missing = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "commit", "sha": "deadbeef" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(missing.code, Code::NotFound);
    let option = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "commit", "sha": "--output=x" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(option.code, Code::Invalid);
}

#[tokio::test]
async fn a_compare_shows_what_the_head_changed_since_it_left_the_base() {
    let world = World::committed().await;
    world.git(&["checkout", "--quiet", "-b", "feature"]);
    world.write("a.txt", "one\ntwo\nthree\nfeature\n");
    let head = world.commit("feature");
    world.git(&["checkout", "--quiet", "-"]);
    world.write("b.txt", "the base moved on\n");
    let base = world.commit("base");

    let compare = world
        .diff(json!({ "scope": { "kind": "compare", "base": base, "head": head } }))
        .await;
    assert_eq!(
        paths(&compare),
        ["a.txt"],
        "the base's own commit is not the head's"
    );
    assert!(compare.patch.contains("+feature"));

    // A commit the folder lacks, of a repository not on github.com, is
    // fetched from nowhere.
    let elsewhere = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "commit", "sha": "a".repeat(40), "from": "https://example.com/o/r" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(elsewhere.code, Code::Invalid);

    // Nor from a repository on GitHub that no remote of the folder is.
    world.git(&["remote", "add", "origin", "git@github.com:o/r.git"]);
    let repos: Vec<String> = world.ask("git.repos", json!({})).await;
    assert_eq!(repos, ["https://github.com/o/r"]);
    let theirs = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "commit", "sha": "a".repeat(40), "from": "https://github.com/x/y" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(theirs.code, Code::NotFound);
    assert_eq!(
        theirs.message,
        "No remote of this folder is github.com/x/y."
    );
}

#[tokio::test]
async fn a_long_patch_is_cut_after_whole_files_and_its_list_stays_whole() {
    let world = World::committed().await;
    let line = "a line of some length, to fill the patch quickly\n";
    for n in 0..40 {
        world.write(&format!("big/{n:02}.txt"), &line.repeat(100));
    }
    let diff = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert!(diff.truncated);
    assert_eq!(diff.files.len(), 40, "every file is listed");
    assert!(diff.files.iter().all(|f| f.added == 100));
    assert!(diff.patch.len() <= 120_000, "{}", diff.patch.len());
    let shown = diff.patch.matches("diff --git ").count();
    assert!((1..40).contains(&shown), "{shown}");
    assert!(
        diff.patch.ends_with(&format!("+{line}")),
        "it ends with a whole file"
    );

    let one = world
        .diff(json!({ "scope": { "kind": "uncommitted" }, "files": ["big/39.txt"] }))
        .await;
    assert_eq!(paths(&one), ["big/39.txt"]);
    assert!(!one.truncated);
    assert_eq!(one.patch.matches("diff --git ").count(), 1);
    assert_eq!(one.patch.matches(&format!("+{line}")).count(), 100);
}

#[tokio::test]
async fn files_asked_by_name_bring_their_rename_along() {
    let world = World::committed().await;
    world.git(&["mv", "b.txt", "moved.txt"]);
    world.write("a.txt", "changed\n");
    let ask = json!({ "scope": { "kind": "uncommitted" }, "files": ["b.txt"] });
    let moved = world.diff(ask).await;
    assert_eq!(paths(&moved), ["moved.txt"]);
    assert_eq!(moved.files[0].old_path.as_deref(), Some("b.txt"));
    assert!(moved.patch.contains("rename from b.txt"), "{}", moved.patch);
    assert!(!moved.patch.contains("a.txt"));
}

#[tokio::test]
async fn whitespace_alone_can_be_no_change() {
    let world = World::committed().await;
    world.write("a.txt", "one\n  two\nthree\n");
    let seen = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(seen.files[0].added, 1);
    let ignored = world
        .diff(json!({ "scope": { "kind": "uncommitted" }, "ignore_whitespace": true }))
        .await;
    assert!(ignored.files.iter().all(|f| (f.added, f.removed) == (0, 0)));
    assert!(!ignored.patch.contains("+  two"));
}

#[tokio::test]
async fn refs_list_the_branch_checked_out_then_the_default_then_the_newest() {
    let world = World::committed().await;
    let first = world.git(&["rev-parse", "HEAD"]);
    world.git(&["branch", "older"]);
    world.git(&["switch", "--quiet", "-c", "feature"]);
    world.git(&["remote", "add", "origin", "../nowhere"]);
    world.git(&["update-ref", "refs/remotes/origin/main", &first]);
    world.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    world.git(&["update-ref", "refs/remotes/origin/elsewhere", &first]);

    let refs: Vec<Ref> = world.ask("git.refs", json!({})).await;
    let named: Vec<(&str, bool, bool, bool)> = refs
        .iter()
        .map(|r| (r.name.as_str(), r.remote, r.current, r.default))
        .collect();
    assert_eq!(named[0], ("feature", false, true, false));
    assert!(named.contains(&("main", false, false, true)));
    assert!(named.contains(&("origin/main", true, false, true)));
    assert!(named.contains(&("origin/elsewhere", true, false, false)));
    assert!(named.contains(&("older", false, false, false)));
    assert!(!named.iter().any(|r| r.0 == "origin/HEAD"));
    assert_eq!(refs.len(), 5);
    assert!(named[1].3 && named[2].3, "the default's next: {named:?}");

    let found: Vec<Ref> = world.ask("git.refs", json!({ "query": "ELSE" })).await;
    let found: Vec<&str> = found.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(found, ["origin/elsewhere"]);

    let status = world.status().await;
    assert_eq!(status.default_branch.as_deref(), Some("main"));
}

#[tokio::test]
async fn contents_are_a_file_before_and_after() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    std::fs::remove_file(world.folder.join("d.txt")).unwrap();
    world.write("new.txt", "new\n");
    std::fs::write(world.folder.join("logo.bin"), [0u8, 1, 2, 3]).unwrap();
    let contents = |path: &str| {
        let ask = json!({ "scope": { "kind": "uncommitted" }, "path": path });
        world.ask::<Contents>("git.contents", ask)
    };

    let a = contents("a.txt").await;
    assert_eq!(a.old.as_deref(), Some("one\ntwo\nthree\n"));
    assert_eq!(a.new.as_deref(), Some("one\nTWO\nthree\n"));
    assert!(!a.too_large);
    let d = contents("d.txt").await;
    assert_eq!((d.old.as_deref(), d.new), (Some("doomed\n"), None));
    let new = contents("new.txt").await;
    assert_eq!((new.old, new.new.as_deref()), (None, Some("new\n")));
    let binary = contents("logo.bin").await;
    assert!(binary.too_large && binary.old.is_none() && binary.new.is_none());

    world.git(&["add", "a.txt"]);
    world.write("a.txt", "on disk only\n");
    let ask = json!({ "scope": { "kind": "staged" }, "path": "a.txt" });
    let staged: Contents = world.ask("git.contents", ask).await;
    assert_eq!(staged.new.as_deref(), Some("one\nTWO\nthree\n"));

    world.commit("more");
    world.git(&["mv", "b.txt", "bees.txt"]);
    let second = world.commit("bees");
    let ask = json!({
        "scope": { "kind": "commit", "sha": second },
        "path": "bees.txt",
        "old_path": "b.txt",
    });
    let moved: Contents = world.ask("git.contents", ask).await;
    assert_eq!(moved.old, moved.new);
    assert!(moved.old.is_some());

    // Git's own folder is no file of the repository.
    let gits = contents(".git/config").await;
    assert!(gits.old.is_none() && gits.new.is_none());

    let outside = json!({ "scope": { "kind": "uncommitted" }, "path": "../secret" });
    let refused = world.call("git.contents", outside).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

/// One who only reads is answered what is in the Project's folder, where
/// the repository is larger; whoever works in it, the repository (#3418).
#[tokio::test]
async fn one_who_only_reads_is_answered_the_projects_folder_of_a_larger_repository() {
    let world = World::bare().await;
    let top = world._root.path().to_path_buf();
    repository(&top);
    let write = |path: &str, text: &str| std::fs::write(top.join(path), text).unwrap();
    write(".gitignore", "/.data\n*.log\n");
    write("beside.txt", "one\n");
    write("Work/ours.txt", "one\n");
    run_git(&top, &["add", "--all"]);
    run_git(&top, &["commit", "--quiet", "-m", "both"]);
    write("beside.txt", "two\n");
    write("beside-new.txt", "new\n");
    write("beside.log", "kept by no commit\n");
    write("Work/ours.txt", "two\n");
    write("Work/ours-new.txt", "new\n");

    let named = |files: &[Changed]| {
        let mut named: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
        named.sort();
        named
    };
    let (ours, all) = (
        ["Work/ours-new.txt", "Work/ours.txt"],
        [
            "Work/ours-new.txt",
            "Work/ours.txt",
            "beside-new.txt",
            "beside.txt",
        ],
    );
    let uncommitted = json!({ "scope": { "kind": "uncommitted" } });
    let sha = run_git(&top, &["rev-parse", "HEAD"]);
    let commit = json!({ "scope": { "kind": "commit", "sha": sha } });
    let of = |path: &str| json!({ "scope": { "kind": "uncommitted" }, "path": path });

    assert_eq!(named(&world.status().await.files), all);
    assert_eq!(paths(&world.diff(uncommitted.clone()).await), all);
    let beside: Contents = world.ask("git.contents", of("beside.log")).await;
    assert!(beside.new.is_some(), "whoever works here reads it whole");

    let world = world.read_only().await;
    assert_eq!(named(&world.status().await.files), ours);
    let diff = world.diff(uncommitted).await;
    assert_eq!(paths(&diff), ours);
    assert!(!diff.patch.contains("beside"), "{}", diff.patch);
    assert_eq!(paths(&world.diff(commit).await), ["Work/ours.txt"]);
    let asked = json!({ "scope": { "kind": "uncommitted" }, "files": ["beside.txt"] });
    assert_eq!(paths(&world.diff(asked).await), [""; 0]);
    let own: Contents = world.ask("git.contents", of("Work/ours.txt")).await;
    assert_eq!(own.new.as_deref(), Some("two\n"));
    for path in ["beside.txt", "beside.log"] {
        let refused = world.call("git.contents", of(path)).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{path}");
        let mut moved = of("Work/ours.txt");
        moved["old_path"] = json!(path);
        let refused = world.call("git.contents", moved).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{path}, as where it was");
    }
    let person = Participant::Person(world.owner);
    let heard = (world.kernel).stream(person, "git.watch", Some(world.project), json!({}));
    let first = heard.await.unwrap().recv().await.unwrap();
    let first: Status = serde_json::from_value(first).unwrap();
    assert_eq!(named(&first.files), ours);

    // A link goes neither way over the folder's edge: by its name in a
    // commit, nor by where it leads on the disk.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("Work", top.join("into")).unwrap();
        std::os::unix::fs::symlink("..", top.join("Work/out")).unwrap();
        let into = world.call("git.contents", of("into/ours.txt")).await;
        assert_eq!(into.unwrap_err().code, Code::Forbidden);
        let out: Contents = world.ask("git.contents", of("Work/out/beside.txt")).await;
        assert!(out.old.is_none() && out.new.is_none(), "{out:?}");
    }
}

/// A read of one who only reads fetches nothing: neither the upstream, as
/// its watch goes on, nor a commit the folder lacks.
#[tokio::test]
async fn one_who_only_reads_starts_no_fetch() {
    let world = World::committed().await;
    world.remote();
    world.theirs("main", "theirs.txt");
    let before = world.git(&["rev-parse", "origin/main"]);
    let lacked = json!({ "scope": {
        "kind": "commit", "sha": "a".repeat(40), "from": "https://example.com/o/r",
    } });
    let refused = world.call("git.diff", lacked.clone()).await.unwrap_err();
    assert!(refused.message.contains("is fetched from"), "{refused:?}");

    let world = world.read_only().await;
    let refused = world.call("git.diff", lacked).await.unwrap_err();
    assert!(!refused.message.contains("is fetched from"), "{refused:?}");
    let heard = world.stream("git.watch", json!({}), 2).await;
    assert!(!heard.is_empty());
    assert_eq!(world.git(&["rev-parse", "origin/main"]), before);
}

#[tokio::test]
async fn a_folder_that_is_no_repository_says_so() {
    let world = World::bare().await;
    let status = world.status().await;
    assert!(!status.repo);
    assert!(status.files.is_empty() && status.branch.is_none());
    for (method, params) in [
        ("git.diff", json!({ "scope": { "kind": "uncommitted" } })),
        ("git.refs", json!({})),
        ("git.commits", json!({})),
        (
            "git.contents",
            json!({ "scope": { "kind": "staged" }, "path": "a" }),
        ),
    ] {
        let refused = world.call(method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{method}");
        assert_eq!(
            refused.message,
            "This Project's folder is not a git repository."
        );
    }
}

#[tokio::test]
async fn reading_never_takes_or_writes_the_index() {
    let world = World::committed().await;
    world.write("untracked.txt", "untracked\n");
    // A file touched but not changed: a git that may write the index
    // refreshes it and writes it.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let a = world.folder.join("a.txt");
    std::fs::write(&a, std::fs::read(&a).unwrap()).unwrap();
    let before = world.index();

    world.status().await;
    world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    world.diff(json!({ "scope": { "kind": "changes" } })).await;
    assert!(before == world.index(), "the index was written");
    assert!(!world.folder.join(".git/index.lock").exists());

    // Another git holds the lock: reading goes on.
    let lock = world.folder.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let status = world.status().await;
    assert_eq!(
        file(&status.files, "untracked.txt").status,
        Change::Untracked
    );
    let diff = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(paths(&diff), ["untracked.txt"]);
    std::fs::remove_file(lock).unwrap();
}

#[tokio::test]
async fn a_turn_is_the_work_tree_from_its_checkpoint_as_it_began_to_as_it_ended() {
    let world = World::committed().await;
    let (thread, first, second) = (ProjectId::new(), ProjectId::new(), ProjectId::new());
    let (thread, first, second) = (thread.to_string(), first.to_string(), second.to_string());
    let turn = |turn: &str| json!({ "scope": { "kind": "turn", "thread": thread, "turn": turn } });
    // Before it began: no checkpoint, so no Turn from git.
    let refused = world.call("git.diff", turn(&first)).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);

    world.write("staged.txt", "staged\n");
    world.git(&["add", "staged.txt"]);
    let index = world.index();
    world.say("turn.started", &thread, &first).await;
    world.checkpoints(1).await;
    // The turn edits, makes and removes files, by its tools or its shell.
    world.write("a.txt", "one\n2\nthree\n");
    world.write("c.txt", "sea\n");
    std::fs::remove_file(world.folder.join("d.txt")).unwrap();
    // While it runs, it is the work tree now.
    assert_eq!(
        paths(&world.diff(turn(&first)).await),
        ["a.txt", "c.txt", "d.txt"]
    );
    world.say("turn.ended", &thread, &first).await;
    world.checkpoints(2).await;
    // What the Person changes after it is no part of it.
    world.write("b.txt", "bee\n");
    let diff = world.diff(turn(&first)).await;
    assert_eq!(paths(&diff), ["a.txt", "c.txt", "d.txt"]);
    let a = diff.files.iter().find(|f| f.path == "a.txt").unwrap();
    assert_eq!((a.added, a.removed), (1, 1));
    let contents: Contents = world
        .ask(
            "git.contents",
            json!({ "scope": turn(&first)["scope"], "path": "a.txt" }),
        )
        .await;
    assert_eq!(contents.old.as_deref(), Some("one\ntwo\nthree\n"));
    assert_eq!(contents.new.as_deref(), Some("one\n2\nthree\n"));

    // The Person's index, branch and status stay as they were.
    assert!(index == world.index(), "the index was written");
    let status = world.status().await;
    assert_eq!(status.branch.as_deref(), Some("main"));
    assert_eq!(world.git(&["log", "--format=%s"]), "first");

    // Going back to the first turn lets go of its checkpoints and of every
    // later turn's.
    world.say("turn.started", &thread, &second).await;
    world.say("turn.ended", &thread, &second).await;
    world.checkpoints(4).await;
    world.say("thread.rewound", &thread, &first).await;
    world.checkpoints(0).await;
    let refused = world.call("git.diff", turn(&first)).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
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

#[tokio::test]
async fn unstaged_is_the_work_tree_against_the_index() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    world.git(&["add", "a.txt"]);
    world.write("a.txt", "one\nTWO\nTHREE\n");
    world.write("b.txt", "unstaged\n");
    world.write("untracked.txt", "no\n");

    let unstaged = world.diff(json!({ "scope": { "kind": "unstaged" } })).await;
    assert_eq!(paths(&unstaged), ["a.txt", "b.txt", "untracked.txt"]);
    assert!(unstaged.patch.contains("+THREE") && !unstaged.patch.contains("+TWO"));
    let contents: Contents = world
        .ask(
            "git.contents",
            json!({ "scope": { "kind": "unstaged" }, "path": "a.txt" }),
        )
        .await;
    assert_eq!(contents.old.as_deref(), Some("one\nTWO\nthree\n"));
    assert_eq!(contents.new.as_deref(), Some("one\nTWO\nTHREE\n"));
}

#[tokio::test]
async fn files_stage_and_unstage_whole_untracked_and_removed_too() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    std::fs::remove_file(world.folder.join("d.txt")).unwrap();
    world.write("new.txt", "new\n");

    let files = json!({ "files": ["a.txt", "d.txt", "new.txt"] });
    world.call("git.stage", files.clone()).await.unwrap();
    assert_eq!(
        world.git(&["diff", "--cached", "--name-status"]),
        "M\ta.txt\nD\td.txt\nA\tnew.txt"
    );
    let unstaged = world.diff(json!({ "scope": { "kind": "unstaged" } })).await;
    assert!(unstaged.files.is_empty());

    world.call("git.unstage", files).await.unwrap();
    assert_eq!(world.git(&["diff", "--cached", "--name-status"]), "");
    assert_eq!(
        world.git(&["status", "--porcelain"]),
        " M a.txt\n D d.txt\n?? new.txt"
    );
}

#[tokio::test]
async fn files_unstage_before_the_first_commit() {
    let world = World::new().await;
    world.write("a.txt", "one\n");
    world.git(&["add", "a.txt"]);
    world
        .call("git.unstage", json!({ "files": ["a.txt"] }))
        .await
        .unwrap();
    assert_eq!(world.git(&["status", "--porcelain"]), "?? a.txt");
}

#[tokio::test]
async fn a_hunk_stages_alone_and_unstages_alone() {
    let world = World::new().await;
    world.write("ten.txt", TEN);
    world.commit("ten");
    world.write(
        "ten.txt",
        &TEN.replace("1\n", "one\n").replace("10\n", "ten\n"),
    );

    let unstaged = world.diff(json!({ "scope": { "kind": "unstaged" } })).await;
    world
        .call("git.stage", hunk_of(&unstaged, "ten.txt", 1))
        .await
        .unwrap();
    let staged = world.git(&["diff", "--cached"]);
    assert!(
        staged.contains("+ten") && !staged.contains("+one"),
        "{staged}"
    );
    let unstaged = world.git(&["diff"]);
    assert!(
        unstaged.contains("+one") && !unstaged.contains("+ten"),
        "{unstaged}"
    );

    world.write("ten.txt", TEN.replace("10\n", "ten\n").as_str());
    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    world
        .call("git.unstage", hunk_of(&staged, "ten.txt", 0))
        .await
        .unwrap();
    assert_eq!(world.git(&["diff", "--cached"]), "");
}

#[tokio::test]
async fn a_hunk_drawn_with_whitespace_hidden_takes_its_whitespace_along() {
    let world = World::new().await;
    world.write("ten.txt", TEN);
    world.commit("ten");
    world.write(
        "ten.txt",
        &TEN.replace("2\n", "  2\n").replace("3\n", "three\n"),
    );

    let hidden = world
        .diff(json!({ "scope": { "kind": "unstaged" }, "ignore_whitespace": true }))
        .await;
    world
        .call("git.stage", hunk_of(&hidden, "ten.txt", 0))
        .await
        .unwrap();
    assert_eq!(world.git(&["diff"]), "");
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "Git for Windows checks text out with CRLF (core.autocrlf in its own config)"
)]
async fn revert_puts_a_hunk_or_a_file_back_and_an_untracked_file_goes() {
    let world = World::new().await;
    world.write("ten.txt", TEN);
    world.write("b.txt", "bee\n");
    world.commit("ten");
    world.write(
        "ten.txt",
        &TEN.replace("1\n", "one\n").replace("10\n", "ten\n"),
    );
    world.write("b.txt", "BEE\n");
    world.write("new.txt", "new\n");

    let unstaged = world.diff(json!({ "scope": { "kind": "unstaged" } })).await;
    world
        .call("git.revert", hunk_of(&unstaged, "ten.txt", 0))
        .await
        .unwrap();
    let left = std::fs::read_to_string(world.folder.join("ten.txt")).unwrap();
    assert_eq!(left, TEN.replace("10\n", "ten\n"));

    world
        .call("git.revert", json!({ "files": ["b.txt", "new.txt"] }))
        .await
        .unwrap();
    assert_eq!(world.git(&["status", "--porcelain"]), " M ten.txt");
}

/// The objects of `path` as `diff` drew it, as a file's revert sends them.
fn objects(diff: &Diff, path: &str) -> Value {
    let (_, old_id, new_id) = patch_of(diff, path);
    json!({ "old_id": old_id, "new_id": new_id })
}

#[tokio::test]
async fn a_file_written_since_the_diff_is_not_reverted() {
    let world = World::new().await;
    world.write("ten.txt", TEN);
    world.commit("ten");
    world.write("ten.txt", &TEN.replace("1\n", "one\n"));
    world.write("new.txt", "new\n");
    let unstaged = world.diff(json!({ "scope": { "kind": "unstaged" } })).await;
    let ids = json!({
        "ten.txt": objects(&unstaged, "ten.txt"),
        "new.txt": objects(&unstaged, "new.txt"),
    });
    // An Agent writes on after the Diff was read.
    world.write("ten.txt", &TEN.replace("1\n", "ONE\n"));

    let both = json!({ "files": ["ten.txt", "new.txt"], "ids": ids });
    let refused = world.call("git.revert", both.clone()).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert!(world.git(&["diff"]).contains("+ONE"));
    assert!(world.folder.join("new.txt").exists());

    // As the Diff drew them, they go back.
    world.write("ten.txt", &TEN.replace("1\n", "one\n"));
    // Something else staged since: the work tree is as drawn, the index
    // is not.
    world.write("ten.txt", &TEN.replace("1\n", "uno\n"));
    world.git(&["add", "ten.txt"]);
    world.write("ten.txt", &TEN.replace("1\n", "one\n"));
    let staged = json!({ "files": ["ten.txt"], "ids": { "ten.txt": ids["ten.txt"] } });
    let refused = world.call("git.revert", staged).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    world.git(&["reset", "--quiet", "ten.txt"]);
    world.call("git.revert", both).await.unwrap();
    assert_eq!(world.git(&["status", "--porcelain"]), "");
}

#[tokio::test]
async fn a_hunk_of_a_file_changed_since_the_diff_changes_nothing() {
    let world = World::new().await;
    world.write("ten.txt", TEN);
    world.commit("ten");
    world.write("ten.txt", &TEN.replace("1\n", "one\n"));
    let unstaged = world.diff(json!({ "scope": { "kind": "unstaged" } })).await;
    world.write("ten.txt", &TEN.replace("1\n", "ONE\n"));

    let refused = world
        .call("git.stage", hunk_of(&unstaged, "ten.txt", 0))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(world.git(&["diff", "--cached"]), "");
}

#[tokio::test]
async fn the_button_commits_every_change_and_pushes_it() {
    let world = World::committed().await;
    let remote = world.remote();
    world.write("a.txt", "one\nTWO\nthree\n");
    world.write("new.txt", "new\n");
    let said = world
        .act(json!({ "action": "commit_push", "message": "Add new\n\nWith a body.", "thread": "t1" }))
        .await;

    let steps: Vec<&Progress> = said
        .iter()
        .filter(|p| matches!(p, Progress::Step { .. }))
        .collect();
    assert_eq!(
        steps,
        [
            &Progress::Step {
                step: Step::Committing
            },
            &Progress::Step {
                step: Step::Pushing
            }
        ]
    );
    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(
        done(&said),
        &Done {
            title: format!("Committed and pushed {short} to origin/main"),
            detail: Some("Add new".to_owned()),
        }
    );
    // The card's Thread hears each step as it is done.
    assert_eq!(
        world.acted("t1").await,
        [
            format!("Committed 2 files on main: “Add new” ({short})."),
            format!("Pushed main to origin/main, up to {short} “Add new”."),
        ]
    );
    assert_eq!(
        world.git(&["log", "-1", "--format=%B"]),
        "Add new\n\nWith a body."
    );
    let pushed = run_git(&remote, &["rev-parse", "main"]);
    assert_eq!(pushed, world.git(&["rev-parse", "HEAD"]));
    let status = world.status().await;
    assert!(status.files.is_empty());
    assert_eq!(status.remote.as_deref(), Some("origin"));
    assert_eq!((status.ahead, status.behind), (Some(0), Some(0)));
}

/// An act the Person asks for runs in the Project's environment, hooks
/// and all, while what Banda reads by itself runs on the host and asks it
/// nothing (ADR 0084, decisions 4 and 8).
#[tokio::test]
async fn an_act_runs_in_the_projects_environment_and_a_read_on_the_host() {
    let world = World::committed().await;
    world.write("a.txt", "changed\n");
    world.status().await;
    world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(world.asks.all(), [], "bookkeeping starts nothing there");

    world
        .act(json!({ "action": "commit", "message": "Change a" }))
        .await;
    let asked = world.asks.all();
    assert!(!asked.is_empty());
    let folder = dunce::canonicalize(&world.folder).unwrap();
    for asked in &asked {
        assert_eq!(asked.how, How::Spawn);
        assert_eq!(asked.program.program, "git");
        let whose = (asked.program.whose(), asked.program.holes());
        assert_eq!(whose, (Whose::Act, None), "the Person's, outside the fence");
        let cwd = asked
            .program
            .cwd
            .as_ref()
            .map(|cwd| dunce::canonicalize(cwd).unwrap());
        assert_eq!(cwd, Some(folder.clone()));
        assert_eq!(asked.program.env["LC_ALL"], "C");
        assert!(asked.program.unset.iter().any(|name| name == "GIT_DIR"));
    }
    let commit = asked
        .iter()
        .find(|a| a.program.args.first().is_some_and(|a| a == "commit"));
    assert!(commit.is_some(), "{asked:?}");
    assert_eq!(world.git(&["log", "-1", "--format=%s"]), "Change a");
}

#[tokio::test]
async fn a_new_branch_is_pushed_under_its_own_name_and_followed() {
    let world = World::committed().await;
    world.remote();
    world.write("a.txt", "changed\n");
    let said = world
        .act(json!({ "action": "commit_push", "message": "Change a", "branch": "feature/a", "thread": "t1" }))
        .await;

    assert_eq!(
        said[0],
        Progress::Step {
            step: Step::Branching
        }
    );
    assert!(done(&said).title.ends_with(" to origin/feature/a"));
    let acted = world.acted("t1").await;
    assert!(
        acted[0].starts_with("Made the branch feature/a, and committed 1 file on it: “Change a”"),
        "{acted:?}"
    );
    let status = world.status().await;
    assert_eq!(status.branch.as_deref(), Some("feature/a"));
    assert_eq!(status.upstream.as_deref(), Some("origin/feature/a"));
    assert_eq!(
        world.git(&["rev-parse", "main"]),
        world.git(&["rev-parse", "HEAD~1"])
    );
}

#[tokio::test]
async fn the_staged_prompt_and_commit_take_only_the_chosen_hunk() {
    let world = World::new().await;
    world.write("ten.txt", TEN);
    world.commit("ten");
    world.write(
        "ten.txt",
        &TEN.replace("1\n", "one\n").replace("10\n", "ten\n"),
    );
    let unstaged = world.diff(json!({ "scope": { "kind": "unstaged" } })).await;
    world
        .call("git.stage", hunk_of(&unstaged, "ten.txt", 1))
        .await
        .unwrap();
    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    let files = json!({ "staged": staged.staged.unwrap() });
    let filtered = world
        .diff(json!({ "scope": { "kind": "staged" }, "files": ["ten.txt"] }))
        .await;
    assert!(filtered.staged.is_none());
    let index = world.index();
    world.write("other.txt", "unrelated\n");
    let said = world
        .call("git.prompt", json!({ "files": files }))
        .await
        .unwrap();
    let prompt = said["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("+ten") && !prompt.contains("+one") && !prompt.contains("other.txt"),
        "{prompt}"
    );
    assert_eq!(world.index(), index);

    let said = world
        .act(json!({ "action": "commit", "files": files, "message": "Spell ten" }))
        .await;
    done(&said);
    assert_eq!(
        world.git(&["show", "HEAD:ten.txt"]),
        TEN.replace("10\n", "ten\n").trim_end()
    );
    assert!(world.git(&["diff"]).contains("+one"));
    assert_eq!(
        world.git(&["status", "--porcelain"]),
        " M ten.txt\n?? other.txt"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_file_staged_in_the_real_index_during_the_commit_stays_for_next_time() {
    let world = World::committed().await;
    world.write("a.txt", "chosen\n");
    world.write("b.txt", "for later\n");
    world.git(&["add", "a.txt"]);
    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    // Simulate another git adding a file after our selection was checked.
    world.hook(
        "pre-commit",
        "#!/bin/sh\nunset GIT_INDEX_FILE\ngit add b.txt\n",
    );
    let said = world
        .act(json!({
            "action": "commit", "files": { "staged": staged.staged.unwrap() }, "message": "Change a"
        }))
        .await;
    done(&said);
    assert_eq!(
        world.git(&["show", "--name-only", "--format=", "HEAD"]),
        "a.txt"
    );
    assert_eq!(world.git(&["diff", "--cached", "--name-only"]), "b.txt");
}

#[tokio::test]
async fn a_changed_or_cleared_selection_never_falls_back_to_all_changes() {
    let world = World::committed().await;
    let head = world.git(&["rev-parse", "HEAD"]);
    let ask = json!({ "scope": { "kind": "staged" } });
    world.write("a.txt", "first version\n");
    world.git(&["add", "a.txt"]);
    let files = json!({ "staged": world.diff(ask.clone()).await.staged.unwrap() });
    world.write("a.txt", "other version\n");
    world.git(&["add", "a.txt"]);
    for clear in [false, true] {
        if clear {
            world.git(&["reset", "--quiet"]);
            assert!(world.diff(ask.clone()).await.staged.is_none());
        }
        let index = world.index();
        let refused = world
            .call("git.prompt", json!({ "files": files }))
            .await
            .unwrap_err();
        let said = world
            .act(json!({
                "action": "commit", "message": "First", "files": files, "branch": "topic"
            }))
            .await;
        assert_eq!(failed(&said), refused.message);
        assert!(failed(&said).contains("selection changed"));
        assert_eq!(world.git(&["branch", "--show-current"]), "main");
        assert_eq!(world.git(&["rev-parse", "HEAD"]), head);
        assert_eq!(world.index(), index);
    }
}

#[tokio::test]
async fn a_commit_of_chosen_files_takes_them_alone() {
    let world = World::committed().await;
    world.write("a.txt", "changed\n");
    world.write("b.txt", "changed\n");
    world.git(&["add", "b.txt"]);
    let said = world
        .act(json!({ "action": "commit", "message": "Change a", "files": ["a.txt"], "thread": "t1" }))
        .await;

    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(done(&said).title, format!("Committed {short}"));
    assert_eq!(
        world.acted("t1").await,
        [format!("Committed 1 file on main: “Change a” ({short}).")]
    );
    assert_eq!(
        world.git(&["show", "--name-only", "--format=", "HEAD"]),
        "a.txt"
    );
    assert_eq!(world.git(&["status", "--porcelain"]), " M b.txt");
}

#[tokio::test]
async fn a_commit_needs_a_message_changes_and_a_branch_to_push() {
    let world = World::committed().await;
    let refused = world
        .stream(
            "git.act",
            json!({ "action": "commit", "message": "Nothing" }),
            10,
        )
        .await;
    assert_eq!(
        refused[0]["message"],
        "Nothing to commit: the work tree is clean."
    );
    world.write("a.txt", "changed\n");
    let said = world
        .act(json!({ "action": "commit", "message": "  " }))
        .await;
    assert_eq!(failed(&said), "A commit needs a message.");
    let said = world
        .act(json!({ "action": "push", "message": "No" }))
        .await;
    assert_eq!(
        failed(&said),
        "Only a commit takes a message, files or a new branch."
    );

    world.git(&["checkout", "--quiet", "--detach"]);
    let said = world.act(json!({ "action": "push" })).await;
    assert_eq!(said.len(), 1);
    assert_eq!(failed(&said), "HEAD is detached: check out a branch first.");
}

#[cfg(unix)]
#[tokio::test]
async fn a_hook_says_its_name_and_lines_and_one_that_fails_stops_the_commit() {
    let world = World::committed().await;
    world.hook(
        "pre-commit",
        "#!/bin/sh\necho checking things >&2\nexit 1\n",
    );
    let head = world.git(&["rev-parse", "HEAD"]);
    world.write("a.txt", "changed\n");
    let said = world
        .act(json!({ "action": "commit", "message": "Change a" }))
        .await;

    assert!(
        said.contains(&Progress::Hook {
            name: "pre-commit".to_owned()
        }),
        "{said:?}"
    );
    assert!(
        said.contains(&Progress::Line {
            line: "checking things".to_owned()
        }),
        "{said:?}"
    );
    assert_eq!(
        failed(&said),
        "The pre-commit hook stopped it: checking things"
    );
    assert_eq!(world.git(&["rev-parse", "HEAD"]), head);
}

#[tokio::test]
async fn a_branch_behind_pulls_and_one_that_diverged_cannot_push() {
    let world = World::committed().await;
    world.remote();
    world.theirs("main", "theirs.txt");
    world.git(&["fetch", "--quiet"]);
    assert_eq!(world.status().await.behind, Some(1));

    let said = world.act(json!({ "action": "pull", "thread": "t1" })).await;
    assert_eq!(done(&said).title, "Pulled");
    assert_eq!(
        world.git(&["rev-parse", "HEAD"]),
        world.git(&["rev-parse", "origin/main"])
    );
    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    let pulled = format!("Pulled origin/main into main, which is now at {short} “theirs”.");
    assert_eq!(world.acted("t1").await, std::slice::from_ref(&pulled));
    let said = world.act(json!({ "action": "pull", "thread": "t1" })).await;
    assert_eq!(done(&said).title, "Already up to date");
    assert_eq!(
        world.acted("t1").await.len(),
        1,
        "nothing changed to tell of"
    );

    world.theirs("main", "more.txt");
    world.write("a.txt", "ours\n");
    let said = world
        .act(json!({ "action": "commit_push", "message": "Ours", "thread": "t1" }))
        .await;
    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(
        failed(&said),
        format!(
            "Committed {short}, but the push failed. The remote has commits this branch lacks: pull them first."
        )
    );
    // The commit stays made, and its Thread heard of it.
    assert_eq!(
        world.acted("t1").await,
        [
            pulled,
            format!("Committed 1 file on main: “Ours” ({short}).")
        ]
    );
    world.git(&["fetch", "--quiet"]);
    let said = world.act(json!({ "action": "pull" })).await;
    assert_eq!(
        failed(&said),
        "This branch and its upstream both have commits the other lacks: rebase or merge first."
    );
}

#[tokio::test]
async fn branches_are_made_and_switched_to_a_remote_one_through_its_own() {
    let world = World::committed().await;
    world.remote();
    world.theirs("topic", "topic.txt");
    world.git(&["fetch", "--quiet"]);

    world.write("a.txt", "mine\n");
    world
        .call("git.branch", json!({ "name": "feature", "thread": "t1" }))
        .await
        .unwrap();
    assert_eq!(world.status().await.branch.as_deref(), Some("feature"));
    world.git(&["checkout", "--quiet", "--", "a.txt"]);
    let refused = world
        .call("git.branch", json!({ "name": "main" }))
        .await
        .unwrap_err();
    assert_eq!(refused.message, "A branch of that name is there already.");
    let refused = world
        .call("git.branch", json!({ "name": "a..b" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);

    let switch = |name: &str| world.call("git.switch", json!({ "name": name, "thread": "t1" }));
    switch("origin/topic").await.unwrap();
    let status = world.status().await;
    assert_eq!(status.branch.as_deref(), Some("topic"));
    assert_eq!(status.upstream.as_deref(), Some("origin/topic"));
    switch("main").await.unwrap();
    switch("origin/topic").await.unwrap();
    assert_eq!(world.status().await.branch.as_deref(), Some("topic"));
    // The card's Thread hears where the work is now.
    assert_eq!(
        world.acted("t1").await,
        [
            "Made the branch feature and switched to it; the changes not committed went along.",
            "Made the branch topic, which follows origin/topic, and switched to it.",
            "Switched to the branch main.",
            "Switched to the branch topic, which follows origin/topic.",
        ]
    );

    world.write("topic.txt", "mine\n");
    let refused = world
        .call("git.switch", json!({ "name": "main" }))
        .await
        .unwrap_err();
    assert_eq!(
        refused.message,
        "This would lose changes in some files: commit or stash them first."
    );
    let refused = world
        .call("git.switch", json!({ "name": "nope" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
}

#[tokio::test]
async fn a_folder_becomes_a_repository_once() {
    let world = World::bare().await;
    world.call("git.init", json!({})).await.unwrap();
    assert!(world.status().await.repo);
    let refused = world.call("git.init", json!({})).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    // It ran in the Project's environment, once.
    let inits = world.asks.of("git");
    let args: Vec<_> = inits.iter().map(|asked| &asked.program.args[..]).collect();
    assert_eq!(args, [["init", "--quiet"]]);
}

#[tokio::test]
async fn the_watch_says_the_status_and_then_what_changed() {
    let world = World::committed().await;
    let person = Participant::Person(world.owner);
    let mut heard = world
        .kernel
        .stream(person, "git.watch", Some(world.project), json!({}))
        .await
        .unwrap();
    let first: Status = serde_json::from_value(heard.recv().await.unwrap()).unwrap();
    assert!(first.files.is_empty());

    world.write("new.txt", "new\n");
    let within = std::time::Duration::from_secs(10);
    let next = tokio::time::timeout(within, heard.recv())
        .await
        .unwrap()
        .unwrap();
    let next: Status = serde_json::from_value(next).unwrap();
    assert_eq!(next.files.len(), 1);
}

/// A Copy's branch follows `origin/main`, which its status hides as not
/// its own: the watch fetches it all the same, so the base its work is
/// diffed from moves on with the remote (#2292).
#[tokio::test]
async fn the_watch_fetches_the_base_a_copys_branch_follows() {
    let world = World::committed().await;
    world.remote();
    world.git(&["switch", "--quiet", "-c", "banda/c"]);
    world.git(&["branch", "--quiet", "--set-upstream-to=origin/main"]);
    world.theirs("main", "theirs.txt");
    world.theirs("other", "other.txt");
    let tip = |at: &str| world.git(&["rev-parse", at]);
    let theirs = run_git(
        &world._root.path().join("remote.git"),
        &["rev-parse", "main"],
    );
    assert_ne!(tip("origin/main"), theirs, "not fetched yet");

    let person = Participant::Person(world.owner);
    let mut heard = world
        .kernel
        .stream(person, "git.watch", Some(world.project), json!({}))
        .await
        .unwrap();
    let first: Status = serde_json::from_value(heard.recv().await.unwrap()).unwrap();
    assert_eq!(first.upstream, None, "not its own name");
    let until = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    while tip("origin/main") != theirs {
        assert!(tokio::time::Instant::now() < until, "fetched in time");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    // That branch alone: the Copies of a Project share the others.
    let others = world.git(&[
        "for-each-ref",
        "--format=%(refname)",
        "refs/remotes/origin/other",
    ]);
    assert_eq!(others, "", "only the base is fetched");
}

#[tokio::test]
async fn the_status_is_read_again_at_once_when_a_command_of_banda_wrote() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    let person = Participant::Person(world.owner);
    let mut heard = world
        .kernel
        .stream(person, "git.watch", Some(world.project), json!({}))
        .await
        .unwrap();
    let first: Status = serde_json::from_value(heard.recv().await.unwrap()).unwrap();
    assert_eq!(first.files[0].staged, Some(false));

    world
        .call("git.stage", json!({ "files": ["a.txt"] }))
        .await
        .unwrap();
    // Well before the next read, three seconds on.
    let within = std::time::Duration::from_secs(1);
    let next = tokio::time::timeout(within, heard.recv())
        .await
        .expect("read again at once")
        .unwrap();
    let next: Status = serde_json::from_value(next).unwrap();
    assert_eq!(next.files[0].staged, Some(true));
}

#[tokio::test]
async fn a_prompt_says_what_the_commit_would_take_and_leaves_the_index() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    world.write("new.txt", "new\n");
    let index = world.index();
    let said = world.call("git.prompt", json!({})).await.unwrap();
    let prompt = said["prompt"].as_str().unwrap();

    assert!(
        prompt.contains("Files:\na.txt (+1 −1)\nnew.txt (+1 −0)\n"),
        "{prompt}"
    );
    assert!(prompt.contains("+TWO"), "{prompt}");
    assert!(prompt.contains("Branch: main"), "{prompt}");
    assert!(prompt.contains("Last subjects:\nfirst\n"), "{prompt}");
    assert!(!prompt.contains("branch must be"), "{prompt}");
    assert_eq!(world.index(), index);

    let said = world
        .call(
            "git.prompt",
            json!({ "files": ["new.txt"], "branch": true }),
        )
        .await
        .unwrap();
    let prompt = said["prompt"].as_str().unwrap();
    assert!(prompt.contains("Files:\nnew.txt (+1 −0)\n\n"), "{prompt}");
    assert!(prompt.contains("branch must be"), "{prompt}");

    world.git(&["checkout", "--quiet", "--", "a.txt"]);
    world.git(&["clean", "--quiet", "--force"]);
    let refused = world.call("git.prompt", json!({})).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
}

#[tokio::test]
async fn a_reply_is_a_message_and_a_branch_no_branch_has() {
    let world = World::committed().await;
    world.git(&["branch", "feature/search-box"]);
    let reply = "```json\n{\"subject\": \"Add a search box.\", \"body\": \"- in the header\", \"branch\": \"Search box\"}\n```";
    let said = world
        .call("git.written", json!({ "reply": reply, "branch": true }))
        .await
        .unwrap();
    assert_eq!(
        said,
        json!({ "message": "Add a search box\n\n- in the header", "branch": "feature/search-box-2" })
    );
    let said = world
        .call("git.written", json!({ "reply": "Fix the bar" }))
        .await
        .unwrap();
    assert_eq!(said, json!({ "message": "Fix the bar" }));
}

#[tokio::test]
async fn a_hunk_of_a_staged_rename_unstages_from_where_it_is_now() {
    let world = World::new().await;
    world.write("ten.txt", TEN);
    world.commit("ten");
    world.git(&["mv", "ten.txt", "moved.txt"]);
    world.write(
        "moved.txt",
        &TEN.replace("1\n", "one\n").replace("10\n", "ten\n"),
    );
    world.git(&["add", "moved.txt"]);

    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    world
        .call("git.unstage", hunk_of(&staged, "moved.txt", 1))
        .await
        .unwrap();
    let staged = world.git(&["diff", "--cached", "-M", "--name-status"]);
    assert!(
        staged.starts_with("R") && staged.ends_with("\tten.txt\tmoved.txt"),
        "{staged}"
    );
    let staged = world.git(&["show", ":moved.txt"]);
    assert_eq!(format!("{staged}\n"), TEN.replace("1\n", "one\n"));
    let unstaged = world.git(&["diff"]);
    assert!(
        unstaged.contains("+ten") && !unstaged.contains("+one"),
        "{unstaged}"
    );
}

#[tokio::test]
async fn a_commit_during_a_conflict_waits_for_it_to_be_resolved() {
    let world = World::committed().await;
    world.git(&["checkout", "--quiet", "-b", "other"]);
    world.write("a.txt", "theirs\n");
    world.commit("theirs");
    world.git(&["checkout", "--quiet", "main"]);
    world.write("a.txt", "ours\n");
    world.commit("ours");
    let merged = Command::new("git")
        .args(["merge", "--quiet", "other"])
        .current_dir(&world.folder)
        .output()
        .unwrap();
    assert!(!merged.status.success());
    world.write("b.txt", "changed\n");
    let head = world.git(&["rev-parse", "HEAD"]);

    for ask in [
        json!({ "action": "commit", "message": "Merge" }),
        json!({ "action": "commit", "message": "Merge", "files": ["b.txt"] }),
    ] {
        let said = world.act(ask).await;
        assert_eq!(failed(&said), "Resolve the conflicts first: a.txt.");
    }
    assert_eq!(world.git(&["rev-parse", "HEAD"]), head);
    assert!(world.git(&["status", "--porcelain"]).contains("UU a.txt"));
}

#[tokio::test]
async fn a_commit_of_a_chosen_rename_takes_its_old_path_away() {
    let world = World::committed().await;
    world.git(&["mv", "d.txt", "kept.txt"]);
    world.write("a.txt", "changed\n");
    let said = world
        .call("git.prompt", json!({ "files": ["kept.txt"] }))
        .await
        .unwrap();
    let prompt = said["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("Files:\nd.txt → kept.txt (+0 −0)\n"),
        "{prompt}"
    );

    let said = world
        .act(json!({ "action": "commit", "message": "Keep d", "files": ["kept.txt"] }))
        .await;
    done(&said);
    assert_eq!(
        world.git(&["show", "-M", "--name-status", "--format=", "HEAD"]),
        "R100\td.txt\tkept.txt"
    );
    assert_eq!(world.git(&["status", "--porcelain"]), " M a.txt");
}

#[tokio::test]
async fn a_pull_that_would_lose_changes_says_so() {
    let world = World::committed().await;
    world.remote();
    world.theirs("main", "a.txt");
    world.git(&["fetch", "--quiet"]);
    world.write("a.txt", "mine\n");
    let said = world.act(json!({ "action": "pull" })).await;
    assert_eq!(
        failed(&said),
        "This would lose changes in some files: commit or stash them first."
    );
}

#[tokio::test]
async fn a_pull_whose_upstream_is_gone_says_so() {
    let world = World::committed().await;
    world.remote();
    world.git(&["checkout", "--quiet", "-b", "feature"]);
    world.git(&["push", "--quiet", "-u", "origin", "feature"]);
    world.git(&["push", "--quiet", "origin", "--delete", "feature"]);
    let said = world.act(json!({ "action": "pull" })).await;
    assert_eq!(
        failed(&said),
        "Its upstream origin/feature is gone from the remote."
    );
}

#[tokio::test]
async fn a_branch_that_only_started_from_another_pulls_nothing_as_its_status_says() {
    // As a Copy's branch follows `origin/main` (ADR 0145): the git Pane
    // shows no upstream, and a pull by the same door says the same.
    let world = World::committed().await;
    world.remote();
    world.git(&[
        "switch",
        "--quiet",
        "-c",
        "banda/c",
        "--track",
        "origin/main",
    ]);
    assert_eq!(world.status().await.upstream, None);
    let said = world.act(json!({ "action": "pull" })).await;
    assert_eq!(
        failed(&said),
        "This branch started from origin/main and is pushed nowhere yet: push it first."
    );
    // Its own name under a longer path is still another branch.
    world.git(&["push", "--quiet", "origin", "HEAD:release/banda/c"]);
    world.git(&[
        "branch",
        "--quiet",
        "--set-upstream-to=origin/release/banda/c",
    ]);
    assert_eq!(world.status().await.upstream, None);
}

#[cfg(unix)]
#[tokio::test]
async fn a_push_the_remote_refuses_says_what_it_said() {
    // A remote in a folder runs its hook as a child of this git, so the
    // hook is heard by name too.
    let world = World::committed().await;
    let remote = world.remote();
    let refusing = "#!/bin/sh\necho 'Protected branch' >&2\nexit 1\n";
    executable(&remote.join("hooks/pre-receive"), refusing);
    world.write("a.txt", "changed\n");
    let said = world
        .act(json!({ "action": "commit_push", "message": "Change a" }))
        .await;
    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(
        failed(&said),
        format!(
            "Committed {short}, but the push failed. The pre-receive hook stopped it: Protected branch (pre-receive hook declined)"
        )
    );
}

#[tokio::test]
async fn a_branch_in_the_way_of_a_name_takes_it() {
    let world = World::committed().await;
    world.git(&["branch", "fix"]);
    let refused = world
        .call("git.branch", json!({ "name": "fix/login" }))
        .await
        .unwrap_err();
    assert_eq!(
        refused.message,
        "The branch fix is there, so git can make no branch fix/login: name it otherwise."
    );
    world.git(&["branch", "feature/search/box"]);
    let reply = "{\"subject\": \"Add it\", \"branch\": \"feature/search\"}";
    let said = world
        .call("git.written", json!({ "reply": reply, "branch": true }))
        .await
        .unwrap();
    assert_eq!(said["branch"], "feature/search-2");
}

#[tokio::test]
async fn a_switch_says_where_a_branch_is_checked_out_and_prefers_its_own() {
    let world = World::committed().await;
    world.remote();
    world.theirs("topic", "topic.txt");
    world.git(&["fetch", "--quiet"]);
    // A `topic` of its own, which follows nothing.
    world.git(&["branch", "--no-track", "topic", "main"]);
    world
        .call("git.switch", json!({ "name": "origin/topic" }))
        .await
        .unwrap();
    assert_eq!(world.status().await.branch.as_deref(), Some("topic"));
    assert_eq!(
        world.git(&["rev-parse", "HEAD"]),
        world.git(&["rev-parse", "main"])
    );

    world.git(&["checkout", "--quiet", "main"]);
    let elsewhere = world._root.path().join("elsewhere");
    let path = elsewhere.to_str().unwrap();
    world.git(&["worktree", "add", "--quiet", path, "topic"]);
    let refused = world
        .call("git.switch", json!({ "name": "topic" }))
        .await
        .unwrap_err();
    let at = world.git(&["-C", path, "rev-parse", "--show-toplevel"]);
    assert_eq!(
        refused.message,
        format!("topic is checked out in another worktree at {at}.")
    );
}

#[tokio::test]
async fn a_patch_of_a_file_asked_by_name_is_cut_at_a_whole_line() {
    let world = World::committed().await;
    let line = "x".repeat(99);
    world.write("big.txt", &format!("{line}\n").repeat(12_000));
    world.write("small.txt", "small\n");
    world.commit("big");
    let changed = format!("{}\n", "y".repeat(99)).repeat(12_000);
    world.write("big.txt", &changed);
    world.write("small.txt", "smaller\n");
    let diff = world
        .diff(json!({ "scope": { "kind": "uncommitted" }, "files": ["big.txt", "small.txt"] }))
        .await;
    assert!(diff.truncated);
    assert!(
        diff.patch
            .contains("\ndiff --git a/small.txt b/small.txt\n"),
        "the next file begins a line of its own"
    );
    for kept in diff.patch.lines() {
        if let Some(said) = kept.strip_prefix('+').filter(|_| !kept.starts_with("+++")) {
            assert!(said == "y".repeat(99) || said == "smaller", "{said}");
        }
    }
    assert!(diff.patch.ends_with('\n'));
}

#[tokio::test]
async fn a_turn_keeps_each_file_a_filter_cleans_as_the_index_has_it() {
    let world = World::committed().await;
    world.write(".gitattributes", "*.lfs filter=lfs\n*.raw -filter\n");
    world.write("kept.lfs", "pointer\n");
    world.commit("lfs");
    let (thread, turn) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;
    // The turn changes a filtered file, and makes files in a new folder.
    world.write("kept.lfs", "the file itself\n");
    for made in ["made.lfs", "made.raw", "made.txt"] {
        world.write(&format!("new/deep/{made}"), "made\n");
    }
    world.say("turn.ended", &thread, &turn).await;
    world.checkpoints(2).await;
    let turn = json!({ "scope": { "kind": "turn", "thread": thread, "turn": turn } });
    assert_eq!(
        paths(&world.diff(turn).await),
        ["new/deep/made.raw", "new/deep/made.txt"]
    );
}

/// git hears the log from where it stopped, not from its head: a turn
/// that ended while it was gone gets its "after" once it is back, and one
/// that began then, the tree perhaps changed since, has none (ADR 0082,
/// A5).
#[tokio::test]
async fn a_turn_that_ended_while_git_was_gone_gets_its_checkpoint_after() {
    let world = World::committed().await;
    let ids = || (ProjectId::new().to_string(), ProjectId::new().to_string());
    let ((thread, turn), (other, missed)) = (ids(), ids());
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;
    let world = world.restart(false).await;
    world.write("a.txt", "one\n2\nthree\n");
    world.say("turn.ended", &thread, &turn).await;
    world.say("turn.started", &other, &missed).await;
    let world = world.restart(true).await;
    // A turn heard live after them: git has heard them all.
    let (later, now) = ids();
    world.say("turn.started", &later, &now).await;
    let kept = world.checkpoints(3).await;
    assert!(!kept.iter().any(|kept| kept.contains(&missed)), "{kept:?}");
    let turn = json!({ "scope": { "kind": "turn", "thread": thread, "turn": turn } });
    assert_eq!(paths(&world.diff(turn).await), ["a.txt"]);
}

/// A turn heard begun or ended again, as after a crash before git said it
/// handled it, keeps its checkpoints as they were first kept.
#[tokio::test]
async fn a_turn_heard_again_keeps_its_checkpoints_as_first_kept() {
    let world = World::committed().await;
    let (thread, turn) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    let sha = |when: &str| {
        let name = format!("refs/banda/checkpoints/{thread}/{turn}/{when}");
        world.git(&["rev-parse", &name])
    };
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;
    let before = sha("before");
    world.write("a.txt", "one\n2\nthree\n");
    world.say("turn.started", &thread, &turn).await;
    world.say("turn.ended", &thread, &turn).await;
    world.checkpoints(2).await;
    assert_eq!(sha("before"), before);
    let after = sha("after");
    world.write("a.txt", "one\n2\n3\n");
    world.say("turn.ended", &thread, &turn).await;
    // A turn heard after it: git has heard it.
    let next = ProjectId::new().to_string();
    world.say("turn.started", &thread, &next).await;
    world.checkpoints(3).await;
    assert_eq!((sha("before"), sha("after")), (before, after));
}

#[tokio::test]
async fn a_turn_heard_begun_twice_is_let_go_once() {
    let world = World::committed().await;
    let (thread, turn) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;
    // As after a restart: the turn begins again.
    world.say("turn.started", &thread, &turn).await;
    world.say("turn.ended", &thread, &turn).await;
    world.checkpoints(2).await;
    world.say("thread.rewound", &thread, &turn).await;
    world.checkpoints(0).await;
}

#[tokio::test]
async fn a_deleted_thread_lets_go_of_every_checkpoint_of_its_own() {
    let world = World::committed().await;
    let id = || ProjectId::new().to_string();
    let (thread, other) = (id(), id());
    let (first, second, theirs) = (id(), id(), id());
    for turn in [&first, &second] {
        world.say("turn.started", &thread, turn).await;
        world.say("turn.ended", &thread, turn).await;
    }
    world.say("turn.started", &other, &theirs).await;
    world.checkpoints(5).await;
    // Its Person deleted it: every turn of it goes, and another Thread's
    // stays.
    world.say_of_thread("thread.deleted", &thread).await;
    let kept = world.checkpoints(1).await;
    assert_eq!(
        kept,
        [format!("refs/banda/checkpoints/{other}/{theirs}/before")]
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_command_in_one_repository_keeps_none_in_another_waiting() {
    let world = World::committed().await;
    let (second, other) = world.project("Other").await;
    std::fs::write(other.join("a.txt"), "one\n").unwrap();
    run_git(&other, &["add", "--all"]);
    run_git(&other, &["commit", "--quiet", "-m", "first"]);
    world.hook("pre-commit", "#!/bin/sh\nsleep 5\n");
    world.write("a.txt", "changed\n");
    let person = Participant::Person(world.owner);
    let mut slow = (world.kernel)
        .stream(
            person,
            "git.act",
            Some(world.project),
            json!({ "action": "commit", "message": "Slow" }),
        )
        .await
        .unwrap();
    // The commit has begun, and its hook runs.
    while let Some(piece) = slow.recv().await {
        if piece["kind"] == "hook" {
            break;
        }
    }

    std::fs::write(other.join("a.txt"), "changed\n").unwrap();
    let staged = (world.kernel).call(
        person,
        "git.stage",
        Some(second),
        None,
        json!({ "files": ["a.txt"] }),
    );
    tokio::time::timeout(std::time::Duration::from_secs(2), staged)
        .await
        .expect("not kept waiting by the other repository's hook")
        .unwrap();
    assert_eq!(
        run_git(&other, &["diff", "--cached", "--name-only"]),
        "a.txt"
    );
}

/// When `OTHER_OWNER` is not set, runs `test` again in a test binary of
/// its own with it set, which must pass, and says it did; when it is set,
/// says the test is to run here. Its git reads neither the machine's
/// config nor the user's, either of which may trust every folder
/// (`safe.directory = *`, as GitHub's runners have it).
fn as_another_owner(test: &str) -> bool {
    if std::env::var_os(OTHER_OWNER).is_some() {
        return false;
    }
    let ran = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(OTHER_OWNER, "1")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", std::path::Path::new("/dev/null"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(
        ran.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    true
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "Git for Windows does not take GIT_TEST_ASSUME_DIFFERENT_OWNER, by which it plays another owner"
)]
async fn a_repository_another_user_owns_says_why_git_will_not_read_it() {
    if as_another_owner("a_repository_another_user_owns_says_why_git_will_not_read_it") {
        return;
    }
    let world = World::committed().await;
    let why = "Git does not trust this folder, as another user owns it: add it to git's safe.directory to use it here.";
    let status = world.status().await;
    assert!(!status.repo);
    assert_eq!(status.problem.as_deref(), Some(why));
    let person = Participant::Person(world.owner);
    let mut heard = world
        .kernel
        .stream(person, "git.watch", Some(world.project), json!({}))
        .await
        .unwrap();
    let watched: Status = serde_json::from_value(heard.recv().await.unwrap()).unwrap();
    assert_eq!(watched.problem.as_deref(), Some(why));
    let refused = world
        .call("git.diff", json!({ "scope": { "kind": "uncommitted" } }))
        .await
        .unwrap_err();
    assert_eq!(refused.message, why);
}

#[tokio::test]
async fn an_agent_reads_the_repository_but_asks_for_no_act() {
    let world = World::committed().await;
    world.write("a.txt", "changed\n");
    let agent = Participant::Agent(AgentId::new());
    let call = |method: &'static str, params: Value| {
        (world.kernel).call(agent, method, Some(world.project), None, params)
    };
    call("git.status", json!({})).await.unwrap();
    let file = json!({ "files": ["a.txt"] });
    for (method, params) in [
        ("git.stage", file.clone()),
        ("git.unstage", file.clone()),
        ("git.revert", file),
        ("git.switch", json!({ "name": "main" })),
        ("git.branch", json!({ "name": "next" })),
        ("git.init", json!({})),
    ] {
        let refused = call(method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{method}");
    }
    let act = json!({ "action": "commit", "message": "Mine" });
    let acting = world
        .kernel
        .stream(agent, "git.act", Some(world.project), act);
    let refused = acting.await.err().map(|refusal| refusal.code);
    assert_eq!(refused, Some(Code::Forbidden));
    assert_eq!(world.git(&["status", "--porcelain"]), " M a.txt");
}

#[cfg(unix)]
#[tokio::test]
async fn a_folders_work_goes_to_another_folder_as_a_snapshot_and_the_old_one_is_not_touched() {
    let world = World::committed().await;
    let (home, home_folder) = world.project("Home").await;
    // The other folder has the same repository, as far as `main`.
    let from = world.folder.display().to_string();
    run_git(&home_folder, &["pull", "--quiet", &from, "main"]);
    // Here the work went on: a commit never pushed, and changes not
    // committed, a file gone and a new one.
    world.git(&["checkout", "--quiet", "-b", "feat/x"]);
    world.write("a.txt", "one\ntwo\nthree\nfour\n");
    let head = world.commit("unpushed");
    world.write("a.txt", "one\ntwo\nthree\nfour\nfive\n");
    std::fs::remove_file(world.folder.join("d.txt")).unwrap();
    world.write("n.txt", "new\n");
    let before = world.git(&["status", "--porcelain"]);
    let index = world.index();

    let person = Participant::Person(world.owner);
    let there = |method: &'static str, params: Value| {
        (world.kernel).call(person, method, Some(home), None, params)
    };
    // It names its own line, the newest first: the other folder has
    // `main`, and not the commit never pushed.
    let main = world.git(&["rev-parse", "main"]);
    let ours: Value = world.call("git.folder_for", json!({})).await.unwrap();
    assert_eq!(ours["tips"], json!([head, main]));
    let known = there("git.folder_for", json!({ "commits": ours["tips"] }))
        .await
        .unwrap();
    assert_eq!(
        (&known["git"], &known["free"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(known["has"], json!([main]));
    // Into the folder itself, as it is free; into a Copy, as the Task
    // worked in one where it leaves.
    assert_eq!(known.get("into_copy"), None);
    let copied = json!({ "commits": ours["tips"], "copied": true });
    let copied = there("git.folder_for", copied).await.unwrap();
    assert_eq!(copied["into_copy"], json!("had"));

    let id = "01234567-89ab-cdef-0123-456789abcdef";
    let pack = json!({ "move": id, "thread": "t-1", "have": known["has"] });
    let packed = world.call("git.pack_folder", pack).await.unwrap();
    assert_eq!(packed["branch"], json!("feat/x"));
    assert_eq!(packed["head"], json!(head));
    assert_eq!(packed["changed"], json!(3));
    // The folder it was packed in is as it was, its index too.
    assert_eq!(world.index(), index);
    assert_eq!(world.git(&["status", "--porcelain"]), before);
    assert_eq!(world.git(&["rev-parse", "HEAD"]), head);

    // Carried as the window carries it, into the other Project's data.
    let data = async |project| {
        let opened = world.kernel.project(project).await.unwrap();
        opened.data().join("moves")
    };
    let (out, into) = (data(world.project).await, data(home).await);
    std::fs::create_dir_all(&into).unwrap();
    let part = into.join(format!("{id}.bundle.part"));
    std::fs::copy(out.join(format!("{id}.bundle")), &part).unwrap();

    let mut unpack = json!({
        "move": id, "thread": "t-1", "branch": "feat/x", "head": head, "sha256": "00",
    });
    let refused = there("git.unpack_folder", unpack.clone())
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "another hash: {refused:?}");
    unpack["sha256"] = packed["sha256"].clone();
    there("git.unpack_folder", unpack.clone()).await.unwrap();

    // The other folder is as this one: the branch, the commit, the changes.
    assert_eq!(run_git(&home_folder, &["status", "--porcelain"]), before);
    assert_eq!(run_git(&home_folder, &["rev-parse", "HEAD"]), head);
    let branch = run_git(&home_folder, &["symbolic-ref", "--short", "HEAD"]);
    assert_eq!(branch, "feat/x");
    let read = |folder: &std::path::Path, name: &str| std::fs::read(folder.join(name)).ok();
    for name in ["a.txt", "b.txt", "d.txt", "n.txt"] {
        assert_eq!(
            read(&home_folder, name),
            read(&world.folder, name),
            "{name}"
        );
    }
    assert!(!part.exists(), "the bundle is taken away");

    // A folder with changes of its own takes none, and no Agent asks.
    std::fs::copy(out.join(format!("{id}.bundle")), &part).unwrap();
    let refused = there("git.unpack_folder", unpack.clone())
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("not committed"), "{refused:?}");
    let agent = Participant::Agent(AgentId::new());
    let refused = (world.kernel)
        .call(agent, "git.folder_for", Some(home), None, json!({}))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
}

#[cfg(unix)]
#[tokio::test]
async fn a_branch_that_went_another_way_there_takes_no_folders_work() {
    let world = World::committed().await;
    let (home, home_folder) = world.project("Home").await;
    let from = world.folder.display().to_string();
    run_git(&home_folder, &["pull", "--quiet", &from, "main"]);
    // Both went on from `main`, each its own way.
    std::fs::write(home_folder.join("theirs.txt"), "theirs\n").unwrap();
    run_git(&home_folder, &["add", "--all"]);
    run_git(&home_folder, &["commit", "--quiet", "-m", "theirs"]);
    world.write("a.txt", "ours\n");
    let head = world.commit("ours");
    world.write("n.txt", "new\n");

    let id = "01234567-89ab-cdef-0123-456789abcdef";
    let pack = json!({ "move": id, "thread": "t-1" });
    let packed = world.call("git.pack_folder", pack).await.unwrap();
    let data = async |project| {
        let opened = world.kernel.project(project).await.unwrap();
        opened.data().join("moves")
    };
    let (out, into) = (data(world.project).await, data(home).await);
    std::fs::create_dir_all(&into).unwrap();
    let part = into.join(format!("{id}.bundle.part"));
    std::fs::copy(out.join(format!("{id}.bundle")), part).unwrap();
    let unpack = json!({
        "move": id, "thread": "t-1", "branch": "main", "head": head,
        "sha256": packed["sha256"],
    });
    let person = Participant::Person(world.owner);
    let refused = (world.kernel)
        .call(person, "git.unpack_folder", Some(home), None, unpack)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("another way"), "{refused:?}");
    assert_eq!(run_git(&home_folder, &["status", "--porcelain"]), "");
    assert!(home_folder.join("theirs.txt").is_file());
}

#[cfg(unix)]
#[tokio::test]
async fn a_task_that_comes_back_in_a_copy_leaves_the_branch_it_left_behind() {
    let world = World::committed().await;
    let (home, home_folder) = world.project("Home").await;
    let from = world.folder.display().to_string();
    run_git(&home_folder, &["pull", "--quiet", &from, "main"]);
    // What its Copy here left as the Task moved away: its branch, with a
    // commit only there.
    run_git(
        &home_folder,
        &["checkout", "--quiet", "-b", "banda/work-1a2b"],
    );
    std::fs::write(home_folder.join("left.txt"), "left\n").unwrap();
    run_git(&home_folder, &["add", "--all"]);
    run_git(&home_folder, &["commit", "--quiet", "-m", "left"]);
    let left = run_git(&home_folder, &["rev-parse", "HEAD"]);
    run_git(&home_folder, &["checkout", "--quiet", "main"]);
    let head = world.git(&["rev-parse", "HEAD"]);

    let id = "01234567-89ab-cdef-0123-456789abcdef";
    let pack = json!({ "move": id, "thread": "t-1" });
    let packed = world.call("git.pack_folder", pack).await.unwrap();
    let data = async |project| {
        let opened = world.kernel.project(project).await.unwrap();
        opened.data().join("moves")
    };
    let (out, into) = (data(world.project).await, data(home).await);
    std::fs::create_dir_all(&into).unwrap();
    let part = into.join(format!("{id}.bundle.part"));
    std::fs::copy(out.join(format!("{id}.bundle")), part).unwrap();
    let unpack = json!({
        "move": id, "thread": "t-1", "branch": "main", "head": head,
        "sha256": packed["sha256"], "copy": "work-1a2b",
    });
    let person = Participant::Person(world.owner);
    let unpacked = (world.kernel)
        .call(person, "git.unpack_folder", Some(home), None, unpack)
        .await
        .unwrap();
    assert_eq!(unpacked["copy"], json!("work-1a2b-2"), "{unpacked}");
    let kept = run_git(&home_folder, &["rev-parse", "banda/work-1a2b"]);
    assert_eq!(kept, left, "the branch it left keeps its work");
}

/// A Copy of the world's Project named `name`, and its folder.
async fn copy_of(world: &World, name: &str) -> PathBuf {
    let made = (world.kernel)
        .call(
            Participant::Person(world.owner),
            "projects.copy",
            None,
            Some(CommandId::new()),
            json!({ "project": world.project, "name": name }),
        )
        .await
        .unwrap();
    PathBuf::from(made["folder"].as_str().unwrap())
}

/// `method` of git asked in the world's Copy `copy`, or in none.
async fn in_copy(
    world: &World,
    copy: Option<&str>,
    method: &str,
    params: &Value,
) -> Result<Value, Refusal> {
    let person = Participant::Person(world.owner);
    (world.kernel)
        .answer_in(
            person,
            method,
            Some(world.project),
            copy,
            None,
            None,
            params.clone(),
        )
        .await
        .map(|answer| answer.value)
}

/// "Edit from here" with its files (ADR 0153): the Copy's work tree goes
/// back to how it was as the turn began, and nothing else of the
/// repository does.
#[tokio::test]
async fn a_copys_files_go_back_to_how_they_were_as_a_turn_began() {
    let world = World::committed().await;
    // Git for Windows would check the Copy's files out with CRLF.
    world.git(&["config", "core.autocrlf", "false"]);
    let folder = copy_of(&world, "quiet-3f2a").await;
    let write = |path: &str, text: &str| {
        let file = folder.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let read = |path: &str| std::fs::read_to_string(folder.join(path)).ok();
    let (thread, turn) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    let ask = json!({ "thread": thread, "turn": turn });
    let copy = Some("quiet-3f2a");

    world
        .tell(json!({ "kind": "thread.started", "thread": thread, "copy": "quiet-3f2a" }))
        .await;
    // Before the turn: a change of the Person's not committed, which the
    // checkpoint holds, and files git ignores, which it does not.
    write(".gitignore", "ignored/\n.env\n");
    write("a.txt", "one\nmine\nthree\n");
    write("ignored/kept.txt", "before\n");
    write(".env", "KEY=1\n");
    // And a file a filter driver cleans, committed, which a checkpoint
    // holds only as the index has it.
    write(".gitattributes", "*.bin filter=keep\n");
    write("big.bin", "v1\n");
    run_git(&folder, &["add", ".gitattributes", "big.bin"]);
    run_git(&folder, &["commit", "--quiet", "-m", "a filtered file"]);
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;

    // No checkpoint of another turn; and while this one runs, no rewind,
    // nor while a fork that works in the same Copy does.
    let other = json!({ "thread": thread, "turn": ProjectId::new().to_string() });
    let none = in_copy(&world, copy, "git.rewindable", &other).await;
    assert_eq!(none.unwrap(), json!({}));
    let working = in_copy(&world, copy, "git.rewind", &ask).await.unwrap_err();
    assert_eq!(working.code, Code::Conflict);

    // The turn changes a file, removes one, makes two, one in a folder of
    // its own, commits a part of it, and writes where git ignores.
    write("a.txt", "one\nits\nthree\n");
    std::fs::remove_file(folder.join("d.txt")).unwrap();
    write("new.txt", "new\n");
    write("big.bin", "v2\n");
    run_git(&folder, &["add", "new.txt", "big.bin"]);
    run_git(&folder, &["commit", "--quiet", "-m", "the turn's"]);
    write("made/deep/new.txt", "new\n");
    write("ignored/kept.txt", "after\n");
    // It stops ignoring a file that was there before it: in no checkpoint,
    // so not one it made.
    write(".gitignore", "ignored/\n");
    world.say("turn.ended", &thread, &turn).await;
    world.checkpoints(2).await;
    let (fork, forks) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    world
        .tell(json!({ "kind": "thread.started", "thread": fork, "copy": "quiet-3f2a" }))
        .await;
    world.say("turn.started", &fork, &forks).await;
    world.checkpoints(3).await;
    let working = in_copy(&world, copy, "git.rewind", &ask).await.unwrap_err();
    assert_eq!(working.code, Code::Conflict, "its fork works there");
    world.say("turn.ended", &fork, &forks).await;
    world.checkpoints(4).await;
    let head = run_git(&folder, &["rev-parse", "HEAD"]);
    let index = std::fs::read(folder.join(run_git(&folder, &["rev-parse", "--git-path", "index"])));

    // Only in the Copy the Thread started in.
    for wrong in [None, Some("other")] {
        if wrong.is_some() {
            copy_of(&world, "other").await;
        }
        let refused = in_copy(&world, wrong, "git.rewind", &ask)
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{wrong:?}");
    }

    let differ = in_copy(&world, copy, "git.rewindable", &ask).await.unwrap();
    // a, d, new and made/deep/new, and .gitignore with the .env it let in.
    assert_eq!(differ, json!({ "files": 6 }));
    in_copy(&world, copy, "git.rewind", &ask).await.unwrap();

    assert_eq!(read("a.txt").as_deref(), Some("one\nmine\nthree\n"));
    assert_eq!(read("d.txt").as_deref(), Some("doomed\n"));
    assert_eq!(read("new.txt"), None);
    assert!(
        !folder.join("made").exists(),
        "the folders it left empty go"
    );
    assert_eq!(read("ignored/kept.txt").as_deref(), Some("after\n"));
    assert_eq!(read(".gitignore").as_deref(), Some("ignored/\n.env\n"));
    assert_eq!(read(".env").as_deref(), Some("KEY=1\n"), "ignored then");
    assert_eq!(read("big.bin").as_deref(), Some("v2\n"), "a filter's");
    // The history and the index stay: the turn's commit is still `HEAD`.
    assert_eq!(run_git(&folder, &["rev-parse", "HEAD"]), head);
    let after = std::fs::read(folder.join(run_git(&folder, &["rev-parse", "--git-path", "index"])));
    assert!(index.unwrap() == after.unwrap(), "the index was written");
    // The Project's own folder is as it was.
    assert_eq!(world.git(&["status", "--porcelain"]), "");
    let again = in_copy(&world, copy, "git.rewindable", &ask).await.unwrap();
    assert_eq!(again, json!({ "files": 0 }));
}
