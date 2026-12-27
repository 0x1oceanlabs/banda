use super::older_tasks::{as_before_words_were_kept, log_read};
use super::*;

/// What a Task says once messages of a removed member that waited in it
/// ended, once other work for them did, what it adds where nobody else goes
/// on with it, and what an Arc of theirs says.
const UNSENT: &str = "Messages here were not sent to the Agent: the person who wrote them was \
     removed from this machine.";

const STOPPED: &str = "What the Agent still had to do here was stopped: the person it was for was \
     removed from this machine.";

const GO_ON: &str = " To go on with this Task, write to it.";

const ARC_WAITS: &str = "The person this Arc belongs to is no longer a member of this machine, so \
     its Agent starts no work. Everything in the Arc is kept.";

impl World {
    /// `task`'s Agent calls `method` by the pass of its Task, as from its
    /// shell: judged by whom it works for.
    pub(super) async fn by_its_agent(
        &self,
        task: &Value,
        method: &str,
        params: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        let agent = agent_of(&self.thread(task).await);
        self.in_task(agent, task, method, params).await
    }

    /// `agent` calls `method` by the pass of its Task, `task`.
    pub(super) async fn in_task(
        &self,
        agent: Participant,
        task: &Value,
        method: &str,
        params: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        let passed = Caller {
            only: Some(self.project),
            subject: Some(task.as_str().unwrap().parse().unwrap()),
            ..Caller::from(agent)
        };
        let command = Some(CommandId::new());
        (self.kernel)
            .call(passed, method, Some(self.project), command, params)
            .await
    }
}

