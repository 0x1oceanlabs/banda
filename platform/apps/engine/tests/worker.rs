//! Installed Apps as the kernel runs them, on a real Node: the clients
//! App, Banda's example of an App from a folder, and an App whose methods
//! go wrong (ADR 0126, decisions 3, 4 and 7).

use banda_apps::Apps;
use banda_apps::folder::Folder;
use banda_apps::installed::{Installed, InstalledFrom};
use banda_kernel::{
    AgentId, Caller, Code, CommandId, Does, Kernel, Participant, PersonId, ProjectSummary, Refusal,
};
use banda_system::host::Node;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// A Node on this machine's PATH, which the tests run workers on.
fn node() -> Option<Node> {
    let program = banda_system::host::find("node", &banda_system::host::path())?;
    Some(Node {
        program,
        electron: false,
    })
}

fn folder(app: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/folders")
        .join(app)
}

struct Host {
    kernel: Arc<Kernel>,
    owner: PersonId,
    /// Its machine's folders, which go with it.
    #[allow(dead_code)]
    dir: tempfile::TempDir,
}

/// Installs `apps`, each from its folder, in a machine's data, as an
/// install does while no engine runs there.
fn install(dir: &Path, owner: PersonId, apps: &[&Path]) {
    let installed = Installed::in_folder(dir.join("data/apps"));
    for from in apps {
        let from = InstalledFrom {
            from: from.to_path_buf(),
            git: None,
            by: Participant::Person(owner),
            project: None,
            at: banda_kernel::now_ms(),
        };
        let app = Folder::read(&from.from).unwrap();
        let copy = installed.stage(&app, &from.from, from.at).unwrap();
        installed.commit(&app, &from, &copy, &[]).unwrap();
    }
}

/// Starts an engine's kernel over `dir`, serving what is installed there,
/// as the engine does as it starts.
async fn serve(dir: &Path, owner: PersonId, node: Option<Node>) -> Arc<Kernel> {
    serve_within(dir, owner, node, PATIENT).await
}

/// How long a test waits for an App's answer: long enough for a worker's
/// first start on a loaded machine, which on Windows is past two seconds.
const PATIENT: Duration = Duration::from_secs(30);

/// As [`serve`], for the test of a method that does not answer in `within`.
async fn serve_within(
    dir: &Path,
    owner: PersonId,
    node: Option<Node>,
    within: Duration,
) -> Arc<Kernel> {
    let registry = banda_kernel::Registry::new();
    let apps = Apps::new(Vec::new(), dir.join("data/apps"))
        .serving(registry.clone(), node)
        .answering_within(within);
    let kernel = Kernel::builder(dir.join("root"), dir.join("data"), owner)
        .machine(dir.join("state/machine"))
        .environment(banda_environments::Local)
        .registry(registry)
        .module(apps.clone());
    let kernel = (apps.at_start().into_iter())
        .fold(kernel, |kernel, (served, app)| kernel.added(served, app));
    kernel.open().await.unwrap()
}

async fn host(apps: &[&str]) -> Host {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let folders: Vec<PathBuf> = apps.iter().map(|app| folder(app)).collect();
    let folders: Vec<&Path> = folders.iter().map(|folder| &**folder).collect();
    install(dir.path(), owner, &folders);
    // Only `trouble` has a method that never answers: its test waits two
    // seconds for it, not PATIENT.
    let within = match apps.contains(&"trouble") {
        true => Duration::from_secs(2),
        false => PATIENT,
    };
    let kernel = serve_within(dir.path(), owner, node(), within).await;
    Host { kernel, owner, dir }
}

impl Host {
    fn person(&self) -> Participant {
        Participant::Person(self.owner)
    }

    async fn project(&self, name: &str) -> ProjectSummary {
        let command = Some(CommandId::new());
        let create = json!({ "name": name });
        let created = (self.kernel).call(self.person(), "projects.create", None, command, create);
        serde_json::from_value(created.await.unwrap()).unwrap()
    }

    /// The tools an Agent may call, as `banda mcp` lists them.
    async fn tools(&self) -> Vec<banda_kernel::Tool> {
        let listed = (self.kernel).call(self.person(), "projects.tools", None, None, json!({}));
        serde_json::from_value(listed.await.unwrap()).unwrap()
    }

    /// Calls a method of an App in `project` as the Person, a new command.
    async fn call(
        &self,
        project: &ProjectSummary,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let command = Some(CommandId::new());
        (self.kernel)
            .call(self.person(), method, Some(project.id), command, params)
            .await
    }
}

/// Without a Node there is nothing to run: said once, the tests pass.
macro_rules! needs_node {
    () => {
        if node().is_none() {
            eprintln!("no node on PATH: the workers' tests need one");
            return;
        }
    };
}

