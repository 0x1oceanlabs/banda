//! Opening machine tabs, ad blocking, tab IDs, project isolation and site switches.

use super::*;

#[tokio::test]
async fn with_no_window_a_tab_opens_on_the_machine_and_its_calls_ask_the_driver() {
    let machine = Machine::new().await;
    let tabs = machine.call("browser.tabs", Value::Null).await.unwrap();
    assert_eq!(tabs, json!([]));
    assert!(machine.heard().is_empty(), "a list starts no driver");

    let by = AgentId::new();
    let opened = (machine.kernel)
        .call(
            Caller::agent(by, machine.project),
            "browser.open",
            None,
            None,
            json!({ "url": "http://localhost:5173/a" }),
        )
        .await
        .unwrap();
    assert_eq!(
        opened,
        "Opened tab 100001. Tab 100001 shows http://localhost:5173/a, titled \"Page\"."
    );
    let heard = machine.heard();
    assert_eq!(
        heard[0],
        json!({ "started": ["--chromium", CHROMIUM, "--first-tab", "100001"], "electron": null })
    );
    assert_eq!(heard[1]["method"], "open");
    let params = &heard[1]["params"];
    assert_eq!(params["url"], "http://localhost:5173/a");
    assert_eq!(params["by"], json!(by));
    // The Project's own profile, under its data on this machine.
    let profile = Path::new(params["profile"].as_str().unwrap());
    assert!(profile.ends_with("browser/profile"), "{profile:?}");
    assert!(
        profile
            .to_string_lossy()
            .contains(&machine.project.to_string()),
        "{profile:?}"
    );
    assert!(Path::new(params["downloads"].as_str().unwrap()).is_absolute());

    // Every later call on the tab asks the driver, and answers as a
    // window's tab does.
    let tab = json!({ "tab": 100_001 });
    let said = machine.said("browser.snapshot", tab.clone()).await;
    assert!(said.starts_with("Page: http://localhost:5173/a\nTitle: Page\n"));
    assert!(said.ends_with("- button \"Go\" [ref=e2]"));
    let to = json!({ "tab": 100_001, "to": "http://localhost:5173/b" });
    assert_eq!(
        machine.said("browser.navigate", to).await,
        "Went to the address. Tab 100001 shows http://localhost:5173/b, titled \"Page\"."
    );
    let click = json!({ "tab": 100_001, "action": "click", "ref": "e2" });
    assert_eq!(machine.said("browser.act", click).await, "Clicked e2.");
    let wait = json!({ "tab": 100_001, "text": "Done", "seconds": 600 });
    assert_eq!(
        machine.said("browser.wait_for", wait).await,
        "The page shows \"Done\". Tab 100001 shows http://localhost:5173/b, titled \"Page\"."
    );
    let waited = machine.heard().pop().unwrap();
    assert_eq!(waited["params"]["seconds"], 60);
    // A blank tab is the next one.
    assert_eq!(
        machine.said("browser.open", json!({})).await,
        "Opened tab 100002. Tab 100002 shows about:blank, titled \"Page\"."
    );
    assert_eq!(
        machine.call("browser.tabs", Value::Null).await.unwrap(),
        json!([
            { "id": 100_001, "url": "http://localhost:5173/b", "title": "Page", "driven": false, "lent": false, "place": "machine" },
            { "id": 100_002, "url": "about:blank", "title": "Page", "driven": false, "lent": false, "place": "machine" },
        ])
    );
    // One driver did it all.
    let starts = machine
        .heard()
        .iter()
        .filter(|line| line["started"].is_array())
        .count();
    assert_eq!(starts, 1);
}

/// An Agents' tab blocks ads and trackers by the machine's `blocker`, the
/// Person's one switch (ADR 0132, decision 4), said with each tab the
/// driver opens. `agents.blocker` turns it off, and never on (#2068).
#[tokio::test]
async fn an_agents_tab_blocks_ads_as_the_persons_switch_says_unless_its_own_is_off() {
    let machine = Machine::new().await;
    for (file, blocks) in [
        ("", true),
        ("[agents]\nblocker = false\n", false),
        ("blocker = false\n", false),
        ("blocker = false\n[agents]\nblocker = true\n", false),
    ] {
        machine.settings(file);
        machine.call("browser.open", json!({})).await.unwrap();
        let mut heard = machine.heard().into_iter();
        let open = heard.rfind(|line| line["method"] == "open").unwrap();
        assert_eq!(open["params"]["blocker"], blocks, "{file:?}");
    }
}

