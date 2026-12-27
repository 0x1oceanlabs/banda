//! Driver timeouts, Electron host node, visual layout checks, readiness errors and live test.

use super::*;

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
