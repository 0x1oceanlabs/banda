use super::*;
#[cfg(unix)]
use banda_environments::How;
#[cfg(unix)]
use banda_kernel::Whose;

/// The models `view`'s Task offers.
#[cfg(unix)]
fn models(view: &ThreadView) -> Vec<String> {
    let model = view.offer.options.iter().find(|o| o.id == "model").unwrap();
    model.choices.iter().map(|c| c.value.clone()).collect()
}

/// A World whose fake agent has an account in `home`, signed out.
async fn signed_out(root: &Path, home: &Path) -> World {
    let home = home.display().to_string();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_HOME", &home)]));
    World::new_with(root, agents).await
}

impl World {
    async fn account(&self) -> Value {
        self.account_of("fake").await.unwrap()
    }
}

#[tokio::test]
async fn a_person_signs_in_in_a_terminal_and_the_harness_starts_again() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let (sent, view) = failing(&world, "hello").await;
    assert_eq!(view.turns[0].failure, Some(Failure::SignIn));

    let account = world.account().await;
    let ways = account["ways"].as_array().unwrap();
    assert_eq!(ways.len(), 2, "{account}");
    let terminal = &ways[0]["terminal"];
    assert_eq!(ways[0]["name"], "Fake account");
    assert_eq!(terminal["program"], fake_agent().display().to_string());
    assert_eq!(terminal["args"], json!(["--sign-in"]), "its own program");
    let home_path = home.path().display().to_string();
    assert_eq!(
        terminal["env"]["FAKE_AGENT_HOME"], home_path,
        "and its account"
    );
    assert!(
        ways[1].get("terminal").is_none(),
        "the other it does by itself"
    );

    // What a terminal does: the Person pastes the code the browser shows.
    let mut signing_in = std::process::Command::new(fake_agent())
        .arg("--sign-in")
        .env("FAKE_AGENT_HOME", &home_path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    use std::io::Write as _;
    signing_in
        .stdin
        .take()
        .unwrap()
        .write_all(b"fake-code\n")
        .unwrap();
    assert!(
        signing_in.wait().unwrap().success(),
        "a right code signs in"
    );
    let (ended, again) = world.retried(&sent).await;
    assert_eq!(
        ended,
        TurnState::Failed,
        "the Harness read its account when it started"
    );
    world.sign_in(world.person(), "fake-sign-in").await.unwrap();
    let (ended, _) = world.retried(&again).await;
    assert_eq!(ended, TurnState::Done, "it starts again");
}

