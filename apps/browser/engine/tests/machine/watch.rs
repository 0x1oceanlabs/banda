//! Watching frames, following machine tabs, icons and task lifecycle cleanup.

use super::*;

/// The Person's Pane watches a machine's tab: where it is, who drives
/// it, and its frames, each once the one before was acked (ADR 0132,
/// decision 6).
#[tokio::test]
async fn the_person_watches_a_machine_s_tab_and_acks_each_frame() {
    let machine = Machine::new().await;
    let by = AgentId::new();
    let agent = Caller::agent(by, machine.project);
    let open = json!({ "url": "http://localhost/a" });
    (machine.kernel)
        .call(agent.clone(), "browser.open", None, None, open)
        .await
        .unwrap();
    // No setting for Agents stops the Person.
    machine.settings("[agents]\nenabled = false\n");
    let mut watch = machine.watch(100_001).await.unwrap();
    let began = machine.heard().pop().unwrap();
    assert_eq!(began["method"], "watch");
    let id = began["params"]["watch"].as_u64().unwrap() as u32;
    let mut asked = phone(100_001);
    asked["watch"] = json!(id);
    // The owner works here: their watch lays the page out.
    asked["looks"] = json!(false);
    assert_eq!(began["params"], asked);

    assert_eq!(told(&mut watch).await, Some(page("http://localhost/a")));
    let driving = |step: &str| {
        Some(Driving {
            agent: by.to_string(),
            step: step.to_owned(),
            at: None,
        })
    };
    let state = |driver| waits(driver, None, None);
    assert_eq!(
        told(&mut watch).await,
        Some(state(driving("Opening a new tab")))
    );
    let frame = |frame, data: &str, width, height| Watched::Frame {
        watch: id,
        frame,
        data: data.to_owned(),
        width,
        height,
    };
    assert_eq!(told(&mut watch).await, Some(frame(1, "/9j/", 390, 844)));

    // The next frame comes once this one is acked, and not for another's.
    let pending = tokio::time::timeout(std::time::Duration::from_millis(200), watch.recv());
    assert!(pending.await.is_err(), "no frame before the ack");
    machine.drew(100_001, id, 1).await.unwrap();
    assert_eq!(told(&mut watch).await, Some(frame(2, "/9j/2", 2, 1)));
    let acked = machine.heard().pop().unwrap();
    assert_eq!(acked["method"], "watched");
    assert_eq!(
        acked["params"],
        json!({ "tab": 100_001, "watch": id, "frame": 1 })
    );

    // The Agent goes on: the watcher sees its step, then the new address.
    machine.settings("");
    let to = json!({ "tab": 100_001, "to": "http://localhost/b" });
    (machine.kernel)
        .call(agent, "browser.navigate", None, None, to)
        .await
        .unwrap();
    assert_eq!(told(&mut watch).await, Some(state(driving("Going there"))));
    assert_eq!(told(&mut watch).await, Some(page("http://localhost/b")));

    // The tab closes: the watch ends with why, and so does its stream.
    let gone = json!({ "tab": 100_001, "action": "press", "key": "Gone" });
    machine.call("browser.act", gone).await.unwrap_err();
    assert_eq!(
        told(&mut watch).await,
        Some(Watched::Ended {
            why: WatchEnd::Closed,
            message: "Tab 100001 was closed.".to_owned()
        })
    );
    assert_eq!(told(&mut watch).await, None);
    // A watch that ended is not stopped again.
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(!machine.asked().contains(&"unwatch".to_owned()));
}

