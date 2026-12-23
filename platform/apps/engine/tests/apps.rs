//! The apps module through the kernel, as `banda app`, a window and an
//! Agent's pass use it: what the engine runs, described; and an App
//! installed from a folder, listed, installed again and removed (ADR 0126,
//! decision 5).

use banda_apps::Apps;
use banda_apps::described::AppMethods;
use banda_kernel::{
    AgentId, App, Caller, Code, CommandId, Does, Kernel, Kind, Method, Participant, PersonId,
    ProjectSummary, Refusal, Right,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What the test's engine runs: a notes App with two methods, one an
/// Agent's tool, and a clock with none.
fn runs() -> Vec<AppMethods> {
    let list = Method {
        name: "list",
        kind: Kind::Call,
        right: Right::Read,
        does: Does::Read,
        tool: Some("jot_down"),
        seldom: false,
        pass: false,
        guest: false,
        here: false,
        about: "Every note.".to_owned(),
    };
    let add = Method {
        name: "add",
        kind: Kind::Command,
        right: Right::Write,
        does: Does::Act,
        tool: None,
        seldom: false,
        pass: false,
        guest: false,
        here: false,
        about: "Adds a note.".to_owned(),
    };
    let app = |id: &str, version: &str, methods| AppMethods {
        app: App {
            id: id.to_owned(),
            version: version.to_owned(),
            api: 1,
        },
        methods,
        events: Vec::new(),
    };
    vec![
        app("notes", "0.2.0", vec![list, add]),
        app("clock", "0.1.0", vec![]),
    ]
}

struct Host {
    kernel: Arc<Kernel>,
    owner: PersonId,
    /// Banda's data's `apps`.
    installed: PathBuf,
    _dir: tempfile::TempDir,
}

async fn host() -> Host {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let installed = dir.path().join("data/apps");
    let kernel = Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
        .module(Apps::new(runs(), &installed))
        .machine(dir.path().join("state/machine"))
        .open()
        .await
        .unwrap();
    Host {
        kernel,
        owner,
        installed,
        _dir: dir,
    }
}

impl Host {
    async fn call(
        &self,
        by: impl Into<Caller>,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let command = Some(CommandId::new());
        self.kernel.call(by, method, None, command, params).await
    }

    fn person(&self) -> Participant {
        Participant::Person(self.owner)
    }

    async fn project(&self, name: &str) -> ProjectSummary {
        let created = self.call(self.person(), "projects.create", json!({ "name": name }));
        serde_json::from_value(created.await.unwrap()).unwrap()
    }

    async fn installed(&self) -> Value {
        let listed = self.call(self.person(), "apps.installed", json!({}));
        listed.await.unwrap()
    }
}

/// Writes a clients App in `folder`, at `version`.
fn write_app(folder: &Path, version: &str) {
    std::fs::create_dir_all(folder.join("migrations")).unwrap();
    let manifest = format!(
        "id = \"clients\"\nname = \"Clients\"\nabout = \"The people I work with.\"\n\
         version = \"{version}\"\napi = 1\nentry = \"worker.mjs\"\n"
    );
    std::fs::write(folder.join("app.toml"), manifest).unwrap();
    let methods = json!({
        "add": { "kind": "command", "about": "Adds a client.", "params": {
            "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"],
        } },
        "find": { "kind": "call", "about": "The clients in a city." },
    });
    std::fs::write(folder.join("methods.json"), methods.to_string()).unwrap();
    let people = "CREATE TABLE clients_people (id INTEGER PRIMARY KEY, name TEXT NOT NULL)";
    std::fs::write(folder.join("migrations/001.sql"), people).unwrap();
    std::fs::write(folder.join("worker.mjs"), "export const methods = {}\n").unwrap();
}

