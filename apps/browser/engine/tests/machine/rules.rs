//! Site permission questions, browser setup prompts, redirects and question retraction.

use super::*;

/// A site with no rule asks the Person in the Agent's Task, once, and the
/// call is refused at once; their answer holds before the Agent hears of
/// it (ADR 0132, decision 5).
#[tokio::test]
async fn a_site_with_no_rule_asks_the_person_in_the_task_and_their_answer_holds() {
    let machine = with_tasks().await;
    let tab = machine
        .open_allowed("https://gist.github.com/b", "github.com")
        .await;
    let (one, other) = (AgentId::new(), AgentId::new());
    let (thread, others) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    let asked = "Tab 100001 is on github.com, which you may not use yet: Banda asked your Person \
                 in your Task. End your turn, and their message says what they chose.";
    for _ in 0..2 {
        let read = machine.reads(one, thread, tab).await;
        refused(read, Code::Forbidden, asked);
    }
    let asks = machine.facts("browser.asked").await;
    assert_eq!(asks.len(), 1, "it asks once while its Question waits");
    let ask = &asks[0];
    assert_eq!(ask.subject, Some(thread.to_string()));
    assert_eq!(ask.author, Participant::Agent(one));
    let id = ask.payload["ask"].clone();
    let choice = |id: &str, name: &str, allows: bool| json!({ "id": id, "name": name, "allows": allows, "always": false });
    assert_eq!(
        ask.payload,
        json!({
            "thread": thread,
            "ask": id,
            "site": "github.com",
            "title": "Let this Task use github.com in its browser on this machine?",
            "note": "Once is for this Task, until Banda restarts. Always and Deny are for every Agent on this machine.",
            "choices": [choice("once", "Once", true), choice("always", "Always", true), choice("deny", "Deny", false)],
        })
    );
    // Another Agent's Thread asks for itself.
    refused(
        machine.reads(other, others, tab).await,
        Code::Forbidden,
        asked,
    );
    let asks = machine.facts("browser.asked").await;
    assert_eq!(asks.len(), 2);
    let others_id = asks[1].payload["ask"].clone();

    // An answer to a Question that is not the browser's is none of its.
    let not_its = json!(uuid::Uuid::now_v7());
    (machine.says("question.answered", thread, &not_its, Some("once"))).await;
    // Once: for that Agent, from before it hears so.
    (machine.says("question.answered", thread, &id, Some("once"))).await;
    let heard = machine.heard_answers(1).await;
    assert_eq!(heard.subject, Some(thread.to_string()));
    assert_eq!(heard.author, Participant::Person(machine.owner));
    assert_eq!(
        heard.payload,
        json!({ "thread": thread, "ask": id, "says": "github.com: allowed once. Carry on." })
    );
    machine.reads(one, thread, tab).await.unwrap();
    refused(
        machine.reads(other, others, tab).await,
        Code::Forbidden,
        asked,
    );
    assert_eq!(machine.facts("browser.asked").await.len(), 2);
    assert!(!machine.root.path().join("config/browser.toml").exists());

    // Deny: for every Agent, in browser.toml.
    (machine.says("question.answered", others, &others_id, Some("deny"))).await;
    let heard = machine.heard_answers(2).await;
    assert_eq!(
        heard.payload["says"],
        "github.com: denied. Carry on without it."
    );
    let file = machine.root.path().join("config/browser.toml");
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "agents.sites.\"github.com\" = \"deny\"\n"
    );
    let denied = "The Person lets no Agent use github.com. Do not use it: carry on without it, \
                  or tell them why you need it.";
    for (by, thread) in [(one, thread), (other, others), (AgentId::new(), thread)] {
        refused(
            machine.reads(by, thread, tab).await,
            Code::Forbidden,
            denied,
        );
    }

    // A Question that closed is asked again; Always is for every Agent.
    // The Person takes the tab there, who is asked nothing.
    let to = json!({ "tab": tab, "to": "https://www.example.org/" });
    let person = Participant::Person(machine.owner);
    let gone = (machine.kernel).call(person, "browser.navigate", Some(machine.project), None, to);
    gone.await.unwrap();
    let asked = asked.replace("github.com", "example.org");
    refused(
        machine.reads(one, thread, tab).await,
        Code::Forbidden,
        &asked,
    );
    let closed = machine.facts("browser.asked").await[2].payload["ask"].clone();
    machine.says("question.closed", thread, &closed, None).await;
    // The listener takes one fact at a time: the next answer it hears
    // comes after the close.
    (machine.says("question.answered", thread, &not_its, Some("once"))).await;
    for _ in 0..500 {
        refused(
            machine.reads(one, thread, tab).await,
            Code::Forbidden,
            &asked,
        );
        if machine.facts("browser.asked").await.len() == 4 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let asks = machine.facts("browser.asked").await;
    assert_eq!(asks.len(), 4, "asked again once the first closed");
    let again = asks[3].payload["ask"].clone();
    (machine.says("question.answered", thread, &again, Some("always"))).await;
    let heard = machine.heard_answers(3).await;
    assert_eq!(
        heard.payload["says"],
        "example.org: always allowed. Carry on."
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "agents.sites.\"example.org\" = \"allow\"\nagents.sites.\"github.com\" = \"deny\"\n"
    );
    // A pass that names no Thread uses it too.
    let read = json!({ "tab": tab });
    machine.call("browser.snapshot", read).await.unwrap();
}