/// Once a member is removed, what they had waiting ends: a message that
/// waited, in their Task and in another's, one they changed, a time their
/// Agent waited for, what it goes on with by itself, and a turn a restart
/// cut. No turn starts for them; their messages stay, no queue is held,
/// and what is another's goes on. So it is where the engine ends between
/// the removal and that. A Person this machine never had, as in a
/// Project from another, has theirs start as ever.
#[test]
fn a_member_who_was_removed_has_no_turn_start_for_them() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        world.finish(None, "mine").await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    let (ann, bob) = (PersonId::new(), PersonId::new());
    for person in [ann, bob] {
        roles::write_role(&root.join(".machine"), owner, person, json!("member"));
    }

    let second = runtime();
    let (hers, waiting, cut) = second.block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let hers = Participant::Person(ann);
        let send = async |who, task: Option<&Value>, text: &str| {
            world.write(who, task, text).await.unwrap()
        };
        // One of hers goes on by itself, once a command of its Agent's ends.
        let own = send(hers, None, "background on cue").await;
        world.ended(&own).await;
        // One of the owner's, whose turn takes a message as it runs. Its
        // Agent asked a Task of hers, whose answer waits there: it is the
        // owner's, as the question was. It is called by words that have the
        // fake Agent it asks wait for none.
        let (takes, _) = world.finish(None, "mine too").await;
        let takes = world.waiting(Some(&takes)).await;
        let asked = send(hers, None, "hello from her").await;
        world.ended(&asked).await;
        let asker = agent_of(&world.thread(&takes["task"]).await);
        send(asker, Some(&asked["task"]), "which one?").await;
        let answers = |item: &&Item| matches!(item.body, Body::Message { answers: true, .. });
        let answer = |v: &ThreadView| v.items.iter().find(answers).map(|item| item.id);
        world.until(&takes["task"], |v| answer(v).is_some()).await;
        // One the owner put away as hers waited there, its queue held.
        let away = send(world.person(), None, "wait here").await;
        let works = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
        world.until(&away["task"], works).await;
        let away_waits = send(hers, Some(&away["task"]), "and this").await["turn"].clone();
        // Beside it one that a Task of hers asks, which is put away too.
        let asks = send(hers, None, "hello there").await;
        let hers_asks = agent_of(&world.ended(&asks).await);
        let away_asked = send(hers_asks, Some(&away["task"]), "which one?").await["turn"].clone();
        let put_away = world.archive(world.person(), &asks["task"], true).await;
        put_away.unwrap();
        (world.on_turn("agents.stop", &away["turn"]).await).unwrap();
        let stands = |v: &ThreadView| v.held && state(v, &away["turn"]) == Some(TurnState::Stopped);
        world.until(&away["task"], stands).await;
        let put_away = world.archive(world.person(), &away["task"], true).await;
        put_away.unwrap();
        // Another of hers works, has a message after that, and waits for a time.
        let greeted = send(hers, None, "hello").await;
        world.ended(&greeted).await;
        let task = greeted["task"].clone();
        // Both turns that run last until the test lets go of them: she goes
        // while they do, however slow the machine is (#5659).
        let runs = send(hers, Some(&task), "pages 1").await["turn"].clone();
        let waiting = send(hers, Some(&task), "then this").await["turn"].clone();
        // So does the owner's: hers, and one she changed, before theirs.
        let mine = send(world.person(), None, "wait here, mine").await["task"].clone();
        let passed = send(hers, Some(&mine), "a word of hers").await["turn"].clone();
        let changed = send(world.person(), Some(&mine), "as I say").await["turn"].clone();
        let edit = json!({ "turn": changed, "text": "as she says" });
        world.call(hers, "agents.edit", edit).await.unwrap();
        // It is hers since.
        let whose = "SELECT person FROM agents_turns WHERE id = ?1";
        let whose = store_of(root).query_row(whose, [changed.as_str().unwrap()], |row| {
            row.get::<_, Option<String>>(0)
        });
        assert_eq!(whose.unwrap(), Some(ann.to_string()));
        let last = send(world.person(), Some(&mine), "mine again").await["turn"].clone();
        let now = send(hers, Some(&takes["task"]), "now, says she").await["turn"].clone();
        // And a message of each to a machine that is away.
        for (id, person) in [("hers", ann), ("his", bob)] {
            let waits = store_of(root).execute(
                "INSERT INTO agents_queued (id, key, person) VALUES (?1, ?1, ?2)",
                [id, &person.to_string()],
            );
            assert_eq!(waits.unwrap(), 1);
        }
        // And a turn of hers is to go again tomorrow, as he put it off.
        let tomorrow = json!({
            "at": 1, "by": Participant::Person(bob), "until": 9_000_000_000_000_000_i64, "resume": greeted["turn"],
        });
        let put_off = store_of(root).execute(
            "INSERT OR REPLACE INTO agents_views (thread, person, later) VALUES (?1, ?2, ?3)",
            [task.as_str().unwrap(), &bob.to_string(), &tomorrow.to_string()],
        );
        assert_eq!(put_off.unwrap(), 1);
        let wait = json!({ "after": "1h", "to": "look again" });
        (world.by_its_agent(&task, "agents.wait", wait).await).unwrap();
        world.removes(ann).await;

        // Each of hers ends as she goes, and says so once.
        let ended = |of: Value| move |v: &ThreadView| state(v, &of) == Some(TurnState::Stopped);
        for (task, of) in [(&task, &waiting), (&mine, &passed), (&mine, &changed)] {
            let view = world.until(task, ended(of.clone())).await;
            assert!(!view.held && says(&view, UNSENT) == 1, "{:?}", texts(&view));
            // The owner goes on with theirs.
            let go_on = if task == &mine { "" } else { GO_ON };
            assert!(notices(&view).contains(&format!("{UNSENT}{go_on}")));
        }
        assert_eq!(says(&world.thread(&task).await, STOPPED), 1, "its wait");
        let stopped = "SELECT GROUP_CONCAT(id) FROM agents_queued WHERE stopped";
        let stopped = store_of(root).query_row(stopped, [], |row| row.get::<_, String>(0));
        assert_eq!(stopped.unwrap(), "hers");
        let resumes = "SELECT COUNT(*) FROM agents_views WHERE json_extract(later, '$.resume')";
        let resumes = store_of(root).query_row(resumes, [], |row| row.get::<_, i64>(0));
        assert_eq!(resumes.unwrap(), 0);
        world.until(&takes["task"], ended(now.clone())).await;
        assert!(world.on_turn("agents.steer", &now).await.is_err());
        world.until(&away["task"], ended(away_waits)).await;
        assert!(world.listed(&away["task"]).await.archived.is_some());
        // No answer goes back to her, which would take that one out.
        world.until(&away["task"], ended(away_asked)).await;
        assert!(world.listed(&asks["task"]).await.archived.is_some());
        assert_eq!(world.thread(&asks["task"]).await.turns.len(), 1);
        assert!(world.listed(&task).await.waits.is_empty());
        // Her time is let go of: nothing of it is left to come.
        let time = "SELECT COUNT(*) FROM agents_waits WHERE thread = ?1";
        let time = store_of(root).query_row(time, [task.as_str().unwrap()], |row| {
            row.get::<_, i64>(0)
        });
        assert_eq!(time.unwrap(), 0);
        // Her turn that ran as she went ends as it would.
        let done = |of: Value| move |v: &ThreadView| state(v, &of) == Some(TurnState::Done);
        std::fs::write(world.folder().await.join("go"), "").unwrap();
        world.until(&task, done(runs)).await;

        // What is the owner's goes on: the answer their Agent asked for,
        // though her Task gave it, and what they wrote after hers.
        world.steer(&takes["task"], "mine").await;
        let view = world.until(&takes["task"], settled(4)).await;
        assert_eq!(state(&view, &takes["turn"]), Some(TurnState::Done));
        // After Banda's line on hers, which its Agent reads first.
        let steered = |text: &String| text.starts_with("message: Steered: ");
        let steered = texts(&view).into_iter().find(steered).unwrap();
        assert!(steered.ends_with("mine."), "{steered}");
        let heard = (view.turns.iter()).find(|turn| Some(turn.message) == answer(&view));
        assert_eq!(heard.unwrap().state, TurnState::Done);
        world.steer(&mine, "go on").await;
        let view = world.until(&mine, done(last)).await;
        assert!(texts(&view).contains(&"message: a word of hers".to_owned()));

        // One this machine never had.
        let (theirs, _) = world.finish(None, "from elsewhere").await;
        let stranger = Participant::Person(PersonId::new());
        began_by(&store_of(root), &theirs, &stranger);
        let (_, view) = world.finish(Some(&theirs), "goes on").await;
        assert_eq!(last_reply(&view), "message: You said: goes on");

        // What hers goes on with by itself opens no turn.
        std::fs::write(world.folder().await.join("cue"), "").unwrap();
        tokio::time::sleep(Duration::from_secs(4)).await;
        let view = world.thread(&own["task"]).await;
        assert!(!view.held && view.turns.len() == 1, "{:?}", texts(&view));
        assert_eq!(says(&view, STOPPED), 1, "{:?}", texts(&view));
        assert_eq!(world.thread(&task).await.turns.len(), 3);

        // One of Bob's works as Banda stops, and one waits.
        let his = Participant::Person(bob);
        let ran = send(his, None, "wait here").await;
        let runs = |v: &ThreadView| state(v, &ran["turn"]) == Some(TurnState::Running);
        world.until(&ran["task"], runs).await;
        let next = send(his, Some(&ran["task"]), "then his").await;
        (
            task,
            waiting,
            [
                ran["turn"].clone(),
                next["turn"].clone(),
                next["task"].clone(),
            ],
        )
    });
    second.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    // He is removed, and the engine ended before it did anything about it.
    roles::write_role(&root.join(".machine"), owner, bob, Value::Null);

    runtime().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let [ran, waited, his] = cut;
        let ended = |v: &ThreadView| {
            let stopped = |turn| state(v, turn) == Some(TurnState::Stopped);
            stopped(&ran) && stopped(&waited)
        };
        let view = world.until(&his, ended).await;
        assert!(!view.held, "{:?}", texts(&view));
        assert_eq!((says(&view, UNSENT), says(&view, STOPPED)), (1, 1));
        let view = world.thread(&hers).await;
        assert_eq!(state(&view, &waiting), Some(TurnState::Stopped));
        assert_eq!(says(&view, UNSENT), 1, "said once, after a restart too");
    });
}

