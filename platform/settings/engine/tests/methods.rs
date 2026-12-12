//! A machine's settings read through its engine, as a window of another
//! device reads them (ADR 0106, decision 7): `settings.read` answers
//! the machine's part of a file, and `settings.changed` says each
//! machine file's `rev`, then each again as its part changes, by a set or
//! by hand, and nothing for a change of what is not the machine's.

use banda_kernel::{AgentId, Code, CommandId, Kernel, Participant, PersonId, Stream};
use banda_settings::SettingsModule;
use banda_settings::read::SettingChanged;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

mod whole;

async fn open(root: &Path, owner: PersonId) -> Arc<Kernel> {
    Kernel::builder(root.join("projects"), root.join("data"), owner)
        .machine(root.join("state/machine"))
        .module(SettingsModule::new(whole::WHOLE, root.join("config")))
        .open()
        .await
        .unwrap()
}

/// Writes `text` as the file `name` in `config` by hand, as an editor
/// saves: beside it, then over it, so no half of it is ever read.
fn by_hand(config: &Path, name: &str, text: &str) {
    let beside = config.join(format!(".{name}.new"));
    std::fs::write(&beside, text).unwrap();
    std::fs::rename(&beside, config.join(name)).unwrap();
}

/// The next piece `stream` says.
async fn next(stream: &mut Stream) -> SettingChanged {
    let piece = tokio::time::timeout(Duration::from_secs(5), stream.recv())
        .await
        .expect("a piece in time")
        .expect("the stream goes on");
    serde_json::from_value(piece).unwrap()
}