#[tokio::test]
async fn an_installed_app_keeps_what_its_commands_write_in_each_project_and_agents_call_it() {
    needs_node!();
    let host = host(&["clients"]).await;
    let (work, home) = (host.project("Work").await, host.project("Home").await);

    let anna = json!({ "name": "Anna", "city": "Berlin", "email": "anna@example.com" });
    let added = host.call(&work, "clients.add", anna).await.unwrap();
    assert_eq!(
        added,
        json!({ "id": 1, "name": "Anna", "city": "Berlin", "email": "anna@example.com" })
    );
    let boris = host.call(
        &work,
        "clients.add",
        json!({ "name": "Boris", "city": "Lisbon" }),
    );
    assert_eq!(boris.await.unwrap()["id"], 2);

    // Another caller reads what was kept: an Agent, under its pass, in its
    // Project, by the method its tool names.
    let agent = Caller::agent(AgentId::new(), work.id);
    let find = json!({ "city": "berlin" });
    let found = host
        .kernel
        .call(agent, "clients.find", None, None, find.clone());
    assert_eq!(
        found.await.unwrap(),
        json!([{ "id": 1, "name": "Anna", "city": "Berlin", "email": "anna@example.com" }])
    );
    let tools = host.tools().await;
    let tool = tools
        .iter()
        .find(|tool| tool.name == "clients_find")
        .unwrap();
    assert_eq!(tool.method, "clients.find");
    // A tool says what its method does: this one reads, and one that
    // adds acts.
    assert_eq!(tool.does, Does::Read);
    let adds = tools.iter().find(|tool| tool.name == "clients_add");
    assert_eq!(adds.unwrap().does, Does::Act);
    assert!(tool.description.starts_with("Finds clients"));
    assert_eq!(tool.schema["properties"]["city"]["type"], "string");

    // Its data is each Project's: the other has its own empty tables.
    assert_eq!(
        host.call(&home, "clients.find", find).await.unwrap(),
        json!([])
    );

    // A refusal its method makes reaches the caller as it is, and the
    // command wrote nothing.
    let nobody = host.call(&work, "clients.note", json!({ "client": 9, "text": "?" }));
    let refused = nobody.await.unwrap_err();
    assert_eq!(
        (refused.code, &*refused.message),
        (Code::NotFound, "No client has the id 9.")
    );
    let noted = host.call(
        &work,
        "clients.note",
        json!({ "client": 1, "text": "Likes tea." }),
    );
    assert_eq!(noted.await.unwrap(), json!({ "client": "Anna" }));
    let notes = host
        .call(&work, "clients.notes", json!({ "client": 1 }))
        .await;
    assert_eq!(notes.unwrap()[0]["text"], "Likes tea.");

    // Its events are in the Project's log, under its name, by who called.
    let log = host.kernel.project(work.id).await.unwrap();
    let said = log.events_after(0, Default::default(), 10).await.unwrap();
    let kinds: Vec<_> = (said.iter())
        .map(|event| (&*event.module, &*event.kind, event.subject.as_deref()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("clients", "added", Some("1")),
            ("clients", "added", Some("2")),
            ("clients", "noted", Some("1")),
        ]
    );
    assert_eq!(said[0].author, host.person());
    assert_eq!(said[0].payload["name"], "Anna");
}

#[tokio::test]
async fn a_command_sent_again_writes_once_and_commands_of_one_project_run_one_at_a_time() {
    needs_node!();
    let host = host(&["clients"]).await;
    let work = host.project("Work").await;
    let command = Some(CommandId::new());
    let add = |name: &str, command| {
        let params = json!({ "name": name });
        (host.kernel).call(host.person(), "clients.add", Some(work.id), command, params)
    };
    let first = add("Anna", command).await.unwrap();
    assert_eq!(
        add("Anna", command).await.unwrap(),
        first,
        "the receipt's answer"
    );

    // Ten at once each read the next id and write it: one at a time, no
    // two take the same.
    let all = (0..10).map(|n| add(&format!("Client {n}"), Some(CommandId::new())));
    let added = futures::future::join_all(all).await;
    let mut ids: Vec<i64> = (added.into_iter())
        .map(|client| client.unwrap()["id"].as_i64().unwrap())
        .collect();
    ids.sort();
    assert_eq!(ids, (2..=11).collect::<Vec<_>>());
    let found = host.call(&work, "clients.find", json!({})).await.unwrap();
    assert_eq!(found.as_array().unwrap().len(), 11);
}

