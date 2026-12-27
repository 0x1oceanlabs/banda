//! Running `banda` under an Agent's pass, trust boundaries and pass persistence.

use super::*;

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
    let whole = String::from_utf8_lossy(&whole.stdout).into_owned();
    assert!(whole.contains("## The workspaces of"), "{whole}");
    assert!(whole.contains("## The last lines of engine.log"), "{whole}");
    let one = json!({ "fingerprint": problem["fingerprint"] });
    let owners = places.ok("problems.problem", None, one.clone());
    assert_ne!(owners["logs"], json!([]), "{owners}");
    assert!(owners["checkout"].is_string(), "{owners}");

    // A Person names the Project a tool's command is asked in.
    let person = places
        .banda(&["tasks", "--project", &work])
        .output()
        .unwrap();
    assert!(person.status.success(), "{person:?}");
    let person: Value = serde_json::from_slice(&person.stdout).unwrap();
    assert_eq!(person["tasks"][0]["id"], sent["task"]);

    let made = json!({ "source": "page", "kind": "MadeUp", "message": "made up" });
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
        // Nor a line of the machine's log, nor the checkout's folder: it is
        // no Person, though its own is an admin who trusts its Project
        // (ADR 0234). The rest is what the owner is told.
        assert!(!reported.contains("engine.log"), "{whose}: {reported}");
        let told = ["call", "problems.problem", "--params", &one.to_string()];
        let told = places.as_agent(variables, &told);
        assert!(told.status.success(), "{whose}: {told:?}");
        let told: Value = serde_json::from_slice(&told.stdout).unwrap();
        assert_eq!(told["ok"]["logs"], json!([]), "{whose}: {told}");
        assert!(told["ok"]["checkout"].is_null(), "{whose}: {told}");
        assert_eq!(told["ok"]["text"], owners["text"], "{whose}: {told}");
        // What broke in Banda, only Banda says: a pass records none.
        let recorded = ["call", "problems.record", "--params", &made.to_string()];
        let forged = places.as_agent(variables, &recorded);
        assert_eq!(refusal(&forged), "forbidden", "{whose}");
    }
    let of_kind = || {
        let kept = places.ok("problems.list", None, json!({}));
        let kept = kept["problems"].as_array().unwrap().clone();
        let made = kept.into_iter().filter(|one| one["kind"] == made["kind"]);
        made.map(|one| one["message"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(of_kind(), Vec::<Value>::new());
    // The very same is taken from the Person, so it was the pass it was
    // refused for.
    places.ok("problems.record", None, made.clone());
    assert_eq!(of_kind(), [made["message"].clone()]);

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

/// What a report takes of the engine's log, through the engine as it is
/// built: Banda's own line, and none that another program's words are in,
/// by the parts the engine names, nor one of a git from before Banda left
/// its words out. Every word here is made up.
#[test]
fn a_problems_report_holds_no_line_of_another_programs_words() {
    use std::io::Write as _;
    let places = Places::new();
    let (_engine, stdin, _) = places.serve();
    let made = json!({ "source": "page", "kind": "MadeUp", "message": "made up" });
    let kept = places.ok("problems.record", None, made);
    let mut log = std::fs::File::options()
        .append(true)
        .open(places.state.join("logs/engine.log"))
        .unwrap();
    let at = "2026-12-27T11:41:09.524163Z";
    for line in [
        " INFO banda_apps::server: marker-of-a-server app=one",
        " INFO banda_apps::worker: marker-of-a-worker app=one",
        " WARN banda_browser::driver: the browser's driver: marker-of-a-driver",
        " WARN banda_browser::chromium: it was not fetched: marker-of-a-download",
        "DEBUG banda_harnesses::acp: marker-of-a-harness harness=one",
        " INFO banda_network::ssh: ssh said: marker-of-ssh machine=\"one\"",
        " WARN banda_network::bringing: its banda refused: marker-of-a-machine",
        " WARN banda::service::app: Banda's app did not open: marker-of-the-system",
        " WARN banda_git::run: git failed args=fetch reason=Other stderr=marker-of-a-git",
        " INFO banda::serve: control-line turns=2",
    ] {
        writeln!(log, "{at} {line}").unwrap();
    }
    let one = json!({ "fingerprint": kept["fingerprint"] });
    let report = places.ok("problems.problem", None, one);
    let lines = report["logs"][0]["lines"].to_string();
    assert!(
        lines.contains("banda::serve: control-line turns=2"),
        "{lines}"
    );
    assert!(!report.to_string().contains("marker-of"), "{report}");
    let words = text(&report["text"]);
    assert!(!words.contains("control-line"), "{words}");
    // An admin's CLI prints it once, after the text and apart from it.
    let printed = ["problems", "report", text(&kept["fingerprint"])];
    let printed = places.banda(&printed).output().unwrap();
    let printed = String::from_utf8_lossy(&printed.stdout).into_owned();
    let after = printed.strip_prefix(words).expect("the text comes first");
    assert_eq!(after.matches("control-line").count(), 1, "{printed}");
    assert!(!printed.contains("marker-of"), "{printed}");
    drop(stdin);
}