#[tokio::test]
async fn a_terminals_sign_in_tries_the_turn_that_needed_it_again_once() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let (sent, _) = failing(&world, "hello").await;
    // What the way's program does in a terminal that ended with code 0.
    std::fs::write(home.path().join("signed-in"), "yes").unwrap();

    // A terminal Pane sends these once its program ended well: the sign-in
    // on the machine, then the retry in its Project (ADR 0040, decision 5).
    // Another window, or the same one after a reload, sends the same ones.
    let (signing, retrying) = (CommandId::new(), CommandId::new());
    let way = json!({ "harness": "fake", "way": "fake-sign-in" });
    let turn = json!({ "turn": sent["turn"] });
    let done = || async {
        let (kernel, who) = (&world.kernel, world.person());
        let method = "harnesses.sign_in";
        let signed = kernel.call(who, method, None, Some(signing), way.clone());
        assert_eq!(signed.await.unwrap(), Value::Null);
        let (project, method) = (Some(world.project), "agents.retry");
        kernel
            .call(who, method, project, Some(retrying), turn.clone())
            .await
    };
    let again = done().await.unwrap();
    assert_eq!(done().await.unwrap(), again, "once");
    let view = world
        .until(&sent["task"], |v| {
            state(v, &again["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(view.turns.len(), 2, "one turn went again");
}

#[tokio::test]
async fn a_harness_signs_in_by_itself_for_a_person_only() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let (sent, _) = failing(&world, "hello").await;

    let agent = world.agent();
    let refused = world.sign_in(agent, "fake-browser").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    let refused = world
        .sign_in(world.person(), "elsewhere")
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    assert_eq!(refused.message, "Fake offers no such way to sign in.");

    world.sign_in(world.person(), "fake-browser").await.unwrap();
    assert_eq!(world.retried(&sent).await.0, TurnState::Done);
}

#[tokio::test]
async fn a_harness_says_who_is_signed_in_and_signs_out() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let account = world.account().await;
    assert_eq!(account["adapter"]["name"], "banda-fake-agent", "{account}");
    assert_eq!(account["signs_out"], false, "no one to sign out");
    let no_one = &account["signed_in_as"];
    assert_eq!(no_one["signed_in"], false, "{account}");
    assert_eq!(no_one["label"], "Not logged in");

    world.sign_in(world.person(), "fake-browser").await.unwrap();
    let account = world.account().await;
    assert_eq!(account["signs_out"], true, "an account signs out");
    let signed_in = &account["signed_in_as"];
    assert_eq!(signed_in["signed_in"], true, "{signed_in}");
    assert_eq!(signed_in["label"], "Fake Pro");
    assert_eq!(signed_in["email"], "person@example.invalid");

    let sign_out = |who| world.on_machine(who, "sign_out", json!({ "harness": "fake" }));
    let refused = sign_out(world.agent()).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    sign_out(world.person()).await.unwrap();
    let account = world.account().await;
    assert_eq!(account["signed_in_as"]["signed_in"], false, "{account}");
    let (_, view) = failing(&world, "hello").await;
    assert_eq!(
        view.turns[0].failure,
        Some(Failure::SignIn),
        "it is signed out"
    );
}

#[tokio::test]
async fn a_sign_in_on_the_machine_starts_each_projects_harness_again() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let list = world.on_machine(world.person(), "list", json!({})).await;
    assert_eq!(list.unwrap()[0]["id"], "fake");
    let (sent, view) = failing(&world, "hello").await;
    assert_eq!(view.turns[0].failure, Some(Failure::SignIn));

    let fake = json!({ "harness": "fake" });
    let accounted = world.on_machine(world.person(), "account", fake).await;
    let accounted = accounted.unwrap();
    assert!(accounted["at"].is_i64(), "{accounted}");

    world.sign_in(world.person(), "fake-browser").await.unwrap();
    let machine = world.kernel.machine().unwrap();
    let log = world.kernel.follow(world.person(), machine).await.unwrap();
    let events = log.events_after(0, account_changed(), 100).await.unwrap();
    let changed: Vec<_> = events.iter().map(|e| e.subject.as_deref()).collect();
    assert_eq!(
        changed,
        [Some("fake")],
        "the machine says the account changed"
    );
    assert_eq!(
        world.retried(&sent).await.0,
        TurnState::Done,
        "the Project's Harness started again, and read the account"
    );
}

/// The fake agent as the only Harness, running the CLI `program`.
fn with_cli(program: &str) -> Agents {
    with_cli_since(program, None)
}

/// The fake agent running the CLI `program`, which must be at least
/// `minimum`.
fn with_cli_since(program: &str, minimum: Option<&str>) -> Agents {
    Agents::new(Harnesses::new(vec![Harness {
        id: "fake".into(),
        name: "Fake".into(),
        short: None,
        command: fake_agent().display().to_string(),
        enabled: true,
        retired: None,
        login: None,
        named_at: None,
        args: Vec::new(),
        env: Default::default(),
        cli: Some(Cli {
            program: program.to_owned(),
            variable: "FAKE_AGENT_CLI".to_owned(),
            minimum: minimum.map(str::to_owned),
        }),
        of: None,
        kind: Default::default(),
        person: None,
        url: None,
        mark: None,
        icon: None,
        colour: None,
        shadows: None,
        carried: None,
        record: None,
        cwd: None,
        holes: Holes::default(),
        credentials: Default::default(),
    }]))
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_harness_runs_the_persons_own_cli_and_says_its_version() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let agents = with_cli_since(&cli.display().to_string(), Some("9.9.9"));
    let world = World::new_with(root.path(), agents).await;
    let account = world.account().await;
    assert_eq!(
        account["cli"]["path"],
        cli.display().to_string(),
        "{account}"
    );
    assert_eq!(account["cli"]["version"], "9.9.9");
    assert!(account["cli"].get("outdated").is_none(), "{account}");
    let (_, view) = world.finish(None, "hello").await;
    assert_eq!(view.offer.outdated, None);
}