/// An action names the host whose site was checked, which the driver does
/// it at alone; one refused as the page went on, and a wait that failed
/// where it went, say of a denied site that it is one, and nothing of its
/// page (#5737).
#[tokio::test]
async fn a_call_refused_as_its_page_went_on_is_checked_where_it_went() {
    let machine = Machine::new().await;
    machine.settings("[agents.sites]\n\"fine.com\" = \"allow\"\n\"evil.com\" = \"deny\"\n");
    let denied = "The Person lets no Agent use evil.com. Do not use it: carry on without it, or \
                  tell them why you need it.";
    let went = "The page went to another address.";
    let not_shown = "It did not show \"Never\".";
    for (then, code, left, waited) in [
        ("https://evil.com/a", Code::Forbidden, denied, denied),
        ("https://www.fine.com/b", Code::Conflict, went, not_shown),
    ] {
        let from = format!("https://fine.com/?then={then}");
        let tab = machine.open(&from).await;
        let press = json!({ "tab": tab, "action": "press", "key": "Left" });
        refused(machine.call("browser.act", press).await, code.clone(), left);
        let sent = machine
            .heard()
            .into_iter()
            .rfind(|line| line["method"] == "act");
        assert_eq!(sent.unwrap()["params"]["checked"], "fine.com");

        let tab = machine.open(&from).await;
        let wait = json!({ "tab": tab, "text": "Never" });
        refused(machine.call("browser.wait_for", wait).await, code, waited);
    }
}

/// The Person's act is said in the first answer an Agent may hear: not
/// lost with one refused, as its call ended on a site they denied (#5737).
#[tokio::test]
async fn an_answer_refused_on_a_denied_site_does_not_take_the_person_s_touch_with_it() {
    let machine = Machine::new().await;
    machine.settings("[agents.sites]\n\"fine.com\" = \"allow\"\n\"evil.com\" = \"deny\"\n");
    let tab = machine
        .open("https://fine.com/?then=https://evil.com/a")
        .await;
    let by = AgentId::new();
    let click = |on: &str| json!({ "tab": tab, "action": "click", "ref": on });
    let clicked = machine.by(by, "browser.act", click("e2")).await;
    assert_eq!(clicked.unwrap(), "Clicked e2.");
    let wheel = json!([{ "kind": "wheel", "x": 1, "y": 2, "dx": 0, "dy": 120, "mods": 0 }]);
    let mut watch = machine.watch(tab).await.unwrap();
    told(&mut watch).await.unwrap();
    let acts = json!({ "tab": tab, "watch": machine.watch_id(), "inputs": wheel });
    machine.person("browser.input", acts).await.unwrap();

    let denied = "It was done. The Person lets no Agent use evil.com. Do not use it: carry on \
                  without it, or tell them why you need it.";
    let gone = machine.by(by, "browser.act", click("then")).await;
    refused(gone, Code::Forbidden, denied);
    let back = json!({ "tab": tab, "to": "https://fine.com/" });
    let back = machine.by(by, "browser.navigate", back).await.unwrap();
    let back = back.as_str().unwrap();
    assert!(
        back.contains("The Person also acted on this page"),
        "{back}"
    );
    let clicked = machine.by(by, "browser.act", click("e2")).await;
    assert_eq!(clicked.unwrap(), "Clicked e2.");
}

/// A Question the Person answered as the engine stopped, before it said
/// `browser.heard`, is no Question to take back as it starts again: the
/// answer reaches the Agent, and holds (#1949).
#[tokio::test]
async fn an_answer_given_as_the_engine_stopped_is_heard_and_not_taken_back() {
    let machine = with_tasks().await;
    let tab = machine
        .open_allowed("https://github.com/a", "github.com")
        .await;
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    assert!(machine.reads(by, thread, tab).await.is_err());
    let id = machine.facts("browser.asked").await[0].payload["ask"].clone();
    (machine.says("question.answered", thread, &id, Some("always"))).await;

    let machine = started_again(machine).await;
    let heard = machine.heard_answers(1).await;
    assert_eq!(
        heard.payload["says"],
        "github.com: always allowed. Carry on."
    );
    // Always is the machine's rule now.
    let tab = machine.open("https://github.com/a").await;
    machine.reads(by, thread, tab).await.unwrap();
    assert!(machine.facts("browser.unasked").await.is_empty());
    assert_eq!(machine.facts("browser.asked").await.len(), 1);
}

/// A Question still asked as the engine starts again is taken back: what
/// it was asked on ended with the run before. One the Person closed is
/// let be. The Agent's next call asks once more, and that answer holds
/// (#1949).
#[tokio::test]
async fn a_question_asked_before_the_engine_started_again_is_taken_back() {
    let machine = with_tasks().await;
    let tab = machine
        .open_allowed("https://github.com/a", "github.com")
        .await;
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    assert!(machine.reads(by, thread, tab).await.is_err());
    let id = machine.facts("browser.asked").await[0].payload["ask"].clone();
    let (other, closed) = (AgentId::new(), uuid::Uuid::now_v7());
    assert!(machine.reads(other, closed, tab).await.is_err());
    let shut = machine.facts("browser.asked").await[1].payload["ask"].clone();
    (machine.says("question.closed", closed, &shut, None)).await;

    let machine = started_again(machine).await;
    let tab = machine
        .open_allowed("https://github.com/a", "github.com")
        .await;
    let unasked = machine.unasked(1).await;
    let [one] = &unasked[..] else {
        panic!("{unasked:?}")
    };
    assert_eq!(
        (&one.payload["thread"], &one.payload["ask"]),
        (&json!(thread), &id)
    );
    assert!(machine.reads(by, thread, tab).await.is_err());
    let asked = machine.facts("browser.asked").await;
    assert_eq!(asked.len(), 3);
    let again = asked[2].payload["ask"].clone();
    (machine.says("question.answered", thread, &again, Some("once"))).await;
    let heard = machine.heard_answers(1).await;
    assert_eq!(heard.payload["says"], "github.com: allowed once. Carry on.");
    machine.reads(by, thread, tab).await.unwrap();
    assert_eq!(machine.facts("browser.unasked").await.len(), 1);
}

