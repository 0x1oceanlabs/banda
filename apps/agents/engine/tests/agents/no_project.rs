//! What a new Task in No Project can ask its Harness to run (#2289).

use super::*;

/// The fake agent with `mine` in its Person's `home`, its frames recorded
/// beside.
fn at_home(home: &Path) -> Harness {
    writes(home, "mine");
    Harness {
        record: Some(home.join("frames")),
        ..fake_with(&[("FAKE_AGENT_HOME", &home.display().to_string())])
    }
}

/// Has a session in `folder`, or with its home there, take `command`.
fn writes(folder: &Path, command: &str) {
    let commands = folder.join(".fake/commands");
    std::fs::create_dir_all(&commands).unwrap();
    std::fs::write(commands.join(command), "").unwrap();
}

async fn world_of(root: &Path, state: &Path, entry: Harness) -> World {
    let agents = Agents::new(Harnesses::new(vec![entry]));
    World::new_with(root, agents.offers_kept_in(state.join("offers.json"))).await
}

/// How many processes of it were started.
fn started(home: &Path) -> usize {
    std::fs::read_dir(home.join("frames")).map_or(0, Iterator::count)
}

fn names(offer: &Value) -> Vec<&str> {
    let of = |list: &'static str| offer[list].as_array().unwrap().iter();
    (of("slash_commands").chain(of("skills")))
        .map(|one| one["name"].as_str().unwrap())
        .collect()
}

impl World {
    async fn commands(&self) -> Value {
        let params = json!({ "harness": "fake" });
        (self.call(self.person(), "agents.commands", params).await).unwrap()
    }

    /// Reads them until it names `command`, as a window told of news does.
    async fn commands_with(&self, command: &str) -> Value {
        for _ in 0..6000 {
            let commands = self.commands().await;
            if names(&commands).contains(&command) {
                return commands;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("it never said {command}: {}", self.commands().await);
    }
}

#[tokio::test]
async fn a_task_in_no_project_is_offered_its_persons_commands_alone() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let home = tempfile::tempdir().unwrap();
    let world = world_of(root.path(), state.path(), at_home(home.path())).await;
    world.sign_in(world.person(), "fake-browser").await.unwrap();
    writes(&world.folder().await, "theirs");
    world.finish(None, "hello").await;
    let defaults = world.defaults().await;
    assert!(names(&defaults["offer"]).contains(&"theirs"), "{defaults}");

    let log = world.kernel.follow(world.person(), world.project).await;
    let log = log.unwrap();
    let first = world.commands().await;
    assert_eq!(names(&first), ["clear"], "answered before it is asked");
    let commands = world.commands_with("mine").await;
    let all = ["review", "compact", "mine", "clear", "explain"];
    assert_eq!(names(&commands), all, "no Project's");
    // Written once it is kept, so a window reads it again and finds it.
    let filter = EventFilter {
        module: Some("agents".to_owned()),
        subject: None,
        kinds: Some(vec!["harness.offered".to_owned()]),
    };
    let after = first["at"].as_i64().unwrap();
    let told = async {
        while (log.events_after(after, filter.clone(), 100).await.unwrap()).is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let told = tokio::time::timeout(Duration::from_secs(60), told).await;
    told.expect("its window reads it again");

    // Opened again, it is as kept: no other process is asked.
    let ran = started(home.path());
    assert_eq!(names(&world.commands().await), all);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(started(home.path()), ran);
    let asked_in = std::fs::read_dir(state.path().join("no-project/fake"));
    assert_eq!(asked_in.unwrap().count(), 0, "nothing was written there");
    assert_eq!(world.threads().await.threads.len(), 1, "no Task was made");
}

#[tokio::test]
async fn another_accounts_commands_are_forgotten_as_it_changes() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let home = tempfile::tempdir().unwrap();
    let world = world_of(root.path(), state.path(), at_home(home.path())).await;
    world.commands_with("mine").await;
    std::fs::remove_file(home.path().join(".fake/commands/mine")).unwrap();
    writes(home.path(), "another");
    world.sign_in(world.person(), "fake-browser").await.unwrap();
    let commands = world.commands_with("another").await;
    assert!(!names(&commands).contains(&"mine"), "{commands}");
}

#[tokio::test]
async fn an_entry_of_another_person_is_neither_asked_nor_shown() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let home = tempfile::tempdir().unwrap();
    let entry = Harness {
        person: Some(PersonId::new()),
        ..at_home(home.path())
    };
    let world = world_of(root.path(), state.path(), entry).await;
    assert_eq!(names(&world.commands().await), ["clear"]);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(names(&world.commands().await), ["clear"]);
    assert_eq!(started(home.path()), 0);
}
