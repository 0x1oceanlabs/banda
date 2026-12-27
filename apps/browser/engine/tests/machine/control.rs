//! Person actions, stopping/resuming agent driving, handoff, viewer rules and tab closing.

use super::*;

/// The Person's acts in a machine's tab go to the driver as they came,
/// under their own watch, and an Agent hears once that they acted (ADR
/// 0132, decision 6; ADR 0029, decision 5).
#[tokio::test]
async fn the_person_acts_in_a_machine_s_tab_and_its_agent_hears_once_that_they_did() {
    let machine = Machine::new().await;
    let (by, other) = (AgentId::new(), AgentId::new());
    let tab = machine.opened_by(by).await;
    // No setting for Agents stops the Person.
    machine.settings("[agents]\nenabled = false\n");
    let mut watch = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    let id = machine.watch_id();
    let acts = json!({ "tab": tab, "watch": id, "inputs": click() });
    let done = machine.person("browser.input", acts.clone()).await;
    assert_eq!(done.unwrap(), Value::Null);
    let heard = machine.heard().pop().unwrap();
    assert_eq!(heard, json!({ "method": "input", "params": acts }));
    machine.settings("");

    // The Agent that drove it hears so in its next answer, once; one
    // that comes later was not there.
    let act = json!({ "tab": tab, "action": "click", "ref": "e2" });
    let touched = "Clicked e2. The Person also acted on this page since your last snapshot. Take \
                   a new snapshot before you act by ref.";
    assert_eq!(
        machine.by(by, "browser.act", act.clone()).await.unwrap(),
        touched
    );
    assert_eq!(
        machine.by(by, "browser.act", act.clone()).await.unwrap(),
        "Clicked e2."
    );
    assert_eq!(
        machine.by(other, "browser.act", act.clone()).await.unwrap(),
        "Clicked e2."
    );
    // A pointer that only moves touches nothing, and an empty batch asks
    // the driver nothing.
    let moved = json!([{ "kind": "pointer", "what": "move", "x": 1, "y": 2, "button": "none", "buttons": 0, "count": 0, "mods": 0 }]);
    let acts = json!({ "tab": tab, "watch": id, "inputs": moved });
    machine.person("browser.input", acts).await.unwrap();
    let asked = machine.asked();
    let none = json!({ "tab": tab, "watch": id, "inputs": [] });
    machine.person("browser.input", none).await.unwrap();
    assert_eq!(machine.asked(), asked);
    assert_eq!(
        machine.by(by, "browser.act", act.clone()).await.unwrap(),
        "Clicked e2."
    );
    // Both hear of the next act; a snapshot is new, and says nothing.
    let wheel = json!([{ "kind": "wheel", "x": 1, "y": 2, "dx": 0, "dy": 120, "mods": 0 }]);
    let acts = json!({ "tab": tab, "watch": id, "inputs": wheel });
    machine.person("browser.input", acts).await.unwrap();
    machine
        .by(by, "browser.snapshot", json!({ "tab": tab }))
        .await
        .unwrap();
    assert_eq!(
        machine.by(by, "browser.act", act.clone()).await.unwrap(),
        "Clicked e2."
    );
    assert_eq!(
        machine.by(other, "browser.act", act.clone()).await.unwrap(),
        touched
    );
    // The Person's own navigation touches it too.
    let to = json!({ "tab": tab, "to": "reload" });
    machine.person("browser.navigate", to).await.unwrap();
    assert_eq!(machine.by(by, "browser.act", act).await.unwrap(), touched);

    // What the page says back comes on the watch: where its focus is,
    // for every watcher, and what was copied, for the one who did.
    let mut beside = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut beside).await.unwrap();
    }
    // An input method's draft comes first, and the text takes its place.
    let typed = json!([
        { "kind": "draft", "text": "Ro", "start": 2, "end": 2 },
        { "kind": "text", "text": "Roma" },
        { "kind": "key", "what": "down", "key": "c", "code": "KeyC", "mods": 2, "repeat": false },
    ]);
    let acts = json!({ "tab": tab, "watch": id, "inputs": typed });
    machine.person("browser.input", acts).await.unwrap();
    // After the steps and the address it heard of meanwhile.
    let typing = Some(Watched::Typing {
        on: true,
        pointer: None,
    });
    loop {
        let said = told(&mut watch).await;
        if !matches!(said, Some(Watched::State { .. } | Watched::Page { .. })) {
            assert_eq!(said, typing);
            break;
        }
    }
    assert_eq!(
        told(&mut watch).await,
        Some(Watched::Copied {
            text: "Roma".to_owned()
        })
    );
    assert_eq!(told(&mut beside).await, typing);
    let more = tokio::time::timeout(std::time::Duration::from_millis(200), beside.recv());
    assert!(more.await.is_err(), "the copy is the other watch's alone");

    // The pointer's shape over the page reaches every watcher (#2023).
    let pointed = json!([
        { "kind": "pointer", "what": "move", "x": 5, "y": 5, "button": "none", "buttons": 0, "count": 0, "mods": 0 },
    ]);
    let acts = json!({ "tab": tab, "watch": id, "inputs": pointed });
    machine.person("browser.input", acts).await.unwrap();
    let hand = Some(Watched::Typing {
        on: true,
        pointer: Some(PointerShape::Pointer),
    });
    assert_eq!(told(&mut watch).await, hand);
    assert_eq!(told(&mut beside).await, hand);

    // The page shows a dialog: every watcher hears it with who drives,
    // under its own watch, and the Person's answer passes (#3502).
    let answer = json!([{ "kind": "dialog", "dialog": "d1", "accept": true, "text": "Ada" }]);
    let acts = json!({ "tab": tab, "watch": id, "inputs": answer });
    machine.person("browser.input", acts).await.unwrap();
    let Some(Watched::State {
        dialog: Some(shown),
        watch: Some(under),
        ..
    }) = told(&mut watch).await
    else {
        panic!("the watch hears the page's dialog");
    };
    assert_eq!((shown.id.as_str(), under), ("d1", id));
    let Some(Watched::State {
        watch: Some(other), ..
    }) = told(&mut beside).await
    else {
        panic!("the other watch hears it too");
    };
    assert_ne!(other, id, "each watch hears it under its own id");

    // A watch that is none of the tab's acts in none.
    let acts = json!({ "tab": tab, "watch": id + 100, "inputs": click() });
    refused(
        machine.person("browser.input", acts).await,
        Code::Conflict,
        &format!("The watch {} is none of tab {tab}'s.", id + 100),
    );
    // What is no input is refused before the driver hears.
    let asked = machine.asked();
    let amiss = json!({ "tab": tab, "watch": id, "inputs": [{ "kind": "poke" }] });
    let amiss = machine.person("browser.input", amiss).await.unwrap_err();
    assert_eq!(amiss.code, Code::Invalid);
    assert_eq!(machine.asked(), asked);
}