#[tokio::test]
async fn only_the_person_watches_and_only_a_machine_s_tab_of_the_project() {
    let machine = Machine::new().await;
    machine.open("http://localhost/").await;
    let asked = machine.asked();

    // An Agent has its pictures.
    let agents = (machine.kernel)
        .stream(
            agent(machine.project),
            "browser.watch",
            None,
            phone(100_001),
        )
        .await;
    let refused_as = |watch: Result<Stream, Refusal>, code, message: &str| {
        let refused = watch.unwrap_err();
        assert_eq!((refused.code, refused.message.as_str()), (code, message));
    };
    refused_as(
        agents,
        Code::Forbidden,
        "Only your Person watches a tab. browser_screenshot shows you its page.",
    );
    let acked = (machine.kernel)
        .call(
            agent(machine.project),
            "browser.watched",
            None,
            None,
            json!({ "tab": 100_001, "watch": 1, "frame": 1 }),
        )
        .await;
    refused(
        acked,
        Code::Forbidden,
        "Only your Person watches a tab. browser_screenshot shows you its page.",
    );

    // Another Project's tab is no tab, and so is one there is not.
    let other = project(&machine.kernel, machine.owner, "Other").await;
    refused_as(
        machine.watch_in(other, 100_001).await,
        Code::NotFound,
        NO_TAB,
    );
    refused_as(
        machine.watch(100_009).await,
        Code::NotFound,
        "There is no tab 100009: browser_tabs lists them.",
    );
    refused_as(
        machine.watch(7).await,
        Code::NotFound,
        "There is no tab 7: browser_tabs lists them.",
    );
    // A Pane has a size.
    let person = Participant::Person(machine.owner);
    let flat = json!({ "tab": 100_001, "width": 390, "height": 0, "scale": 3 });
    let sizeless = (machine.kernel)
        .stream(person, "browser.watch", Some(machine.project), flat)
        .await;
    refused_as(
        sizeless,
        Code::Invalid,
        "A watch names its Pane's width and height, in CSS pixels, and its screen's scale.",
    );

    // A window's tab shows itself.
    let _window = window(&machine.kernel, machine.owner).await;
    refused_as(
        machine.watch(7).await,
        Code::Conflict,
        "Tab 7 is in the window: it shows itself.",
    );
    refused_as(
        machine.watch(100_009).await,
        Code::NotFound,
        "There is no tab 100009: browser_tabs lists them.",
    );
    assert_eq!(machine.asked(), asked, "the driver heard of none of it");
}

/// A Pane that goes drops its stream: the driver is told, so its
/// screencast stops with its last watcher.
#[tokio::test]
async fn a_watch_whose_stream_is_dropped_stops_in_the_driver() {
    let machine = Machine::new().await;
    machine.open("http://localhost/").await;
    // One that never read a thing, and one that waits for a frame.
    let unread = machine.watch(100_001).await.unwrap();
    let mut read = machine.watch(100_001).await.unwrap();
    for _ in 0..3 {
        told(&mut read).await.unwrap();
    }
    let ids: Vec<Value> = (machine.heard().iter())
        .filter(|line| line["method"] == "watch")
        .map(|line| line["params"]["watch"].clone())
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    drop(unread);
    machine.asked_times("unwatch", 1).await;
    drop(read);
    machine.asked_times("unwatch", 2).await;
    let stopped: Vec<Value> = (machine.heard().iter())
        .filter(|line| line["method"] == "unwatch")
        .map(|line| line["params"]["watch"].clone())
        .collect();
    assert_eq!(stopped, ids);
}

#[tokio::test]
async fn a_driver_that_ends_ends_its_watches() {
    let machine = Machine::new().await;
    machine.open("http://localhost/").await;
    let mut watch = machine.watch(100_001).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    let die = json!({ "tab": 100_001, "action": "press", "key": "Die" });
    machine.call("browser.act", die).await.unwrap_err();
    assert_eq!(
        told(&mut watch).await,
        Some(Watched::Ended {
            why: WatchEnd::Stopped,
            message: "Banda's browser stopped, and its tabs closed with it.".to_owned()
        })
    );
    assert_eq!(told(&mut watch).await, None);
    // Its tabs went with it: there is none to watch.
    assert_eq!(machine.watch(100_001).await.unwrap_err().message, NO_TAB);
}