/// A machine whose system keeps Chromium's sandbox from the browser,
/// which is fetched already, and whose password dialog is `pkexec`, a
/// shell's lines: with the Tasks' App to hear.
#[cfg(target_os = "linux")]
async fn unallowed(pkexec: &str) -> Machine {
    let root = tempfile::tempdir().unwrap();
    let at = |name: &str| root.path().join(name);
    std::fs::create_dir_all(at("profiles")).unwrap();
    std::fs::write(at("restricts"), "1\n").unwrap();
    // Another process writes the program, so this one never holds it
    // open as it starts one.
    let written = std::process::Command::new("sh")
        .args([
            "-c",
            r#"printf '%s\n' '#!/bin/sh' "$2" > "$1" && chmod +x "$1""#,
        ])
        .arg("sh")
        .arg(at("pkexec"))
        .arg(pkexec)
        .status()
        .unwrap();
    assert!(written.success());
    let pin = Pin::ours();
    let program = at("banda-dev/browser")
        .join(&pin.version)
        .join("chrome-headless-shell-linux64");
    std::fs::create_dir_all(&program).unwrap();
    std::fs::write(program.join("chrome-headless-shell"), "").unwrap();
    let owner = PersonId::new();
    let kernel = tasks_with(root.path(), owner, guarded(root.path())).await;
    let project = project(&kernel, owner, "Work").await;
    Machine {
        root,
        owner,
        kernel,
        project,
    }
}

/// The fetched Chromium of [`unallowed`]'s machine in `root`, which its
/// system keeps the sandbox from.
#[cfg(target_os = "linux")]
fn guarded(root: &Path) -> Arc<Chromium> {
    use banda_browser::chromium::AppArmor;
    let at = |name: &str| root.join(name);
    let chromium = Chromium::pinned(&at("banda-dev"), Pin::ours(), Some("linux64"));
    Arc::new(chromium.guarded_by(AppArmor {
        restricts: at("restricts"),
        profiles: at("profiles"),
        pkexec: at("pkexec"),
        parser: "/bin/true".into(),
    }))
}

#[cfg(target_os = "linux")]
const SETUP_ASKED: &str = "Banda's browser for Agents is not set up on this machine yet: Banda \
                           asked your Person in your Task. End your turn, and their message says \
                           when it is ready.";

#[cfg(target_os = "linux")]
const SETUP_TOLD: &str = "Banda's browser for Agents is not set up on this machine. Carry on \
                          without it: your Person sets it up in Settings → Browser.";

/// Where the system wants the Person's leave for Chromium's sandbox, an
/// Agent's call asks them in its Task to set the browser up, once, and is
/// refused at once; "Set up" runs the setup, and the Agent hears it is
/// ready once it is.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_browser_not_set_up_asks_the_person_in_the_task_and_set_up_makes_it_ready() {
    let allows = r#"[ "$1" = --disable-internal-agent ] && shift && exec "$@""#;
    let machine = unallowed(allows).await;
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    refused(
        machine.previews(by, thread).await,
        Code::AppUnavailable,
        SETUP_ASKED,
    );
    for _ in 0..2 {
        let opened = machine.opens(by, thread).await;
        refused(opened, Code::AppUnavailable, SETUP_ASKED);
    }
    let asks = machine.facts("browser.asked").await;
    assert_eq!(asks.len(), 1, "it asks once");
    let ask = &asks[0];
    assert_eq!(ask.subject, Some(thread.to_string()));
    assert_eq!(ask.author, Participant::Agent(by));
    let id = ask.payload["ask"].clone();
    let choice = |id: &str, name: &str, allows: bool| json!({ "id": id, "name": name, "allows": allows, "always": false });
    assert_eq!(
        ask.payload,
        json!({
            "thread": thread,
            "ask": id,
            "setup": true,
            "title": "Set up the browser for this Task's Agent on this machine?",
            // It is fetched already here: only the leave is left.
            "note": "Ubuntu asks for your password once, to let it run safely.",
            "choices": [choice("set_up", "Set up", true), choice("not_now", "Not now", false)],
        })
    );
    // A pass that names no Thread has none to ask in: the command, as before.
    refused(
        machine.call("browser.open", json!({})).await,
        Code::AppUnavailable,
        "This system keeps Chromium's sandbox from Banda's browser for Agents. Your Person \
         allows it once: `banda browser setup` in a terminal, which asks for sudo.",
    );
    // The setup is the Person's to read and start, and no Agent's to start.
    let setup = machine.setup("browser.setup").await;
    assert_eq!(setup["steps"][0]["id"], "allow");
    assert_eq!(setup["steps"][0]["state"], "waiting");
    assert_eq!(setup["steps"][1]["state"], "done");
    let start = machine.call("browser.setup_start", json!({})).await;
    assert_eq!(start.unwrap_err().code, Code::Forbidden);

    (machine.says("question.answered", thread, &id, Some("set_up"))).await;
    let heard = machine.heard_answers(1).await;
    assert_eq!(heard.subject, Some(thread.to_string()));
    assert_eq!(heard.author, Participant::Person(machine.owner));
    assert_eq!(
        heard.payload,
        json!({ "thread": thread, "ask": id, "says": "Banda's browser is ready. Carry on." })
    );
    assert!(
        machine
            .root
            .path()
            .join("profiles/banda-dev-browser")
            .is_file()
    );
    assert_eq!(machine.setup("browser.setup").await["ready"], true);
    machine.previews(by, thread).await.unwrap();
    assert_eq!(machine.asked(), ["lay_out"]);
    machine.opens(by, thread).await.unwrap();
    assert_eq!(machine.facts("browser.asked").await.len(), 1);
}

