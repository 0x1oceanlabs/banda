//! The problems module through the kernel, as the window and the CLI use
//! it: in this machine's scope, one Problem a fingerprint, a new one said
//! in an event, and the engine's panics taken in from their file.

use banda_kernel::{CommandId, EventFilter, Kernel, Participant, PersonId};
use banda_problems::Problems;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

async fn open(root: &Path, owner: PersonId) -> Arc<Kernel> {
    Kernel::builder(root.join("projects"), root.join("data"), owner)
        .machine(root.join("state/machine"))
        .module(Problems::new(
            root.join("state/problems"),
            root.join("state/logs"),
        ))
        .open()
        .await
        .unwrap()
}

async fn record(kernel: &Kernel, owner: PersonId, message: &str, line: u32) -> Value {
    let record = json!({
        "source": "page",
        "kind": "TypeError",
        "message": message,
        "frames": [{ "file": "browser/BrowserPane.tsx", "function": "title", "line": line }],
    });
    let person = Participant::Person(owner);
    let command = Some(CommandId::new());
    let call = kernel.call(person, "problems.record", None, command, record);
    call.await.unwrap()
}

async fn list(kernel: &Kernel, owner: PersonId) -> Value {
    let person = Participant::Person(owner);
    let call = kernel.call(person, "problems.list", None, None, json!({}));
    call.await.unwrap()
}

async fn recorded_events(kernel: &Kernel, owner: PersonId) -> usize {
    let machine = kernel.machine().unwrap();
    let log = kernel
        .follow(Participant::Person(owner), machine)
        .await
        .unwrap();
    let events = log.events_after(0, Default::default(), 100).await.unwrap();
    events.iter().filter(|e| e.kind == "recorded").count()
}

#[tokio::test]
async fn one_fault_is_one_problem_however_often_it_breaks() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner).await;

    let first = record(&kernel, owner, "reading 'undefined'", 83).await;
    assert_eq!(first["new"], true);
    // The same fault, a line further on in a later build.
    let again = record(&kernel, owner, "reading 'tabs'", 84).await;
    assert_eq!(again["new"], false);
    assert_eq!(again["fingerprint"], first["fingerprint"]);

    let listed = list(&kernel, owner).await;
    let problems = listed["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0]["times"], 2);
    // How it broke the last time.
    assert_eq!(problems[0]["message"], "reading 'tabs'");
    assert_eq!(problems[0]["frames"][0]["line"], 84);
    // Only the new one was said.
    assert_eq!(recorded_events(&kernel, owner).await, 1);
}

#[tokio::test]
async fn the_engine_s_panics_come_in_when_it_opens_again() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let folder = root.path().join("state/problems");
    std::fs::create_dir_all(&folder).unwrap();
    // As the panic hook leaves one, from the run before.
    let panic = json!({ "source": "engine", "kind": "panic", "message": "boom", "frames": [] });
    std::fs::write(folder.join("panics.jsonl"), format!("{panic}\n")).unwrap();

    let kernel = open(root.path(), owner).await;
    let problems = list(&kernel, owner).await["problems"].clone();
    assert_eq!(problems.as_array().unwrap().len(), 1);
    assert_eq!(problems[0]["source"], "engine");
    assert_eq!(problems[0]["message"], "boom");
    assert!(!folder.join("panics.jsonl").exists());
}

