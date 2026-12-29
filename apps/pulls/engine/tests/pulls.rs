//! The pulls module through the kernel, with a `gh` of the test's own that
//! answers as GitHub would: links made by the Person, by an Agent's tool
//! and by its own `gh pr create`, read and judged, and let go of.

#[cfg(unix)]
use banda_kernel::{AgentId, EventFilter};
use banda_kernel::{
    Call, CommandId, Kernel, Kind, Module, Participant, PersonId, ProjectId, Refusal, Right, Scope,
};
use banda_pulls::{HeardPulls, Pulls};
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
    /// Its pull requests as a Person's inbox hears them.
    heard: HeardPulls,
}

/// The engine on the data under `root`, with pulls reading through `gh`.
async fn engine(root: &Path, owner: PersonId, gh: PathBuf, heard: &HeardPulls) -> Arc<Kernel> {
    open(root, owner, gh, heard).await.unwrap()
}

async fn open(
    root: &Path,
    owner: PersonId,
    gh: PathBuf,
    heard: &HeardPulls,
) -> Result<Arc<Kernel>, banda_kernel::Error> {
    Kernel::builder(root.join("projects"), root.join(".data"), owner)
        .machine(root.join(".data/machine"))
        .module(Pulls::new().gh(gh).heard_by(heard))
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

/// A `gh` that prints `answer` and counts its runs in `runs` beside it.
#[cfg(unix)]
fn gh(root: &Path, answer: &Value) -> PathBuf {
    std::fs::write(root.join("answer.json"), answer.to_string()).unwrap();
    let script = format!(
        "#!/bin/sh\necho run >> '{runs}'\ncat '{answer}'\n",
        runs = root.join("runs").display(),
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
        let heard = HeardPulls::default();
        let kernel = engine(root.path(), owner, gh.clone(), &heard).await;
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
            heard,
            _root: root,
        }
    }

    /// The engine stopped, and started again on the same data, its
    /// Project open again: nothing pulls held of it kept it open.
    #[cfg(unix)]
    async fn restart(self) -> World {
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
        // A test beside this one that starts a program as a lock is let go,
        // or probed, gives the child a copy of it until its program runs
        // (#4614): the engine opens its Project again once the child has.
        let mut refused = None;
        for _ in 0..500 {
            let heard = HeardPulls::default();
            match open(self._root.path(), self.owner, self.gh.clone(), &heard).await {
                Ok(kernel) => match kernel.project(self.project).await {
                    Ok(_) => {
                        return World {
                            kernel,
                            heard,
                            ..self
                        };
                    }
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
                "checks.ended",
                "checks.passed",
                "queue.left",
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

/// How pulls last said that the pull requests stand, and how often.
#[cfg(unix)]
async fn stands(world: &World) -> Vec<String> {
    let project = world.kernel.project(world.project).await.unwrap();
    let filter = EventFilter {
        module: Some("pulls".into()),
        subject: None,
        kinds: Some(vec!["pull.stands".into()]),
    };
    let events = project.events_after(0, filter, usize::MAX).await.unwrap();
    let says = |e: &banda_kernel::Event| e.payload["stands"].as_str().unwrap().to_owned();
    events.iter().map(says).collect()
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

    // A wait from before Banda said how a pull request stands has it said
    // with the next read, though nothing changed (#5776).
    let never = "UPDATE pulls_read SET stood = NULL";
    world.store().execute(never, []).unwrap();
    read_again(&world, on("aaaaaaa1", "OPEN")).await;

    // Red at once, by design, while the others run on for a while (#5775).
    let mut runs = on("bbbbbbb2", "OPEN");
    let commit = &mut runs["data"]["r0"]["p0"]["commits"]["nodes"][0]["commit"];
    commit["statusCheckRollup"]["contexts"]["nodes"][1]["status"] = json!("IN_PROGRESS");
    read_again(&world, runs.clone()).await;
    read_again(&world, runs).await;
    // None runs, but its workflow has a job to come: they have not ended.
    let mut between = on("bbbbbbb2", "OPEN");
    let commit = &mut between["data"]["r0"]["p0"]["commits"]["nodes"][0]["commit"];
    let suite = &mut commit["statusCheckRollup"]["contexts"]["nodes"][1]["checkSuite"];
    suite["status"] = json!("IN_PROGRESS");
    read_again(&world, between).await;
    read_again(&world, on("bbbbbbb2", "OPEN")).await;
    read_again(&world, on("bbbbbbb2", "OPEN")).await;
    // It fell out of the merge queue, as the queue's own commit failed; and
    // as it merges GitHub says that it left once more.
    let out = |reason: &str, state: &str| {
        let mut answer = on("bbbbbbb2", state);
        let pull = &mut answer["data"]["r0"]["p0"];
        let commit = pull["commits"]["nodes"][0]["commit"].clone();
        pull["left"] = json!({"nodes": [{"createdAt": "2100-01-01T00:00:00Z",
            "reason": reason, "actor": {"login": "github-merge-queue"},
            "beforeCommit": {"oid": "ccccccc3",
                             "statusCheckRollup": commit["statusCheckRollup"]}}]});
        answer
    };
    read_again(&world, out("failed_checks", "OPEN")).await;
    read_again(&world, out("failed_checks", "OPEN")).await;
    read_again(&world, out("merged", "MERGED")).await;
    assert_eq!(
        news(&world, pull).await,
        [
            ("watch.asked".to_owned(), "t2 true".to_owned()),
            (
                "checks.failed".to_owned(),
                "Update on #7: 1 check failed on bbbbbbb: CI/e2e.".to_owned()
            ),
            (
                "checks.ended".to_owned(),
                "Update on #7: every check has ended on bbbbbbb; still red: CI/e2e.".to_owned()
            ),
            (
                "queue.left".to_owned(),
                "Update on #7: it left the merge queue and will not merge by itself now: \
                 checks failed there on ccccccc: CI/e2e."
                    .to_owned()
            ),
            ("pull.merged".to_owned(), "Update on #7: merged.".to_owned()),
            // Merged, it is waited on no more: after its news.
            ("watch.ended".to_owned(), "t2 false".to_owned()),
        ]
    );
    // How it stands is said as that changes, the first time as its Task
    // waits on it or as it is read.
    let ended = "checks ended, 1 red (CI/e2e)";
    let out = format!("out of the merge queue: checks failed there; {ended}");
    let running = "checks running, 1 red (CI/e2e)";
    assert_eq!(stands(&world).await, [ended, ended, running, ended, &out]);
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

/// The facts of a turn in `thread` whose shell call `item` made the pull
/// request `number`: its start, then the call's start, words and end.
#[cfg(unix)]
fn made(thread: &str, item: &str, number: u32) -> [Value; 4] {
    let say = |kind: &str, payload| json!({ "kind": kind, "thread": thread, "payload": payload });
    let text = format!("https://github.com/o/r/pull/{number}\n");
    [
        say("turn.started", json!({ "turn": "u1" })),
        say(
            "tool.started",
            json!({ "item": item, "turn": "u1", "title": "gh pr create --fill",
                    "tool": "execute", "status": "running", "content": [] }),
        ),
        say(
            "tool.output",
            json!({ "item": item, "text": text, "cut": false }),
        ),
        say(
            "tool.changed",
            json!({ "item": item, "status": "done", "exit": { "code": 0 } }),
        ),
    ]
}

/// GitHub reads a repository's name in any case, so a pull request is one
/// link however it is named: it keeps the spelling it was first linked by,
/// which the Tasks' waits are by (#3819).
#[cfg(unix)]
#[tokio::test]
async fn a_pull_request_named_in_two_cases_is_one_link() {
    let world = World::new(|root| gh(root, &answer(7))).await;
    let person = world.person();
    let (first, other) = (
        "https://github.com/O/R/pull/7",
        "https://github.com/o/r/pull/7",
    );
    let linked = async || {
        let listed = world.list().await;
        let pulls = listed["pulls"].as_array().unwrap().clone();
        let of = |pull: &Value| (pull["url"].clone(), pull["owner"].clone());
        pulls.iter().map(of).collect::<Vec<_>>()
    };
    let link = |pull: &str, thread: &str| json!({ "pull": pull, "thread": thread });
    world
        .call(person, "pulls.link", link(first, "t1"))
        .await
        .unwrap();
    // The Person names it in the other case, and an Agent's own
    // `gh pr create` prints it so.
    let again = world.call(person, "pulls.link", link(other, "t1")).await;
    assert_eq!(again.unwrap()["repo"], "O/R");
    let agent = Participant::Agent(AgentId::new());
    for fact in made("t2", "i1", 7) {
        world.call(agent, "agents.say", fact).await.unwrap();
    }
    asked_to_wait(&world, first).await;
    assert_eq!(linked().await, [(json!(first), json!("t2"))]);
    assert_eq!(news(&world, other).await, []);

    // Its switch and its Tasks answer to either name.
    let tell = json!({ "pull": other, "on": false });
    world.call(person, "pulls.tell", tell).await.unwrap();
    for thread in ["t1", "t2"] {
        let unlink = world.call(person, "pulls.unlink", link(other, thread));
        unlink.await.unwrap();
    }
    assert_eq!(linked().await, []);
}

/// What the store would not take is written once it does, with no restart:
/// whose Task an Agent works in, and the link of what it made (#4906).
#[cfg(unix)]
#[tokio::test]
async fn what_the_store_refused_of_a_made_pull_request_is_written_once_it_can() {
    let world = World::new(|root| gh(root, &answer(7))).await;
    let agent = Participant::Agent(AgentId::new());
    for table in ["pulls_agents", "pulls_links"] {
        world.store().execute_batch(&refuses(table)).unwrap();
    }
    for fact in made("t2", "i1", 7) {
        world.call(agent, "agents.say", fact).await.unwrap();
    }
    let kept = |table: &str| -> i64 {
        let count = format!("SELECT count(*) FROM {table}");
        (world.store().query_row(&count, [], |row| row.get(0))).unwrap()
    };
    for table in ["pulls_agents", "pulls_links"] {
        // It tries again each second at first: long enough for one more.
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert_eq!(kept(table), 0);
        let takes = format!("DROP TRIGGER refuses_{table}");
        world.store().execute_batch(&takes).unwrap();
        eventually("the write", async || kept(table) == 1).await;
    }
    asked_to_wait(&world, "https://github.com/o/r/pull/7").await;
    let mine = world.call(agent, "pulls.list_task", json!({})).await;
    assert_eq!(mine.unwrap()[0]["number"], 7);
}

/// Two calls at once, whose links the store would not take as the engine
/// stopped, are each linked once it starts again, and once (#4906).
#[cfg(unix)]
#[tokio::test]
async fn links_the_store_refused_before_a_restart_are_each_made_once_after_it() {
    let world = World::new(|root| gh(root, &answer(7))).await;
    let [one, two] = [(); 2].map(|()| Participant::Agent(AgentId::new()));
    world
        .store()
        .execute_batch(&refuses("pulls_links"))
        .unwrap();
    for (first, second) in made("t2", "i1", 7).into_iter().zip(made("t3", "i2", 8)) {
        world.call(one, "agents.say", first).await.unwrap();
        world.call(two, "agents.say", second).await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let world = world.restart().await;
    let linked = || -> Vec<(String, u32)> {
        let store = world.store();
        let mut links = store
            .prepare("SELECT thread, number FROM pulls_links ORDER BY number")
            .unwrap();
        let rows = links.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
        rows.unwrap().map(Result::unwrap).collect()
    };
    assert!(linked().is_empty());
    let takes = "DROP TRIGGER refuses_pulls_links";
    world.store().execute_batch(takes).unwrap();
    let both = [("t2".to_owned(), 7), ("t3".to_owned(), 8)];
    eventually("both links", async || linked() == both).await;
    for number in [7, 8] {
        let url = format!("https://github.com/o/r/pull/{number}");
        asked_to_wait(&world, &url).await;
    }
}

/// A trigger that lets nothing into `table`, as a disk with no room.
#[cfg(unix)]
fn refuses(table: &str) -> String {
    format!(
        "CREATE TRIGGER refuses_{table} BEFORE INSERT ON {table}
         BEGIN SELECT RAISE(ABORT, 'no room'); END;"
    )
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

/// A Person's inbox hears a Project's pull requests in the engine's own
/// process as `pulls.watch` says them, a link made meanwhile too; none
/// before the part is built, or of a Project that is not open, and its
/// stream ends with its Project.
#[tokio::test]
async fn an_inbox_hears_a_projects_pull_requests_as_its_watch_says_them() {
    let unbuilt = HeardPulls::default();
    assert!(unbuilt.hear(ProjectId::new()).is_none(), "not built yet");
    let world = World::new(|root| root.join("no-gh-here")).await;
    assert!(world.heard.hear(ProjectId::new()).is_none(), "no such one");
    let mut inbox = world.heard.hear(world.project).expect("it is open");
    let soon = Duration::from_secs(5);
    let first = tokio::time::timeout(soon, inbox.recv()).await.unwrap();
    assert_eq!(first.unwrap()["pulls"], json!([]));
    let link = json!({ "pull": "https://github.com/o/r/pull/9", "thread": "t1" });
    let linked = world.call(world.person(), "pulls.link", link).await;
    linked.unwrap();
    let says_it = async {
        loop {
            let said = inbox.recv().await.unwrap();
            if said["pulls"][0]["number"] == 9 {
                break said;
            }
        }
    };
    let said = tokio::time::timeout(soon, says_it).await.unwrap();
    let (by, project) = (world.person(), Some(world.project));
    let watch = world.kernel.stream(by, "pulls.watch", project, json!({}));
    let mut watch = watch.await.unwrap();
    let watched = tokio::time::timeout(soon, watch.recv()).await.unwrap();
    assert_eq!(watched.unwrap()["pulls"], said["pulls"]);

    let (command, remove) = (CommandId::new(), json!({ "project": world.project }));
    let removed = (world.kernel).call(by, "projects.remove", None, Some(command), remove);
    removed.await.unwrap();
    let ends = async { while inbox.recv().await.is_some() {} };
    tokio::time::timeout(soon, ends).await.unwrap();
    assert!(world.heard.hear(world.project).is_none(), "it is gone");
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

    read_again(&world, answer(7)).await;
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