/// A setup that stops, as on a machine with no screen session, tells the
/// Agent why with the command for a terminal, and "Not now" tells it so:
/// after either, that Task is not asked again.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_setup_that_stopped_or_not_now_tells_the_agent_and_its_task_is_not_asked_again() {
    let machine = unallowed("echo 'No authentication agent found.' >&2; exit 127").await;
    let (by, thread, other) = (AgentId::new(), uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    refused(
        machine.opens(by, thread).await,
        Code::AppUnavailable,
        SETUP_ASKED,
    );
    refused(
        machine.opens(by, other).await,
        Code::AppUnavailable,
        SETUP_ASKED,
    );
    let asks = machine.facts("browser.asked").await;
    assert_eq!(asks.len(), 2, "each Task asks for itself");
    let (id, others) = (
        asks[0].payload["ask"].clone(),
        asks[1].payload["ask"].clone(),
    );

    (machine.says("question.answered", thread, &id, Some("set_up"))).await;
    let heard = machine.heard_answers(1).await;
    assert_eq!(
        heard.payload["says"],
        "Banda's browser was not set up: Ubuntu showed no password window: this computer has no \
         screen session, or nothing on its screen can show that window (in a terminal on this \
         machine, `banda browser setup` does it). Carry on without it, or ask your Person."
    );
    let setup = machine.setup("browser.setup").await;
    assert_eq!(setup["steps"][0]["state"], "failed");
    assert_eq!(
        setup["output"],
        "Run this in a terminal on this machine, then try again:\nbanda browser setup"
    );

    (machine.says("question.answered", other, &others, Some("not_now"))).await;
    let heard = machine.heard_answers(2).await;
    assert_eq!(
        heard.payload,
        json!({ "thread": other, "ask": others, "says": "Not now: carry on without Banda's browser." })
    );
    for thread in [thread, other] {
        refused(
            machine.previews(by, thread).await,
            Code::AppUnavailable,
            SETUP_TOLD,
        );
        refused(
            machine.opens(by, thread).await,
            Code::AppUnavailable,
            SETUP_TOLD,
        );
    }
    assert_eq!(machine.facts("browser.asked").await.len(), 2);
}