/// Acting in a tab, stopping its Agent and taking it back are the
/// Person's alone, and only in a machine's tab of the Project.
#[tokio::test]
async fn only_the_person_acts_stops_and_hands_back_and_only_in_a_machine_s_tab() {
    let machine = Machine::new().await;
    let tab = machine.open("http://localhost/").await;
    let asked = machine.asked();
    let one = json!({ "tab": tab });
    let acts = json!({ "tab": tab, "watch": 1, "inputs": click() });
    refused(
        machine.call("browser.input", acts.clone()).await,
        Code::Forbidden,
        "Only your Person acts in a tab from their Pane. browser_act acts in it for you.",
    );
    for method in ["browser.stop", "browser.let_drive", "browser.hand_back"] {
        refused(
            machine.call(method, one.clone()).await,
            Code::Forbidden,
            "Only a Person decides what an Agent asked.",
        );
    }
    // Another Project's tab is no tab, and so is one there is not.
    let other = project(&machine.kernel, machine.owner, "Other").await;
    let person = Participant::Person(machine.owner);
    let calls = || {
        [
            ("browser.input", acts.clone()),
            ("browser.stop", one.clone()),
            ("browser.let_drive", one.clone()),
            ("browser.hand_back", one.clone()),
            ("browser.close", one.clone()),
        ]
    };
    for (method, params) in calls() {
        let answer = (machine.kernel).call(person, method, Some(other), None, params);
        refused(answer.await, Code::NotFound, NO_TAB);
        let mut none = json!({ "tab": 7, "watch": 1, "inputs": click() });
        if method != "browser.input" {
            none = json!({ "tab": 7 });
        }
        refused(
            machine.person(method, none).await,
            Code::NotFound,
            "There is no tab 7: browser_tabs lists them.",
        );
    }
    // In a window's tab the Person does all of it in the window.
    let _window = window(&machine.kernel, machine.owner).await;
    for (method, _) in calls() {
        let mut params = json!({ "tab": 7, "watch": 1, "inputs": click() });
        let mut said = "Tab 7 is in the window: your Person acts in it there.";
        if method != "browser.input" {
            params = json!({ "tab": 7 });
        }
        if method == "browser.close" {
            said = "Tab 7 is in the window: your Person closes it there.";
        }
        refused(machine.person(method, params).await, Code::Conflict, said);
    }
    assert_eq!(machine.asked(), asked, "the driver heard of none of it");
}

