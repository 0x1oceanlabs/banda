use super::*;

/// The child session of sub-agent `sub`, as the Harness named it, kept as
/// its lane's evidence.
fn evidence_of(root: &Path, sub: SubagentId) -> String {
    let evidence: String = (store_of(root).query_row(
        "SELECT evidence FROM agents_subagents WHERE id = ?1",
        [sub.to_string()],
        |row| row.get(0),
    ))
    .unwrap();
    serde_json::from_str(&evidence).unwrap()
}

/// The child session of the Thread's only sub-agent, as the Harness named
/// it, kept as its lane's evidence.
fn child_of(root: &Path) -> String {
    let evidence: String =
        (store_of(root).query_row("SELECT evidence FROM agents_subagents", [], |row| {
            row.get(0)
        }))
        .unwrap();
    serde_json::from_str(&evidence).unwrap()
}

/// The requests and notifications the engine sent its Harness, as
/// [`sent_lines`] has them: each one's method and session.
fn sent_frames(recordings: &Path) -> Vec<(String, String)> {
    (sent_lines(recordings).iter())
        .filter_map(|frame| {
            let method = frame["method"].as_str()?;
            let session = frame["params"]["sessionId"].as_str().unwrap_or_default();
            Some((method.to_owned(), session.to_owned()))
        })
        .collect()
}

/// Banda restarted: each sub-agent that was at work is Lost, in words
/// that say why, and its Questions close (ADR 0103, decision 3).
#[test]
fn a_restart_loses_the_lanes_at_work_and_closes_their_questions() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let sent = world.send(None, "sub-agents asks").await;
            let view = world.until(&sent["task"], |v| asked(v).is_some()).await;
            (sent, asked(&view).unwrap().0)
        },
        async |world, (sent, question)| {
            let view = world.thread(&sent["task"]).await;
            let lane = &view.subagents[0];
            assert_eq!(
                (lane.state, lane.why.as_deref(), lane.can_stop),
                (
                    SubagentState::Lost,
                    Some("Stopped when Banda restarted."),
                    false
                )
            );
            assert!(lane.ended.is_some());
            // The turn itself goes on, once (ADR 0018, decision 4).
            let went_on = [TurnState::Queued, TurnState::Running, TurnState::Done];
            let now = state(&view, &sent["turn"]).unwrap();
            assert!(went_on.contains(&now), "{now:?}");
            let item = view.items.iter().find(|item| item.id == question).unwrap();
            assert!(matches!(
                item.body,
                Body::Question {
                    state: QuestionState::Closed,
                    ..
                }
            ));
            assert!(world.listed(&sent["task"]).await.asking.is_empty());
            let told = told(&world.lane_facts().await, lane);
            assert_eq!(
                told.last().map(String::as_str),
                Some("ended lost: Stopped when Banda restarted.")
            );
        },
    );
}

/// A Harness whose process ends loses its sub-agents at work, in its
/// turn's words, and nothing holds the machine awake for them after
/// (ADR 0103, decisions 3 and 11).
#[tokio::test]
async fn lanes_end_lost_when_their_harness_stops() {
    let root = tempfile::tempdir().unwrap();
    let working = Working::new();
    let mut count = working.count();
    let agents = Agents::new(harnesses()).counted_in(working);
    let world = World::new_with(root.path(), agents).await;
    let (sent, view) = world.lanes_end(None, "sub-agents dies", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(lane.why.as_deref(), Some("Fake stopped while it worked."));
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Failed));
    let none = count.wait_for(|count| *count == 0);
    (tokio::time::timeout(Duration::from_secs(10), none).await)
        .expect("nothing is at work")
        .unwrap();
}

/// A sub-agent at work keeps its Harness's process from going idle, after
/// its turn ended too: what it asks is still answered there (ADR 0103,
/// decision 11).
#[tokio::test]
async fn a_harness_with_a_sub_agent_at_work_is_not_let_go() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).idle_after(Duration::from_millis(100));
    let world = World::new_with(root.path(), agents).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let (question, _) = asked(&view).unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let view = world.thread(thread).await;
    assert_eq!(
        view.subagents[0].state,
        SubagentState::Asks,
        "still at work"
    );

    world.answer(question, "allow-once").await;
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Done);
    let own = world.subagent(lane).await;
    assert_eq!(
        entries(&own.items)[1..3],
        [
            "tool: pnpm vitest (Done)",
            "question: pnpm vitest (Answered)"
        ],
        "its process heard the answer"
    );
}

