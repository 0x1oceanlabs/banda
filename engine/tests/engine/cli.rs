//! Driving the engine from a script and CLI: call, follow, look, accounts, status and stop.

use super::*;

#[test]
fn a_script_drives_an_agent_through_the_engine_a_window_started() {
    let places = Places::new();
    let (mut engine, stdin, running) = places.serve();
    assert!(running["port"].as_u64().unwrap() > 0);
    assert_eq!(running["secret"].as_str().unwrap().len(), 64);
    // It names its build, as `banda --version` does after a version that
    // can name a folder: the window checks its copy of `banda` by that
    // line (ADR 0086, decision 2). An ELF's SHA-1 build id, a Mach-O's
    // UUID, or a PE's GUID and its age, which the linker counts from 1.
    let build = text(&running["build"]);
    let length = if cfg!(target_os = "macos") {
        32..=32
    } else if cfg!(windows) {
        33..=40
    } else {
        40..=40
    };
    assert!(length.contains(&build.len()), "{build}");
    assert!(
        build.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "{build}"
    );
    let version = env!("BANDA_VERSION");
    assert!(
        version.starts_with(|first: char| first.is_ascii_alphanumeric())
            && version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".+_-".contains(c)),
        "{version}"
    );
    // Its first line says them after its app's name: one line says which
    // Banda answered (ADR 0141, decision 4), as `places::app_name` names
    // it. A build from a checkout is Banda Local, and a test's build is
    // told no commit. The contracts' numbers come after (ADR 0092,
    // decision 6).
    let app = match env!("BANDA_FOLDER") {
        "banda" => "Banda",
        "banda-dev" => "Banda Dev",
        _ => "Banda Local",
    };
    let said = places.banda(&["--version"]).output().unwrap();
    let said = String::from_utf8(said.stdout).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], format!("{app} {version} (build {build})"));
    assert_eq!(
        lines[1],
        format!("protocol {}", banda_kernel::devices::PROTOCOLS.max)
    );
    assert!(lines[2].starts_with("app api "), "{said}");
    assert!(lines[3].starts_with("migrations agents "), "{said}");
    assert_eq!(lines.len(), 4, "{said}");

    let second = places.banda(&["serve"]).output().unwrap();
    assert_eq!(second.status.code(), Some(2), "{second:?}");
    assert!(second.stdout.is_empty(), "the secret stays off a terminal");
    assert!(String::from_utf8_lossy(&second.stderr).contains("already runs"));

    let project = places.ok("projects.create", None, json!({ "name": "Work" }));
    let project = text(&project["id"]);

    let refused = places.call("agents.task", Some(project), json!({}));
    assert_eq!(refusal(&refused), "invalid");
    let nowhere = places
        .banda(&["follow", "--project", &uuid::Uuid::now_v7().to_string()])
        .output()
        .unwrap();
    assert_eq!(refusal(&nowhere), "not_found");

    let mut follow = places
        .banda(&["follow", "--project", project, "--module", "agents"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let (heard, events) = mpsc::channel();
    let lines = BufReader::new(follow.stdout.take().unwrap());
    std::thread::spawn(move || {
        for line in lines.lines().map_while(Result::ok) {
            let _ = heard.send(serde_json::from_str::<Value>(&line).unwrap());
        }
    });

    let sent = places.ok(
        "agents.send",
        Some(project),
        json!({ "harness": "fake", "text": "hello" }),
    );
    let mut kinds = Vec::new();
    while kinds.last().map(String::as_str) != Some("turn.ended") {
        let event = events
            .recv_timeout(Duration::from_secs(30))
            .expect("the turn ends");
        kinds.push(text(&event["kind"]).to_owned());
    }
    follow.kill().unwrap();
    follow.wait().unwrap();
    // The Harness says its slash commands as its session opens: in the
    // turn's first offer, or in another as the turn runs, as it is quick.
    let mut offered = false;
    kinds.retain(|kind| kind != "thread.offered" || !std::mem::replace(&mut offered, true));
    // Where the Task stands is said after each change, as the engine comes
    // to it (ADR 0169), and so are what a Person may do in it (ADR 0170)
    // and its row (P4-5).
    let after = ["thread.stands", "thread.can", "thread.listed"];
    kinds.retain(|kind| !after.contains(&kind.as_str()));
    assert_eq!(
        kinds,
        [
            "thread.started",
            "message.posted",
            "turn.started",
            // Its session opened and was told of Banda (ADR 0165).
            "thread.told",
            "thread.offered",
            "thought.grew",
            "reply.grew",
            "turn.ended",
        ]
    );

    let view = places.ok(
        "agents.task",
        Some(project),
        json!({ "thread": sent["task"] }),
    );
    let last = view["items"].as_array().unwrap().last().unwrap();
    assert_eq!(last["body"]["text"], "You said: hello");

    // The CLI asks strictly: a mistyped field is refused by its name, for
    // a module's method and for the kernel's own, which takes none (ADR
    // 0171, decision 4).
    let mistyped = places.call("agents.tasks", Some(project), json!({ "scpe": "person" }));
    assert_eq!(refusal(&mistyped), "invalid");
    assert!(String::from_utf8_lossy(&mistyped.stderr).contains("takes no `scpe`"));
    let extra = places.call("projects.list", None, json!({ "extra": 1 }));
    assert_eq!(refusal(&extra), "invalid");
    // Nor is a list read as a method's fields in order, or an empty one
    // as none given.
    for list in [json!([]), json!(["person"]), json!("person")] {
        let listed = places.call("agents.tasks", Some(project), list);
        assert_eq!(refusal(&listed), "invalid");
        let said = String::from_utf8_lossy(&listed.stderr).into_owned();
        assert!(said.contains("one JSON object"), "{said}");
        assert!(said.contains("It takes `scope`"), "{said}");
    }
    // A malformed call is told the next step (decision 7): what the
    // method takes, or the methods near a name that is none.
    let said = String::from_utf8_lossy(&mistyped.stderr).into_owned();
    assert!(said.contains("It takes `scope`"), "{said}");
    assert!(said.contains("`banda methods agents.tasks`"), "{said}");
    let unknown = places.call("agents.taks", Some(project), json!({}));
    assert_eq!(refusal(&unknown), "invalid");
    let said = String::from_utf8_lossy(&unknown.stderr).into_owned();
    assert!(said.contains("Near it: agents.task"), "{said}");
    assert!(said.contains("`banda methods` lists them all."), "{said}");

    // A log and a stream end when asked (ADR 0171): after so many lines,
    // or once none came for a while. A stream's pieces are lines of JSON.
    let read = |output: Output| {
        assert!(output.status.success(), "{output:?}");
        let said = String::from_utf8(output.stdout).unwrap();
        let lines = said.lines().map(|line| serde_json::from_str(line).unwrap());
        lines.collect::<Vec<Value>>()
    };
    let lines = |args: &[&str]| read(places.banda(args).output().unwrap());
    let two = lines(&["follow", "--project", project, "--count", "2"]);
    assert_eq!(two.len(), 2);
    assert_eq!(two[1]["seq"], 2);
    // With none named it is the Project the command runs in, as an Agent's
    // shell says; `--machine` is the machine's there too, and another
    // machine's Project is named (#5326).
    let in_shell = |args: &[&str]| {
        let mut follow = places.banda(args);
        follow.env("BANDA_PROJECT", project).output().unwrap()
    };
    assert_eq!(read(in_shell(&["follow", "--count", "2"])), two);
    let machine = read(in_shell(&["follow", "--machine", "--until-idle=0.3"]));
    assert!(machine.iter().all(|event| event["kind"] != "turn.ended"));
    let there = in_shell(&["--host", "devbox", "follow", "--count", "1"]);
    assert_eq!(refusal(&there), "invalid");
    let nowhere = places.banda(&["follow", "--count", "1"]).output().unwrap();
    assert_eq!(refusal(&nowhere), "invalid");
    let all = lines(&["follow", "--project", project, "--until-idle=0.3"]);
    assert!(all.len() > 2, "{all:?}");
    let none = lines(&[
        "follow",
        "--project",
        project,
        "--kind",
        "nobody.says.this",
        "--until-idle",
    ]);
    assert!(none.is_empty(), "{none:?}");
    // A place the log has not come to is of another log (#3783): it ends
    // at once, and says where to go on from.
    let past = ["follow", "--project", project, "--after", "999999999"];
    let past = places.banda(&past).output().unwrap();
    let said = String::from_utf8_lossy(&past.stderr).into_owned();
    assert!(
        !past.status.success() && said.contains("--after 0"),
        "{said}"
    );
    let watched = lines(&["call", "git.watch", "--project", project, "--count", "1"]);
    assert_eq!(watched.len(), 1, "{watched:?}");
    assert!(watched[0].get("ok").is_none(), "{watched:?}");
    let mut once = places.banda(&["call", "projects.list", "--count", "1"]);
    let once = once.output().unwrap();
    assert_eq!(refusal(&once), "invalid");
    let mut once = places.banda(&["call", "agents.tasks", "--project", project, "--count=1"]);
    let once = once.output().unwrap();
    assert_eq!(refusal(&once), "invalid");
    assert!(String::from_utf8_lossy(&once.stderr).contains("is not a stream"));
    // One the engine refuses says so, however soon it was to end; and a
    // stream called with no end asked is heard all the same.
    let nowhere = uuid::Uuid::now_v7().to_string();
    let mut refused = places.banda(&["call", "git.watch", "--project", &nowhere, "--count", "0"]);
    assert_eq!(refusal(&refused.output().unwrap()), "not_found");
    let mut watch = places.banda(&["call", "git.watch", "--project", project]);
    let mut watch = watch.stdout(Stdio::piped()).spawn().unwrap();
    let mut first = String::new();
    let mut said = BufReader::new(watch.stdout.take().unwrap());
    said.read_line(&mut first).unwrap();
    assert!(serde_json::from_str::<Value>(&first).unwrap().is_object());
    watch.kill().unwrap();
    watch.wait().unwrap();

    let file = places.state.join("engine.json");
    let real = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        real.replace(text(&running["secret"]), &"0".repeat(64)),
    )
    .unwrap();
    let stranger = places.call("projects.list", None, json!({}));
    assert_eq!(refusal(&stranger), "forbidden", "a wrong secret is refused");
    std::fs::write(&file, real).unwrap();

    // The window closes: the engine stops and says it no longer runs.
    drop(stdin);
    assert!(engine.wait().unwrap().success());
    assert!(!places.state.join("engine.json").exists());
    let gone = places.call("projects.list", None, json!({}));
    // No engine answers: 69, apart from a wrong command line's 2.
    assert_eq!(gone.status.code(), Some(69), "{gone:?}");
}