const STOPPED: &str = "The Person stopped you on tab 100001. Do not use it until they let you \
                       drive again: say where you stopped and end your turn, and they will tell \
                       you.";

/// Each call an Agent may make on a tab, with what it says when done.
fn each_call(tab: u64) -> Vec<(&'static str, Value)> {
    vec![
        ("browser.snapshot", json!({ "tab": tab })),
        ("browser.screenshot", json!({ "tab": tab })),
        ("browser.navigate", json!({ "tab": tab, "to": "reload" })),
        (
            "browser.act",
            json!({ "tab": tab, "action": "click", "ref": "e2" }),
        ),
        ("browser.wait_for", json!({ "tab": tab, "text": "Done" })),
        ("browser.handoff", json!({ "tab": tab, "why": "Sign in" })),
        ("browser.close", json!({ "tab": tab })),
    ]
}

/// The Person stops the Agent that drives a machine's tab: its calls
/// there are refused in the window's words until they let it drive
/// again, another Agent's are not, and the tab's watchers hear of both
/// (ADR 0132, decision 5).
#[tokio::test]
async fn the_person_stops_the_agent_that_drives_a_machine_s_tab_and_lets_it_drive_again() {
    let machine = Machine::new().await;
    machine.settings("[agents]\nscreenshots = true\n");
    let (by, other) = (AgentId::new(), AgentId::new());
    let tab = machine.opened_by(by).await;
    let one = json!({ "tab": tab });
    let mut watch = machine.watch(tab).await.unwrap();
    let Some(Watched::State { driver, .. }) = [told(&mut watch).await, told(&mut watch).await]
        .into_iter()
        .nth(1)
        .unwrap()
    else {
        panic!("no state");
    };
    told(&mut watch).await.unwrap();

    assert_eq!(
        machine.person("browser.stop", one.clone()).await.unwrap(),
        Value::Null
    );
    assert_eq!(
        told(&mut watch).await,
        Some(waits(driver.clone(), Some(by), None))
    );
    let asked = machine.asked();
    for (method, params) in each_call(tab) {
        refused(
            machine.by(by, method, params).await,
            Code::Forbidden,
            STOPPED,
        );
    }
    assert_eq!(machine.asked(), asked, "the driver heard of none of it");
    // A watcher that comes now hears it with the rest.
    let mut late = machine.watch(tab).await.unwrap();
    told(&mut late).await.unwrap();
    assert_eq!(
        told(&mut late).await,
        Some(waits(driver.clone(), Some(by), None))
    );
    drop(late);
    // Another Agent is not stopped, nor is the stopped one elsewhere.
    let to = json!({ "tab": tab, "to": "reload" });
    machine.by(other, "browser.navigate", to).await.unwrap();
    let elsewhere = machine.opened_by(by).await;
    let read = json!({ "tab": elsewhere });
    machine.by(by, "browser.snapshot", read).await.unwrap();
    // The other's step shows on the watch: the stop stands.
    let Some(Watched::State {
        driver: reading,
        stopped,
        ..
    }) = told(&mut watch).await
    else {
        panic!("no state");
    };
    assert_eq!(reading.unwrap().agent, other.to_string());
    assert_eq!(stopped, Some(by.to_string()));
    assert_eq!(told(&mut watch).await, Some(page("reload")));

    machine
        .person("browser.let_drive", one.clone())
        .await
        .unwrap();
    let Some(Watched::State { stopped: None, .. }) = told(&mut watch).await else {
        panic!("still stopped");
    };
    machine
        .by(by, "browser.snapshot", one.clone())
        .await
        .unwrap();

    // A tab no Agent called on has none to stop: nothing changes.
    let own = machine.person("browser.open", json!({})).await.unwrap();
    assert!(own.as_str().unwrap().starts_with("Opened tab 100003."));
    let own = json!({ "tab": 100_003 });
    machine.person("browser.stop", own.clone()).await.unwrap();
    machine
        .person("browser.let_drive", own.clone())
        .await
        .unwrap();
    machine.by(by, "browser.snapshot", own).await.unwrap();

    // A call that runs still when the Person stops its Agent is cut at
    // once: it does not wait for the driver, which here never answers.
    let hang = json!({ "tab": tab, "to": "http://localhost/hang" });
    let (cut, stopped) = tokio::join!(
        machine.by(by, "browser.navigate", hang),
        machine.person("browser.stop", one),
    );
    stopped.unwrap();
    refused(cut, Code::Forbidden, STOPPED);
    // The driver hears that call cancelled, and ends what it began of
    // it, so the tab's turn goes on and nothing follows (#2023).
    let cancelled = machine.cancelled("navigate").await;
    assert_eq!(cancelled["to"], "http://localhost/hang");
}