#[tokio::test]
async fn a_problem_is_named_by_its_fingerprint_s_start_with_the_logs_last_lines() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let logs = root.path().join("state/logs");
    std::fs::create_dir_all(&logs).unwrap();
    // Each line Banda's own, with one of another program's after it.
    let said = |n| format!("2026-12-27T11:41:09.524163Z  INFO banda::serve: line n={n}");
    let lines: Vec<String> = (1..=150)
        .map(|n| format!("{}\nmade-up words {n}", said(n)))
        .collect();
    std::fs::write(logs.join("engine.log"), lines.join("\n")).unwrap();
    std::fs::write(logs.join("window.log"), "made-up words of a page\n").unwrap();
    let kernel = open(root.path(), owner).await;
    let fingerprint = record(&kernel, owner, "reading 'undefined'", 83).await["fingerprint"]
        .as_str()
        .unwrap()
        .to_owned();

    let ask = |start: &str| {
        let person = Participant::Person(owner);
        let params = json!({ "fingerprint": start });
        kernel.call(person, "problems.problem", None, None, params)
    };
    let report = ask(&fingerprint[..4]).await.unwrap();
    assert_eq!(report["problem"]["fingerprint"], fingerprint.as_str());
    assert!(
        report["system"]
            .as_str()
            .unwrap()
            .contains(std::env::consts::OS)
    );
    // The engine's log alone, and only its last lines.
    let logs = report["logs"].as_array().unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0]["name"], "engine.log");
    let tail = logs[0]["lines"].as_array().unwrap();
    assert_eq!(tail.len(), 100);
    let kept = |n| said(n).replace("  INFO", " INFO");
    assert_eq!(tail[0], kept(51).as_str());
    assert_eq!(tail[99], kept(150).as_str());
    // Its lines hold nothing Banda did not write, and its text, which is
    // copied and drafted into issues, none of them.
    let text = report["text"].as_str().unwrap();
    assert!(!text.contains("banda::serve"), "{text}");
    assert!(!report.to_string().contains("made-up"), "{report}");

    // A machine's own call, which acts for no Person, is told nothing.
    let machine = Participant::Machine(banda_kernel::DeviceId::new());
    let params = json!({ "fingerprint": fingerprint });
    let asked = kernel.call(machine, "problems.problem", None, None, params);
    assert_eq!(asked.await.unwrap_err().code, banda_kernel::Code::Forbidden);

    // One not kept here may be another machine's: the refusal says where
    // it is read (#2421).
    let refused = ask("no-such").await.unwrap_err();
    assert!(refused.message.contains("another machine's is read there"));
}

/// Other programs fill the log's end: Banda's own lines are found behind
/// them, and a log with none of them is not given at all.
#[tokio::test]
async fn banda_s_own_lines_are_found_behind_another_program_s() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let log = root.path().join("state/logs/engine.log");
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    let kernel = open(root.path(), owner).await;
    let kept = record(&kernel, owner, "reading 'undefined'", 83).await;
    let logs = async || {
        let person = Participant::Person(owner);
        let params = json!({ "fingerprint": kept["fingerprint"] });
        let report = kernel.call(person, "problems.problem", None, None, params);
        report.await.unwrap()["logs"].clone()
    };
    let others = "made-up words of another program\n".repeat(10_000);
    std::fs::write(&log, &others).unwrap();
    assert_eq!(logs().await, json!([]));
    let own = "2026-12-27T11:41:09.524163Z INFO banda::serve: line n=1";
    std::fs::write(&log, format!("{own}\n{others}")).unwrap();
    assert_eq!(
        logs().await,
        json!([{ "name": "engine.log", "lines": [own] }])
    );
}