/// Every Harness process starts in the environment of the Project it is
/// for, and the machine's own in the engine's, never by the module itself
/// (ADR 0084, decisions 4 and 5): the Harness's program, and the CLI it
/// runs as it is asked its version. A short run apart from the Thread
/// runs in the process the Thread has. Each says it is a Harness's, to
/// start behind the fence: the Project's with its holes in it, in its
/// folder once the Person trusts it; the machine's and the CLI asked with
/// none (ADR 0083, decision 1).
// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn every_harness_process_starts_in_its_projects_environment() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let agents = with_cli_since(&cli.display().to_string(), None);
    let owner = PersonId::new();
    let (kernel, asks) = World::open_asked(root.path(), owner, agents).await;
    let world = World::in_a_project(kernel, owner, "fake").await;

    let (thread, _) = world.finish(None, "hello").await;
    let started = asks.of("banda-fake-agent");
    let [thread_s] = &started[..] else {
        panic!("one process for the Task: {started:?}");
    };
    assert_eq!(thread_s.how, How::Spawn);
    let project = world.project.to_string();
    assert_eq!(thread_s.program.env["BANDA_PROJECT"], project);
    let opened = world.kernel.project(world.project).await.unwrap();
    assert_eq!(thread_s.program.cwd, Some(opened.folder()), "its folder");
    assert_eq!(thread_s.program.whose(), Whose::Harness);
    let holes = Holes {
        reads: vec![opened.data().join("files")],
        // The Arcs' Memory, and no wider (#3626).
        writes: vec![opened.data().join("memory").join("arcs")],
        ..Holes::default()
    };
    assert_eq!(thread_s.program.holes(), Some(&holes), "its kept files");
    let asked_cli = asks.of("fake-cli");
    let [version] = &asked_cli[..] else {
        panic!("its CLI asked once: {asked_cli:?}");
    };
    assert_eq!(version.program.args, ["--version"]);
    assert_eq!(version.program.env["BANDA_PROJECT"], project);
    assert_eq!(version.program.whose(), Whose::HarnessProbe);
    assert_eq!(version.program.holes(), Some(&Holes::default()));

    // The machine's own process, which only says who is signed in.
    world.account().await;
    let started = asks.of("banda-fake-agent");
    assert_eq!(started.len(), 2, "{started:?}");
    let machine_s = &started[1].program;
    assert!(!machine_s.env.contains_key("BANDA_PROJECT"));
    assert_eq!(machine_s.whose(), Whose::Harness);
    let none = (machine_s.cwd.as_ref(), machine_s.holes());
    assert_eq!(none, (None, Some(&Holes::default())), "no Project's");
    assert_eq!(
        asks.of("fake-cli").len(),
        3,
        "its start and the account ask"
    );

    // A short run goes to the Thread's process, already running.
    let written = world.written(json!({ "thread": thread, "prompt": "which session" }));
    written.await.unwrap();
    assert_eq!(asks.of("banda-fake-agent").len(), 2);

    // A Project the Person has not trusted starts its process where the
    // engine runs, with the same holes as any.
    let create = json!({ "name": "Cloned", "trusted": false });
    let cloned = (world.kernel)
        .call(
            world.person(),
            "projects.create",
            None,
            Some(CommandId::new()),
            create,
        )
        .await
        .unwrap();
    let cloned = World {
        kernel: world.kernel.clone(),
        owner: world.owner,
        project: serde_json::from_value(cloned["id"].clone()).unwrap(),
        harness: world.harness.clone(),
    };
    cloned.finish(None, "hello").await;
    let started = asks.of("banda-fake-agent");
    let [.., cloned_s] = &started[..] else {
        panic!("its own process: {started:?}");
    };
    assert_eq!(started.len(), 3, "{started:?}");
    let opened = cloned.kernel.project(cloned.project).await.unwrap();
    assert!(!opened.trusted());
    assert_eq!(cloned_s.program.cwd, None, "not in its folder");
    // Not trusted, it has no Arc, and no hole to their Memory (#3626).
    let holes = Holes {
        reads: vec![opened.data().join("files")],
        ..Holes::default()
    };
    assert_eq!(cloned_s.program.holes(), Some(&holes));
}

/// The CLI at 9.10.0, which brings the fake agent its model `mini`.
#[cfg(unix)]
const UPDATED: &str = "#!/bin/sh\n# mini\necho '9.10.0 (Fake CLI)'\n";

