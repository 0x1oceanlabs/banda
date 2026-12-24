//! The machine's tabs (ADR 0132): what the tools do with no window open,
//! through a driver of the test's own, `driver.mjs`, which speaks the
//! driver's lines on the Node on PATH and has no Chromium. The last test
//! runs the real driver on a real Chromium, by hand.

use super::{agent, answer, ask, open_with, project, window};
use banda_browser::chromium::{Chromium, Pin};
use banda_browser::{Browser, Driving, Handed, PointerShape, Question, WatchEnd, Watched};
use banda_kernel::{
    AgentId, Caller, Code, CommandId, Kernel, Participant, PersonId, ProjectId, Refusal, Stream,
};
use banda_system::host::Node;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// The Chromium the tests' driver is started for: it runs none.
const CHROMIUM: &str = "/the/test/s/chrome-headless-shell";

const NO_TAB: &str = "There is no tab 100001: browser_tabs lists them.";

/// The Node on PATH, which runs the tests' driver.
fn node() -> Node {
    let path = banda_system::host::path();
    Node {
        program: banda_system::host::find("node", &path).expect("node is on PATH"),
        electron: false,
    }
}

/// A machine with no window: its kernel, a Project in it, and the folder
/// its driver is in.
struct Machine {
    root: tempfile::TempDir,
    owner: PersonId,
    kernel: Arc<Kernel>,
    project: ProjectId,
}

impl Machine {
    async fn new() -> Machine {
        Self::on(node()).await
    }

    async fn on(node: Node) -> Machine {
        let root = tempfile::tempdir().unwrap();
        let counted = root.path().join("tabs-given");
        Self::counting(root, node, counted).await
    }

    /// One whose count of the tabs' ids is kept in `counted`: another
    /// machine's, as the same machine's engine started again.
    async fn counting(root: tempfile::TempDir, node: Node, counted: PathBuf) -> Machine {
        let browser = Self::browser(root.path(), node, counted);
        Self::with(root, browser).await
    }

    /// The browser of a machine in `root`, driven by the tests' driver.
    fn browser(root: &Path, node: Node, counted: PathBuf) -> Browser {
        let driver = root.join("driver");
        std::fs::create_dir_all(&driver).unwrap();
        std::fs::write(
            driver.join("browser-driver.mjs"),
            include_str!("driver.mjs"),
        )
        .unwrap();
        Browser::new()
            .chromium(Chromium::at(CHROMIUM.into()))
            .driven_by(Some(node), vec![root.join("none"), driver])
            .counts_in(counted)
            .gives_in(root.join("given"))
            .config_in(root.join("config"))
    }

    /// A machine with one who had it before its owner, and stands as
    /// `role` now. A module of the machine's has it keep its store, where
    /// its members are.
    async fn with_a(role: &str) -> (Machine, PersonId) {
        let root = tempfile::tempdir().unwrap();
        let (owner, viewer) = (PersonId::new(), PersonId::new());
        let open = |owner: PersonId, browser: Browser| {
            Kernel::builder(
                root.path().join("projects"),
                root.path().join("data"),
                owner,
            )
            .machine(root.path().join("machine"))
            .module(Room)
            .module(browser)
            .open()
        };
        drop(open(viewer, Browser::new()).await.unwrap());
        let lock = root.path().join("machine/project.lock");
        for _ in 0..500 {
            if std::fs::File::open(&lock).is_ok_and(|file| file.try_lock().is_ok()) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let browser = Self::browser(root.path(), node(), root.path().join("tabs-given"));
        let kernel = open(owner, browser).await.unwrap();
        let project = project(&kernel, owner, "Work").await;
        let machine = Machine {
            root,
            owner,
            kernel,
            project,
        };
        machine.stands(viewer, role).await;
        (machine, viewer)
    }

    /// `person` stands as `role` from now on, as the owner says.
    async fn stands(&self, person: PersonId, role: &str) {
        let role = json!({ "person": person, "role": role });
        let by = Participant::Person(self.owner);
        let call = (self.kernel).call(by, "members.role", None, Some(CommandId::new()), role);
        call.await.unwrap();
    }

    async fn with(root: tempfile::TempDir, browser: Browser) -> Machine {
        let owner = PersonId::new();
        let (kernel, project) = open_with(root.path(), owner, browser).await;
        Machine {
            root,
            owner,
            kernel,
            project,
        }
    }

    /// An Agent of the Project calls `method`.
    async fn call(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        self.call_in(self.project, method, params).await
    }

    /// An Agent of `project` calls `method`.
    async fn call_in(
        &self,
        project: ProjectId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        (self.kernel)
            .call(agent(project), method, None, None, params)
            .await
    }

    /// What `method` says, as a text.
    async fn said(&self, method: &str, params: Value) -> String {
        let said = self.call(method, params).await.unwrap();
        said.as_str().unwrap().to_owned()
    }

    /// A new machine's tab at `url`, by its id.
    async fn open(&self, url: &str) -> u64 {
        let said = self.said("browser.open", json!({ "url": url })).await;
        let id = said.strip_prefix("Opened tab ").unwrap();
        id.split_once('.').unwrap().0.parse().unwrap()
    }

    /// A new machine's tab at `url`, on `site`, which the Person lets
    /// Agents use while it opens, and says nothing of after.
    async fn open_allowed(&self, url: &str, site: &str) -> u64 {
        let file = self.root.path().join("config/browser.toml");
        let was = std::fs::read_to_string(&file).ok();
        let kept = was.clone().unwrap_or_default();
        self.settings(&format!("{kept}\n[agents.sites]\n\"{site}\" = \"allow\"\n"));
        let tab = self.open(url).await;
        match was {
            Some(was) => self.settings(&was),
            None => std::fs::remove_file(file).unwrap(),
        }
        tab
    }

    /// What the machine's `browser.toml` says from now on.
    fn settings(&self, text: &str) {
        let config = self.root.path().join("config");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("browser.toml"), text).unwrap();
    }