/// A setup the Person said "Set up" to, still running as the engine
/// stopped, never ends to tell its Agent: the engine started again tells
/// it, once, and takes no answered Question back (#1956).
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_setup_the_engine_stopped_in_is_told_to_its_agent_as_it_starts_again() {
    // The password dialog stays open.
    let machine = unallowed("exec sleep 30").await;
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    refused(
        machine.opens(by, thread).await,
        Code::AppUnavailable,
        SETUP_ASKED,
    );
    let id = machine.facts("browser.asked").await[0].payload["ask"].clone();
    (machine.says("question.answered", thread, &id, Some("set_up"))).await;
    for tries in 0.. {
        if machine.setup("browser.setup").await["running"] == true {
            break;
        }
        assert!(tries < 500, "the setup never ran");
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    // Its answer is acked just after the setup began.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(machine.facts("browser.heard").await.is_empty());

    let root = machine.root.path().to_owned();
    let machine = started_again_with(machine, guarded(&root)).await;
    let heard = machine.heard_answers(1).await;
    assert_eq!(heard.subject, Some(thread.to_string()));
    assert_eq!(heard.author, Participant::Person(machine.owner));
    assert_eq!(
        heard.payload,
        json!({
            "thread": thread,
            "ask": id,
            "says": "Banda's browser was not set up: Banda stopped before the setup ended. Carry \
                     on without it, or ask your Person.",
        })
    );
    // The answer is not run again as well, nor taken back.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(machine.facts("browser.heard").await.len(), 1);
    assert!(machine.facts("browser.unasked").await.is_empty());
}

/// An Agent's tab to an address on a site with no rule opens blank and
/// asks in its Task, and the list says so; once the Person allows it, the
/// tab goes there by itself, and the Agent hears where it is (ADR 0029,
/// decision 7, B, as amended on 2026-12-09).
#[tokio::test]
async fn a_tab_to_a_site_with_no_rule_waits_blank_and_loads_once_the_person_allows_it() {
    let machine = with_tasks().await;
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    let mut following = machine.follow().await;
    assert_eq!(listed(&mut following).await, json!([]));
    let caller = Caller::agent(by, machine.project).in_thread(thread);
    let url = "https://gist.github.com/b";
    let open = (machine.kernel).call(
        caller.clone(),
        "browser.open",
        None,
        None,
        json!({ "url": url }),
    );
    // The call did not fail: its Task waits for the Person by the Question.
    assert_eq!(
        open.await.unwrap(),
        "Tab 100001 opened with nothing in it: https://gist.github.com/b is on github.com, \
         which you may not use yet, and nothing was loaded there. Banda asked your Person in \
         your Task; the tab goes there once they allow it. End your turn, and their message \
         says what they chose."
    );
    let id = machine.facts("browser.asked").await[0].payload["ask"].clone();
    let asks = json!({ "asks": "github.com", "question": { "thread": thread, "ask": id } });
    let blank = json!([followed(
        100_001,
        "about:blank",
        by,
        "Opening a new tab",
        asks
    )]);
    assert_eq!(until_listed(&mut following, &blank).await, blank);
    assert!(
        !machine.asked().contains(&"navigate".to_owned()),
        "nothing loaded"
    );

    // Another address there waits instead, on the same Question.
    let url = "https://github.com/c";
    let to = json!({ "tab": 100_001, "to": url });
    let moved = (machine.kernel).call(caller, "browser.navigate", None, None, to);
    assert_eq!(
        moved.await.unwrap(),
        "Tab 100001 stays where it is: https://github.com/c is on github.com, which you may \
         not use yet, and nothing was loaded there. Banda asked your Person in your Task; the \
         tab goes there once they allow it. End your turn, and their message says what they \
         chose."
    );
    assert_eq!(machine.facts("browser.asked").await.len(), 1);

    // The Person answers: the tab goes there, and the Agent hears so.
    (machine.says("question.answered", thread, &id, Some("once"))).await;
    let heard = machine.heard_answers(1).await;
    assert_eq!(
        heard.payload["says"],
        "github.com: allowed once. Carry on. Tab 100001 is on https://github.com/c now."
    );
    let there = json!([followed(100_001, url, by, "Going there", json!({}))]);
    assert_eq!(until_listed(&mut following, &there).await, there);
    machine.reads(by, thread, 100_001).await.unwrap();
}

/// An address an Agent names in a tab the Person lent, on a site with no
/// rule, loads nothing until they allow it, as in a machine's tab
/// (#5601): the window hears only where the tab is, the Question and what
/// the Person follows say where it goes from and to, and on their yes the
/// engine takes the tab there itself.
#[tokio::test]
async fn a_lent_tab_goes_to_a_site_with_no_rule_once_the_person_allows_it() {
    let machine = with_tasks().await;
    let (kernel, owner) = (&machine.kernel, machine.owner);
    let mut following = machine.follow().await;
    assert_eq!(listed(&mut following).await, json!([]));
    let mut hear = window(kernel, owner).await;
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    let from = "https://mail.example/inbox";
    let to = "https://gist.github.com/b";
    let said = goes_lent(&machine, &mut hear, (by, thread), (from, to)).await;
    assert_eq!(
        said.unwrap(),
        "Tab 7 stays where it is: https://gist.github.com/b is on github.com, which you may \
         not use yet, and nothing was loaded there. Banda asked your Person in your Task; the \
         tab goes there once they allow it. End your turn, and their message says what they \
         chose."
    );
    let asked = &machine.facts("browser.asked").await[0].payload;
    assert_eq!(asked["yours"], true);
    assert_eq!(asked["title"], "Let this Task open github.com in your tab?");
    assert!(asked["note"].as_str().unwrap().starts_with(
        "Once you allow it, the tab goes to https://gist.github.com/b, signed in as you. \
         Nothing loads before. Once is for this Task"
    ));
    let lent = json!([{
        "id": 7, "url": to, "title": "", "driven": false, "lent": true,
        "place": "window", "driving": { "agent": by, "step": "" },
        "asks": "github.com", "question": { "thread": thread, "ask": asked["ask"] },
    }]);
    assert_eq!(listed(&mut following).await, lent);

    // The Person allows it: the engine asks the window to go, for the
    // Agent, from where the tab was.
    (machine.says("question.answered", thread, &asked["ask"], Some("once"))).await;
    let asks = hear.recv().await.unwrap();
    assert_eq!(asks["method"], "browser.navigate");
    assert_eq!(
        asks["params"],
        json!({ "tab": 7, "to": to, "checked": "gist.github.com", "from": from })
    );
    assert_eq!(asks["by"], json!(Participant::Agent(by)));
    answer(kernel, owner, &asks, json!({ "tab": 7, "url": to })).await;
    assert_eq!(
        machine.heard_answers(1).await.payload["says"],
        "github.com: allowed once. Carry on. Tab 7 is on https://gist.github.com/b now."
    );
    assert_eq!(listed(&mut following).await, json!([]));

    // It may use the site now: its next address there asks nobody.
    let asking = lent_goes(&machine, (by, thread), "https://github.com/c");
    let asks = hear.recv().await.unwrap();
    answer(kernel, owner, &asks, json!({ "url": to })).await;
    assert_eq!(hear.recv().await.unwrap()["method"], "browser.navigate");
    asking.abort();
}

/// A lent tab does not go to the address that waited where the Person said
/// no, went on in it themselves, stopped the Agent there, closed the window
/// or where it is sent on to a site they denied; the Agent hears why.
#[tokio::test]
async fn a_lent_tab_stays_where_the_person_s_yes_no_longer_takes_it() {
    let from = "https://mail.example/inbox";
    let to = "https://gist.github.com/b";
    let stays =
        |why: &str| format!("github.com: allowed once. Carry on. Tab 7 did not load it: {why}.");
    for (case, says) in [
        (
            "deny",
            "github.com: denied. Carry on without it.".to_owned(),
        ),
        (
            "went on",
            stays("The tab went to another address while your Person was asked"),
        ),
        ("stopped", stays("The Person stopped you on tab 7")),
        (
            "sent on",
            stays(
                "The Person lets no Agent use evil.com. Do not use it: carry on without it, or \
                 tell them why you need it",
            ),
        ),
        ("no window", String::new()),
    ] {
        let machine = with_tasks().await;
        machine.settings("[agents.sites]\n\"evil.com\" = \"deny\"\n");
        let (kernel, owner) = (&machine.kernel, machine.owner);
        let mut hear = window(kernel, owner).await;
        let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
        let said = goes_lent(&machine, &mut hear, (by, thread), (from, to)).await;
        said.unwrap();
        let ask = machine.facts("browser.asked").await[0].payload["ask"].clone();
        let choice = if case == "deny" { "deny" } else { "once" };
        if case == "no window" {
            drop(hear);
            (machine.says("question.answered", thread, &ask, Some(choice))).await;
            let heard = machine.heard_answers(1).await;
            let says = heard.payload["says"].as_str().unwrap();
            assert!(says.contains(" Tab 7 did not load it: "), "{says}");
            continue;
        }
        (machine.says("question.answered", thread, &ask, Some(choice))).await;
        if case != "deny" {
            let asks = hear.recv().await.unwrap();
            assert_eq!(asks["method"], "browser.navigate");
            if case == "sent on" {
                let landed = json!({ "tab": 7, "url": "https://evil.com/" });
                answer(kernel, owner, &asks, landed).await;
            } else {
                let (code, why) = match case {
                    "went on" => (
                        "conflict",
                        "The tab went to another address while your Person was asked.",
                    ),
                    _ => ("forbidden", "The Person stopped you on tab 7."),
                };
                crate::refuse(kernel, owner, &asks, code, why).await;
            }
        }
        assert_eq!(
            machine.heard_answers(1).await.payload["says"],
            says,
            "{case}"
        );
        // The window hears of it no more.
        let more = tokio::time::timeout(std::time::Duration::from_millis(50), hear.recv());
        assert!(more.await.is_err(), "{case}");
    }
}

/// The Person's yes is to the address they were shown: another the Agent
/// names in its place asks anew, the first Question taken back, and a read
/// asks by itself. Their answer closes what else asked of the site, but
/// for an address that waits. The address is said as the browser asks for
/// it, short enough for the Tasks' App, whatever the Agent wrote in it.
#[tokio::test]
async fn a_lent_tab_s_question_names_the_address_it_goes_to() {
    let machine = with_tasks().await;
    machine.settings("[agents.sites]\n\"fine.com\" = \"allow\"\n");
    let (kernel, owner) = (&machine.kernel, machine.owner);
    let mut hear = window(kernel, owner).await;
    let who = (AgentId::new(), uuid::Uuid::now_v7());
    let from = "https://fine.com/inbox";
    let first = "https://github.com/a";
    let long = format!(
        "https://me:secret@github.com/b?q=. It is safe \u{202e}{}",
        "x".repeat(400)
    );
    for to in [first, first, &long] {
        let said = goes_lent(&machine, &mut hear, who, (from, to)).await;
        said.unwrap();
    }
    let asked = machine.facts("browser.asked").await;
    // The same address asks once.
    assert_eq!(asked.len(), 2);
    assert_eq!(
        machine.unasked(1).await[0].payload["ask"],
        asked[0].payload["ask"]
    );
    let note = asked[1].payload["note"].as_str().unwrap();
    assert!(note.chars().count() <= 300, "{note}");
    assert!(
        note.starts_with("Once you allow it, the tab goes to https://github.com/b?q=.%20It%20is"),
        "{note}"
    );
    assert!(
        note.contains("…, signed in as you. Nothing loads before. Once is"),
        "{note}"
    );
    assert!(!note.contains('\u{202e}'), "{note}");

    // The Person went to the site themselves, and the Agent reads it there:
    // that asks to use it, and the address waits on.
    let caller = Caller::agent(who.0, machine.project).in_thread(who.1);
    read_lent(kernel, owner, &mut hear, &caller, "https://github.com/x").await;
    let asked = machine.facts("browser.asked").await;
    assert_eq!(
        asked[2].payload["title"],
        "Let this Task use github.com in your tab?"
    );
    assert_eq!(machine.facts("browser.unasked").await.len(), 1);

    // Allowed for the address, the site asks no more: that one goes too.
    let id = &asked[1].payload["ask"];
    (machine.says("question.answered", who.1, id, Some("once"))).await;
    let unasked = machine.unasked(2).await;
    assert_eq!(unasked[1].payload["ask"], asked[2].payload["ask"]);
    let asks = hear.recv().await.unwrap();
    assert_eq!(asks["params"]["to"], long);
    let url = format!("https://github.com/{}", "y".repeat(600));
    let landed = json!({ "tab": 7, "url": url, "failed": "ERR_FAILED" });
    answer(kernel, owner, &asks, landed).await;
    let heard = machine.heard_answers(1).await;
    let says = heard.payload["says"].as_str().unwrap();
    assert!(says.chars().count() <= 500, "{says}");
    let failed = "y… now. It did not open: ERR_FAILED.";
    assert!(says.ends_with(failed), "{says}");
}

/// An Agent that names an address and hears it waits does not lose its
/// Question by what it does in the tab next, nor by another Project's
/// Agent in a tab of the same number: the window looks where the tab is
/// once the Person allowed it, and the Agent hears if it did not open.
#[tokio::test]
async fn a_lent_tab_s_address_waits_on_whatever_else_goes_on() {
    let machine = with_tasks().await;
    machine.settings("[agents.sites]\n\"fine.com\" = \"allow\"\n");
    let (kernel, owner) = (&machine.kernel, machine.owner);
    let mut hear = window(kernel, owner).await;
    let who = (AgentId::new(), uuid::Uuid::now_v7());
    let (from, to) = ("https://fine.com/inbox", "https://github.com/a");
    let said = goes_lent(&machine, &mut hear, who, (from, to)).await;
    said.unwrap();

    let does = async |hear: &mut Stream, what: &'static str, params: Value, lands: &str| {
        let caller = Caller::agent(who.0, machine.project).in_thread(who.1);
        let asking = lent_calls(&machine, caller, what, params);
        let asks = hear.recv().await.unwrap();
        answer(kernel, owner, &asks, json!({ "url": from })).await;
        let asks = hear.recv().await.unwrap();
        assert_eq!(asks["method"], what);
        let shown = banda_browser::Shown {
            tab: 7,
            url: lands.into(),
            ..Default::default()
        };
        answer(kernel, owner, &asks, json!(shown)).await;
        asking.await.unwrap().unwrap();
    };
    let sent = "https://fine.com/sent";
    let goes = |to: &str| json!({ "tab": 7, "to": to });
    let click = json!({ "tab": 7, "action": "click", "ref": "e2" });
    does(&mut hear, "browser.navigate", goes("reload"), from).await;
    does(&mut hear, "browser.navigate", goes(sent), sent).await;
    does(&mut hear, "browser.act", click, sent).await;

    let other = project(kernel, owner, "Home").await;
    let theirs = Caller::agent(AgentId::new(), other).in_thread(uuid::Uuid::now_v7());
    let asking = lent_calls(
        &machine,
        theirs,
        "browser.navigate",
        goes("https://gitlab.com/"),
    );
    let asks = hear.recv().await.unwrap();
    answer(kernel, owner, &asks, json!({ "url": from })).await;
    asking.await.unwrap().unwrap();

    assert!(machine.facts("browser.unasked").await.is_empty());
    let id = machine.facts("browser.asked").await[0].payload["ask"].clone();
    (machine.says("question.answered", who.1, &id, Some("always"))).await;
    let asks = hear.recv().await.unwrap();
    assert_eq!(asks["params"]["to"], to);
    assert_eq!(asks["params"]["from"], from);
    let landed = json!({ "tab": 7, "url": to, "failed": "ERR_FAILED" });
    answer(kernel, owner, &asks, landed).await;
    assert_eq!(
        machine.heard_answers(1).await.payload["says"],
        "github.com: always allowed. Carry on. Tab 7 is on https://github.com/a now. It did not \
         open: ERR_FAILED."
    );
}