/// The times two members' turns set in one Task open a turn each, so that
/// one of them is removed ends hers alone. One kept before waits said whose
/// they are comes with those of whom the Task is for, in one (#5369).
#[test]
fn the_times_of_two_members_in_one_task_open_a_turn_each() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        world.finish(None, "mine").await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    let (ann, bob) = (PersonId::new(), PersonId::new());
    for person in [ann, bob] {
        roles::write_role(&root.join(".machine"), owner, person, json!("member"));
    }

    runtime().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let waits = async |task: &Value, after: &str| {
            let wait = json!({ "after": after, "to": "look again" });
            (world.by_its_agent(task, "agents.wait", wait).await).unwrap();
        };
        let greeted = world.write(Participant::Person(ann), None, "hello").await;
        let greeted = greeted.unwrap();
        world.ended(&greeted).await;
        let task = &greeted["task"];
        waits(task, "1h").await;
        let his = Participant::Person(bob);
        world.write(his, Some(task), "wait here").await.unwrap();
        let works = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
        world.until(task, works).await;
        waits(task, "2h").await;
        let (mine, _) = world.finish(None, "mine too").await;
        waits(&mine, "1h").await;
        waits(&mine, "2h").await;
        // One of the owner's is as from before; and all are up, which the
        // next one set has the engine see.
        let up = store_of(root).execute_batch(&format!(
            "UPDATE agents_waits SET person = NULL WHERE rowid = (
                 SELECT MIN(rowid) FROM agents_waits WHERE thread = {mine});
             UPDATE agents_waits SET until = 1;",
            mine = mine.to_string().replace('"', "'"),
        ));
        up.unwrap();
        let (last, _) = world.finish(None, "the last").await;
        waits(&last, "1h").await;

        let in_state = |v: &ThreadView, is| {
            let turns = v.turns.iter().filter(|turn| turn.state == is);
            turns.map(|turn| json!(turn.id)).collect::<Vec<_>>()
        };
        let both = |v: &ThreadView| in_state(v, TurnState::Queued).len() == 2;
        let view = world.until(task, both).await;
        let queued = in_state(&view, TurnState::Queued);
        world.removes(ann).await;
        let hers = |v: &ThreadView| in_state(v, TurnState::Stopped) == queued[..1];
        world.until(task, hers).await;
        world.steer(task, "go on").await;
        let goes = |v: &ThreadView| state(v, &queued[1]) == Some(TurnState::Running);
        world.until(task, goes).await;

        let came = |v: &ThreadView| {
            let read = agent_reads(v).into_iter();
            let came = read.filter(|read| read.starts_with("Your time came"));
            came.collect::<Vec<_>>()
        };
        let view = world.until(&mine, |v| !came(v).is_empty()).await;
        let read = came(&view);
        let both = read[0].matches("Banda waits on it no more").count();
        assert_eq!((both, view.turns.len()), (2, 2), "{read:?}");
    });
}

