//! What a removed member had waiting does not begin where ending it fails
//! (#5369).

use super::*;

/// Has a store end no turn, as one that is full, and what mends it.
const FULL: &str = "CREATE TRIGGER none_ends BEFORE UPDATE OF state ON agents_turns
     WHEN NEW.state = 'stopped' BEGIN SELECT RAISE(ABORT, 'full'); END;";
const MENDED: &str = "DROP TRIGGER none_ends;";

/// A Project under `root`, closed, which had nothing of `ann`'s, a member.
pub fn with_none_of_hers(root: &Path, ann: PersonId) -> (PersonId, ProjectId) {
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    roles::write_role(&root.join(".machine"), owner, ann, json!("member"));
    (owner, project)
}

/// A Project under `root`, closed, where a turn of `ann`'s, a member, was cut,
/// a message of hers waits behind it, and her Agent waits for a time.
pub fn with_hers_waiting(root: &Path, ann: PersonId) -> (PersonId, ProjectId, Value, Value) {
    let (owner, project) = with_none_of_hers(root, ann);
    let first = tokio::runtime::Runtime::new().unwrap();
    let (cut, waits) = first.block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let hers = Participant::Person(ann);
        let began = world.write(hers, None, "hello").await.unwrap();
        world.ended(&began).await;
        let wait = json!({ "after": "0.05m", "to": "look again" });
        let waits = world.by_its_agent(&began["task"], "agents.wait", wait);
        waits.await.unwrap();
        let cut = world.write(hers, Some(&began["task"]), "wait here").await;
        let cut = cut.unwrap();
        let works = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
        world.until(&cut["task"], works).await;
        let waits = world.write(hers, Some(&cut["task"]), "then this").await;
        (cut, waits.unwrap())
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    (owner, project, cut, waits)
}

/// Ann is removed, and a member again, with the engine not up.
pub fn removed_and_back(root: &Path, owner: PersonId, ann: PersonId) {
    removed_and_back_at(root, owner, ann, banda_kernel::now_ms());
}

/// The same, both said at that time, as by a clock that was set since.
pub fn removed_and_back_at(root: &Path, owner: PersonId, ann: PersonId, at: i64) {
    for role in [Value::Null, json!("member")] {
        roles::write_member_at(&root.join(".machine"), owner, ann, (role, at), None);
    }
}

/// What a member had waiting before they were removed, and are one again,
/// cannot be ended as the Project opens: it does not begin, their time that
/// comes meanwhile neither, and what they write is refused, as nothing would
/// tell it from that. Another's goes on. Once it can be, theirs from before
/// has ended and what they write is done.
#[test]
fn what_a_store_that_is_full_does_not_end_does_not_begin() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let (owner, project, cut, waits) = with_hers_waiting(root, ann);
    removed_and_back(root, owner, ann);
    store_of(root).execute_batch(FULL).unwrap();

    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let hers = Participant::Person(ann);
        world.write(hers, None, "hers, since").await.unwrap_err();
        world.finish(None, "the owner's").await;
        // Her time comes, three seconds after it was set.
        tokio::time::sleep(Duration::from_secs(4)).await;
        let view = world.thread(&cut["task"]).await;
        for turn in view
            .turns
            .iter()
            .filter(|turn| turn.state != TurnState::Done)
        {
            assert_eq!(turn.state, TurnState::Queued, "{:?}", texts(&view));
        }

        store_of(root).execute_batch(MENDED).unwrap();
        let sent = world.write(hers, Some(&cut["task"]), "I am back").await;
        let sent = sent.unwrap();
        let view = world.ended(&sent).await;
        assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
        for over in [&cut, &waits] {
            assert_eq!(state(&view, &over["turn"]), Some(TurnState::Stopped));
        }
        let states = view.turns.iter().map(|turn| turn.state);
        let done = states.filter(|state| *state == TurnState::Done).count();
        assert_eq!(done, 2, "{:?}", texts(&view));
    });
}