// Its `gh` is a `sh` script.
#[cfg(unix)]
#[tokio::test]
async fn only_the_person_sends_an_issue_about_a_problem_that_is_kept() {
    use banda_kernel::{AgentId, Code};
    use std::os::unix::fs::PermissionsExt as _;
    let root = tempfile::tempdir().unwrap();
    // A `gh` that keeps what it was given, and says where it filed it.
    let gh = root.path().join("gh");
    std::fs::write(
        &gh,
        "#!/bin/sh\nhere=$(dirname \"$0\")\necho \"$@\" > \"$here/args\"\ncat > \"$here/body\"\n\
         echo https://github.com/0x1oceanlabs/banda/issues/412\n",
    )
    .unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let owner = PersonId::new();
    let kernel = Kernel::builder(
        root.path().join("projects"),
        root.path().join("data"),
        owner,
    )
    .machine(root.path().join("state/machine"))
    .module(
        Problems::new(
            root.path().join("state/problems"),
            root.path().join("state/logs"),
        )
        .gh(gh),
    )
    .open()
    .await
    .unwrap();
    let fingerprint = record(&kernel, owner, "broke", 1).await["fingerprint"].clone();
    let send = |who, fingerprint: &Value| {
        let issue =
            json!({ "fingerprint": fingerprint, "title": "Tabs break", "body": "## What broke" });
        kernel.call(
            who,
            "problems.send_issue",
            None,
            Some(CommandId::new()),
            issue,
        )
    };

    let agent = Participant::Agent(AgentId::new());
    assert_eq!(
        send(agent, &fingerprint).await.unwrap_err().code,
        Code::Forbidden
    );
    let person = Participant::Person(owner);
    let none = send(person, &json!("0000")).await.unwrap_err();
    assert_eq!(none.code, Code::NotFound);

    let sent = send(person, &fingerprint).await.unwrap();
    assert_eq!(
        sent,
        json!({ "url": "https://github.com/0x1oceanlabs/banda/issues/412", "filed": true })
    );
    let given = std::fs::read_to_string(root.path().join("args")).unwrap();
    assert_eq!(
        given.trim(),
        "issue create --title Tabs break --repo 0x1oceanlabs/banda --body-file -"
    );
    let body = std::fs::read_to_string(root.path().join("body")).unwrap();
    assert_eq!(body, "## What broke");

    // About no Problem, with no fingerprint, it goes the same way; never
    // an Agent's.
    assert_eq!(
        send(agent, &json!("")).await.unwrap_err().code,
        Code::Forbidden
    );
    std::fs::remove_file(root.path().join("body")).unwrap();
    let sent = send(person, &json!("")).await.unwrap();
    assert_eq!(sent["filed"], true);
    let body = std::fs::read_to_string(root.path().join("body")).unwrap();
    assert_eq!(body, "## What broke");
}

#[tokio::test]
async fn a_problem_that_breaks_again_on_another_day_says_so_once() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner).await;
    record(&kernel, owner, "reading 'tabs'", 83).await;
    // The same day: it only counts.
    record(&kernel, owner, "reading 'tabs'", 83).await;
    // As if it last broke yesterday.
    let db = rusqlite::Connection::open(root.path().join("state/machine/project.sqlite3")).unwrap();
    let day = 24 * 60 * 60 * 1000;
    db.execute("UPDATE problems_kept SET last = last - ?1", [day])
        .unwrap();
    record(&kernel, owner, "reading 'tabs'", 83).await;
    record(&kernel, owner, "reading 'tabs'", 83).await;

    let machine = kernel.machine().unwrap();
    let log = kernel
        .follow(Participant::Person(owner), machine)
        .await
        .unwrap();
    let problems = EventFilter {
        module: Some("problems".into()),
        ..Default::default()
    };
    let events = log.events_after(0, problems, 100).await.unwrap();
    let kinds: Vec<&str> = events.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, ["recorded", "again"]);
    assert_eq!(events[1].payload["times"], 3);
}

/// With no GitHub to file it, an issue goes to Banda's team as a fact the
/// `sharing` module hears (its own tests send it); a Banda that never
/// sends answers GitHub's page instead (ADR 0172).
#[cfg(unix)]
#[tokio::test]
async fn with_no_github_an_issue_is_handed_unless_this_banda_never_sends() {
    use std::os::unix::fs::PermissionsExt as _;
    for hands in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let gh = root.path().join("gh");
        std::fs::write(&gh, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let owner = PersonId::new();
        let problems = Problems::new(
            root.path().join("state/problems"),
            root.path().join("state/logs"),
        )
        .gh(gh)
        .hands(hands);
        let kernel = Kernel::builder(
            root.path().join("projects"),
            root.path().join("data"),
            owner,
        )
        .machine(root.path().join("state/machine"))
        .module(problems)
        .open()
        .await
        .unwrap();
        let issue = json!({ "title": "Add a machine", "body": "## What I asked for" });
        let person = Participant::Person(owner);
        let sent = kernel
            .call(
                person,
                "problems.send_issue",
                None,
                Some(CommandId::new()),
                issue,
            )
            .await
            .unwrap();
        assert_eq!(sent["filed"], false);
        assert_eq!(sent["handed"].as_bool().unwrap_or(false), hands);
        assert!(
            sent["url"]
                .as_str()
                .unwrap()
                .contains("/issues/new?template=idea.yml"),
            "{sent}"
        );
    }
}