/// The watcher sees that the tab's Agent waits for the Person's say on
/// the page's site, until they answer in its Task.
#[tokio::test]
async fn a_watch_says_the_site_its_agent_asks_for() {
    let machine = with_tasks().await;
    let tab = machine.open("http://localhost/").await;
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    let mut watch = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    // The page comes to a site with no rule, as a redirect takes it
    // there, which asks nothing yet.
    let caller = Caller::agent(by, machine.project).in_thread(thread);
    let to = json!({ "tab": tab, "to": "https://gist.github.com/b" });
    machine.settings("[agents.sites]\n\"github.com\" = \"allow\"\n");
    (machine.kernel)
        .call(caller, "browser.navigate", None, None, to)
        .await
        .unwrap();
    machine.settings("");
    let driver = Some(Driving {
        agent: by.to_string(),
        step: "Going there".to_owned(),
        at: None,
    });
    let asked_id = std::cell::RefCell::new(String::new());
    let state = |asks: Option<&str>| {
        Some(Watched::State {
            driver: driver.clone(),
            asks: asks.map(str::to_owned),
            // Its Question in the Task, for a Pane to answer it there.
            question: asks.map(|_| {
                Box::new(Question {
                    thread: thread.to_string(),
                    ask: asked_id.borrow().clone(),
                })
            }),
            stopped: None,
            handed: None,
            dialog: None,
            chooser: None,
            watch: None,
            given: Vec::new(),
        })
    };
    assert_eq!(told(&mut watch).await, state(None));
    assert_eq!(
        told(&mut watch).await,
        Some(page("https://gist.github.com/b"))
    );
    // Its read asks in its Task.
    machine.reads(by, thread, tab).await.unwrap_err();
    let id = machine.facts("browser.asked").await[0].payload["ask"].clone();
    id.as_str().unwrap().clone_into(&mut asked_id.borrow_mut());
    assert_eq!(told(&mut watch).await, state(Some("github.com")));
    // A watcher that comes now hears it with the rest.
    let mut late = machine.watch(tab).await.unwrap();
    assert_eq!(
        told(&mut late).await,
        Some(page("https://gist.github.com/b"))
    );
    assert_eq!(told(&mut late).await, state(Some("github.com")));
    // The Person answers: it asks no more.
    (machine.says("question.answered", thread, &id, Some("once"))).await;
    assert_eq!(told(&mut watch).await, state(None));
}

/// A tab the Person lent from their window, on a site its Agent's Task
/// asks them for, is in what they follow, with that Question, for its
/// pill to show as a machine's tab's does; their answer, there or in the
/// Task, closes it (#3027).
#[tokio::test]
async fn the_person_follows_a_lent_tab_s_question_until_they_answer() {
    let machine = with_tasks().await;
    let (kernel, owner) = (&machine.kernel, machine.owner);
    let mut following = machine.follow().await;
    assert_eq!(listed(&mut following).await, json!([]));
    let mut hear = window(kernel, owner).await;

    // An Agent reads the lent tab 7, on a site it has no rule for: its
    // Task asks, and the Person's list says so of the tab.
    let (by, thread) = (AgentId::new(), uuid::Uuid::now_v7());
    let caller = Caller::agent(by, machine.project).in_thread(thread);
    read_lent(kernel, owner, &mut hear, &caller, "https://gitlab.com/x").await;
    let [question] = &machine.facts("browser.asked").await[..] else {
        panic!("one Question is asked");
    };
    let ask = question.payload["ask"].clone();
    let lent = |site: &str, ask: &Value| {
        json!([{
            "id": 7, "url": "", "title": "", "driven": false, "lent": true,
            "place": "window", "driving": { "agent": by, "step": "" },
            "asks": site, "question": { "thread": thread, "ask": ask },
        }])
    };
    assert_eq!(listed(&mut following).await, lent("gitlab.com", &ask));

    // The tab went on to another site, and the Agent reads it again: of
    // the two Questions, the tab's list says the newer.
    read_lent(kernel, owner, &mut hear, &caller, "https://github.com/y").await;
    let [_, newer] = &machine.facts("browser.asked").await[..] else {
        panic!("two Questions are asked");
    };
    let newer = newer.payload["ask"].clone();
    assert_eq!(listed(&mut following).await, lent("github.com", &newer));

    // The Person answers each: the tab asks no more.
    (machine.says("question.answered", thread, &newer, Some("once"))).await;
    assert_eq!(listed(&mut following).await, lent("gitlab.com", &ask));
    (machine.says("question.answered", thread, &ask, Some("once"))).await;
    assert_eq!(listed(&mut following).await, json!([]));
}