/// An updated CLI is taken up by a Task's next turn, in the same session,
/// while another Task works on in the process from before (#5162).
#[cfg(unix)]
#[tokio::test]
async fn an_updated_cli_is_taken_up_while_another_task_works_on() {
    let root = tempfile::tempdir().unwrap();
    let cli = fake_cli(root.path());
    let world = World::new_with(root.path(), with_cli(cli.to_str().unwrap())).await;
    let (thread, (session, process)) = ask_session(&world, None).await;
    let other = world.send(None, "please ask first").await;
    let view = world.until(&other["task"], asking).await;
    let (question, _) = open(&view).unwrap();

    install_cli(&cli, "9.10.0");
    let (_, (again, fresh)) = ask_session(&world, Some(&thread)).await;
    assert_ne!(process, fresh, "the other Task holds up nothing");
    assert_eq!(session, again);
    let (_, (_, kept)) = ask_session(&world, Some(&thread)).await;
    assert_eq!(fresh, kept, "one replacement");

    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    world
        .until(&other["task"], |v| {
            state(v, &other["turn"]) == Some(TurnState::Done)
        })
        .await;
    let (_, (_, on)) = ask_session(&world, Some(&other["task"])).await;
    assert_eq!(on, fresh, "it follows once its turn ended");
}

/// A Task whose sub-agent works on after its turn stays in the process
/// that runs it: an updated CLI cuts nothing off (#5162).
#[cfg(unix)]
#[tokio::test]
async fn an_updated_cli_leaves_a_tasks_own_work_where_it_runs() {
    let root = tempfile::tempdir().unwrap();
    let cli = fake_cli(root.path());
    let world = World::new_with(root.path(), with_cli(cli.to_str().unwrap())).await;
    let (thread, (_, process)) = ask_session(&world, None).await;
    let sent = world.send(Some(&thread), "sub-agents asks outlive").await;
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done) && asking(v)
        })
        .await;
    install_program(&cli, UPDATED);
    // Its own turn is the first to meet the update.
    let (_, (_, stays)) = ask_session(&world, Some(&thread)).await;
    assert_eq!(process, stays);
    let (_, (_, fresh)) = ask_session(&world, None).await;
    assert_ne!(process, fresh, "a new Task is on the updated one");

    // The new model shows, and one picked waits for the new process.
    let view = world.until(&thread, |v| models(v).len() == 3).await;
    let mut settings = serde_json::to_value(&view.settings).unwrap();
    settings["options"] = json!({ "model": "mini" });
    world.configure(&thread, settings).await;
    let (_, (_, stays)) = ask_session(&world, Some(&thread)).await;
    assert_eq!(process, stays);
    let view = world.thread(&thread).await;
    assert!(asking(&view), "its sub-agent still asks");
    assert_eq!(models(&view).len(), 3, "the turn's end takes none away");
    let picked = view.settings.options.get("model");
    assert_eq!(picked, Some(&OptionValue::Choice("mini".into())));
}

/// An old Task offers the models of the CLI installed now as it is read,
/// with no turn; so does a new one, whose composer is told (#5162).
#[cfg(unix)]
#[tokio::test]
async fn an_old_task_offers_an_updated_clis_models_with_no_turn() {
    let root = tempfile::tempdir().unwrap();
    let cli = fake_cli(root.path());
    let world = World::new_with(root.path(), with_cli(cli.to_str().unwrap())).await;
    let (thread, view) = world.finish(None, "hello").await;
    assert_eq!(models(&view), ["fast", "smart"]);
    assert_eq!(view.offer.cli.as_deref(), Some("9.9.9"));

    install_program(&cli, UPDATED);
    let view = world.until(&thread, |v| models(v).len() == 3).await;
    assert_eq!(models(&view), ["fast", "smart", "mini"]);
    assert_eq!(view.offer.cli.as_deref(), Some("9.10.0"));
    assert_eq!(view.turns.len(), 1, "with no turn");
    let defaults = world.defaults().await;
    let choices = &defaults["offer"]["options"][0]["choices"];
    assert_eq!(choices.as_array().unwrap().len(), 3, "{defaults}");

    let mut settings = serde_json::to_value(&view.settings).unwrap();
    settings["options"] = json!({ "model": "mini" });
    world.configure(&thread, settings).await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    let model = view.settings.options.get("model");
    assert_eq!(model, Some(&OptionValue::Choice("mini".into())), "it runs");
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_cli_older_than_its_harness_supports_runs_and_its_threads_warn() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path()).display().to_string();
    let world = World::new_with(root.path(), with_cli_since(&cli, Some("9.10.0"))).await;
    let warning = "fake-cli 9.9.9 is older than 9.10.0, the oldest Banda's Fake adapter \
                   supports. It may not start, or not work in full, until you update it.";
    let account = world.account().await;
    assert_eq!(account["cli"]["outdated"], warning, "{account}");
    let (thread, view) = world.finish(None, "hello").await;
    assert_eq!(view.turns[0].state, TurnState::Done, "it still runs");
    assert_eq!(view.offer.outdated.as_deref(), Some(warning));

    // The Person updates it and checks again.
    install_cli(Path::new(&cli), "9.10.0");
    let account = world.account().await;
    assert_eq!(account["cli"]["version"], "9.10.0");
    assert!(account["cli"].get("outdated").is_none(), "{account}");
    let (_, view) = world.finish(Some(&thread), "hello again").await;
    assert_eq!(view.offer.outdated, None);
}