/// `apps.describe` answers what the engine runs, word for word as here: a
/// client of another build reads this shape (ADR 0082, decision 2).
#[tokio::test]
async fn describe_says_each_app_the_engine_runs_with_its_methods() {
    let host = host().await;
    let described = host.call(host.person(), "apps.describe", json!({})).await;
    let described = described.unwrap();
    assert_eq!(
        described,
        json!([
            { "id": "notes", "version": "0.2.0", "api": 1, "methods": [
                { "name": "list", "kind": "call", "right": "read", "does": "read",
                  "tool": "jot_down", "pass": false, "guest": false, "about": "Every note." },
                { "name": "add", "kind": "command", "right": "write", "does": "act",
                  "tool": null, "pass": false, "guest": false, "about": "Adds a note." },
            ] },
            { "id": "clock", "version": "0.1.0", "api": 1, "methods": [] },
        ])
    );
    // An Agent reads it too, under its pass.
    let work = host.project("Work").await;
    let agent = Caller::agent(AgentId::new(), work.id);
    let read = host.call(agent, "apps.describe", json!({})).await;
    assert_eq!(read.unwrap(), described);
}

/// One App is answered alone, and one that is not there is refused with
/// those that are.
#[tokio::test]
async fn one_app_is_described_alone() {
    let host = host().await;
    let one = host.call(host.person(), "apps.app", json!({ "id": "clock" }));
    let clock = json!({ "id": "clock", "version": "0.1.0", "api": 1, "methods": [] });
    assert_eq!(one.await.unwrap(), clock);
    let none = host.call(host.person(), "apps.app", json!({ "id": "clok" }));
    let refusal = none.await.unwrap_err();
    assert_eq!(refusal.code, Code::NotFound);
    assert!(
        refusal.message.ends_with("It runs notes, clock."),
        "{refusal:?}"
    );
}

/// An App installed again says no less than what it published: refused by
/// a look and by an install in the same words, and the one before stays
/// (ADR 0147, decision 4).
#[tokio::test]
async fn an_event_that_was_published_only_gains_within_its_major() {
    let host = host().await;
    let work = host.project("Work").await;
    let folder = Path::new(&work.folder).join("clients");
    write_app(&folder, "0.1.0");
    let says = |event: Value| {
        let mut methods: Value =
            serde_json::from_slice(&std::fs::read(folder.join("methods.json")).unwrap()).unwrap();
        methods["moved"] = event;
        std::fs::write(folder.join("methods.json"), methods.to_string()).unwrap();
    };
    let event = |major: u32, published: bool, fields: Value| {
        json!({ "kind": "event", "about": "A client moved.", "major": major, "published": published,
            "payload": { "type": "object", "properties": fields } })
    };
    let (city, both) = (
        json!({ "city": { "type": "string" } }),
        json!({ "city": { "type": "string" }, "street": { "type": "string" } }),
    );
    let install = || host.call(host.person(), "apps.install", json!({ "folder": folder }));

    // While it is its App's own, it changes as its App likes.
    says(event(2, false, both.clone()));
    assert_eq!(install().await.unwrap()["tells"], json!([]));
    says(event(2, true, city.clone()));
    // Its Person reads what it tells Agents before it is installed, as the
    // install answers and in the list (ADR 0217).
    let looked = host.call(host.person(), "apps.look", json!({ "folder": folder }));
    let tells = json!(["A client moved."]);
    assert_eq!(looked.await.unwrap()["tells"], tells);
    assert_eq!(install().await.unwrap()["tells"], tells);
    assert_eq!(host.installed().await[0]["tells"], tells);
    // Published, it gains a field, and loses none.
    says(event(2, true, both.clone()));
    install().await.unwrap();
    let refused = |event: Value| {
        says(event);
        let look = host.call(host.person(), "apps.look", json!({ "folder": folder }));
        let install = install();
        async move {
            let (look, install) = (look.await.unwrap_err(), install.await.unwrap_err());
            assert_eq!((look.code, install.code), (Code::Conflict, Code::Conflict));
            assert_eq!(look.message, install.message);
            install.message
        }
    };
    let gone = refused(event(2, true, city.clone())).await;
    assert!(gone.contains("moved: payload.street is gone"), "{gone}");
    assert!(gone.contains("raise its \"major\" to 3"), "{gone}");
    // Not by publishing it no more, for whoever read it reads it still.
    let gone = refused(event(2, false, city.clone())).await;
    assert!(gone.contains("moved: payload.street is gone"), "{gone}");
    let fell = refused(event(1, true, both)).await;
    assert!(fell.contains("moved: its major was 2 and is 1"), "{fell}");
    // Another major says what it likes.
    says(event(3, true, city.clone()));
    install().await.unwrap();
    // And a version from before says what it said: its Person goes back
    // from one that is broken, and keeps its settings.
    write_app(&folder, "0.0.9");
    says(event(2, true, city));
    assert_eq!(install().await.unwrap()["version"], "0.0.9");
}

