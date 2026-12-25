use super::*;

/// A fence that does not hold, as on a system that gives no namespaces.
fn missing() -> Fence {
    Fence::missing(
        FenceWhy::NoUserNamespaces,
        "This system gives no namespaces.",
    )
}

/// As [`across_a_restart`], the engine's fence `fences.0` before and
/// `fences.1` after.
fn across_a_restart_fenced<T>(
    root: &Path,
    agents: impl Fn() -> Agents,
    fences: (Fence, Fence),
    before: impl AsyncFnOnce(&World) -> T,
    after: impl AsyncFnOnce(&World, T),
) {
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project, harness, kept) = first.block_on(async {
        let world = fenced_world(root, agents(), fences.0).await;
        let kept = before(&world).await;
        (world.owner, world.project, world.harness.clone(), kept)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    runtime().block_on(async {
        let (kernel, _) = World::open_fenced(root, owner, agents(), fences.1).await;
        let world = World {
            kernel,
            owner,
            project,
            harness,
        };
        after(&world, kept).await;
    });
}

#[tokio::test]
async fn a_threads_settings_become_its_harnesss_options() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode bypassPermissions, model fast, brief false",
        "full access is the default"
    );
    assert_eq!(view.settings, Settings::default());
    let offered: Vec<_> = view.offer.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(
        offered,
        ["model", "effort", "fast", "brief"],
        "the mode stands for the Harness's own"
    );
    assert!(view.offer.plans);

    world
        .configure(
            &thread,
            json!({ "mode": "supervised", "options": { "model": "smart", "brief": true } }),
        )
        .await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode default, model smart, brief true"
    );
    assert_eq!(view.settings.mode, Mode::Supervised);
    let model = &view.offer.options[0];
    assert_eq!(model.value, OptionValue::Choice("smart".into()));

    world
        .configure(&thread, json!({ "mode": "full_access", "plan": true }))
        .await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode plan, model smart, brief true"
    );

    assert!(world.listed(&thread).await.plan_mode);
    let (_, view) = world.finish(Some(&thread), "plan done").await;
    assert_eq!(last_reply(&view), "message: The plan is ready.");
    assert!(!world.listed(&thread).await.plan_mode);
    assert_eq!(
        (view.settings.mode, view.settings.plan),
        (Mode::AcceptEdits, false),
        "the Task follows the Harness out of its plan"
    );
}

/// ADR 0200 (#4006): a Task's view lists its Agent's own modes, in its
/// order and but its plan, each with its shield. The one its Person picks
/// runs, and the Task's mode becomes its shield; Banda's word set alone
/// since, as an older window sends it, lets the own one go.
#[tokio::test]
async fn a_task_lists_its_agents_own_modes_and_runs_the_one_picked() {
    use banda_agents::model::Shield;
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "which settings").await;
    let listed: Vec<_> = (view.offer.modes.iter())
        .map(|m| (m.id.as_str(), m.name.as_str(), m.shield))
        .collect();
    assert_eq!(
        listed,
        [
            ("default", "Manual", Some(Shield::Asks)),
            ("acceptEdits", "Accept edits", Some(Shield::Edits)),
            ("auto", "Auto", Some(Shield::Decides)),
            (
                "bypassPermissions",
                "Bypass permissions",
                Some(Shield::Full)
            ),
        ]
    );

    let picked = json!({ "mode": "full_access", "own_mode": "acceptEdits" });
    world.configure(&thread, picked).await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode acceptEdits, model fast, brief false"
    );
    let settings = &view.settings;
    assert_eq!(
        (settings.mode, settings.own_mode.as_deref()),
        (Mode::AcceptEdits, Some("acceptEdits"))
    );

    // An older window sends Banda's word alone.
    world.configure(&thread, json!({ "mode": "auto" })).await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode auto, model fast, brief false"
    );
    assert_eq!(
        (view.settings.mode, view.settings.own_mode),
        (Mode::Auto, None)
    );
}

