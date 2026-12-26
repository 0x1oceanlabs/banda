//! The `banda` program as a window and a script use it: `serve` with a
//! parent, then `call` and `follow` over the API; `banda mcp` as a Harness
//! starts it for an Agent; and `banda` as an Agent runs it in its shell,
//! under its pass. The Harness is the fake agent from `tools/fake-agent`.

mod common;

use banda_harnesses::carried::{ADAPTERS_VARIABLE, NODE_VARIABLE};
#[cfg(unix)]
use common::git;
use common::{fake_harness, wait_for};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// Temporary places for one engine, with the fake agent as its only
/// Harness. The fake agent writes the MCP servers of its last new session
/// in `mcp`, and what its Agent's shell would be handed for `banda` in
/// `shells`.
struct Places {
    _dir: tempfile::TempDir,
    root: PathBuf,
    state: PathBuf,
    config: PathBuf,
    mcp: PathBuf,
    shells: PathBuf,
}

impl Places {
    fn new() -> Places {
        let dir = tempfile::tempdir().unwrap();
        common::own_top(dir.path());
        let (root, state, config) = (
            dir.path().join("root"),
            dir.path().join("state"),
            dir.path().join("config"),
        );
        let (mcp, shells) = (dir.path().join("mcp.json"), dir.path().join("shells.json"));
        fake_harness(&config, &shells, Some(&mcp));
        Places {
            _dir: dir,
            root,
            state,
            config,
            mcp,
            shells,
        }
    }

    fn banda(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_banda"));
        command
            .args(args)
            .env("BANDA_ROOT", &self.root)
            .env("BANDA_DATA", self._dir.path().join("data"))
            .env("BANDA_STATE", &self.state)
            .env("BANDA_CONFIG", &self.config)
            .env("BANDA_CACHE", self._dir.path().join("cache"))
            .env("BANDA_THUMBNAILS", "")
            .env("BANDA_LOG", "warn")
            // A title's run would open a session of its own, whose MCP
            // servers and shells these tests read (ADR 0118).
            .env("BANDA_AUTO_TITLE", "off")
            // The test's own engine, as its owner, wherever the tests run:
            // in an Agent's shell too, which hands `banda` a pass and names
            // its Project.
            // A checkout's engine is the window's child, or a `banda
            // serve` of the test's own: never the session's service.
            .env_remove("BANDA_ENGINE_AS")
            // No window started it: no Node nor adapters named, as for a
            // `banda serve` run in a shell.
            .env_remove(NODE_VARIABLE)
            .env_remove(ADAPTERS_VARIABLE)
            .env_remove("ELECTRON_RUN_AS_NODE");
        for variable in common::AGENTS {
            command.env_remove(variable);
        }
        command
    }

    /// `banda` as an Agent runs it in its shell, with the variables its
    /// session or its Harness's process hands it.
    fn agent(&self, variables: &Value, args: &[&str]) -> Command {
        let mut command = self.banda(args);
        for name in ["BANDA_TOKEN", "BANDA_ENGINE"] {
            command.env(name, text(&variables[name]));
        }
        command
    }

    fn as_agent(&self, variables: &Value, args: &[&str]) -> Output {
        self.agent(variables, args).output().unwrap()
    }

    /// Starts `banda serve --with-parent` and reads the line that says
    /// where it listens.
    fn serve(&self) -> (Child, ChildStdin, Value) {
        self.serve_with(&[])
    }