/// A message of theirs held for a yes that does not read, as one a newer
/// engine kept, cannot be ended, nor what else they had with it. So each turn
/// of theirs ends as it would start, their Agent goes on with nothing, and what
/// they write is refused until it can be read. Another's goes on.
#[test]
fn what_does_not_read_and_so_does_not_end_does_not_begin() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let (owner, project, cut, waits) = with_hers_waiting(root, ann);
    removed_and_back(root, owner, ann);
    let held = "INSERT INTO agents_held (item, thread, held, at, person)
                VALUES (?1, ?2, '{', 1, ?3)";
    let held = store_of(root).execute(
        held,
        rusqlite::params![ItemId::new(), cut["task"].as_str(), ann],
    );
    held.unwrap();

    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let hers = Participant::Person(ann);
        let sent = world.write(hers, Some(&cut["task"]), "hers, since").await;
        sent.unwrap_err();
        world.finish(None, "the owner's").await;
        let view = world.ended(&waits).await;
        for over in [&cut, &waits] {
            assert_eq!(state(&view, &over["turn"]), Some(TurnState::Stopped));
        }
        // Her time comes, three seconds after it was set, and opens none.
        world.until_waits(&cut["task"], 0).await;
        let view = world.until(&cut["task"], settled(4)).await;
        let last = view.turns.last().unwrap();
        assert_eq!(last.state, TurnState::Stopped, "{:?}", texts(&view));

        let read = store_of(root).execute("DELETE FROM agents_held", []);
        assert_eq!(read.unwrap(), 1);
        let sent = world.write(hers, Some(&cut["task"]), "I am back").await;
        let sent = sent.unwrap();
        let view = world.ended(&sent).await;
        assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    });
}

/// One is removed while the Project is open, and what they had waiting cannot
/// be ended: it does not begin as the queue goes on, and ends once it can.
/// Another's goes on meanwhile.
#[test]
fn what_a_removal_does_not_end_in_an_open_project_does_not_begin() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let (owner, project) = with_none_of_hers(root, ann);
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let theirs = world.waiting(None).await;
        let task = &theirs["task"];
        let hers = world.write(Participant::Person(ann), Some(task), "hers");
        let hers = hers.await.unwrap();
        world.on_turn("agents.stop", &theirs["turn"]).await.unwrap();
        world.until(task, |v| v.held).await;

        store_of(root).execute_batch(FULL).unwrap();
        world.removes(ann).await;
        world.finish(None, "the owner's").await;
        let resume = json!({ "thread": task });
        (world.call(world.person(), "agents.resume", resume).await).unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
        let view = world.thread(task).await;
        assert_eq!(state(&view, &hers["turn"]), Some(TurnState::Queued));

        store_of(root).execute_batch(MENDED).unwrap();
        let stopped = |v: &ThreadView| state(v, &hers["turn"]) == Some(TurnState::Stopped);
        world.until(task, stopped).await;
    });
}

/// What one sent since they are a member again goes on however often the
/// Project opens after: a removal ends what was sent before it, once.
#[test]
fn what_was_sent_since_goes_on_as_the_project_opens_again() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let (owner, project, cut, waits) = with_hers_waiting(root, ann);
    removed_and_back(root, owner, ann);
    let hers = Participant::Person(ann);
    let second = tokio::runtime::Runtime::new().unwrap();
    let (theirs, since) = second.block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let view = world.thread(&cut["task"]).await;
        assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Stopped));
        let theirs = world.waiting(None).await;
        let since = world
            .write(hers, Some(&theirs["task"]), "hers, since")
            .await;
        world.on_turn("agents.stop", &theirs["turn"]).await.unwrap();
        world.until(&theirs["task"], |v| v.held).await;
        (theirs, since.unwrap())
    });
    second.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let resume = json!({ "thread": theirs["task"] });
        (world.call(world.person(), "agents.resume", resume).await).unwrap();
        let view = world.ended(&since).await;
        assert_eq!(state(&view, &since["turn"]), Some(TurnState::Done));
    });
}
