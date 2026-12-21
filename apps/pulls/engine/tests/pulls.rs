//! The pulls module through the kernel, with a `gh` of the test's own that
//! answers as GitHub would: links made by the Person, by an Agent's tool
//! and by its own `gh pr create`, read and judged, and let go of.

#[cfg(unix)]
use banda_kernel::{AgentId, EventFilter};
use banda_kernel::{
    Call, CommandId, Kernel, Kind, Module, Participant, PersonId, ProjectId, Refusal, Right, Scope,
};
use banda_pulls::Pulls;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// The agents module as pulls hears it: `say { kind, thread, … }` writes
/// the fact `kind` about `thread`, by whoever calls.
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

    async fn call(&self, call: Call, _: &str, fact: Value) -> Result<Value, Refusal> {
        let by = call.participant();
        call.command(move |tx| {
            let (kind, thread) = (fact["kind"].as_str().unwrap(), fact["thread"].as_str());
            tx.say(Raw(kind, &fact["payload"]), thread, by)?;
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
    /// What `restart` reads through again.
    #[cfg(unix)]
    gh: PathBuf,
    _root: tempfile::TempDir,
}

/// The engine on the data under `root`, with pulls reading through `gh`.
async fn engine(root: &Path, owner: PersonId, gh: PathBuf) -> Arc<Kernel> {
    open(root, owner, gh).await.unwrap()
}

async fn open(
    root: &Path,
    owner: PersonId,
    gh: PathBuf,
) -> Result<Arc<Kernel>, banda_kernel::Error> {
    Kernel::builder(root.join("projects"), root.join(".data"), owner)
        .machine(root.join(".data/machine"))
        .module(Pulls::new().gh(gh))
        .module(Agents)
        .module(Desk)
        .open()
        .await
}

/// GitHub's answer for one pull request, `r0.p0`: its checks failed.
#[cfg(unix)]
fn answer(number: u32) -> Value {
    let check = |name: &str, conclusion: &str| {
        json!({"__typename": "CheckRun", "name": name, "status": "COMPLETED",
               "conclusion": conclusion, "startedAt": "2026-11-06T10:00:00Z",
               "checkSuite": {"workflowRun": {"workflow": {"name": "CI"}}}})
    };
    let contexts = json!({"nodes": [check("e2e", "FAILURE"), check("lint", "SUCCESS")]});
    let commits = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": contexts}}}]});
    let asked = json!({"nodes": [{"requestedReviewer": {"login": "roma"}}]});
    let pull = json!({
        "number": number, "url": format!("https://github.com/o/r/pull/{number}"),
        "title": "feat: the bar", "state": "OPEN", "isDraft": false,
        "headRefName": "feat/bar", "baseRefName": "main",
        "additions": 12, "deletions": 3,
        "updatedAt": "2026-11-06T10:00:00Z", "mergedAt": null, "closedAt": null,
        "mergeable": "MERGEABLE", "reviewDecision": null, "autoMergeRequest": null,
        "reviewRequests": asked, "commits": commits,
    });
    json!({"data": {"viewer": {"login": "roma"}, "r0": {"p0": pull}}})
}

/// A `gh` that prints `answer`, counts its runs in `runs` beside it and
/// keeps what it is asked in `asked`.
#[cfg(unix)]
fn gh(root: &Path, answer: &Value) -> PathBuf {
    std::fs::write(root.join("answer.json"), answer.to_string()).unwrap();
    let script = format!(
        "#!/bin/sh\necho run >> '{runs}'\nprintf '%s\\n---\\n' \"$*\" >> '{asked}'\ncat '{answer}'\n",
        runs = root.join("runs").display(),
        asked = root.join("asked").display(),
        answer = root.join("answer.json").display()
    );
    gh_of(root, &script)
}

/// `script` as the `gh` of `root`. Another process writes it: written
/// here, a fork of a test beside this one may hold it open as it starts,
/// "Text file busy".
#[cfg(unix)]
fn gh_of(root: &Path, script: &str) -> PathBuf {
    let (written, path) = (root.join("gh.sh"), root.join("gh"));
    std::fs::write(&written, script).unwrap();
    let mut install = Command::new("install");
    install.args(["-m", "755"]).arg(&written).arg(&path);
    assert!(install.status().unwrap().success(), "gh is put in place");
    path
}

impl World {
    async fn new(gh: impl FnOnce(&Path) -> PathBuf) -> World {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let gh = gh(root.path());
        let kernel = engine(root.path(), owner, gh.clone()).await;
        let made = kernel
            .call(
                Participant::Person(owner),
                "projects.create",
                None,
                Some(CommandId::new()),
                json!({ "name": "Work" }),
            )
            .await
            .unwrap();
        let project: ProjectId = serde_json::from_value(made["id"].clone()).unwrap();
        let folder = kernel
            .project(project)
            .await
            .unwrap()
            .folder()
            .to_path_buf();
        let git = |args: &[&str]| {
            let done = Command::new("git")
                .args(args)
                .current_dir(&folder)
                .output()
                .unwrap();
            assert!(done.status.success(), "git {args:?}");
        };
        git(&["init", "--quiet"]);
        git(&["remote", "add", "origin", "git@github.com:o/r.git"]);
        World {
            kernel,
            owner,
            project,
            #[cfg(unix)]
            gh,
            _root: root,
        }
    }

    /// The engine stopped, and started again on the same data, its
    /// Project open again: nothing pulls held of it kept it open.
    #[cfg(unix)]
    async fn restart(self) -> World {
        self.restart_with(|| {}).await
    }

    #[cfg(unix)]
    async fn restart_with(self, stopped: impl FnOnce()) -> World {
        let data = self._root.path().join(".data");
        let locks = [
            data.join(format!("projects/{}/project.lock", self.project)),
            data.join("machine/project.lock"),
        ];
        drop(self.kernel);
        let free = |lock| std::fs::File::open(lock).is_ok_and(|file| file.try_lock().is_ok());
        let mut freed = false;
        for _ in 0..500 {
            freed = locks.iter().all(free);
            if freed {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(freed, "the engine stopped, and its Project stayed open");
        stopped();
        // A test beside this one that starts a program as a lock is let go,
        // or probed, gives the child a copy of it until its program runs
        // (#4614): the engine opens its Project again once the child has.
        let mut refused = None;
        for _ in 0..500 {
            match open(self._root.path(), self.owner, self.gh.clone()).await {
                Ok(kernel) => match kernel.project(self.project).await {
                    Ok(_) => return World { kernel, ..self },
                    Err(refusal) => refused = Some(refusal.to_string()),
                },
                Err(error) => refused = Some(error.to_string()),
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the engine started again without its Project: {refused:?}");
    }

    /// The engine started again as another's machine, and the one who had
    /// it, a viewer of it now.
    #[cfg(unix)]
    async fn lowered(mut self) -> (World, Participant) {
        let viewer = std::mem::replace(&mut self.owner, PersonId::new());
        let world = self.restart().await;
        let lower = json!({ "person": viewer, "role": "viewer" });
        let (by, command) = (world.person(), Some(CommandId::new()));
        let call = world.kernel.call(by, "members.role", None, command, lower);
        call.await.unwrap();
        (world, Participant::Person(viewer))
    }

    fn person(&self) -> Participant {
        Participant::Person(self.owner)
    }

    async fn call(&self, by: Participant, method: &str, params: Value) -> Result<Value, Refusal> {
        let commands = ["pulls.link", "pulls.unlink", "pulls.tell", "agents.say"];
        let command = commands.contains(&method).then(CommandId::new);
        self.kernel
            .call(by, method, Some(self.project), command, params)
            .await
    }

    async fn list(&self) -> Value {
        self.call(self.person(), "pulls.list", json!({}))
            .await
            .unwrap()
    }

    /// The test Project's own database, for what no call says or does.
    #[cfg(unix)]
    fn store(&self) -> rusqlite::Connection {
        let path = self
            ._root
            .path()
            .join(".data/projects")
            .join(self.project.to_string())
            .join("project.sqlite3");
        let sql = rusqlite::Connection::open(path).unwrap();
        sql.busy_timeout(Duration::from_secs(5)).unwrap();
        sql
    }

    /// The list once `until` holds of it, within five seconds.
    #[cfg(unix)]
    async fn list_until(&self, until: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..100 {
            let listed = self.list().await;
            if until(&listed) {
                return listed;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the list never came: {}", self.list().await);
    }
}

/// Until `so` holds, within ten seconds, or fails saying `what` never did.
#[cfg(unix)]
async fn eventually(what: &str, so: impl AsyncFn() -> bool) {
    for _ in 0..200 {
        if so().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never: {what}");
}

#[cfg(unix)]
fn runs(root: &Path) -> usize {
    std::fs::read_to_string(root.join("runs"))
        .map(|text| text.lines().count())
        .unwrap_or(0)
}

#[cfg(unix)]
#[tokio::test]
async fn the_person_links_a_pull_request_and_sees_what_it_needs() {
    let world = World::new(|root| gh(root, &answer(5))).await;
    let linked = world
        .call(
            world.person(),
            "pulls.link",
            json!({ "pull": "#5", "thread": "t1" }),
        )
        .await
        .unwrap();
    assert_eq!(linked["repo"], "o/r");
    assert_eq!(linked["number"], 5);
    let listed = world.list().await;
    let linked = &listed["pulls"][0];
    assert_eq!(linked["by"], "person");
    assert_eq!(linked["auto_fix"], false);
    assert_eq!(linked["snapshot"]["checks"], "failing");
    assert_eq!(linked["snapshot"]["counted"]["failed"], 1);
    assert_eq!(linked["snapshot"]["asked_of_you"], true);
    assert_eq!(linked["need"], "failing");
    // Linked by the Person, nothing tells an Agent: the Person's turn.
    assert_eq!(linked["turn"], "person");

    // Read once, by the link and not by the loop it woke too (#2280); the
    // list reads it no more until it is due.
    let listed = world.list().await;
    assert_eq!(listed["pulls"].as_array().unwrap().len(), 1);
    assert_eq!(runs(world._root.path()), 1);

    // A watch says the list as it is.
    let mut watch = world
        .kernel
        .stream(
            world.person(),
            "pulls.watch",
            Some(world.project),
            json!({}),
        )
        .await
        .unwrap();
    // Its first list may be the one read as the Project opened, before
    // the link: the read the watch starts says it again with the link.
    let linked = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let said = watch.recv().await.unwrap();
            if !said["pulls"][0]["number"].is_null() {
                return said;
            }
        }
    });
    let first = linked.await.unwrap();
    assert_eq!(first["pulls"][0]["number"], 5);

    let thread = world
        .call(world.person(), "pulls.list_task", json!({ "thread": "t1" }))
        .await
        .unwrap();
    assert_eq!(thread.as_array().unwrap().len(), 1);

    world
        .call(
            world.person(),
            "pulls.unlink",
            json!({ "pull": "https://github.com/o/r/pull/5", "thread": "t1" }),
        )
        .await
        .unwrap();
    assert!(world.list().await["pulls"].as_array().unwrap().is_empty());
    let again = world
        .call(
            world.person(),
            "pulls.unlink",
            json!({ "pull": "#5", "thread": "t1" }),
        )
        .await;
    assert!(
        again.is_err(),
        "a pull request not linked is not let go of twice"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn an_agent_s_gh_pr_create_links_what_it_made_once() {
    let world = World::new(|root| gh(root, &answer(7))).await;
    let agent = Participant::Agent(AgentId::new());
    let say =
        |kind: &str, payload: Value| json!({ "kind": kind, "thread": "t2", "payload": payload });
    let facts = [
        say("turn.started", json!({ "turn": "u1" })),
        say(
            "tool.started",
            json!({ "item": "i1", "turn": "u1", "title": "git push -u origin HEAD && gh pr create --fill",
                    "tool": "execute", "status": "running", "content": [] }),
        ),
        say(
            "tool.output",
            json!({ "item": "i1", "text": "https://github.com/o/r/pull/7\n", "cut": false }),
        ),
        say(
            "tool.changed",
            json!({ "item": "i1", "status": "done", "exit": { "code": 0 } }),
        ),
    ];
    for fact in &facts {
        world.call(agent, "agents.say", fact.clone()).await.unwrap();
    }
    // It asked that the Task wait on it, and the Tasks say it does.
    let url = "https://github.com/o/r/pull/7";
    asked_to_wait(&world, url).await;
    let waits = json!({ "source": "pulls", "subject": url });
    world
        .call(agent, "agents.say", say("wait.set", waits))
        .await
        .unwrap();
    let listed = world
        .list_until(|listed| listed["pulls"][0]["auto_fix"] == true)
        .await;
    let pull = &listed["pulls"][0];
    assert_eq!(pull["number"], 7);
    assert_eq!(pull["owner"], "t2");
    assert_eq!(pull["by"], "agent");
    assert_eq!(pull["auto_fix"], true);
    // Its Agent works: its turn.
    assert_eq!(pull["turn"], "agent");

    // The Agent's tool names its own Thread without saying it.
    let mine = world
        .call(agent, "pulls.list_task", json!({}))
        .await
        .unwrap();
    assert_eq!(mine[0]["number"], 7);

    // Let go of, the same call heard again does not link it again.
    world
        .call(
            world.person(),
            "pulls.unlink",
            json!({ "pull": "#7", "thread": "t2" }),
        )
        .await
        .unwrap();
    world
        .call(agent, "agents.say", facts[1].clone())
        .await
        .unwrap();
    world
        .call(agent, "agents.say", facts[2].clone())
        .await
        .unwrap();
    world
        .call(agent, "agents.say", facts[3].clone())
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(world.list().await["pulls"].as_array().unwrap().is_empty());
}

/// What pulls said of the pull request at `url`, the first first: each
/// fact's kind and words, and each wait it asked for or ended.
#[cfg(unix)]
async fn news(world: &World, url: &str) -> Vec<(String, String)> {
    let project = world.kernel.project(world.project).await.unwrap();
    let filter = EventFilter {
        module: Some("pulls".into()),
        subject: Some(url.into()),
        kinds: Some(
            [
                "watch.asked",
                "watch.ended",
                "checks.failed",
                "checks.passed",
                "conflict.found",
                "pull.merged",
                "pull.closed",
            ]
            .map(String::from)
            .to_vec(),
        ),
    };
    let events = project.events_after(0, filter, usize::MAX).await.unwrap();
    events
        .into_iter()
        .map(|e| {
            let says = match e.payload["notice"].as_str() {
                Some(notice) => notice.to_owned(),
                None => format!(
                    "{} {}",
                    e.payload["thread"].as_str().unwrap(),
                    e.payload["waits"]
                ),
            };
            (e.kind, says)
        })
        .collect()
}

/// Until pulls asked that a Task wait on the pull request at `url`: it
/// keeps the link apart from what the Agent says, and a wait said before
/// the link is kept is kept on no link.
#[cfg(unix)]
async fn asked_to_wait(world: &World, url: &str) {
    let asked = async || !news(world, url).await.is_empty();
    eventually("pulls asks that the Task wait", asked).await;
}

/// GitHub's answer for #7 with `head` as its head's commit, and `state`.
#[cfg(unix)]
fn on(head: &str, state: &str) -> Value {
    let mut answer = answer(7);
    let pull = &mut answer["data"]["r0"]["p0"];
    pull["headRefOid"] = json!(head);
    pull["state"] = json!(state);
    answer
}

/// `answer` as GitHub's now, read once more and kept.
#[cfg(unix)]
async fn read_again(world: &World, answer: Value) {
    let root = world._root.path();
    // Put in place whole: a `gh` that runs now reads the one or the other.
    std::fs::write(root.join("next.json"), answer.to_string()).unwrap();
    std::fs::rename(root.join("next.json"), root.join("answer.json")).unwrap();
    let asked = banda_kernel::now_ms();
    world
        .call(world.person(), "pulls.refresh", json!({}))
        .await
        .unwrap();
    let read = |listed: &Value| listed["pulls"][0]["snapshot"]["synced_at"].as_i64();
    world
        .list_until(|listed| read(listed).is_some_and(|read| read >= asked))
        .await;
}

/// A pull request its Agent made is watched for its Task with no window
/// open (ADR 0159, decision 3): its first read says nothing, a new head's
/// failed check and its merge are said once each, to that Task.
#[cfg(unix)]
#[tokio::test]
async fn a_watched_pull_request_says_what_changed_once_to_its_task() {
    let world = World::new(|root| gh(root, &on("aaaaaaa1", "OPEN"))).await;
    let agent = Participant::Agent(AgentId::new());
    let say =
        |kind: &str, payload: Value| json!({ "kind": kind, "thread": "t2", "payload": payload });
    for fact in [
        say("turn.started", json!({ "turn": "u1" })),
        say(
            "tool.started",
            json!({ "item": "i1", "turn": "u1", "title": "gh pr create --fill",
                    "tool": "execute", "status": "running", "content": [] }),
        ),
        say(
            "tool.output",
            json!({ "item": "i1", "text": "https://github.com/o/r/pull/7\n", "cut": false }),
        ),
        say(
            "tool.changed",
            json!({ "item": "i1", "status": "done", "exit": { "code": 0 } }),
        ),
    ] {
        world.call(agent, "agents.say", fact).await.unwrap();
    }
    // The Tasks say it waits on the pull request, as pulls asked.
    let pull = "https://github.com/o/r/pull/7";
    asked_to_wait(&world, pull).await;
    let waits = say("wait.set", json!({ "source": "pulls", "subject": pull }));
    world.call(agent, "agents.say", waits).await.unwrap();
    // Read and kept with no list asked for, as a list reads it itself: red
    // already, as it was linked, it is the baseline.
    let store = world.store();
    let kept = async || -> bool {
        let any = "SELECT EXISTS (SELECT 1 FROM pulls_read)";
        store.query_row(any, [], |row| row.get(0)).unwrap()
    };
    eventually("it is read with no window", kept).await;
    assert_eq!(news(&world, pull).await.len(), 1, "only the wait it asked");

    read_again(&world, on("bbbbbbb2", "OPEN")).await;
    read_again(&world, on("bbbbbbb2", "OPEN")).await;
    read_again(&world, on("bbbbbbb2", "MERGED")).await;
    assert_eq!(
        news(&world, pull).await,
        [
            ("watch.asked".to_owned(), "t2 true".to_owned()),
            (
                "checks.failed".to_owned(),
                "Update on #7: 1 check failed on bbbbbbb: CI/e2e.".to_owned()
            ),
            ("pull.merged".to_owned(), "Update on #7: merged.".to_owned()),
            // Merged, it is waited on no more: after its news.
            ("watch.ended".to_owned(), "t2 false".to_owned()),
        ]
    );
}

/// A pull request an Agent made as the engine stopped is linked as it
/// starts again: pulls hears the call it followed again, from where it
/// last acked (ADR 0082, decision 6), and nothing it held of the Project
/// kept it open.
#[cfg(unix)]
#[tokio::test]
async fn a_pull_request_made_as_the_engine_stopped_is_linked_once_it_starts_again() {
    let world = World::new(|root| gh(root, &answer(7))).await;
    let agent = Participant::Agent(AgentId::new());
    let say =
        |kind: &str, payload: Value| json!({ "kind": kind, "thread": "t3", "payload": payload });
    let before = [
        say("turn.started", json!({ "turn": "u1" })),
        say(
            "tool.started",
            json!({ "item": "i1", "turn": "u1", "title": "gh pr create --fill",
                    "tool": "execute", "status": "running", "content": [] }),
        ),
        say(
            "tool.output",
            json!({ "item": "i1", "text": "https://github.com/o/r/pull/7\n", "cut": false }),
        ),
    ];
    for fact in before {
        world.call(agent, "agents.say", fact).await.unwrap();
    }
    let world = world.restart().await;
    let done = say(
        "tool.changed",
        json!({ "item": "i1", "status": "done", "exit": { "code": 0 } }),
    );
    world.call(agent, "agents.say", done).await.unwrap();
    let listed = world
        .list_until(|listed| listed["pulls"][0]["number"] == 7)
        .await;
    let pulls = listed["pulls"].as_array().unwrap();
    assert_eq!(pulls.len(), 1);
    assert_eq!(pulls[0]["owner"], "t3");
    assert_eq!(pulls[0]["by"], "agent");
}

/// A removed Project closes: nothing pulls keeps of it holds it open, so
/// its data goes, and a window's watch of its list ends.
#[tokio::test]
async fn a_removed_project_closes_and_its_watch_ends() {
    let world = World::new(|root| root.join("no-gh-here")).await;
    let mut watch = world
        .kernel
        .stream(
            world.person(),
            "pulls.watch",
            Some(world.project),
            json!({}),
        )
        .await
        .unwrap();
    let first = tokio::time::timeout(Duration::from_secs(5), watch.recv()).await;
    assert!(first.unwrap().is_some());
    let remove = json!({ "project": world.project });
    (world.kernel)
        .call(
            world.person(),
            "projects.remove",
            None,
            Some(CommandId::new()),
            remove,
        )
        .await
        .unwrap();
    let ended = tokio::time::timeout(Duration::from_secs(5), watch.recv()).await;
    assert!(ended.unwrap().is_none(), "the watch ends with its Project");
    let gone = (world._root.path()).join(format!(".data/projects/{}.gone", world.project));
    for _ in 0..500 {
        if !gone.exists() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the removed Project stayed open, and its data with it");
}

#[tokio::test]
async fn without_gh_the_list_says_why_and_holds_no_state() {
    let world = World::new(|root| root.join("no-gh-here")).await;
    let linked = world
        .call(
            world.person(),
            "pulls.link",
            json!({ "pull": "https://github.com/o/r/pull/9", "thread": "t1" }),
        )
        .await
        .unwrap();
    assert!(linked.get("snapshot").is_none());
    let listed = world.list().await;
    assert!(listed["missing"].as_str().unwrap().contains("gh"));
    assert!(listed["pulls"][0].get("need").is_none());
    let refused = world
        .call(
            world.person(),
            "pulls.link",
            json!({ "pull": "not a pull request", "thread": "t1" }),
        )
        .await;
    assert!(refused.is_err());
}

/// The Person's switch (ADR 0159, decision 4): on, the Task that links
/// the pull request is asked to wait on it; off, it is asked to wait no
/// more, before the Tasks answered too; with no Task that links it, it
/// is refused.
#[cfg(unix)]
#[tokio::test]
async fn the_persons_switch_asks_that_a_task_wait_on_a_pull_request_or_no_more() {
    let world = World::new(|root| gh(root, &on("aaaaaaa1", "OPEN"))).await;
    let pull = "https://github.com/o/r/pull/7";
    let tell = |on: bool| {
        world.call(
            world.person(),
            "pulls.tell",
            json!({ "pull": pull, "on": on }),
        )
    };
    assert!(tell(true).await.is_err(), "no Task links it yet");
    world
        .call(
            world.person(),
            "pulls.link",
            json!({ "pull": pull, "thread": "t1" }),
        )
        .await
        .unwrap();
    tell(true).await.unwrap();
    // Off at once, before the Tasks answered: it is asked all the same.
    tell(false).await.unwrap();
    assert_eq!(
        news(&world, pull).await,
        [
            ("watch.asked".to_owned(), "t1 true".to_owned()),
            ("watch.ended".to_owned(), "t1 false".to_owned()),
        ]
    );
}

/// A `gh` that says `out`, and `err` as it fails, until its `answer.json`
/// is there; it counts its runs.
#[cfg(unix)]
fn gh_that_fails(root: &Path, out: &str, err: &str) -> PathBuf {
    std::fs::write(root.join("out"), out).unwrap();
    std::fs::write(root.join("err"), err).unwrap();
    let script = "#!/bin/sh\ncd \"$(dirname \"$0\")\" || exit 1\necho run >> runs\n\
                  cat answer.json 2>/dev/null && exit 0\ncat out; cat err >&2; exit 1\n";
    gh_of(root, script)
}

/// A pull request GitHub does not have is asked for once a minute, not
/// each second, whoever follows the list or reads it, and a refresh asks
/// again at once: its repository may have come back (#4766).
#[cfg(unix)]
#[tokio::test]
async fn a_pull_request_github_does_not_have_is_not_asked_for_each_second() {
    let none = json!({ "data": { "viewer": { "login": "roma" }, "r0": { "p0": null } },
                       "errors": [{ "type": "NOT_FOUND" }] });
    let gone = "gh: Could not resolve to a PullRequest with the number of 7.\n";
    let world = World::new(|root| gh_that_fails(root, &none.to_string(), gone)).await;
    let root = world._root.path();
    let link = json!({ "pull": "#7", "thread": "t1" });
    let linked = world.call(world.person(), "pulls.link", link);
    assert!(linked.await.unwrap()["snapshot"].is_null());
    let watch = world.kernel.stream(
        world.person(),
        "pulls.watch",
        Some(world.project),
        json!({}),
    );
    let _watch = watch.await.unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    world.list().await;
    assert_eq!(runs(root), 1);

    std::fs::write(root.join("answer.json"), answer(7).to_string()).unwrap();
    world
        .call(world.person(), "pulls.refresh", json!({}))
        .await
        .unwrap();
    world
        .list_until(|listed| listed["pulls"][0]["need"] == "failing")
        .await;
    assert_eq!(runs(root), 2);
}

/// Once GitHub asked Banda to wait, a new link and each list wait too, but
/// for a link on another host, which asked for nothing (#4766).
#[cfg(unix)]
#[tokio::test]
async fn a_pause_github_asked_for_holds_for_a_link_and_a_list() {
    let limit = "gh: API rate limit exceeded for user ID 1.\n";
    let world = World::new(|root| gh_that_fails(root, "", limit)).await;
    for pull in ["#7", "#8"] {
        let link = json!({ "pull": pull, "thread": "t1" });
        world
            .call(world.person(), "pulls.link", link)
            .await
            .unwrap();
    }
    world.list().await;
    assert_eq!(runs(world._root.path()), 1);

    let elsewhere = json!({ "pull": "https://git.example.com/o/r/pull/9", "thread": "t1" });
    world
        .call(world.person(), "pulls.link", elsewhere)
        .await
        .unwrap();
    assert_eq!(runs(world._root.path()), 2);
}

/// A link still being read is read by no other: not by the loop, which
/// its Task's wait wakes meanwhile, nor by a list (#4766).
#[cfg(unix)]
#[tokio::test]
async fn an_agents_link_asks_github_once_though_its_wait_wakes_the_loop() {
    let world = World::new(|root| {
        // For its `answer.json`.
        gh(root, &answer(7));
        let script = "#!/bin/sh\ncd \"$(dirname \"$0\")\" || exit 1\necho run >> runs\n\
                      sleep 1\ncat answer.json\n";
        gh_of(root, script)
    })
    .await;
    let agent = Participant::Agent(AgentId::new());
    let url = "https://github.com/o/r/pull/7";
    let link = world.call(agent, "pulls.link", json!({ "pull": url, "thread": "t2" }));
    let waits = async {
        asked_to_wait(&world, url).await;
        let wait = json!({ "kind": "wait.set", "thread": "t2",
                           "payload": { "source": "pulls", "subject": url } });
        world.call(agent, "agents.say", wait).await.unwrap();
        world.list().await
    };
    let (linked, listed) = tokio::join!(link, waits);
    assert_eq!(linked.unwrap()["snapshot"]["checks"], "failing");
    // The list waits for that one answer too.
    assert_eq!(listed["pulls"][0]["snapshot"]["checks"], "failing");
    world
        .list_until(|listed| listed["pulls"][0]["auto_fix"] == true)
        .await;
    assert_eq!(runs(world._root.path()), 1);
}

/// One who only reads opens the page of a pull request of the Project's
/// repository, or of one its Tasks link, and of no other (#3418).
#[cfg(unix)]
#[tokio::test]
async fn one_who_only_reads_opens_the_pages_of_the_projects_pull_requests() {
    let world = World::new(|root| gh(root, &answer(5))).await;
    let (linked, other) = (
        "https://github.com/x/linked/pull/7",
        "https://github.com/x/other/pull/7",
    );
    let upper = "https://github.com/X/Linked/pull/7";
    let link = json!({ "pull": linked, "thread": "t1" });
    (world.call(world.person(), "pulls.link", link).await).unwrap();
    let (world, viewer) = world.lowered().await;

    // What GitHub's stand-in answers is no page: past the Project's word,
    // the refusal is another.
    let words = "A pull request of another repository opens on GitHub.";
    let said = async |by: Participant, pull: &str| {
        let asked = world.call(by, "pulls.page", json!({ "pull": pull })).await;
        asked.err().map(|refused| refused.message)
    };
    for pull in ["#5", "https://github.com/O/R/pull/5", linked, upper] {
        assert_ne!(said(viewer, pull).await.as_deref(), Some(words), "{pull}");
    }
    assert_eq!(said(viewer, other).await.as_deref(), Some(words));
    assert_ne!(said(world.person(), other).await.as_deref(), Some(words));
}

#[cfg(unix)]
impl World {
    /// pulls' facts of `kinds` on the Task `t1`, once there are `count`
    /// of them, or what there is after five seconds.
    async fn told(&self, kinds: &[&str], count: usize) -> Vec<banda_kernel::Event> {
        let project = self.kernel.project(self.project).await.unwrap();
        let filter = || EventFilter {
            module: Some("pulls".into()),
            subject: Some("t1".into()),
            kinds: Some(kinds.iter().map(|kind| kind.to_string()).collect()),
        };
        let mut said = Vec::new();
        for _ in 0..100 {
            said = project.events_after(0, filter(), usize::MAX).await.unwrap();
            if said.len() >= count {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        said
    }

    /// What its `gh` was asked, a query each.
    fn asked(&self) -> Vec<String> {
        let asked = std::fs::read_to_string(self._root.path().join("asked")).unwrap();
        let asked = asked.split("\n---\n").filter(|a| !a.is_empty());
        asked.map(str::to_owned).collect()
    }
}

/// A `gh` that answers each query as GitHub answers both of a post
/// (#4297), the page's id and then the comment's address, and says the
/// repository is private.
#[cfg(unix)]
fn gh_that_posts(root: &Path) -> PathBuf {
    let answer = json!({ "data": {
        "repository": { "issueOrPullRequest": { "id": "I_kw1" }, "isPrivate": true },
        "addComment": { "commentEdge": { "node": { "url": "https://github.com/o/r/issues/8#issuecomment-1" } } },
    } });
    gh(root, &answer)
}

/// The Person's answer the Tasks ask to post goes out as its words, as
/// they are, and the Tasks are told where; one an Agent's fact asks for
/// goes nowhere (#4297).
#[cfg(unix)]
#[tokio::test]
async fn the_persons_answer_is_posted_as_its_words_and_an_agents_is_not() {
    let world = World::new(gh_that_posts).await;
    let words = "**Merge the lists?**\nOne list.\n\n<sub>Answered in Banda.</sub>";
    let posting = |item: &str| {
        let payload =
            json!({ "item": item, "page": "https://github.com/o/r/issues/8", "words": words });
        json!({ "kind": "question.posting", "thread": "t1", "payload": payload })
    };
    let agent = Participant::Agent(AgentId::new());
    world
        .call(agent, "agents.say", posting("q0"))
        .await
        .unwrap();
    world
        .call(world.person(), "agents.say", posting("q1"))
        .await
        .unwrap();
    let said = world.told(&["answer.posted", "answer.unposted"], 1).await;
    let said: Vec<_> = said.into_iter().map(|e| (e.kind, e.payload)).collect();
    assert_eq!(
        said,
        [(
            "answer.posted".to_owned(),
            json!({ "item": "q1", "url": "https://github.com/o/r/issues/8#issuecomment-1" })
        )],
        "the Person's alone"
    );
    let asked = world.asked();
    assert_eq!(asked.len(), 2, "its id, then the comment: {asked:?}");
    assert!(
        asked[0].contains("issueOrPullRequest(number: 8)"),
        "{}",
        asked[0]
    );
    // The body is the words as the Tasks made them, and nothing else.
    let body = format!("body: {}", serde_json::to_string(words).unwrap());
    assert!(
        asked[1].contains("addComment(input: { subjectId: \"I_kw1\""),
        "{}",
        asked[1]
    );
    assert!(asked[1].contains(&body), "{}", asked[1]);
}

/// Each Question on a page is told whether its repository is private,
/// read once a repository, its name in any case; one with no page is not
/// read (#4297).
#[cfg(unix)]
#[tokio::test]
async fn a_questions_page_is_read_private_once_a_repository() {
    let world = World::new(gh_that_posts).await;
    let asked = |item: &str, on: Option<&str>| {
        let payload =
            json!({ "item": item, "turn": "u", "title": "Merge?", "choices": [], "on": on });
        json!({ "kind": "question.asked", "thread": "t1", "payload": payload })
    };
    let agent = Participant::Agent(AgentId::new());
    for (item, on) in [
        ("q1", Some("https://github.com/o/r/pull/1")),
        ("q2", None),
        ("q3", Some("https://github.com/O/R/issues/2")),
        ("q4", Some("https://github.com/o/s/pull/3")),
    ] {
        let said = world.call(agent, "agents.say", asked(item, on)).await;
        said.unwrap();
    }
    let said = world.told(&["page.read"], 3).await;
    let said: Vec<_> = said.into_iter().map(|e| e.payload).collect();
    let read = |item: &str| json!({ "item": item, "private": true });
    assert_eq!(said, [read("q1"), read("q3"), read("q4")]);
    let asked = world.asked();
    assert_eq!(asked.len(), 2, "o/r once, o/s once: {asked:?}");
    assert!(asked.iter().all(|a| a.contains("isPrivate")), "{asked:?}");
}

#[cfg(unix)]
mod posting {
    use super::*;
    use rusqlite::Connection;

    impl World {
        async fn post(&self, item: &str, attempt: Option<&str>) {
            let mut payload = json!({"page":"https://github.com/o/r/issues/8",
                "words":format!("Answer {item}"),"item":item});
            if let Some(id) = attempt {
                payload["attempt"] = json!(id);
            }
            let fact = json!({"kind":"question.posting","thread":"t1","payload":payload});
            self.call(self.person(), "agents.say", fact).await.unwrap();
        }

        fn comments(&self) -> Vec<String> {
            std::fs::read_to_string(self._root.path().join("asked"))
                .unwrap_or_default()
                .lines()
                .filter(|line| line.contains("addComment("))
                .map(str::to_owned)
                .collect()
        }

        async fn sent(&self, n: usize) {
            for _ in 0..200 {
                if self.comments().len() >= n {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            panic!("expected {n} mutations, saw {:?}", self.comments());
        }

        async fn outcomes(&self, count: usize) -> Vec<banda_kernel::Event> {
            let events = self
                .told(&["answer.posted", "answer.unposted"], count)
                .await;
            assert_eq!(events.len(), count);
            events
        }
    }

    fn fail_result(sql: &Connection) {
        sql.execute_batch(
            "CREATE TRIGGER fail_result BEFORE UPDATE ON pulls_posts
            WHEN NEW.sending IS NULL
            BEGIN SELECT RAISE(ABORT,'no space for the result'); END;",
        )
        .unwrap();
    }

    fn sending(sql: &Connection) -> Option<i64> {
        sql.query_row("SELECT sending FROM pulls_posts", [], |row| row.get(0))
            .unwrap()
    }

    #[tokio::test]
    async fn a_failed_result_write_retries_the_write_alone() {
        let world = World::new(gh_that_posts).await;
        let sql = world.store();
        fail_result(&sql);
        world.post("q", Some("first")).await;
        world.sent(1).await;
        // Hold the failure through at least one local retry.
        tokio::time::sleep(Duration::from_millis(1150)).await;
        assert!(sending(&sql).is_some());
        assert_eq!(world.comments().len(), 1);
        sql.execute_batch("DROP TRIGGER fail_result").unwrap();
        let outcomes = world.outcomes(1).await;
        assert_eq!(outcomes[0].kind, "answer.posted");
        assert_eq!(outcomes[0].payload["attempt"], "first");
        assert_eq!(sending(&sql), None);
        assert_eq!(world.comments().len(), 1);
    }

    #[tokio::test]
    async fn no_ack_no_marker_no_send_until_restart() {
        let world = World::new(gh_that_posts).await;
        let sql = world.store();
        sql.execute_batch(
            "CREATE TRIGGER fail_start BEFORE UPDATE ON pulls_posts
            WHEN NEW.sending IS NOT NULL
            BEGIN SELECT RAISE(ABORT,'no space for the marker'); END;",
        )
        .unwrap();
        world.post("queued", Some("new")).await;
        let world = world
            .restart_with(|| {
                assert!(sending(&sql).is_none());
                sql.execute_batch("DROP TRIGGER fail_start").unwrap();
            })
            .await;
        let outcomes = world.outcomes(1).await;
        assert_eq!(outcomes[0].kind, "answer.posted");
        assert_eq!(outcomes[0].payload["attempt"], "new");
        assert_eq!(world.comments().len(), 1);
    }

    /// The interrupted request was acked, the next is still in the queue.
    /// The same log with the slot missing is a pre-upgrade Project.
    async fn stopped(older: bool) {
        let world = World::new(gh_that_posts).await;
        let sql = world.store();
        world.post("done", None).await;
        assert_eq!(world.outcomes(1).await[0].kind, "answer.posted");
        fail_result(&sql);
        world.post("lost", (!older).then_some("one")).await;
        world.sent(2).await;
        world.post("queued", (!older).then_some("two")).await;
        let world = world
            .restart_with(|| {
                assert!(sending(&sql).is_some());
                sql.execute_batch("DROP TRIGGER fail_result").unwrap();
                if older {
                    sql.execute("DELETE FROM pulls_posts", []).unwrap();
                }
            })
            .await;
        // A live request without an attempt can arrive while recovery
        // reads the log. It belongs to the listener alone.
        world.post("live", None).await;
        let outcomes = world.outcomes(4).await;
        let lost = &outcomes[1];
        assert_eq!(lost.kind, "answer.unposted");
        assert_eq!(lost.payload["item"], "lost");
        assert_eq!(lost.payload["uncertain"], true);
        assert_eq!(lost.payload["attempt"], json!((!older).then_some("one")));
        assert_eq!(outcomes[2].kind, "answer.posted");
        assert_eq!(outcomes[2].payload["item"], "queued");
        assert_eq!(outcomes[3].kind, "answer.posted");
        assert_eq!(outcomes[3].payload["item"], "live");
        assert_eq!(sending(&sql), None);
        let world = world.restart().await;
        world.post("barrier", Some("three")).await;
        let outcomes = world.outcomes(5).await;
        assert_eq!(outcomes[4].payload["item"], "barrier");
        let comments = world.comments();
        let expected = ["done", "lost", "queued", "live", "barrier"];
        assert_eq!(comments.len(), expected.len());
        for (request, item) in comments.iter().zip(expected) {
            assert!(request.contains(&format!("Answer {item}")));
        }
    }

    #[tokio::test]
    async fn interruption_is_uncertain_and_the_queue_runs_once() {
        stopped(false).await
    }

    #[tokio::test]
    async fn a_pre_upgrade_project_restores_only_acknowledged_unfinished_posts_as_uncertain() {
        stopped(true).await
    }

    fn gh_by_answer(root: &Path) -> PathBuf {
        // For its `answer.json`.
        gh_that_posts(root);
        let script = format!(
            r#"#!/bin/sh
cd '{}' || exit 1
printf '%s\n---\n' "$*" >> asked
case "$*" in
    *"Answer slow"*) sleep 1; cat answer.json ;;
    *"Answer lost"*) echo 'connection closed' >&2; exit 1 ;;
    *"Answer empty"*) echo '{{"data":null}}' ;;
    *"Answer refused"*) echo '{{"errors":[{{"message":"Comments are locked."}}]}}'; exit 1 ;;
    *"Answer partial"*) echo '{{"data":{{"addComment":{{"commentEdge":null}}}},"errors":[{{"message":"Could not read the comment."}}]}}'; exit 1 ;;
    *"Answer null"*) echo '{{"data":null,"errors":[{{"message":"Rate limit reading the result."}}]}}'; exit 1 ;;
    *) cat answer.json ;;
esac
"#,
            root.display()
        );
        gh_of(root, &script)
    }

    /// Closing a Project cannot let another engine recover a request
    /// that this sender is still making.
    #[tokio::test]
    async fn the_project_stays_open_until_the_reply_is_kept() {
        let world = World::new(gh_by_answer).await;
        world.post("slow", Some("one")).await;
        world.sent(1).await;
        let world = world.restart().await;
        assert_eq!(world.outcomes(1).await[0].kind, "answer.posted");
        assert_eq!(world.comments().len(), 1);
    }

    #[tokio::test]
    async fn only_losing_the_mutations_reply_is_uncertain() {
        let world = World::new(gh_by_answer).await;
        for item in ["lost", "empty", "refused", "partial", "null"] {
            world.post(item, Some(item)).await;
        }
        let outcomes = world.outcomes(5).await;
        for (outcome, uncertain) in outcomes.iter().zip([true, true, false, true, true]) {
            assert_eq!(outcome.kind, "answer.unposted");
            assert_eq!(outcome.payload["uncertain"], uncertain);
            assert_eq!(outcome.payload["attempt"], outcome.payload["item"]);
        }
        assert_eq!(outcomes[2].payload["why"], "Comments are locked.");
        // Lose the *lookup* reply: no mutation was even attempted.
        std::fs::write(world._root.path().join("answer.json"), "not JSON").unwrap();
        world.post("lookup", Some("lookup")).await;
        let outcomes = world.outcomes(6).await;
        assert_eq!(outcomes[5].payload["uncertain"], false);
        assert_eq!(world.comments().len(), 5);
    }
}