#[tokio::test]
async fn what_goes_wrong_in_an_app_stays_in_that_app() {
    needs_node!();
    let host = host(&["clients", "trouble"]).await;
    let work = host.project("Work").await;
    let call = |method: &'static str, params: Value| host.call(&work, method, params);
    let kept = || async { call("trouble.kept", json!({})).await.unwrap() };
    call("trouble.keep", json!({ "word": "one" }))
        .await
        .unwrap();

    // Params that do not fit what the method declared are refused before
    // its code runs, with where.
    for (params, why) in [
        (json!({}), "clients.add: params.name is required."),
        (
            json!({ "name": 7 }),
            "clients.add: params.name is a number, not string.",
        ),
    ] {
        let refused = call("clients.add", params).await.unwrap_err();
        assert_eq!((refused.code, &*refused.message), (Code::Invalid, why));
    }
    assert_eq!(call("clients.find", json!({})).await.unwrap(), json!([]));

    // A write past its own tables is refused, and nothing of the command
    // is kept, the write before it too: the App's to put right.
    let strayed = call("trouble.stray", json!({ "word": "two" }))
        .await
        .unwrap_err();
    assert_eq!(strayed.code, Code::Internal);
    assert!(
        strayed
            .message
            .starts_with("trouble.stray failed: its write 2:"),
        "{}",
        strayed.message
    );
    assert_eq!(kept().await, json!(["one"]));
    // What its table's own rules refuse is how things stand.
    let twice = call("trouble.keep", json!({ "word": "one" })).await;
    assert_eq!(twice.unwrap_err().code, Code::Conflict);
    // A read past them is refused to the worker, which goes on.
    let peeked = call("trouble.peek", json!({})).await.unwrap();
    let refused = peeked["refused"].as_str().unwrap();
    assert!(refused.contains("prohibited"), "{peeked}");
    // An event the App does not declare is refused, and nothing of the
    // command is kept; so is one of another version than it declared, or
    // with a payload that does not fit.
    for (method, params, why) in [
        (
            "trouble.blurt",
            json!({ "word": "two" }),
            "trouble.blurt failed: it emitted \"shouted\", an event methods.json does not declare: add \"shouted\": { \"kind\": \"event\", \"about\": … } there.",
        ),
        (
            "trouble.mumble",
            json!({ "word": "two", "version": 1, "payload": { "word": "two" } }),
            "trouble.mumble failed: it emitted \"said\" with a version that is not its major in methods.json, 2: leave version out.",
        ),
        (
            "trouble.mumble",
            json!({ "word": "two" }),
            "trouble.mumble failed: it emitted \"said\", and its payload.word is required.",
        ),
    ] {
        let refused = call(method, params).await.unwrap_err();
        assert_eq!((refused.code, &*refused.message), (Code::Internal, why));
    }
    assert_eq!(kept().await, json!(["one"]));
    // A call writes nothing.
    let scribbled = call("trouble.scribble", json!({ "word": "three" }))
        .await
        .unwrap_err();
    assert_eq!(scribbled.code, Code::Internal);
    assert!(
        scribbled.message.contains("a call writes nothing"),
        "{}",
        scribbled.message
    );
    // What its code throws says so, by its name.
    let failed = call("trouble.fail", json!({})).await.unwrap_err();
    assert_eq!(failed.code, Code::Internal);
    assert_eq!(failed.message, "trouble.fail failed: TypeError: it broke");
    // A method not in methods.json is none of the App's.
    let unknown = call("trouble.hidden", json!({})).await.unwrap_err();
    assert_eq!(unknown.code, Code::Invalid);

    // A method that does not answer in time may have run, and Banda wrote
    // nothing; its worker is let go of, and the next call starts another.
    let slow = call("trouble.slow", json!({})).await.unwrap_err();
    assert_eq!(slow.code, Code::MayHaveRun);
    assert!(
        slow.message.contains("did not answer in 2 s"),
        "{}",
        slow.message
    );
    assert_eq!(kept().await, json!(["one"]));
    // So may one whose worker ended before it answered.
    let died = call("trouble.die", json!({})).await.unwrap_err();
    assert_eq!(died.code, Code::MayHaveRun);
    assert!(
        died.message
            .starts_with("trouble.die got no answer: its worker ended"),
        "{}",
        died.message
    );
    assert_eq!(kept().await, json!(["one"]));

    // The other App never noticed, and each call says who calls and where.
    call("clients.add", json!({ "name": "Anna" }))
        .await
        .unwrap();
    let who = call("trouble.who", json!({})).await.unwrap();
    assert_eq!(who["by"], json!(host.person()));
    assert_eq!(
        who["project"],
        json!({ "id": work.id, "folder": work.folder })
    );
    assert!(
        host.tools()
            .await
            .iter()
            .all(|tool| tool.name != "trouble_who")
    );

    // A view that answers no Tree is refused where it is wrong, before
    // any client draws it.
    let mess = call("trouble.mess", json!({})).await.unwrap_err();
    assert_eq!(mess.code, Code::Internal);
    assert_eq!(
        mess.message,
        "trouble.mess failed: its Tree does not read. children[0] (Tabel): there is no such node: the nodes are Card, Grid, Tabs, Accordion, Dialog, Table, List, Chart, Stat, Progress, Form, Button, Link, Badge, Alert, Empty, Separator and Markdown."
    );

    // An event the App declared is written with the major it gave it.
    let said = json!({ "word": "two", "payload": { "word": "two" } });
    call("trouble.mumble", said).await.unwrap();
    assert_eq!(kept().await, json!(["one", "two"]));
    let log = host.kernel.project(work.id).await.unwrap();
    let events = log.events_after(0, Default::default(), 10).await.unwrap();
    let said = events.iter().find(|event| event.kind == "said").unwrap();
    assert_eq!((&*said.module, said.version), ("trouble", 2));
}