/// A Project removed stops its sub-agents at work, each with its own
/// cancel (ADR 0103, decision 11).
#[tokio::test]
async fn removing_a_project_stops_its_sub_agents() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let harnesses = Harnesses::new(vec![recorded_fake(&recordings)]);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    world.outlived(None, "sub-agents slow outlive").await;
    let child = child_of(root.path());
    let params = json!({ "project": world.project });
    let removed = world.kernel.call(
        world.person(),
        "projects.remove",
        None,
        Some(CommandId::new()),
        params,
    );
    removed.await.unwrap();
    let cancel = ("session/cancel".to_owned(), child);
    for _ in 0..500 {
        if sent_frames(&recordings).contains(&cancel) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no cancel for {}: {:?}", cancel.1, sent_frames(&recordings));
}

/// A Thread in No Project does not move its folder while one of its
/// sub-agents works, as while a turn runs (ADR 0103, decision 11).
#[tokio::test]
async fn a_folder_does_not_move_while_a_sub_agent_works() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let agents = Agents::new(harnesses());
    let kernel = World::open_with(root.path(), owner, agents).await;
    let person = Participant::Person(owner);
    let scratch = json!({ "scratch": true });
    let made = kernel.call(
        person,
        "projects.create",
        None,
        Some(CommandId::new()),
        scratch,
    );
    let made = made.await.unwrap();
    let project = serde_json::from_value(made["id"].clone()).unwrap();
    let world = World {
        kernel,
        owner,
        project,
        harness: "fake".to_owned(),
    };
    world.outlived(None, "sub-agents slow outlive").await;
    let to = root.path().join("Kept");
    let params = json!({ "project": project, "scratch": false, "name": "Kept", "folder": to });
    let refused = world.call_in(None, person, "projects.update", params).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(refused.message, "A sub-agent still works in this Project.");
    assert!(!to.exists());
}

/// The Person's trust in a Project changed: a process its sub-agents held
/// after their turn is let go, and they end Lost, saying why, their
/// Questions closed (ADR 0103, decisions 3 and 11).
#[tokio::test]
async fn changing_a_projects_trust_lets_go_of_a_process_its_lanes_held() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    world.until(thread, |v| asked(v).is_some()).await;
    let trust = json!({ "project": world.project, "trusted": false });
    let person = world.person();
    (world.call_in(None, person, "projects.trust", trust).await).unwrap();
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(
        lane.why.as_deref(),
        Some("Stopped when you changed the Project's trust.")
    );
    assert!(asked(&view).is_none(), "its Question closed");
    assert!(world.listed(thread).await.asking.is_empty());
}

/// A Harness's account changed: a process its sub-agents held after their
/// turn is let go, and they end Lost, saying why, their Questions closed
/// (ADR 0103, decisions 3 and 11).
#[tokio::test]
async fn changing_a_harnesss_account_lets_go_of_a_process_its_lanes_held() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let home = home.path().display().to_string();
    let harnesses = harnesses_with(&[("FAKE_AGENT_HOME", &home)]);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    world.sign_in(world.person(), "fake-browser").await.unwrap();
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    world.until(thread, |v| asked(v).is_some()).await;
    let fake = json!({ "harness": "fake" });
    (world.on_machine(world.person(), "sign_out", fake).await).unwrap();
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(
        lane.why.as_deref(),
        Some("Stopped when Fake's account changed.")
    );
    assert!(asked(&view).is_none(), "its Question closed");
    assert!(world.listed(thread).await.asking.is_empty());
}