/// An Agent hands a machine's tab to the Person: no Agent uses it until
/// they hand it back, which answers whose step it was, for their Pane to
/// tell that Agent (ADR 0132, decision 5).
#[tokio::test]
async fn an_agent_hands_a_machine_s_tab_to_the_person_who_hands_it_back() {
    let machine = Machine::new().await;
    machine.settings("[agents]\nscreenshots = true\n");
    let (by, other) = (AgentId::new(), AgentId::new());
    let tab = machine.opened_by(by).await;
    let one = json!({ "tab": tab });
    let mut watch = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    refused(
        machine.person("browser.hand_back", one.clone()).await,
        Code::Conflict,
        "Tab 100001 is not handed over.",
    );
    refused(
        machine
            .person("browser.handoff", json!({ "tab": tab, "why": "Sign in" }))
            .await,
        Code::Conflict,
        "Only an Agent hands a tab over.",
    );

    let hand = json!({ "tab": tab, "why": "  Sign in to GitHub. " });
    assert_eq!(
        machine.by(by, "browser.handoff", hand).await.unwrap(),
        "Handed tab 100001 to your Person. End your turn now: their message says when they \
         are done, and you carry on then."
    );
    let handed = Handed {
        agent: by.to_string(),
        why: "Sign in to GitHub".to_owned(),
    };
    let Some(Watched::State {
        handed: Some(said),
        stopped: None,
        ..
    }) = told(&mut watch).await
    else {
        panic!("not handed");
    };
    assert_eq!(said, handed);
    let asked = machine.asked();
    for (method, params) in each_call(tab) {
        refused(
            machine.by(by, method, params.clone()).await,
            Code::Forbidden,
            "You handed tab 100001 to the Person: \"Sign in to GitHub\". Do not use it until \
             they hand it back: end your turn, and their message says when.",
        );
        refused(
            machine.by(other, method, params).await,
            Code::Forbidden,
            "Tab 100001 is the Person's now, for a step of theirs. Do not use it until they \
             hand it back.",
        );
    }
    assert_eq!(machine.asked(), asked, "the driver heard of none of it");
    // The Person does their step there meanwhile.
    let to = json!({ "tab": tab, "to": "http://localhost/signed-in" });
    machine.person("browser.navigate", to).await.unwrap();
    assert_eq!(
        told(&mut watch).await,
        Some(page("http://localhost/signed-in"))
    );

    assert_eq!(
        machine
            .person("browser.hand_back", one.clone())
            .await
            .unwrap(),
        json!(handed)
    );
    let Some(Watched::State { handed: None, .. }) = told(&mut watch).await else {
        panic!("still handed");
    };
    refused(
        machine.person("browser.hand_back", one.clone()).await,
        Code::Conflict,
        "Tab 100001 is not handed over.",
    );
    for agent in [by, other] {
        machine
            .by(agent, "browser.snapshot", one.clone())
            .await
            .unwrap();
    }
    // Where the Person turned the tools off, nothing is handed over.
    machine.settings("[agents]\nenabled = false\n");
    refused(
        machine
            .by(by, "browser.handoff", json!({ "tab": tab, "why": "Pay" }))
            .await,
        Code::Forbidden,
        "Banda's browser tools are disabled in Settings → Browser.",
    );
}

