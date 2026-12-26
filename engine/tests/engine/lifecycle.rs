//! Engine lifecycle: carried adapters, SIGTERM, quit, moving onto a new binary and crashes.

use super::*;

/// The adapters Banda carries, as the harnesses' host package builds them
/// in this checkout (ADR 0059): built here when they are not yet, which
/// takes the workspace's npm packages (`pnpm install`).
fn carried_adapters() -> PathBuf {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../platform/harnesses/adapters");
    let dist = package.join("dist");
    if !dist.join("claude-agent-acp.mjs").is_file() {
        let built = Command::new("node")
            .arg("build.mjs")
            .current_dir(&package)
            .status()
            .expect("node runs");
        assert!(built.success(), "the adapters build: run `pnpm install`");
    }
    dunce::canonicalize(dist).unwrap()
}

// Its Claude Code is a `sh` script.
#[test]
fn an_engine_no_window_started_runs_claude_codes_adapter_with_its_shim_on_the_hosts_node() {
    let adapters = carried_adapters();
    let places = Places::new();
    // Banda's own Claude Code entry, with a stand-in of the Person's CLI
    // that only says its version: no model is asked.
    let cli = places._dir.path().join("claude");
    std::fs::write(&cli, "#!/bin/sh\necho '2.1.327 (Claude Code)'\n").unwrap();
    std::fs::set_permissions(&cli, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let list = format!(
        "[[harness]]\nid = \"claude\"\ncli = {{ program = {:?}, variable = \"CLAUDE_CODE_EXECUTABLE\" }}\n",
        cli.display().to_string()
    );
    std::fs::write(places.config.join("harnesses.toml"), list).unwrap();
    let (mut engine, stdin, _) = places.serve();

    // The engine set the program itself: the adapter its checkout built,
    // on the node it found on PATH, with no Electron's variable.
    let listed = places.ok("harnesses.list", None, json!({}));
    let claude = &listed[0];
    assert_eq!(claude["id"], "claude");
    let command: Vec<PathBuf> = (claude["command"].as_array().unwrap().iter())
        .map(|part| PathBuf::from(text(part)))
        .collect();
    assert_eq!(command.len(), 2, "{command:?}");
    assert_eq!(command[0], node());
    assert_eq!(
        dunce::canonicalize(&command[1]).unwrap(),
        adapters.join("claude-agent-acp.mjs")
    );
    let env = claude["env"].as_array().unwrap();
    assert!(!env.contains(&json!("ELECTRON_RUN_AS_NODE")), "{env:?}");
    // The bundle takes the SDK through Banda's shim, which alone reads
    // the folder of a Project's sessions (ADR 0078, decision 3).
    let bundle = std::fs::read_to_string(&command[1]).unwrap();
    assert!(
        bundle.contains("BANDA_CLAUDE_SESSIONS"),
        "the shim is in it"
    );

    // And it starts: the adapter answers who it is, run on that node.
    let account = places.ok("harnesses.account", None, json!({ "harness": "claude" }));
    let adapter = &account["account"]["adapter"];
    assert_eq!(adapter["version"], "0.118.1", "{account}");
    assert_eq!(account["account"]["cli"]["version"], "2.1.327");

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

#[test]
fn an_engine_with_a_parent_still_stops_on_sigterm() {
    let places = Places::new();
    let (mut engine, _stdin, _) = places.serve();
    let sent = Command::new("kill")
        .arg(engine.id().to_string())
        .status()
        .unwrap();
    assert!(sent.success());
    let Some(status) = wait_for(Duration::from_secs(5), || engine.try_wait().unwrap()) else {
        engine.kill().unwrap();
        panic!("the engine did not stop within five seconds");
    };
    assert!(status.success(), "{status:?}");
    assert!(!places.state.join("engine.json").exists());
}

/// A window's `banda start --with-parent`, asked to serve the engine as
/// its child, whatever service this system has: the program, and the
/// stdin that holds it.
fn started_for_a_window(places: &Places) -> (Child, ChildStdin) {
    let mut engine = places
        .banda(&["start", "--with-parent"])
        .env("BANDA_ENGINE_AS", "child")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdin = engine.stdin.take().unwrap();
    let mut line = String::new();
    BufReader::new(engine.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert!(line.contains("\"port\""), "{line}");
    (engine, stdin)
}

#[test]
fn a_window_quits_with_quit_banda_and_stays_for_any_other_stop_of_its_engine() {
    let places = Places::new();
    let ended = |engine: &mut Child| {
        wait_for(Duration::from_secs(10), || engine.try_wait().unwrap())
            .expect("the engine stops")
            .code()
    };
    // Stopped as its unit would be by hand: 3, and the window stays.
    let (mut engine, _stdin) = started_for_a_window(&places);
    let sent = Command::new("kill")
        .arg(engine.id().to_string())
        .status()
        .unwrap();
    assert!(sent.success());
    assert_eq!(ended(&mut engine), Some(3));
    // Quit Banda, as `banda stop` is: 0, and the window quits too.
    let (mut engine, _stdin) = started_for_a_window(&places);
    // The engine is this test's child, so its end is heard here while
    // `banda stop` waits for it to be gone.
    let stop = places
        .banda(&["stop", "--force"])
        .env("BANDA_ENGINE_AS", "child")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    assert_eq!(ended(&mut engine), Some(0));
    let stopped = stop.wait_with_output().unwrap();
    assert!(stopped.status.success(), "{stopped:?}");
    // The next run takes Quit's word away: stopped by hand again, 3.
    let (mut engine, _stdin) = started_for_a_window(&places);
    let sent = Command::new("kill")
        .arg(engine.id().to_string())
        .status()
        .unwrap();
    assert!(sent.success());
    assert_eq!(ended(&mut engine), Some(3));
}

/// An engine that moves onto another copy in its own place (ADR 0119,
/// decision 3) is the same engine to its window: the window's
/// `start --with-parent` follows it on, past the while it once waited for
/// it to go and then ended (code 2, and the window started it again), and
/// still ends with Quit Banda.
#[test]
fn a_window_follows_its_engine_on_as_it_moves_onto_another_copy() {
    let places = Places::new();
    // Moved only when asked, so the copy moved onto stays put.
    std::fs::write(places.config.join("machine.toml"), "updates = \"ask\"\n").unwrap();
    let copy = places._dir.path().join("data/engine/99.0.0");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_banda"), copy.join("banda")).unwrap();
    std::fs::write(copy.join("version"), "99.0.0").unwrap();
    // The machine's service, as a unit or a job runs it: not a child.
    // Stopped however the test ends, so no engine outlives it.
    let mut engine = Ends(places.banda(&["serve"]).spawn().unwrap());
    let running = || {
        let out = places.banda(&["status"]).output().unwrap();
        let said: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
        (said["running"] == true).then_some(said)
    };
    let before = wait_for(Duration::from_secs(10), running).expect("the engine answers");
    let mut window = Ends(
        places
            .banda(&["start", "--with-parent"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let window = &mut window.0;
    let _stdin = window.stdin.take().unwrap();
    let mut line = String::new();
    BufReader::new(window.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert!(line.contains("\"port\""), "{line}");

    let moved = places
        .banda(&["update", "--now", "--force"])
        .output()
        .unwrap();
    assert!(moved.status.success(), "{moved:?}");
    let after = wait_for(Duration::from_secs(10), || {
        running().filter(|said| said["since"] != before["since"])
    })
    .expect("the engine moved");
    assert_eq!(after["pid"], before["pid"], "the same process");

    // Past the while the follower once waited before it ended.
    std::thread::sleep(Duration::from_secs(22));
    assert!(
        window.try_wait().unwrap().is_none(),
        "the window's follower ended as the engine moved"
    );
    // The engine is this test's child, so its end is heard here while
    // `banda stop` waits for it to be gone.
    let stop = places
        .banda(&["stop", "--force"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(Duration::from_secs(25), || engine.0.try_wait().unwrap()).expect("the engine stops");
    let stop = stop.wait_with_output().unwrap();
    assert!(stop.status.success(), "{stop:?}");
    let ended = wait_for(Duration::from_secs(10), || window.try_wait().unwrap())
        .expect("the follower ends with Quit Banda");
    assert_eq!(ended.code(), Some(0), "the window quits too");
}

/// A terminal goes on in the engine an update moved onto (ADR 0175,
/// decision 5): its program runs on in the terminals' holder, and a
/// window that drew it hears only what it missed. After a crash it goes
/// on too, drawn again; Quit ends it, with its holder.
#[test]
fn a_terminal_goes_on_across_an_engines_move_onto_another_copy() {
    let places = Places::new();
    std::fs::write(places.config.join("machine.toml"), "updates = \"ask\"\n").unwrap();
    let copy = places._dir.path().join("data/engine/99.0.0");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_banda"), copy.join("banda")).unwrap();
    std::fs::write(copy.join("version"), "99.0.0").unwrap();
    let mut engine = Ends(places.banda(&["serve"]).spawn().unwrap());
    let running = || {
        let out = places.banda(&["status"]).output().unwrap();
        let said: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
        (said["running"] == true).then_some(said)
    };
    let before = wait_for(Duration::from_secs(10), running).expect("the engine answers");
    let project = places.ok("projects.create", None, json!({ "name": "Work" }));
    let project = text(&project["id"]);
    let terminal = "01a25600-0000-7000-8000-000000000175";
    let open = json!({ "terminal": terminal, "program": "sh", "env": { "PS1": "$ " } });
    places.ok("terminal.open", Some(project), open);
    let typed = |line: &str| {
        let write = json!({ "terminal": terminal, "data": line });
        places.ok("terminal.write", Some(project), write);
    };
    // What a window watching from `after` hears, till a piece holds `wanted`.
    let watched = |after: Value, wanted: &str| {
        let params = json!({ "terminal": terminal, "after": after }).to_string();
        let mut watch = (places.banda(&["call", "terminal.watch", &params, "--project", project]))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (heard, said) = mpsc::channel();
        let lines = BufReader::new(watch.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in lines.lines().map_while(Result::ok) {
                let _ = heard.send(serde_json::from_str::<Value>(&line).unwrap_or_default());
            }
        });
        let mut pieces = Vec::new();
        while !(pieces.iter()).any(|piece: &Value| piece.to_string().contains(wanted)) {
            pieces.push(said.recv_timeout(Duration::from_secs(20)).expect("a piece"));
        }
        watch.kill().unwrap();
        watch.wait().unwrap();
        pieces
    };
    typed("printf 'A%sB\\n' 1\n");
    let pieces = watched(Value::Null, "A1B");
    // How far that window drew.
    let run = pieces[0]["drawn"]["run"].clone();
    let at =
        (pieces.iter()).filter_map(|piece| piece["at"].as_u64().or(piece["drawn"]["at"].as_u64()));
    let drawn = json!({ "run": run, "at": at.max().unwrap() });

    let moved = places
        .banda(&["update", "--now", "--force"])
        .output()
        .unwrap();
    assert!(moved.status.success(), "{moved:?}");
    wait_for(Duration::from_secs(10), || {
        running().filter(|said| said["since"] != before["since"])
    })
    .expect("the engine moved");
    typed("printf 'A%sB\\n' 2\n");
    let pieces = watched(drawn, "A2B");
    assert_eq!(pieces[0]["kind"], "resumed", "{pieces:?}");
    let missed = pieces.iter().map(Value::to_string).collect::<String>();
    assert!(!missed.contains("A1B"), "{missed}");
    let at = (pieces.iter()).filter_map(|piece| piece["at"].as_u64());
    let drawn = json!({ "run": run, "at": at.max().unwrap() });

    // A crash: the next engine draws it again from what its holder kept,
    // and says so (decision 6).
    engine.0.kill().unwrap();
    engine.0.wait().unwrap();
    let mut engine = Ends(places.banda(&["serve"]).spawn().unwrap());
    wait_for(Duration::from_secs(10), running).expect("the engine answers again");
    let pieces = watched(drawn, "A2B");
    assert_eq!(pieces[0]["kind"], "snapshot", "{pieces:?}");
    assert_eq!(pieces[0]["redrawn"], true, "{pieces:?}");

    // Quit ends it, and its holder (decision 9). The engine is reaped as
    // `banda stop` waits for it: off Linux, a zombie seems to run.
    let mut stop = places.banda(&["stop", "--force"]).spawn().unwrap();
    wait_for(Duration::from_secs(25), || engine.0.try_wait().unwrap()).expect("the engine stops");
    let stop = stop.wait().unwrap();
    assert!(stop.success(), "{stop:?}");
    wait_for(Duration::from_secs(10), || {
        let prefix = format!("hold-v{}.", banda_environments::hold::VERSION);
        let held = (std::fs::read_dir(&places.state).unwrap().flatten())
            .any(|entry| entry.file_name().to_string_lossy().starts_with(&prefix));
        (!held).then_some(())
    })
    .expect("its holder ends with it");
}

#[test]
fn an_engine_that_was_killed_is_kept_as_a_crash_by_the_next() {
    let places = Places::new();
    let (mut engine, _stdin, _) = places.serve();
    engine.kill().unwrap();
    engine.wait().unwrap();
    let (mut engine, stdin, _) = places.serve();
    let problems = places.ok("problems.list", None, json!({}));
    let kinds: Vec<_> = (problems["problems"].as_array().unwrap().iter())
        .map(|problem| text(&problem["kind"]).to_owned())
        .collect();
    assert_eq!(kinds, ["crash"], "{problems}");
    drop(stdin);
    assert!(engine.wait().unwrap().success());
}