/// A Thread handed to another Harness takes on, as it moves, the models
/// that Harness offers and the options a new Thread there starts with, not
/// its own: one that never ran there offers none until its first turn. Its
/// mode and plan stay (ADR 0078, decision 5).
#[tokio::test]
async fn a_thread_handed_to_another_harness_takes_its_models_at_once() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (thread, ran) = world.finish(None, "hello").await;
    assert!(!ran.offer.options.is_empty(), "Fake's models");
    let chosen = json!({ "mode": "supervised", "options": { "model": "smart" } });
    world.configure(&thread, chosen).await;

    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(view.offer, Offer::default(), "Other never ran: none yet");
    assert!(view.settings.options.is_empty(), "not Fake's smart");
    assert_eq!(view.settings.mode, Mode::Supervised, "its mode stays");

    // Back on Fake, it takes Fake's again.
    let switch = json!({ "thread": thread, "harness": "fake" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(view.offer.options, ran.offer.options);
}

/// A Task whose next turn holds another GitHub token has a process of its
/// own for it, so its sub-agents left at work in the one before stop, and
/// say why (#2950).
#[tokio::test]
async fn a_turn_with_another_github_token_stops_the_lanes_before_it() {
    let root = tempfile::tempdir().unwrap();
    let (world, secrets) = World::with_secrets(root.path()).await;
    // From the machine's to one of their own, then to another they keep
    // once they let go of that.
    for token in ["test-one", "test-two"] {
        let (sent, view) = world.outlived(None, "sub-agents slow outlive").await;
        let (thread, was) = (&sent["task"], view.subagents[0].id);
        if token == "test-two" {
            (banda_harnesses::github::forget_own(&secrets, world.owner).await).unwrap();
        }
        (banda_harnesses::github::keep_own(&secrets, world.owner, token).await).unwrap();
        world.finish(Some(thread), "hello").await;
        let ended =
            |v: &ThreadView| (v.subagents.iter()).any(|one| one.id == was && !one.state.works());
        let view = world.until(thread, ended).await;
        let lane = (view.subagents.iter()).find(|one| one.id == was).unwrap();
        assert_eq!(lane.state, SubagentState::Lost, "{token}");
        assert_eq!(
            lane.why.as_deref(),
            Some("Stopped: the next message works with another GitHub sign-in.")
        );
    }
}

/// A Thread moved to another account is not refused while its sub-agents
/// work: they go on where they began until its next turn starts there,
/// which stops them, then closes the old session (ADR 0103, decision 11).
#[tokio::test]
async fn a_thread_moved_to_another_account_stops_its_lanes_when_its_next_turn_starts() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (sent, _) = world.outlived(None, "sub-agents slow outlive").await;
    let (thread, child) = (&sent["task"], child_of(root.path()));
    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    let view = world.thread(thread).await;
    let was = view.subagents[0].id;
    assert_eq!(
        view.subagents[0].state,
        SubagentState::Running,
        "it goes on"
    );

    // The fake Agent reads its words in the history handed over, and
    // starts another there: only the one that began before counts.
    world.finish(Some(thread), "hello").await;
    let ended =
        |v: &ThreadView| (v.subagents.iter()).any(|one| one.id == was && !one.state.works());
    let view = world.until(thread, ended).await;
    let lane = (view.subagents.iter()).find(|one| one.id == was).unwrap();
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(
        lane.why.as_deref(),
        Some("Stopped when the Task moved to Other.")
    );
    let frames = sent_frames(&recordings);
    let root_session = frames
        .iter()
        .find(|(method, _)| method == "session/prompt")
        .map(|(_, session)| session.clone())
        .unwrap();
    let at = |frame: (&str, &str)| {
        let frame = (frame.0.to_owned(), frame.1.to_owned());
        frames.iter().position(|one| *one == frame)
    };
    let cancelled = at(("session/cancel", &child)).expect("its sub-agent stopped");
    let closed = at(("session/close", &root_session)).expect("the old session closed");
    assert!(cancelled < closed, "{frames:?}");
}