#[test]
fn a_resend_with_its_command_id_answers_what_it_did() {
    let places = Places::new();
    let (mut engine, stdin, _) = places.serve();
    let project = places.ok("projects.create", None, json!({ "name": "Work" }));
    let project = text(&project["id"]);

    // As the CLI says to repeat a call cut short (ADR 0082, decision 4): a
    // file made once answers the same, not "already there".
    let command = uuid::Uuid::now_v7().to_string();
    let make = |name: &str| {
        let params = json!({ "dir": "", "name": name, "kind": "file" }).to_string();
        (places.banda(&["call", "files.make", "--params", &params]))
            .args(["--project", project, "--command", &command])
            .output()
            .unwrap()
    };
    let first = make("a.txt");
    assert!(first.status.success(), "{first:?}");
    let again = make("a.txt");
    assert!(again.status.success(), "{again:?}");
    assert_eq!(again.stdout, first.stdout);
    assert_eq!(refusal(&make("b.txt")), "conflict", "another call, one ID");

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

/// A machine's engine serves its machine's look (ADR 0146, decision 2):
/// `look.read` answers what `banda look` prints there, again after
/// `look.toml` changed, and `look.themes` lists what `banda look themes`
/// does.
#[test]
fn the_engine_serves_the_look_banda_look_prints() {
    let places = Places::new();
    std::fs::create_dir_all(&places.config).unwrap();
    let look_toml = places.config.join("look.toml");
    std::fs::write(&look_toml, "theme = \"banda\"\n[tile]\nborder = 3\n").unwrap();
    let (mut engine, stdin, _) = places.serve();
    // No compositor's socket, as a machine's service has none.
    let printed = |args: &[&str]| {
        let look = (places.banda(args))
            .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
            .output()
            .unwrap();
        assert!(look.status.success(), "{look:?}");
        look.stdout
    };
    let prints = || serde_json::from_slice::<Value>(&printed(&["look"])).unwrap();
    let serves = |border: &str| {
        wait_for(Duration::from_secs(20), || {
            let read = places.ok("look.read", None, Value::Null);
            (read["vars"]["--tile-border"] == border && read == prints()).then_some(())
        })
    };
    assert!(
        serves("3px").is_some(),
        "look.read is not what banda look prints"
    );

    std::fs::write(&look_toml, "theme = \"banda\"\n[tile]\nborder = 5\n").unwrap();
    assert!(
        serves("5px").is_some(),
        "look.read did not follow look.toml"
    );

    let listed: Vec<Value> = String::from_utf8(printed(&["look", "themes"]))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(places.ok("look.themes", None, Value::Null), json!(listed));

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

/// An Account is its machine's (ADR 0108, decisions 1 and 2): two engines
/// can each have one with the same ID, and what one is asked changes that
/// machine's files, and the other's stay as they were.
#[test]
fn a_change_to_an_account_stays_on_its_machine() {
    let (here, there) = (Places::new(), Places::new());
    let (mut one, one_in, _) = here.serve();
    let (mut other, other_in, _) = there.serve();
    for places in [&here, &there] {
        let claude = json!({ "file": "harnesses.toml", "key": "harness.claude", "value": "{ name = \"Claude Code\" }" });
        places.ok("keys.settings_set", None, claude);
        let work = json!({ "harness": "claude", "id": "work", "name": "Work" });
        let added = places.ok("harnesses.connect_account", None, work);
        assert_eq!(added["id"], "work");
    }
    let harnesses =
        |places: &Places| std::fs::read_to_string(places.config.join("harnesses.toml")).unwrap();
    let agents = |places: &Places| {
        std::fs::read_to_string(places.config.join("agents.toml")).unwrap_or_default()
    };
    let (files, starts) = (harnesses(&here), agents(&here));

    let renamed = there.ok(
        "harnesses.update_account",
        None,
        json!({ "harness": "work", "name": "Client" }),
    );
    assert_eq!(renamed["name"], "Client");
    there.ok(
        "harnesses.set_start",
        None,
        json!({ "role": "account", "harness": "work" }),
    );

    assert!(harnesses(&there).contains("Client"));
    assert!(agents(&there).contains("account = \"work\""));
    assert_eq!(harnesses(&here), files, "the other machine's list stays");
    assert_eq!(agents(&here), starts, "the other machine's start stays");

    for (engine, stdin) in [(&mut one, one_in), (&mut other, other_in)] {
        drop(stdin);
        engine.wait().unwrap();
    }
}

/// A machine says what its Accounts are in one answer, and tells each
/// change of it as `list_changed`, a rename too, which ends no Turn and so
/// is never an `account_changed` (ADR 0108, decision 4).
#[test]
fn the_accounts_are_one_answer_told_again_as_the_list_changes() {
    let places = Places::new();
    let (mut engine, stdin, _) = places.serve();
    let claude = json!({ "file": "harnesses.toml", "key": "harness.claude", "value": "{ name = \"Claude Code\" }" });
    places.ok("keys.settings_set", None, claude);
    let work = json!({ "harness": "claude", "id": "work", "name": "Work" });
    places.ok("harnesses.connect_account", None, work);
    let start = |role: &str, id: &str| json!({ "role": role, "harness": id });
    places.ok("harnesses.set_start", None, start("account", "work"));

    let said = places.ok("harnesses.accounts", None, json!({}));
    assert_eq!(
        (&said["default"], &said["fallback"]),
        (&json!("work"), &Value::Null)
    );
    // Named as its program, whatever its own entry is called; the host's
    // Omarchy may add accounts of its own, so the next name is not said.
    let harnesses = said["harnesses"].as_array().unwrap();
    let claude = harnesses.iter().find(|one| one["id"] == "claude").unwrap();
    assert_eq!(claude["title"], "Claude Code", "{said}");

    let at = said["at"].to_string();
    let mut follow = places
        .banda(&[
            "follow",
            "--machine",
            "--module",
            "harnesses",
            "--after",
            &at,
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let (heard, events) = mpsc::channel();
    let lines = BufReader::new(follow.stdout.take().unwrap());
    std::thread::spawn(move || {
        for line in lines.lines().map_while(Result::ok) {
            let _ = heard.send(serde_json::from_str::<Value>(&line).unwrap());
        }
    });
    let told = |what: &str| {
        let event = (events.recv_timeout(Duration::from_secs(10)))
            .unwrap_or_else(|_| panic!("{what} is told"));
        assert_eq!(event["kind"], "list_changed", "{what}: {event}");
    };
    // What the setting up told late is let go of first, so each change
    // below hears its own.
    while events.recv_timeout(Duration::from_secs(1)).is_ok() {}

    places.ok(
        "harnesses.update_account",
        None,
        json!({ "harness": "work", "name": "Client" }),
    );
    told("a rename");
    let by_hand = json!({ "file": "agents.toml", "key": "start.fallback", "value": "\"claude\"" });
    places.ok("keys.settings_set", None, by_hand);
    told("a fallback written in the file");
    let said = places.ok("harnesses.accounts", None, json!({}));
    assert_eq!(
        (&said["default"], &said["fallback"]),
        (&json!("work"), &json!("claude"))
    );

    // The default is not its own fallback, and an account that is off
    // takes no role.
    let same = places.call("harnesses.set_start", None, start("fallback", "work"));
    assert_eq!(refusal(&same), "invalid");
    let off = json!({ "harness": "claude", "enabled": false });
    places.ok("harnesses.update_account", None, off);
    told("an account turned off");
    let said = places.ok("harnesses.accounts", None, json!({}));
    assert_eq!(said["fallback"], Value::Null, "{said}");
    let refused = places.call("harnesses.set_start", None, start("account", "claude"));
    assert_eq!(refusal(&refused), "invalid");

    follow.kill().unwrap();
    follow.wait().unwrap();
    drop(stdin);
    engine.wait().unwrap();
}

/// Beside its API, the engine serves a file's bytes, and a page into a
/// frame, by the token `bytes.issue` gave (ADR 0106, step 4a).
#[test]
fn the_engine_serves_a_files_bytes_and_a_page_by_the_token_it_gave() {
    let places = Places::new();
    let (mut engine, stdin, running) = places.serve();
    let port = running["port"].as_u64().unwrap();
    let project = places.ok("projects.create", None, json!({ "name": "Work" }));
    let folder = Path::new(text(&project["folder"]));
    std::fs::write(folder.join("a.png"), "png").unwrap();
    std::fs::write(folder.join("index.html"), "<p>hi</p>").unwrap();
    let issue = |path: &str, used: &str| {
        let params = json!({ "path": path, "use": used });
        let issued = places.ok("bytes.issue", Some(text(&project["id"])), params);
        text(&issued["token"]).to_owned()
    };
    let media = issue("a.png", "media");
    let (status, _, body) = get(port, &format!("/b/{media}"), &[]);
    assert_eq!((status.as_str(), body.as_str()), ("HTTP/1.1 200 OK", "png"));

    // A frame's navigation, as Electron's handler hears it.
    let frame = ["Upgrade-Insecure-Requests: 1"];
    let page = issue("index.html", "page");
    let (status, head, body) = get(port, &format!("/p/{page}"), &frame);
    assert_eq!(
        (status.as_str(), body.as_str()),
        ("HTTP/1.1 200 OK", "<p>hi</p>")
    );
    assert!(
        head.contains("content-security-policy: default-src 'none';"),
        "{head}"
    );
    assert!(head.contains("sandbox allow-scripts"), "{head}");
    let (status, _, _) = get(port, &format!("/p/{media}"), &frame);
    assert_eq!(
        status, "HTTP/1.1 404 Not Found",
        "a file's token is no page's"
    );
    let (status, _, _) = get(port, &format!("/b/{}", "0".repeat(64)), &[]);
    assert_eq!(status, "HTTP/1.1 404 Not Found", "a token never given");

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

#[test]
fn bad_params_are_refused_before_the_engine_is_reached() {
    let places = Places::new();
    let output = places
        .banda(&["call", "projects.list", "--params", "{not json"])
        .output()
        .unwrap();
    assert_eq!(refusal(&output), "invalid");
    // As a plain argument too, as `banda call projects.list '{}'`.
    let output = places
        .banda(&["call", "projects.list", "{not json"])
        .output()
        .unwrap();
    assert_eq!(refusal(&output), "invalid");
    // Given both ways, it is the command line that is wrong.
    let output = places
        .banda(&["call", "projects.list", "{}", "--params", "{}"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

/// `banda harness setup` is the engine's own setup (ADR 0140, decision
/// 2): what the engine refuses, it says on stderr, with nothing on stdout.
#[test]
fn banda_harness_setup_says_the_engines_refusal_for_a_harness_it_cannot_set_up() {
    let places = Places::new();
    let (_engine, _stdin, _) = places.serve();
    let refused = places
        .banda(&["harness", "setup", "fake"])
        .output()
        .unwrap();
    assert!(!refused.status.success(), "{refused:?}");
    assert!(refused.stdout.is_empty(), "{refused:?}");
    let said: Value = serde_json::from_slice(&refused.stderr).unwrap();
    let words = text(&said["error"]["message"]);
    assert!(words.contains("does not know how Fake is set up"), "{said}");
}

#[test]
fn banda_status_says_whether_the_engine_runs_and_banda_stop_quits_it() {
    let places = Places::new();
    let status = || {
        let said = places.banda(&["status"]).output().unwrap();
        assert!(said.status.success(), "{said:?}");
        serde_json::from_slice::<Value>(&said.stdout).unwrap()
    };
    let idle = status();
    assert_eq!(idle["running"], false, "{idle}");
    // And what the machine is, which another machine's Test shows, read
    // with no engine.
    assert!(idle["system"].is_string(), "{idle}");
    assert!(idle["named"]["name"].is_string(), "{idle}");
    assert!(idle["named"]["icon"].is_string(), "{idle}");
    // With no engine, it says so, and stops nothing.
    let none = places.banda(&["stop"]).output().unwrap();
    assert!(none.status.success(), "{none:?}");
    assert!(String::from_utf8_lossy(&none.stderr).contains("not running"));

    let (mut engine, _stdin, _) = places.serve();
    let now = status();
    assert_eq!(now["running"], true);
    assert_eq!(now["pid"], engine.id());
    assert!(now["since"].as_i64().unwrap() > 0, "{now}");
    assert!(now["version"].is_string(), "{now}");
    assert!(now.get("unit").is_none(), "a test's engine runs in no unit");
    assert!(now.get("secret").is_none());
    // The machine as its engine names it, in its welcome.
    assert_eq!(now["named"], idle["named"], "{now}");
    assert_eq!(now["system"], idle["system"], "{now}");
    // Whether the fence holds, as the engine said in its welcome.
    let fence = now["fence"]["fence"].as_str().unwrap_or_default();
    assert!(["holds", "missing"].contains(&fence), "{now}");

    // While an Agent works, Quit asks first; with no terminal to ask in,
    // it refuses and says how to stop it anyway.
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]).to_owned();
    let wait = json!({ "harness": "fake", "text": "wait" });
    places.ok("agents.send", Some(&work), wait);
    let working = || {
        let threads = places.ok("agents.tasks", Some(&work), json!({}));
        (threads["tasks"][0]["latest"]["state"] == "running").then_some(())
    };
    wait_for(Duration::from_secs(30), working).expect("the Agent works");
    let asked = places.banda(&["stop"]).output().unwrap();
    // `stop` is read by another machine's window: it says as it always did.
    let said = on_the_wire(&asked);
    assert_eq!(said["error"]["code"], "conflict");
    // In the words Quit says everywhere (ADR 0086, decision 3).
    let here = if cfg!(target_os = "macos") {
        "this Mac"
    } else {
        "this computer"
    };
    let question = format!("An Agent works on {here}. Quitting Banda stops it too.");
    assert!(
        text(&said["error"]["message"]).starts_with(&question),
        "{said}"
    );
    assert_eq!(status()["running"], true, "nothing was stopped");
    // An Agent cannot quit Banda.
    let by_agent = places
        .banda(&["stop", "--force"])
        .env("BANDA_ENGINE", "ws://127.0.0.1:1/ws")
        .env("BANDA_TOKEN", "0".repeat(64))
        .output()
        .unwrap();
    assert_eq!(on_the_wire(&by_agent)["error"]["code"], "forbidden");

    let stopped = places.banda(&["stop", "--force"]).output().unwrap();
    // banda stop comes to Windows with ADR 0090's step 10.
    if cfg!(windows) {
        let said = String::from_utf8_lossy(&stopped.stderr);
        assert!(said.contains("not on Windows yet"), "{stopped:?}");
        engine.kill().unwrap();
        return;
    }
    assert!(stopped.status.success(), "{stopped:?}");
    let Some(ended) = wait_for(Duration::from_secs(5), || engine.try_wait().unwrap()) else {
        engine.kill().unwrap();
        panic!("the engine did not stop");
    };
    assert!(ended.success(), "{ended:?}");
    assert_eq!(status()["running"], false);

    // The next engine knows the last one stopped: it keeps no crash.
    let (_engine, stdin, _) = places.serve();
    let problems = places.ok("problems.list", None, json!({}));
    assert_eq!(problems["problems"], json!([]), "{problems}");
    drop(stdin);
}

#[test]
fn banda_status_follow_says_who_works_and_who_waits_until_stdin_closes() {
    let places = Places::new();
    // With no engine it says so, and starts none.
    let idle = places.banda(&["status"]).output().unwrap();
    assert!(idle.status.success(), "{idle:?}");
    let idle: Value = serde_json::from_slice(&idle.stdout).unwrap();
    assert_eq!(idle["running"], false, "{idle}");
    assert!(idle.get("agents").is_none(), "{idle}");
    assert!(!places.state.join("engine.json").exists(), "none started");

    // Without a parent, stdin is not watched: with none, it goes on.
    let mut alone = places
        .banda(&["status", "--follow"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    let mut out = BufReader::new(alone.stdout.take().unwrap());
    out.read_line(&mut first).unwrap();
    let first: Value = serde_json::from_str(&first).unwrap();
    assert_eq!(first["running"], false, "{first}");
    assert!(alone.try_wait().unwrap().is_none(), "it goes on");
    alone.kill().unwrap();
    alone.wait().unwrap();

    let mut follow = places
        .banda(&["status", "--follow", "--with-parent"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdin = follow.stdin.take().unwrap();
    let (heard, said) = mpsc::channel();
    let lines = BufReader::new(follow.stdout.take().unwrap());
    std::thread::spawn(move || {
        for line in lines.lines().map_while(Result::ok) {
            let _ = heard.send(serde_json::from_str::<Value>(&line).unwrap());
        }
    });
    // The lines it prints, until one says what `until` looks for.
    let next_until = |until: &dyn Fn(&Value) -> bool| loop {
        let line = said
            .recv_timeout(Duration::from_secs(30))
            .expect("a line comes");
        if until(&line) {
            return line;
        }
    };
    // It says no engine runs, and waits for one.
    let first = next_until(&|_| true);
    assert_eq!(first["running"], false, "{first}");
    assert!(!places.state.join("engine.json").exists(), "none started");

    let (mut engine, engine_stdin, running) = places.serve();
    let line = next_until(&|line| line["running"] == true);
    assert_eq!(line["version"], running["version"], "{line}");
    assert_eq!(line["build"], running["build"], "{line}");
    assert_eq!(line["channel"], "local", "a checkout's: {line}");
    let calm = json!({
        "working": 0, "waiting": 0, "asking": 0, "failed": 0, "done": 0, "waits_on": 0,
        "threads": [],
    });
    assert_eq!(line["agents"], calm, "{line}");

    // A turn starts: one works.
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]).to_owned();
    let waits = json!({ "harness": "fake", "text": "wait" });
    let waiting = places.ok("agents.send", Some(&work), waits);
    let line = next_until(&|line| line["agents"]["working"] == 1);
    let rows = &line["agents"]["threads"];
    assert_eq!(rows[0]["thread"], waiting["task"], "{line}");
    assert_eq!(rows[0]["project"], json!(work), "{line}");
    assert_eq!(rows[0]["project_name"], "Work", "{line}");
    assert_eq!(rows[0]["stands"], json!({ "stand": "working" }), "{line}");
    assert_eq!(line["agents"]["waiting"], 0, "{line}");
    // Said once, it says the same.
    let once = places.banda(&["status"]).output().unwrap();
    assert!(once.status.success(), "{once:?}");
    let once: Value = serde_json::from_slice(&once.stdout).unwrap();
    assert_eq!(once["agents"]["working"], 1, "{once}");
    assert_eq!(once["agents"]["threads"][0]["thread"], waiting["task"]);

    // Another asks its Person: one waits, and comes first.
    let asks = json!({ "harness": "fake", "text": "ask" });
    let asking = places.ok("agents.send", Some(&work), asks);
    let line = next_until(&|line| line["agents"]["asking"] == 1);
    let agents = &line["agents"];
    assert_eq!(
        (&agents["working"], &agents["waiting"]),
        (&json!(1), &json!(1)),
        "{line}"
    );
    let [since, by] = ["since", "by"].map(|says| &agents["threads"][0]["stands"][says]);
    assert!(since.is_i64() && by.is_string(), "{line}");
    let order: Vec<_> = (agents["threads"].as_array().unwrap().iter())
        .map(|row| (row["thread"].clone(), row["stands"].clone()))
        .collect();
    assert_eq!(
        order,
        [
            (
                asking["task"].clone(),
                json!({ "stand": "turn", "calls": "asking", "since": since, "by": by })
            ),
            (waiting["task"].clone(), json!({ "stand": "working" })),
        ],
        "{line}"
    );

    // The engine goes: it says so, and waits for the next.
    drop(engine_stdin);
    assert!(engine.wait().unwrap().success());
    let gone = next_until(&|line| line["running"] == false);
    assert!(gone.get("agents").is_none(), "{gone}");
    assert!(follow.try_wait().unwrap().is_none(), "it goes on");

    // Its reader closes stdin: it ends.
    drop(stdin);
    let ended = wait_for(Duration::from_secs(10), || follow.try_wait().unwrap());
    let Some(ended) = ended else {
        follow.kill().unwrap();
        panic!("banda status --follow did not end with its stdin");
    };
    assert!(ended.success(), "{ended:?}");
}
