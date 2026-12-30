//! A turn Banda opened that a usage limit stopped (#5609): it goes on as the
//! limit resets, once, or as its Person sends it on, and else the next one
//! is told of it.

use super::*;
use banda_agents::model::{Calls, ListedThread, Stand};

/// What goes before the news of a turn that goes on.
const GO_ON: &str = "message: You said: A usage limit stopped your last turn. Go on from where \
     it stood, and do nothing again that it did. It began with this:\n\nUpdate on #7";

/// What the next news says of one that nothing went on with.
const STOPPED: &str = "A usage limit stopped your turn before this one";

/// A Task that waits on a pull request, whose Harness is at its limit, as
/// the file says `how`.
async fn at_its_limit(world: &World, how: &str) -> Value {
    let (thread, _) = world.finish(None, "hello").await;
    let waits = json!({ "subject": PULL, "thread": thread, "waits": true });
    (world.call(world.person(), "pulls.say", waits).await).unwrap();
    limits(world, Some(how)).await;
    thread
}

const PULL: &str = "https://github.com/acme/app/pull/7";

/// News of it, on which Banda opens a turn.
async fn news(world: &World, text: &str) {
    let news = json!({ "subject": PULL, "notice": format!("Update on #7: {text}") });
    (world.call(world.person(), "pulls.say", news).await).unwrap();
}

/// Puts the Harness at its limit, as `how` says, or lets it go on.
async fn limits(world: &World, how: Option<&str>) {
    let file = world.folder().await.join("over-limit");
    match how {
        Some(how) => std::fs::write(file, how).unwrap(),
        None => std::fs::remove_file(file).unwrap(),
    }
}

/// Has the turn at its limit `on cue` fail now, and none after it. The limit
/// stays until then: a turn runs before its Harness has read it (#5804).
async fn cue(world: &World) {
    std::fs::write(world.folder().await.join("cue"), "").unwrap();
}

/// `thread` once its turn `turns` failed, and how it is listed.
async fn stopped(world: &World, thread: &Value, turns: usize) -> (ThreadView, ListedThread) {
    let failed = |v: &ThreadView| {
        v.turns.len() == turns && v.turns.last().unwrap().state == TurnState::Failed
    };
    let view = world.until(thread, failed).await;
    by_limit(view.turns.last().unwrap().failure);
    (view, world.listed(thread).await)
}

/// A usage limit is the `failure` of a turn.
fn by_limit(failure: Option<Failure>) {
    let limit = matches!(failure, Some(Failure::UsageLimit { .. }));
    assert!(limit, "it failed otherwise: {failure:?}");
}

/// `thread` calls its Person as failed.
async fn calls_as_failed(world: &World, thread: &Value) {
    calls(world, thread, Some(Calls::Failed)).await;
}

/// Where `thread` stands once it calls its Person for `what`, at rest: the
/// engine says it after the turn's end.
async fn calls(world: &World, thread: &Value, what: Option<Calls>) -> Stand {
    for _ in 0..500 {
        let stands = world.listed(thread).await.stands.unwrap();
        if stands.stand != Stand::Working && stands.calls == what {
            return stands.stand;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("it calls for: {:?}", world.listed(thread).await.stands);
}

#[tokio::test]
async fn a_turn_banda_opened_goes_on_once_as_its_limit_resets() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (other, view) = world.finish(None, "hi").await;
    let thread = at_its_limit(&world, "soon, at work").await;
    let wait = json!({ "thread": thread });
    (world.call(agent_of(&view), "agents.wait", wait).await).unwrap();
    news(&world, "it merged.").await;

    // It is put off till the reset, and calls no one.
    let (view, listed) = stopped(&world, &thread, 2).await;
    let turn = &view.turns[1];
    let Some(Failure::UsageLimit { until, .. }) = turn.failure else {
        unreachable!()
    };
    let later = listed.later.as_ref().unwrap();
    assert_eq!((later.resume, later.until), (Some(turn.id), until));
    assert_eq!(later.woke, None);
    assert_eq!(calls(&world, &thread, None).await, Stand::Later);
    assert!(turn.can.retry, "its Person may send it on before");
    // A Task that waits for its end is told that it is none yet.
    let told = |v: &ThreadView| {
        agent_reads(v)
            .iter()
            .any(|said| said.contains("goes on by itself"))
    };
    world.until(&other, told).await;

    limits(&world, None).await;
    let view = world.until(&thread, settled(3)).await;
    let again = &view.turns[2];
    assert_eq!(again.state, TurnState::Done);
    assert_eq!(again.message, view.turns[1].message, "of the same news");
    assert!(!again.by_person);
    let reply = last_reply(&view);
    assert!(reply.starts_with(GO_ON), "{reply}");
    assert!(reply.contains("This is Banda's message"), "{reply}");
    let later = world.later_of(&thread).await.unwrap();
    assert_eq!(later.resume, None);
    assert_eq!(
        later.woke.map(|woke| woke.by),
        Some(Wake::Woken),
        "the turn has its own word to say"
    );
}

/// One turn more for a moment, not one at each reset; and what its Person
/// sent on goes on at once.
#[tokio::test]
async fn one_stopped_again_is_its_persons() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let thread = at_its_limit(&world, "soon").await;
    news(&world, "it merged.").await;
    stopped(&world, &thread, 2).await;
    let (view, listed) = stopped(&world, &thread, 3).await;
    calls_as_failed(&world, &thread).await;
    assert!(listed.later.unwrap().woke.is_some());
    assert!(!view.turns[1].can.retry, "it went again already");

    limits(&world, None).await;
    let retry = json!({ "turn": view.turns[2].id });
    (world.call(world.person(), "agents.retry", retry).await).unwrap();
    let view = world.until(&thread, settled(4)).await;
    let reply = last_reply(&view);
    assert!(reply.starts_with(GO_ON), "{reply}");
}