/// A Thread moved while its sub-agent asks: as its next turn starts on
/// the new account, Banda stops the sub-agent and closes the old session,
/// and tells its Harness nobody will answer, as ACP asks after a cancel.
/// The sub-agent ends Lost, and its Question closes (ADR 0103, decision
/// 11).
#[tokio::test]
async fn a_thread_moved_while_its_sub_agent_asks_stops_it_and_closes_its_question() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let (was, child) = (view.subagents[0].id, child_of(root.path()));
    let (question, _) = asked(&view).unwrap();
    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    world.finish(Some(thread), "hello").await;
    let ended =
        |v: &ThreadView| (v.subagents.iter()).any(|one| one.id == was && !one.state.works());
    let view = world.until(thread, ended).await;
    let lane = (view.subagents.iter()).find(|one| one.id == was).unwrap();
    assert_eq!(
        (lane.state, lane.why.as_deref()),
        (
            SubagentState::Lost,
            Some("Stopped when the Task moved to Other.")
        )
    );
    // The fake Agent reads its words in the history handed over, and
    // starts another there, which may ask: only the first's counts.
    let open = |item: &Item| {
        matches!(
            item.body,
            Body::Question {
                state: QuestionState::Open,
                ..
            }
        )
    };
    let its = (view.items.iter())
        .find(|item| item.id == question)
        .unwrap();
    assert!(!open(its), "its Question closed: {its:?}");
    let listed = world.listed(thread).await;
    assert!(listed.asking.iter().all(|one| one.item != question));
    let frames = sent_lines(&recordings);
    let to = |frame: &Value| frame["params"]["sessionId"].as_str().map(str::to_owned);
    let root_session = (frames.iter())
        .find(|frame| frame["method"] == "session/prompt")
        .and_then(to)
        .unwrap();
    let sent = |method: &str, session: &str| {
        (frames.iter())
            .position(|frame| frame["method"] == method && to(frame).as_deref() == Some(session))
    };
    let cancelled = sent("session/cancel", &child).expect("its sub-agent stopped");
    let closed = sent("session/close", &root_session).expect("the old session closed");
    let unanswered = (frames.iter())
        .position(|frame| frame["result"]["outcome"]["outcome"] == "cancelled")
        .expect("its Question answered Cancelled");
    assert!(cancelled < unanswered && cancelled < closed, "{frames:?}");
}

/// A Thread whose sub-agents work goes on with another account: `go_on` is
/// not refused, and the sub-agents end Lost as its turn starts there (ADR
/// 0103, decision 11).
#[tokio::test]
async fn go_on_moves_a_thread_whose_sub_agents_work() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (sent, _) = world.outlived(None, "sub-agents slow outlive").await;
    let thread = &sent["task"];
    let (_, view) = world.finish(Some(thread), "over the limit").await;
    assert_eq!(view.turns[1].state, TurnState::Failed);
    assert!(view.subagents[0].state.works());
    let was = view.subagents[0].id;
    let go_on = json!({ "turn": view.turns[1].id, "harness": "other" });
    (world.call(world.person(), "agents.go_on", go_on).await).unwrap();
    // The fake Agent reads its words in the history handed over, and
    // starts another there: only the one that began before counts.
    let ended = |v: &ThreadView| {
        v.thread.harness == "other"
            && (v.subagents.iter()).any(|one| one.id == was && !one.state.works())
    };
    let view = world.until(thread, ended).await;
    let lane = (view.subagents.iter()).find(|one| one.id == was).unwrap();
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(
        lane.why.as_deref(),
        Some("Stopped when the Task moved to Other.")
    );
}

/// A sub-agent its Harness does not let Banda stop alone gets no cancel
/// as its Thread moves: the old session closes, and it ends Lost (ADR
/// 0103, decision 11).
#[tokio::test]
async fn a_sub_agent_that_cannot_be_stopped_alone_gets_no_cancel_as_its_thread_moves() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (sent, view) = world
        .outlived(None, "sub-agents slow outlive refuses")
        .await;
    let (thread, child) = (&sent["task"], child_of(root.path()));
    let was = view.subagents[0].id;
    assert!(!view.subagents[0].can_stop);
    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    world.finish(Some(thread), "hello").await;
    let ended =
        |v: &ThreadView| (v.subagents.iter()).any(|one| one.id == was && !one.state.works());
    let view = world.until(thread, ended).await;
    let lane = (view.subagents.iter()).find(|one| one.id == was).unwrap();
    assert_eq!(
        (lane.state, lane.why.as_deref()),
        (
            SubagentState::Lost,
            Some("Stopped when the Task moved to Other.")
        )
    );
    let frames = sent_frames(&recordings);
    let root_session = (frames.iter())
        .find(|(method, _)| method == "session/prompt")
        .map(|(_, session)| session.clone())
        .unwrap();
    let heard = |method: &str, session: &str| {
        (frames.iter()).any(|(one, to)| one == method && to == session)
    };
    assert!(heard("session/close", &root_session), "{frames:?}");
    assert!(!heard("session/cancel", &child), "{frames:?}");
}