#[tokio::test]
async fn an_app_is_installed_from_a_folder_listed_installed_again_and_removed() {
    let host = host().await;
    let work = host.project("Work").await;
    let folder = Path::new(&work.folder).join("clients");
    write_app(&folder, "0.1.0");
    assert_eq!(host.installed().await, json!([]));

    let install = json!({ "folder": folder });
    let installed = host.call(host.person(), "apps.install", install.clone());
    let installed = installed.await.unwrap();
    assert_eq!(installed["id"], "clients");
    assert_eq!(installed["version"], "0.1.0");
    // This engine serves none: it is installed, and no more.
    assert_eq!(
        (&installed["runs"], &installed["off"]),
        (&json!(false), &json!([]))
    );
    let mut listed = installed.clone();
    listed.as_object_mut().unwrap().remove("off");
    assert_eq!(host.installed().await, json!([listed]));
    // What runs is the copy: the folder it came from may change or go.
    let copy = || {
        let place = host.installed.join("clients");
        let kept = std::fs::read(place.join("installed.json")).unwrap();
        let kept: Value = serde_json::from_slice(&kept).unwrap();
        place.join(kept["copy"].as_str().unwrap())
    };
    assert!(copy().join("migrations/001.sql").is_file());
    assert!(copy().join("worker.mjs").is_file());
    // The machine's log says it, after the kernel's own fact of the
    // Project the test made.
    let machine = host.kernel.machine().unwrap();
    let log = host.kernel.follow(host.person(), machine).await.unwrap();
    let said = log.events_after(0, Default::default(), 10).await.unwrap();
    let said: Vec<_> = (said.into_iter().filter(|e| e.module == "apps")).collect();
    let kinds: Vec<_> = said.iter().map(|e| &*e.kind).collect();
    assert_eq!(kinds, ["installed"]);
    assert_eq!(said[0].subject.as_deref(), Some("clients"));

    // Installed again after a change, the copy is the new one, whole.
    write_app(&folder, "0.2.0");
    std::fs::remove_file(folder.join("migrations/001.sql")).unwrap();
    std::fs::remove_dir(folder.join("migrations")).unwrap();
    let again = host
        .call(host.person(), "apps.install", install.clone())
        .await;
    assert_eq!(again.unwrap()["version"], "0.2.0");
    assert!(!copy().join("migrations").exists());
    assert_eq!(host.installed().await[0]["version"], "0.2.0");
    // The copy it had before went with it: one folder is left, the one
    // the record names.
    let copies = || {
        let place = std::fs::read_dir(host.installed.join("clients")).unwrap();
        let folders = place.flatten().filter(|entry| entry.path().is_dir());
        folders.map(|entry| entry.path()).collect::<Vec<_>>()
    };
    assert_eq!(copies(), [copy()]);

    // Installed twice at one moment, each is done before the other
    // begins: one copy is left, the one the record names.
    let both = tokio::join!(
        host.call(host.person(), "apps.install", install.clone()),
        host.call(host.person(), "apps.install", install.clone()),
    );
    assert!(both.0.is_ok() && both.1.is_ok(), "{both:?}");
    assert_eq!(copies(), [copy()]);

    // Removed, it is listed no more; removing it twice is refused.
    let remove = json!({ "id": "clients" });
    let removed = host.call(host.person(), "apps.remove", remove.clone());
    removed.await.unwrap();
    assert_eq!(host.installed().await, json!([]));
    let twice = host.call(host.person(), "apps.remove", remove).await;
    assert_eq!(twice.unwrap_err().code, Code::NotFound);
}