/// ADR 0200 (#4033): a mode the Agent moves to by itself is the Task's
/// now, and stays past its turn; a mode its Agent does not offer is
/// refused.
#[tokio::test]
async fn an_agents_own_change_of_mode_is_the_tasks_and_one_it_lacks_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "which settings").await;
    let (_, view) = world.finish(Some(&thread), "switch yourself").await;
    let settings = &view.settings;
    assert_eq!(
        (settings.mode, settings.own_mode.as_deref()),
        (Mode::Auto, Some("auto"))
    );
    let said = notices(&view);
    assert!(
        said.iter().any(|n| n.ends_with("switched itself to Auto.")),
        "{said:?}"
    );
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode auto, model fast, brief false"
    );

    let lacked = json!({ "thread": thread, "settings": { "mode": "auto", "own_mode": "dontAsk" } });
    let refused = world.call(world.person(), "agents.configure", lacked).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
    assert!(
        refused.message.ends_with("offers no mode dontAsk here."),
        "{refused:?}"
    );
}

/// An Agent that moves itself to another of its modes after its turn
/// ended: the Task follows, and says so (ADR 0200, decision 3).
#[tokio::test]
async fn an_agents_own_change_of_mode_between_turns_is_the_tasks() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "switch yourself later").await;
    let view = world
        .until(&thread, |v| v.settings.own_mode.as_deref() == Some("auto"))
        .await;
    assert_eq!(view.settings.mode, Mode::Auto);
    let said = notices(&view);
    assert!(
        said.iter().any(|n| n.ends_with("switched itself to Auto.")),
        "{said:?}"
    );
}

#[tokio::test]
async fn without_modes_of_its_own_a_harness_is_answered_by_the_threads_mode() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_NO_MODES", "1")]));
    let world = World::new_with(root.path(), agents).await;
    let (thread, view) = world.finish(None, "please ask first").await;
    assert_eq!(
        texts(&view),
        [
            "message: please ask first",
            "tool: Run a check (Done)",
            "message: The check passed.",
        ],
        "full access allows it without a Question"
    );
    assert!(!view.offer.plans);
    // Banda's own rows, for a Harness that offers no modes (ADR 0200).
    let rows: Vec<_> = (view.offer.modes.iter())
        .map(|mode| (mode.id.as_str(), mode.name.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("supervised", "Ask me"),
            ("accept_edits", "Accept edits"),
            ("full_access", "Never ask"),
        ]
    );

    world
        .configure(
            &thread,
            json!({ "mode": "accept_edits", "own_mode": "supervised" }),
        )
        .await;
    let sent = world.send(Some(&thread), "please ask first").await;
    let view = world
        .until(&thread, |v| {
            v.items.iter().any(|i| {
                matches!(
                    i.body,
                    Body::Question {
                        state: QuestionState::Open,
                        ..
                    }
                )
            })
        })
        .await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Running));
}

/// An Agent whose modes Banda does not know lists them by their own
/// names, with no shield; the one picked runs, its Task's mode stays, and
/// Banda answers none of its Questions (ADR 0200, decision 2).
#[tokio::test]
async fn an_agents_modes_banda_does_not_know_are_its_own_to_keep() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_OTHER_MODES", "1")]));
    let world = World::new_with(root.path(), agents).await;
    let (thread, view) = world.finish(None, "which settings").await;
    let listed: Vec<_> = (view.offer.modes.iter())
        .map(|mode| (mode.id.as_str(), mode.shield))
        .collect();
    assert_eq!(
        listed,
        [("default", None), ("autoEdit", None), ("yolo", None)]
    );
    assert!(view.offer.options.iter().all(|o| o.id != "mode"));
    let mode = view.settings.mode;

    world
        .configure(&thread, json!({ "mode": mode, "own_mode": "yolo" }))
        .await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(view.settings.mode, mode, "its mode stays as it was");
    assert!(
        last_reply(&view).starts_with("message: Mode yolo,"),
        "{}",
        last_reply(&view)
    );
    // Gemini's `default` is none of Claude Code's, and sets no mode.
    world
        .configure(&thread, json!({ "mode": mode, "own_mode": "default" }))
        .await;
    world
        .configure(&thread, json!({ "mode": mode, "own_mode": "yolo" }))
        .await;
    let sent = world.send(Some(&thread), "please ask first").await;
    let view = world
        .until(&thread, |v| {
            v.items.iter().any(|i| {
                matches!(
                    i.body,
                    Body::Question {
                        state: QuestionState::Open,
                        ..
                    }
                )
            })
        })
        .await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Running));
    assert_eq!(view.settings.mode, mode);
}