#[tokio::test]
async fn an_engine_started_again_gives_no_tab_id_it_gave_before() {
    let before = Machine::new().await;
    assert_eq!(before.open("http://localhost/").await, 100001);
    assert_eq!(before.open("http://localhost/").await, 100002);
    // The engine starts again: its tabs went with its driver, and the
    // count of their ids stayed.
    let counted = before.root.path().join("tabs-given");
    let again = tempfile::tempdir().unwrap();
    let after = Machine::counting(again, node(), counted).await;
    assert_eq!(after.open("http://localhost/").await, 100003);
    refused(
        after
            .call("browser.snapshot", json!({ "tab": 100001 }))
            .await,
        Code::NotFound,
        NO_TAB,
    );
}

#[tokio::test]
async fn with_a_window_an_agent_s_tab_opens_on_the_machine_and_each_tab_is_asked_where_it_is() {
    let machine = Machine::new().await;
    let (kernel, project) = (&machine.kernel, machine.project);
    assert_eq!(machine.open("http://localhost/").await, 100_001);

    // A window opens: an Agent's next tab is the machine's all the same
    // (slice 4), and the window is asked for none.
    let mut hear = window(kernel, machine.owner).await;
    assert_eq!(
        machine.said("browser.open", json!({})).await,
        "Opened tab 100002. Tab 100002 shows about:blank, titled \"Page\"."
    );
    assert_eq!(machine.asked(), ["open", "open"]);

    // The machine's tab is the driver's still, and the window's its own.
    let said = machine
        .said("browser.snapshot", json!({ "tab": 100_001 }))
        .await;
    assert!(said.starts_with("Page: http://localhost/\n"));
    let reading = ask(kernel, project, "browser.snapshot", json!({ "tab": 9 }));
    let asked = crate::heard(&mut hear, kernel, machine.owner).await;
    assert_eq!(asked["method"], "browser.snapshot");
    let read = crate::ReadTab {
        url: "http://localhost:5173/".into(),
        ..crate::read("Example", "- main".into(), Vec::new())
    };
    answer(kernel, machine.owner, &asked, json!(read)).await;
    let said = reading.await.unwrap().unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Page: http://localhost:5173/\n")
    );

    // The list has both: the window's first.
    let listing = ask(kernel, project, "browser.tabs", Value::Null);
    let asked = hear.recv().await.unwrap();
    assert_eq!(asked["method"], "browser.tabs");
    // A window that says nothing of where its tabs are means its own.
    let mut theirs = json!({ "id": 7, "url": "https://example.com/", "title": "Example", "driven": true, "lent": true });
    answer(kernel, machine.owner, &asked, json!([theirs])).await;
    theirs["place"] = json!("window");
    let ours = json!({ "id": 100_001, "url": "http://localhost/", "title": "Page", "driven": false, "lent": false, "place": "machine" });
    let blank = json!({ "id": 100_002, "url": "about:blank", "title": "Page", "driven": false, "lent": false, "place": "machine" });
    assert_eq!(
        listing.await.unwrap().unwrap(),
        json!([theirs, ours, blank])
    );

    // The window closed: its tabs went with it, the machine's did not.
    drop(hear);
    refused(
        machine.call("browser.snapshot", json!({ "tab": 9 })).await,
        Code::NotFound,
        "There is no tab 9: browser_tabs lists them.",
    );
    assert_eq!(
        machine.call("browser.tabs", Value::Null).await.unwrap(),
        json!([ours, blank])
    );
}