#[tokio::test]
async fn an_apps_view_answers_its_screen_as_a_tree_the_engine_read() {
    needs_node!();
    let host = host(&["clients"]).await;
    let work = host.project("Work").await;
    let anna = json!({ "name": "Anna", "city": "Berlin" });
    host.call(&work, "clients.add", anna).await.unwrap();
    host.call(&work, "clients.add", json!({ "name": "Boris" }))
        .await
        .unwrap();
    let note = json!({ "client": 1, "text": "Likes tea." });
    host.call(&work, "clients.note", note).await.unwrap();

    // The view is listed as one, and is no Agent's tool.
    let described = (host.kernel).call(host.person(), "apps.describe", None, None, json!({}));
    let described = described.await.unwrap();
    let clients = (described.as_array().unwrap().iter())
        .find(|app| app["id"] == "clients")
        .unwrap();
    let home = (clients["methods"].as_array().unwrap().iter())
        .find(|method| method["name"] == "home")
        .unwrap();
    assert_eq!(
        (&home["kind"], &home["does"], &home["tool"]),
        (&json!("view"), &json!("read"), &Value::Null)
    );

    // So are the events it declares, each as `methods.json` writes it.
    let events = clients["events"].as_array().unwrap();
    let names: Vec<&Value> = events.iter().map(|event| &event["name"]).collect();
    assert_eq!(names, ["added", "noted"]);
    let written = include_str!("folders/clients/methods.json");
    let written: Value = serde_json::from_str(written).unwrap();
    for event in events {
        let written = &written[event["name"].as_str().unwrap()];
        assert_eq!(event["about"], written["about"]);
        assert_eq!(event["payload"], written["payload"]);
        assert_eq!(
            (&event["major"], &event["published"]),
            (&json!(1), &json!(false))
        );
    }

    // Its Tree, as the client gets it: the Form has its fields, from the
    // params of the command it sends.
    let log = (host.kernel.follow(host.person(), work.id).await).unwrap();
    let said = log.events_after(0, Default::default(), 10).await.unwrap();
    let at = said.last().unwrap().seq;
    let tree = host.call(&work, "clients.home", json!({}));
    let column = |key: &str, title: &str, shown: &str| json!({ "key": key, "title": title, "as": shown, "tones": {} });
    let field = |name: &str, label: &str, required: bool| {
        json!({ "name": name, "label": label, "kind": "text", "required": required,
            "placeholder": null, "about": null, "value": null, "min": null, "max": null,
            "step": null, "options": [] })
    };
    assert_eq!(
        tree.await.unwrap(),
        json!({
            // The log's place after what was added and noted.
            "at": at,
            "title": "Clients",
            "about": "The people I work with: who they are, where, and notes on each.",
            "children": [
                { "node": "Table", "empty": "No clients yet", "search": false, "open": null,
                  "actions": [],
                  "columns": [column("name", "Name", "text"), column("city", "City", "text"),
                              column("email", "Email", "text"), column("notes", "Notes", "badge")],
                  "rows": [
                    { "name": "Anna", "city": "Berlin", "email": null, "notes": 1 },
                    { "name": "Boris", "city": null, "email": null, "notes": null } ] },
                { "node": "Card", "title": "Add a client", "about": null, "children": [
                    { "node": "Form", "title": null, "command": "add", "submit": "Add client",
                      "params": {},
                      "fields": [field("name", "Name", true), field("city", "City", false),
                                 field("email", "Email", false)] } ] },
            ]
        })
    );
}

#[tokio::test]
async fn a_screen_of_every_node_reads_and_a_rows_action_carries_its_form() {
    needs_node!();
    let host = host(&["deals"]).await;
    let work = host.project("Work").await;
    let anna = json!({ "client": "Anna", "amount": 12000, "stage": "talks", "due": "2020-01-15" });
    host.call(&work, "deals.add", anna).await.unwrap();
    let tree = host.call(&work, "deals.home", json!({})).await.unwrap();
    let nodes: Vec<&str> = (tree["children"].as_array().unwrap().iter())
        .map(|node| node["node"].as_str().unwrap())
        .collect();
    // What is past due is said first.
    assert_eq!(nodes, ["Alert", "Grid", "Tabs", "Dialog", "Accordion"]);
    let table = &tree["children"][2]["tabs"][0]["children"][0];
    assert_eq!(table["rows"][0]["client"], "Anna");
    // The Edit action's form has the fields the App chose, each of the
    // kind it asked for within its param's own.
    let kinds: Vec<&str> = (table["actions"][0]["form"]["fields"]
        .as_array()
        .unwrap()
        .iter())
    .map(|field| field["kind"].as_str().unwrap())
    .collect();
    assert_eq!(
        kinds,
        ["text", "number", "radio", "date", "slider", "switch"]
    );
    // And the row is changed by what it sends.
    let won = json!({ "id": 1, "stage": "won" });
    host.call(&work, "deals.update", won).await.unwrap();
    let tree = host.call(&work, "deals.home", json!({})).await.unwrap();
    assert_eq!(tree["children"][0]["node"], "Grid");
}