/// Another member goes on with the Task of one who was removed: their
/// message runs as theirs, with their rights, and so does what that turn
/// leaves for later, a time, an answer and a Task its Agent starts (#5369).
/// Before it, the Agent does nothing for the one who left. An Arc of theirs
/// starts nothing, whoever writes in it. If they are a member again, what
/// they left does not go by itself, and what they write does. A removal
/// heard only once they are back, as in a Project that was closed, holds
/// neither their Arc nor what they sent since.
#[test]
fn another_member_goes_on_with_the_task_of_one_who_was_removed() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        world.finish(None, "mine").await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    let (ann, bob) = (PersonId::new(), PersonId::new());
    for person in [ann, bob] {
        roles::write_role(&root.join(".machine"), owner, person, json!("member"));
    }
    let person_of = |column: &str, of: &str| {
        let sql = store_of(root);
        let read = format!("SELECT person FROM {column} WHERE id = ?1");
        let person = sql.query_row(&read, [of], |row| row.get::<_, Option<String>>(0));
        person.unwrap()
    };
    let bobs = Some(bob.to_string());

    let second = runtime();
    let (task, waiting, bobs_arc) = second.block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let (hers, his) = (Participant::Person(ann), Participant::Person(bob));
        let greeted = world.write(hers, None, "hello").await.unwrap();
        world.ended(&greeted).await;
        let task = greeted["task"].clone();
        let arc = world.write(hers, None, "all of it").await.unwrap();
        world.ended(&arc).await;
        let turned = json!({ "task": arc["task"], "arc": true });
        arc_asked(&world, hers, project, turned).await.unwrap();
        let bobs_arc = world.write(his, None, "all of his").await.unwrap();
        world.ended(&bobs_arc).await;
        let turned = json!({ "task": bobs_arc["task"], "arc": true });
        arc_asked(&world, his, project, turned).await.unwrap();
        // In her turn there his Arc asks to be told of Tasks, as his own.
        let there = world.write(hers, Some(&bobs_arc["task"]), "hello").await;
        world.ended(&there.unwrap()).await;
        let asks = json!({ "tasks": "started" });
        (world
            .by_its_agent(&bobs_arc["task"], "agents.wait", asks)
            .await)
            .unwrap();
        // One more of hers, put away with a time it waits for.
        let old = world.write(hers, None, "all of the old").await.unwrap();
        world.ended(&old).await;
        let turned = json!({ "task": old["task"], "arc": true });
        arc_asked(&world, hers, project, turned).await.unwrap();
        let wait = json!({ "after": "1h", "to": "look again" });
        (world.by_its_agent(&old["task"], "agents.wait", wait).await).unwrap();
        (world.archive(hers, &old["task"], true).await).unwrap();
        // And a turn there is to go again tomorrow, which would let it go.
        let tomorrow = json!({
            "at": 1, "by": his, "until": 9_000_000_000_000_000_i64, "resume": old["turn"],
        });
        let put_off = store_of(root).execute(
            "INSERT OR REPLACE INTO agents_views (thread, person, later) VALUES (?1, ?2, ?3)",
            [
                old["task"].as_str().unwrap(),
                &bob.to_string(),
                &tomorrow.to_string(),
            ],
        );
        assert_eq!(put_off.unwrap(), 1);
        world.write(hers, Some(&task), "pages 1").await.unwrap();
        let waiting = world.write(hers, Some(&task), "then this").await.unwrap();
        world.removes(ann).await;
        let stopped = |v: &ThreadView| state(v, &waiting["turn"]) == Some(TurnState::Stopped);
        world.until(&task, stopped).await;
        std::fs::write(world.folder().await.join("go"), "").unwrap();
        world.until(&task, settled(3)).await;
        // Her Arc is held with all it had, in the Archive too.
        let held = |v: &ThreadView| v.held && says(v, ARC_WAITS) == 1;
        world.until(&old["task"], held).await;
        let old = world.listed(&old["task"]).await;
        assert!(old.archived.is_some() && old.waits.len() == 1);
        let asked = world.listed(&bobs_arc["task"]).await.waits;
        assert!(asked.iter().any(|on| on.subject == "started"), "{asked:?}");
        let resumes = "SELECT COUNT(*) FROM agents_views WHERE json_extract(later, '$.resume')";
        let resumes = store_of(root).query_row(resumes, [], |row| row.get::<_, i64>(0));
        assert_eq!(resumes.unwrap(), 0);
        // Its Agent worked for her last: it has no rights.
        let list = || world.by_its_agent(&task, "agents.wait", json!({ "after": "1h" }));
        let refused = list().await.unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Forbidden, "{refused:?}");

        let sent = world.write(his, Some(&task), "and mine?").await.unwrap();
        let view = world.ended(&sent).await;
        assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
        assert!(!view.held);
        assert_eq!(state(&view, &waiting["turn"]), Some(TurnState::Stopped));
        // What he left goes on as his: a time that comes, a Task begun, and
        // an answer.
        let wait = json!({ "after": "0.02m", "to": "look again" });
        world
            .by_its_agent(&task, "agents.wait", wait)
            .await
            .unwrap();
        let told = |v: &ThreadView| {
            agent_reads(v)
                .iter()
                .any(|r| r.starts_with("Your time came"))
        };
        world.until(&task, told).await;
        // The fake agent waits on at a time's words.
        world.steer(&task, "go on").await;
        let view = world.until(&task, settled(5)).await;
        let last = view.turns.last().unwrap();
        assert_eq!(last.state, TurnState::Done);
        assert_eq!(person_of("agents_turns", &last.id.to_string()), bobs);
        let start = json!({ "harness": "fake", "text": "hello there" });
        let begun = world
            .by_its_agent(&task, "agents.send", start)
            .await
            .unwrap();
        world.ended(&begun).await;
        assert_eq!(
            person_of("agents_threads", begun["task"].as_str().unwrap()),
            bobs
        );
        assert_eq!(
            person_of("agents_turns", begun["turn"].as_str().unwrap()),
            bobs
        );
        let view = world.until(&task, settled(6)).await;
        let answered = view.turns.last().unwrap();
        assert_eq!(answered.state, TurnState::Done);
        assert_eq!(person_of("agents_turns", &answered.id.to_string()), bobs);
        // A fork of it keeps whose each turn was.
        let named = world.write(his, Some(&task), "remember apples").await;
        let named = named.unwrap();
        world.ended(&named).await;
        let fork = (world.on_turn("agents.fork", &named["turn"]).await).unwrap();
        let copy = world.thread(&fork["thread"]).await;
        let [.., answered, _] = &copy.turns[..] else {
            panic!("the fork has {} turns", copy.turns.len());
        };
        assert_eq!(person_of("agents_turns", &answered.id.to_string()), bobs);

        // Her Arc reads for her in other Projects: it starts nothing.
        let sent = world
            .write(his, Some(&arc["task"]), "and here?")
            .await
            .unwrap();
        let held = |v: &ThreadView| v.held && says(v, ARC_WAITS) > 0;
        let view = world.until(&arc["task"], held).await;
        assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Queued));
        let wait = json!({ "after": "1h", "to": "look again" });
        (world.by_its_agent(&task, "agents.wait", wait).await).unwrap();
        (task, waiting["turn"].clone(), bobs_arc["task"].clone())
    });
    second.shutdown_timeout(Duration::from_secs(5));
    let_go(root);

    let machine = root.join(".machine");
    roles::write_role(&machine, owner, ann, json!("member"));
    roles::write_role(&machine, owner, bob, Value::Null);
    roles::write_role(&machine, owner, bob, json!("member"));
    runtime().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let hers = Participant::Person(ann);
        let sent = world.write(hers, Some(&task), "I am back").await.unwrap();
        let view = world.ended(&sent).await;
        assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
        assert_eq!(state(&view, &waiting), Some(TurnState::Stopped));

        // Heard by now: what he had waiting before it ended.
        world.until_waits(&task, 0).await;
        let his = Participant::Person(bob);
        let sent = world.write(his, Some(&bobs_arc), "and now?").await.unwrap();
        let view = world.ended(&sent).await;
        assert!(
            !view.held && says(&view, ARC_WAITS) == 0,
            "{:?}",
            texts(&view)
        );
        let asked = world.listed(&bobs_arc).await.waits;
        assert!(asked.iter().any(|on| on.subject == "started"), "{asked:?}");
    });
}