#[tokio::test]
async fn an_app_asks_its_person_for_its_settings_as_it_is_installed() {
    let host = host().await;
    let work = host.project("Work").await;
    let folder = Path::new(&work.folder).join("clients");
    write_app(&folder, "0.1.0");
    let asks = "\n[settings.server]\nabout = \"Your server's address.\"\n\n\
                [settings.key]\nabout = \"Its key.\"\nsecret = true\n";
    let manifest = std::fs::read_to_string(folder.join("app.toml")).unwrap();
    std::fs::write(folder.join("app.toml"), manifest + asks).unwrap();
    let install = |settings: Value| {
        let install = json!({ "folder": folder, "settings": settings });
        host.call(host.person(), "apps.install", install)
    };

    // Without them it is not installed, and says what each is.
    let refused = install(json!({ "server": "https://hub.example.com" })).await;
    let refused = refused.unwrap_err();
    assert_eq!(
        refused.message,
        "Clients asks its Person for key (Its key): give each in `settings`, by its name (`--set name=value`)."
    );
    assert_eq!(host.installed().await, json!([]));
    // One it does not ask for is refused too.
    let refused = install(json!({ "port": "80" })).await.unwrap_err();
    assert_eq!(
        refused.message,
        "Clients has no setting named port: it asks for key, server."
    );

    // Given, it is installed; a secret's value is said to no one.
    let given = json!({ "server": "https://hub.example.com", "key": "s3cret" });
    let installed = install(given).await.unwrap();
    let said = json!([
        { "name": "key", "about": "Its key.", "secret": true, "given": true },
        { "name": "server", "about": "Your server's address.", "secret": false,
          "given": true, "value": "https://hub.example.com" },
    ]);
    assert_eq!(installed["settings"], said);
    assert_eq!(host.installed().await[0]["settings"], said);
    assert!(!host.installed().await.to_string().contains("s3cret"));
    let kept = || {
        let kept = std::fs::read(host.installed.join("clients/settings.json")).unwrap();
        serde_json::from_slice::<Value>(&kept).unwrap()
    };
    assert_eq!(kept()["key"]["value"], "s3cret");
    // The file is its user's alone to read, and is in no copy of the App.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = host.installed.join("clients/settings.json");
        let mode = std::fs::metadata(file).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }

    // Installed again with none given, it keeps what it had.
    write_app(&folder, "0.2.0");
    let manifest = std::fs::read_to_string(folder.join("app.toml")).unwrap();
    std::fs::write(folder.join("app.toml"), manifest + asks).unwrap();
    let again = install(json!({})).await.unwrap();
    assert_eq!(again["version"], "0.2.0");
    assert_eq!(kept()["key"]["value"], "s3cret");
    // A value given with nothing in it is refused, and changes nothing.
    let blank = install(json!({ "server": " " })).await.unwrap_err();
    assert_eq!(blank.message, "server is given no value.");

    // The Person gives one another value; an Agent's pass does not.
    let set = json!({ "id": "clients", "name": "server", "value": "https://other.example.com" });
    let changed = host.call(host.person(), "apps.set", set.clone()).await;
    assert_eq!(
        changed.unwrap()["settings"][1]["value"],
        "https://other.example.com"
    );
    assert_eq!(kept()["key"]["value"], "s3cret");
    let agent = || Caller::agent(AgentId::new(), work.id);
    let refused = host.call(agent(), "apps.set", set).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    // Nor does it by installing the App again: what the Person gave is
    // theirs to change.
    let over =
        json!({ "folder": "clients", "settings": { "server": "https://agent.example.com" } });
    let refused = host.call(agent(), "apps.install", over).await.unwrap_err();
    assert!(
        refused
            .message
            .starts_with("server was given by the Person"),
        "{refused:?}"
    );
    assert_eq!(kept()["server"]["value"], "https://other.example.com");
    let unknown = json!({ "id": "clients", "name": "port", "value": "80" });
    let refused = host.call(host.person(), "apps.set", unknown).await;
    assert!(
        refused
            .unwrap_err()
            .message
            .contains("no setting named port")
    );

    // An App that asks for its key again as no secret does not get the
    // one given as a secret said: it is asked for anew.
    let plain = asks.replace("secret = true\n", "");
    write_app(&folder, "0.3.0");
    let manifest = std::fs::read_to_string(folder.join("app.toml")).unwrap();
    std::fs::write(folder.join("app.toml"), manifest + &plain).unwrap();
    let refused = install(json!({})).await.unwrap_err();
    assert!(
        refused
            .message
            .starts_with("Clients asks its Person for key"),
        "{refused:?}"
    );
    assert!(!host.installed().await.to_string().contains("s3cret"));
}