/// Starts the engine's kernel over `dir` again, once the one before let go
/// of its Project: its lock is let go of a moment after the kernel.
async fn serve_again(dir: &Path, owner: PersonId) -> Arc<Kernel> {
    for _ in 0..200 {
        let kernel = serve(dir, owner, node()).await;
        if kernel.projects().await.len() == 1 {
            return kernel;
        }
        drop(kernel);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the Project never opened again");
}

#[tokio::test]
async fn an_app_whose_code_or_tables_are_broken_is_off_alone() {
    needs_node!();
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    // The clients App with a typo in its code, and the trouble App with one
    // in its tables.
    let copy = |app: &str| {
        let to = dir.path().join("written").join(app);
        let files = [
            "app.toml",
            "methods.json",
            "worker.mjs",
            "migrations/001.sql",
        ];
        for file in files {
            std::fs::create_dir_all(to.join(file).parent().unwrap()).unwrap();
            std::fs::copy(folder(app).join(file), to.join(file)).unwrap();
        }
        to
    };
    let (clients, trouble) = (copy("clients"), copy("trouble"));
    std::fs::write(clients.join("worker.mjs"), "export const methods = {\n").unwrap();
    let typo = "CREATE TABEL trouble_words (word TEXT)";
    std::fs::write(trouble.join("migrations/001.sql"), typo).unwrap();
    install(dir.path(), owner, &[&clients, &trouble]);
    let kernel = serve(dir.path(), owner, node()).await;
    let host = Host { kernel, owner, dir };
    // The Project opens, and each App says why it is off.
    let work = host.project("Work").await;
    let off = |method: &'static str| {
        let called = host.call(&work, method, json!({}));
        async move { called.await.unwrap_err() }
    };
    let code = off("clients.find").await;
    assert_eq!(code.code, Code::AppUnavailable);
    let words = "clients does not run. Its worker did not start:";
    assert!(code.message.starts_with(words), "{}", code.message);
    assert!(code.message.contains("SyntaxError"), "{}", code.message);
    let tables = off("trouble.kept").await;
    assert_eq!(tables.code, Code::AppUnavailable);
    let words = "Step 1 of its tables failed";
    assert!(tables.message.contains(words), "{}", tables.message);

    // Code that lacks a method methods.json declares says so as it starts.
    let Host { kernel, owner, dir } = host;
    drop(kernel);
    std::fs::write(
        clients.join("worker.mjs"),
        "export const methods = { add() {} }\n",
    )
    .unwrap();
    install(dir.path(), owner, &[&clients]);
    let kernel = serve_again(dir.path(), owner).await;
    let host = Host { kernel, owner, dir };
    let lacks = host.call(&work, "clients.add", json!({ "name": "Anna" }));
    let lacks = lacks.await.unwrap_err();
    assert_eq!(lacks.code, Code::AppUnavailable);
    let words = "methods.json declares find, and worker.mjs exports no method of that name.";
    assert!(lacks.message.ends_with(words), "{}", lacks.message);

    // Put right and installed again, they run from the engine's next start.
    let Host { kernel, owner, dir } = host;
    drop(kernel);
    install(dir.path(), owner, &[&folder("clients"), &folder("trouble")]);
    let kernel = serve_again(dir.path(), owner).await;
    let host = Host { kernel, owner, dir };
    let called = host.call(&work, "clients.add", json!({ "name": "Anna" }));
    called.await.unwrap();
    let called = host.call(&work, "trouble.keep", json!({ "word": "one" }));
    called.await.unwrap();
}

#[tokio::test]
async fn an_installed_app_on_a_machine_with_no_node_is_listed_and_says_why_it_does_not_run() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    install(dir.path(), owner, &[&folder("clients")]);
    let kernel = serve(dir.path(), owner, None).await;
    let host = Host { kernel, owner, dir };
    let work = host.project("Work").await;
    let refused = host
        .call(&work, "clients.find", json!({}))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::AppUnavailable);
    assert!(refused.message.contains("no Node"), "{}", refused.message);
    // It is among what the engine runs, and the list says it runs this
    // version.
    let person = host.person();
    let described = (host.kernel).call(person, "apps.describe", None, None, json!({}));
    let described = described.await.unwrap();
    assert_eq!(described[0]["id"], "clients");
    assert_eq!(described[0]["methods"][1]["tool"], "clients_find");
    let installed = (host.kernel).call(person, "apps.installed", None, None, json!({}));
    assert_eq!(installed.await.unwrap()[0]["runs"], true);
}