/// A model its Harness offers not here: the divider says so, and what the
/// Task runs on in its place (#3529).
#[tokio::test]
async fn a_model_not_offered_is_said_with_the_one_that_runs_instead() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let params = json!({
        "harness": world.harness,
        "text": "which settings",
        "settings": { "options": { "model": "nonesuch" } },
    });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let changed = view.items.iter().find_map(|item| match &item.body {
        Body::Moved { changed, .. } => Some(changed),
        _ => None,
    });
    let changed = changed.expect("a divider");
    assert_eq!(changed.missing.as_deref(), Some("nonesuch"));
    assert_eq!(
        changed.instead.as_deref(),
        Some("Fast"),
        "the Harness's own"
    );
}

#[tokio::test]
async fn a_new_thread_starts_with_full_access_and_what_its_harness_offers() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let first = world.defaults().await;
    assert_eq!(first["settings"]["mode"], "full_access");
    assert_eq!(first["offer"]["options"], json!([]), "nothing offered yet");

    let params = json!({
        "harness": world.harness,
        "text": "which settings",
        "settings": { "mode": "auto", "options": { "model": "smart" } },
    });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(view.settings.mode, Mode::Auto);
    assert_eq!(
        last_reply(&view),
        "message: Mode auto, model smart, brief false"
    );

    let after = world.defaults().await;
    assert_eq!(after["settings"]["mode"], "full_access", "a Task's own");
    let offered = after["offer"]["options"].as_array().unwrap();
    assert_eq!(offered[0]["id"], "model", "what the Harness offered");
    // A model one Task chose is not the next one's (ADR 0114): a new Task
    // shows and runs with the Harness's own, and pins nothing.
    assert_eq!(offered[0]["value"], "fast", "the Harness's own, not smart");
    assert_eq!(after["settings"]["options"], json!({}));
    let elsewhere = world
        .call(
            world.person(),
            "agents.defaults",
            json!({ "harness": "elsewhere" }),
        )
        .await
        .unwrap_err();
    assert_eq!(elsewhere.code, Code::Invalid);
}

/// What a Harness offered in one Project, its models first, a new Task
/// offers in another where it never ran, and after the engine starts
/// again (ADR 0114, decision 5).
#[tokio::test]
async fn a_harnesss_models_are_the_machines_before_it_runs_in_a_project() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let kept = state.path().join("offers.json");
    let agents = || Agents::new(harnesses()).offers_kept_in(kept.clone());
    let world = World::new_with(root.path(), agents()).await;
    let ran = world.finish(None, "hello").await.1.offer;
    assert!(!ran.options.is_empty());

    let params = json!({ "name": "Other" });
    let other = world.call_in(None, world.person(), "projects.create", params);
    let other = serde_json::from_value(other.await.unwrap()["id"].clone()).unwrap();
    let params = json!({ "harness": "fake" });
    let defaults = world.call_in(Some(other), world.person(), "agents.defaults", params);
    let defaults = defaults.await.unwrap();
    let offered = serde_json::to_value(&ran.options).unwrap();
    assert_eq!(defaults["offer"]["options"], offered, "in another Project");
    assert_eq!(defaults["offer"]["options"][0]["value"], "fast");
    assert_eq!(defaults["settings"]["options"], json!({}), "nothing chosen");

    let again = tempfile::tempdir().unwrap();
    let world = World::new_with(again.path(), agents()).await;
    let defaults = world.defaults().await;
    assert_eq!(defaults["offer"]["options"], offered, "after a restart");
}

/// An account that has not run yet shows what another account of its
/// Harness offers: the models are the Harness's, not the account's. They
/// are shown only: what its `[start]` names is sent as written, and its
/// own offer, once it has one, is the one shown.
#[tokio::test]
async fn an_account_that_never_ran_shows_its_harnesss_models() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let start = "[start.second]\nmodel = \"its-own\"\n";
    std::fs::write(root.path().join("agents.toml"), start).unwrap();
    let entry = |id: &str, of: Option<&str>| Harness {
        id: id.into(),
        of: of.map(Into::into),
        ..fake_with(&[])
    };
    let list = Harnesses::new(vec![
        entry("fake", None),
        entry("second", Some("fake")),
        entry("apart", None),
    ]);
    let agents = Agents::new(list)
        .config_in(root.path().to_owned())
        .offers_kept_in(state.path().join("offers.json"));
    let world = World::new_with(root.path(), agents).await;
    let ran = world.finish(None, "hello").await.1.offer;
    let offered = serde_json::to_value(&ran.options).unwrap();

    let defaults = |harness: &'static str| {
        let params = json!({ "harness": harness });
        world.call(world.person(), "agents.defaults", params)
    };
    let second = defaults("second").await.unwrap();
    assert_eq!(second["offer"]["options"], offered, "its Harness's");
    assert_eq!(second["offer"]["plans"], false, "only its options");
    let model = &second["settings"]["options"]["model"];
    assert_eq!(model, "its-own", "as its start says, unchecked");
    let apart = defaults("apart").await.unwrap();
    assert_eq!(apart["offer"]["options"], json!([]), "another Harness's");
}