/// A sub-agent that ended gets no cancel as its Thread moves, though its
/// Harness would let Banda stop it alone: only those at work are stopped
/// (ADR 0103, decision 11).
#[tokio::test]
async fn a_sub_agent_that_ended_gets_no_cancel_as_its_thread_moves() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (sent, view) = world.lanes_end(None, "sub-agents", 1).await;
    let (thread, child) = (&sent["task"], child_of(root.path()));
    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    world.finish(Some(thread), "hello").await;
    let frames = sent_frames(&recordings);
    assert!(
        frames.iter().any(|(method, _)| method == "session/close"),
        "{frames:?}"
    );
    assert!(
        !frames
            .iter()
            .any(|frame| *frame == ("session/cancel".to_owned(), child.clone())),
        "{frames:?}"
    );
    let now = world.thread(thread).await;
    assert_eq!(now.subagents[0], view.subagents[0], "as it ended");
}

/// While a sub-agent works, after its turn too, its Thread neither forks
/// nor goes back; once it ends, it does (ADR 0103, Open questions).
#[tokio::test]
async fn while_sub_agents_work_fork_and_rewind_wait() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // In the background, the fake Agent names its replies, as forks need.
    let sent = world.send(None, "sub-agents asks outlive background").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let turn = view.turns[0].id;
    assert_eq!(view.turns[0].state, TurnState::Done);
    assert!(!view.turns[0].can.fork && !view.turns[0].can.rewind);
    let fork = json!({ "turn": turn });
    let refused = world
        .call(world.person(), "agents.fork", fork.clone())
        .await;
    assert_eq!(
        refused.unwrap_err().message,
        "The Task can be forked once its sub-agents end."
    );
    let refused = world
        .call(world.person(), "agents.rewind", fork.clone())
        .await;
    assert_eq!(
        refused.unwrap_err().message,
        "The Task can go back once its sub-agents end."
    );

    // A side chat copies no lane. The original is still there to answer.
    let side = world.side_chat(thread).await.unwrap();
    let (_, reply) = world.finish(Some(&side), "what did you read").await;
    assert!(reply.subagents.is_empty());
    assert!(last_reply(&reply).contains("Quoted question"));
    assert_eq!(asked(&world.thread(thread).await), asked(&view));

    world.answer(asked(&view).unwrap().0, "allow-once").await;
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    assert!(view.turns[0].can.fork && view.turns[0].can.rewind);
    (world.call(world.person(), "agents.fork", fork).await).unwrap();
}

/// Back to before a turn, its sub-agents go with it, nested ones too, and
/// the window's fold of the rewind agrees (ADR 0103; ADR 0027).
#[tokio::test]
async fn a_rewind_takes_the_lanes_of_its_turns_with_them() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // A named reply to go back to.
    let (thread, before) = world.finish(None, "remember apples").await;
    let (sent, view) = world
        .lanes_end(Some(&thread), "sub-agents nested edit", 2)
        .await;
    assert_eq!(view.edits.len(), 1);
    let lanes = view.subagents.clone();
    let rewind = json!({ "turn": sent["turn"] });
    (world.call(world.person(), "agents.rewind", rewind).await).unwrap();
    let view = world.thread(&thread).await;
    assert!(view.subagents.is_empty() && view.edits.is_empty());
    assert_eq!(texts(&view), texts(&before));
    for lane in &lanes {
        let params = json!({ "subagent": lane.id });
        let gone = world.call(world.person(), "agents.subagent", params).await;
        assert_eq!(gone.unwrap_err().code, Code::NotFound);
    }
    let rewound = world.facts("thread.rewound").await;
    assert_eq!(rewound.len(), 1);
    assert!(view.at >= rewound[0].seq, "the view spans the rewind");
}