#[tokio::test]
async fn an_app_that_is_a_site_alone_installs_with_no_code_and_says_its_address() {
    let host = host().await;
    let work = host.project("Work").await;
    let folder = Path::new(&work.folder).join("hub");
    std::fs::create_dir_all(&folder).unwrap();
    let manifest = "id = \"hub\"\nname = \"Hub\"\nabout = \"Rooms.\"\nversion = \"0.1.0\"\napi = 1\n\n\
                    [settings.server]\nabout = \"Your hub's address.\"\n\n\
                    [web]\naddress = { setting = \"server\" }\n";
    std::fs::write(folder.join("app.toml"), manifest).unwrap();
    let install = |server: &str| {
        let install = json!({ "folder": folder, "settings": { "server": server } });
        host.call(host.person(), "apps.install", install)
    };

    // What was given before the setting was a site's address is not
    // taken for one: it is asked for again.
    let written = "address = \"https://first.example.com\"";
    let plain = manifest.replace("address = { setting = \"server\" }", written);
    std::fs::write(folder.join("app.toml"), plain).unwrap();
    install("hub.example.com").await.unwrap();
    std::fs::write(folder.join("app.toml"), manifest).unwrap();
    let again = json!({ "folder": folder });
    let refused = host.call(host.person(), "apps.install", again).await;
    let refused = refused.unwrap_err();
    assert!(
        refused
            .message
            .starts_with("Hub asks its Person for server"),
        "{refused:?}"
    );

    // The setting that is its site's address is held to one.
    let refused = install("hub.example.com").await.unwrap_err();
    assert_eq!(
        refused.message,
        "server is \"hub.example.com\", and a site's address is as https://hub.example.com."
    );
    let installed = install("https://hub.example.com").await.unwrap();
    assert_eq!(installed["web"], "https://hub.example.com");
    assert_eq!(host.installed().await[0]["web"], "https://hub.example.com");
    // It has no method, so no tool, and no table.
    let described = host.call(host.person(), "apps.describe", json!({}));
    let described = described.await.unwrap();
    let hub = described
        .as_array()
        .unwrap()
        .iter()
        .find(|app| app["id"] == "hub");
    assert!(hub.is_none_or(|hub| hub["methods"] == json!([])), "{hub:?}");

    // Another address, by the Person, is held the same way.
    let set = |value: &str| {
        let set = json!({ "id": "hub", "name": "server", "value": value });
        host.call(host.person(), "apps.set", set)
    };
    assert!(set("ftp://hub").await.is_err());
    assert!(set("http://:8080").await.is_err());
    assert!(set("https://name:key@hub.example.com").await.is_err());
    assert!(set("HTTPS://Hub.Example.com").await.is_ok());
    assert_eq!(
        set("http://10.0.0.5:8080").await.unwrap()["web"],
        "http://10.0.0.5:8080"
    );

    // An App with a worker has no site, and says none.
    let clients = Path::new(&work.folder).join("clients");
    write_app(&clients, "0.1.0");
    let installed = host.call(host.person(), "apps.install", json!({ "folder": clients }));
    assert_eq!(installed.await.unwrap().get("web"), None);
}

/// Runs `git args` in `folder`, as its author would.
fn git(folder: &Path, args: &[&str]) -> String {
    let ran = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Author",
            "-c",
            "user.email=author@example.com",
        ])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}: {ran:?}");
    String::from_utf8(ran.stdout).unwrap().trim().to_owned()
}

/// Commits everything in the repository `folder`, and answers the commit.
fn commit(folder: &Path) -> String {
    git(folder, &["add", "--all"]);
    git(folder, &["commit", "--quiet", "--message", "an App"]);
    git(folder, &["rev-parse", "HEAD"])
}