/// One who only looks watches an Agent's tab, never one handed to a
/// Person: it leaves what they are listed, their watch of it ends, and
/// none begins (#3418; Roma, 2026-12-17), also where they were a member
/// as they began to watch. Their watch changes nothing of the tab.
#[tokio::test]
async fn one_who_only_looks_sees_an_agents_tab_but_not_one_handed_to_a_person() {
    let (machine, person) = Machine::with_a("member").await;
    let by = AgentId::new();
    let tab = machine.opened_by(by).await;
    let (kernel, project) = (&machine.kernel, Some(machine.project));
    let ann = Participant::Person(person);
    let listed = async || {
        let tabs = kernel.call(ann, "browser.tabs", project, None, json!({}));
        tabs.await.unwrap().as_array().unwrap().len()
    };
    let watch = async || {
        let mut watch = kernel
            .stream(ann, "browser.watch", project, phone(tab))
            .await
            .unwrap();
        told(&mut watch).await.unwrap();
        let began = machine
            .heard()
            .into_iter()
            .rfind(|line| line["method"] == "watch");
        (watch, began.unwrap()["params"]["looks"].clone())
    };
    let (mut worked, looks) = watch().await;
    assert_eq!(looks, false, "a member's watch lays the page out");
    let following = kernel.stream(ann, "browser.following", project, Value::Null);
    let mut following = following.await.unwrap();
    let first = next(&mut following).await;
    assert_eq!(first.as_array().map(Vec::len), Some(1), "{first}");

    machine.stands(person, "viewer").await;
    let (mut looked, looks) = watch().await;
    assert_eq!(looks, true, "a viewer's watch changes nothing of the tab");
    assert_eq!(listed().await, 1);
    let hand = json!({ "tab": tab, "why": "Sign in to GitHub" });
    machine.by(by, "browser.handoff", hand).await.unwrap();
    for watch in [&mut worked, &mut looked] {
        let ended = loop {
            match told(watch).await {
                Some(Watched::Ended { why, message }) => break (why, message),
                Some(_) => continue,
                None => panic!("the watch ended unsaid"),
            }
        };
        assert_eq!(
            ended,
            (
                WatchEnd::Closed,
                "Tab 100001 is with a Person for now.".to_owned()
            )
        );
    }
    assert_eq!(listed().await, 0);
    let now = next(&mut following).await;
    assert_eq!(now, json!([]), "{now}");
    let again = kernel
        .stream(ann, "browser.watch", project, phone(tab))
        .await;
    refused(
        again.map(|_| Value::Null),
        Code::Forbidden,
        "Tab 100001 is with a Person for now.",
    );
    // The owner, who works here, sees it and watches it.
    machine.watch(tab).await.unwrap();
}