    /// [`Places::serve`], with `variables` in the engine's own environment.
    fn serve_with(&self, variables: &[(&str, &str)]) -> (Child, ChildStdin, Value) {
        let mut engine = self
            .banda(&["serve", "--with-parent"])
            .envs(variables.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = engine.stdin.take().unwrap();
        let mut line = String::new();
        BufReader::new(engine.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        (engine, stdin, serde_json::from_str(&line).unwrap())
    }

    fn call(&self, method: &str, project: Option<&str>, params: Value) -> Output {
        let params = params.to_string();
        let mut args = vec!["call", method, &params];
        if let Some(project) = project {
            args.extend(["--project", project]);
        }
        self.banda(&args).output().unwrap()
    }

    /// Calls a method that must succeed, and returns what it answered.
    fn ok(&self, method: &str, project: Option<&str>, params: Value) -> Value {
        let output = self.call(method, project, params);
        assert!(output.status.success(), "{method}: {output:?}");
        let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
        answer["ok"].clone()
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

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

/// What `start`, `status` or `stop` said as it was refused: on stdout, with
/// exit 1, as another machine's window reads it (ADR 0171, decision 5).
fn on_the_wire(output: &Output) -> Value {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// What a command that was refused said: its one line of JSON on stderr.
fn refused(output: &Output) -> Value {
    let said = String::from_utf8_lossy(&output.stderr);
    let line = said.lines().rev().find(|line| line.starts_with('{'));
    serde_json::from_str(line.unwrap_or_else(|| panic!("{output:?}"))).unwrap()
}

/// The code of a refusal: on stderr, stdout left empty, and the exit code
/// its own (ADR 0171, decisions 5 and 6).
fn refusal(output: &Output) -> String {
    assert!(output.stdout.is_empty(), "{output:?}");
    let answer = refused(output);
    let code = text(&answer["error"]["code"]).to_owned();
    let exit = match code.as_str() {
        "not_found" => 4,
        "forbidden" => 5,
        "conflict" => 6,
        "may_have_run" => 7,
        _ => 1,
    };
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    code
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

/// `banda app` installs an App from a folder, lists it and removes it, and
/// `banda modules` prints it after Banda's own (ADR 0126, decision 5).
#[test]
fn banda_app_installs_an_app_from_a_folder_lists_it_and_removes_it() {
    let places = Places::new();
    let (mut engine, stdin, _) = places.serve();
    let folder = places._dir.path().join("clients");
    std::fs::create_dir_all(folder.join("migrations")).unwrap();
    let write = |file: &str, text: &str| std::fs::write(folder.join(file), text).unwrap();
    write(
        "app.toml",
        "id = \"clients\"\nname = \"Clients\"\nabout = \"The people I work with.\"\nversion = \"0.1.0\"\napi = 1\nentry = \"worker.mjs\"\n",
    );
    write(
        "methods.json",
        r#"{ "find": { "kind": "call", "about": "The clients in a city." } }"#,
    );
    write(
        "migrations/001.sql",
        "CREATE TABLE clients_people (name TEXT)",
    );
    write("worker.mjs", "export const methods = {}\n");
    let lines = |output: Output| -> Vec<Value> {
        assert!(output.status.success(), "{output:?}");
        (output.stdout.split(|byte| *byte == b'\n'))
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice(line).unwrap())
            .collect()
    };
    let banda = |args: &[&str]| places.banda(args).output().unwrap();

    // From where it runs, with no folder named.
    let installed = (places.banda(&["app", "install"]).current_dir(&folder))
        .output()
        .unwrap();
    let mut installed = lines(installed);
    assert_eq!(installed[0]["id"], "clients");
    // The engine serves it at once, in every Project.
    assert_eq!(installed[0]["runs"], true);
    assert_eq!(installed[0]["off"], json!([]));
    installed[0].as_object_mut().unwrap().remove("off");
    assert_eq!(lines(banda(&["app", "list"])), installed);
    let modules = lines(banda(&["modules"]));
    let clients = modules.last().unwrap();
    assert_eq!(clients["id"], "clients");
    assert_eq!(clients["fromBanda"], false);
    assert_eq!(clients["engine"][0]["tool"], "clients_find");
    assert!(modules.iter().any(|module| module["id"] == "apps"));

    // What is wrong in the folder is said, and nothing changes.
    write("methods.json", "{}x");
    let wrong = banda(&["app", "install", folder.to_str().unwrap()]);
    assert_eq!(refusal(&wrong), "invalid");
    assert_eq!(lines(banda(&["app", "list"])), installed);

    assert!(banda(&["app", "remove", "clients"]).status.success());
    assert!(lines(banda(&["app", "list"])).is_empty());

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

/// Story 2's road (ADR 0126): in one Thread an Agent writes an App in its
/// Project and installs it from its shell, with no click and no restart;
/// its own session hears its tools change and calls them, the Person
/// calls it as any App, and it is there after the engine starts again.
#[cfg(unix)]
#[test]
fn an_agent_writes_an_app_and_installs_it_and_its_session_calls_it_at_once() {
    let places = Places::new();
    let node = node();
    let node = [(NODE_VARIABLE, node.to_str().unwrap())];
    let (mut engine, stdin, _) = places.serve_with(&node);
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let (work, folder) = (
        text(&work["id"]).to_owned(),
        text(&work["folder"]).to_owned(),
    );
    places.ok(
        "agents.send",
        Some(&work),
        json!({ "harness": "fake", "text": "hello" }),
    );
    let read = |file: &Path| {
        let bytes = std::fs::read(file).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    };
    let shells = wait_for(Duration::from_secs(30), || read(&places.shells))
        .expect("the session told what its shells get");
    let servers = read(&places.mcp).expect("the session got its MCP servers");
    let said = |output: Output| -> Value {
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    };

    // The session's tools, before: none of the App's.
    let mut mcp = Mcp::start(&servers[0]);
    let hello = json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } });
    let welcome = mcp.ask(1, "initialize", hello)["result"].clone();
    assert_eq!(welcome["capabilities"]["tools"]["listChanged"], true);
    let names = |tools: &Value| -> Vec<String> {
        let tools = tools["result"]["tools"].as_array().unwrap();
        tools
            .iter()
            .map(|tool| text(&tool["name"]).to_owned())
            .collect()
    };
    let before = names(&mcp.ask(2, "tools/list", json!({})));
    assert!(!before.iter().any(|name| name.starts_with("habits_")));

    // In its shell, in its Project's folder: a new App, as written, and
    // installed under its pass. It runs at once.
    let in_shell = |args: &[&str]| {
        let mut banda = places.agent(&shells["session"], args);
        banda.current_dir(&folder).output().unwrap()
    };
    let written = said(in_shell(&["app", "new", "habits"]));
    assert_eq!(written["folder"], format!("{folder}/habits"));
    let checked = said(in_shell(&["app", "check", "habits"]));
    let tools = json!(["habits_add", "habits_list"]);
    let event = &checked["events"][0];
    assert_eq!(
        (&event["name"], &event["published"]),
        (&json!("added"), &json!(false))
    );
    let events = checked["events"].clone();
    let read =
        json!({ "id": "habits", "version": "0.1.0", "tools": tools, "events": events, "steps": 1 });
    assert_eq!(checked, read);
    let installed = said(in_shell(&["app", "install", "habits"]));
    assert_eq!(installed["id"], "habits");
    assert_eq!(
        (&installed["runs"], &installed["off"]),
        (&json!(true), &json!([]))
    );
    assert_eq!(installed["project"], json!(work));

    // Its session is told its tools changed, lists them, each with its
    // words and its schema, and calls them.
    let told = mcp.hears();
    assert_eq!(told["method"], "notifications/tools/list_changed");
    let tools = mcp.ask(3, "tools/list", json!({}));
    let tool = (tools["result"]["tools"].as_array().unwrap().iter())
        .find(|tool| tool["name"] == "habits_add")
        .expect("the App's command is a tool");
    assert!(text(&tool["description"]).starts_with("Adds an item"));
    assert_eq!(tool["inputSchema"]["required"], json!(["text"]));
    let (failed, kept) = mcp.call(4, "habits_add", json!({ "text": "walk" }));
    assert!(!failed, "{kept}");
    mcp.end();

    // The engine lists it, and the Person calls it as any App.
    let status = said(places.banda(&["status"]).output().unwrap());
    let apps = status["apps"].as_array().unwrap();
    let habits = json!({ "id": "habits", "version": "0.1.0", "api": 1 });
    assert_eq!(apps.last().unwrap(), &habits);
    let added = places.ok("habits.add", Some(&work), json!({ "text": "read" }));
    assert_eq!(added, json!({ "text": "read" }));
    let empty = places.call("habits.add", Some(&work), json!({ "text": " " }));
    assert_eq!(refusal(&empty), "invalid");

    // It is there after the engine starts again, with what it kept.
    drop(stdin);
    assert!(engine.wait().unwrap().success());
    let (mut engine, stdin, _) = places.serve_with(&node);
    let listed = said(places.banda(&["app", "list"]).output().unwrap());
    assert_eq!(listed["runs"], true);
    let kept = places.ok("habits.list", Some(&work), json!({}));
    let texts: Vec<_> = (kept.as_array().unwrap().iter())
        .map(|item| text(&item["text"]))
        .collect();
    assert_eq!(texts, ["walk", "read"]);

    // What it keeps reads without it: printed as lines, the last saying
    // it is whole, or written as the export's files.
    let export = || places.banda(&["export", "--app", "habits", "--project", &work]);
    let printed = export().output().unwrap();
    assert!(printed.status.success(), "{printed:?}");
    let lines: Vec<Value> = (printed.stdout.split(|byte| *byte == b'\n'))
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect();
    assert_eq!(lines[0]["file"], "app.json");
    let rows: Vec<_> = (lines.iter())
        .filter(|line| line["file"] == "habits_items.ndjson")
        .map(|line| text(&line["line"]["text"]))
        .collect();
    assert_eq!(rows, ["walk", "read"]);
    let done = json!({ "app.json": 1, "events.ndjson": 2, "habits_items.ndjson": 2 });
    assert_eq!(lines.last().unwrap(), &json!({ "done": done }));
    let to = places._dir.path().join("exported");
    let written = said(export().arg("--to").arg(&to).output().unwrap());
    assert_eq!(written["done"], done);
    let kept = std::fs::read_to_string(to.join("habits/habits_items.ndjson")).unwrap();
    assert_eq!(kept.lines().count(), 2);
    let head = std::fs::read_to_string(to.join("habits/app.json")).unwrap();
    assert!(serde_json::from_str::<Value>(&head).is_ok(), "{head}");
    let whole = std::fs::read_to_string(to.join("habits/done.json")).unwrap();
    let whole: Value = serde_json::from_str(&whole).unwrap();
    assert_eq!(whole, json!({ "done": done }));

    // A folder that holds something is refused: what an export before left
    // there would read as this one's (#5400).
    let again = export().arg("--to").arg(&to).output().unwrap();
    assert!(!again.status.success(), "{again:?}");
    let words = String::from_utf8_lossy(&again.stderr).into_owned();
    assert!(words.contains("holds something already"), "{words}");
    // One that cannot be written fails, and says so (#3122).
    let taken = places._dir.path().join("taken");
    std::fs::write(&taken, "a file").unwrap();
    let failed = export().arg("--to").arg(&taken).output().unwrap();
    assert!(!failed.status.success(), "{failed:?}");
    let words = String::from_utf8_lossy(&failed.stderr).into_owned();
    assert!(words.contains("The export is not whole"), "{words}");
    // A slip of the App's name is refused, and leaves no folder (#5400).
    let nowhere = places._dir.path().join("nowhere");
    let mut slip = places.banda(&["export", "--app", "habit", "--project", &work]);
    let slipped = slip.arg("--to").arg(&nowhere).output().unwrap();
    assert!(!slipped.status.success(), "{slipped:?}");
    assert!(!nowhere.exists());
    // Printed, a full disk fails it too, and a reader that left does not.
    #[cfg(target_os = "linux")]
    {
        let full = std::fs::File::options().write(true).open("/dev/full");
        let failed = export().stdout(full.unwrap()).status().unwrap();
        assert!(!failed.success());
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        assert!(export().stdout(writer).status().unwrap().success());
    }

    assert!(
        places
            .banda(&["app", "remove", "habits"])
            .status()
            .unwrap()
            .success()
    );
    let gone = places.call("habits.list", Some(&work), json!({}));
    assert_eq!(refusal(&gone), "invalid");

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

/// What the engine at `port` answers `GET path`, asked with `headers`:
/// its status line, its headers, and what follows them.
fn get(port: u64, path: &str, headers: &[&str]) -> (String, String, String) {
    use std::io::Read;
    let port = u16::try_from(port).unwrap();
    let mut socket = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let more: String = headers
        .iter()
        .map(|header| format!("{header}\r\n"))
        .collect();
    let asked =
        format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{more}Connection: close\r\n\r\n");
    socket.write_all(asked.as_bytes()).unwrap();
    let mut answer = String::new();
    socket.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let (status, head) = head.split_once("\r\n").unwrap_or((head, ""));
    (status.to_owned(), head.to_lowercase(), body.to_owned())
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

/// The adapters Banda carries, as the harnesses' host package builds them
/// in this checkout (ADR 0059): built here when they are not yet, which
/// takes the workspace's npm packages (`pnpm install`).
#[cfg(unix)]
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

/// The first `node` on this test's PATH.
#[cfg(unix)]
fn node() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    (std::env::split_paths(&path).map(|folder| folder.join("node")))
        .find(|node| node.is_file())
        .expect("a node on PATH")
}

// Its Claude Code is a `sh` script.
#[cfg(unix)]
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

#[cfg(unix)]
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
#[cfg(unix)]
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

#[cfg(unix)]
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
#[cfg(unix)]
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
#[cfg(unix)]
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

/// A process the test started, killed once the test is over.
#[cfg(unix)]
struct Ends(Child);

#[cfg(unix)]
impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `banda mcp` as a Harness runs it: the command, arguments and
/// environment a session was given. The fake agent takes a system prompt,
/// so its sessions' `banda mcp` starts as one that took Banda's facts (ADR 0165).
struct Mcp {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Mcp {
    fn start(server: &Value) -> Mcp {
        assert_eq!(server["name"], "banda");
        assert_eq!(server["args"], json!(["mcp", "--prompted"]));
        let mut command = Command::new(text(&server["command"]));
        command.args(["mcp", "--prompted"]).env("BANDA_LOG", "warn");
        for variable in server["env"].as_array().unwrap() {
            command.env(text(&variable["name"]), text(&variable["value"]));
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (stdin, stdout) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        Mcp {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        }
    }

    fn tell(&mut self, message: Value) {
        writeln!(self.stdin, "{message}").unwrap();
    }

    /// Sends a request and reads its answer, which must carry its ID.
    fn ask(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.tell(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// What it says next by itself: a notification.
    #[cfg(unix)]
    fn hears(&mut self) -> Value {
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    /// Calls a tool: whether it was an error, and its text.
    fn call(&mut self, id: u64, tool: &str, arguments: Value) -> (bool, String) {
        let params = json!({ "name": tool, "arguments": arguments });
        let result = self.ask(id, "tools/call", params)["result"].clone();
        let said = text(&result["content"][0]["text"]).to_owned();
        (result["isError"].as_bool().unwrap(), said)
    }

    fn end(mut self) {
        drop(self.stdin);
        assert!(self.child.wait().unwrap().success());
    }
}

#[test]
fn an_agent_reaches_banda_through_banda_mcp() {
    let places = Places::new();
    let (mut engine, stdin, _) = places.serve();
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]);
    let sent = places.ok(
        "agents.send",
        Some(work),
        json!({ "harness": "fake", "text": "hello" }),
    );
    let thread = text(&sent["task"]);

    // The session the agents module opened for the Thread got it.
    let servers = wait_for(Duration::from_secs(30), || {
        // One half written is read again.
        let bytes = std::fs::read(&places.mcp).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    })
    .expect("the session got its MCP servers");
    let server = &servers[0];
    let variables = server["env"].as_array().unwrap();
    let names: Vec<_> = variables.iter().map(|v| text(&v["name"])).collect();
    assert_eq!(names, ["BANDA_ENGINE", "BANDA_TOKEN"]);
    assert_eq!(text(&variables[1]["value"]).len(), 64);

    let mut mcp = Mcp::start(server);
    let hello = json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } });
    let welcome = mcp.ask(1, "initialize", hello)["result"].clone();
    assert_eq!(welcome["protocolVersion"], "2025-06-18");
    assert_eq!(welcome["serverInfo"]["name"], "banda");
    assert_eq!(text(&welcome["instructions"]), banda_skill::pointer());
    // A notification gets no answer: the next line answers the ping.
    mcp.tell(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    assert_eq!(mcp.ask(2, "ping", json!({}))["result"], json!({}));

    let tools = mcp.ask(3, "tools/list", json!({}))["result"]["tools"].clone();
    let names: Vec<_> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|t| text(&t["name"]))
        .collect();
    // In the list of Apps' order: the Apps', then the platform's.
    let arranging = ["panes", "open_pane", "move_pane", "close_pane"];
    assert_eq!(
        names,
        [
            &[
                "tasks",
                "read",
                "search",
                "send",
                "tell",
                "show_visual",
                "preview_visual",
                "draft_issue",
                "notify",
                "plan",
                "later",
                "wake",
                "wait",
                "ask_switch",
                "ask",
                "browser_tabs",
                "browser_snapshot",
                "browser_screenshot",
                "browser_open",
                "browser_navigate",
                "browser_act",
                "browser_wait_for",
                "browser_handoff",
                "browser_close",
                "link_pull_request",
                "unlink_pull_request",
                "list_task_pull_requests",
                "limits",
                "act",
                "problems",
                "problem",
                "find_issues",
                "screen_shot",
                "screen_windows"
            ][..],
            &arranging,
            &["skill"]
        ]
        .concat()
    );
    assert_eq!(tools[1]["inputSchema"]["required"], json!(["task"]));
    // An Agent pays for every tool's definition in each session, read or
    // not (ADR 0173, decision 5): what it lists has a budget, the whole
    // and each tool's. The numbers only fall: a tool that needs more
    // words says them in its answer, or is a command of `banda`.
    let sizes: Vec<(&str, usize)> = (tools.as_array().unwrap().iter())
        .map(|tool| {
            let said = [&tool["name"], &tool["description"], &tool["inputSchema"]];
            let size = said.iter().map(|part| part.to_string().len()).sum();
            (text(&tool["name"]), size)
        })
        .collect();
    let whole: usize = sizes.iter().map(|(_, size)| size).sum();
    assert!(
        // list: engine-tools-whole-bytes
        whole <= 34_800,
        "the tools' definitions are {whole} bytes, over their budget"
    );
    // list: engine-tool-bytes
    let long: Vec<_> = sizes.iter().filter(|(_, size)| *size > 3_100).collect();
    assert!(long.is_empty(), "over a tool's budget: {long:?}");
    // A tool's hints come from its method's line (ADR 0173, decision 2):
    // one that reads says so, and one that acts says nothing,
    // unless it does no harm.
    let marked = |mark: fn(&Value) -> bool| -> Vec<&str> {
        let tools = tools.as_array().unwrap().iter();
        tools
            .filter(|tool| mark(tool))
            .map(|tool| text(&tool["name"]))
            .collect()
    };
    let reads = marked(|tool| tool["annotations"] == json!({ "readOnlyHint": true }));
    assert_eq!(
        reads,
        [
            "tasks",
            "read",
            "search",
            "preview_visual",
            "browser_tabs",
            "browser_snapshot",
            "browser_screenshot",
            "browser_wait_for",
            "list_task_pull_requests",
            "limits",
            "problems",
            "problem",
            "find_issues",
            "screen_windows",
            "panes",
            "skill"
        ]
    );
    // A new one here is a claim to check: Codex's reviewer judges its
    // calls no more (ADR 0219).
    let harmless = marked(|tool| {
        tool["annotations"] == json!({ "destructiveHint": false, "openWorldHint": false })
    });
    assert_eq!(harmless, ["plan", "ask"]);
    assert_eq!(
        marked(|tool| !tool["annotations"].is_null()).len(),
        reads.len() + harmless.len(),
        "no other hint"
    );
    // The tools the brief names are kept loaded, for a client that puts
    // off the rest; `problems` among them, by the topic of its name.
    let kept = marked(|tool| tool["_meta"]["anthropic/alwaysLoad"] == true);
    let named = [
        "show_visual",
        "preview_visual",
        "plan",
        "later",
        "wake",
        "ask",
        "problems",
        "skill",
    ];
    assert_eq!(kept, named);
    // A tool's words are for its Agent, who reads no ADR and calls no
    // method by its own name (ADR 0173, decision 6): the tool's name says
    // it.
    // Those it does seldom too, whose words are their commands' help.
    let every = places.ok("projects.tools", None, json!({}));
    let methods: Vec<&str> = (every.as_array().unwrap().iter())
        .map(|tool| text(&tool["method"]))
        .collect();
    let mut inward = Vec::new();
    for tool in every.as_array().unwrap() {
        let words = tool.to_string();
        if words.contains("ADR ") {
            inward.push(format!("{}: an ADR", text(&tool["name"])));
        }
        for method in methods
            .iter()
            .filter(|method| words.contains(&format!("`{method}`")))
        {
            inward.push(format!("{}: {method}", text(&tool["name"])));
        }
    }
    assert_eq!(inward, Vec::<String>::new());

    // An Agent reads what broke in Banda, to look into it (ADR 0039).
    let (error, listed) = mcp.call(90, "problems", json!({}));
    assert!(!error, "{listed}");
    assert!(serde_json::from_str::<Value>(&listed).unwrap()["problems"].is_array());
    let (error, said) = mcp.call(91, "problem", json!({ "fingerprint": "0000" }));
    assert!(error, "{said}");
    // And how much of the limits is left, before a long task (ADR 0043).
    let (error, limits) = mcp.call(92, "limits", json!({}));
    assert!(!error, "{limits}");
    assert!(serde_json::from_str::<Value>(&limits).unwrap()["limits"].is_array());

    let (error, threads) = mcp.call(4, "tasks", json!({}));
    assert!(!error, "{threads}");
    let threads: Value = serde_json::from_str(&threads).unwrap();
    assert_eq!(threads["tasks"][0]["id"], thread);
    let (error, read) = mcp.call(5, "read", json!({ "task": thread }));
    assert!(!error, "{read}");
    assert_eq!(
        serde_json::from_str::<Value>(&read).unwrap()["task"]["id"],
        thread
    );

    let nowhere = uuid::Uuid::now_v7().to_string();
    let (error, said) = mcp.call(6, "read", json!({ "task": nowhere }));
    assert!(error);
    assert!(
        said.contains("There is no such Task. Nothing was done."),
        "{said}"
    );
    let (error, said) = mcp.call(7, "read", json!({ "task": "nope" }));
    assert!(error && said.contains("do not fit"), "{said}");
    // A tool's mistyped field is refused by its name, not passed over
    // (ADR 0171, decision 4).
    let (error, said) = mcp.call(70, "tasks", json!({ "scpe": "person" }));
    assert!(error && said.contains("takes no `scpe`"), "{said}");
    let (error, said) = mcp.call(8, "send", json!({ "task": thread, "text": "hi" }));
    assert!(error && said.contains("your own Task"), "{said}");
    let new_thread = json!({ "harness": "fake", "text": "hi" });
    let (error, said) = mcp.call(11, "send", new_thread.clone());
    assert!(!error, "{said}");
    let started = serde_json::from_str::<Value>(&said).unwrap()["task"].clone();
    assert_ne!(started, thread);
    // A request sent again is one command: it gets the first answer and
    // starts no other Thread (ADR 0082, decision 4).
    let (error, again) = mcp.call(11, "send", new_thread.clone());
    assert!(!error && again == said, "{again}");
    // Its receipt keeps a hash of the arguments: the same request ID that
    // asks otherwise, which MCP forbids, is refused and starts nothing.
    let otherwise = json!({ "harness": "fake", "text": "bye" });
    let (error, other) = mcp.call(11, "send", otherwise);
    assert!(error && other.contains("Refused (conflict)"), "{other}");
    // The name the tool had still answers, though no list shows it (ADR
    // 0138, decision 5).
    let (error, threads) = mcp.call(20, "threads", json!({}));
    assert!(!error, "{threads}");
    let threads: Value = serde_json::from_str(&threads).unwrap();
    assert_eq!(threads["tasks"].as_array().unwrap().len(), 2, "{threads}");

    // It puts its Thread on the screen, in its Project, without the focus.
    let shown = json!({ "kind": "agents.task", "args": { "thread": thread } });
    let (error, said) = mcp.call(12, "open_pane", shown);
    assert!(!error, "{said}");
    let (error, said) = mcp.call(13, "panes", json!({}));
    assert!(!error, "{said}");
    let seen: Value = serde_json::from_str(&said).unwrap();
    let pane = &seen[0]["columns"][0]["panes"][0];
    assert_eq!(
        (pane["project"].clone(), pane["yours"].clone()),
        (json!(work), json!(true))
    );
    // As a Group of its own, as the agents' window part says a Thread
    // opens (ADR 0065, decision 7).
    let arranged = places.ok("workspaces.list", None, json!({}));
    let column = &arranged["workspaces"][0]["columns"][0];
    assert_eq!(column["panes"][0]["id"], pane["id"]);
    assert!(column["group"].is_string(), "{column}");
    // What it opens with no place goes into that Group, as a Deck right of
    // the Thread: its session's pass names the Thread (ADR 0065, decision
    // 7; ADR 0083, decision 2).
    // A Diff with no scope would break for the Person: it is refused, and
    // told one (#486).
    let (error, said) = mcp.call(24, "open_pane", json!({ "kind": "git.diff", "args": {} }));
    assert!(error && said.contains("scope"), "{said}");
    let changes = json!({ "kind": "git.diff", "args": { "scope": { "kind": "changes" } } });
    let (error, said) = mcp.call(19, "open_pane", changes);
    assert!(!error, "{said}");
    let diff = serde_json::from_str::<Value>(&said).unwrap()["pane"].clone();
    let arranged = places.ok("workspaces.list", None, json!({}));
    let deck = &arranged["workspaces"][0]["columns"][1];
    assert_eq!(deck["panes"][0]["id"], diff, "{arranged}");
    assert_eq!(deck["group"], column["group"], "{deck}");
    assert_eq!(deck["display"], "deck", "{deck}");
    // A file opens by its path and a line alone: how it shows, and
    // editing it, are the Person's. Its path is held in no Project
    // (#1910).
    let file = |args: Value| json!({ "kind": "files.file", "args": args });
    let editing = file(json!({ "path": "README.md", "edit": true }));
    let (error, said) = mcp.call(21, "open_pane", editing);
    assert!(
        error && said.starts_with("Refused (forbidden): `edit` is your Person's to give"),
        "{said}"
    );
    let (error, said) = mcp.call(22, "open_pane", file(json!({ "line": 3 })));
    assert!(error && said.starts_with("Refused (invalid)"), "{said}");
    let outside = file(json!({ "path": "/etc/hostname", "line": 1 }));
    let (error, said) = mcp.call(23, "open_pane", outside);
    assert!(!error, "{said}");
    let (error, said) = mcp.call(
        14,
        "open_pane",
        json!({ "kind": "terminal.terminal", "args": {} }),
    );
    // A terminal with no line would be a shell opened as the Person: an
    // Agent's has one line typed, which the Person runs (ADR 0151).
    assert!(
        error && said.contains("your Person runs with Enter"),
        "{said}"
    );
    // The words a Thread's Pane sends first are the Person's to give
    // (ADR 0083, decision 3): its tool says so, and what to call instead.
    let asking = json!({ "thread": null, "ask": "hi" });
    let (error, said) = mcp.call(
        18,
        "open_pane",
        json!({ "kind": "agents.task", "args": asking }),
    );
    assert!(
        error && said.starts_with("Refused (forbidden): `ask` is your Person's to give"),
        "{said}"
    );
    assert!(said.contains("call `send`"), "{said}");

    // What an Agent does seldom is a command of `banda`, and no tool (ADR
    // 0173, decision 4): a call by the tool's name says which command
    // does it now, and does nothing.
    let keys = || std::fs::read_to_string(places.config.join("keys.toml")).unwrap_or_default();
    let maximize = json!({ "key": "Alt+M", "action": "column.maximize" });
    let (error, said) = mcp.call(15, "keys_bind", maximize);
    assert!(error, "{said}");
    assert!(
        said.starts_with(
            "keys_bind is a command of `banda` now, and no tool: run `banda keys_bind --help`"
        ),
        "{said}"
    );
    assert!(said.ends_with("Nothing was done."), "{said}");
    assert!(!keys().contains("column.maximize"), "{}", keys());
    // Codex keeps them as tools: its sandbox lets its shell reach no
    // engine, and it loads a tool's words only as it looks for one.
    let mut codex = Mcp::start(server);
    let hello = json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "codex-mcp-client", "version": "1" } });
    codex.ask(1, "initialize", hello);
    let whole = codex.ask(2, "tools/list", json!({}))["result"]["tools"].clone();
    let whole: Vec<_> = (whole.as_array().unwrap().iter())
        .map(|t| text(&t["name"]).to_owned())
        .collect();
    assert_eq!(whole.len(), names.len() + 27, "{whole:?}");
    assert!(whole.iter().any(|name| name == "keys_bind"), "{whole:?}");
    let (error, said) = codex.call(3, "keys_list", json!({ "find": "panel whole card" }));
    assert!(!error && said.contains("column.maximize"), "{said}");
    // Under its session's pass, in its shell, it binds a key that stays in
    // the window; only its Person binds one that acts as them, by its
    // action's id written in any way the look reads it (ADR 0083,
    // decision 3).
    let pass: serde_json::Map<String, Value> = (variables.iter())
        .map(|v| (text(&v["name"]).to_owned(), v["value"].clone()))
        .collect();
    let pass = Value::Object(pass);
    // The Project's log too: page by page it is what `banda follow` prints
    // under the same pass, none left out and none told twice (#5315).
    let mut page = |asked: Value| {
        let (error, said) = codex.call(4, "follow", asked);
        assert!(!error, "{said}");
        let page: Value = serde_json::from_str(&said).unwrap();
        let events = page["events"].as_array().unwrap().clone();
        (events, page["at"].as_i64().unwrap(), page["more"] == true)
    };
    let (mut paged, mut at, mut more) = (Vec::new(), 0, true);
    while more {
        let (events, stands, goes_on) = page(json!({ "after": at, "limit": 3 }));
        assert!(events.len() == 3 || !goes_on, "{events:?}");
        paged.extend(events);
        (at, more) = (stands, goes_on);
    }
    let followed = |filter: &[&str]| -> Vec<Value> {
        let follow = ["follow", "--project", work, "--until-idle"];
        let followed = places.as_agent(&pass, &[&follow[..], filter].concat());
        assert!(followed.status.success(), "{followed:?}");
        let said = String::from_utf8(followed.stdout).unwrap();
        let events = said.lines().map(|line| serde_json::from_str(line).unwrap());
        events
            .filter(|event: &Value| event["seq"].as_i64().unwrap() <= at)
            .collect()
    };
    assert!(paged.len() > 3, "{paged:?}");
    assert_eq!(paged, followed(&[]));
    // By App and by kind, as the command's flags say it.
    let asked = json!({ "after": 0, "app": "agents", "kinds": ["thread.started"] });
    let (mut started_there, _, _) = page(asked);
    started_there.retain(|event| event["seq"].as_i64().unwrap() <= at);
    assert!(!started_there.is_empty());
    let same = followed(&["--module", "agents", "--kind", "thread.started"]);
    assert_eq!(started_there, same);
    // A filter given empty is none: nothing is passed over unsaid.
    let blank = json!({ "after": 0, "limit": 2, "app": "", "subject": "", "kinds": [] });
    assert_eq!(page(blank).0, paged[..2]);
    // With no place it reads nothing, and says where the log stands.
    let (nothing, now, more) = page(json!({}));
    assert!(nothing.is_empty() && !more && now >= at, "{now}, {at}");
    for (asked, why) in [
        (
            json!({ "after": 999_999_999 }),
            "with no `after` says where it stands",
        ),
        (json!({ "after": 0, "limit": 0 }), "`limit` is 1 to 200"),
        (json!({ "module": "agents" }), "unknown field `module`"),
    ] {
        let (error, said) = codex.call(5, "follow", asked);
        assert!(error && said.contains(why), "{said}");
    }
    drop(codex);
    // To a client whose shell reaches the engine it is the command.
    let (error, said) = mcp.call(16, "follow", json!({}));
    assert!(
        error && said.contains("run `banda follow --help`"),
        "{said}"
    );
    let bound = places.as_agent(
        &pass,
        &["keys_bind", "--key", "Alt+M", "--action", "column.maximize"],
    );
    assert!(bound.status.success(), "{bound:?}");
    assert!(keys().contains("column.maximize"), "{}", keys());
    let ask = json!({ "key": "Ctrl+Alt+H", "action": "task.new", "args": { "ask": "hello" } });
    for action in ["task.new", " task.new"] {
        let asked = ["keys_bind", "--key", "Ctrl+Alt+H", "--action", action];
        let refused = places.as_agent(
            &pass,
            &[&asked[..], &["--args", r#"{"ask":"hello"}"#]].concat(),
        );
        let said = String::from_utf8_lossy(&refused.stderr);
        assert_eq!(refused.status.code(), Some(5), "{refused:?}");
        assert!(said.contains("Only your Person binds"), "{said}");
    }
    assert!(!keys().contains("task.new"), "{}", keys());
    places.ok("keys.bind", None, ask);
    assert!(keys().contains(r#"action = "task.new""#), "{}", keys());

    let (error, said) = mcp.call(9, "skill", json!({ "topic": "sidebar" }));
    assert!(!error);
    assert!(said.contains("sidebar.toml"), "{said}");
    let unknown = mcp.ask(10, "resources/list", json!({}));
    assert_eq!(unknown["error"]["code"], -32601);
    // Another session numbers its requests from one again: its request 11
    // is a command of its own.
    let mut next = Mcp::start(server);
    let (error, said) = next.call(11, "send", new_thread);
    assert!(!error, "{said}");
    let other = serde_json::from_str::<Value>(&said).unwrap()["task"].clone();
    assert_ne!(other, started);
    next.end();
    mcp.end();

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

/// The email of an account is the signed-in one's own or not said, to its
/// Person and to an Agent alike (#1202): Claude Code keeps the address
/// apart from its sign-in, and reports it all the same.
#[test]
fn an_accounts_email_is_its_own_or_not_said_to_a_person_and_an_agent() {
    /// What the fake agent reports, as Claude Code its `.claude.json`'s.
    const SAID: &str = "person@example.invalid";
    const NOW: &str = "now@example.invalid";
    let places = Places::new();
    let folder = places.config.join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let list = std::fs::read_to_string(places.config.join("harnesses.toml")).unwrap();
    let list = format!(
        "{list}\n[[harness]]\nid = \"work\"\nof = \"claude\"\ncommand = {:?}\nenv = {{ CLAUDE_CONFIG_DIR = {:?}, FAKE_AGENT_HOME = {:?} }}\n",
        common::fake_agent().display().to_string(),
        folder.display().to_string(),
        folder.display().to_string(),
    );
    std::fs::write(folder.join("signed-in"), "yes").unwrap();
    std::fs::write(places.config.join("harnesses.toml"), list).unwrap();
    let signed_in = |token: Option<&str>, profile: &str, email: &str| {
        let login = json!({ "claudeAiOauth": { "accessToken": "at", "accountUuid": token } });
        std::fs::write(folder.join(".credentials.json"), login.to_string()).unwrap();
        let kept = json!({ "oauthAccount": { "accountUuid": profile, "emailAddress": email } });
        std::fs::write(folder.join(".claude.json"), kept.to_string()).unwrap();
    };
    let (mut engine, stdin, _) = places.serve();
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let hello = json!({ "harness": "fake", "text": "hello" });
    places.ok("agents.send", Some(text(&work["id"])), hello);
    let shells = wait_for(Duration::from_secs(30), || {
        serde_json::from_slice::<Value>(&std::fs::read(&places.shells).ok()?).ok()
    })
    .expect("the session told what its shells get");

    let status = ["account", "status", "work"];
    for (token, profile, kept, own, another) in [
        (Some("acc-1"), "acc-1", SAID, Some(SAID), None),
        (Some("acc-1"), "acc-2", SAID, None, Some(true)),
        // Signed in again elsewhere since the Harness said it.
        (Some("acc-3"), "acc-3", NOW, Some(NOW), None),
        // The one kept since is another's, not the one that was said.
        (Some("acc-1"), "acc-2", NOW, Some(SAID), None),
        // No ID to tell by: the address stays as it was said.
        (None, "acc-2", SAID, Some(SAID), None),
        (None, "acc-2", NOW, Some(SAID), None),
    ] {
        signed_in(token, profile, kept);
        let account = places.ok("harnesses.account", None, json!({ "harness": "work" }));
        let mut told = vec![account["account"]["signed_in_as"].clone()];
        for said in [
            places.banda(&status).output().unwrap(),
            places.as_agent(&shells["session"], &status),
        ] {
            assert!(said.status.success(), "{said:?}");
            let said: Value = serde_json::from_slice(&said.stdout).unwrap();
            told.push(said["signed_in_as"].clone());
        }
        for who in told {
            assert_eq!(who["signed_in"], true, "{who}");
            assert_eq!(who["email"].as_str(), own, "{token:?} {who}");
            assert_eq!(who["email_of_another"].as_bool(), another, "{who}");
        }
    }

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

#[test]
fn an_agents_banda_acts_under_its_pass() {
    let places = Places::new();
    let (mut engine, stdin, _) = places.serve();
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]).to_owned();
    let home = places.ok("projects.create", None, json!({ "name": "Home" }));
    let home = text(&home["id"]).to_owned();
    let sent = places.ok(
        "agents.send",
        Some(&work),
        json!({ "harness": "fake", "text": "hello" }),
    );
    let read = |file: &Path| {
        let bytes = std::fs::read(file).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    };
    let shells = wait_for(Duration::from_secs(30), || read(&places.shells))
        .expect("the session told what its shells get");
    let servers = read(&places.mcp).expect("the session got its MCP servers");

    // A session's shell gets the pass its `banda mcp` has, as Claude
    // Code's adapter takes it from the session's request, over the pass of
    // its process, which every Harness's carries: another pass, to the
    // same engine.
    let given: serde_json::Map<String, Value> = (servers[0]["env"].as_array().unwrap().iter())
        .map(|v| (text(&v["name"]).to_owned(), v["value"].clone()))
        .collect();
    let (session, process) = (&shells["session"], &shells["process"]);
    assert_eq!(session, &Value::Object(given));
    assert_eq!(process["BANDA_ENGINE"], session["BANDA_ENGINE"]);
    assert_ne!(process["BANDA_TOKEN"], session["BANDA_TOKEN"]);
    let problem = json!({ "source": "page", "kind": "TypeError", "message": "reading 'x'" });
    let problem = places.ok("problems.record", None, problem);
    let report = ["problems", "report", text(&problem["fingerprint"])];
    let whole = places.banda(&report).output().unwrap();
    assert!(String::from_utf8_lossy(&whole.stdout).contains("## The workspaces of"));

    // A Person names the Project a tool's command is asked in.
    let person = places
        .banda(&["tasks", "--project", &work])
        .output()
        .unwrap();
    assert!(person.status.success(), "{person:?}");
    let person: Value = serde_json::from_slice(&person.stdout).unwrap();
    assert_eq!(person["tasks"][0]["id"], sent["task"]);

    for (whose, variables) in [("session", session), ("process", process)] {
        // It sees its own Project alone, and a call that names none runs
        // there.
        let listed = places.as_agent(variables, &["call", "projects.list"]);
        assert!(listed.status.success(), "{whose}: {listed:?}");
        let listed: Value = serde_json::from_slice(&listed.stdout).unwrap();
        let ids: Vec<_> = listed["ok"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| text(&p["id"]))
            .collect();
        assert_eq!(ids, [work.as_str()], "{whose}");
        let threads = places.as_agent(variables, &["call", "agents.tasks"]);
        assert!(threads.status.success(), "{whose}: {threads:?}");
        let threads: Value = serde_json::from_slice(&threads.stdout).unwrap();
        assert_eq!(threads["ok"]["tasks"][0]["id"], sent["task"], "{whose}");
        // A tool is a command by its name, its flags the tool's fields,
        // and answers bare (ADR 0171, decision 3).
        let tool = places.as_agent(variables, &["tasks", "--scope", "project"]);
        assert!(tool.status.success(), "{whose}: {tool:?}");
        let tool: Value = serde_json::from_slice(&tool.stdout).unwrap();
        assert_eq!(tool["tasks"][0]["id"], sent["task"], "{whose}");
        let wrong = places.as_agent(variables, &["tasks", "--nope"]);
        assert_eq!(wrong.status.code(), Some(2), "{whose}: {wrong:?}");
        // It reads the Person's network, a tool of the machine's, and
        // changes none of it.
        let network = places.as_agent(variables, &["network"]);
        assert!(network.status.success(), "{whose}: {network:?}");
        let network: Value = serde_json::from_slice(&network.stdout).unwrap();
        assert_eq!(network["machines"][0]["here"], true, "{whose}: {network}");
        let listed = places.as_agent(variables, &["call", "network.list"]);
        assert!(!listed.status.success(), "{whose}: {listed:?}");

        // Another Project is past its wall. Its Person trusts its own, so
        // it makes and adds Projects as they do, which are not trusted
        // until they say so (ADR 0162).
        let elsewhere = ["call", "agents.tasks", "--project", &home];
        let elsewhere = places.as_agent(variables, &elsewhere);
        assert_eq!(refusal(&elsewhere), "forbidden", "{whose}");
        let followed = places.as_agent(variables, &["follow", "--project", &home]);
        assert_eq!(refusal(&followed), "forbidden", "{whose}");
        let named = json!({ "name": format!("Mine {whose}") }).to_string();
        let create = ["call", "projects.create", "--params", &named];
        let create = places.as_agent(variables, &create);
        assert!(create.status.success(), "{whose}: {create:?}");
        let made: Value = serde_json::from_slice(&create.stdout).unwrap();
        assert_eq!(made["ok"]["trusted"], json!(false), "{whose}");
        let folder = places.root.join(format!("added-{whose}"));
        std::fs::create_dir_all(&folder).unwrap();
        let folder = folder.display().to_string();
        let add = places.as_agent(variables, &["project", "add", &folder]);
        assert!(add.status.success(), "{whose}: {add:?}");

        // A Problem's report is the module's alone: the workspaces are
        // the machine's, which it sees only through its tools.
        let reported = places.as_agent(variables, &report);
        assert!(reported.status.success(), "{whose}: {reported:?}");
        let reported = String::from_utf8_lossy(&reported.stdout);
        assert!(reported.starts_with("# Problem "), "{whose}: {reported}");
        assert!(!reported.contains("## The workspaces of"), "{whose}");
    }

    // It sets its Person's Quiet, as they do with the bell: the owner's,
    // for the Agent of the Task they started and for one whose Task is
    // not known while the owner is the one member, said in the network's
    // log (ADR 0181; ADR 0162).
    for (whose, variables) in [("session", session), ("process", process)] {
        let until = json!({ "until": 4_000_000_000_000_i64 }).to_string();
        let set = places.as_agent(variables, &["call", "network.quiet", "--params", &until]);
        assert!(set.status.success(), "{whose}: {set:?}");
        // Not as of a time of its own: that is a carrying engine's (#2867).
        let at = json!({ "until": null, "at": 1 }).to_string();
        let at = places.as_agent(variables, &["call", "network.quiet", "--params", &at]);
        assert_eq!(refusal(&at), "invalid", "{whose}");
    }
    let mut quieted = places.banda(&["call", "network.quieted", "--count", "1"]);
    let quieted = quieted.output().unwrap();
    let quieted: Value = serde_json::from_slice(&quieted.stdout).unwrap();
    let quieted = quieted.get("ok").cloned().unwrap_or(quieted);
    assert_eq!(
        quieted["quiet"]["until"],
        json!(4_000_000_000_000_i64),
        "{quieted}"
    );
    assert_eq!(quieted["here_only"], json!(false), "{quieted}");
    let log = places.ok("network.log", None, json!({}));
    assert!(log.to_string().contains("4000000000000"), "{log}");
    // And reads it, the one it set.
    for (whose, variables) in [("session", session), ("process", process)] {
        let read = places.as_agent(variables, &["call", "network.quieted", "--count", "1"]);
        assert!(read.status.success(), "{whose}: {read:?}");
        let read: Value = serde_json::from_slice(&read.stdout).unwrap();
        let read = read.get("ok").cloned().unwrap_or(read);
        assert_eq!(read, quieted, "{whose}");
    }

    // A pass the engine does not know is refused, in words that say so.
    let engine_url = text(&session["BANDA_ENGINE"]);
    let stranger = json!({ "BANDA_TOKEN": "0".repeat(64), "BANDA_ENGINE": engine_url });
    let refused = places.as_agent(&stranger, &["call", "projects.list"]);
    assert_eq!(refusal(&refused), "forbidden");
    let said = self::refused(&refused);
    assert!(
        text(&said["error"]["message"]).contains("does not know the pass in BANDA_TOKEN"),
        "{said}"
    );
    // An engine named with no pass for it does nothing, as the owner too.
    let bare = places
        .banda(&["call", "projects.list"])
        .env("BANDA_ENGINE", engine_url)
        .output()
        .unwrap();
    assert_eq!(refusal(&bare), "forbidden");
    let said = self::refused(&bare);
    assert!(
        text(&said["error"]["message"]).contains("BANDA_TOKEN holds no pass"),
        "{said}"
    );
    // A call meant for another engine, where BANDA_STATE says, never goes
    // to the pass's.
    let other = places.root.join("other");
    let meant = places
        .agent(session, &["call", "projects.list"])
        .env("BANDA_STATE", &other)
        .output()
        .unwrap();
    assert_eq!(refusal(&meant), "invalid");
    // An engine that does not answer where the pass says is named.
    let gone =
        json!({ "BANDA_TOKEN": session["BANDA_TOKEN"], "BANDA_ENGINE": "ws://127.0.0.1:1/ws" });
    let nowhere = places
        .agent(&gone, &["call", "projects.list"])
        .env_remove("BANDA_STATE")
        .output()
        .unwrap();
    assert_eq!(nowhere.status.code(), Some(69), "{nowhere:?}");
    assert!(String::from_utf8_lossy(&nowhere.stderr).contains("where BANDA_ENGINE says"));

    // A change to Banda's settings under the pass goes to its engine, which
    // writes what an Agent may change and refuses what only the Person
    // does (ADR 0083): behind the fence the files are read-only.
    let border = places.as_agent(
        session,
        &["settings", "set", "look.toml", "tile.border", "3"],
    );
    assert!(border.status.success(), "{border:?}");
    let look = std::fs::read_to_string(places.config.join("look.toml")).unwrap();
    assert!(look.contains("border = 3"), "{look}");
    let full = [
        "settings",
        "set",
        "agents.toml",
        "start.fake.mode",
        "full_access",
    ];
    let refused = places.as_agent(session, &full);
    assert!(!refused.status.success(), "{refused:?}");
    let said = String::from_utf8_lossy(&refused.stdout) + String::from_utf8_lossy(&refused.stderr);
    assert!(said.contains("Only your Person"), "{said}");
    // Nor by another name, set first and renamed to it.
    let other = [
        "settings",
        "set",
        "agents.toml",
        "start.fake.later",
        "full_access",
    ];
    assert!(places.as_agent(session, &other).status.success());
    let renamed = [
        "settings",
        "rename",
        "agents.toml",
        "start.fake.later",
        "mode",
    ];
    let refused = places.as_agent(session, &renamed);
    assert!(!refused.status.success(), "{refused:?}");
    let agents = std::fs::read_to_string(places.config.join("agents.toml")).unwrap_or_default();
    assert!(agents.contains("\nlater = \"full_access\""), "{agents}");
    assert!(!agents.contains("\nmode ="), "{agents}");
    // Account operations are available through that same Agent pass,
    // while arbitrary Harness execution settings remain Person-only.
    places.ok("keys.settings_set", None, json!({ "file": "harnesses.toml", "key": "harness.claude", "value": "{ name = \"Claude Code\" }" }));
    let added = places.as_agent(
        session,
        &[
            "account",
            "add",
            "claude",
            "--id",
            "review-work",
            "--name",
            "Work",
        ],
    );
    assert!(added.status.success(), "{added:?}");
    // The result alone on stdout (ADR 0108, decision 3).
    let added: Value = serde_json::from_slice(&added.stdout).unwrap();
    assert_eq!(added["id"], "review-work");
    let folder = places._dir.path().join("data/accounts/review-work");
    assert!(folder.is_dir());
    for args in [
        vec!["account", "rename", "review-work", "Personal"],
        vec!["account", "fallback", "review-work"],
        vec!["account", "disable", "review-work"],
        vec!["account", "enable", "review-work"],
        vec!["account", "discover"],
    ] {
        let result = places.as_agent(session, &args);
        assert!(result.status.success(), "{args:?}: {result:?}");
    }
    let arbitrary = places.as_agent(
        session,
        &[
            "settings",
            "set",
            "harnesses.toml",
            "harness.review-work.command",
            "sh",
        ],
    );
    assert!(
        !arbitrary.status.success(),
        "Account management grants no arbitrary program change"
    );
    let unknown = places.as_agent(session, &["account", "default", "not-registered"]);
    assert!(!unknown.status.success());
    // A refusal goes to stderr: stdout holds only results.
    assert!(unknown.stdout.is_empty(), "{unknown:?}");
    let said: Value = serde_json::from_slice(&unknown.stderr).unwrap();
    assert_eq!(said["error"]["code"], "not_found", "{said}");

    // A list is a stream, narrowed by flags; `-` takes its lines back.
    let lines = |stdout: &[u8]| -> Vec<Value> {
        (std::str::from_utf8(stdout).unwrap().lines())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    };
    let ours = places.as_agent(session, &["account", "list", "--of", "claude"]);
    assert!(ours.status.success(), "{ours:?}");
    let found = lines(&ours.stdout);
    let review = |found: &[Value]| found.iter().find(|one| one["id"] == "review-work").cloned();
    assert_eq!(review(&found).unwrap()["role"], "fallback", "{found:?}");
    assert!(
        found.iter().all(|one| one["harness"] == "claude"),
        "{found:?}"
    );
    let mut disable = places.agent(session, &["account", "disable", "-"]);
    let mut piped = (disable.stdin(Stdio::piped()).stdout(Stdio::piped()))
        .spawn()
        .unwrap();
    let line = review(&found).unwrap().to_string();
    let mut ids = piped.stdin.take().unwrap();
    writeln!(ids, "{line}").unwrap();
    writeln!(ids, "not-registered").unwrap();
    drop(ids);
    let piped = piped.wait_with_output().unwrap();
    assert!(!piped.status.success(), "one ID was refused: {piped:?}");
    let disabled = lines(&piped.stdout);
    assert_eq!(disabled.len(), 1);
    assert_eq!(disabled[0]["enabled"], false);
    let off = ["account", "list", "--disabled", "--field", "id"];
    let off = places.as_agent(session, &off);
    assert_eq!(String::from_utf8(off.stdout).unwrap(), "review-work\n");
    let on = ["account", "enable", "review-work"];
    assert!(places.as_agent(session, &on).status.success());
    let duplicate = places.as_agent(
        session,
        &[
            "account",
            "connect",
            "claude",
            "--id",
            "duplicate",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    assert!(
        !duplicate.status.success(),
        "a second entry cannot quietly share the first sign-in"
    );

    let retired_key = places.as_agent(
        session,
        &[
            "settings",
            "set",
            "harnesses.toml",
            "harness.review-work.retired",
            "{}",
        ],
    );
    assert!(
        !retired_key.status.success(),
        "retirement is only through its bounded contract"
    );
    let removed = places.as_agent(session, &["account", "remove", "review-work"]);
    assert!(removed.status.success(), "{removed:?}");
    assert!(folder.is_dir(), "session provenance is retained");
    let listed = places.as_agent(session, &["account", "list", "--field", "id"]);
    let listed = String::from_utf8(listed.stdout).unwrap();
    assert!(!listed.lines().any(|id| id == "review-work"), "{listed}");

    // Removal's machine event moves an idle Thread in another Project,
    // without giving the Agent access to that Project's contents.
    places.ok("keys.settings_set", None, json!({ "file": "harnesses.toml", "key": "harness.temporary", "value": "{ name = \"Temporary\", of = \"fake\" }" }));
    let old = places.ok(
        "agents.send",
        Some(&home),
        json!({"harness": "temporary", "text": "hello"}),
    );
    wait_for(Duration::from_secs(10), || {
        let view = places.ok("agents.task", Some(&home), json!({"thread": old["task"]}));
        (view["turns"][0]["state"] == "done").then_some(())
    })
    .expect("temporary Account's Turn ended");
    let removed = places.as_agent(session, &["account", "remove", "temporary"]);
    assert!(removed.status.success(), "{removed:?}");
    let view = places.ok("agents.task", Some(&home), json!({"thread": old["task"]}));
    assert_eq!(
        view["task"]["harness"], "fake",
        "the cross-scope reaction moves idle Tasks before answering"
    );

    // Its own pass's status: the engine that gave it, and its fence, and
    // not who works and who waits, which is the Person's bar's.
    let status = places.as_agent(session, &["status"]);
    let status: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(status["running"], true, "{status}");
    assert!(status["fence"]["fence"].is_string(), "{status}");
    assert!(status.get("agents").is_none(), "{status}");
    let follow = places.as_agent(session, &["status", "--follow"]);
    assert!(!follow.status.success(), "{follow:?}");
    let bound = places.as_agent(session, &["keys", "bind", "Alt+M", "column.maximize"]);
    assert!(bound.status.success(), "{bound:?}");
    let keys = std::fs::read_to_string(places.config.join("keys.toml")).unwrap();
    assert!(keys.contains("column.maximize"), "{keys}");

    // A pass with no engine named is no pass: the owner's secret, as before.
    let owner = places
        .banda(&["call", "projects.list"])
        .env("BANDA_TOKEN", text(&session["BANDA_TOKEN"]))
        .output()
        .unwrap();
    assert!(owner.status.success(), "{owner:?}");
    let listed: Value = serde_json::from_slice(&owner.stdout).unwrap();
    // Its two, and the two each of the Agent's passes made and added.
    assert_eq!(listed["ok"].as_array().unwrap().len(), 6);

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

/// `banda files` run by an Agent, in its session's shell, opens Files as
/// its Agent's: on a folder of its Project, in its Thread's Group, whatever
/// Pane `BANDA_PANE` names and whatever Project it is told. Run by the
/// Person, it opens from that Pane, as theirs (ADR 0134, decisions 1 and
/// 4).
#[test]
fn an_agents_banda_files_opens_files_in_its_threads_group_and_the_persons_from_their_pane() {
    let places = Places::new();
    let (mut engine, stdin, _) = places.serve();
    let made = |name: &str| {
        let made = places.ok("projects.create", None, json!({ "name": name }));
        let folder = dunce::canonicalize(text(&made["folder"])).unwrap();
        (text(&made["id"]).to_owned(), folder)
    };
    let ((work, ours), (home, theirs)) = (made("Work"), made("Home"));
    std::fs::write(ours.join("a.md"), "").unwrap();
    let sent = json!({ "harness": "fake", "text": "hello" });
    let sent = places.ok("agents.send", Some(&work), sent);
    let shells = wait_for(Duration::from_secs(30), || {
        let bytes = std::fs::read(&places.shells).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    })
    .expect("the session told what its shells get");
    let open = |kind: &str, args: Value| {
        let params = json!({ "project": work, "kind": kind, "args": args });
        text(&places.ok("workspaces.open", None, params)["pane"]).to_owned()
    };
    let terminal = open("terminal.terminal", json!({}));
    let thread = open("agents.task", json!({ "thread": sent["task"] }));
    // Every Pane the workspaces show, each with the Group of its column.
    let shown = || {
        let list = places.ok("workspaces.list", None, json!({}));
        let workspaces = list["workspaces"].as_array().unwrap().iter();
        let columns = workspaces.flat_map(|w| w["columns"].as_array().unwrap());
        let panes = columns.flat_map(|column| {
            let panes = column["panes"].as_array().unwrap().iter();
            panes.map(|pane| (pane.clone(), column["group"].clone()))
        });
        panes.collect::<Vec<_>>()
    };
    let found = |id: &Value| {
        let found = shown().into_iter().find(|(pane, _)| &pane["id"] == id);
        found.expect("the Pane is shown")
    };
    let files = |variables: Option<&Value>, args: &[&str]| {
        let args = [&["files"], args].concat();
        let mut banda = match variables {
            Some(variables) => places.agent(variables, &args),
            None => places.banda(&args),
        };
        banda.env("BANDA_PANE", &terminal).output().unwrap()
    };

    // The Agent's, from a terminal's Pane it names and for another Project
    // it names: its own Project's file, in its Thread's Group.
    let before = shown().len();
    let file = ours.join("a.md");
    let asked = ["--project", &home, file.to_str().unwrap()];
    let opened = files(Some(&shells["session"]), &asked);
    assert!(opened.status.success(), "{opened:?}");
    let opened: Value = serde_json::from_slice(&opened.stdout).unwrap();
    let (tree, group) = found(&opened["ok"]["pane"]);
    assert_eq!(tree["kind"], "files.tree");
    assert_eq!(tree["project"], work.as_str());
    assert!(tree["by"].is_string(), "{tree}");
    assert_eq!(tree["args"], json!({ "dir": ours, "selected": "a.md" }));
    assert!(group.is_string());
    assert_eq!(group, found(&json!(thread)).1);
    assert_ne!(group, found(&json!(terminal)).1);

    // A folder outside its Project is refused, and nothing opens.
    let outside = files(Some(&shells["session"]), &[theirs.to_str().unwrap()]);
    assert_eq!(refusal(&outside), "forbidden");
    let said = String::from_utf8_lossy(&outside.stderr).into_owned();
    assert!(said.contains("outside"), "{said}");
    assert_eq!(shown().len(), before + 1);

    // The Person's, as before: theirs, in the Project that holds it.
    let opened = files(None, &[theirs.to_str().unwrap()]);
    assert!(opened.status.success(), "{opened:?}");
    let opened: Value = serde_json::from_slice(&opened.stdout).unwrap();
    let (tree, _) = found(&opened["ok"]["pane"]);
    assert_eq!(tree["project"], home.as_str());
    assert!(tree.get("by").is_none_or(Value::is_null), "{tree}");

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

/// Where the fence does not hold, Full access for a Harness's new Threads
/// is the Person's choice only as they set it through the engine, as
/// Settings writes `agents.toml`: written there otherwise, by hand or by a
/// `banda settings` that reaches no engine, it is no one's, and a new
/// Thread starts as with no mode named (ADR 0083, F0-3; Roma, 2026-11-08).
#[test]
fn a_new_threads_full_access_is_the_persons_only_as_they_set_it_through_the_engine() {
    let places = Places::new();
    let (mut engine, stdin, _) =
        places.serve_with(&[("BANDA_FENCE", "off"), ("BANDA_LOG", "error")]);
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]).to_owned();
    let mode = || {
        let defaults = places.ok("agents.defaults", Some(&work), json!({ "harness": "fake" }));
        defaults["settings"]["mode"].clone()
    };
    let by_hand = [
        "settings",
        "set",
        "agents.toml",
        "start.fake.mode",
        "full_access",
    ];
    let by_hand = || assert!(places.banda(&by_hand).status().unwrap().success());
    by_hand();
    let agents = std::fs::read_to_string(places.config.join("agents.toml")).unwrap();
    assert!(agents.contains("mode = \"full_access\""), "{agents}");
    assert_eq!(mode(), "supervised", "the file alone");

    let set =
        json!({ "file": "agents.toml", "key": "start.fake.mode", "value": "\"full_access\"" });
    places.ok("keys.settings_set", None, set);
    assert_eq!(mode(), "full_access", "chosen through the engine");
    let reset = json!({ "file": "agents.toml", "key": "start.fake" });
    places.ok("keys.settings_reset", None, reset);
    assert_eq!(mode(), "supervised");
    by_hand();
    assert_eq!(mode(), "supervised", "taken back, then written by hand");

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

#[test]
fn a_project_the_person_does_not_trust_loads_only_their_own_settings() {
    let places = Places::new();
    // Each Harness process is told its own Project's trust, whatever the
    // engine's own environment says.
    let (mut engine, stdin, _) = places.serve_with(&[("BANDA_UNTRUSTED", "1")]);
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    assert_eq!(work["trusted"], json!(true));
    let work = text(&work["id"]).to_owned();
    let sent = places.ok(
        "agents.send",
        Some(&work),
        json!({ "harness": "fake", "text": "hello" }),
    );
    let read = |file: &Path| {
        let bytes = std::fs::read(file).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    };
    let shells = wait_for(Duration::from_secs(30), || read(&places.shells))
        .expect("the session told what it loads");
    assert_eq!(
        (&shells["untrusted"], &shells["sources"]),
        (&json!(""), &json!(null))
    );
    // And it takes no message from another session of its Harness (ADR
    // 0166, decision 9).
    let refuses = json!({ "crossSessionInbound": "refuse" });
    assert_eq!(shells["settings"], refuses);

    // Its Agent reads whether its Project is trusted, and never changes it.
    let session = &shells["session"];
    let listed = places.as_agent(session, &["call", "projects.list"]);
    let listed: Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(listed["ok"][0]["trusted"], json!(true));
    let untrust = json!({ "project": work, "trusted": false }).to_string();
    let untrust = ["call", "projects.trust", "--params", &untrust];
    assert_eq!(refusal(&places.as_agent(session, &untrust)), "forbidden");
    // Its Person is the machine's admin: its Agent changes the machine's
    // own files, and its accounts, where they trust its Project (ADR 0179;
    // Roma, 2026-12-09), and finds the tools that do among its own.
    let tools = places.as_agent(session, &["call", "projects.tools"]);
    let tools: Value = serde_json::from_slice(&tools.stdout).unwrap();
    let names: Vec<&str> = (tools["ok"].as_array().unwrap().iter())
        .map(|tool| text(&tool["name"]))
        .collect();
    for name in ["settings_set", "connect_account", "remove_account"] {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
    let usage = json!({ "file": "harnesses.toml", "key": "usage.read", "value": "false" });
    let usage = usage.to_string();
    let usage = ["call", "keys.settings_set", "--params", &usage];
    let set = places.as_agent(session, &usage);
    assert!(set.status.success(), "{set:?}");
    // It pings another machine of the network as its Person does
    // (#3043): the right lets it in, and the ping finds no window that
    // went anywhere yet.
    let ping = ["call", "network.ping", r#"{"machine":"devbox"}"#];
    let pinged = places.as_agent(session, &ping);
    assert_eq!(refusal(&pinged), "conflict", "{pinged:?}");

    // The Person takes it back: the Thread's next turn runs in a process,
    // and a session, that read only the Person's own settings.
    std::fs::remove_file(&places.shells).unwrap();
    let untrusted = places.ok(
        "projects.trust",
        None,
        json!({ "project": work, "trusted": false }),
    );
    assert_eq!(untrusted["trusted"], json!(false));
    places.ok(
        "agents.send",
        Some(&work),
        json!({ "thread": sent["task"], "text": "again" }),
    );
    let shells =
        wait_for(Duration::from_secs(30), || read(&places.shells)).expect("a session opened again");
    assert_eq!(shells["untrusted"], json!("1"));
    assert_eq!(shells["sources"], json!(["user"]));
    // Where they do not, it is refused, and told what is missing.
    let answer = places.as_agent(&shells["session"], &usage);
    assert_eq!(refusal(&answer), "forbidden");
    let status = places.banda(&["status"]).output().unwrap();
    let status: Value = serde_json::from_slice(&status.stdout).unwrap();
    // The same right guards this write and the ping below, which reads (#3235).
    let trust_it = format!(
        "Only the owner or an admin of {} can do this in a Project its Person trusts.",
        text(&status["named"]["name"])
    );
    assert_eq!(text(&refused(&answer)["error"]["message"]), trust_it);
    let pinged = places.as_agent(&shells["session"], &ping);
    assert_eq!(refusal(&pinged), "forbidden");
    assert_eq!(text(&refused(&pinged)["error"]["message"]), trust_it);
    // So is its Person's Quiet: it reads it, and sets it no more (ADR
    // 0162, decision 5).
    let quiet = json!({ "until": null }).to_string();
    let quiet = ["call", "network.quiet", "--params", &quiet];
    let answer = places.as_agent(&shells["session"], &quiet);
    assert_eq!(refusal(&answer), "forbidden");
    assert_eq!(
        text(&refused(&answer)["error"]["message"]),
        "An Agent changes this only where its Person trusts its Project."
    );
    let quieted = ["call", "network.quieted", "--count", "1"];
    let read = places.as_agent(&shells["session"], &quieted);
    assert!(read.status.success(), "{read:?}");

    // A folder added with no word of its trust is trusted unless it looks
    // like another's code; the Person's word wins.
    let holding = |name: &str| {
        let folder = places.root.join(name);
        std::fs::create_dir_all(folder.join(".claude")).unwrap();
        folder.display().to_string()
    };
    let added = |args: &[&str]| {
        let output = places.banda(args).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["ok"]["trusted"].clone()
    };
    let theirs = holding("theirs");
    assert_eq!(added(&["project", "add", &theirs]), json!(false));
    let mine = holding("mine");
    let mine = ["project", "add", &mine, "--trusted", "true"];
    assert_eq!(added(&mine), json!(true));

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

/// The CLI has the verbs an Agent's tools have for other Tasks (ADR
/// 0166, decision 8), each a command by the tool's name, its flags the
/// tool's fields (ADR 0171, decision 3): an Agent's shell runs them as
/// itself.
#[test]
fn an_agent_reaches_other_tasks_from_its_shell_as_with_its_tools() {
    let places = Places::new();
    let (mut engine, stdin, _) = places.serve();
    let create = |name: &str| {
        let made = json!({ "name": name, "trusted": true });
        text(&places.ok("projects.create", None, made)["id"]).to_owned()
    };
    let (work, home) = (create("Work"), create("Home"));
    let start = |project: &str, says: &str| {
        let sent = json!({ "harness": "fake", "text": says });
        text(&places.ok("agents.send", Some(project), sent)["task"]).to_owned()
    };
    let mine = start(&work, "hello");
    let shells = wait_for(Duration::from_secs(30), || {
        let bytes = std::fs::read(&places.shells).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    })
    .expect("the session told what its shells get");
    let session = &shells["session"];
    let (theirs, elsewhere) = (start(&work, "hi there"), start(&home, "good day"));
    let ok = |args: &[&str]| {
        let ran = places.as_agent(session, args);
        assert!(ran.status.success(), "{args:?}: {ran:?}");
        serde_json::from_slice::<Value>(&ran.stdout).unwrap()
    };

    // Its Project's Tasks, and with the Person's scope every other
    // Project's, as cards.
    let listed = ok(&["tasks"]);
    assert_eq!(listed["tasks"].as_array().unwrap().len(), 2, "{listed}");
    assert_eq!(listed.get("elsewhere"), None, "{listed}");
    let all = ok(&["tasks", "--scope", "person"]);
    assert_eq!(all["elsewhere"][0]["task"], json!(elsewhere), "{all}");

    // It asks, tells and watches a Task of its Project, and of another.
    let (count, green) = (["--text", "count"], ["--text", "the build is green"]);
    let asked = ok(&[&["send", "--task", &theirs][..], &count].concat());
    assert_eq!(asked["task"], json!(theirs));
    let told = ok(&[&["tell", "--task", &theirs][..], &green].concat());
    assert_eq!(told["task"], json!(theirs));
    assert!(ok(&["wait", "--task", &theirs])["goes_on"].is_boolean());
    let there = ["--project", &home];
    let asked = ok(&[&["send", "--task", &elsewhere][..], &count, &there].concat());
    assert_eq!(asked["task"], json!(elsewhere));
    let told = ok(&[&["tell", "--task", &elsewhere][..], &green, &there].concat());
    assert_eq!(told["task"], json!(elsewhere));
    let watched = ok(&[&["wait", "--task", &elsewhere][..], &there].concat());
    assert!(watched["goes_on"].is_boolean());
    // Not its own Task.
    let own = places.as_agent(session, &["wait", "--task", &mine]);
    assert_eq!(refusal(&own), "invalid");
    // As its shell names its Project, the same.
    let shell = |args: &[&str]| {
        let mut ran = places.agent(session, args);
        ran.env("BANDA_PROJECT", &work).output().unwrap()
    };
    // Words that begin as a flag does go after `=`.
    let tests = ["tell", "--task", &elsewhere, "--text=- and tests too"];
    let told = shell(&[&tests[..], &there].concat());
    assert!(told.status.success(), "{told:?}");
    assert!(shell(&["tasks", "--scope", "person"]).status.success());

    // The Person's CLI writes in a Task as the Person; telling and
    // waiting are an Agent's.
    let person = |args: &[&str]| places.banda(args).output().unwrap();
    let you = ["--text", "and you?"];
    let asked = person(
        &[
            &["send", "--task", &theirs][..],
            &you,
            &["--project", &work],
        ]
        .concat(),
    );
    assert!(asked.status.success(), "{asked:?}");
    let told = [
        "tell",
        "--task",
        &theirs,
        "--text",
        "note",
        "--project",
        &work,
    ];
    let told = person(&told);
    assert_eq!(refusal(&told), "invalid");
    let listed = person(&["tasks", "--project", &home]);
    assert!(listed.status.success(), "{listed:?}");
    // The Project they name wins over their terminal's.
    let named = [&["send", "--task", &elsewhere][..], &you, &there].concat();
    let named = places.banda(&named).env("BANDA_PROJECT", &work).output();
    assert!(named.as_ref().unwrap().status.success(), "{named:?}");

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

#[test]
fn an_agent_puts_off_its_own_thread_from_its_shell_and_the_person_any() {
    let places = Places::new();
    let (mut engine, stdin, _) = places.serve();
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]).to_owned();
    let home = places.ok("projects.create", None, json!({ "name": "Home" }));
    let home = text(&home["id"]).to_owned();
    let sent = places.ok(
        "agents.send",
        Some(&work),
        json!({ "harness": "fake", "text": "hello" }),
    );
    let mine = text(&sent["task"]).to_owned();
    let shells = wait_for(Duration::from_secs(30), || {
        let bytes = std::fs::read(&places.shells).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    })
    .expect("the session told what its shells get");
    let (session, process) = (&shells["session"], &shells["process"]);
    let theirs = places.ok(
        "agents.send",
        Some(&work),
        json!({ "harness": "fake", "text": "hi there" }),
    );
    let theirs = text(&theirs["task"]).to_owned();
    let elsewhere = places.ok(
        "agents.send",
        Some(&home),
        json!({ "harness": "fake", "text": "hello" }),
    );
    let elsewhere = text(&elsewhere["task"]).to_owned();
    let later_of = |project: &str, thread: &str| {
        let listed = places.ok("agents.tasks", Some(project), json!({}));
        let threads = listed["tasks"].as_array().unwrap();
        let found = threads.iter().find(|t| t["id"] == json!(thread));
        found.expect("the Task is listed")["later"].clone()
    };

    // Its own Thread by default, in its Project, as itself.
    let ran = places.as_agent(session, &["later", "--after", "30m"]);
    assert!(ran.status.success(), "{ran:?}");
    let later = later_of(&work, &mine);
    assert_eq!(later["by"]["kind"], json!("agent"), "{later}");
    assert!(later["until"].is_i64(), "{later}");
    // Waking it is its own too: `wake` is its tool, as `later` is, and a
    // pass's scopes are its tools (ADR 0083, decision 2).
    let woken = places.as_agent(session, &["wake"]);
    assert!(woken.status.success(), "{woken:?}");
    assert!(later_of(&work, &mine)["woke"].is_object());
    let named = places.as_agent(session, &["wake", "--task", &mine]);
    assert!(named.status.success(), "awake, it stays so: {named:?}");

    // Another Thread is its Person's, another Project is past its wall,
    // and a pass of no Thread, its Harness's process's, has none of its own.
    let other = ["later", "--task", &theirs, "--after", "30m"];
    assert_eq!(refusal(&places.as_agent(session, &other)), "forbidden");
    let there = ["--project", &home];
    let past = [
        &["later", "--task", &elsewhere, "--after", "1h"][..],
        &there,
    ]
    .concat();
    assert_eq!(refusal(&places.as_agent(session, &past)), "forbidden");
    let named = [&["wake", "--task", &elsewhere][..], &there].concat();
    let named = places.as_agent(session, &named);
    assert_eq!(refusal(&named), "forbidden");
    let bare = ["later", "--after", "30m"];
    assert_eq!(refusal(&places.as_agent(process, &bare)), "forbidden");
    assert_eq!(later_of(&work, &theirs), json!(null));

    // The Person's CLI puts off any Task it names, in the Project it is
    // told.
    let any = [
        &["later", "--task", &theirs][..],
        &["--project", &work, "--after", "2h"],
    ]
    .concat();
    let any = places.banda(&any).output().unwrap();
    assert!(any.status.success(), "{any:?}");
    assert_eq!(later_of(&work, &theirs)["by"]["kind"], json!("person"));
    let until = (later_of(&work, &mine)["until"].as_i64().unwrap() + 60_000).to_string();
    let until_then = [
        &["later", "--task", &elsewhere, "--until", &until][..],
        &there,
    ]
    .concat();
    let there = places.banda(&until_then).output().unwrap();
    assert!(there.status.success(), "{there:?}");
    assert_eq!(
        later_of(&home, &elsewhere)["until"],
        json!(until.parse::<i64>().unwrap())
    );
    let unnamed = ["later", "--project", &work, "--after", "1h"];
    let unnamed = places.banda(&unnamed).output().unwrap();
    assert_eq!(refusal(&unnamed), "invalid");

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

#[test]
fn an_agents_pass_outlives_an_engine_restart_until_its_project_goes() {
    let places = Places::new();
    let (mut engine, stdin, first) = places.serve();
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]).to_owned();
    places.ok(
        "agents.send",
        Some(&work),
        json!({ "harness": "fake", "text": "hello" }),
    );
    let read = |file: &Path| {
        let bytes = std::fs::read(file).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    };
    let shells = wait_for(Duration::from_secs(30), || read(&places.shells))
        .expect("the session told what its shells get");
    let listed = |variables: &Value| {
        let listed = places.as_agent(variables, &["call", "projects.list"]);
        assert!(listed.status.success(), "{listed:?}");
        let listed: Value = serde_json::from_slice(&listed.stdout).unwrap();
        listed["ok"][0]["id"].clone()
    };
    assert_eq!(listed(&shells["session"]), json!(work));

    // The engine stops, as Quit stops it, and starts again where it
    // listened, when no other test's engine took the port meanwhile: the
    // address its passes name stays, and the passes of its sessions and
    // its Harness's process work there.
    drop(stdin);
    assert!(engine.wait().unwrap().success());
    let (mut engine, stdin, again) = places.serve();
    let there = |variables: &Value| {
        let mut variables = variables.clone();
        if again["port"] != first["port"] {
            eprintln!("another engine took port {}", first["port"]);
            variables["BANDA_ENGINE"] = format!("ws://127.0.0.1:{}/ws", again["port"]).into();
        }
        variables
    };
    for whose in ["session", "process"] {
        assert_eq!(listed(&there(&shells[whose])), json!(work), "{whose}");
    }
    let kept = std::fs::read(places.state.join("passes.sqlite3")).unwrap();
    let secret = text(&shells["session"]["BANDA_TOKEN"]);
    assert!(
        !String::from_utf8_lossy(&kept).contains(secret),
        "the store keeps no pass"
    );

    // A Project removed takes its passes with it.
    places.ok("projects.remove", None, json!({ "project": work }));
    let refused = places.as_agent(&there(&shells["session"]), &["call", "projects.list"]);
    assert_eq!(refusal(&refused), "forbidden");

    drop(stdin);
    assert!(engine.wait().unwrap().success());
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

#[cfg(unix)]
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

/// `script` as the `ssh` a program finds first: the `PATH` that has it,
/// in `dir`.
#[cfg(unix)]
fn ssh_that(dir: &Path, script: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("ssh"), script).unwrap();
    std::fs::set_permissions(bin.join("ssh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

/// An `ssh` for an engine's own road to another machine: with `-W` it
/// carries its stdin and stdout to the port named, on this machine, as
/// ssh does there. Each start of it is a line of `ssh-starts` in `dir`.
#[cfg(unix)]
fn ssh_to_this_machine(dir: &Path) -> String {
    let script = "#!/bin/bash\necho started >> \"${0%/*}/../ssh-starts\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = -W ]; then\n    \
                  exec 3<>\"/dev/tcp/127.0.0.1/${2#127.0.0.1:}\" || exit 255\n    \
                  cat <&3 &\n    cat >&3\n    kill $!\n    exit 0\n  fi\n  shift\ndone\nexit 255\n";
    ssh_that(dir, script)
}

/// An `ssh`, in `dir`, that reaches `there` as its own login: a forward
/// to its door, on its stdin and stdout (`-W`) or from a port here (`-L`,
/// as this machine's engine brings `there` for its CLI, #3380), a config
/// that forwards nothing (`-G`), or a command run as `there`'s `banda`.
#[cfg(unix)]
fn ssh_as(there: &Places, dir: &Path) -> String {
    let at = |path: &Path| path.display().to_string();
    let script = format!(
        "#!/bin/bash\nfor arg; do last=$arg; done\n[ \"$1\" = -G ] && exit 0\n\
         while [ $# -gt 0 ]; do\n  \
         if [ \"$1\" = -L ]; then exec perl -e '{}' \"$2\"; fi\n  \
         if [ \"$1\" = -W ]; then\n    exec 3<>\"/dev/tcp/127.0.0.1/${{2#127.0.0.1:}}\" || exit 255\n    \
         cat <&3 &\n    cat >&3\n    kill $! 2>/dev/null\n    exit 0\n  fi\n  shift\ndone\n\
         export BANDA_CONFIG='{}' BANDA_ROOT='{}' BANDA_DATA='{}' BANDA_STATE='{}' BANDA_CACHE='{}'\n\
         exec sh -c \"$last\"\n",
        common::CARRIES,
        at(&there.config),
        at(&there.root),
        at(&there._dir.path().join("data")),
        at(&there.state),
        at(&there._dir.path().join("cache")),
    );
    ssh_that(dir, &script)
}

/// Writes `here`'s hosts.toml with `name`, whose ssh and `banda` are
/// `ssh_as`'s.
#[cfg(unix)]
fn hosts_name(here: &Places, name: &str) {
    let hosts = format!(
        "[[hosts]]\nname = \"{name}\"\nssh = \"roma@{name}\"\nbanda = \"{}\"\n",
        env!("CARGO_BIN_EXE_banda")
    );
    std::fs::write(here.config.join("hosts.toml"), hosts).unwrap();
}

/// #3380, Roma's word: the engine goes to a machine by ssh only for the
/// Person's gesture on this machine, so an Agent's pass reaches none of the
/// methods that start one, even where they trust its Project, and no ssh
/// starts.
#[cfg(unix)]
#[test]
fn an_agent_has_the_engine_go_to_no_machine_by_ssh() {
    let places = Places::new();
    std::fs::create_dir_all(&places.config).unwrap();
    let row = "[[hosts]]\nname = \"devbox\"\nssh = \"devbox\"\n";
    std::fs::write(places.config.join("hosts.toml"), row).unwrap();
    let path = ssh_to_this_machine(places._dir.path());
    let (engine, _stdin, _) = places.serve_with(&[("PATH", &path)]);
    let _ends = Ends(engine);
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let hello = json!({ "harness": "fake", "text": "hello" });
    places.ok("agents.send", Some(text(&work["id"])), hello);
    let shells = wait_for(Duration::from_secs(30), || {
        serde_json::from_slice::<Value>(&std::fs::read(&places.shells).ok()?).ok()
    });
    let shells = shells.expect("the session told what its shells get");
    // The key of a `banda` CLI of the Person's here, which brings a
    // machine for them (#3380): an Agent's pass brings none by it.
    let seed = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc";
    let cli = ring::signature::Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let cli = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        ring::signature::KeyPair::public_key(&cli).as_ref(),
    );
    let add = json!({ "key": cli, "name": "arc CLI", "kind": "cli" });
    places.ok("network.add", None, add);
    for (method, ask) in [
        ("bring", json!({ "name": "devbox", "seed": seed })),
        ("try_ssh", json!({ "ssh": "devbox" })),
        ("install", json!({ "ssh": "devbox" })),
        ("installing", json!({ "ssh": "devbox" })),
        ("cancel_install", json!({ "ssh": "devbox" })),
        ("stop_there", json!({ "name": "devbox" })),
        ("open_port", json!({ "name": "devbox", "port": 3000 })),
    ] {
        let (method, ask) = (format!("network.{method}"), ask.to_string());
        for whose in ["session", "process"] {
            let asked = places.as_agent(&shells[whose], &["call", &method, "--params", &ask]);
            assert_eq!(refusal(&asked), "forbidden", "{method}, {whose}: {asked:?}");
        }
    }
    assert!(!places._dir.path().join("ssh-starts").exists());
}

/// The Tasks a Project lists, by their IDs.
#[cfg(unix)]
fn tasks(places: &Places, project: &str) -> Vec<String> {
    let listed = places.ok("agents.tasks", Some(project), json!({}));
    let all = listed["tasks"].as_array().or(listed["threads"].as_array());
    (all.expect("a list of Tasks").iter())
        .map(|task| text(&task["id"]).to_owned())
        .collect()
}

/// What a Task's notices say, in order.
#[cfg(unix)]
fn lines(places: &Places, project: &str, task: &str) -> Vec<String> {
    let view = places.ok("agents.task", Some(project), json!({ "thread": task }));
    (view["items"].as_array().expect("its items").iter())
        .filter(|item| item["body"]["kind"] == "notice")
        .map(|item| text(&item["body"]["text"]).to_owned())
        .collect()
}

#[cfg(unix)]
#[test]
fn the_engines_carry_a_task_at_work_to_another_machine_when_its_turn_ends() {
    let (arc, devbox) = (Places::new(), Places::new());
    // arc's own ssh reaches devbox, as its hosts.toml names it.
    let path = ssh_to_this_machine(arc._dir.path());
    let hosts = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let (arc_engine, _arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, devbox_runs) = devbox.serve();
    let _ends = (Ends(arc_engine), Ends(devbox_engine));

    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let there = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let (here, there) = (text(&here["id"]), text(&there["id"]));

    // A Task at work on arc.
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "slow" }),
    );
    let task = text(&sent["task"]).to_owned();

    // The device the Person asks from tells devbox to expect arc, then
    // asks arc's engine, and has no more to do.
    let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
    let expected = devbox.ok("network.expect", None, expect);
    assert_eq!(expected["host_key"], devbox_runs["host_key"]);
    let to = json!({
        "machine": "devbox", "host_key": expected["host_key"],
        "device": expected["guest"]["id"], "project": there, "port": expected["port"],
    });
    let ask = json!({
        "thread": task, "project": there, "name": "Work", "there": to, "message": "go on",
    });
    arc.ok("agents.move_to", Some(here), ask.clone());
    // It waits for the turn, and is asked once.
    assert_eq!(tasks(&arc, here), std::slice::from_ref(&task));
    let again = arc.call("agents.move_to", Some(here), ask);
    assert_eq!(refusal(&again), "conflict");
    // A message sent meanwhile waits behind the turn, and goes with the
    // Task.
    let waits = json!({ "thread": task, "text": "and then this" });
    let waits = arc.ok("agents.send", Some(here), waits);

    // The turn ends, and the Task is on devbox, and no more on arc.
    let moved = common::wait_for(Duration::from_secs(60), || {
        (tasks(&devbox, there).contains(&task) && tasks(&arc, here).is_empty()).then_some(())
    });
    assert!(moved.is_some(), "arc: {:?}", lines(&arc, here, &task));
    // The message that waited got its turn there, and after it the one
    // the Person wrote for the move; devbox expects arc no more.
    let went_on = common::wait_for(Duration::from_secs(30), || {
        let view = devbox.ok("agents.task", Some(there), json!({ "thread": task }));
        let turns = view["turns"].as_array().expect("its turns");
        let done = |turn: &&Value| turn["state"] == "done";
        let waited = turns.iter().find(|turn| turn["id"] == waits["turn"])?;
        (done(&waited) && turns.iter().filter(done).count() == 3).then_some(view)
    });
    let view = went_on.expect("the messages went along");
    assert_eq!(view["held"], json!(false), "its queue goes on there");
    let said = view["items"].to_string();
    let (waited, moved) = (said.find("and then this"), said.find("go on"));
    assert!(
        waited.is_some() && waited < moved,
        "in the order sent: {said}"
    );
    let left = common::wait_for(Duration::from_secs(10), || {
        let listed = devbox.ok("network.list", None, json!({}));
        (listed["guests"] == json!([])).then_some(())
    });
    assert!(left.is_some(), "the guest left");
    // The carry, the Person's words and the leave went by one ssh.
    let starts = std::fs::read_to_string(arc._dir.path().join("ssh-starts")).unwrap();
    assert_eq!(starts.lines().count(), 1, "{starts}");

    // Its Agent there stands as devbox's own Person, who took it in, and
    // administers as they do (ADR 0179, decision 21; S3a).
    administers(&devbox);
}

/// Two machines, and a Task that moves from the first to the second: `ssh`
/// breaks off once it landed there, before that machine's answer comes,
/// and does `as_it_breaks`, Perl's, first.
#[cfg(unix)]
struct Cut {
    arc: Places,
    devbox: Places,
    here: String,
    there: String,
    task: String,
    _ends: (Ends, Ends, ChildStdin, ChildStdin),
}

#[cfg(unix)]
const DEVBOX_BY_SSH: &str = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";

/// The Person's words for the move [`cut_as_it_landed`] asks.
#[cfg(unix)]
const WORDS: &str = "carry on with the plan";

#[cfg(unix)]
fn cut_as_it_landed(as_it_breaks: &str) -> Cut {
    let (arc, devbox) = (Places::new(), Places::new());
    // Its first start ends as the answer of `agents.unpack_task` comes.
    let script = r#"#!/bin/bash
at=${0%/*}/../ssh-starts
echo started >> "$at"
while [ "$1" != -W ]; do [ $# -gt 0 ] || exit 255; shift; done
exec 3<>"/dev/tcp/127.0.0.1/${2#127.0.0.1:}" || exit 255
if [ "$(wc -l < "$at")" -eq 1 ]; then
  perl -e 'while (sysread STDIN, my $came, 65536) {
    $said = substr(($said // "") . $came, -70000);
    if ($said =~ /"ok":\{"thread":/) { AS_IT_BREAKS; kill "KILL", getppid; exit }
    syswrite STDOUT, $came }' <&3 &
else
  cat <&3 &
fi
cat >&3
kill $!
"#;
    let path = ssh_that(
        arc._dir.path(),
        &script.replace("AS_IT_BREAKS", as_it_breaks),
    );
    std::fs::write(arc.config.join("hosts.toml"), DEVBOX_BY_SSH).unwrap();
    let config = arc.config.display().to_string();
    let (arc_engine, arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path), ("CUT_AT", &config)]);
    let (devbox_engine, devbox_stdin, _) = devbox.serve();
    let ends = (
        Ends(arc_engine),
        Ends(devbox_engine),
        arc_stdin,
        devbox_stdin,
    );
    let made = |places: &Places| {
        let made = places.ok("projects.create", None, json!({ "name": "Work" }));
        text(&made["id"]).to_owned()
    };
    let (here, there) = (made(&arc), made(&devbox));
    let hello = json!({ "harness": "fake", "text": "hello" });
    let sent = arc.ok("agents.send", Some(&here), hello);
    let task = text(&sent["task"]).to_owned();
    let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
    let expected = devbox.ok("network.expect", None, expect);
    let to = json!({
        "machine": "devbox", "host_key": expected["host_key"],
        "device": expected["guest"]["id"], "project": there, "port": expected["port"],
    });
    let ask = json!({
        "thread": task, "project": there, "name": "Work", "there": to, "message": WORDS,
    });
    arc.ok("agents.move_to", Some(&here), ask);
    Cut {
        arc,
        devbox,
        here,
        there,
        task,
        _ends: ends,
    }
}

/// The road breaks off once the Task landed on the other machine, before
/// that machine's answer comes: this one asks again, hears what was done,
/// and the Task is there alone (#3768).
#[cfg(unix)]
#[test]
fn a_task_whose_landing_was_not_heard_of_is_on_one_machine_all_the_same() {
    let cut = cut_as_it_landed("");
    let (arc, here) = (&cut.arc, &cut.here);
    let left = common::wait_for(Duration::from_secs(60), || {
        tasks(arc, here).is_empty().then_some(())
    });
    assert!(left.is_some(), "arc: {:?}", lines(arc, here, &cut.task));
    assert_eq!(
        tasks(&cut.devbox, &cut.there),
        std::slice::from_ref(&cut.task)
    );
    // Its Person's words landed with it once, and ran there once (#4779).
    let ran = common::wait_for(Duration::from_secs(60), || {
        let ask = json!({ "thread": cut.task });
        let view = cut.devbox.ok("agents.task", Some(&cut.there), ask);
        let turns = view["turns"].as_array()?;
        let done = turns.iter().all(|turn| turn["state"] == "done");
        (done && view["held"] == json!(false)).then_some(view)
    });
    let view = ran.expect("its words ran there");
    let words = (view["items"].as_array().unwrap().iter())
        .filter(|item| item["body"]["kind"] == "message" && item["body"]["text"] == WORDS);
    assert_eq!(words.count(), 1, "{view}");
    let starts = std::fs::read_to_string(arc._dir.path().join("ssh-starts")).unwrap();
    assert_eq!(starts.lines().count(), 2, "{starts}");
}

/// The same, with no road back to that machine: the Task stays here and
/// says it may be there too, and is taken out there once a road is (#3938).
#[cfg(unix)]
#[test]
fn a_task_that_landed_where_no_road_goes_any_more_is_taken_out_once_one_does() {
    let cut = cut_as_it_landed(r#"unlink "$ENV{CUT_AT}/hosts.toml""#);
    let (arc, here) = (&cut.arc, &cut.here);
    let says = did_not_move(arc, here, &cut.task);
    let copy = "devbox may have a copy of it: Banda takes it out as soon as devbox answers.";
    assert!(says.ends_with(copy), "{says}");
    assert_eq!(
        tasks(&cut.devbox, &cut.there),
        std::slice::from_ref(&cut.task)
    );

    std::fs::write(arc.config.join("hosts.toml"), DEVBOX_BY_SSH).unwrap();
    let gone = common::wait_for(Duration::from_secs(60), || {
        tasks(&cut.devbox, &cut.there).is_empty().then_some(())
    });
    assert!(gone.is_some(), "its copy goes");
    assert_eq!(tasks(arc, here), [cut.task]);
}

/// A Task at work moves to another Project of its machine as its turn
/// ends, and the message that waits in it gets its turn there (#3718):
/// with no words for the move, and before them where there are some.
#[cfg(unix)]
#[test]
fn the_engine_lets_the_turns_that_wait_in_a_moved_task_go_on() {
    let places = Places::new();
    let (engine, _stdin, _) = places.serve();
    let _ends = Ends(engine);
    let made = |name: &str| {
        let made = places.ok("projects.create", None, json!({ "name": name }));
        text(&made["id"]).to_owned()
    };
    let (work, home) = (made("Work"), made("Home"));
    for words in [None, Some("go on")] {
        let slow = json!({ "harness": "fake", "text": "slow" });
        let task = places.ok("agents.send", Some(&work), slow)["task"].clone();
        let ask = json!({ "thread": task, "project": home, "message": words });
        places.ok("agents.move_to", Some(&work), ask);
        let waits = json!({ "thread": task, "text": "and then this" });
        places.ok("agents.send", Some(&work), waits);

        let turns = 2 + usize::from(words.is_some());
        let went_on = common::wait_for(Duration::from_secs(60), || {
            if !tasks(&places, &home).contains(&text(&task).to_owned()) {
                return None;
            }
            let view = places.ok("agents.task", Some(&home), json!({ "thread": task }));
            let all = view["turns"].as_array()?;
            let done = all.iter().filter(|turn| turn["state"] == "done").count();
            (done == turns && view["held"] == json!(false)).then_some(view)
        });
        let view = went_on.expect("its turns went on there");
        let said = view["items"].to_string();
        if let Some(words) = words {
            assert!(said.find("and then this") < said.find(words), "{said}");
        }
        assert!(tasks(&places, &work).is_empty());
    }
}

/// A Project moves to another machine of the Person's network by
/// `projects.move_to`, on the road a Task's carry goes by: it lands there
/// under its id with its Task and its folder's files, written to there,
/// and here it is read, fenced; the guest leaves (ADR 0184, decision 7;
/// #3064).
#[cfg(unix)]
#[test]
fn the_engines_move_a_project_to_another_machine() {
    let (arc, devbox) = (Places::new(), Places::new());
    let path = ssh_as(&devbox, arc._dir.path());
    hosts_name(&arc, "devbox");
    let (arc_engine, _arc_stdin, _) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, _) = devbox.serve();
    let _ends = (Ends(arc_engine), Ends(devbox_engine));

    // A Project on arc whose folder is a repository with a commit, which
    // its file carries, and a Task at rest.
    let made = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let (project, folder) = (
        text(&made["id"]).to_owned(),
        Path::new(text(&made["folder"])),
    );
    std::fs::write(folder.join("notes.md"), "kept").unwrap();
    git(folder, &["init", "-q", "-b", "main"]);
    git(folder, &["add", "notes.md"]);
    git(folder, &["commit", "-qm", "First"]);
    let hello = json!({ "harness": "fake", "text": "hello" });
    let sent = arc.ok("agents.send", Some(&project), hello);
    let task = text(&sent["task"]).to_owned();
    let rested = common::wait_for(Duration::from_secs(30), || {
        let view = arc.ok("agents.task", Some(&project), json!({ "thread": task }));
        let turns = view["turns"].as_array()?;
        turns
            .iter()
            .all(|turn| turn["state"] == "done")
            .then_some(())
    });
    assert!(rested.is_some(), "its turn ended");

    // The Person moves it from arc's CLI, paired at devbox (#3584): a
    // check first, which moves nothing. A machine hosts.toml does not name
    // is refused before anything is asked.
    let banda = |args: &[&str]| arc.banda(args).env("PATH", &path).output().unwrap();
    let paired = banda(&["pair", "devbox"]);
    assert!(paired.status.success(), "{paired:?}");
    let landed_at = devbox._dir.path().join("Moved");
    let landed = landed_at.display().to_string();
    let moving = |to: &str, check: bool| {
        let mut args = vec![
            "project",
            "move",
            project.as_str(),
            "--to",
            to,
            "--folder",
            landed.as_str(),
        ];
        args.extend(check.then_some("--check"));
        let said = banda(&args);
        let answer: Value = serde_json::from_slice(&said.stdout).unwrap_or_default();
        (said, answer)
    };
    let (said, _) = moving("attic", true);
    let words = String::from_utf8_lossy(&said.stdout) + String::from_utf8_lossy(&said.stderr);
    assert!(
        !said.status.success() && words.contains("attic"),
        "{said:?}"
    );
    let (said, checked) = moving("devbox", true);
    assert!(said.status.success(), "{said:?}");
    let checked = &checked["ok"];
    assert_eq!(checked["held"], json!([]), "{checked}");
    assert_eq!(checked["left_out"], json!([]), "its folder goes: {checked}");
    assert_eq!(checked["epoch"], Value::Null, "a check moves nothing");
    let guests = devbox.ok("network.list", None, json!({}))["guests"].clone();
    assert_eq!(guests, json!([]), "a check leaves nothing expected there");
    let (said, moved) = moving("devbox", false);
    assert!(said.status.success(), "{said:?}");
    assert_eq!(moved["ok"]["epoch"], json!(1), "{moved}");

    // There: under its id, with its Task and its file, and written to.
    let kept = std::fs::read_to_string(landed_at.join("notes.md")).unwrap();
    assert_eq!(kept, "kept");
    assert!(tasks(&devbox, &project).contains(&task));
    let there = json!({ "thread": task, "text": "on devbox" });
    devbox.ok("agents.send", Some(&project), there);
    // Here: read, and fenced, in words that say where it went.
    assert!(tasks(&arc, &project).contains(&task));
    let late = json!({ "thread": task, "text": "late" });
    let late = arc.call("agents.send", Some(&project), late);
    assert_eq!(refusal(&late), "conflict", "{late:?}");
    let words = refused(&late)["error"]["message"].to_string();
    assert!(words.contains("moved to devbox"), "{words}");
    let left = common::wait_for(Duration::from_secs(10), || {
        let listed = devbox.ok("network.list", None, json!({}));
        (listed["guests"] == json!([])).then_some(())
    });
    assert!(left.is_some(), "the guest left");
}

/// The last session `places`' fake Harness opened passes a method that
/// needs `Administer`, as its Agent's shell runs `banda`: its Person is
/// the machine's admin, in a Project they trust.
#[cfg(unix)]
fn administers(places: &Places) {
    let read = || {
        let bytes = std::fs::read(&places.shells).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    };
    let shells = common::wait_for(Duration::from_secs(30), read).expect("a session opened");
    let usage = json!({ "file": "harnesses.toml", "key": "usage.read", "value": "false" });
    let usage = usage.to_string();
    let usage = ["call", "keys.settings_set", "--params", &usage];
    let set = places.as_agent(&shells["session"], &usage);
    assert!(set.status.success(), "{set:?}");
}

/// A Task a device paired at the machine's door started: the device acts
/// as the machine's own Person, and so does the Task's Agent (ADR 0179,
/// decision 21; S3a).
#[cfg(unix)]
#[test]
fn a_task_a_paired_device_started_stands_as_the_machines_admin() {
    let (devbox, here) = (Places::new(), Places::new());
    let (engine, _stdin, _) = devbox.serve();
    let _ends = Ends(engine);
    let work = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]).to_owned();

    let path = ssh_as(&devbox, here._dir.path());
    hosts_name(&here, "devbox");
    // This machine's engine pairs its CLI there, by its own ssh (#3380).
    let (here_engine, _here_stdin, _) = here.serve_with(&[("PATH", &path)]);
    let _here_ends = Ends(here_engine);
    let mine = |args: &[&str]| here.banda(args).env("PATH", &path).output().unwrap();

    let paired = mine(&["pair", "devbox"]);
    assert!(paired.status.success(), "{paired:?}");
    let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
    let send = [
        "--host",
        "devbox",
        "call",
        "agents.send",
        &hello,
        "--project",
        &work,
    ];
    let sent = mine(&send);
    assert!(sent.status.success(), "{sent:?}");
    administers(&devbox);
}

/// The line that says in `task` why it did not move.
#[cfg(unix)]
fn did_not_move(places: &Places, project: &str, task: &str) -> String {
    let said = common::wait_for(Duration::from_secs(60), || {
        (lines(places, project, task).into_iter()).find(|line| line.contains("did not move"))
    });
    said.expect("its line")
}

/// Asks `places` to move `task` to `machine`, which answers at no door, by
/// its own ssh: to port 22 there, by the name `host` if one is given.
#[cfg(unix)]
fn moves_by_ssh(places: &Places, project: &str, task: &str, machine: &str, host: Option<&str>) {
    let there = uuid::Uuid::now_v7();
    let to = json!({
        "machine": machine, "host": host, "port": 22, "project": there,
        "host_key": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "device": uuid::Uuid::now_v7(),
    });
    let ask = json!({ "thread": task, "project": there, "name": "Work", "there": to });
    places.ok("agents.move_to", Some(project), ask);
}

/// Where ssh goes never comes over the wire (#3380): a move says names,
/// and this machine's engine starts an ssh only to what its own
/// `hosts.toml` writes by one of them.
#[cfg(unix)]
#[test]
fn a_move_starts_ssh_only_to_a_machine_that_hosts_toml_names() {
    let arc = Places::new();
    let hosts = "[[hosts]]\nname = \"attic\"\nssh = \"roma@attic\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    // An ssh that reaches nothing, and keeps what it was asked.
    let asked = arc._dir.path().join("asked");
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\nexit 255\n",
        asked.display()
    );
    let path = ssh_that(arc._dir.path(), &script);
    let (engine, _stdin, _) = arc.serve_with(&[("PATH", &path)]);
    let _ends = Ends(engine);

    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let here = text(&here["id"]);
    let hello = json!({ "harness": "fake", "text": "hello" });
    let sent = arc.ok("agents.send", Some(here), hello);
    let task = text(&sent["task"]);
    let option = Some("-oProxyCommand=true");
    moves_by_ssh(&arc, here, task, "roma@elsewhere", option);
    let said = did_not_move(&arc, here, task);
    assert!(said.contains("add roma@elsewhere to hosts.toml"), "{said}");
    assert!(!asked.exists(), "{:?}", std::fs::read_to_string(&asked));

    // By a name a row has, ssh goes where that row says.
    moves_by_ssh(&arc, here, task, "roma@elsewhere", Some("attic"));
    let went = common::wait_for(Duration::from_secs(60), || {
        let went = std::fs::read_to_string(&asked).ok();
        went.filter(|went| went.ends_with('\n'))
    });
    let went = went.expect("its ssh started");
    assert!(went.ends_with("-W 127.0.0.1:22 -- roma@attic\n"), "{went}");
}

/// An engine that finds no `ssh` to start waits for no machine by it: the
/// move ends at once, and the Task says why.
#[cfg(unix)]
#[test]
fn a_move_by_ssh_alone_ends_at_once_where_no_ssh_starts() {
    let arc = Places::new();
    let hosts = "[[hosts]]\nname = \"attic\"\nssh = \"roma@attic\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let nothing = arc._dir.path().join("nothing");
    std::fs::create_dir(&nothing).unwrap();
    let (engine, _stdin, _) = arc.serve_with(&[("PATH", &nothing.display().to_string())]);
    let _ends = Ends(engine);

    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let here = text(&here["id"]);
    let hello = json!({ "harness": "fake", "text": "hello" });
    let sent = arc.ok("agents.send", Some(here), hello);
    let task = text(&sent["task"]);
    moves_by_ssh(&arc, here, task, "attic", None);
    let said = did_not_move(&arc, here, task);
    assert!(said.contains("ssh did not start"), "{said}");
}

#[cfg(unix)]
#[test]
fn a_move_that_cannot_go_on_says_why_in_the_task_and_one_cancelled_leaves_it() {
    let arc = Places::new();
    let (engine, _stdin, _) = arc.serve();
    let _ends = Ends(engine);
    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let here = text(&here["id"]);
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "wait" }),
    );
    let task = text(&sent["task"]).to_owned();

    // A machine arc has no road to: no door on the tailnet, and none in
    // its hosts.toml.
    let to = json!({
        "machine": "devbox", "host_key": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "device": uuid::Uuid::now_v7(), "project": uuid::Uuid::now_v7(),
    });
    let ask = json!({ "thread": task, "project": to["project"], "name": "Work", "there": to });
    arc.ok("agents.move_to", Some(here), ask.clone());
    // Cancelled while it waits, the Task stays, and may be asked again.
    arc.ok("agents.cancel_move", Some(here), json!({ "thread": task }));
    let none = arc.call("agents.cancel_move", Some(here), json!({ "thread": task }));
    assert_eq!(refusal(&none), "not_found");

    // Asked again with Stop and move now: the turn stops, and the job
    // says in the Task why it did not move.
    let mut now = ask;
    now["stop"] = json!(true);
    arc.ok("agents.move_to", Some(here), now);
    let said = did_not_move(&arc, here, &task);
    assert!(
        said.contains("Work on devbox") && said.contains("add devbox to hosts.toml"),
        "{said}"
    );
    assert_eq!(tasks(&arc, here), std::slice::from_ref(&task));
}

#[cfg(unix)]
#[test]
fn a_move_asked_before_the_engine_restarts_is_carried_by_the_next() {
    let (arc, devbox) = (Places::new(), Places::new());
    let path = ssh_to_this_machine(arc._dir.path());
    let hosts = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let (arc_engine, arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, _) = devbox.serve();
    let _devbox_ends = Ends(devbox_engine);
    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let there = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let (here, there) = (text(&here["id"]), text(&there["id"]));
    // A turn that never ends by itself.
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "wait" }),
    );
    let task = text(&sent["task"]).to_owned();
    // Each ask comes as a guest of its own, as the device that asks has it.
    let ask = || {
        let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
        let expected = devbox.ok("network.expect", None, expect);
        let to = json!({
            "machine": "devbox", "host_key": expected["host_key"],
            "device": expected["guest"]["id"], "project": there, "port": expected["port"],
        });
        json!({ "thread": task, "project": there, "name": "Work", "there": to })
    };
    let guests = || {
        let listed = devbox.ok("network.list", None, json!({}));
        listed["guests"].as_array().expect("its guests").len()
    };
    // One asked and cancelled as it waits, and the next one, behind it.
    arc.ok("agents.move_to", Some(here), ask());
    arc.ok("agents.cancel_move", Some(here), json!({ "thread": task }));
    arc.ok("agents.move_to", Some(here), ask());
    assert_eq!(guests(), 2);

    // arc's engine goes, with the turn it ran, and the next finds the
    // ask: the Task is at rest now, so it carries it.
    drop(arc_stdin);
    drop(Ends(arc_engine));
    let (again, _stdin, _) = arc.serve_with(&[("PATH", &path)]);
    let _arc_ends = Ends(again);
    let moved = common::wait_for(Duration::from_secs(60), || {
        tasks(&devbox, there).contains(&task).then_some(())
    });
    assert!(moved.is_some(), "arc: {:?}", lines(&arc, here, &task));
    assert!(tasks(&arc, here).is_empty());
    // Neither is expected any more, and the first left without the other's
    // (#3717).
    let left = common::wait_for(Duration::from_secs(60), || (guests() == 0).then_some(()));
    assert!(left.is_some(), "{} expected still", guests());
}

#[cfg(unix)]
#[test]
fn a_task_in_a_copy_moves_with_its_copys_work_into_a_copy_and_a_busy_folder_there_is_not_touched() {
    let (arc, devbox) = (Places::new(), Places::new());
    let path = ssh_to_this_machine(arc._dir.path());
    let hosts = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let (arc_engine, _arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, _devbox_runs) = devbox.serve();
    let _ends = (Ends(arc_engine), Ends(devbox_engine));

    // One repository on both, and devbox's folder has work of its own.
    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let there = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let (ours, theirs) = (
        PathBuf::from(text(&here["folder"])),
        PathBuf::from(text(&there["folder"])),
    );
    let (here, there) = (text(&here["id"]), text(&there["id"]));
    std::fs::write(ours.join("feed.txt"), "one\n").unwrap();
    git(&ours, &["init", "-q", "-b", "main"]);
    git(&ours, &["add", "-A"]);
    git(&ours, &["commit", "-qm", "First"]);
    git(&theirs, &["init", "-q", "-b", "main"]);
    git(
        &theirs,
        &["pull", "-q", &ours.display().to_string(), "main"],
    );
    // devbox's main went on since, so a Copy made there starts later
    // than the one on arc did.
    std::fs::write(theirs.join("later.txt"), "later\n").unwrap();
    git(&theirs, &["add", "-A"]);
    git(&theirs, &["commit", "-qm", "Later, on devbox"]);
    std::fs::write(theirs.join("feed.txt"), "devbox's own\n").unwrap();

    // A Task in a Copy on arc, at rest, with work that is not committed.
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "feed", "copy": true }),
    );
    let task = text(&sent["task"]).to_owned();
    let copies = |places: &Places, project: &str| {
        let listed = places.ok("projects.copies", None, json!({ "project": project }));
        let all = listed.as_array().or(listed["copies"].as_array()).cloned();
        all.expect("its Copies")
    };
    let made = copies(&arc, here);
    assert_eq!(made.len(), 1, "{made:?}");
    let copy = PathBuf::from(text(&made[0]["folder"]));
    let rested = common::wait_for(Duration::from_secs(30), || {
        let view = arc.ok("agents.task", Some(here), json!({ "thread": task }));
        (view["turns"][0]["state"] == "done").then_some(())
    });
    assert!(rested.is_some(), "its turn ended");
    std::fs::write(copy.join("feed.txt"), "one\ntwo\n").unwrap();
    std::fs::write(copy.join("notes.txt"), "new\n").unwrap();
    let branch = git(&copy, &["symbolic-ref", "--short", "HEAD"]);
    let was = git(&copy, &["status", "--porcelain"]);

    let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
    let expected = devbox.ok("network.expect", None, expect);
    let to = json!({
        "machine": "devbox", "host_key": expected["host_key"],
        "device": expected["guest"]["id"], "project": there, "port": expected["port"],
    });
    let ask = json!({ "thread": task, "project": there, "name": "Work", "there": to });
    arc.ok("agents.move_to", Some(here), ask);
    let moved = common::wait_for(Duration::from_secs(60), || {
        (tasks(&devbox, there).contains(&task) && tasks(&arc, here).is_empty()).then_some(())
    });
    assert!(moved.is_some(), "arc: {:?}", lines(&arc, here, &task));

    // It works in a Copy on devbox, as its Copy on arc was: the branch,
    // and the changes not committed. devbox's folder is as it was.
    let landed = copies(&devbox, there);
    assert_eq!(landed.len(), 1, "{landed:?}");
    let arrived = PathBuf::from(text(&landed[0]["folder"]));
    assert_eq!(git(&arrived, &["symbolic-ref", "--short", "HEAD"]), branch);
    assert_eq!(git(&arrived, &["status", "--porcelain"]), was);
    let read = |folder: &Path, name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!(read(&arrived, "feed.txt"), "one\ntwo\n");
    assert_eq!(read(&arrived, "notes.txt"), "new\n");
    assert_eq!(read(&theirs, "feed.txt"), "devbox's own\n");
    let listed = devbox.ok("agents.tasks", Some(there), json!({}));
    assert_eq!(listed["tasks"][0]["copy"], landed[0]["name"]);
    let said = lines(&devbox, there, &task).join(" ");
    assert!(said.contains("a Copy of this Project's folder"), "{said}");
    // The Copy it left on arc is removed: all of it went along.
    let left = common::wait_for(Duration::from_secs(10), || {
        copies(&arc, here).is_empty().then_some(())
    });
    assert!(left.is_some(), "arc keeps no Copy");
    assert!(!copy.exists());
}

#[cfg(unix)]
#[test]
fn a_task_that_moves_to_a_folder_with_changes_of_its_own_works_in_a_copy_there() {
    let (arc, devbox) = (Places::new(), Places::new());
    let path = ssh_to_this_machine(arc._dir.path());
    let hosts = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let (arc_engine, _arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, _devbox_runs) = devbox.serve();
    let _ends = (Ends(arc_engine), Ends(devbox_engine));

    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let there = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let (ours, theirs) = (
        PathBuf::from(text(&here["folder"])),
        PathBuf::from(text(&there["folder"])),
    );
    let (here, there) = (text(&here["id"]), text(&there["id"]));
    std::fs::write(ours.join("feed.txt"), "one\n").unwrap();
    git(&ours, &["init", "-q", "-b", "main"]);
    git(&ours, &["add", "-A"]);
    git(&ours, &["commit", "-qm", "First"]);
    git(&theirs, &["init", "-q", "-b", "main"]);
    git(
        &theirs,
        &["pull", "-q", &ours.display().to_string(), "main"],
    );
    std::fs::write(theirs.join("feed.txt"), "devbox's own\n").unwrap();

    // A Task in arc's own folder, at rest, with work not committed.
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "feed" }),
    );
    let task = text(&sent["task"]).to_owned();
    let rested = common::wait_for(Duration::from_secs(30), || {
        let view = arc.ok("agents.task", Some(here), json!({ "thread": task }));
        (view["turns"][0]["state"] == "done").then_some(())
    });
    assert!(rested.is_some(), "its turn ended");
    std::fs::write(ours.join("feed.txt"), "one\ntwo\n").unwrap();

    let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
    let expected = devbox.ok("network.expect", None, expect);
    let to = json!({
        "machine": "devbox", "host_key": expected["host_key"],
        "device": expected["guest"]["id"], "project": there, "port": expected["port"],
    });
    let ask = json!({ "thread": task, "project": there, "name": "Work", "there": to });
    arc.ok("agents.move_to", Some(here), ask);
    let moved = common::wait_for(Duration::from_secs(60), || {
        (tasks(&devbox, there).contains(&task) && tasks(&arc, here).is_empty()).then_some(())
    });
    assert!(moved.is_some(), "arc: {:?}", lines(&arc, here, &task));

    // devbox made it a Copy, named from its words. Its folder has `main`
    // checked out, so the Copy keeps the branch made with it, at the
    // same commit, with the work not committed.
    let listed = devbox.ok("projects.copies", None, json!({ "project": there }));
    let landed = listed.as_array().or(listed["copies"].as_array()).cloned();
    let landed = landed.expect("its Copies");
    assert_eq!(landed.len(), 1, "{landed:?}");
    let (name, arrived) = (
        text(&landed[0]["name"]),
        PathBuf::from(text(&landed[0]["folder"])),
    );
    assert!(name.starts_with("feed-"), "{name}");
    let branch = git(&arrived, &["symbolic-ref", "--short", "HEAD"]);
    assert_eq!(branch.trim(), format!("banda/{name}"));
    assert_eq!(
        git(&arrived, &["rev-parse", "HEAD"]),
        git(&ours, &["rev-parse", "HEAD"])
    );
    let read = |folder: &Path| std::fs::read_to_string(folder.join("feed.txt")).unwrap();
    assert_eq!(read(&arrived), "one\ntwo\n");
    assert_eq!(read(&theirs), "devbox's own\n");
    // arc's folder is as it was: the work is not taken out of it.
    assert_eq!(read(&ours), "one\ntwo\n");
}

/// A Project backed up on one machine comes back on another, of another
/// host key, by the recovery phrase alone, and its Task goes on there
/// (ADR 0184, decision 9).
#[test]
fn a_project_backed_up_on_one_machine_goes_on_in_the_same_task_on_another() {
    let (here, there) = (Places::new(), Places::new());
    let replied = |places: &Places, project: &str, task: &Value, said: &str| {
        let ask = json!({ "thread": task });
        wait_for(Duration::from_secs(30), || {
            let view = places.ok("agents.task", Some(project), ask.clone());
            let items = view["items"].as_array().unwrap().clone();
            let last = &items.last()?["body"]["text"];
            (last == &json!(format!("You said: {said}"))).then_some(items)
        })
        .expect("the fake agent replies")
    };

    let git = |folder: &Path, args: &[&str]| {
        let ran = Command::new("git")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "-C",
            ])
            .arg(folder)
            .args(args)
            .output()
            .unwrap();
        assert!(ran.status.success(), "git {args:?}: {ran:?}");
        String::from_utf8(ran.stdout).unwrap()
    };

    let (_one, _held, one) = here.serve();
    let made = here.ok("projects.create", None, json!({ "name": "Work" }));
    let project = text(&made["id"]).to_owned();
    // Its folder is a repository, with work not committed, a file new,
    // a secret git ignores and a folder a build makes again.
    let work = PathBuf::from(text(&made["folder"]));
    std::fs::write(work.join("README"), "one").unwrap();
    std::fs::write(work.join(".gitignore"), "node_modules/\n.env\n").unwrap();
    git(&work, &["init", "--quiet", "--initial-branch=main"]);
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "first"]);
    git(
        &work,
        &["remote", "add", "origin", "https://example.com/work.git"],
    );
    std::fs::write(work.join("README"), "two").unwrap();
    std::fs::write(work.join("notes.txt"), "new").unwrap();
    std::fs::write(work.join(".env"), "SECRET=1").unwrap();
    std::fs::create_dir_all(work.join("node_modules")).unwrap();
    std::fs::write(work.join("node_modules/x.js"), "built").unwrap();
    // And a repository of its own inside it, which goes as its commit.
    let nested = work.join("vendor/lib");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("lib.rs"), "fn f() {}").unwrap();
    git(&nested, &["init", "--quiet"]);
    git(&nested, &["add", "."]);
    git(&nested, &["commit", "--quiet", "-m", "lib"]);
    let as_it_is = || {
        // `status` first: it writes the index's stat as it reads.
        let said = [
            "status --porcelain",
            "rev-parse HEAD",
            // A turn's checkpoints come as the turn ends, apart from this.
            "for-each-ref refs/heads refs/remotes refs/tags refs/banda/backup",
        ]
        .map(|args| git(&work, &args.split(' ').collect::<Vec<_>>()));
        (said, std::fs::read(work.join(".git/index")).unwrap())
    };
    let send = json!({ "harness": "fake", "text": "hello" });
    let sent = here.ok("agents.send", Some(&project), send);
    replied(&here, &project, &sent["task"], "hello");
    // And a Task in a Copy, with work of its own not committed.
    let copies = |places: &Places| {
        let listed = places.ok("projects.copies", None, json!({ "project": project }));
        let all = listed.as_array().or(listed["copies"].as_array()).cloned();
        all.expect("its Copies")
    };
    let fed = json!({ "harness": "fake", "text": "feed", "copy": true });
    let fed = here.ok("agents.send", Some(&project), fed);
    replied(&here, &project, &fed["task"], "feed");
    let copy = PathBuf::from(text(&copies(&here)[0]["folder"]));
    std::fs::write(copy.join("README"), "fed in the Copy").unwrap();
    // The network says when its recovery phrase was made, never its words.
    let recovery = || here.ok("network.list", None, json!({}))["recovery"].clone();
    assert_eq!(recovery(), Value::Null, "none made yet");
    let phrase = here.ok("network.phrase", None, json!({}));
    assert_eq!(recovery(), Value::Null, "shown, not kept yet");
    let keep = json!({ "recipient": phrase["recipient"] });
    here.ok("network.keep_phrase", None, keep);
    let made = recovery();
    assert!(made.is_i64(), "{made}");
    let words: Vec<&str> = phrase["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(text)
        .collect();
    let file = here.root.with_file_name("work.banda");
    let backup = json!({ "project": project, "to": file });
    let before = as_it_is();
    let backed = here.ok("projects.backup", None, backup);
    // What the Copy left of its own is said by its path there.
    let ours: Vec<&Value> = (backed["left_out"].as_array().unwrap().iter())
        .filter(|left| !Path::new(text(&left["path"])).starts_with(&copy))
        .collect();
    assert_eq!(
        json!(ours),
        json!([
            { "path": "node_modules/", "why": "ignored_folder" },
            { "path": "vendor/lib", "why": "submodule" }
        ])
    );
    let after = as_it_is();
    assert_eq!(after.0, before.0, "the folder and its refs as they were");
    assert!(after.1 == before.1, "its index as it was");

    let (_two, _also, two) = there.serve();
    let folder = there.root.join("Work");
    let restore =
        json!({ "from": file, "phrase": words.join(" "), "folder": folder, "trusted": true });
    let back = there.ok("projects.restore", None, restore);
    assert_eq!(text(&back["id"]), project, "under its own id");
    assert_ne!(one["host_key"], two["host_key"], "another machine");
    // Its folder is back: the branch at its commit, the work not
    // committed on top, the secret and the remote; not the build's.
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!(git(&folder, &["branch", "--show-current"]).trim(), "main");
    assert_eq!(
        (read("README"), read("notes.txt"), read(".env")),
        ("two".into(), "new".into(), "SECRET=1".into())
    );
    assert!(!folder.join("node_modules").exists());
    let status = git(&folder, &["status", "--porcelain"]);
    assert_eq!(status, " M README\n?? notes.txt\n", "{status}");
    let origin = git(&folder, &["remote", "get-url", "origin"]);
    assert_eq!(origin.trim(), "https://example.com/work.git");
    let again = json!({ "thread": sent["task"], "text": "again" });
    there.ok("agents.send", Some(&project), again);
    let items = replied(&there, &project, &sent["task"], "again");
    let said: Vec<&Value> = items.iter().map(|item| &item["body"]["text"]).collect();
    assert!(said.contains(&&json!("You said: hello")), "{said:?}");

    // Its Copy is back in this machine's Copies' folder, with its work, and
    // the Task in it goes on there (#3052).
    let landed = copies(&there);
    assert_eq!(landed.len(), 1, "{landed:?}");
    let landed = PathBuf::from(text(&landed[0]["folder"]));
    assert!(landed.starts_with(&there.root), "{landed:?}");
    assert_eq!(
        std::fs::read_to_string(landed.join("README")).unwrap(),
        "fed in the Copy"
    );
    let cat = json!({ "thread": fed["task"], "text": "cat README" });
    there.ok("agents.send", Some(&project), cat);
    let read = wait_for(Duration::from_secs(30), || {
        let view = there.ok(
            "agents.task",
            Some(&project),
            json!({ "thread": fed["task"] }),
        );
        let items = view["items"].as_array().unwrap().clone();
        let last = &items.last()?["body"]["text"];
        (last == &json!("README holds fed in the Copy.")).then_some(())
    });
    assert!(read.is_some(), "its turn reads the Copy's work there");
}