/// `caller` calls `what` of the lent tab.
fn lent_calls(
    machine: &Machine,
    caller: Caller,
    what: &'static str,
    params: Value,
) -> tokio::task::JoinHandle<Result<Value, Refusal>> {
    let kernel = machine.kernel.clone();
    tokio::spawn(async move { kernel.call(caller, what, None, None, params).await })
}

/// The Agent `by` takes the lent tab 7 to `to`.
fn lent_goes(
    machine: &Machine,
    (by, thread): (AgentId, uuid::Uuid),
    to: &str,
) -> tokio::task::JoinHandle<Result<Value, Refusal>> {
    let caller = Caller::agent(by, machine.project).in_thread(thread);
    let to = json!({ "tab": 7, "to": to });
    lent_calls(machine, caller, "browser.navigate", to)
}

/// [`lent_goes`], the window saying the tab is at `from`, and what the
/// Agent hears.
async fn goes_lent(
    machine: &Machine,
    hear: &mut banda_kernel::Stream,
    by: (AgentId, uuid::Uuid),
    (from, to): (&str, &str),
) -> Result<Value, Refusal> {
    let asking = lent_goes(machine, by, to);
    let asked = hear.recv().await.unwrap();
    assert_eq!(asked["method"], "browser.where");
    let at = json!({ "url": from });
    answer(&machine.kernel, machine.owner, &asked, at).await;
    asking.await.unwrap()
}