/// An App installed while the engine runs is there at once, in every
/// Project, and so is one installed again or removed (ADR 0126, decision
/// 5): nothing restarts, and each change is said.
#[tokio::test]
async fn an_app_installed_while_the_engine_runs_is_there_at_once_and_is_replaced_and_removed() {
    needs_node!();
    let host = host(&[]).await;
    let work = host.project("Work").await;
    let machine = |method: &'static str, params: Value| {
        let command = Some(CommandId::new());
        (host.kernel).call(host.person(), method, None, command, params)
    };
    // The engine says its Apps now, and again as they change.
    let changes = (host.kernel).stream(host.person(), "machine.apps", None, json!({}));
    let mut changes = changes.await.unwrap();
    assert_eq!(changes.recv().await.unwrap(), json!([]));

    // The clients App, written in the Project's folder with its first step
    // alone, and installed.
    let written = Path::new(&work.folder).join("clients");
    let copy = |file: &str| {
        std::fs::create_dir_all(written.join(file).parent().unwrap()).unwrap();
        std::fs::copy(folder("clients").join(file), written.join(file)).unwrap();
    };
    for file in [
        "app.toml",
        "methods.json",
        "worker.mjs",
        "migrations/001.sql",
    ] {
        copy(file);
    }
    let install = || machine("apps.install", json!({ "folder": written }));
    let installed = install().await.unwrap();
    assert_eq!(
        (&installed["runs"], &installed["off"]),
        (&json!(true), &json!([]))
    );
    let listed = json!([{ "id": "clients", "version": "0.1.0", "api": 1 }]);
    assert_eq!(changes.recv().await.unwrap(), listed);
    // It runs, its methods are tools, and the welcome's list has it.
    let anna = json!({ "name": "Anna", "city": "Berlin" });
    host.call(&work, "clients.add", anna).await.unwrap();
    assert!(
        host.tools()
            .await
            .iter()
            .any(|tool| tool.name == "clients_add")
    );
    assert_eq!(host.kernel.apps()[0].id, "clients");
    // Its notes wait for their table: the second step is not installed.
    let early = host
        .call(&work, "clients.notes", json!({ "client": 1 }))
        .await;
    assert_eq!(early.unwrap_err().code, Code::Internal);

    // Installed again with a step that fails, it is refused with why, and
    // the App goes on as it ran.
    let typo = "CREATE TABEL clients_notes (id)";
    std::fs::write(written.join("migrations/002.sql"), typo).unwrap();
    let refused = install().await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    let words = "migrations: Step 2 of its tables failed";
    assert!(refused.message.starts_with(words), "{}", refused.message);
    let found = host.call(&work, "clients.find", json!({ "city": "Berlin" }));
    assert_eq!(found.await.unwrap()[0]["name"], "Anna");

    // A step that fails only over what one Project holds turns it off
    // there alone, and the install says where and why: two clients of one
    // name here, and a rule against it.
    let again = json!({ "name": "Anna", "city": "Lisbon" });
    host.call(&work, "clients.add", again).await.unwrap();
    let home = host.project("Home").await;
    let unique = "CREATE UNIQUE INDEX clients_people_by_name ON clients_people (name)";
    std::fs::write(written.join("migrations/002.sql"), unique).unwrap();
    let partly = install().await.unwrap();
    assert_eq!(partly["off"].as_array().unwrap().len(), 1);
    assert_eq!(partly["off"][0]["project"], json!(work.id));
    let why = partly["off"][0]["why"].as_str().unwrap();
    assert!(why.starts_with("Step 2 of its tables failed"), "{why}");
    let off = host
        .call(&work, "clients.find", json!({}))
        .await
        .unwrap_err();
    assert_eq!(off.code, Code::AppUnavailable);
    assert_eq!(
        host.call(&home, "clients.find", json!({})).await.unwrap(),
        json!([])
    );

    // The step put right and installed again, it has what it kept, and its
    // new table, with no restart.
    copy("migrations/002.sql");
    let mended = install().await.unwrap();
    assert_eq!(mended["off"], json!([]));
    let found = host.call(&work, "clients.find", json!({ "city": "Berlin" }));
    assert_eq!(found.await.unwrap()[0]["name"], "Anna");
    let noted = host.call(
        &work,
        "clients.note",
        json!({ "client": 1, "text": "Tea." }),
    );
    noted.await.unwrap();

    // Removed, it has no method and no tool; installed again, its data is
    // there.
    machine("apps.remove", json!({ "id": "clients" }))
        .await
        .unwrap();
    let gone = host
        .call(&work, "clients.find", json!({}))
        .await
        .unwrap_err();
    assert_eq!(gone.code, Code::Invalid);
    assert!(
        host.tools()
            .await
            .iter()
            .all(|tool| tool.name != "clients_add")
    );
    assert!(host.kernel.apps().is_empty());
    install().await.unwrap();
    let notes = host
        .call(&work, "clients.notes", json!({ "client": 1 }))
        .await;
    assert_eq!(notes.unwrap()[0]["text"], "Tea.");
}