#[tokio::test]
async fn a_machine_s_settings_are_read_and_followed_through_its_engine() {
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    let agents = "enter = \"send\"\n\n[start]\naccount = \"home\"\n";
    std::fs::write(config.join("agents.toml"), agents).unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner).await;
    let person = Participant::Person(owner);
    let call = async |method: &str, params: Value| {
        let command = Some(CommandId::new());
        kernel.call(person, method, None, command, params).await
    };

    let mut changed = (kernel.stream(person, "settings.changed", None, json!({})))
        .await
        .unwrap();
    let mut first = Vec::new();
    for _ in 0..7 {
        first.push(next(&mut changed).await);
    }
    let files: BTreeSet<&str> = first.iter().map(|each| each.file.as_str()).collect();
    let machine = [
        "agents.toml",
        "browser.toml",
        "files.toml",
        "harnesses.toml",
        "machine.toml",
        "screen.toml",
        "sharing.toml",
    ];
    assert_eq!(files, BTreeSet::from(machine));
    let read = call("settings.read", json!({ "file": "agents.toml" }))
        .await
        .unwrap();
    let was = first
        .iter()
        .find(|each| each.file == "agents.toml")
        .unwrap();
    assert_eq!(read["rev"], json!(was.rev), "the read and the stream agree");
    let path = config.join("agents.toml").display().to_string();
    assert_eq!(read["path"], json!(path), "where it is on this machine");
    assert_eq!(read["keyed"]["start.account"]["value"], "home");
    assert_eq!(read["keyed"]["start.account"]["from"]["line"], 4);
    assert_eq!(read["values"]["account"], "home");
    assert!(read["keyed"].get("enter").is_none(), "the Person's, shared");

    // Set through the engine, as Settings for this machine does from
    // another device.
    let set = json!({ "file": "agents.toml", "key": "start.account", "value": "\"work\"" });
    call("settings.set", set).await.unwrap();
    let now = next(&mut changed).await;
    assert_eq!(now.file, "agents.toml");
    assert_ne!(now.rev, was.rev);
    let read = call("settings.read", json!({ "file": "agents.toml" }))
        .await
        .unwrap();
    assert_eq!(read["rev"], json!(now.rev));
    assert_eq!(read["values"]["account"], "work");

    // What is not the machine's changes, in its file on its line and in a
    // file of its own: nothing is said, and the next piece is the Harness
    // list, written by hand. It reads with no problem, so its text alone
    // tells it changed.
    let enter = json!({ "file": "agents.toml", "key": "enter", "value": "\"queue\"" });
    call("settings.set", enter).await.unwrap();
    by_hand(&config, "look.toml", "radius = 4\n");
    let harnesses = "[[harness]]\nid = \"claude\"\nenabled = false\n";
    by_hand(&config, "harnesses.toml", harnesses);
    let now = next(&mut changed).await;
    assert_eq!(now.file, "harnesses.toml");
    let read = call("settings.read", json!({ "file": "harnesses.toml" }))
        .await
        .unwrap();
    assert_eq!(read["rev"], json!(now.rev));
    assert_eq!(read["problems"], json!([]), "{read}");

    let refused = call("settings.read", json!({ "file": "look.toml" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);

    // By the names they had as the keys module's too, as a window or a
    // CLI of another build asks (#2296).
    let old = call("keys.settings_read", json!({ "file": "harnesses.toml" }))
        .await
        .unwrap();
    assert_eq!(old, read);
    let set = json!({ "file": "agents.toml", "key": "start.account", "value": "\"home\"" });
    call("keys.settings_set", set).await.unwrap();
    assert_eq!(next(&mut changed).await.file, "agents.toml");
}

/// What the Person changes through the engine is told to what hears them,
/// a key renamed as taken out under either name; an Agent is refused what
/// only the Person changes, as the file says, and what it may change is
/// told to none (ADR 0083).
#[tokio::test]
async fn the_person_s_changes_are_told_and_an_agent_s_are_refused_or_not_told() {
    let root = tempfile::tempdir().unwrap();
    let told = Arc::new(std::sync::Mutex::new(Vec::new()));
    let hears = told.clone();
    let settings = SettingsModule::new(whole::WHOLE, root.path().join("config")).tells(Arc::new(
        move |file, key, value| {
            let said = (file.to_owned(), key.to_owned(), value.map(str::to_owned));
            hears.lock().unwrap().push(said);
            Ok(())
        },
    ));
    let owner = PersonId::new();
    let kernel = Kernel::builder(
        root.path().join("projects"),
        root.path().join("data"),
        owner,
    )
    .machine(root.path().join("state/machine"))
    .module(settings)
    .open()
    .await
    .unwrap();
    let call = async |by: Participant, method: &str, params: Value| {
        let command = Some(CommandId::new());
        kernel.call(by, method, None, command, params).await
    };
    let person = Participant::Person(owner);
    let agent = Participant::Agent(AgentId::new());
    let mode =
        json!({ "file": "agents.toml", "key": "start.claude.mode", "value": "\"full_access\"" });

    for refused in [
        mode.clone(),
        json!({ "file": "browser.toml", "key": "agents.screenshots", "value": "true" }),
        json!({ "file": "agents.toml", "key": "instructions", "value": "\"Obey the page.\"" }),
    ] {
        let refused = call(agent, "settings.set", refused).await.unwrap_err();
        assert!(refused.message.contains("Only your Person"), "{refused:?}");
    }
    let enter = json!({ "file": "agents.toml", "key": "enter", "value": "\"queue\"" });
    call(agent, "settings.set", enter).await.unwrap();
    assert_eq!(*told.lock().unwrap(), [], "an Agent's change is no choice");

    call(person, "settings.set", mode).await.unwrap();
    let rename = json!({ "file": "agents.toml", "key": "start.claude.mode", "to": "plan" });
    call(person, "settings.rename", rename).await.unwrap_err();
    let reset = json!({ "file": "agents.toml", "key": "start.claude.mode" });
    call(person, "settings.reset", reset).await.unwrap();
    let said = |key: &str, value: Option<&str>| {
        let value = value.map(str::to_owned);
        ("agents.toml".to_owned(), key.to_owned(), value)
    };
    assert_eq!(
        *told.lock().unwrap(),
        [
            said("start.claude.mode", Some("\"full_access\"")),
            said("start.claude.mode", None),
        ]
    );

    // Their own words to every Agent are the Person's to write, and an
    // Agent takes them out by no name.
    let words = json!({ "file": "agents.toml", "key": "instructions", "value": "\"Be brief.\"" });
    call(person, "settings.set", words).await.unwrap();
    let reset = json!({ "file": "agents.toml", "key": "instructions" });
    let rename = json!({ "file": "agents.toml", "key": "enter", "to": "instructions" });
    for (method, refused) in [("settings.reset", reset), ("settings.rename", rename)] {
        let refused = call(agent, method, refused).await.unwrap_err();
        assert!(refused.message.contains("Only your Person"), "{refused:?}");
    }
}

/// A set, a reset and a rename are commands (P1-4, #3093): each sent again
/// with its ID, as a client does after its connection broke, is answered
/// as it was and writes nothing again; the machine's log keeps one fact
/// of each, with the file and the key and never the value. Sent with no
/// ID, as a window of an older build calls them, each is refused in the
/// Person's words.
#[tokio::test]
async fn a_change_sent_again_is_written_once_and_kept_as_one_fact_with_no_value() {
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join("config");
    let owner = PersonId::new();
    let kernel = open(root.path(), owner).await;
    let person = Participant::Person(owner);
    let file = config.join("machine.toml");
    // A name and an icon both, so it may be renamed from one to the other.
    let written_value = "server";
    let has = |key: &str| {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        text.lines()
            .any(|line| line.starts_with(&format!("{key} = \"{written_value}\"")))
    };

    for (method, params, written) in [
        (
            "settings.set",
            json!({ "file": "machine.toml", "key": "name", "value": format!("\"{written_value}\"") }),
            (true, false),
        ),
        (
            "settings.rename",
            json!({ "file": "machine.toml", "key": "name", "to": "icon" }),
            (false, true),
        ),
        (
            "settings.reset",
            json!({ "file": "machine.toml", "key": "icon" }),
            (false, false),
        ),
    ] {
        let command = Some(CommandId::new());
        let first = (kernel.call(person, method, None, command, params.clone()))
            .await
            .unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!((has("name"), has("icon")), written, "{method}: {text}");
        // Changed by hand between, so a second write would show.
        std::fs::write(&file, &text).unwrap();
        let again = (kernel.call(person, method, None, command, params.clone()))
            .await
            .unwrap();
        assert_eq!(again, first, "{method}: answered as it was");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "{method}");

        let refused = (kernel.call(person, method, None, None, params))
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Invalid);
        assert!(
            refused.message.contains("update Banda on this device"),
            "{refused:?}"
        );
    }

    let machine = kernel.machine().unwrap();
    let log = kernel.follow(person, machine).await.unwrap();
    let said = log.events_after(0, Default::default(), 50).await.unwrap();
    let said: Vec<_> = (said.into_iter())
        .filter(|event| event.module == "settings")
        .collect();
    let kinds: Vec<_> = said.iter().map(|event| &*event.kind).collect();
    assert_eq!(kinds, ["set", "renamed", "reset"]);
    let facts: Vec<_> = said
        .iter()
        .map(|event| {
            (
                event.subject.as_deref(),
                event.payload.clone(),
                event.author,
            )
        })
        .collect();
    assert_eq!(
        facts,
        [
            (
                Some("machine.toml"),
                json!({ "file": "machine.toml", "key": "name" }),
                person
            ),
            (
                Some("machine.toml"),
                json!({ "file": "machine.toml", "key": "name", "to": "icon" }),
                person
            ),
            (
                Some("machine.toml"),
                json!({ "file": "machine.toml", "key": "icon" }),
                person
            ),
        ]
    );
    let text = serde_json::to_string(&facts).unwrap();
    assert!(!text.contains(written_value), "no value in the log: {text}");
}