/// What a member had waiting before they were removed is over though they are
/// one again as the Project opens (#5369): a message in their Task and in
/// another's, a turn a restart cut, and a time their Agent waited for. What
/// they set since goes on, a message from before that they changed too. A
/// message the turn it joined could not take is from when it was written.
#[test]
fn what_waited_before_a_removal_stays_over_though_they_are_a_member_again() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    let (machine, ann) = (root.join(".machine"), PersonId::new());
    roles::write_role(&machine, owner, ann, json!("member"));
    let hers = Participant::Person(ann);

    let second = runtime();
    let (cut, waits, theirs, passed, changed, anew) = second.block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        // Hers runs as the engine ends, with a message after it and a time.
        let cut = world.write(hers, None, "hello").await.unwrap();
        world.ended(&cut).await;
        let wait = json!({ "after": "0.05m", "to": "look again" });
        (world.by_its_agent(&cut["task"], "agents.wait", wait).await).unwrap();
        let cut = (world.write(hers, Some(&cut["task"]), "wait here").await).unwrap();
        let works = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
        world.until(&cut["task"], works).await;
        let waits = (world.write(hers, Some(&cut["task"]), "then this").await).unwrap();
        // In the owner's, one of hers and one of theirs wait, held by a stop.
        let theirs = world.waiting(None).await;
        let passed = (world
            .write(hers, Some(&theirs["task"]), "a word of hers")
            .await)
            .unwrap();
        let changed = world.send(Some(&theirs["task"]), "as they say").await;
        let anew = (world.write(hers, Some(&theirs["task"]), "and this").await).unwrap();
        world.on_turn("agents.stop", &theirs["turn"]).await.unwrap();
        world.until(&theirs["task"], |v| v.held).await;
        (cut, waits, theirs, passed, changed, anew)
    });
    second.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    roles::write_role(&machine, owner, ann, Value::Null);
    roles::write_role(&machine, owner, ann, json!("member"));
    // As the opening queues one a restart kept from the turn it joined.
    let (turn, now) = (anew["turn"].as_str().unwrap(), banda_kernel::now_ms());
    let queues = format!(
        "UPDATE agents_turns SET created_at = {now}, opener = 'requeue' WHERE id = '{turn}'"
    );
    by_hand(root, &queues);

    runtime().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let edit = json!({ "turn": changed["turn"], "text": "as she says" });
        world.call(hers, "agents.edit", edit).await.unwrap();
        let view = world.thread(&cut["task"]).await;
        assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Stopped));
        assert_eq!(state(&view, &cut["turn"]), Some(TurnState::Stopped));
        world.until_waits(&cut["task"], 0).await;
        // What she changed since goes on, and hers from before does not.
        let resume = json!({ "thread": theirs["task"] });
        (world.call(world.person(), "agents.resume", resume).await).unwrap();
        let view = world.ended(&changed).await;
        assert_eq!(state(&view, &changed["turn"]), Some(TurnState::Done));
        for over in [&passed, &anew] {
            assert_eq!(state(&view, &over["turn"]), Some(TurnState::Stopped));
        }

        let sent = (world.write(hers, Some(&cut["task"]), "I am back").await).unwrap();
        let view = world.ended(&sent).await;
        assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
        assert_eq!(says(&view, "Your time came"), 0, "{:?}", texts(&view));
    });
}