/// A fork copies a Thread's sub-agents under IDs of their own, and its
/// copied Questions name the copy that asks (ADR 0103; ADR 0027).
#[tokio::test]
async fn a_fork_rewrites_who_asks_in_its_copied_questions() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // In the background, the fake Agent names its replies, as forks need.
    let sent = world.send(None, "sub-agents asks background").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    world.answer(asked(&view).unwrap().0, "allow-once").await;
    let view = world
        .until(thread, |v| !ongoing(v, &sent["turn"]) && lanes_ended(v, 1))
        .await;
    let fork = json!({ "turn": sent["turn"] });
    let forked = (world.call(world.person(), "agents.fork", fork).await).unwrap();
    let copy = world.thread(&forked["thread"]).await;
    assert_eq!(copy.subagents.len(), 1);
    let lane = &copy.subagents[0];
    assert_ne!(lane.id, view.subagents[0].id);
    let asks: Vec<_> = (copy.items.iter())
        .filter_map(|item| match &item.body {
            Body::Question { sub, .. } => Some(*sub),
            _ => None,
        })
        .collect();
    assert_eq!(asks, [Some(lane.id)]);
    let own = world.subagent(lane).await;
    assert!(
        (own.items.iter()).any(|item| matches!(item.body, Body::Question { .. })),
        "{:?}",
        entries(&own.items)
    );
}

/// A sub-agent's edit counts in the turn that started it, alike on the
/// changes card and in the Diff: the Thread's view holds the call among its
/// edits, and not among its entries (ADR 0103, decision 8).
#[tokio::test]
async fn the_threads_changes_card_and_diff_agree_on_a_sub_agents_edits() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents edit", 1).await;
    let [edit] = view.edits.as_slice() else {
        panic!("one edit: {:?}", view.edits);
    };
    assert!(matches!(
        edit.body,
        Body::Tool {
            tool: ToolKind::Edit,
            ..
        }
    ));
    assert_eq!(json!(edit.turn), sent["turn"]);
    assert!(view.items.iter().all(|item| item.id != edit.id));
    let changes = |turn: Option<&Value>| {
        let params = json!({ "thread": sent["task"], "turn": turn });
        world.call(world.person(), "agents.changes", params)
    };
    let listed = changes(None).await.unwrap();
    assert_eq!(listed["turns"][0]["turn"], sent["turn"], "{listed}");
    assert_eq!(listed["turns"][0]["n"], 1);
    let files = changes(Some(&sent["turn"])).await.unwrap();
    let path = files["files"][0]["path"].as_str().unwrap();
    assert!(Path::new(path).ends_with("src/util.ts"), "{files}");
    assert_eq!(files["files"].as_array().unwrap().len(), 1);
}

/// What a sub-agent writes after its turn moves its Thread nowhere: the
/// list's order stays; the Agent's next reply moves it (ADR 0103, decision
/// 8). Its Thread works while it does, so it is not archived until it ends
/// (decision 19).
#[tokio::test]
async fn a_sub_agents_writes_after_its_turn_move_the_thread_nowhere() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = world.outlived(None, "sub-agents outlive").await;
    let thread = &sent["task"];
    let refused = world
        .archive(world.person(), thread, true)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    let changed = world.changed(thread).await;
    let (other, _) = world.finish(None, "hello").await;
    let order = || async {
        let list = world.threads().await.threads;
        list.iter().map(|one| one.thread.id).collect::<Vec<_>>()
    };
    let before = order().await;
    world.until(thread, |v| lanes_ended(v, 1)).await;
    let listed = world.listed(thread).await;
    assert_eq!(listed.thread.updated_at, changed);
    assert!(!listed.works(), "{listed:?}");
    assert_eq!(order().await, before);

    world.finish(Some(thread), "hello again").await;
    let listed = world.listed(thread).await;
    assert!(listed.thread.updated_at > changed);
    assert!(world.changed(&other).await <= listed.thread.updated_at);
}

