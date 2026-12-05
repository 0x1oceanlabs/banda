//! The screen module through the kernel, as `banda call` and an Agent's
//! tool use it (ADR 0155), on the tests' compositor (`tests/compositor`):
//! one picture with what it is of, the file it is written to as well, the
//! Agent held to its Project's folder, and the one switch that turns the
//! tool off for Agents and not for their Person.
#![cfg(target_os = "linux")]

use banda_kernel::{
    AgentId, Caller, Code, CommandId, Kernel, Participant, PersonId, ProjectId, Tool,
};
use banda_screen::Screen;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn wayland() -> Vec<(String, String)> {
    vec![("WAYLAND_DISPLAY".to_owned(), "wayland-1".to_owned())]
}

fn compositor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compositor/grim")
}

async fn open(root: &Path, owner: PersonId) -> Arc<Kernel> {
    Kernel::builder(root.join("projects"), root.join("data"), owner)
        .machine(root.join("state/machine"))
        .module(
            Screen::new()
                .config_in(root.join("config"))
                .session(wayland)
                .taken_by(compositor()),
        )
        .open()
        .await
        .unwrap()
}

/// A Project in a folder of its own, and an Agent walled in it.
async fn project(kernel: &Kernel, owner: PersonId, folder: &Path) -> (ProjectId, Caller) {
    std::fs::create_dir_all(folder).unwrap();
    let add = json!({ "folder": folder });
    let added = kernel.call(
        Participant::Person(owner),
        "projects.add",
        None,
        Some(CommandId::new()),
        add,
    );
    let id: ProjectId = serde_json::from_value(added.await.unwrap()["id"].clone()).unwrap();
    (id, Caller::agent(AgentId::new(), id))
}

#[tokio::test]
async fn a_shot_answers_one_picture_and_what_it_is_of() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner).await;
    let person = Participant::Person(owner);
    let shot = (kernel.call(person, "screen.shot", None, None, json!({})))
        .await
        .unwrap();
    assert_eq!(shot["part"], "the whole screen");
    assert_eq!(shot["screen_width"], 64);
    assert_eq!(shot["screen_height"], 40);
    assert_eq!((&shot["width"], &shot["height"]), (&json!(64), &json!(40)));
    assert!(shot["taken"].as_str().unwrap().ends_with(" UTC"));
    assert_eq!(shot.get("file"), None);
    let pictures = shot["pictures"].as_array().unwrap();
    assert_eq!(pictures.len(), 1, "one picture, as MCP's image content");
    assert_eq!(pictures[0]["mime"], "image/png");
    assert!(pictures[0]["data"].as_str().unwrap().starts_with("iVBOR"));

    let one = json!({ "output": "DP-1" });
    let one = (kernel.call(person, "screen.shot", None, None, one)).await;
    assert_eq!(one.unwrap()["part"], "the output DP-1");
    let none = json!({ "output": "DP-9" });
    let none = (kernel.call(person, "screen.shot", None, None, none)).await;
    assert_eq!(none.unwrap_err().code, Code::Invalid);
    let both = json!({ "output": "DP-1", "window": "foot" });
    let both = (kernel.call(person, "screen.shot", None, None, both)).await;
    assert_eq!(both.unwrap_err().code, Code::Invalid);
}

#[tokio::test]
async fn its_agent_tools_are_screen_shot_and_screen_windows() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner).await;
    let person = Participant::Person(owner);
    let tools = kernel.call(person, "projects.tools", None, None, Value::Null);
    let tools: Vec<Tool> = serde_json::from_value(tools.await.unwrap()).unwrap();
    for (name, method) in [
        ("screen_shot", "screen.shot"),
        ("screen_windows", "screen.windows"),
    ] {
        let tool = tools.iter().find(|tool| tool.name == name);
        assert_eq!(tool.expect("the tool").method, method);
    }
}

#[tokio::test]
async fn with_a_file_the_picture_is_written_there_too_and_an_agent_s_stays_in_its_project() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner).await;
    let folder = root.path().join("work");
    let (_, agent) = project(&kernel, owner, &folder).await;

    // An Agent's relative path starts at its Project's folder.
    let ask = json!({ "file": "seen.png" });
    let shot = (kernel.call(agent.clone(), "screen.shot", None, None, ask)).await;
    let written = dunce::canonicalize(&folder).unwrap().join("seen.png");
    assert_eq!(shot.unwrap()["file"], json!(written));
    assert!(std::fs::read(&written).unwrap().starts_with(b"\x89PNG"));

    let outside = root.path().join("outside.png");
    for (file, code) in [
        (json!(outside), Code::Forbidden),
        (json!("seen.txt"), Code::Invalid),
        (json!("no-folder/seen.png"), Code::Invalid),
    ] {
        let ask = json!({ "file": file });
        let refused = (kernel.call(agent.clone(), "screen.shot", None, None, ask)).await;
        assert_eq!(refused.unwrap_err().code, code, "{file}");
    }
    assert!(!outside.exists());

    // The Person names any whole path.
    let person = Participant::Person(owner);
    let ask = json!({ "file": outside });
    (kernel.call(person, "screen.shot", None, None, ask))
        .await
        .unwrap();
    assert!(outside.is_file());
}

#[tokio::test]
async fn the_one_switch_turns_the_tool_off_for_agents_and_not_for_their_person() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner).await;
    let (_, agent) = project(&kernel, owner, &root.path().join("work")).await;
    let shoot = |caller: Caller| kernel.call(caller, "screen.shot", None, None, json!({}));

    // Every Agent may, with no file.
    shoot(agent.clone()).await.unwrap();

    let config = root.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("screen.toml"), "[agents]\nenabled = false\n").unwrap();
    let refused = shoot(agent.clone()).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert!(refused.message.contains("Settings → Agents"));
    shoot(Participant::Person(owner).into()).await.unwrap();

    std::fs::write(config.join("screen.toml"), "[agents]\nenabled = true\n").unwrap();
    shoot(agent).await.unwrap();
}