/// The Person's Pane follows the Project's machine tabs: the whole list,
/// first at once and then as it changes, with who drives each tab and
/// who waits there, and with no watch of any (ADR 0132; #2030).
#[tokio::test]
async fn the_person_follows_the_project_s_machine_tabs_as_they_change() {
    let machine = Machine::new().await;
    let other = project(&machine.kernel, machine.owner, "Home").await;
    let mut following = machine.follow().await;
    let mut others = machine.follow_in(other).await;
    assert_eq!(listed(&mut following).await, json!([]));
    assert_eq!(listed(&mut others).await, json!([]));
    quiet(&mut following).await;
    assert!(machine.heard().is_empty(), "following starts no driver");

    // An Agent opens a tab: it shows, with that Agent and its step.
    let by = AgentId::new();
    let tab = machine.opened_by(by).await;
    let one = json!({ "tab": tab });
    let at = |step: &str, more: Value| json!([followed(tab, "http://localhost/", by, step, more)]);
    let opened = at("Opening a new tab", json!({}));
    assert_eq!(listed(&mut following).await, opened);
    // The Person's own list says as much, and an Agent's nothing of it.
    assert_eq!(
        machine.person("browser.tabs", Value::Null).await.unwrap(),
        opened
    );
    let plain = json!([{ "id": tab, "url": "http://localhost/", "title": "Page", "driven": false, "lent": false, "place": "machine" }]);
    assert_eq!(
        machine.by(by, "browser.tabs", Value::Null).await.unwrap(),
        plain
    );
    quiet(&mut following).await;

    // Its next step, and where the page went.
    let to = json!({ "tab": tab, "to": "http://localhost/b" });
    machine.by(by, "browser.navigate", to).await.unwrap();
    let there = |more: Value| json!([followed(tab, "http://localhost/b", by, "Going there", more)]);
    assert_eq!(listed(&mut following).await, there(json!({})));
    // A call that changes nothing a list says is not said.
    machine
        .by(by, "browser.snapshot", one.clone())
        .await
        .unwrap();
    quiet(&mut following).await;

    // The Person stops that Agent, and lets it drive again.
    machine.person("browser.stop", one.clone()).await.unwrap();
    assert_eq!(
        listed(&mut following).await,
        there(json!({ "stopped": by }))
    );
    // An Agent's list says nothing of it still.
    let agents = machine.call("browser.tabs", Value::Null).await.unwrap();
    assert_eq!(agents[0].as_object().unwrap().len(), 6, "{agents}");
    (machine.person("browser.let_drive", one.clone()).await).unwrap();
    assert_eq!(listed(&mut following).await, there(json!({})));

    // The Agent hands the tab over, and the Person hands it back.
    let hand = json!({ "tab": tab, "why": "Sign in to GitHub" });
    machine.by(by, "browser.handoff", hand).await.unwrap();
    let handed = json!({ "handed": { "agent": by, "why": "Sign in to GitHub" } });
    assert_eq!(listed(&mut following).await, there(handed));
    (machine.person("browser.hand_back", one.clone()).await).unwrap();
    assert_eq!(listed(&mut following).await, there(json!({})));

    // One who comes now hears the list as it is.
    let mut late = machine.follow().await;
    assert_eq!(listed(&mut late).await, there(json!({})));
    drop(late);

    // A closed tab goes.
    machine.person("browser.close", one).await.unwrap();
    assert_eq!(listed(&mut following).await, json!([]));
    quiet(&mut following).await;
    // Another Project's list had none of it.
    quiet(&mut others).await;
    assert!(!machine.asked().contains(&"watch".to_owned()));
}

/// A tab its page closes is forgotten as it goes, with no call on it:
/// the Person's word there is refused as of no tab (#2023).
#[tokio::test]
async fn a_tab_that_closes_by_itself_is_forgotten_as_it_goes() {
    let machine = with_tasks().await;
    let tab = machine.open("http://localhost/").await;
    let lets = || machine.person("browser.let_drive", json!({ "tab": tab }));
    lets().await.unwrap();
    let closes = json!({ "tab": tab, "action": "press", "key": "Closes" });
    machine.call("browser.act", closes).await.unwrap();
    for _ in 0..500 {
        match lets().await {
            Ok(_) => tokio::time::sleep(std::time::Duration::from_millis(10)).await,
            refusal => return refused(refusal, Code::NotFound, NO_TAB),
        }
    }
    panic!("the tab that closed is kept still");
}