/// The Person's Pane opens a tab on the machine beside an open window,
/// as an Agent does: the window is asked for none.
#[tokio::test]
async fn the_person_opens_a_tab_on_the_machine_beside_an_open_window_as_an_agent_does() {
    let machine = Machine::new().await;
    let _hear = window(&machine.kernel, machine.owner).await;
    let open = json!({ "url": "http://localhost/a" });
    let opened = machine.person("browser.open", open.clone()).await.unwrap();
    assert_eq!(
        opened,
        "Opened tab 100001. Tab 100001 shows http://localhost/a, titled \"Page\"."
    );
    let heard = machine.heard().pop().unwrap();
    assert_eq!(heard["method"], "open");
    assert_eq!(heard["params"]["url"], "http://localhost/a");
    // It is the Person's: no Agent's step shows on it.
    assert_eq!(heard["params"]["agent"], Value::Null);
    // Its Project's Agents reach it as any machine's tab.
    machine
        .said("browser.snapshot", json!({ "tab": 100_001 }))
        .await;
    let opened = machine.said("browser.open", open).await;
    assert!(opened.starts_with("Opened tab 100002."));
    assert_eq!(machine.asked(), ["open", "where", "snapshot", "open"]);
}

/// `browser_close` closes a machine's tab for everyone, and its watches
/// end; an Agent closes only its Project's, and no window's tab.
#[tokio::test]
async fn a_machine_s_tab_is_closed_for_everyone_by_its_project_s_agent_or_the_person() {
    let machine = Machine::new().await;
    let other = project(&machine.kernel, machine.owner, "Home").await;
    let tab = machine.open("http://localhost/").await;
    let one = json!({ "tab": tab });
    let mut watch = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    let asked = machine.asked();
    refused(
        machine.call_in(other, "browser.close", one.clone()).await,
        Code::NotFound,
        NO_TAB,
    );
    machine.settings("[agents]\nenabled = false\n");
    refused(
        machine.call("browser.close", one.clone()).await,
        Code::Forbidden,
        "Banda's browser tools are disabled in Settings → Browser.",
    );
    assert_eq!(machine.asked(), asked, "the driver heard of none of it");
    machine.settings("");

    assert_eq!(
        machine.said("browser.close", one.clone()).await,
        "Closed tab 100001."
    );
    assert_eq!(
        told(&mut watch).await,
        Some(Watched::Ended {
            why: WatchEnd::Closed,
            message: "Tab 100001 was closed.".to_owned()
        })
    );
    assert_eq!(told(&mut watch).await, None);
    // It is no tab any more: the driver is not asked of it again.
    let asked = machine.asked();
    refused(
        machine.call("browser.close", one.clone()).await,
        Code::NotFound,
        NO_TAB,
    );
    refused(
        machine.call("browser.snapshot", one).await,
        Code::NotFound,
        NO_TAB,
    );
    assert_eq!(machine.asked(), asked);
    // The Person closes one too.
    let tab = machine.open("http://localhost/").await;
    assert_eq!(
        machine
            .person("browser.close", json!({ "tab": tab }))
            .await
            .unwrap(),
        "Closed tab 100002."
    );
    assert_eq!(
        machine.call("browser.tabs", Value::Null).await.unwrap(),
        json!([])
    );

    // A window's tab is the Person's to close there.
    let _window = window(&machine.kernel, machine.owner).await;
    refused(
        machine.call("browser.close", json!({ "tab": 7 })).await,
        Code::Conflict,
        "Tab 7 is in the window: your Person closes it there.",
    );
    refused(
        machine
            .call("browser.close", json!({ "tab": 100_009 }))
            .await,
        Code::NotFound,
        "There is no tab 100009: browser_tabs lists them.",
    );
}