#[tokio::test]
async fn a_new_thread_starts_as_agents_toml_says_for_its_harness() {
    let root = tempfile::tempdir().unwrap();
    let start = "[start.fake]\nmode = \"auto\"\nmodel = \"smart\"\nnothing = true\n";
    std::fs::write(root.path().join("agents.toml"), start).unwrap();
    let agents = Agents::new(harnesses()).config_in(root.path().to_owned());
    let world = World::new_with(root.path(), agents).await;

    // Sent with no settings, as an Agent or the CLI sends: the entry's.
    let sent = world.send(None, "which settings").await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(view.settings.mode, Mode::Auto);
    assert!(last_reply(&view).starts_with("message: Mode auto, model smart"));

    // The composer shows it, with only what the Harness offers.
    let defaults = world.defaults().await;
    assert_eq!(defaults["settings"]["mode"], "auto");
    assert_eq!(defaults["settings"]["options"]["model"], "smart");
    assert!(defaults["settings"]["options"].get("nothing").is_none());
}

/// A Project of an engine whose fence is `fence`.
async fn fenced_world(root: &Path, agents: Agents, fence: Fence) -> World {
    let owner = PersonId::new();
    let (kernel, _) = World::open_fenced(root, owner, agents, fence).await;
    World::in_a_project(kernel, owner, "fake").await
}

/// What `thread.configured` said why of each time Banda started the
/// Thread Supervised.
async fn started_supervised(world: &World, thread: &Value) -> Vec<Value> {
    let filter = EventFilter {
        module: Some("agents".to_owned()),
        subject: thread.as_str().map(str::to_owned),
        kinds: Some(vec!["thread.configured".to_owned()]),
    };
    let project = world.kernel.project(world.project).await.unwrap();
    let events = project.events_after(0, filter, usize::MAX).await.unwrap();
    (events.into_iter())
        .filter_map(|event| event.payload.get("supervised").cloned())
        .collect()
}

#[tokio::test]
async fn a_new_thread_starts_supervised_where_the_fence_does_not_hold_whole() {
    let partly = Fence::holds(vec![FenceLayer::Namespaces], false);
    let docker = Fence::holds(vec![FenceLayer::Namespaces, FenceLayer::Landlock], true);
    for fence in [missing(), partly, docker] {
        let root = tempfile::tempdir().unwrap();
        let world = fenced_world(root.path(), Agents::new(harnesses()), fence.clone()).await;
        let defaults = world.defaults().await;
        assert_eq!(defaults["settings"]["mode"], "supervised", "{fence:?}");
        let (thread, view) = world.finish(None, "which settings").await;
        assert_eq!(view.settings.mode, Mode::Supervised, "{fence:?}");
        assert!(last_reply(&view).starts_with("message: Mode default"));
        assert!(!view.unfenced);

        // The Person chooses Full access, knowing: it runs so.
        world
            .configure(&thread, json!({ "mode": "full_access" }))
            .await;
        let (_, view) = world.finish(Some(&thread), "which settings").await;
        assert!(view.unfenced, "{fence:?}");
        assert_eq!(view.settings.mode, Mode::FullAccess);
        assert!(last_reply(&view).starts_with("message: Mode bypassPermissions"));
        assert!(started_supervised(&world, &thread).await.is_empty());
    }
}