#[tokio::test]
async fn one_whose_reset_is_not_known_is_its_persons_to_send_on() {
    let root = tempfile::tempdir().unwrap();
    let other = Harness {
        id: "other".into(),
        name: "Other".into(),
        ..fake_with(&[])
    };
    let agents = Agents::new(Harnesses::new(vec![fake_with(&[]), other]));
    let world = World::new_with(root.path(), agents).await;
    let thread = at_its_limit(&world, "no time").await;
    news(&world, "it merged.").await;
    let (view, listed) = stopped(&world, &thread, 2).await;
    calls_as_failed(&world, &thread).await;
    assert!(listed.later.is_none());

    // On another account, which holds nothing of the turn.
    limits(&world, None).await;
    let go_on = json!({ "turn": view.turns[1].id, "harness": "other" });
    (world.call(world.person(), "agents.go_on", go_on).await).unwrap();
    let view = world.until(&thread, settled(3)).await;
    assert_eq!(view.turns[2].harness.as_deref(), Some("other"));
    let reply = last_reply(&view);
    assert!(
        reply.contains("A usage limit stopped your last turn"),
        "{reply}"
    );
    assert!(reply.contains("Update on #7: it merged."), "{reply}");
}

/// A time that comes before the reset is told of the turn before it.
#[tokio::test]
async fn the_next_moment_is_told_where_it_comes_before_the_reset() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    limits(&world, Some("")).await;
    let every = json!({ "every": "0.1m" });
    (world.call(agent_of(&view), "agents.wait", every).await).unwrap();
    let (_, listed) = stopped(&world, &thread, 2).await;
    calls_as_failed(&world, &thread).await;
    assert!(listed.later.is_none());

    limits(&world, None).await;
    let view = world.until(&thread, settled(3)).await;
    let reply = last_reply(&view);
    assert!(reply.contains(STOPPED), "{reply}");
    // The one after that is told nothing of it.
    let view = world.until(&thread, settled(4)).await;
    assert!(!last_reply(&view).contains(STOPPED));
}

/// The end of what its Task waited on is no turn: it goes on all the same.
#[tokio::test]
async fn it_goes_on_though_what_it_waited_on_ended() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let thread = at_its_limit(&world, "soon").await;
    news(&world, "it was approved.").await;
    stopped(&world, &thread, 2).await;
    let ends = json!({ "subject": PULL, "thread": thread, "waits": false });
    (world.call(world.person(), "pulls.say", ends).await).unwrap();
    limits(&world, None).await;
    let view = world.until(&thread, settled(3)).await;
    let reply = last_reply(&view);
    assert!(reply.starts_with(GO_ON), "{reply}");
    assert_eq!(world.woke(&thread).await, Some(Wake::Woken));
}

/// A Task that asks its Person calls them on, and is not put off.
#[tokio::test]
async fn one_that_asks_its_person_calls_them_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let thread = at_its_limit(&world, "").await;
    let agent = agent_of(&world.thread(&thread).await);
    let asks = json!({
        "title": "Which layout?",
        "about": "Both are built.",
        "choices": [{ "name": "Two plans" }, { "name": "Three columns" }],
    });
    (world.call(agent, "agents.ask", asks).await).unwrap();
    news(&world, "a check failed.").await;
    let (_, listed) = stopped(&world, &thread, 2).await;
    assert!(listed.later.is_none());
    calls(&world, &thread, Some(Calls::Asking)).await;
}

/// Nor is one a step of whose Plan waits for its Person: it calls them.
#[tokio::test]
async fn one_whose_plan_waits_for_its_person_calls_them() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let thread = at_its_limit(&world, "on cue").await;
    news(&world, "a check failed.").await;
    let view = world.until(&thread, |v| runs(v, 2)).await;
    let step = json!({ "text": "Release", "state": "waits", "needs": "Approve it" });
    let plan = json!({ "steps": [step] });
    (world.call(agent_of(&view), "agents.plan", plan).await).unwrap();
    cue(&world).await;
    let (_, listed) = stopped(&world, &thread, 2).await;
    assert!(listed.later.is_none());
    calls_as_failed(&world, &thread).await;
}