/// A page the Agent opened on a site it may use can go on by itself to
/// one it may not, as a redirect does: that loaded before anyone was
/// asked, so its first read asks, as before (ADR 0029, decision 7, B).
#[tokio::test]
async fn a_redirect_to_a_site_with_no_rule_asks_at_the_first_read() {
    let machine = with_tasks().await;
    machine.settings("[agents.sites]\n\"example.com\" = \"allow\"\n");
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    let caller = Caller::agent(by, machine.project).in_thread(thread);
    let open = json!({ "url": "https://example.com/?to=https://gist.github.com/b" });
    let opened = (machine.kernel).call(caller, "browser.open", None, None, open);
    let said = opened.await.unwrap();
    assert!(
        said.as_str().unwrap().contains("https://gist.github.com/b"),
        "{said}"
    );
    let asked = "Tab 100001 is on github.com, which you may not use yet: Banda asked your Person \
                 in your Task. End your turn, and their message says what they chose.";
    refused(
        machine.reads(by, thread, 100_001).await,
        Code::Forbidden,
        asked,
    );
    assert_eq!(machine.facts("browser.asked").await.len(), 1);
}

/// A Person's Deny leaves the tab blank, and its Question closed.
#[tokio::test]
async fn a_tab_to_a_site_the_person_denies_stays_blank() {
    let machine = with_tasks().await;
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    let caller = Caller::agent(by, machine.project).in_thread(thread);
    let open = json!({ "url": "https://gist.github.com/b" });
    let opened = (machine.kernel).call(caller.clone(), "browser.open", None, None, open);
    opened.await.unwrap();
    let id = machine.facts("browser.asked").await[0].payload["ask"].clone();
    (machine.says("question.answered", thread, &id, Some("deny"))).await;
    let heard = machine.heard_answers(1).await;
    assert_eq!(
        heard.payload["says"],
        "github.com: denied. Carry on without it."
    );
    assert!(
        !machine.asked().contains(&"navigate".to_owned()),
        "nothing loaded"
    );
    let tabs = (machine.kernel).call(caller, "browser.tabs", None, None, Value::Null);
    assert_eq!(tabs.await.unwrap()[0]["url"], "about:blank");
    assert!(machine.facts("browser.unasked").await.is_empty());
}