/// A Visual a sub-agent shows after its turn ended lands in its Thread,
/// in the turn that started it, and moves the Thread nowhere (ADR 0103,
/// decisions 1 and 8).
#[tokio::test]
async fn a_sub_agents_visual_lands_in_its_thread_after_the_turn_ended() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = world.outlived(None, "sub-agents slow outlive").await;
    let thread = &sent["task"];
    let changed = world.changed(thread).await;
    let agent = Participant::Agent(world.listed(thread).await.agent);
    let page = "<!doctype html><p>Hi</p>";
    let show = json!({ "html": page, "title": "A mockup", "height": 120 });
    (world.call(agent, "agents.show_visual", show).await).unwrap();
    let view = world.thread(thread).await;
    let shown = view.items.last().unwrap();
    assert!(
        matches!(shown.body, Body::Visual { .. }),
        "{:?}",
        texts(&view)
    );
    assert_eq!(
        (json!(shown.turn), shown.author),
        (sent["turn"].clone(), agent)
    );
    let row: Option<String> = (store_of(root.path()).query_row(
        "SELECT sub FROM agents_items WHERE id = ?1",
        [shown.id.to_string()],
        |row| row.get(0),
    ))
    .unwrap();
    assert_eq!(row, None, "the Task's own entry");
    assert_eq!(world.changed(thread).await, changed);
}

/// What a Thread answers another Thread's Agent is its Agent's last reply,
/// never one of its sub-agents' (ADR 0103, decision 8; ADR 0019). A smoke
/// check only: the fake's Agent always replies after its sub-agent, so it
/// passes either way. `store.rs`'s
/// `lane_rows_stay_out_of_replies_plans_and_handoff_turns` holds the rule.
#[tokio::test]
async fn an_answer_back_to_another_thread_is_the_agents_reply_not_a_sub_agents() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, asking) = world.finish(None, "hello").await;
    let (b, _) = world.finish(None, "hi there").await;
    (world.write(agent_of(&asking), Some(&b), "sub-agents").await).unwrap();
    world
        .until(&b, |v| settled(2)(v) && lanes_ended(v, 1))
        .await;
    let view = world.until(&a, settled(2)).await;
    let answer = view
        .items
        .iter()
        .find(|item| item.id == view.turns[1].message);
    let Some(Body::Message {
        text,
        answers: true,
        ..
    }) = answer.map(|item| &item.body)
    else {
        panic!("an answer: {:?}", texts(&view));
    };
    assert_eq!(text, "The sub-agents said: alpha.");
}

/// A sub-agent's words move when its Thread last stepped, at most once a
/// second, and never what its turn does (ADR 0103, decision 8; ADR 0099).
#[tokio::test]
async fn a_sub_agents_words_move_stepped_but_not_doing() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // Its process is up, so its turn's first second is its sub-agent's.
    let (thread, _) = world.finish(None, "hello").await;
    let sent = world.send(Some(&thread), "sub-agents asks form slow").await;
    let view = world.until(&thread, |v| asked(v).is_some()).await;
    let (allowed, _) = asked(&view).unwrap();
    world.answer(allowed, "allow-once").await;
    let form = |v: &ThreadView| asked(v).filter(|(item, _)| *item != allowed);
    let view = world.until(&thread, |v| form(v).is_some()).await;
    let before = world.listed(&thread).await.now;

    // A second on, they move it. That they leave it within a second is
    // `doing.rs`'s unit test: a wall clock under load cannot hold it here.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let answered = banda_kernel::now_ms();
    let values = json!({ "question_0": "Blue" });
    let params = json!({ "item": form(&view).unwrap().0, "choice": "accept", "values": values });
    (world.call(world.person(), "agents.answer", params).await).unwrap();
    let mut now = world.listed(&thread).await.now;
    for _ in 0..500 {
        if now.stepped.is_some_and(|at| at >= answered) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
        now = world.listed(&thread).await.now;
    }
    assert!(now.stepped.is_some_and(|at| at >= answered), "{now:?}");
    assert_eq!(now.doing, before.doing, "what its turn does stays its own");

    // Its turn stopped, its Harness stops it too: Stopped, with no why, as
    // nobody asked it alone (ADR 0103, decision 23).
    let stop = json!({ "turn": sent["turn"] });
    (world.call(world.person(), "agents.stop", stop).await).unwrap();
    let view = world.until(&thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(
        (lane.state, lane.why.as_deref(), lane.can_stop),
        (SubagentState::Stopped, None, false)
    );
    let told = world.told_ended(lane, 1).await;
    assert_eq!(
        told.last().map(String::as_str),
        Some("ended stopped"),
        "{told:?}"
    );
}