#[tokio::test]
async fn an_agent_reaches_only_its_own_project_s_tabs_on_the_machine() {
    let machine = Machine::new().await;
    let other = project(&machine.kernel, machine.owner, "Home").await;
    assert_eq!(machine.open("http://localhost/").await, 100_001);
    let asked = machine.asked();

    let tab = json!({ "tab": 100_001 });
    for (method, params) in [
        ("browser.snapshot", tab.clone()),
        ("browser.screenshot", tab.clone()),
        (
            "browser.navigate",
            json!({ "tab": 100_001, "to": "reload" }),
        ),
        (
            "browser.act",
            json!({ "tab": 100_001, "action": "click", "ref": "e2" }),
        ),
        (
            "browser.wait_for",
            json!({ "tab": 100_001, "text": "Done" }),
        ),
        (
            "browser.handoff",
            json!({ "tab": 100_001, "why": "Sign in" }),
        ),
    ] {
        let answer = machine.call_in(other, method, params).await;
        refused(answer, Code::NotFound, NO_TAB);
    }
    let theirs = machine.call_in(other, "browser.tabs", Value::Null).await;
    assert_eq!(theirs.unwrap(), json!([]));
    // The driver heard of none of it but the list, of the other profile.
    let heard = machine.heard();
    assert_eq!(machine.asked()[asked.len()..], ["tabs"]);
    let listed = heard.last().unwrap()["params"]["profile"].as_str().unwrap();
    assert!(listed.contains(&other.to_string()), "{listed}");

    // Its own tab is another one, in a profile of its own.
    let opened = machine.call_in(other, "browser.open", json!({})).await;
    assert!(
        opened
            .unwrap()
            .as_str()
            .unwrap()
            .starts_with("Opened tab 100002.")
    );
    refused(
        machine
            .call("browser.snapshot", json!({ "tab": 100_002 }))
            .await,
        Code::NotFound,
        "There is no tab 100002: browser_tabs lists them.",
    );
}

#[tokio::test]
async fn a_tab_a_page_opens_is_its_project_s_too() {
    let machine = Machine::new().await;
    let other = project(&machine.kernel, machine.owner, "Home").await;
    machine.open("http://localhost/").await;
    let click = json!({ "tab": 100_001, "action": "click", "ref": "popup" });
    assert_eq!(
        machine.said("browser.act", click).await,
        "Clicked popup. It opened tab 100002, at https://popup.test/."
    );
    let to = json!({ "tab": 100_002, "to": "http://localhost/next" });
    refused(
        machine.call_in(other, "browser.navigate", to.clone()).await,
        Code::NotFound,
        "There is no tab 100002: browser_tabs lists them.",
    );
    assert!(
        machine
            .said("browser.navigate", to)
            .await
            .starts_with("Went to the address.")
    );
}

#[tokio::test]
async fn the_person_s_switches_hold_for_a_machine_s_tab() {
    let machine = Machine::new().await;
    machine.open("http://localhost/").await;
    let tab = json!({ "tab": 100_001 });

    // Pictures are off until the Person turns them on.
    let no_pictures = "Page screenshots are disabled. The Person can enable agents.screenshots in Settings → Browser.";
    refused(
        machine.call("browser.screenshot", tab.clone()).await,
        Code::Forbidden,
        no_pictures,
    );
    assert_eq!(machine.asked(), ["open"], "the driver took none");
    machine.settings("[agents]\nscreenshots = true\n");
    assert_eq!(
        machine
            .call("browser.screenshot", tab.clone())
            .await
            .unwrap(),
        json!({ "tab": 100_001, "url": "http://localhost/", "title": "Page", "width": 2, "height": 1, "pictures": [{ "mime": "image/jpeg", "data": "/9j/" }] })
    );

    // Turned off, the tools refuse the next call, on a tab open already.
    machine.settings("[agents]\nenabled = false\nscreenshots = true\n");
    let asked = machine.asked();
    let off = "Banda's browser tools are disabled in Settings → Browser.";
    for (method, params) in [
        ("browser.tabs", Value::Null),
        ("browser.open", json!({})),
        ("browser.snapshot", tab.clone()),
        ("browser.screenshot", tab.clone()),
        ("browser.navigate", json!({ "tab": 100_001, "to": "back" })),
        (
            "browser.act",
            json!({ "tab": 100_001, "action": "hover", "ref": "e2" }),
        ),
        ("browser.wait_for", json!({ "tab": 100_001, "ref": "e2" })),
    ] {
        refused(machine.call(method, params).await, Code::Forbidden, off);
    }
    assert_eq!(machine.asked(), asked, "the driver heard of none of it");
}

