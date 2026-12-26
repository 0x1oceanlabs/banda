//! Installing, listing, calling and removing Apps through `banda app`.

use super::*;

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