/// What an App keeps in a Project reads without the App, as lines (ADR
/// 0085, decision 10): its ledger and its tables' CREATE, its events, and
/// each table a row a line.
#[tokio::test]
async fn an_apps_data_is_exported_as_lines_anyone_can_read() {
    needs_node!();
    let host = host(&["clients"]).await;
    let work = host.project("Work").await;
    let anna = json!({ "name": "Anna", "city": "Berlin" });
    host.call(&work, "clients.add", anna).await.unwrap();
    let note = json!({ "client": 1, "text": "Likes tea." });
    host.call(&work, "clients.note", note).await.unwrap();

    let export = |by: Caller, app: &'static str| {
        let params = json!({ "project": work.id, "app": app });
        let kernel = host.kernel.clone();
        async move {
            let mut pieces = kernel.stream(by, "apps.export", None, params).await?;
            let (mut lines, mut done) = (Vec::new(), Value::Null);
            while let Some(piece) = pieces.recv().await {
                if let Some(counts) = piece.get("done") {
                    done = counts.clone();
                    continue;
                }
                let file = piece["file"].as_str().unwrap().to_owned();
                for line in piece["lines"].as_array().unwrap() {
                    lines.push((file.clone(), line.clone()));
                }
            }
            // An export is whole when it says so, by how much it holds.
            let mut counted = serde_json::Map::new();
            for (file, _) in &lines {
                let count = counted.get(file).and_then(Value::as_u64).unwrap_or(0);
                counted.insert(file.clone(), json!(count + 1));
            }
            assert_eq!(done, Value::Object(counted));
            Ok::<_, Refusal>(lines)
        }
    };
    let lines = export(host.person().into(), "clients").await.unwrap();
    let files: Vec<&str> = lines.iter().map(|(file, _)| &**file).collect();
    assert_eq!(
        files,
        [
            "app.json",
            "events.ndjson",
            "events.ndjson",
            "clients_notes.ndjson",
            "clients_people.ndjson",
        ]
    );
    let head = &lines[0].1;
    assert_eq!(
        (&head["id"], &head["version"], &head["ledger"]),
        (&json!("clients"), &json!("0.1.0"), &json!(2))
    );
    assert_eq!(head["tables"][1]["name"], "clients_people");
    let create = head["tables"][1]["create"].as_str().unwrap();
    assert!(
        create.starts_with("CREATE TABLE clients_people"),
        "{create}"
    );
    assert_eq!(
        (&lines[1].1["kind"], &lines[2].1["kind"]),
        (&json!("added"), &json!("noted"))
    );
    assert_eq!(lines[3].1["text"], "Likes tea.");
    let person = &lines[4].1;
    assert_eq!(
        (&person["id"], &person["name"], &person["city"]),
        (&json!(1), &json!("Anna"), &json!("Berlin"))
    );
    assert_eq!(person["email"], Value::Null);

    // An App that keeps nothing here exports its head alone; a name that
    // is no App's is refused, and so is an Agent: it is all the App holds.
    let nothing = export(host.person().into(), "nothing").await.unwrap();
    assert_eq!(nothing.len(), 1);
    assert_eq!(
        nothing[0].1,
        json!({ "id": "nothing", "version": null, "ledger": 0, "tables": [] })
    );
    let reserved = export(host.person().into(), "sqlite").await.unwrap_err();
    assert_eq!(reserved.code, Code::Invalid);
    let agent = Caller::agent(AgentId::new(), work.id);
    assert_eq!(
        export(agent, "clients").await.unwrap_err().code,
        Code::Forbidden
    );

    // Removed, its data is still there to export.
    let command = Some(CommandId::new());
    let remove = json!({ "id": "clients" });
    (host.kernel)
        .call(host.person(), "apps.remove", None, command, remove)
        .await
        .unwrap();
    let after = export(host.person().into(), "clients").await.unwrap();
    assert_eq!(after.len(), lines.len());
    assert_eq!(after[4].1["name"], "Anna");
}

/// An Agent reads a screen as its Person does (ADR 0139): the view's Tree
/// as text, each control with the tool it sends.
#[tokio::test]
async fn an_apps_screen_reads_as_text_with_the_tool_each_control_sends() {
    needs_node!();
    let host = host(&["deals"]).await;
    let work = host.project("Work").await;
    let anna = json!({ "client": "Anna", "amount": 12000, "stage": "talks", "due": "2020-01-15" });
    host.call(&work, "deals.add", anna).await.unwrap();
    let screen = host.call(&work, "deals.screen", json!({})).await.unwrap();
    let screen = screen.as_str().unwrap();
    // Its words and values, in the Tree's order.
    assert!(screen.starts_with("# Deals\n"), "{screen}");
    for line in [
        "Alert (warning): 1 open deal is past due — Anna",
        "Tab \"Open\":",
        "    0. id: 1, client: \"Anna\", amount: 12000, stage: \"talks\", due: \"2020-01-15\", chance: 50, paid: false",
        // A row's own screen is this tool again, by the row's id.
        "    A row opens: tool deals_screen {view: \"deal\", args: {id: the row's id}}",
        "    Of a row, \"Won\" (good): tool deals_update {stage: \"won\", id: the row's id}",
        // What the Person is asked first, the Agent reads (decision 4).
        "    Of a row, \"Delete\" (bad): tool deals_remove {id: the row's id} — it asks your Person first: \"Delete this deal? It can't be undone.\"",
        // A form's fields are its command's params; the row fills them.
        "      Form, \"Save\": tool deals_update {id: the row's id, client, amount, stage, due, chance, paid}",
        "        stage (Stage, radio, one of new | talks | won | lost)",
        "  Form, \"Add deal\": tool deals_add {client, amount, stage, due, chance, paid}",
        "    client (Client, text, required)",
    ] {
        assert!(
            screen.lines().any(|had| had == line),
            "no line {line:?} in:\n{screen}"
        );
    }
    // Every tool it names is one the App has.
    let tools: Vec<String> = (host.tools().await.into_iter())
        .map(|tool| tool.name)
        .collect();
    let named = screen
        .split("tool ")
        .skip(1)
        .map(|rest| rest.split(' ').next().unwrap());
    for tool in named {
        assert!(
            tools.contains(&tool.to_owned()),
            "{tool} is no tool: {tools:?}"
        );
    }
    assert!(tools.contains(&"deals_screen".to_owned()), "{tools:?}");

    // Another view, by its own args; and a page of rows, read on by `from`.
    for client in ["Boris", "Clara"] {
        let more = json!({ "client": client, "amount": 1 });
        host.call(&work, "deals.add", more).await.unwrap();
    }
    let deal = json!({ "view": "deal", "args": { "id": 1 } });
    let deal = host.call(&work, "deals.screen", deal).await.unwrap();
    assert!(deal.as_str().unwrap().contains("Anna"), "{deal}");
    let paged = json!({ "rows": 1, "from": 1 });
    let paged = host.call(&work, "deals.screen", paged).await.unwrap();
    let paged = paged.as_str().unwrap();
    assert!(
        paged.contains("\n    1. id: 2, client: \"Boris\""),
        "{paged}"
    );
    assert!(!paged.contains("client: \"Anna\""), "{paged}");
    assert!(
        paged.contains("    … of 3: read on with `from`: 2."),
        "{paged}"
    );

    // What is no view of the App's is refused with its views.
    let none = json!({ "view": "add" });
    let none = host.call(&work, "deals.screen", none).await.unwrap_err();
    assert_eq!(none.code, Code::Invalid);
    assert!(
        none.message
            .contains("has no view \"add\". Its views: deal, home"),
        "{}",
        none.message
    );
}