/// One its Person wrote into puts nothing off: they wait for its answer, so
/// it calls them.
#[tokio::test]
async fn one_its_person_wrote_into_calls_them() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // Its Agent read their word before the limit stopped it.
    let thread = at_its_limit(&world, "on word").await;
    news(&world, "a check failed.").await;
    world.until(&thread, |v| runs(v, 2)).await;
    world.steer(&thread, "fix the README too").await;
    let (view, listed) = stopped(&world, &thread, 2).await;
    assert!(view.turns[1].can.retry, "theirs to send on");
    assert!(listed.later.is_none());
    calls_as_failed(&world, &thread).await;
}

/// A Task its Agent put off is no one's to keep: it goes on at the reset.
#[tokio::test]
async fn its_agents_own_later_gives_way() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let thread = at_its_limit(&world, "on cue").await;
    news(&world, "a check failed.").await;
    let view = world.until(&thread, |v| runs(v, 2)).await;
    let far = banda_kernel::now_ms() + 90 * 60_000;
    (world.later(agent_of(&view), &thread, Some(far)).await).unwrap();
    cue(&world).await;
    let (view, listed) = stopped(&world, &thread, 2).await;
    let later = listed.later.unwrap();
    assert_eq!(later.resume, Some(view.turns[1].id));
    assert_ne!(later.until, Some(far));
}

/// News that waited behind the turn a limit stopped starts at once, and is
/// told of it too.
#[tokio::test]
async fn news_behind_it_is_told_of_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let thread = at_its_limit(&world, "on cue").await;
    news(&world, "a check failed.").await;
    world.until(&thread, |v| runs(v, 2)).await;
    news(&world, "it was approved.").await;
    cue(&world).await;
    let view = world.until(&thread, settled(3)).await;
    by_limit(view.turns[1].failure);
    let reply = last_reply(&view);
    assert!(reply.contains("it was approved."), "{reply}");
    assert!(reply.contains(STOPPED), "{reply}");
}

/// Whether the turn `turns`, the last of `view`, runs.
fn runs(view: &ThreadView, turns: usize) -> bool {
    view.turns.len() == turns && view.turns[turns - 1].state == TurnState::Running
}

/// What comes first ends it: other news, whose turn is told; its Person's
/// own word; the Archive.
#[tokio::test]
async fn it_goes_on_no_more_once_another_turn_came() {
    for how in ["news", "word", "archive"] {
        let root = tempfile::tempdir().unwrap();
        let world = World::new(root.path()).await;
        let thread = at_its_limit(&world, "").await;
        news(&world, "a check failed.").await;
        let (_, listed) = stopped(&world, &thread, 2).await;
        assert!(listed.later.unwrap().resume.is_some(), "{how}");
        limits(&world, None).await;
        match how {
            "news" => {
                news(&world, "it merged.").await;
                let view = world.until(&thread, settled(3)).await;
                let reply = last_reply(&view);
                assert!(reply.contains("it merged."), "{reply}");
                assert!(reply.contains(STOPPED), "{reply}");
                assert_eq!(world.woke(&thread).await, Some(Wake::Woken));
            }
            "word" => {
                world.finish(Some(&thread), "leave it").await;
                assert_eq!(world.woke(&thread).await, Some(Wake::Message));
                // The next news is told of it all the same.
                news(&world, "it merged.").await;
                let view = world.until(&thread, settled(4)).await;
                let reply = last_reply(&view);
                assert!(reply.contains(STOPPED), "{reply}");
            }
            _ => {
                world.archive(world.person(), &thread, true).await.unwrap();
                world.archive(world.person(), &thread, false).await.unwrap();
            }
        }
        let later = world.later_of(&thread).await;
        assert!(
            later.is_none_or(|later| later.resume.is_none() || later.woke.is_some()),
            "{how}"
        );
    }
}

/// A Task its Person put off themselves stays theirs: the failure wakes it.
#[tokio::test]
async fn its_persons_own_later_is_not_replaced() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let thread = at_its_limit(&world, "").await;
    let until = banda_kernel::now_ms() + 90 * 60_000;
    let later = json!({ "thread": thread, "until": until });
    (world.call(world.person(), "agents.later", later).await).unwrap();
    news(&world, "a check failed.").await;
    let (_, listed) = stopped(&world, &thread, 2).await;
    calls_as_failed(&world, &thread).await;
    let later = listed.later.unwrap();
    assert_eq!((later.until, later.resume), (Some(until), None));
    assert_eq!(later.woke.map(|woke| woke.by), Some(Wake::Failure));
}