/// Full access in `agents.toml` is the Person's choice only as they chose
/// it in Settings, which the engine keeps: one the file says by itself,
/// written by hand or by anything else, is no one's, and where the fence
/// does not hold a new Thread starts as with no mode named. Where it holds, nothing
/// changes (ADR 0083, F0-3; Roma, 2026-11-08).
#[tokio::test]
async fn full_access_in_agents_toml_is_the_persons_choice_only_as_they_chose_it_in_settings() {
    let start = "[start.fake]\nmode = \"full_access\"\n";
    let agents = |root: &Path| {
        std::fs::write(root.join("agents.toml"), start).unwrap();
        let modes = root.join("state").join(chosen_modes::FILE);
        let agents = Agents::new(harnesses()).config_in(root.to_owned());
        (agents.modes_chosen_in(modes.clone()), modes)
    };
    let root = tempfile::tempdir().unwrap();
    let (unfenced, modes) = agents(root.path());
    let world = fenced_world(root.path(), unfenced, missing()).await;
    // Only the file says it.
    assert_eq!(world.defaults().await["settings"]["mode"], "supervised");
    let (_, view) = world.finish(None, "which settings").await;
    assert_eq!(view.settings.mode, Mode::Supervised);
    assert!(!view.unfenced);
    assert!(last_reply(&view).starts_with("message: Mode default"));

    // Chosen in Settings: it runs as chosen.
    chosen_modes::choose(&modes, "fake", Some(Mode::FullAccess)).unwrap();
    assert_eq!(world.defaults().await["settings"]["mode"], "full_access");
    let (_, view) = world.finish(None, "which settings").await;
    assert_eq!(view.settings.mode, Mode::FullAccess);
    assert!(view.unfenced);
    assert!(last_reply(&view).starts_with("message: Mode bypassPermissions"));

    // Another chosen there since, and the file's Full access is no one's.
    chosen_modes::choose(&modes, "fake", Some(Mode::Supervised)).unwrap();
    assert_eq!(world.defaults().await["settings"]["mode"], "supervised");

    // Where the fence holds, the file's goes as it is.
    let root = tempfile::tempdir().unwrap();
    let (fenced, _) = agents(root.path());
    let world = fenced_world(root.path(), fenced, holds()).await;
    assert_eq!(world.defaults().await["settings"]["mode"], "full_access");
    let (_, view) = world.finish(None, "which settings").await;
    assert_eq!(view.settings.mode, Mode::FullAccess);
    assert!(!view.unfenced);
}

/// Where the fence does not hold, a new Thread nobody chose a mode for
/// starts in Auto on a Harness Banda knows has modes of its own, and
/// Supervised on any other, where the engine's Auto never asks (ADR 0083;
/// Roma, 2026-12-03). Where it holds, both start in Full access.
#[tokio::test]
async fn a_new_thread_no_one_chose_a_mode_for_starts_in_auto_on_a_harness_with_modes_of_its_own() {
    let agents = || {
        // Banda's own entry, on the adapter it carries; and one a Person
        // wrote under its name, on an adapter of their own.
        let named = |id: &str, carried: Option<&str>| Harness {
            id: id.into(),
            carried: carried.map(str::to_owned),
            ..fake_with(&[])
        };
        let list = vec![
            fake_with(&[]),
            named("claude", Some("claude.js")),
            named("codex", None),
        ];
        Agents::new(Harnesses::new(list))
    };
    let mode = async |world: &World, harness: &str| {
        let params = json!({ "harness": harness });
        let said = world.call(world.person(), "agents.defaults", params).await;
        said.unwrap()["settings"]["mode"].clone()
    };
    let root = tempfile::tempdir().unwrap();
    let world = fenced_world(root.path(), agents(), missing()).await;
    assert_eq!(mode(&world, "claude").await, "auto");
    assert_eq!(mode(&world, "codex").await, "supervised");
    assert_eq!(mode(&world, "fake").await, "supervised");

    let root = tempfile::tempdir().unwrap();
    let world = fenced_world(root.path(), agents(), holds()).await;
    assert_eq!(mode(&world, "claude").await, "full_access");
    assert_eq!(mode(&world, "fake").await, "full_access");
}

#[test]
fn full_access_the_fence_no_longer_keeps_starts_supervised_and_says_why() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart_fenced(
        root.path(),
        || Agents::new(harnesses()),
        (holds(), missing()),
        async |world| {
            let (thread, view) = world.finish(None, "which settings").await;
            assert_eq!(view.settings.mode, Mode::FullAccess, "where it holds");
            assert!(!view.unfenced);
            thread
        },
        async |world, thread| {
            let (_, view) = world.finish(Some(&thread), "which settings").await;
            assert!(last_reply(&view).starts_with("message: Mode default"));
            assert_eq!(view.settings.mode, Mode::Supervised, "and stays so");
            let why = started_supervised(world, &thread).await;
            let fence = serde_json::to_value(missing()).unwrap();
            assert_eq!(why, [json!({ "before": false, "fence": fence })]);

            // Chosen again, knowing the fence does not hold: as chosen.
            world
                .configure(&thread, json!({ "mode": "full_access" }))
                .await;
            let (_, view) = world.finish(Some(&thread), "which settings").await;
            assert!(last_reply(&view).starts_with("message: Mode bypassPermissions"));
            assert!(view.unfenced);
            assert_eq!(started_supervised(world, &thread).await.len(), 1);
        },
    );
}