/// A load replays a session's sub-agents before Banda hears its lanes:
/// nothing is written, and the child its Harness takes up later goes on
/// in its lane. Codex names a sub-agent's session after its parent's and
/// its number, so the second the loaded session starts is the one it
/// started before (ADR 0103, decision 7).
#[test]
fn a_load_that_replays_sub_agents_writes_nothing_and_a_later_update_goes_on_in_its_lane() {
    let (root, sessions) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let kept = sessions.path().to_str().unwrap().to_owned();
    let agents = || {
        let env = [
            ("FAKE_AGENT_NO_RESUME", "1"),
            ("FAKE_AGENT_SESSIONS", kept.as_str()),
        ];
        Agents::new(harnesses_with(&env))
    };
    across_a_restart(
        root.path(),
        agents,
        async |world| {
            let (sent, view) = world.lanes_end(None, "sub-agents codex load", 1).await;
            (sent["task"].clone(), view.subagents[0].clone())
        },
        async |world, (thread, was)| {
            let (_, view) = world
                .lanes_end(Some(&thread), "sub-agents codex three", 3)
                .await;
            let ids: Vec<_> = view.subagents.iter().map(|lane| lane.id).collect();
            assert!(ids.contains(&was.id), "{ids:?}");
            let anchors = (texts(&view).into_iter())
                .filter(|line| line.starts_with("sub-agent: "))
                .count();
            assert_eq!(anchors, 3, "one each");
            assert_eq!(world.facts("subagent.started").await.len(), 3);
            assert_eq!(
                world.told_ended(&was, 2).await,
                [
                    "started",
                    "changed model=6 Luna",
                    "changed can_stop=true",
                    "ended done",
                    "changed state=running",
                    "changed can_stop=true",
                    "ended done",
                ]
            );
            let lane = view
                .subagents
                .iter()
                .find(|lane| lane.id == was.id)
                .unwrap();
            assert_eq!((lane.turn, lane.state), (was.turn, SubagentState::Done));
            let own = world.subagent(lane).await;
            let replies = (entries(&own.items).into_iter())
                .filter(|line| line == "message: alpha")
                .count();
            assert_eq!(
                replies,
                2,
                "none from the replay: {:?}",
                entries(&own.items)
            );
        },
    );
}

/// Two sub-agents of one Thread whose calls have the same IDs, as a new
/// process numbers them again, keep each its own (ADR 0103, decision 8).
#[tokio::test]
async fn two_lanes_with_the_same_call_id_keep_their_own_calls() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).idle_after(Duration::from_millis(100));
    let world = World::new_with(root.path(), agents).await;
    let (sent, first) = world.lanes_end(None, "sub-agents", 1).await;
    let thread = &sent["task"];
    let before = world.subagent(&first.subagents[0]).await;
    // Its process is let go, and the next starts its numbers again.
    tokio::time::sleep(Duration::from_millis(600)).await;
    let (_, view) = world.lanes_end(Some(thread), "sub-agents three", 4).await;
    let (one, two) = (&view.subagents[0], &view.subagents[2]);
    assert_eq!(
        (one.title.as_str(), two.title.as_str()),
        ("Read a.txt one line", "Read a.txt one line")
    );
    let (mine, theirs) = (world.subagent(one).await, world.subagent(two).await);
    assert_eq!(mine.items, before.items, "the first keeps its own");
    assert_eq!(
        entries(&theirs.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
    assert_ne!(mine.items[0].id, theirs.items[0].id);
    // Their child sessions, `child-<process>-<n>`, prove the IDs met: the
    // same number, from two processes.
    let numbered = |lane: &Subagent| {
        let evidence = evidence_of(root.path(), lane.id);
        let (process, n) = evidence
            .trim_start_matches("child-")
            .split_once('-')
            .unwrap();
        (process.to_owned(), n.to_owned())
    };
    let (first, second) = (numbered(one), numbered(two));
    assert_eq!(first.1, second.1, "the same call IDs");
    assert_ne!(first.0, second.0, "from another process");
}