/// A Task that left this machine takes its Agent's tabs with it: the
/// ones that Agent opened close, another Agent's and one it handed to
/// the Person stay (ADR 0150, decision 6).
#[tokio::test]
async fn the_tabs_an_agent_opened_close_as_its_task_leaves_the_machine() {
    let machine = Machine::new().await;
    let (gone, stays) = (AgentId::new(), AgentId::new());
    let first = machine.opened_by(gone).await;
    let other = machine.opened_by(stays).await;
    let second = machine.opened_by(gone).await;
    let handed = machine.opened_by(gone).await;
    let hand = json!({ "tab": handed, "why": "Sign in." });
    machine.by(gone, "browser.handoff", hand).await.unwrap();
    // The other Agent used the first too: it is still the one's that
    // opened it.
    let one = json!({ "tab": first });
    machine
        .by(
            stays,
            "browser.navigate",
            json!({ "tab": first, "to": "http://localhost/a" }),
        )
        .await
        .unwrap();

    let left = json!({ "agent": gone });
    refused(
        machine.by(stays, "browser.left", left.clone()).await,
        Code::Forbidden,
        "Only the Person closes the tabs of a Task that left.",
    );
    assert_eq!(
        machine.person("browser.left", left.clone()).await.unwrap(),
        2
    );
    let listed = machine.person("browser.tabs", Value::Null).await.unwrap();
    let ids: Vec<u64> = (listed.as_array().unwrap().iter())
        .map(|tab| tab["id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [other, handed]);
    refused(
        machine.by(stays, "browser.snapshot", one).await,
        Code::NotFound,
        NO_TAB,
    );
    let _ = second;
    // Asked again, it has none left to close.
    assert_eq!(machine.person("browser.left", left).await.unwrap(), 0);
}

#[tokio::test]
async fn a_tab_the_driver_has_no_more_is_no_machine_s_tab() {
    let machine = Machine::new().await;
    machine.open("http://localhost/").await;
    let gone = json!({ "tab": 100_001, "action": "press", "key": "Gone" });
    refused(
        machine.call("browser.act", gone).await,
        Code::NotFound,
        NO_TAB,
    );
    let asked = machine.asked().len();
    // The engine forgot it: the driver is not asked of it again. What it
    // may be asked meanwhile is its list of tabs, as one closed (#4148).
    let read = machine
        .call("browser.snapshot", json!({ "tab": 100_001 }))
        .await;
    refused(read, Code::NotFound, NO_TAB);
    let since = machine.asked().split_off(asked);
    assert!(since.iter().all(|method| method == "tabs"), "{since:?}");
}

#[tokio::test]
async fn a_driver_that_ends_refuses_what_waited_and_the_next_call_starts_another() {
    let machine = Machine::new().await;
    assert_eq!(machine.open("http://localhost/").await, 100_001);
    assert_eq!(machine.open("http://localhost/").await, 100_002);

    // It ends under an action, which may have been done.
    let die = json!({ "tab": 100_002, "action": "press", "key": "Die" });
    refused(
        machine.call("browser.act", die).await,
        Code::MayHaveRun,
        "Banda's browser stopped before it answered, and its tabs closed with it. What was \
         asked may have been done.",
    );
    // Its tabs went with it.
    let read = machine
        .call("browser.snapshot", json!({ "tab": 100_001 }))
        .await;
    refused(read, Code::NotFound, NO_TAB);
    assert_eq!(
        machine.call("browser.tabs", Value::Null).await.unwrap(),
        json!([])
    );

    // The next tab starts another driver, and no id comes twice.
    assert_eq!(machine.open("http://localhost/die").await, 100_003);
    let started: Vec<Value> = (machine.heard().into_iter())
        .filter(|line| line["started"].is_array())
        .collect();
    assert_eq!(started.len(), 2);
    assert_eq!(started[1]["started"][3], "100003");

    // It ends under a read, which did nothing.
    let read = machine
        .call("browser.snapshot", json!({ "tab": 100_003 }))
        .await;
    refused(
        read,
        Code::Conflict,
        "Banda's browser stopped before it answered, and its tabs closed with it. Open a tab \
         again.",
    );
    assert_eq!(machine.open("http://localhost/").await, 100_004);
}