#[tokio::test]
async fn an_app_is_installed_from_a_git_repository_at_a_commit_and_updated_by_hand() {
    let host = host().await;
    let repository = tempfile::tempdir().unwrap();
    let (repository, inside) = (repository.path(), "apps/clients");
    write_app(&repository.join(inside), "0.1.0");
    git(repository, &["init", "--quiet"]);
    let first = commit(repository);

    // The App is a folder of the repository, at the commit HEAD names.
    let install = json!({ "git": repository, "folder": inside });
    let installed = host.call(host.person(), "apps.install", install.clone());
    let installed = installed.await.unwrap();
    assert_eq!(installed["version"], "0.1.0");
    assert_eq!(installed["from"], inside);
    let git_said = json!({ "address": repository, "commit": first });
    assert_eq!(installed["git"], git_said);
    assert_eq!(host.installed().await[0]["git"], git_said);
    // What was fetched is gone: the copy is all that is kept.
    let left = std::fs::read_dir(host.installed.join(".fetched")).unwrap();
    assert_eq!(left.count(), 0);

    // Nothing updates by itself, and the same install with nothing new
    // installs nothing: the record is the one it was.
    let record = || std::fs::read(host.installed.join("clients/installed.json")).unwrap();
    let kept = record();
    let same = host.call(host.person(), "apps.install", install.clone());
    assert_eq!(same.await.unwrap()["git"]["commit"], first);
    assert_eq!(record(), kept);

    // With a newer commit there, the same install is the update.
    write_app(&repository.join(inside), "0.2.0");
    let second = commit(repository);
    assert_eq!(host.installed().await[0]["version"], "0.1.0");
    let updated = host.call(host.person(), "apps.install", install);
    let updated = updated.await.unwrap();
    assert_eq!(updated["version"], "0.2.0");
    assert_eq!(updated["git"]["commit"], second);
    assert_eq!(updated["from"], inside);

    // A commit asked for by name is the one installed.
    let install = json!({ "git": repository, "folder": inside, "rev": first });
    let pinned = host.call(host.person(), "apps.install", install).await;
    let pinned = pinned.unwrap();
    assert_eq!(pinned["version"], "0.1.0");
    assert_eq!(pinned["git"]["rev"], first);

    // Refused in words: a folder that is not in the repository, one that
    // leaves it, a name git would read as an option, no repository, and
    // nothing named at all.
    let refused = |install: Value| async {
        let refused = host.call(host.person(), "apps.install", install).await;
        refused.unwrap_err()
    };
    let none = refused(json!({ "git": repository, "folder": "apps/none" })).await;
    assert_eq!(none.code, Code::NotFound, "{none:?}");
    let outside = refused(json!({ "git": repository, "folder": ".." })).await;
    assert_eq!(outside.message, ".. is outside the repository.");
    let option = refused(json!({ "git": "--upload-pack=true" })).await;
    assert!(
        option.message.contains("does not start with a dash"),
        "{option:?}"
    );
    // An address with a token in it would be kept where Agents read it.
    let token = refused(json!({ "git": "https://name:token@example.com/app" })).await;
    assert!(
        token.message.contains("carries a name or a token"),
        "{token:?}"
    );
    // An Agent's repository is out on the network: one on this disk is a
    // folder outside its Project.
    let work = host.project("Work").await;
    let agent = Caller::agent(AgentId::new(), work.id);
    let local = json!({ "git": repository, "folder": inside });
    let walled = host.call(agent, "apps.install", local).await.unwrap_err();
    assert!(
        walled
            .message
            .starts_with("An Agent installs from a repository"),
        "{walled:?}"
    );
    let nowhere = refused(json!({ "git": repository.join("none") })).await;
    assert!(
        nowhere.message.starts_with("git did not fetch "),
        "{nowhere:?}"
    );
    assert_eq!(refused(json!({})).await.code, Code::Invalid);
    // Each left the App as it was, and nothing fetched behind.
    assert_eq!(host.installed().await[0]["git"]["rev"], first);
    let left = std::fs::read_dir(host.installed.join(".fetched")).unwrap();
    assert_eq!(left.count(), 0);
}