/// Whom a Task is for stays as the words that say so go (#3374): a member
/// wrote in a Task whose Agent began another, for the owner. That one's
/// Agent stands no higher than the member, a viewer by now, after a start
/// too, though the first Task is deleted or rewound, or either moves; and a
/// side chat's Agent no higher than its Task's.
#[test]
fn an_agent_stands_no_higher_once_the_words_that_lower_it_are_gone() {
    words_that_lower_are_gone(false);
}

/// The same of words that went before they were kept, which the Project's log
/// still says, here and as its file is restored; but for a Task that moved to
/// another Project then: what its log says of it is not read there, so its
/// Agent, of one not known, may what a member's may.
#[test]
fn an_agent_stands_no_higher_for_words_that_went_before_they_were_kept() {
    words_that_lower_are_gone(true);
}

fn words_that_lower_are_gone(before_kept: bool) {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    let ann = PersonId::new();
    let machine = root.join(".machine");
    roles::write_role(&machine, owner, ann, json!("member"));

    let second = runtime();
    let (home, stay, went, alone) = second.block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let (home, _) = world.beside("Home").await;
        let person = world.person();
        // A Task she wrote in, and one its Agent began in the owner's turn.
        let chain = async || {
            // The reply it names is one to go back to.
            let (first, _) = world.finish(None, "remember apples").await;
            let hers = world.write(Participant::Person(ann), Some(&first), "hello");
            let hers = hers.await.unwrap();
            world.ended(&hers).await;
            world.finish(Some(&first), "hello").await;
            let start = json!({ "harness": "fake", "text": "hello there" });
            let begun = world.by_its_agent(&first, "agents.send", start).await;
            let begun = begun.unwrap();
            world.ended(&begun).await;
            // It answers.
            world.until(&first, settled(4)).await;
            (first, begun["task"].clone(), hers["turn"].clone())
        };
        let (deleted, of_deleted, _) = chain().await;
        world.archive(person, &deleted, true).await.unwrap();
        world.delete(person, &deleted).await.unwrap();
        let (rewound, of_rewound, hers) = chain().await;
        (world.on_turn("agents.rewind", &hers).await).unwrap();
        let (left, of_left, _) = chain().await;
        (world.move_to(person, &left, home.project).await).unwrap();
        let (beside, moved, _) = chain().await;
        (world.move_to(person, &moved, home.project).await).unwrap();
        let side = world.side_chat(&beside).await.unwrap();
        let (_, view) = world.finish(Some(&side), "remember apples").await;
        let last = json!(view.turns.last().unwrap().id);
        let fork = world.on_turn("agents.fork", &last).await.unwrap();
        // As a window carries it, between two Projects of one machine.
        let (_, carried, _) = chain().await;
        let packed = carry(&world, &home, &carried).await;
        let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"] });
        (home.call(person, "agents.unpack_task", unpack).await).unwrap();
        let leave = json!({ "move": packed["move"], "project": home.project });
        (world.call(person, "agents.leave_task", leave).await).unwrap();
        // It stays where the Project it goes to does not have who wrote.
        let (_, stays, _) = chain().await;
        let packed = carry(&world, &home, &stays).await;
        let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"] });
        (home.call(person, "agents.unpack_task", unpack).await).unwrap();
        let lost = store_in(root, home.project).0;
        let forget = "DELETE FROM agents_wrote WHERE thread = ?1";
        assert!(lost.execute(forget, [stays.as_str()]).unwrap() > 0);
        let leave = json!({ "move": packed["move"], "project": home.project });
        let refused = world.call(person, "agents.leave_task", leave).await;
        assert_eq!(refused.unwrap_err().code, Code::Conflict);
        let (alone, _) = world.finish(None, "hello").await;
        let fork = fork["thread"].clone();
        let stay = [of_deleted, rewound, of_rewound, of_left, side, fork];
        (home.project, stay, [moved, carried], alone)
    });
    second.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    if before_kept {
        as_before_words_were_kept(root, project);
        as_before_words_were_kept(root, home);
    }

    roles::write_role(&machine, owner, ann, json!("viewer"));
    runtime().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let home = world.of(home);
        let waits = async |world: &World, task: &Value| {
            let wait = json!({ "after": "1h", "to": "look again" });
            // Its own Agent: the first that wrote in it may be another Task's.
            let sql = store_in(root, world.project).0;
            let own = "SELECT agent FROM agents_threads WHERE id = ?1";
            let own = sql.query_row(own, [task.as_str()], |row| row.get(0));
            let own = Participant::Agent(own.unwrap());
            world.in_task(own, task, "agents.wait", wait).await.is_ok()
        };
        log_read(root, &world).await;
        log_read(root, &home).await;
        let mut may = Vec::new();
        for task in &stay {
            may.push(waits(&world, task).await);
        }
        for task in &went {
            may.push(waits(&home, task).await);
        }
        assert_eq!(may[..6], [false; 6]);
        assert_eq!(may[6..], [before_kept; 2]);
        assert!(waits(&world, &alone).await);
        if before_kept {
            as_before_words_were_kept(root, project);
            let copy = world.restored_beside(root).await;
            log_read(root, &copy).await;
            for task in &stay {
                assert!(!waits(&copy, task).await, "as its file said");
            }
            assert!(waits(&copy, &alone).await);
        }
    });
}