/// The Person's GitHub token and their SSH agent go to a Harness's
/// programs only in a Project the Person said they trust (ADR 0083, F0-3).
#[tokio::test]
async fn only_a_project_the_person_said_they_trust_gets_their_github_token_and_ssh_agent() {
    banda_harnesses::github::keep(Some("t0ken".to_owned()));
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (kernel, asks) = World::open_asked(root.path(), owner, Agents::new(harnesses())).await;
    // Trusted as nothing marked it foreign, which is not said.
    let world = World::in_a_project(kernel, owner, "fake").await;
    world.finish(None, "hello").await;
    let said = (world.kernel)
        .call(
            world.person(),
            "projects.create",
            None,
            Some(CommandId::new()),
            json!({ "name": "Said", "trusted": true }),
        )
        .await
        .unwrap();
    assert_eq!(said["trust_said"], true);
    let said = World {
        kernel: world.kernel.clone(),
        owner,
        project: serde_json::from_value(said["id"].clone()).unwrap(),
        harness: world.harness.clone(),
    };
    said.finish(None, "hello").await;
    let started = asks.of("banda-fake-agent");
    let token_of = |project: ProjectId| -> Vec<Option<String>> {
        (started.iter())
            .filter(|asked| asked.program.env.get("BANDA_PROJECT") == Some(&project.to_string()))
            .map(|asked| asked.program.env.get("GH_TOKEN").cloned())
            .collect()
    };
    assert_eq!(token_of(world.project), [None]);
    assert_eq!(token_of(said.project), [Some("t0ken".to_owned())]);
    // The SSH agent: its socket bound behind the fence, and its variable
    // kept, only where trust was said.
    let agent_of = |project: ProjectId| -> Vec<(bool, bool)> {
        (started.iter())
            .filter(|asked| asked.program.env.get("BANDA_PROJECT") == Some(&project.to_string()))
            .map(|asked| {
                let bound = asked.program.holes().is_some_and(|holes| holes.ssh_agent);
                let unset = asked
                    .program
                    .unset
                    .iter()
                    .any(|name| name == "SSH_AUTH_SOCK");
                (bound, unset)
            })
            .collect()
    };
    assert_eq!(agent_of(world.project), [(false, true)]);
    assert_eq!(agent_of(said.project), [(true, false)]);
}

/// A turn holds the GitHub token its message's writer keeps of their own,
/// once they keep one, and the machine's once they keep none, in one Task
/// too. A message sent into a turn that holds another token waits for a
/// turn of its own (#2950).
#[tokio::test]
async fn a_turn_holds_the_github_token_its_messages_writer_keeps() {
    use banda_harnesses::github;
    let root = tempfile::tempdir().unwrap();
    let (world, secrets) = World::with_secrets(root.path()).await;
    const MACHINES: &str = "message: Token none of a test's";

    let (task, view) = world.finish(None, "which token").await;
    assert_eq!(last_reply(&view), MACHINES);
    github::keep_own(&secrets, world.owner, "test-one")
        .await
        .unwrap();
    let (_, view) = world.finish(Some(&task), "which token").await;
    assert_eq!(last_reply(&view), "message: Token test-one");
    let said = world.facts("turn.started").await;
    let of = |n: usize| said[n].payload.get("token_of").cloned();
    assert_eq!(
        (of(0), of(1)),
        (None, Some(json!(world.owner))),
        "each says whose"
    );
    // Replaced, the next turn has it.
    github::keep_own(&secrets, world.owner, "test-two")
        .await
        .unwrap();
    let (_, view) = world.finish(Some(&task), "which token").await;
    assert_eq!(last_reply(&view), "message: Token test-two");

    // One sent into a turn that began with the one let go of waits.
    let wait = world.waiting(Some(&task)).await;
    github::forget_own(&secrets, world.owner).await.unwrap();
    let into = world.steer(&task, "which token").await;
    let its_turn = |view: &ThreadView| {
        let item = (view.items.iter()).find(|item| json!(item.id) == into["item"]);
        json!(item.unwrap().turn)
    };
    world.until(&task, |v| its_turn(v) != wait["turn"]).await;
    // One that holds the same joins.
    github::keep_own(&secrets, world.owner, "test-two")
        .await
        .unwrap();
    world.steer(&task, "go on").await;
    let view = world.ended(&wait).await;
    assert_eq!(
        last_reply_in(&view, &wait["turn"]),
        "message: Steered: go on."
    );
    let view = (world.until(&task, |v| last_reply(v).starts_with("message: Token"))).await;
    assert_eq!(last_reply(&view), "message: Token test-two");

    // One that cannot be read ends the turn, which says so.
    let file = format!("secrets/github.{}", world.owner);
    std::fs::remove_file(root.path().join(file)).unwrap();
    let (unread, view) = failing(&world, "which token").await;
    assert_eq!(state(&view, &unread["turn"]), Some(TurnState::Failed));
    let why = format!("{:?}", view.turns);
    assert!(
        why.contains("GitHub sign-in of the person this Agent works for could not be read"),
        "{why}"
    );
}