    /// Each line the driver heard, and how each driver was started.
    fn heard(&self) -> Vec<Value> {
        let heard = self.root.path().join("driver/heard.jsonl");
        let Ok(heard) = std::fs::read_to_string(heard) else {
            return Vec::new();
        };
        (heard.lines())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The params of the request of `method` the driver heard cancelled
    /// last, once it heard one.
    async fn cancelled(&self, method: &str) -> Value {
        for _ in 0..200 {
            let mut heard = self.heard().into_iter().rev();
            if let Some(mut line) = heard.find(|line| line["cancelled"]["method"] == method) {
                return line["cancelled"]["params"].take();
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the driver heard no {method} cancelled");
    }

    /// The methods the driver was asked, in order.
    fn asked(&self) -> Vec<String> {
        (self.heard().iter())
            .filter_map(|line| Some(line["method"].as_str()?.to_owned()))
            .collect()
    }
}

fn refused(answer: Result<Value, Refusal>, code: Code, message: &str) {
    let refused = answer.unwrap_err();
    assert_eq!((refused.code, refused.message.as_str()), (code, message));
}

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
    let asked = super::heard(&mut hear, kernel, machine.owner).await;
    assert_eq!(asked["method"], "browser.snapshot");
    let read = super::read("Example", "- main".into(), Vec::new());
    answer(kernel, machine.owner, &asked, json!(read)).await;
    let said = reading.await.unwrap().unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Page: https://example.com/\n")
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

/// The Tasks' App, as the browser hears it: `said { kind, thread, … }`
/// writes its fact of that kind about the Thread, as its
/// `question.answered` when the Person answers a Question.
struct Tasks(banda_browser::Laying);

#[async_trait::async_trait]
impl banda_kernel::Module for Tasks {
    fn name(&self) -> &'static str {
        "agents"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<banda_kernel::Right> {
        Some(banda_kernel::Right::Write)
    }

    fn kind(&self, method: &str) -> Option<banda_kernel::Kind> {
        Some(match method {
            "preview_visual" => banda_kernel::Kind::Call,
            _ => banda_kernel::Kind::Command,
        })
    }

    async fn call(
        &self,
        call: banda_kernel::Call,
        method: &str,
        said: Value,
    ) -> Result<Value, Refusal> {
        if method == "preview_visual" {
            return (self.0)(
                "lay_out",
                said,
                std::time::Duration::from_secs(10),
                Some(call),
            )
            .await;
        }
        let by = call.participant();
        call.command(move |tx| {
            let (kind, thread) = (said["kind"].as_str().unwrap(), said["thread"].as_str());
            tx.say(Raw(kind, &said), thread, by)?;
            Ok(())
        })
        .await?;
        Ok(Value::Null)
    }
}

/// A machine whose Agents work in Threads: with the Tasks' App to hear,
/// and a writer of its `browser.toml`, which puts each key it is given
/// on a line of the file.
async fn with_tasks() -> Machine {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = tasks_kernel(root.path(), owner).await;
    let project = project(&kernel, owner, "Work").await;
    Machine {
        root,
        owner,
        kernel,
        project,
    }
}

/// The kernel of [`with_tasks`] in `root`, started, or started again.
async fn tasks_kernel(root: &Path, owner: PersonId) -> Arc<Kernel> {
    tasks_with(root, owner, Chromium::at(CHROMIUM.into())).await
}

/// [`tasks_kernel`], its machine's tabs in `chromium`.
async fn tasks_with(root: &Path, owner: PersonId, chromium: Arc<Chromium>) -> Arc<Kernel> {
    let driver = root.join("driver");
    std::fs::create_dir_all(&driver).unwrap();
    let program = driver.join("browser-driver.mjs");
    std::fs::write(program, include_str!("driver.mjs")).unwrap();
    let config = root.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let file = config.join("browser.toml");
    let write = move |key: &str, value: &str| {
        let was = std::fs::read_to_string(&file).unwrap_or_default();
        let now = format!("{key} = \"{value}\"\n{was}");
        std::fs::write(&file, now).map_err(|error| error.to_string())
    };
    let browser = Browser::new()
        .chromium(chromium)
        .driven_by(Some(node()), vec![driver])
        .config_in(config)
        .written_by(Arc::new(write));
    Kernel::builder(root.join("projects"), root.join("data"), owner)
        .module(Tasks(browser.laying()))
        .module(browser)
        .open()
        .await
        .unwrap()
}

impl Machine {
    /// The Agent `by`, in the session of its Thread `thread`, reads `tab`.
    async fn reads(&self, by: AgentId, thread: uuid::Uuid, tab: u64) -> Result<Value, Refusal> {
        let caller = Caller::agent(by, self.project).in_thread(thread);
        let read = json!({ "tab": tab });
        (self
            .kernel
            .call(caller, "browser.snapshot", None, None, read))
        .await
    }

    /// The browser's facts of `kind`, the first first.
    async fn facts(&self, kind: &str) -> Vec<banda_kernel::Event> {
        let person = Participant::Person(self.owner);
        let log = self.kernel.follow(person, self.project).await.unwrap();
        let filter = banda_kernel::EventFilter {
            module: Some("browser".to_owned()),
            subject: None,
            kinds: Some(vec![kind.to_owned()]),
        };
        log.events_after(0, filter, 100).await.unwrap()
    }

    /// The Tasks' App says `kind` of the Question `item` in `thread`, as
    /// the Person answers it with `choice`, or as it closes.
    async fn says(&self, kind: &str, thread: uuid::Uuid, item: &Value, choice: Option<&str>) {
        let said = json!({ "kind": kind, "thread": thread, "item": item, "choice": choice });
        let person = Participant::Person(self.owner);
        let command = Some(banda_kernel::CommandId::new());
        (self.kernel)
            .call(person, "agents.said", Some(self.project), command, said)
            .await
            .unwrap();
    }

    /// Waits until the browser said `browser.heard` `count` times, and
    /// gives the last.
    async fn heard_answers(&self, count: usize) -> banda_kernel::Event {
        for _ in 0..500 {
            let mut heard = self.facts("browser.heard").await;
            if heard.len() >= count {
                assert_eq!(heard.len(), count);
                return heard.pop().unwrap();
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the browser never said it heard answer {count}");
    }

    /// The Questions taken back, once there are `count`.
    async fn unasked(&self, count: usize) -> Vec<banda_kernel::Event> {
        for _ in 0..500 {
            let unasked = self.facts("browser.unasked").await;
            if unasked.len() >= count {
                return unasked;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("no Question was taken back");
    }
}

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

/// The machine's engine started again over the same folders and log.
async fn started_again(machine: Machine) -> Machine {
    started_again_with(machine, Chromium::at(CHROMIUM.into())).await
}

/// [`started_again`], its machine's tabs in `chromium`.
async fn started_again_with(machine: Machine, chromium: Arc<Chromium>) -> Machine {
    let Machine {
        root,
        owner,
        kernel,
        project,
    } = machine;
    drop(kernel);
    // The kernel before holds the Project's lock until its tasks ended:
    // one started sooner leaves the Project closed.
    let mut tries = 0;
    let kernel = loop {
        let kernel = tasks_with(root.path(), owner, chromium.clone()).await;
        let person = Participant::Person(owner);
        if kernel.follow(person, project).await.is_ok() {
            break kernel;
        }
        tries += 1;
        assert!(tries < 500, "the Project never opened again");
        drop(kernel);
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    };
    Machine {
        root,
        owner,
        kernel,
        project,
    }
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
impl Machine {
    /// The Agent `by`, in the session of its Thread `thread`, opens a tab.
    async fn opens(&self, by: AgentId, thread: uuid::Uuid) -> Result<Value, Refusal> {
        let caller = Caller::agent(by, self.project).in_thread(thread);
        (self
            .kernel
            .call(caller, "browser.open", None, None, json!({})))
        .await
    }

    async fn previews(&self, by: AgentId, thread: uuid::Uuid) -> Result<Value, Refusal> {
        let caller = Caller::agent(by, self.project).in_thread(thread);
        self.kernel
            .call(
                caller,
                "agents.preview_visual",
                None,
                None,
                json!({"html":"<p>Hi</p>", "width":400}),
            )
            .await
    }

    /// The Person asks `method` of the browser's setup.
    async fn setup(&self, method: &str) -> Value {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .call(person, method, Some(self.project), None, json!({}))
            .await
            .unwrap()
    }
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

impl Machine {
    /// The Person calls `method` in the Project.
    async fn person(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .call(person, method, Some(self.project), None, params)
            .await
    }

    /// `caller` sends a piece of a file of their device to a tab.
    async fn put_file(&self, caller: Caller, params: Value) -> Result<Value, Refusal> {
        self.command(caller, "browser.put_file", params).await
    }

    /// `caller` calls `method` as a command, which leaves a receipt.
    async fn command(&self, caller: Caller, method: &str, params: Value) -> Result<Value, Refusal> {
        let (project, command) = (Some(self.project), Some(CommandId::new()));
        (self.kernel)
            .call(caller, method, project, command, params)
            .await
    }

    /// The Agent `by` of the Project calls `method`.
    async fn by(&self, by: AgentId, method: &str, params: Value) -> Result<Value, Refusal> {
        let caller = Caller::agent(by, self.project);
        self.kernel.call(caller, method, None, None, params).await
    }

    /// The folder its Project works in.
    async fn folder(&self) -> PathBuf {
        let caller = Participant::Person(self.owner);
        let listed = (self.kernel)
            .call(caller, "projects.list", None, None, Value::Null)
            .await
            .unwrap();
        listed[0]["folder"].as_str().unwrap().into()
    }

    /// The Agent `by` opens a machine's tab, by its id.
    async fn opened_by(&self, by: AgentId) -> u64 {
        let open = json!({ "url": "http://localhost/" });
        let said = self.by(by, "browser.open", open).await.unwrap();
        let id = said.as_str().unwrap().strip_prefix("Opened tab ").unwrap();
        id.split_once('.').unwrap().0.parse().unwrap()
    }

    /// The id of the watch the driver was last asked for.
    fn watch_id(&self) -> u32 {
        let heard = self.heard();
        let began = heard.iter().rfind(|line| line["method"] == "watch");
        began.unwrap()["params"]["watch"].as_u64().unwrap() as u32
    }
}

/// The files the Person gives a page's chooser, or drops on the page,
/// reach the driver as Files reads them for that Person: a relative path
/// from the Project's folder, whole (#3559, #3610).
#[tokio::test]
async fn the_files_given_a_page_s_chooser_or_dropped_on_it_are_read_from_the_project_s_folder() {
    let machine = Machine::new().await;
    let tab = machine.opened_by(AgentId::new()).await;
    let mut watch = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    let id = machine.watch_id();
    // So are those dropped on the page (#3610).
    let files = json!([
        { "kind": "files", "chooser": "c1", "files": ["notes.txt"] },
        { "kind": "drop", "x": 10.5, "y": 20, "files": ["shot.png"] },
    ]);
    let acts = json!({ "tab": tab, "watch": id, "inputs": files });
    machine.person("browser.input", acts).await.unwrap();
    let heard = machine.heard().pop().unwrap();
    for (input, name) in [(0, "notes.txt"), (1, "shot.png")] {
        let given = heard["params"]["inputs"][input]["files"][0]
            .as_str()
            .unwrap();
        let given = std::path::Path::new(given);
        assert!(given.is_absolute() && given.ends_with(name), "{given:?}");
    }
    assert_eq!(heard["params"]["inputs"][0]["chooser"], "c1");
    assert_eq!(heard["params"]["inputs"][1]["x"], 10.5);
}

/// An Agent gives a page files of the folder it works in, and no other
/// (#4998): the page is given copies of the engine's own, out of the
/// Agent's reach, which go when the page was refused them, and with the
/// tab.
#[tokio::test]
async fn an_agent_gives_a_page_files_of_its_folder_alone() {
    let machine = Machine::new().await;
    let by = AgentId::new();
    let tab = machine.opened_by(by).await;
    let work = machine.folder().await;
    let given = machine.root.path().join("given").join(tab.to_string());
    std::fs::create_dir_all(work.join("out/b")).unwrap();
    std::fs::write(work.join("out/plan.png"), b"a plan").unwrap();
    std::fs::write(work.join("out/b/plan.png"), b"").unwrap();
    let secret = machine.root.path().join("secret.txt");
    std::fs::write(&secret, b"not the Agent's").unwrap();
    let upload = |to: &str, files: Value| {
        let params = json!({ "tab": tab, "action": "upload", "ref": to, "files": files });
        machine.by(by, "browser.act", params)
    };

    // Two of one name, one of them empty.
    let files = json!(["out/plan.png", "out/b/plan.png"]);
    let said = upload("e2", files.clone()).await.unwrap();
    assert_eq!(said, "Gave \"out/plan.png\", \"out/b/plan.png\" to e2.");
    let heard = machine.heard().pop().unwrap();
    let copies: Vec<PathBuf> = serde_json::from_value(heard["params"]["files"].clone()).unwrap();
    for (copy, bytes) in copies.iter().zip([&b"a plan"[..], b""]) {
        assert!(copy.starts_with(&given) && copy.ends_with("plan.png"));
        assert_eq!(std::fs::read(copy).unwrap(), bytes);
    }
    // What the Agent does to its file after changes nothing of the copy.
    std::fs::write(work.join("out/plan.png"), b"another").unwrap();
    assert_eq!(std::fs::read(&copies[0]).unwrap(), b"a plan");

    // None but a file of the folder: the driver hears of none of these.
    #[allow(unused_mut)]
    let mut outside = vec![
        json!("../../../../secret.txt"),
        json!("out/../../plan.png"),
        json!(secret),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&secret, work.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(machine.root.path(), work.join("up")).unwrap();
        outside.extend([json!("link.txt"), json!("up/secret.txt")]);
        // A link inside the folder: the page hears its name, not that of
        // the file it leads to.
        std::os::unix::fs::symlink("out/plan.png", work.join("best.png")).unwrap();
        upload("none", json!(["best.png"])).await.unwrap();
        let heard = machine.heard().pop().unwrap();
        let copy = heard["params"]["files"][0].as_str().unwrap().to_owned();
        assert!(copy.ends_with("best.png"), "{copy}");
    }
    let before = machine.heard();
    for file in outside {
        // A good one before it is not given either.
        let files = json!(["out/plan.png", file]);
        let refused = upload("e2", files).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{file}: {}", refused.message);
        assert!(refused.message.contains("outside the Project's folder"));
    }
    for (file, code, says) in [
        ("none.png", Code::NotFound, "none.png is not there."),
        ("out", Code::Invalid, "out is no file: a page takes files."),
    ] {
        let files = json!(["out/plan.png", file]);
        refused(upload("e2", files).await, code, says);
    }
    let many = vec!["out/plan.png"; 101];
    let many = upload("e2", json!(many)).await;
    let says = "A page is given 100 files at once at most.";
    refused(many, Code::Invalid, says);
    let acts = |heard: Vec<Value>| heard.iter().filter(|one| one["method"] == "act").count();
    assert_eq!(
        acts(machine.heard()),
        acts(before),
        "the driver did none of it"
    );
    // A tab there is not is said so, no window's.
    let gone_tab = json!({ "tab": 100_999, "action": "upload", "ref": "e2", "files": ["out"] });
    let none = machine.by(by, "browser.act", gone_tab).await;
    let says = "There is no tab 100999: browser_tabs lists them.";
    refused(none, Code::NotFound, says);

    // Copies no page was given go; those it may hold stay, till the tab
    // closes.
    let kept = || std::fs::read_dir(&given).unwrap().count();
    let goes = async |left: usize| {
        for _ in 0..1000 {
            if kept() == left {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("{} are kept, not {left}", kept());
    };
    goes(2).await;
    let said = upload("none", files.clone()).await.unwrap();
    assert_eq!(
        said,
        "The page opened no file chooser for none: no file was given."
    );
    goes(2).await;
    let late = upload("late", files).await.unwrap_err();
    assert_eq!(late.code, Code::MayHaveRun);
    goes(4).await;
    // A name as long as a file may have.
    let long = format!("{}.png", "a".repeat(251));
    std::fs::write(work.join(&long), b"long").unwrap();
    upload("e2", json!([long])).await.unwrap();
    let heard = machine.heard().pop().unwrap();
    let copy = PathBuf::from(heard["params"]["files"][0].as_str().unwrap());
    assert_eq!(copy.file_name().unwrap(), long.as_str());
    assert_eq!(std::fs::read(copy).unwrap(), b"long");
    // The Person stops it while its files are copied: the driver hears of
    // none, and the copies go.
    std::fs::write(work.join("big"), vec![0; 4 << 20]).unwrap();
    let big = upload("e2", json!(vec!["big"; 40]));
    let stop = async {
        while kept() == 5 {
            tokio::task::yield_now().await;
        }
        let one = json!({ "tab": tab });
        machine.person("browser.stop", one).await.unwrap();
    };
    let before = acts(machine.heard());
    let (stopped, ()) = tokio::join!(big, stop);
    assert_eq!(stopped.unwrap_err().code, Code::Forbidden);
    assert_eq!(acts(machine.heard()), before);
    goes(5).await;
    let one = json!({ "tab": tab });
    machine.person("browser.let_drive", one).await.unwrap();
    machine
        .by(by, "browser.close", json!({ "tab": tab }))
        .await
        .unwrap();
    gone(&given).await;
}

/// A Person's input the engine gives up on is cancelled in the driver, so
/// a page that was busy gets no file of it later (#5454).
#[tokio::test]
async fn a_person_s_input_given_up_on_is_cancelled_in_the_driver() {
    let machine = Machine::new().await;
    let tab = machine.opened_by(AgentId::new()).await;
    let mut watch = machine.watch(tab).await.unwrap();
    told(&mut watch).await.unwrap();
    let files = json!([{ "kind": "files", "chooser": "hang" }]);
    let acts = json!({ "tab": tab, "watch": machine.watch_id(), "inputs": files });
    tokio::select! {
        _ = machine.person("browser.input", acts) => panic!("it answers never"),
        () = async { _ = machine.asked_times("input", 1).await } => {}
    }
    assert_eq!(machine.cancelled("input").await["tab"], tab);
}

/// A piece of a file of the Person's device, as the window gives it.
fn piece(tab: u64, job: &str, name: &str, at: usize, bytes: &[u8]) -> Value {
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    json!({ "tab": tab, "job": job, "name": name, "at": at, "data": data })
}

/// The files given a popup stay as its page closes it, for the page that
/// took one of them from it, and go with the tab that opened it; closed by
/// a call, they go at once (#5432).
#[tokio::test]
async fn the_files_of_a_popup_that_closed_itself_go_with_the_tab_that_opened_it() {
    let machine = Machine::new().await;
    machine.settings("[agents.sites]\n\"popup.test\" = \"allow\"\n");
    let by = AgentId::new();
    let tab = machine.opened_by(by).await;
    let click = async |tab: u64, what: &str| {
        let click = json!({ "tab": tab, "action": "click", "ref": what });
        machine.by(by, "browser.act", click).await.unwrap();
    };
    let close = async |tab: u64| {
        let one = json!({ "tab": tab });
        machine.person("browser.close", one).await.unwrap();
    };
    let given = async |tab: u64| {
        let person = Caller::from(Participant::Person(machine.owner));
        let put = piece(tab, "j1", "notes.txt", 0, b"notes");
        let path = machine.put_file(person, put).await.unwrap();
        std::path::PathBuf::from(path.as_str().unwrap())
    };
    click(tab, "popup").await;
    let picked = given(tab + 1).await;
    click(tab + 1, "done").await;
    click(tab, "popup").await;
    let closed = given(tab + 2).await;
    close(tab + 2).await;
    gone(&closed).await;
    assert_eq!(std::fs::read(&picked).unwrap(), b"notes");
    close(tab).await;
    gone(&picked).await;
}

/// `folder` goes, in a thread of the engine's.
async fn gone(folder: &std::path::Path) {
    let gone = async {
        while folder.exists() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    };
    let within = std::time::Duration::from_secs(10);
    (tokio::time::timeout(within, gone).await).expect("the folder stayed for 10 s");
}

/// A file of the Person's device reaches a machine's page through a
/// folder of the tab's own, out of the Project (#3618): only the Person
/// gives one; its name is made safe; a page gets it by its job, of that
/// tab alone; a file is 50 MB at most; and the folder goes with the tab,
/// and at the engine's start.
#[tokio::test]
async fn a_file_of_the_person_s_device_reaches_a_page_through_its_tab_s_own_folder() {
    let machine = Machine::new().await;
    let by = AgentId::new();
    let (tab, other) = (machine.opened_by(by).await, machine.opened_by(by).await);
    let folder = machine.root.path().join("given").join(tab.to_string());
    let person = || Caller::from(Participant::Person(machine.owner));
    // A piece kept already, sent again, is kept as it was.
    for (at, bytes) in [
        (0, &b"twelve"[..]),
        (6, &b" bytes"[..]),
        (0, &b"twelve"[..]),
    ] {
        let put = piece(tab, "j1", "../../notes.txt", at, bytes);
        machine.put_file(person(), put).await.unwrap();
    }
    assert_eq!(
        std::fs::read(folder.join("j1").join("notes.txt")).unwrap(),
        b"twelve bytes"
    );
    // Each file is in its job's folder, by its own name; a piece after
    // the next, an Agent's piece, and a file over 50 MB are refused in
    // words.
    let put = piece(tab, "j2", "notes.txt", 0, b"more");
    let path = machine.put_file(person(), put).await.unwrap();
    assert_eq!(path, json!(folder.join("j2").join("notes.txt")));
    let first = piece(tab, "late", "late.txt", 0, b"abc");
    machine.put_file(person(), first).await.unwrap();
    let late = piece(tab, "late", "late.txt", 9, b"x");
    let refused = machine.put_file(person(), late).await.unwrap_err();
    assert_eq!(
        refused.message,
        "That piece is not the next one: give the file again."
    );
    gone(&folder.join("late")).await;
    let agents = machine.put_file(
        Caller::agent(by, machine.project),
        piece(tab, "j3", "a", 0, b"a"),
    );
    assert_eq!(agents.await.unwrap_err().code, Code::Forbidden);
    let half = vec![0u8; banda_system::host::pieces::PIECE];
    for at in (0..100).map(|n| n * half.len()) {
        let put = piece(tab, "big", "big.bin", at, &half);
        machine.put_file(person(), put).await.unwrap();
    }
    let over = piece(tab, "big", "big.bin", 100 * half.len(), b"!");
    let refused = machine.put_file(person(), over).await.unwrap_err();
    assert_eq!(
        refused.message,
        "big.bin is over 50 MB: it goes to no page yet."
    );
    gone(&folder.join("big")).await;

    // Dropped or pasted, the page gets the whole path; another tab gets
    // no file given this one.
    let mut watch = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    let id = machine.watch_id();
    let inputs = json!([
        { "kind": "drop", "x": 1, "y": 2, "files": [], "given": ["j1"] },
        { "kind": "paste", "given": ["j2"] },
        { "kind": "files", "chooser": "c1", "given": ["j1"] },
    ]);
    let acts = json!({ "tab": tab, "watch": id, "inputs": inputs });
    machine.person("browser.input", acts).await.unwrap();
    let heard = machine.heard().pop().unwrap();
    let inputs = &heard["params"]["inputs"];
    assert_eq!(
        inputs[0]["files"][0],
        folder.join("j1").join("notes.txt").to_str().unwrap()
    );
    assert_eq!(
        inputs[1]["files"][0],
        folder.join("j2").join("notes.txt").to_str().unwrap()
    );
    // So is a page's chooser (#3678).
    assert_eq!(inputs[2]["files"], json!([inputs[0]["files"][0]]));
    assert!(inputs[0].get("given").is_none());
    let inputs = json!([{ "kind": "paste", "given": ["j1"] }]);
    let acts = json!({ "tab": other, "watch": id, "inputs": inputs });
    let refused = machine.person("browser.input", acts).await.unwrap_err();
    assert_eq!(
        refused.message,
        "That file was not given this tab: give it again."
    );
    // Nor is a file refused, which is given again whole.
    let inputs = json!([{ "kind": "paste", "given": ["big"] }]);
    let acts = json!({ "tab": tab, "watch": id, "inputs": inputs });
    let refused = machine.person("browser.input", acts).await.unwrap_err();
    assert_eq!(
        refused.message,
        "That file was not given this tab: give it again."
    );

    // The tab closes: its files go. An engine that starts again empties
    // the folder of those before it.
    machine
        .by(by, "browser.close", json!({ "tab": tab }))
        .await
        .unwrap();
    gone(&folder).await;
    let left = machine.root.path().join("given/77");
    std::fs::create_dir_all(&left).unwrap();
    let _ = Browser::new().gives_in(machine.root.path().join("given"));
    assert!(!left.exists());
}

/// Each watch of a tab says the files given it once their last piece
/// came, a new one too, and no other tab's does; one not whole is given
/// to no page, and one refused goes from what is said (#3678).
#[tokio::test]
async fn a_watch_says_the_whole_files_given_its_tab_and_no_other_tab_s() {
    let machine = Machine::new().await;
    let by = AgentId::new();
    let (tab, other) = (machine.opened_by(by).await, machine.opened_by(by).await);
    let person = || Caller::from(Participant::Person(machine.owner));
    let put = async |job: &str, at: usize, bytes: &[u8], last: bool| {
        let mut put = piece(tab, job, "notes.txt", at, bytes);
        put["last"] = json!(last);
        machine.put_file(person(), put).await
    };
    let mut watch = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    let id = machine.watch_id();
    put("j1", 0, b"half", false).await.unwrap();
    let paste = json!([{ "kind": "paste", "given": ["j1"] }]);
    let acts = json!({ "tab": tab, "watch": id, "inputs": paste });
    let refused = machine.person("browser.input", acts).await.unwrap_err();
    assert_eq!(
        refused.message,
        "That file was not given this tab: give it again."
    );

    // The next thing said is the file whole: the half was not said.
    let path = put("j1", 4, b" more", true).await.unwrap();
    let whole = json!([{ "name": "notes.txt", "path": path }]);
    assert_eq!(files_said(&mut watch).await, whole);
    // So says a new watch first of all, and another tab's says none.
    let mut again = machine.watch(tab).await.unwrap();
    assert_eq!(files_said(&mut again).await, whole);
    let mut others = machine.watch(other).await.unwrap();
    assert_eq!(files_said(&mut others).await, json!([]));

    // A piece that is not the next one: the file goes, from the list too.
    let refused = put("j1", 99, b"late", true).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(files_said(&mut watch).await, json!([]));
}

/// Files given with one that failed are taken back, whole or not, by
/// the Person alone: the watch says them no more, and their folders go,
/// so they hold none of the tab's 200 MB (#3678).
#[tokio::test]
async fn files_given_with_one_that_failed_are_taken_back_by_the_person() {
    let machine = Machine::new().await;
    let by = AgentId::new();
    let tab = machine.opened_by(by).await;
    let folder = machine.root.path().join("given").join(tab.to_string());
    let person = || Caller::from(Participant::Person(machine.owner));
    let mut watch = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    let path = (machine.put_file(person(), piece(tab, "j1", "a.txt", 0, b"a")))
        .await
        .unwrap();
    let said = json!([{ "name": "a.txt", "path": path }]);
    assert_eq!(files_said(&mut watch).await, said);
    let mut half = piece(tab, "j2", "b.txt", 0, b"half");
    half["last"] = json!(false);
    machine.put_file(person(), half).await.unwrap();

    let take = json!({ "tab": tab, "jobs": ["j1", "j2", "j3"] });
    let take_files = |caller| machine.command(caller, "browser.take_files", take.clone());
    let agents = take_files(Caller::agent(by, machine.project)).await;
    assert_eq!(agents.unwrap_err().code, Code::Forbidden);
    assert_eq!(take_files(person()).await.unwrap(), json!(2));
    assert_eq!(files_said(&mut watch).await, json!([]));
    gone(&folder.join("j1")).await;
    gone(&folder.join("j2")).await;
    // Taken again, there are none; a piece that comes late, as a command
    // once may, is refused, of a job begun or not.
    assert_eq!(take_files(person()).await.unwrap(), json!(0));
    for job in ["j2", "j3"] {
        let late = machine.put_file(person(), piece(tab, job, "c.txt", 0, b"late"));
        assert_eq!(
            late.await.unwrap_err().message,
            "That file was taken back: give it again."
        );
    }
    assert!(!folder.join("j3").exists());
}

/// The files given a page's chooser the driver refused before it held
/// them, alone in its batch, are taken back; those another input offered
/// a page, or that it may read after a paste it refused or a field gone,
/// stay (#4214).
#[tokio::test]
async fn files_a_page_s_chooser_refused_are_taken_back() {
    let machine = Machine::new().await;
    let tab = machine.opened_by(AgentId::new()).await;
    let folder = machine.root.path().join("given").join(tab.to_string());
    let person = || Caller::from(Participant::Person(machine.owner));
    let mut paths = Vec::new();
    for job in ["j1", "j2", "j3", "j4", "j5"] {
        let put = machine.put_file(person(), piece(tab, job, "a.txt", 0, b"a"));
        paths.push(put.await.unwrap());
    }
    let mut watch = machine.watch(tab).await.unwrap();
    for _ in 0..3 {
        told(&mut watch).await.unwrap();
    }
    let id = machine.watch_id();
    let input = async |watch: u32, inputs: Value| {
        let acts = json!({ "tab": tab, "watch": watch, "inputs": inputs });
        machine.person("browser.input", acts).await
    };
    let chooser = |id: &str, job: &str| json!([{ "kind": "files", "chooser": id, "given": [job] }]);
    // A watch of no tab's, 999, the fake driver refuses.
    let paste = json!([{ "kind": "paste", "given": ["j2"] }]);
    assert_eq!(input(999, paste).await.unwrap_err().code, Code::Conflict);
    input(id, chooser("c1", "j3")).await.unwrap();
    let gone_field = input(id, chooser("gone", "j4")).await;
    assert_eq!(gone_field.unwrap_err().code, Code::MayHaveRun);
    for job in ["j3", "j1"] {
        let answered = input(id, chooser("answered", job)).await;
        assert_eq!(answered.unwrap_err().code, Code::Conflict);
    }
    // So does one the engine refuses, before the driver hears of it.
    let unknown = json!([{ "kind": "files", "chooser": "c2", "given": ["j5", "none"] }]);
    assert_eq!(input(id, unknown).await.unwrap_err().code, Code::NotFound);
    gone(&folder.join("j1")).await;
    gone(&folder.join("j5")).await;
    let take = json!({ "tab": tab, "jobs": ["j2", "j3", "j4"] });
    let taken = machine.command(person(), "browser.take_files", take).await;
    assert_eq!(taken.unwrap(), json!(0));
    let mut again = machine.watch(tab).await.unwrap();
    let said: Vec<Value> = (paths[1..4].iter())
        .map(|path| json!({ "name": "a.txt", "path": path }))
        .collect();
    assert_eq!(files_said(&mut again).await, json!(said));
    let late = machine.put_file(person(), piece(tab, "j1", "a.txt", 0, b"a"));
    assert_eq!(
        late.await.unwrap_err().message,
        "That file was taken back: give it again."
    );
}

/// The files given the tab that the next state of `watch` says.
async fn files_said(watch: &mut Stream) -> Value {
    loop {
        if let Watched::State { given, .. } = told(watch).await.unwrap() {
            return json!(given);
        }
    }
}

/// A click of the left button at a place, as a Pane sends it.
fn click() -> Value {
    let pointer = |what: &str, button: &str, buttons: u8| json!({ "kind": "pointer", "what": what, "x": 10.5, "y": 20, "button": button, "buttons": buttons, "count": 1, "mods": 0 });
    json!([pointer("down", "left", 1), pointer("up", "left", 0)])
}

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

/// A module of the machine's, which does nothing: with it the machine
/// keeps its own store.
struct Room;

#[async_trait::async_trait]
impl banda_kernel::Module for Room {
    fn name(&self) -> &'static str {
        "room"
    }

    fn scope(&self) -> banda_kernel::Scope {
        banda_kernel::Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &["CREATE TABLE room_here (id INTEGER PRIMARY KEY)"]
    }

    fn right(&self, _: &str) -> Option<banda_kernel::Right> {
        None
    }

    fn kind(&self, _: &str) -> Option<banda_kernel::Kind> {
        None
    }

    async fn call(&self, _: banda_kernel::Call, _: &str, _: Value) -> Result<Value, Refusal> {
        Err(Refusal::not_found("Nothing is here."))
    }
}

/// A phone's Pane, as it watches.
fn phone(tab: u64) -> Value {
    json!({ "tab": tab, "width": 390, "height": 844, "scale": 3, "phone": true })
}

impl Machine {
    /// The Person watches `tab` from a phone.
    async fn watch(&self, tab: u64) -> Result<Stream, Refusal> {
        self.watch_in(self.project, tab).await
    }

    /// The Person watches `tab` as of `project`.
    async fn watch_in(&self, project: ProjectId, tab: u64) -> Result<Stream, Refusal> {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .stream(person, "browser.watch", Some(project), phone(tab))
            .await
    }

    /// The Person's Pane drew `frame` of `watch` of `tab`.
    async fn drew(&self, tab: u64, watch: u32, frame: u32) -> Result<Value, Refusal> {
        let person = Participant::Person(self.owner);
        let seen = json!({ "tab": tab, "watch": watch, "frame": frame });
        (self.kernel)
            .call(person, "browser.watched", Some(self.project), None, seen)
            .await
    }

    /// Waits until the driver was asked `method` `times` times.
    async fn asked_times(&self, method: &str, times: usize) {
        for _ in 0..500 {
            if self.asked().iter().filter(|asked| *asked == method).count() == times {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!(
            "the driver was not asked {method} {times} times: {:?}",
            self.asked()
        );
    }
}

/// What `stream` says next, within 10 s.
async fn next(stream: &mut Stream) -> Value {
    let within = std::time::Duration::from_secs(10);
    let said = tokio::time::timeout(within, stream.recv()).await;
    said.expect("the stream said nothing for 10 s").unwrap()
}

/// What `watch` says next, or none once it ended.
async fn told(watch: &mut Stream) -> Option<Watched> {
    let within = std::time::Duration::from_secs(10);
    let said = tokio::time::timeout(within, watch.recv()).await;
    said.expect("the watch said nothing for 10 s")
        .map(|said| serde_json::from_value(said).unwrap())
}

/// Who drives a tab and who waits in it, as a watch says them with no
/// site asked for.
fn waits(driver: Option<Driving>, stopped: Option<AgentId>, handed: Option<Handed>) -> Watched {
    Watched::State {
        driver,
        asks: None,
        question: None,
        stopped: stopped.map(|agent| agent.to_string()),
        handed,
        dialog: None,
        chooser: None,
        watch: None,
        given: Vec::new(),
    }
}

fn page(url: &str) -> Watched {
    Watched::Page {
        url: url.to_owned(),
        title: "Page".to_owned(),
        back: None,
        forward: None,
        failed: None,
    }
}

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

impl Machine {
    /// The Person follows the machine's tabs of `project`.
    async fn follow_in(&self, project: ProjectId) -> Stream {
        self.follow_as(project, Value::Null).await
    }

    /// The Person follows the machine's tabs of `project`, asked `how`.
    async fn follow_as(&self, project: ProjectId, how: Value) -> Stream {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .stream(person, "browser.following", Some(project), how)
            .await
            .unwrap()
    }

    /// The Person follows the Project's machine tabs.
    async fn follow(&self) -> Stream {
        self.follow_in(self.project).await
    }
}

/// The list `following` says next.
async fn listed(following: &mut Stream) -> Value {
    let within = std::time::Duration::from_secs(10);
    let said = tokio::time::timeout(within, following.recv()).await;
    said.expect("no list was said for 10 s").expect("it ended")
}

/// Nothing more is said to `following`: a list is said only when it
/// differs from the last.
async fn quiet(following: &mut Stream) {
    let within = std::time::Duration::from_millis(300);
    let said = tokio::time::timeout(within, following.recv()).await;
    assert!(said.is_err(), "a list was said again: {said:?}");
}

/// A machine's tab at `url` that the Agent `by` drives, at `step`, and
/// is in now, as a list says it to the Person; `more` is who waits there.
fn followed(tab: u64, url: &str, by: AgentId, step: &str, more: Value) -> Value {
    let mut seen = json!({
        "id": tab, "url": url, "title": "Page", "driven": false, "lent": false,
        "place": "machine", "driving": { "agent": by, "step": step }, "here": true,
    });
    for (key, value) in more.as_object().into_iter().flatten() {
        seen[key] = value.clone();
    }
    seen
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

/// `caller` reads the lent tab 7, at `url` as the window says, and is
/// refused: its Task asks the Person for the site.
async fn read_lent(
    kernel: &Arc<Kernel>,
    owner: PersonId,
    hear: &mut Stream,
    caller: &Caller,
    url: &str,
) {
    let reading = {
        let (kernel, caller) = (kernel.clone(), caller.clone());
        tokio::spawn(async move {
            let one = json!({ "tab": 7 });
            (kernel.call(caller, "browser.snapshot", None, None, one)).await
        })
    };
    let asked = hear.recv().await.unwrap();
    assert_eq!(asked["method"], "browser.where");
    answer(kernel, owner, &asked, json!({ "url": url })).await;
    assert_eq!(reading.await.unwrap().unwrap_err().code, Code::Forbidden);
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

/// The lists `following` says, until one is `wanted`, which it gives.
async fn until_listed(following: &mut Stream, wanted: &Value) -> Value {
    let mut seen = Vec::new();
    loop {
        let within = std::time::Duration::from_secs(10);
        let said = tokio::time::timeout(within, following.recv()).await;
        let Ok(Some(list)) = said else {
            panic!("{wanted} was never listed, but {seen:?}");
        };
        if list == *wanted {
            return list;
        }
        seen.push(list);
    }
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

#[tokio::test]
async fn a_driver_that_does_not_answer_in_time_is_refused_as_the_window_is() {
    let machine = Machine::new().await;
    machine.open("http://localhost/").await;
    let to = json!({ "tab": 100_001, "to": "http://localhost/hang" });
    // Once the driver heard it, the test moves the clock. A paused clock
    // moves by itself only while no blocking task runs, and on Windows a
    // read of the driver's pipes is one, so there it would never move. It
    // moves a second past the 40: a timer's end is rounded up to the next
    // millisecond and the clock's now down, so a pause less than one after
    // the call began would leave the timer a tick short, for good (#1997).
    let late = async {
        machine.asked_times("navigate", 1).await;
        tokio::time::pause();
        tokio::time::advance(std::time::Duration::from_secs(41)).await;
    };
    let (answer, ()) = tokio::join!(machine.call("browser.navigate", to), late);
    refused(
        answer,
        Code::MayHaveRun,
        "Banda's browser did not answer within 40 s. What was asked may have been done.",
    );
    // The driver hears it cancelled, and stops the load (#2023).
    tokio::time::resume();
    assert_eq!(machine.cancelled("navigate").await["tab"], 100_001);
}

#[tokio::test]
async fn an_electron_runs_the_driver_as_node() {
    let electron = Node {
        electron: true,
        ..node()
    };
    let machine = Machine::on(electron).await;
    machine.open("http://localhost/").await;
    assert_eq!(machine.heard()[0]["electron"], "1");
}

/// A Visual's page is laid out by the driver, with no window and no tab
/// (ADR 0132, decision 7). Where the machine's browser is not set up, a
/// hint starts nothing, and a check is refused as a tab is.
#[tokio::test]
async fn a_visual_s_page_is_laid_out_by_the_driver_where_the_browser_is_set_up() {
    let root = tempfile::tempdir().unwrap();
    let driver = root.path().join("driver");
    std::fs::create_dir_all(&driver).unwrap();
    std::fs::write(
        driver.join("browser-driver.mjs"),
        include_str!("driver.mjs"),
    )
    .unwrap();
    let browser = Browser::new()
        .chromium(Chromium::at(CHROMIUM.into()))
        .driven_by(Some(node()), vec![driver]);
    let lays = browser.laying();
    let asked = json!({ "html": "<p>Hi</p>", "widths": [400, 720], "look": {} });
    let within = std::time::Duration::from_secs(10);
    let fits = lays("heights", asked.clone(), within, None).await;
    assert_eq!(
        fits.unwrap(),
        json!([{ "width": 400, "height": 200 }, { "width": 720, "height": 360 }])
    );
    // The driver heard it as it was asked, and runs on for the next.
    let machine = Machine::with(root, browser).await;
    assert_eq!(machine.asked(), ["heights"]);
    assert_eq!(machine.heard().pop().unwrap()["params"], asked);
    (lays("heights", asked.clone(), within, None).await).unwrap();
    let starts = (machine.heard().iter())
        .filter(|line| line.get("started").is_some())
        .count();
    assert_eq!(starts, 1);

    // No driver carried: a hint says the browser is not set up, and a
    // check hears what a tab would.
    let root = tempfile::tempdir().unwrap();
    let bare = Browser::new()
        .chromium(Chromium::at(CHROMIUM.into()))
        .driven_by(Some(node()), vec![root.path().join("none")]);
    let lays = bare.laying();
    refused(
        lays("heights", asked.clone(), within, None).await,
        Code::AppUnavailable,
        "Banda's browser for Agents is not set up on this machine.",
    );
    refused(
        lays("lay_out", asked, within, None).await,
        Code::AppUnavailable,
        "This Banda does not carry its browser for Agents yet.",
    );
}

/// Where the system wants the Person's leave for Chromium's sandbox, a
/// preview without a Task gives the setup command before any fetch.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_visual_s_check_on_a_browser_not_set_up_names_the_way_to_set_it_up() {
    use banda_browser::chromium::AppArmor;
    let root = tempfile::tempdir().unwrap();
    let at = |name: &str| root.path().join(name);
    std::fs::create_dir_all(at("profiles")).unwrap();
    std::fs::write(at("restricts"), "1\n").unwrap();
    std::fs::create_dir_all(at("driver")).unwrap();
    std::fs::write(
        at("driver").join("browser-driver.mjs"),
        include_str!("driver.mjs"),
    )
    .unwrap();
    let chromium =
        Chromium::pinned(&at("data"), Pin::ours(), Some("linux64")).guarded_by(AppArmor {
            restricts: at("restricts"),
            profiles: at("profiles"),
            pkexec: at("pkexec"),
            parser: "/bin/true".into(),
        });
    let browser = Browser::new()
        .chromium(Arc::new(chromium))
        .driven_by(Some(node()), vec![at("driver")]);
    let lays = browser.laying();
    let asked = json!({ "html": "<p>Hi</p>", "width": 400, "appearance": "dark" });
    refused(
        lays("lay_out", asked, std::time::Duration::from_secs(10), None).await,
        Code::AppUnavailable,
        "This system keeps Chromium's sandbox from Banda's browser for Agents. Your Person \
         allows it once: `banda browser setup` in a terminal, which asks for sudo.",
    );
    assert!(!at("data").join("browser").exists(), "nothing is fetched");
}

#[tokio::test]
async fn a_banda_that_carries_no_driver_or_has_no_node_says_so() {
    let no_driver = |root: &Path| {
        Browser::new()
            .chromium(Chromium::at(CHROMIUM.into()))
            .driven_by(Some(node()), vec![root.join("none")])
    };
    let no_node = |root: &Path| {
        std::fs::write(root.join("browser-driver.mjs"), "").unwrap();
        Browser::new()
            .chromium(Chromium::at(CHROMIUM.into()))
            .driven_by(None, vec![root.to_owned()])
    };
    for browser in [&no_driver as &dyn Fn(&Path) -> Browser, &no_node] {
        let root = tempfile::tempdir().unwrap();
        let browser = browser(root.path());
        let machine = Machine::with(root, browser).await;
        refused(
            machine.call("browser.open", json!({})).await,
            Code::AppUnavailable,
            "This Banda does not carry its browser for Agents yet.",
        );
    }
}

#[tokio::test]
async fn a_chromium_that_is_not_ready_refuses_in_its_own_words_and_no_driver_starts() {
    let root = tempfile::tempdir().unwrap();
    let driver = root.path().join("driver");
    std::fs::create_dir_all(&driver).unwrap();
    std::fs::write(
        driver.join("browser-driver.mjs"),
        include_str!("driver.mjs"),
    )
    .unwrap();
    // A system Banda has no Chromium for.
    let chromium = Chromium::pinned(&root.path().join("data"), Pin::ours(), None);
    let browser = Browser::new()
        .chromium(Arc::new(chromium))
        .driven_by(Some(node()), vec![driver]);
    let machine = Machine::with(root, browser).await;
    refused(
        machine.call("browser.open", json!({})).await,
        Code::AppUnavailable,
        "Banda has no browser for Agents on this system yet.",
    );
    assert!(machine.heard().is_empty());
}

/// Serves `body` as a page to every request, and answers where.
async fn served(body: &'static str) -> String {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}/", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut asked = [0; 4096];
                let _ = socket.read(&mut asked).await;
                let head = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(body.as_bytes()).await;
            });
        }
    });
    at
}

/// The real driver on a real Chromium, by hand, once the driver is built
/// (`pnpm --filter @banda/browser-driver build`):
/// `BANDA_CHROMIUM=<chrome-headless-shell> cargo test -p banda-browser
/// --test browser live -- --ignored --nocapture`. Chromium runs in its
/// sandbox, as always: on a system that keeps it from that program, the
/// tab does not open, and the refusal says so.
#[tokio::test]
#[ignore = "runs the built driver on the Chromium BANDA_CHROMIUM names"]
async fn live_an_agent_opens_a_page_on_the_machine_and_its_person_watches_it() {
    let chromium = PathBuf::from(std::env::var("BANDA_CHROMIUM").unwrap());
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../driver/dist");
    let browser = Browser::new()
        .chromium(Chromium::at(chromium))
        .driven_by(Some(node()), vec![dist]);
    let machine = Machine::with(tempfile::tempdir().unwrap(), browser).await;
    let at = served(
        "<title>Live</title><h1>Banda reads this</h1>\
         <button style=\"position: fixed; left: 0; top: 0; width: 200px; height: 60px\" \
         onclick=\"this.textContent = 'Went'\">Go</button>",
    )
    .await;

    let opened = machine.said("browser.open", json!({ "url": at })).await;
    assert_eq!(
        opened,
        format!("Opened tab 100001. Tab 100001 shows {at}, titled \"Live\".")
    );
    let said = machine
        .said("browser.snapshot", json!({ "tab": 100_001 }))
        .await;
    assert!(said.contains("Banda reads this"), "{said}");
    assert!(said.contains("- button \"Go\" [ref="), "{said}");
    let tabs = machine.call("browser.tabs", Value::Null).await.unwrap();
    assert_eq!(tabs[0]["title"], "Live");

    // The Person watches it from a phone: the page, who read it, and a
    // JPEG of the page laid out for the phone.
    let mut watch = machine.watch(100_001).await.unwrap();
    let Some(Watched::Page {
        url, title, back, ..
    }) = told(&mut watch).await
    else {
        panic!("the watch says where the page is first");
    };
    // A tab opened at an address has no page before it (#3479).
    assert_eq!((url, title.as_str(), back), (at, "Live", Some(false)));
    let Some(Watched::State {
        driver, asks: None, ..
    }) = told(&mut watch).await
    else {
        panic!("no state");
    };
    assert_eq!(driver.unwrap().step, "Reading the page");
    let Some(Watched::Frame {
        watch: id,
        frame,
        data,
        width,
        height,
    }) = told(&mut watch).await
    else {
        panic!("no frame");
    };
    assert_eq!((frame, width, height), (1, 390, 844));
    assert!(data.starts_with("/9j/"), "a JPEG in base64");
    let data_len = data.len();
    // Each acked, the still page's sharp picture comes, and is larger.
    let (mut last, mut sharp) = (frame, 0);
    for _ in 0..10 {
        machine.drew(100_001, id, last).await.unwrap();
        let Some(Watched::Frame { frame, data, .. }) = told(&mut watch).await else {
            panic!("no sharp frame");
        };
        (last, sharp) = (frame, data.len());
        if sharp > data_len {
            break;
        }
    }
    assert!(sharp > data_len, "the sharp picture is larger");
    let read = machine
        .said("browser.snapshot", json!({ "tab": 100_001 }))
        .await;
    assert!(read.contains("Banda reads this"), "{read}");

    // The Person presses the button from their Pane, and the Agent's
    // next answer says they acted; then the Agent closes the tab.
    let by = AgentId::new();
    let read = json!({ "tab": 100_001 });
    machine.by(by, "browser.snapshot", read).await.unwrap();
    let acts = json!({ "tab": 100_001, "watch": id, "inputs": click() });
    machine.person("browser.input", acts).await.unwrap();
    let wait = json!({ "tab": 100_001, "text": "Went" });
    let waited = machine.by(by, "browser.wait_for", wait).await.unwrap();
    let waited = waited.as_str().unwrap();
    assert!(waited.contains("The Person also acted"), "{waited}");
    assert_eq!(
        machine
            .said("browser.close", json!({ "tab": 100_001 }))
            .await,
        "Closed tab 100001."
    );
    let tabs = machine.call("browser.tabs", Value::Null).await.unwrap();
    assert_eq!(tabs, json!([]));
}