/// A Task deleted or archived closes the machine's tabs its Agent opened,
/// and one it handed to the Person stays theirs; a turn that ends, and a
/// new one that begins, close none, and the page stays where it was
/// (#2764).
#[tokio::test]
async fn a_task_deleted_or_archived_closes_its_tabs_and_a_turn_s_end_closes_none() {
    let machine = with_tasks().await;
    let machine = &machine;
    let person = Participant::Person(machine.owner);
    let open = |by: AgentId, thread: uuid::Uuid| async move {
        let caller = Caller::agent(by, machine.project).in_thread(thread);
        let page = json!({ "url": "http://localhost:9/page" });
        let said = (machine.kernel).call(caller, "browser.open", None, None, page);
        let said = said.await.unwrap();
        let id = said.as_str().unwrap().strip_prefix("Opened tab ").unwrap();
        id.split_once('.').unwrap().0.parse::<u64>().unwrap()
    };
    let listed = || async move {
        let list = (machine.kernel).call(
            person,
            "browser.tabs",
            Some(machine.project),
            None,
            Value::Null,
        );
        let list = list.await.unwrap();
        let ids = list
            .as_array()
            .unwrap()
            .iter()
            .map(|tab| tab["id"].as_u64().unwrap());
        ids.collect::<Vec<_>>()
    };
    let until = |wanted: Vec<u64>| async move {
        for _ in 0..500 {
            if listed().await == wanted {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the tabs were never {wanted:?}, but {:?}", listed().await);
    };
    let (one, two) = (
        (AgentId::new(), uuid::Uuid::now_v7()),
        (AgentId::new(), uuid::Uuid::now_v7()),
    );
    let first = open(one.0, one.1).await;
    let (second, handed) = (open(two.0, two.1).await, open(two.0, two.1).await);
    let caller = Caller::agent(two.0, machine.project).in_thread(two.1);
    let hand = json!({ "tab": handed, "why": "Sign in" });
    (machine.kernel)
        .call(caller, "browser.handoff", None, None, hand)
        .await
        .unwrap();

    // A turn ends and a new one begins: the tab and its page stay.
    machine.says("turn.ended", one.1, &Value::Null, None).await;
    machine
        .says("turn.started", one.1, &Value::Null, None)
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(listed().await, vec![first, second, handed]);
    let page = machine.reads(one.0, one.1, first).await.unwrap();
    assert!(
        page.as_str().unwrap().contains("localhost:9/page"),
        "{page}"
    );

    machine
        .says("thread.deleted", one.1, &Value::Null, None)
        .await;
    until(vec![second, handed]).await;
    machine
        .says("thread.archived", two.1, &Value::Null, None)
        .await;
    until(vec![handed]).await;
}

/// The Person's list says of a tab whether the Agent that drives it is in
/// it now, as its own call came there last: an Agent that goes to another
/// tab leaves it, and is in none once its tab closes. It says it of
/// each tab an Agent drove, false where it left (#4268). An Agent's
/// list says it of none (#4257).
#[tokio::test]
async fn the_person_s_list_says_the_tab_an_agent_is_in_now() {
    let machine = Machine::new().await;
    let (by, other) = (AgentId::new(), AgentId::new());
    let (a, b) = (machine.opened_by(by).await, machine.opened_by(by).await);
    let elsewhere = machine.opened_by(other).await;
    let mut following = machine.follow().await;
    let here = async |following: &mut Stream, wanted: Vec<u64>| loop {
        let list = listed(following).await;
        let tabs = list.as_array().unwrap().iter();
        // Said of each machine's tab an Agent drove, false where it left
        // (#4268).
        let said = (tabs.clone())
            .filter(|tab| tab["place"] == json!("machine"))
            .all(|tab| tab.get("here").is_some() == tab.get("driving").is_some());
        let here: Vec<u64> = (tabs.filter(|tab| tab["here"] == json!(true)))
            .map(|tab| tab["id"].as_u64().unwrap())
            .collect();
        if here == wanted && said {
            return;
        }
    };
    let go = async |agent, tab: u64| {
        let to = json!({ "tab": tab, "to": "http://localhost/b" });
        machine.by(agent, "browser.navigate", to).await.unwrap();
    };
    here(&mut following, vec![b, elsewhere]).await;
    go(by, a).await;
    here(&mut following, vec![a, elsewhere]).await;
    let tabs = machine.by(by, "browser.tabs", Value::Null).await.unwrap();
    assert!(
        tabs.as_array()
            .unwrap()
            .iter()
            .all(|tab| tab.get("here").is_none())
    );
    go(other, a).await;
    here(&mut following, vec![a]).await;
    go(by, b).await;
    here(&mut following, vec![a, b]).await;
    (machine.by(by, "browser.close", json!({ "tab": b })))
        .await
        .unwrap();
    here(&mut following, vec![a]).await;
    // Who drives `a` now goes elsewhere: no Agent drives it from there.
    go(other, elsewhere).await;
    here(&mut following, vec![elsewhere]).await;
}

/// The Person's list says a machine's tab's page icon, as the driver
/// lists it; an Agent's list says none (#4343).
#[tokio::test]
async fn the_person_s_list_says_a_tab_s_icon() {
    let machine = Machine::new().await;
    let by = AgentId::new();
    let tab = machine.opened_by(by).await;
    let to = json!({ "tab": tab, "to": "http://localhost/iconed" });
    machine.by(by, "browser.navigate", to).await.unwrap();
    let icon = json!("data:image/png;base64,aWNvbg==");
    let listed = machine.person("browser.tabs", Value::Null).await.unwrap();
    assert_eq!(listed[0]["icon"], icon);
    let tabs = machine.by(by, "browser.tabs", Value::Null).await.unwrap();
    assert!(tabs[0].get("icon").is_none());
}

/// A stream asked `once` says each page icon once: the lists after it
/// carry its key alone, and a new stream says it again. One asked
/// nothing says it in each list (#4349).
#[tokio::test]
async fn a_stream_asked_once_says_each_icon_once() {
    let machine = Machine::new().await;
    let by = AgentId::new();
    let tab = machine.opened_by(by).await;
    let icon = json!("data:image/png;base64,aWNvbg==");
    let go = async |path: &str| {
        let to = json!({ "tab": tab, "to": format!("http://localhost/{path}") });
        machine.by(by, "browser.navigate", to).await.unwrap();
    };
    // The first list said at `path`'s address.
    let at = async |following: &mut Stream, path: &str| loop {
        let list = listed(following).await;
        if list[0]["url"]
            .as_str()
            .is_some_and(|url| url.ends_with(path))
        {
            return list;
        }
    };
    go("iconed").await;
    let mut once = machine
        .follow_as(machine.project, json!({ "once": true }))
        .await;
    let mut each = machine.follow().await;
    let first = at(&mut once, "iconed").await;
    assert_eq!(first[0]["icon"], icon);
    let key = first[0]["icon_key"].clone();
    assert!(key.is_string(), "{first}");
    let full = at(&mut each, "iconed").await;
    assert_eq!(full[0]["icon"], icon);
    assert!(full[0].get("icon_key").is_none(), "{full}");
    // The same icon at another address: its key alone, where asked once.
    go("iconed/again").await;
    let later = at(&mut once, "again").await;
    assert_eq!(later[0]["icon_key"], key);
    assert!(later[0].get("icon").is_none(), "{later}");
    assert_eq!(at(&mut each, "again").await[0]["icon"], icon);
    // A key no tab shows is forgotten: its icon is said again.
    go("plain").await;
    let plain = at(&mut once, "plain").await;
    assert!(plain[0].get("icon_key").is_none(), "{plain}");
    go("iconed").await;
    assert_eq!(at(&mut once, "iconed").await[0]["icon"], icon);
    // A new stream has heard none.
    let mut anew = machine
        .follow_as(machine.project, json!({ "once": true }))
        .await;
    assert_eq!(listed(&mut anew).await[0]["icon"], icon);
}

/// A driver that ends took its tabs with it: the list is empty, and it
/// says the next driver's tabs.
#[tokio::test]
async fn following_outlives_a_driver_that_ends() {
    let machine = Machine::new().await;
    let by = AgentId::new();
    let tab = machine.opened_by(by).await;
    let mut following = machine.follow().await;
    let list = listed(&mut following).await;
    assert_eq!(list[0]["driving"]["agent"], json!(by));
    let die = json!({ "tab": tab, "action": "press", "key": "Die" });
    machine.call("browser.act", die).await.unwrap_err();
    assert_eq!(listed(&mut following).await, json!([]));
    let next = machine.opened_by(by).await;
    let list = listed(&mut following).await;
    assert_eq!(list[0]["id"], json!(next));
    quiet(&mut following).await;
}

/// An Agent lists its Project's tabs, and follows none.
#[tokio::test]
async fn only_the_person_follows_the_machine_s_tabs() {
    let machine = Machine::new().await;
    let agents = (machine.kernel)
        .stream(
            agent(machine.project),
            "browser.following",
            None,
            Value::Null,
        )
        .await;
    let refused = agents.unwrap_err();
    assert_eq!(
        (refused.code, refused.message.as_str()),
        (
            Code::Forbidden,
            "Only your Person follows a Project's tabs. browser_tabs lists them for you."
        )
    );
}