/// A turn the Agent opens by itself says whose GitHub token it holds, as
/// the one before it whose process it goes on in (#2950).
#[tokio::test]
async fn the_agents_own_turn_says_whose_github_token_it_holds() {
    let root = tempfile::tempdir().unwrap();
    let (world, secrets) = World::with_secrets(root.path()).await;
    (banda_harnesses::github::keep_own(&secrets, world.owner, "test-one").await).unwrap();
    let sent = world.send(None, "background at once").await;
    let ended = |v: &ThreadView| {
        v.turns.len() == 2 && v.turns.iter().all(|turn| turn.state == TurnState::Done)
    };
    world.until(&sent["task"], ended).await;
    let said = world.facts("turn.started").await;
    let of: Vec<_> = (said.iter())
        .map(|one| one.payload.get("token_of").cloned())
        .collect();
    assert_eq!(of, vec![Some(json!(world.owner)); 2]);
}

#[tokio::test]
async fn a_message_runs_with_the_settings_it_was_sent_with() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let slow = world.send(None, "slow please").await;
    let thread = slow["task"].clone();
    world
        .configure(&thread, json!({ "mode": "supervised" }))
        .await;
    let supervised = world.send(Some(&thread), "which settings").await;
    let params = json!({
        "thread": thread,
        "text": "which settings",
        "settings": { "mode": "full_access" },
    });
    let full = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": slow["turn"] }),
        )
        .await
        .unwrap();
    // The stop holds the queue until the Person lets it go.
    world
        .call(world.person(), "agents.resume", json!({ "thread": thread }))
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &full["turn"]) == Some(TurnState::Done)
        })
        .await;
    let replies: Vec<_> = view
        .items
        .iter()
        .filter(|i| [&supervised["turn"], &full["turn"]].contains(&&json!(i.turn)))
        .filter(|i| matches!(i.author, Participant::Agent(_)))
        .filter_map(|i| match &i.body {
            Body::Message { text, .. } => text.split(',').next(),
            _ => None,
        })
        .collect();
    assert_eq!(replies, ["Mode default", "Mode bypassPermissions"]);
    // Its divider says the mode it runs in now (#3529). The supervised
    // turn's may say its own, as the stopped one ran before it or not.
    let divided = view.items.iter().any(|i| {
        json!(i.turn) == full["turn"]
            && matches!(&i.body, Body::Moved { changed, .. } if changed.mode == Some(Mode::FullAccess))
    });
    assert!(divided, "the full turn's divider says Full access");
}

#[tokio::test]
async fn only_a_person_chooses_how_freely_an_agent_acts() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let agent = world.agent();
    let settings = json!({ "mode": "full_access" });
    let configured = world
        .call(
            agent,
            "agents.configure",
            json!({ "thread": thread, "settings": settings }),
        )
        .await;
    assert_eq!(configured.unwrap_err().code, Code::Forbidden);
    let params = json!({
        "thread": thread,
        "text": "go on",
        "settings": settings,
    });
    let sent = world.call(agent, "agents.send", params).await;
    assert_eq!(sent.unwrap_err().code, Code::Forbidden);
    // Another Thread's Agent writes with the settings the Thread has.
    let (_, other) = world.finish(None, "hi there").await;
    world
        .write(agent_of(&other), Some(&thread), "go on")
        .await
        .unwrap();
}
