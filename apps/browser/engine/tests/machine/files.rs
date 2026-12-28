//! File choosers, drops, device file transfers and rollback on failure or refusal.

use super::*;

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

/// An upload whose page opened no file chooser, and went on to a site the
/// Person denied, tells nothing of the page and says no file was given,
/// where another act there says it was done.
#[tokio::test]
async fn an_upload_that_ends_on_a_denied_site_says_no_file_was_given() {
    let machine = Machine::new().await;
    machine.settings("[agents.sites]\n\"fine.com\" = \"allow\"\n\"evil.com\" = \"deny\"\n");
    let file = machine.folder().await.join("plan.png");
    std::fs::write(file, b"a plan").unwrap();
    let tab = machine
        .open("https://fine.com/?then=https://evil.com/a")
        .await;
    let give = json!({ "tab": tab, "action": "upload", "ref": "none", "files": ["plan.png"] });
    let denied = "The page opened no file chooser for none: no file was given. The Person lets no \
                  Agent use evil.com. Do not use it: carry on without it, or tell them why you \
                  need it.";
    let given = machine.call("browser.act", give).await;
    refused(given, Code::Forbidden, denied);
    // Nor is the copy made for it kept.
    let copies = machine.root.path().join("given").join(tab.to_string());
    let kept = || std::fs::read_dir(&copies).map_or(0, Iterator::count);
    for _ in 0..1000 {
        if kept() == 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("{} are kept", kept());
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