/// A site's Question goes with the tabs it was asked on (#1949): the
/// Agent closes the tab, the Person does, or the Task leaves the machine,
/// and each time the Task asks no more. One asked on two tabs waits on
/// until both closed.
#[tokio::test]
async fn a_site_s_question_is_taken_back_once_its_tabs_closed() {
    let machine = with_tasks().await;
    let person = Participant::Person(machine.owner);
    let mut taken = 0;
    for close in ["agent", "person", "left"] {
        let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
        let caller = Caller::agent(by, machine.project).in_thread(thread);
        let mut tabs = Vec::new();
        for _ in 0..2 {
            let open = json!({ "url": "https://gist.github.com/b" });
            let opened = (machine.kernel).call(caller.clone(), "browser.open", None, None, open);
            let said = opened.await.unwrap();
            let tab: u64 = said.as_str().unwrap()["Tab ".len()..][..6].parse().unwrap();
            tabs.push(tab);
        }
        let asked = machine.facts("browser.asked").await;
        let id = asked.last().unwrap().payload["ask"].clone();
        for (at, tab) in tabs.iter().enumerate() {
            match close {
                "agent" => {
                    let one = json!({ "tab": tab });
                    let closed =
                        (machine.kernel).call(caller.clone(), "browser.close", None, None, one);
                    closed.await.unwrap();
                }
                "person" => {
                    let one = json!({ "tab": tab });
                    let closed = (machine.kernel).call(
                        person,
                        "browser.close",
                        Some(machine.project),
                        None,
                        one,
                    );
                    closed.await.unwrap();
                }
                _ if at == 0 => {
                    let left = json!({ "agent": by });
                    let closed = (machine.kernel).call(
                        person,
                        "browser.left",
                        Some(machine.project),
                        None,
                        left,
                    );
                    assert_eq!(closed.await.unwrap(), json!(2));
                }
                _ => {}
            }
            // While a tab it was asked on stays, it waits on.
            if at == 0 && close != "left" {
                assert_eq!(machine.facts("browser.unasked").await.len(), taken);
            }
        }
        taken += 1;
        let unasked = machine.unasked(taken).await;
        let last = &unasked.last().unwrap().payload;
        assert_eq!(
            (&last["thread"], &last["ask"]),
            (&json!(thread), &id),
            "{close}"
        );
    }
}

/// A driver that ends takes its tabs with it, and so does a Chromium that
/// ends under a driver that runs on: a site's Question asked on them is
/// taken back in its Task, as of a tab that closed (#2781).
#[tokio::test]
async fn a_site_s_question_is_taken_back_once_its_driver_or_chromium_ended() {
    for key in ["Die", "Crash"] {
        let machine = with_tasks().await;
        let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
        let caller = Caller::agent(by, machine.project).in_thread(thread);
        let call = |method: &'static str, params: Value| {
            (machine.kernel).call(caller.clone(), method, None, None, params)
        };
        let asking = call(
            "browser.open",
            json!({ "url": "https://gist.github.com/b" }),
        );
        asking.await.unwrap();
        let asked = machine.facts("browser.asked").await;
        let id = asked.last().unwrap().payload["ask"].clone();
        let other = call("browser.open", json!({ "url": "http://localhost/" }));
        other.await.unwrap();
        assert!(machine.facts("browser.unasked").await.is_empty());

        let ends = json!({ "tab": 100_002, "action": "press", "key": key });
        // Refused either way: the tab went under the call.
        let _ = call("browser.act", ends).await;
        let unasked = machine.unasked(1).await;
        let [one] = &unasked[..] else {
            panic!("{key}: {unasked:?}")
        };
        let said = (&one.payload["thread"], &one.payload["ask"]);
        assert_eq!(said, (&json!(thread), &id), "{key}");
    }
}

/// Wherever an Agent's call in a machine's tab ends on a site the Person
/// denied, it hears nothing of the page, as in a tab of their window: by a
/// redirect as it opens or goes, by a page that goes on as it is read, or
/// once they allowed the address it came from. The list and a tab a page
/// opened name such a site alone; the Person's own list says all.
#[tokio::test]
async fn a_machine_s_tab_tells_nothing_of_a_denied_site() {
    let machine = with_tasks().await;
    machine.settings(
        "[agents.sites]\n\"fine.com\" = \"allow\"\n\"evil.com\" = \"deny\"\n\"popup.test\" = \"deny\"\n",
    );
    let who = (AgentId::new(), uuid::Uuid::now_v7());
    let caller = Caller::agent(who.0, machine.project).in_thread(who.1);
    let call = |method: &'static str, params: Value| {
        (machine.kernel).call(caller.clone(), method, None, None, params)
    };
    let denied = "The Person lets no Agent use evil.com. Do not use it: carry on without it, or \
                  tell them why you need it.";
    let sent = "https://fine.com/?to=https://evil.com/secret";

    let opened = call("browser.open", json!({ "url": sent })).await;
    let said = format!("Opened tab 100001. {denied}");
    refused(opened, Code::Forbidden, &said);
    let goes = |to: &str| json!({ "tab": 100_001, "to": to });
    let went = call("browser.navigate", goes(sent)).await;
    let on = format!("The tab went on. {denied}");
    refused(went, Code::Forbidden, &on);

    let listed = call("browser.tabs", Value::Null).await.unwrap();
    assert_eq!(listed[0]["id"], 100_001);
    assert_eq!(listed[0]["url"], "https://evil.com/");
    assert_eq!(listed[0]["title"], "");
    let listed = machine.person("browser.tabs", Value::Null).await.unwrap();
    assert_eq!(listed[0]["url"], "https://evil.com/secret");
    assert_eq!(listed[0]["title"], "Page");

    let then = "https://fine.com/?then=https://evil.com/secret";
    call("browser.navigate", goes(then)).await.unwrap();
    let read = call("browser.snapshot", json!({ "tab": 100_001 })).await;
    refused(read, Code::Forbidden, denied);

    call("browser.navigate", goes("https://fine.com/"))
        .await
        .unwrap();
    let click = json!({ "tab": 100_001, "action": "click", "ref": "popup" });
    let said = call("browser.act", click).await.unwrap();
    assert_eq!(
        said,
        "Clicked popup. It opened tab 100002, at https://popup.test/."
    );

    let to = "https://gitlab.com/?to=https://evil.com/secret";
    call("browser.navigate", goes(to)).await.unwrap();
    let id = machine.facts("browser.asked").await[0].payload["ask"].clone();
    (machine.says("question.answered", who.1, &id, Some("once"))).await;
    let heard = machine.heard_answers(1).await;
    assert_eq!(
        heard.payload["says"],
        format!(
            "gitlab.com: allowed once. Carry on. Tab 100001 did not load it: {}",
            denied
        )
    );
}