#[tokio::test]
async fn an_agent_installs_from_its_own_projects_folder_and_from_nowhere_else() {
    let host = host().await;
    let (work, other) = (host.project("Work").await, host.project("Other").await);
    write_app(&Path::new(&work.folder).join("clients"), "0.1.0");
    write_app(&Path::new(&other.folder).join("clients"), "0.1.0");
    let agent = || Caller::agent(AgentId::new(), work.id);

    // From its Project's folder, named from there or whole, with no click.
    let installed = host.call(agent(), "apps.install", json!({ "folder": "clients" }));
    let installed = installed.await.unwrap();
    assert_eq!(installed["project"], json!(work.id));
    let whole = json!({ "folder": Path::new(&work.folder).join("clients") });
    host.call(agent(), "apps.install", whole).await.unwrap();

    // Another Project's folder is outside its wall.
    let outside = json!({ "folder": Path::new(&other.folder).join("clients") });
    let refused = host.call(agent(), "apps.install", outside).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    let climbed = host.call(
        agent(),
        "apps.install",
        json!({ "folder": "../Other/clients" }),
    );
    assert_eq!(climbed.await.unwrap_err().code, Code::Forbidden);

    // It lists what is installed, and takes its own back.
    let listed = host.call(agent(), "apps.installed", json!({})).await;
    assert_eq!(listed.unwrap()[0]["id"], "clients");
    let removed = host.call(agent(), "apps.remove", json!({ "id": "clients" }));
    removed.await.unwrap();
}