#[tokio::test]
async fn an_apps_mcp_server_gives_its_tools_as_the_apps_own() {
    needs_node!();
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = serve(dir.path(), owner, node()).await;
    let person = Participant::Person(owner);
    let call = |method: &'static str, params: Value| {
        kernel.call(person, method, None, Some(CommandId::new()), params)
    };
    let work = call("projects.create", json!({ "name": "Work" })).await;
    let work: ProjectSummary = serde_json::from_value(work.unwrap()).unwrap();
    let asked = |method: &'static str, params: Value| {
        kernel.call(
            person,
            method,
            Some(work.id),
            Some(CommandId::new()),
            params,
        )
    };

    // Installed, its server is asked for its tools, and they are the
    // App's: an Agent's by the App's name, each with the server's words.
    // A tool whose name cannot be one is left out.
    let installed = call("apps.install", json!({ "folder": folder("echo") }));
    assert_eq!(installed.await.unwrap()["runs"], true);
    let listed = || async {
        let listed = kernel.call(person, "projects.tools", None, None, json!({}));
        serde_json::from_value::<Vec<banda_kernel::Tool>>(listed.await.unwrap()).unwrap()
    };
    let tools: Vec<_> = (listed().await.into_iter())
        .filter(|tool| tool.name.starts_with("echo_"))
        .map(|tool| (tool.name, tool.method, tool.description))
        .collect();
    let named = |name: &str, method: &str, about: &str| {
        (name.to_owned(), method.to_owned(), about.to_owned())
    };
    assert_eq!(
        tools,
        [
            named("echo_say", "echo.say", "Says back the words it is given."),
            named(
                "echo_count",
                "echo.count",
                "Counts one more, and says how many it has counted."
            ),
            named("echo_fail", "echo.fail", "Fails, in its own words."),
        ]
    );

    // What the server says only reads is listed as a read, the rest as
    // acts.
    let does: Vec<_> = (listed().await.into_iter())
        .filter(|tool| tool.name.starts_with("echo_"))
        .map(|tool| tool.does)
        .collect();
    assert_eq!(does, [Does::Read, Does::Act, Does::Act]);

    // A call goes to the server, and its text is the answer.
    let said = asked("echo.say", json!({ "words": "hello" })).await;
    assert_eq!(said.unwrap(), json!("You said: hello"));
    // One server serves the App: it counts on from call to call.
    asked("echo.count", json!({})).await.unwrap();
    assert_eq!(asked("echo.count", json!({})).await.unwrap(), json!("2"));
    // What a tool says is an error is a refusal in its words, and a tool
    // it did not list is no method of the App's.
    let failed = asked("echo.fail", json!({})).await.unwrap_err();
    assert_eq!(
        (failed.code, &*failed.message),
        (Code::MayHaveRun, "echo.fail failed: It is not to be had.")
    );
    let unknown = asked("echo.gone", json!({})).await.unwrap_err();
    assert_eq!(unknown.code, Code::Invalid, "{}", unknown.message);
    // A tool that only reads needs the right to read, the rest to write.
    let agent = Caller::agent(AgentId::new(), work.id);
    let by_agent = kernel.call(agent, "echo.say", None, None, json!({ "words": "hi" }));
    assert_eq!(by_agent.await.unwrap(), json!("You said: hi"));

    // The engine starts again: the tools are served as they were kept,
    // and its server starts when one is called.
    drop(kernel);
    let kernel = serve_again(dir.path(), owner).await;
    let listed = kernel.call(person, "projects.tools", None, None, json!({}));
    let listed: Vec<banda_kernel::Tool> = serde_json::from_value(listed.await.unwrap()).unwrap();
    assert!(
        listed.iter().any(|tool| tool.name == "echo_count"),
        "the tools kept with the install are served"
    );
    let counted = kernel.call(
        person,
        "echo.count",
        Some(work.id),
        Some(CommandId::new()),
        json!({}),
    );
    assert_eq!(counted.await.unwrap(), json!("1"));
}