#[tokio::test]
async fn an_agent_uses_a_site_on_the_machine_only_once_its_person_allows_it() {
    let machine = Machine::new().await;
    machine.settings("[agents]\nscreenshots = true\n");
    // An address on a site with no rule loads nothing before the
    // Person's yes (ADR 0029, decision 7, B, as amended on 2026-12-09):
    // with no Task to ask in, the tab opens blank and the call is refused.
    let not_loaded = |tab: &str, url: &str, site: &str| {
        format!(
            "Tab 100001 {tab}: {url} is on {site}, which you may not use yet. Your Person \
             allows it in Settings → Browser, or with `banda settings set browser.toml \
             'agents.sites.\"{site}\"' allow`: tell them why you need it."
        )
    };
    let open = json!({ "url": "https://docs.example.com/a" });
    let not_open = not_loaded(
        "opened with nothing in it",
        "https://docs.example.com/a",
        "example.com",
    );
    refused(
        machine.call("browser.open", open).await,
        Code::Forbidden,
        &not_open,
    );
    let opened = machine
        .heard()
        .into_iter()
        .find(|line| line["method"] == "open");
    assert_eq!(
        opened.unwrap()["params"].get("url"),
        None,
        "it opened blank"
    );
    let to = json!({ "tab": 100_001, "to": "https://gist.github.com/b" });
    let not_gone = not_loaded(
        "stays where it is",
        "https://gist.github.com/b",
        "github.com",
    );
    refused(
        machine.call("browser.navigate", to.clone()).await,
        Code::Forbidden,
        &not_gone,
    );
    // A page can still come to a site with no rule by itself, as a
    // redirect takes it there: then each read and action asks.
    machine.settings("[agents]\nscreenshots = true\n[agents.sites]\n\"github.com\" = \"allow\"\n");
    machine.said("browser.navigate", to).await;
    machine.settings("[agents]\nscreenshots = true\n");

    let tab = json!({ "tab": 100_001 });
    let each = || {
        [
            ("browser.snapshot", tab.clone()),
            ("browser.screenshot", tab.clone()),
            (
                "browser.act",
                json!({ "tab": 100_001, "action": "click", "ref": "e2" }),
            ),
            (
                "browser.act",
                json!({ "tab": 100_001, "action": "dialog_accept", "dialog": "d1" }),
            ),
            (
                "browser.wait_for",
                json!({ "tab": 100_001, "text": "Done" }),
            ),
        ]
    };
    let not_yet = "Tab 100001 is on github.com, which you may not use yet. Your Person allows it \
                   in Settings → Browser, or with `banda settings set browser.toml \
                   'agents.sites.\"github.com\"' allow`: tell them why you need it.";
    for (method, params) in each() {
        refused(machine.call(method, params).await, Code::Forbidden, not_yet);
    }
    // The driver was asked only where the tab is: the address it did not
    // go to, it never heard of.
    let asked = machine.asked();
    assert_eq!(asked[..2], ["open", "navigate"]);
    assert!(
        asked[2..].iter().all(|method| method == "where"),
        "{asked:?}"
    );

    // Their yes for the site covers its hosts.
    machine.settings("[agents]\nscreenshots = true\n[agents.sites]\n\"github.com\" = \"allow\"\n");
    for (method, params) in each() {
        machine.call(method, params).await.unwrap();
    }
    // A no for one host of it holds over the site's yes.
    machine.settings(
        "[agents]\nscreenshots = true\n[agents.sites]\n\"github.com\" = \"allow\"\n\"gist.github.com\" = \"deny\"\n",
    );
    let denied = "The Person lets no Agent use github.com. Do not use it: carry on without it, \
                  or tell them why you need it.";
    for (method, params) in each() {
        refused(machine.call(method, params).await, Code::Forbidden, denied);
    }
    // The Person is asked nothing of their own machine's tab.
    let read = (machine.kernel).call(
        Participant::Person(machine.owner),
        "browser.snapshot",
        Some(machine.project),
        None,
        tab.clone(),
    );
    assert!(read.await.is_ok());
}