#[tokio::test]
async fn an_app_that_takes_what_the_engine_runs_or_reads_amiss_is_refused_in_words() {
    let host = host().await;
    let work = host.project("Work").await;
    let folder = Path::new(&work.folder).join("clients");
    let install = || host.call(host.person(), "apps.install", json!({ "folder": folder }));
    let manifest = |id: &str| {
        format!(
            "id = \"{id}\"\nname = \"N\"\nabout = \"A\"\nversion = \"1\"\napi = 1\nentry = \"worker.mjs\"\n"
        )
    };

    // The Person names the folder whole.
    let relative = host.call(
        host.person(),
        "apps.install",
        json!({ "folder": "clients" }),
    );
    assert_eq!(relative.await.unwrap_err().code, Code::Invalid);
    let missing = install().await.unwrap_err();
    assert_eq!(missing.code, Code::NotFound);

    // An id the engine runs, or the kernel keeps, is taken.
    write_app(&folder, "0.1.0");
    for (id, code) in [
        ("notes", Code::Conflict),
        ("projects", Code::Invalid),
        ("kernel", Code::Invalid),
    ] {
        std::fs::write(folder.join("app.toml"), manifest(id)).unwrap();
        let taken = install().await.unwrap_err();
        assert_eq!(taken.code, code, "{id}");
        assert!(taken.message.contains(id), "{}", taken.message);
    }
    // So is a tool's name: `jot_down` is the notes App's.
    std::fs::remove_dir_all(folder.join("migrations")).unwrap();
    std::fs::write(folder.join("app.toml"), manifest("jot")).unwrap();
    let down = json!({ "down": { "kind": "call", "about": "Clashes." } });
    std::fs::write(folder.join("methods.json"), down.to_string()).unwrap();
    let clash = install().await.unwrap_err();
    assert_eq!(clash.code, Code::Conflict);
    assert!(clash.message.contains("jot_down"), "{}", clash.message);
    // Left out of the tools, it clashes with none.
    let quiet = json!({ "down": { "kind": "call", "about": "Clashes.", "tool": false } });
    std::fs::write(folder.join("methods.json"), quiet.to_string()).unwrap();
    install().await.unwrap();

    // What is wrong in the folder is said by its file. Nothing refused
    // changes what is installed.
    std::fs::write(
        folder.join("methods.json"),
        r#"{ "down": { "kind": "call" } }"#,
    )
    .unwrap();
    let wrong = install().await.unwrap_err();
    assert_eq!(wrong.code, Code::Invalid);
    assert_eq!(host.installed().await[0]["id"], "jot");
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_in_an_apps_folder_is_refused_and_leaves_what_was_installed() {
    let host = host().await;
    let work = host.project("Work").await;
    let folder = Path::new(&work.folder).join("clients");
    write_app(&folder, "0.1.0");
    let install = || host.call(host.person(), "apps.install", json!({ "folder": folder }));
    install().await.unwrap();

    write_app(&folder, "0.2.0");
    std::os::unix::fs::symlink("/etc/hostname", folder.join("secret")).unwrap();
    let linked = install().await.unwrap_err();
    assert_eq!(linked.code, Code::Invalid);
    assert!(linked.message.contains("is a link"), "{}", linked.message);
    assert_eq!(host.installed().await[0]["version"], "0.1.0");
    let left: Vec<_> = std::fs::read_dir(&host.installed)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(left, ["clients"], "no copy cut short is left");
}

#[tokio::test]
async fn an_app_is_looked_at_before_it_is_installed_and_nothing_is_kept() {
    let host = host().await;
    let look = |look: Value| host.call(host.person(), "apps.look", look);

    // A site alone, in a repository: what it is, what it asks for, and
    // the commit that was read.
    let repository = tempfile::tempdir().unwrap();
    let (repository, inside) = (repository.path(), "apps/hub");
    std::fs::create_dir_all(repository.join(inside)).unwrap();
    let manifest = "id = \"hub\"\nname = \"Hub\"\nabout = \"Rooms.\"\nversion = \"0.1.0\"\napi = 1\n\n\
                    [settings.server]\nabout = \"Your hub's address.\"\n\n\
                    [web]\naddress = { setting = \"server\" }\n";
    std::fs::write(repository.join(inside).join("app.toml"), manifest).unwrap();
    git(repository, &["init", "--quiet"]);
    let first = commit(repository);
    let from = json!({ "git": repository, "folder": inside });
    let looked = look(from.clone()).await.unwrap();
    let asks = json!([
        { "name": "server", "about": "Your hub's address.", "secret": false, "given": false }
    ]);
    assert_eq!(
        looked,
        json!({
            "id": "hub", "name": "Hub", "about": "Rooms.", "version": "0.1.0", "api": 1,
            "from": inside, "git": { "address": repository, "commit": first },
            "settings": asks, "tells": [], "site": true, "code": false, "data": false,
        })
    );
    // Nothing was installed, and what was fetched is gone.
    assert_eq!(host.installed().await, json!([]));
    let left = std::fs::read_dir(host.installed.join(".fetched")).unwrap();
    assert_eq!(left.count(), 0);

    // Installed, it says the version there is, and what its Person gave.
    let mut install = from.clone();
    install["settings"] = json!({ "server": "https://hub.example.com" });
    host.call(host.person(), "apps.install", install)
        .await
        .unwrap();
    let again = look(from.clone()).await.unwrap();
    assert_eq!(again["installed"], "0.1.0");
    assert_eq!(again["settings"][0]["value"], "https://hub.example.com");
    assert_eq!(again["web"], "https://hub.example.com");
    assert_eq!(again["settings"][0]["given"], true);

    // An install of what was looked at names its commit: one of a
    // repository that moved on since is refused, and nothing changes.
    let app_toml = repository.join(inside).join("app.toml");
    std::fs::write(&app_toml, manifest.replace("0.1.0", "0.2.0")).unwrap();
    commit(repository);
    let stale = json!({ "git": repository, "folder": inside, "at": first });
    let refused = host.call(host.person(), "apps.install", stale).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    assert_eq!(host.installed().await[0]["version"], "0.1.0");
    let now = look(json!({ "git": repository, "folder": inside }))
        .await
        .unwrap();
    assert_eq!(
        (&now["version"], &now["installed"]),
        (&json!("0.2.0"), &json!("0.1.0"))
    );
    let fresh = json!({ "git": repository, "folder": inside, "at": now["git"]["commit"] });
    let updated = host
        .call(host.person(), "apps.install", fresh)
        .await
        .unwrap();
    assert_eq!(updated["version"], "0.2.0");

    // An App with code, in a folder: it runs code and keeps data.
    let work = host.project("Work").await;
    let folder = Path::new(&work.folder).join("clients");
    write_app(&folder, "0.1.0");
    let looked = look(json!({ "folder": folder })).await.unwrap();
    assert_eq!(looked["code"], true);
    assert_eq!(looked["site"], false);
    assert_eq!(looked["from"], json!(folder));
    assert_eq!(looked.get("git"), None);

    // What an install would refuse, a look refuses in the same words,
    // of the repository and not of where it was fetched to.
    std::fs::write(repository.join(inside).join("app.toml"), "id = 1\n").unwrap();
    commit(repository);
    let refused = look(json!({ "git": repository, "folder": inside })).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert!(!refused.message.contains(".fetched"), "{}", refused.message);
    // An Agent does not look: it installs, and reads the refusal.
    let agent = Caller::agent(AgentId::new(), work.id);
    let walled = host.call(agent, "apps.look", json!({ "folder": "clients" }));
    assert_eq!(walled.await.unwrap_err().code, Code::Forbidden);
}