#[tokio::test]
async fn a_harness_whose_cli_is_not_installed_does_not_start() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new_with(root.path(), with_cli("banda-no-such-cli")).await;
    let refused = world.account_of("fake").await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert!(
        refused.message.contains("not installed"),
        "{}",
        refused.message
    );
    // It stays so until the Person installs it: a final refusal, which a
    // sign-in's receipt keeps (ADR 0082, decision 4).
    let refused = world.sign_in(world.person(), "fake-browser").await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.code.is_final());
}

/// A Harness that did not start may start when asked again: its sign-in
/// is refused as `internal`, which the receipt does not keep, so the same
/// command sent again runs (ADR 0082, decision 4).
#[tokio::test]
async fn a_sign_in_whose_harness_did_not_start_runs_when_sent_again() {
    let (root, home, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let home = home.path().display().to_string();
    let program = bin.path().join("fake-agent");
    let mut fake = fake_with(&[("FAKE_AGENT_HOME", &home)]);
    fake.command = program.display().to_string();
    let agents = Agents::new(Harnesses::new(vec![fake]));
    let world = World::new_with(root.path(), agents).await;

    let command = CommandId::new();
    let way = json!({ "harness": "fake", "way": "fake-browser" });
    let sign_in = || {
        let (kernel, who) = (&world.kernel, world.person());
        kernel.call(who, "harnesses.sign_in", None, Some(command), way.clone())
    };
    let refused = sign_in().await.unwrap_err();
    assert_eq!(refused.code, Code::Internal, "{refused:?}");
    assert!(refused.message.starts_with("Fake "), "{}", refused.message);

    // Its program is there now, as after an install that was still going.
    #[cfg(unix)]
    std::os::unix::fs::symlink(fake_agent(), &program).unwrap();
    // A copy, as a link on Windows needs Developer Mode; Windows starts
    // `fake-agent` as `fake-agent.exe`.
    #[cfg(windows)]
    std::fs::copy(
        fake_agent().with_extension("exe"),
        program.with_extension("exe"),
    )
    .unwrap();
    assert_eq!(sign_in().await.unwrap(), Value::Null, "it ran this time");
    let account = world.account().await;
    assert_eq!(account["signed_in_as"]["signed_in"], true, "{account}");
}

/// A program the machine cannot load says which library it lacks, as
/// Linux's loader does, and one that stopped by itself says only that.
#[cfg(unix)]
#[tokio::test]
async fn a_harness_the_machine_cannot_load_names_the_library_it_lacks() {
    let refused = async |script: &str| {
        let root = tempfile::tempdir().unwrap();
        let mut fake = fake_with(&[]);
        fake.command = "sh".into();
        fake.args = vec!["-c".into(), script.into()];
        let agents = Agents::new(Harnesses::new(vec![fake]));
        let world = World::new_with(root.path(), agents).await;
        let refused = world.sign_in(world.person(), "fake-browser").await;
        refused.unwrap_err().message
    };
    let loader = "node: error while loading shared libraries: libatomic.so.1: \
                  cannot open shared object file: No such file or directory";
    assert_eq!(
        refused(&format!("echo '{loader}' >&2; exit 127")).await,
        "Fake could not start: this machine is missing a system library it needs \
         (libatomic.so.1). Install it, then try again."
    );
    // Its stdout may close a moment before it is gone.
    let late = refused(&format!(
        "exec >&-; sleep 0.2; echo '{loader}' >&2; exit 127"
    ))
    .await;
    assert!(late.contains("(libatomic.so.1)"), "{late}");
    let stopped = refused("echo oops >&2; exit 1").await;
    assert!(!stopped.contains("could not start"), "{stopped}");
}

#[tokio::test]
async fn a_harness_that_does_not_report_shows_no_one() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let account = world.account().await;
    assert!(account.get("signed_in_as").is_none(), "{account}");
    assert_eq!(account["signs_out"], false);
    let refused = world
        .on_machine(world.person(), "sign_out", json!({ "harness": "fake" }))
        .await
        .unwrap_err();
    // It does not sign out from Banda for as long as it runs so.
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
}
