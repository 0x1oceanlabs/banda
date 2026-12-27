use super::*;

#[tokio::test]
async fn a_person_moves_a_thread_to_another_project_whole_and_its_session_goes_on_there() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, home_folder) = work.beside("Home").await;
    let work_folder = work.folder().await;
    let person = work.person();
    let shot = work
        .attach(person, "image/png", PNG, Some("shot.png"))
        .await
        .unwrap();
    let sent = work.send_images("what is this", &[&shot]).await;
    let thread = sent["task"].clone();
    work.ended(&sent).await;
    let (_, (session, process)) = ask_session(&work, Some(&thread)).await;
    work.call(person, "agents.read", json!({ "thread": thread }))
        .await
        .unwrap();
    let listed = work.listed(&thread).await;
    let before = work.thread(&thread).await;

    work.move_to(person, &thread, home.project).await.unwrap();

    // It left the Project it was in, which says where it went.
    assert!(!work.lists(&thread).await);
    let gone = work
        .call(person, "agents.task", json!({ "thread": thread }))
        .await
        .unwrap_err();
    assert_eq!(gone.code, Code::NotFound);
    let left = work.facts("thread.left").await;
    assert_eq!(
        left.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "to": home.project })]
    );
    // Its list keeps where it went, for a window that was closed then
    // (ADR 0150, decision 7), and when, as one that comes back and
    // leaves again is another leave; the list it is in keeps nothing.
    let mut went = serde_json::to_value(work.threads().await.went).unwrap();
    let at = went[0].as_object_mut().and_then(|one| one.remove("at"));
    assert!(at.is_some_and(|at| at.is_i64()), "when it left");
    assert_eq!(went, json!([{ "thread": thread, "to": home.project }]));
    assert!(home.threads().await.went.is_empty());
    // It is in the other whole, its marks too, and says it came.
    let there = home.listed(&thread).await;
    assert_eq!(there.thread, listed.thread, "the same Task, at its place");
    assert_eq!((there.seen, there.latest), (listed.seen, listed.latest));
    let arrived = home.facts("thread.arrived").await;
    assert_eq!(
        arrived.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "from": work.project })]
    );
    let view = home.thread(&thread).await;
    assert_eq!(view.turns, before.turns);
    assert_eq!(view.items[..before.items.len()], before.items[..]);
    assert_eq!(
        texts(&view)[before.items.len()..],
        [format!(
            "notice: Moved here from “Work”. Its Agent works in {} from now on; what it \
             changed in {} stays there.",
            home_folder.display(),
            work_folder.display()
        )]
    );
    // Its image came along.
    let read = home
        .call(person, "agents.image", json!({ "image": shot["id"] }))
        .await
        .unwrap();
    assert_eq!(BASE64.decode(read["data"].as_str().unwrap()).unwrap(), PNG);

    // Its session goes on there, in a process of that Project, and its
    // Agent works in that Project's folder.
    let (_, (again, other)) = ask_session(&home, Some(&thread)).await;
    assert_eq!(again, session, "the same session");
    assert_ne!(other, process, "in the other Project's process");
    let done = home.send(Some(&thread), "on disk").await;
    home.ended(&done).await;
    assert!(home_folder.join("made.txt").is_file());
    assert!(!work_folder.join("made.txt").exists());

    // Moved where it is, it stays; its Agent moves it only where its
    // Person trusts the Project, to a Project there is.
    home.move_to(person, &thread, home.project).await.unwrap();
    assert!(home.lists(&thread).await);
    let trust = |trusted: bool| json!({ "project": home.project, "trusted": trusted });
    let untrusted = home.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    let refused = home
        .move_to(agent_of(&view), &thread, work.project)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    let nowhere = home
        .move_to(person, &thread, ProjectId::new())
        .await
        .unwrap_err();
    assert_eq!(nowhere.code, Code::NotFound, "{nowhere:?}");
    let none = json!(banda_agents::model::ThreadId::new());
    let none = home.move_to(person, &none, work.project).await.unwrap_err();
    assert_eq!(none.code, Code::NotFound, "{none:?}");
    assert!(home.lists(&thread).await && !work.lists(&thread).await);

    // Trusted, its Agent moves it as its Person does, and the move is
    // its own (ADR 0162, decisions 4 and 7).
    home.call_in(None, person, "projects.trust", trust(true))
        .await
        .unwrap();
    let params = json!({ "thread": thread, "project": work.project });
    let moved = home.by_pass(agent_of(&view), "agents.move_task", params);
    moved.await.unwrap();
    assert!(!home.lists(&thread).await && work.lists(&thread).await);
    let arrived = work.facts("thread.arrived").await;
    assert_eq!(arrived.last().unwrap().author, agent_of(&view));
}

/// An Agent whose pass names a Task that left this Project moves nothing
/// here by it: what it may do was read by a Task that is here no more.
#[tokio::test]
async fn one_whose_own_task_left_meanwhile_moves_nothing_by_it() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let trusts = json!({ "project": work.project, "trusted": true });
    let trusted = work.call_in(None, person, "projects.trust", trusts);
    trusted.await.unwrap();
    let (own, view) = work.finish(None, "hello").await;
    let (other, _) = work.finish(None, "hello").await;
    let agent = agent_of(&view);
    work.move_to(person, &own, home.project).await.unwrap();

    let ask = json!({ "thread": other, "project": home.project });
    let refused = work.in_task(agent, &own, "agents.move_task", ask.clone());
    let refused = refused.await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("has left the Project"));
    assert!(work.lists(&other).await && !home.lists(&other).await);
    // One that names none is judged by who ever was here: its Person alone.
    let moved = work.by_pass(agent, "agents.move_task", ask);
    moved.await.unwrap();
    assert!(home.lists(&other).await);
}

// An Agent asks for its Task's move, and cancels it, where its Person
// trusts its Project, as they do; in one they do not, it is refused (ADR
// 0162, decision 7). The job carries it as the Agent.
#[tokio::test]
async fn an_agent_asks_for_its_tasks_move_and_cancels_it_where_its_person_trusts_the_project() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let sent = work.send(None, "wait").await;
    let thread = sent["task"].clone();
    work.until(&thread, |v| {
        texts(v).contains(&"message: Waiting.".to_owned())
    })
    .await;
    let agent = Participant::Agent(work.listed(&thread).await.agent);
    let as_agent = |method: &'static str, params: Value| work.by_pass(agent, method, params);
    let trust = async |trusted: bool| {
        let trust = json!({ "project": work.project, "trusted": trusted });
        let said = work.call_in(None, person, "projects.trust", trust);
        said.await.unwrap();
    };
    let ask = json!({ "thread": thread, "project": home.project, "name": "Home" });
    let cancel = json!({ "thread": thread });

    trust(false).await;
    let refused = as_agent("agents.move_to", ask.clone()).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    trust(true).await;
    // Its words in the moved Task would be its Person's, and a door it
    // names is checked against no machine of theirs yet.
    let mut words = ask.clone();
    words["message"] = json!("go on");
    let refused = as_agent("agents.move_to", words).await.unwrap_err();
    assert!(
        refused.message.starts_with("`message` is your Person's"),
        "{refused:?}"
    );
    let mut there = ask.clone();
    there["there"] = json!({
        "machine": "devbox", "host_key": "AAAA", "device": uuid::Uuid::now_v7(),
        "project": home.project,
    });
    let refused = as_agent("agents.move_to", there).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    as_agent("agents.move_to", ask).await.unwrap();
    trust(false).await;
    let refused = as_agent("agents.cancel_move", cancel.clone()).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    trust(true).await;
    as_agent("agents.cancel_move", cancel.clone())
        .await
        .unwrap();
    let none = as_agent("agents.cancel_move", cancel).await.unwrap_err();
    assert_eq!(none.code, Code::NotFound, "{none:?}");
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
}

/// The Task `heard` next says was given to carry, in time.
async fn next_carried(heard: &Heard) -> Value {
    let mut heard = heard.lock().await;
    let one = tokio::time::timeout(Duration::from_secs(20), heard.recv()).await;
    json!(one.expect("a Task is carried").unwrap().thread)
}

impl World {
    /// The Person asks for `thread`'s move to the Project `to`.
    async fn ask_move(
        &self,
        thread: &Value,
        to: ProjectId,
    ) -> Result<Value, banda_kernel::Refusal> {
        let ask = json!({ "thread": thread, "project": to });
        self.call(self.person(), "agents.move_to", ask).await
    }

    /// Waits until `agents.moving` says these Tasks, and no other.
    async fn until_moving(&self, threads: &[&Value]) {
        let says = (self.kernel).stream(
            self.person(),
            "agents.moving",
            Some(self.project),
            json!({}),
        );
        let mut says = says.await.unwrap();
        loop {
            let piece = next_piece(&mut says).await;
            let said: Vec<&Value> = (piece.as_array().unwrap().iter())
                .map(|one| &one["thread"])
                .collect();
            if said == threads {
                return;
            }
        }
    }
}

/// A Task that waits longer than a day for its rest moves still (#3700):
/// no later ask lets go of its own, and nothing says it waits once it
/// went.
#[tokio::test]
async fn a_move_asked_for_days_ago_goes_once_its_task_rests() {
    let root = tempfile::tempdir().unwrap();
    let (said, heard) = given();
    let work = World::new_with(root.path(), carried_by(&said, false)).await;
    let (home, _) = work.beside("Home").await;
    let sent = work.send(None, "wait").await;
    let long = sent["task"].clone();
    work.ask_move(&long, home.project).await.unwrap();
    work.until_moving(&[&long]).await;
    let (sql, _) = store_in(root.path(), work.project);
    let aged = sql.execute(
        "UPDATE agents_moves SET asked = json_set(asked, '$.asked_at', 1000)",
        [],
    );
    assert_eq!(aged.unwrap(), 1);

    let (other, _) = work.finish(None, "hello").await;
    work.ask_move(&other, home.project).await.unwrap();
    assert_eq!(next_carried(&heard).await, other);
    let again = work.ask_move(&long, home.project).await.unwrap_err();
    assert_eq!(again.code, Code::Conflict, "it waits still: {again:?}");

    work.on_turn("agents.stop", &sent["turn"]).await.unwrap();
    assert_eq!(next_carried(&heard).await, long);
    work.until_moving(&[]).await;
}

/// A move the outbox gave up on, as one whose ask this engine cannot read,
/// says so in its Task, waits no more, and may be asked for again at once,
/// as its line says (#3700). Cancelled before, it is gone too.
#[tokio::test]
async fn a_move_given_up_on_can_be_asked_for_again() {
    let root = tempfile::tempdir().unwrap();
    let (said, heard) = given();
    let work = World::new_with(root.path(), carried_by(&said, false)).await;
    let (home, _) = work.beside("Home").await;
    let sent = work.send(None, "wait").await;
    let thread = sent["task"].clone();
    let (sql, _) = store_in(root.path(), work.project);
    let ask_unread = async || {
        work.ask_move(&thread, home.project).await.unwrap();
        let spoilt = sql.execute("UPDATE agents_moves SET asked = 'null'", []);
        assert_eq!(spoilt.unwrap(), 1);
    };
    ask_unread().await;
    let cancel = json!({ "thread": thread });
    let cancelled = work.call(work.person(), "agents.cancel_move", cancel);
    cancelled.await.unwrap();
    work.until_moving(&[]).await;

    ask_unread().await;
    work.on_turn("agents.stop", &sent["turn"]).await.unwrap();
    let gave_up = |text: &String| text.starts_with("notice: This Task did not move");
    let says = |v: &ThreadView| texts(v).iter().any(gave_up);
    work.until_within(Duration::from_secs(60), &thread, says)
        .await;
    work.until_moving(&[]).await;
    work.ask_move(&thread, home.project).await.unwrap();
    assert_eq!(next_carried(&heard).await, thread);
    work.until_moving(&[]).await;
}

/// A carrier whose Tasks land on the other machine and are not heard of,
/// and what that machine answers as each copy is given back, in order;
/// what it was asked, as a letter each.
struct Unheard {
    answers: std::sync::Mutex<Vec<Result<(), banda_kernel::Refusal>>>,
    asked: Arc<std::sync::Mutex<String>>,
}

#[async_trait::async_trait]
impl banda_agents::moving::Carrier for Unheard {
    async fn carry(
        &self,
        _: &banda_agents::moving::Carried,
        watch: &dyn banda_agents::moving::Watch,
    ) -> Result<(), banda_agents::moving::Stayed> {
        watch.arriving(Some(uuid::Uuid::now_v7())).await?;
        let away = banda_kernel::Refusal::app_unavailable("It went away.");
        Err(away.into())
    }

    async fn rest(
        &self,
        _: &banda_agents::moving::Carried,
        _: uuid::Uuid,
        _: CommandId,
    ) -> Result<(), banda_kernel::Refusal> {
        unreachable!("no Task leaves by it")
    }

    async fn give_back(
        &self,
        _: &banda_agents::moving::There,
        _: uuid::Uuid,
    ) -> Result<(), banda_kernel::Refusal> {
        self.asked.lock().unwrap().push('b');
        self.answers.lock().unwrap().remove(0)
    }

    async fn leave(&self, _: &banda_agents::moving::There) -> Result<(), banda_kernel::Refusal> {
        self.asked.lock().unwrap().push('l');
        Ok(())
    }
}

impl Unheard {
    /// Agents whose Tasks' moves go to one, and what it is asked.
    fn agents(
        answers: Vec<Result<(), banda_kernel::Refusal>>,
    ) -> (Agents, Arc<std::sync::Mutex<String>>) {
        let (carries, asked) = (banda_agents::moving::Carries::new(), Arc::default());
        carries.by(Arc::new(Unheard {
            answers: std::sync::Mutex::new(answers),
            asked: Arc::clone(&asked),
        }));
        (Agents::new(harnesses()).carried_by(carries), asked)
    }
}

impl World {
    /// The Person asks for `thread`'s move to the Project `project` of
    /// another machine, devbox.
    async fn ask_move_to_devbox(&self, thread: &Value, project: ProjectId) {
        let ask = json!({
            "thread": thread, "project": project, "name": "Home",
            "there": {
                "machine": "devbox", "host_key": "AAAA", "device": uuid::Uuid::now_v7(),
                "project": project,
            },
        });
        self.call(self.person(), "agents.move_to", ask)
            .await
            .unwrap();
    }
}

/// Waits until `asked` is `all`.
async fn asked_all(asked: &std::sync::Mutex<String>, all: &str) {
    let in_time = tokio::time::timeout(Duration::from_secs(20), async {
        while *asked.lock().unwrap() != all {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    assert!(in_time.await.is_ok(), "{asked:?}");
}

/// A Task that stayed and may have landed all the same says so, and its
/// copy is asked back until that machine answers, before its guest leaves;
/// one that machine keeps is said (#3938).
#[tokio::test]
async fn a_copy_that_may_stand_on_the_other_machine_is_asked_back_until_it_answers() {
    let away = Err(banda_kernel::Refusal::app_unavailable("It is away."));
    let kept = Err(banda_kernel::Refusal::conflict("It went on here."));
    let stays = "notice: Banda could not take this Task's copy out of devbox: if it is there, \
                 delete the one you do not need.";
    for (answers, asks, more) in [
        (vec![away, Ok(())], "bbl", None),
        (vec![kept], "bl", Some(stays)),
    ] {
        let root = tempfile::tempdir().unwrap();
        let (agents, asked) = Unheard::agents(answers);
        let work = World::new_with(root.path(), agents).await;
        let (thread, view) = work.finish(None, "hello").await;
        work.ask_move_to_devbox(&thread, ProjectId::new()).await;
        asked_all(&asked, asks).await;
        let says = texts(&work.thread(&thread).await)[view.items.len()..].to_vec();
        assert!(says[0].contains("did not move to"), "{says:?}");
        let copy = "It went away. devbox may have a copy of it: Banda takes it out as soon as \
                    devbox answers.";
        assert!(says[0].ends_with(copy), "{says:?}");
        assert_eq!(says.get(1).map(String::as_str), more);
    }
}

/// A carrier whose first Task is cut off as it lands, as by a restart of
/// this engine, and whose next goes nowhere; what is asked of the other
/// machine, by the move it is of, and what it answers as a copy is given
/// back, in order.
#[derive(Clone, Default)]
struct CutAsItLands {
    asked: Arc<std::sync::Mutex<Vec<String>>>,
    answers: Arc<std::sync::Mutex<Vec<Result<(), banda_kernel::Refusal>>>>,
}

#[async_trait::async_trait]
impl banda_agents::moving::Carrier for CutAsItLands {
    async fn carry(
        &self,
        _: &banda_agents::moving::Carried,
        watch: &dyn banda_agents::moving::Watch,
    ) -> Result<(), banda_agents::moving::Stayed> {
        let packed = uuid::Uuid::now_v7();
        if self.asked.lock().unwrap().is_empty() {
            watch.arriving(Some(packed)).await?;
            self.asked.lock().unwrap().push(format!("lands {packed}"));
            return std::future::pending().await;
        }
        self.asked.lock().unwrap().push("carried".to_owned());
        let away = banda_kernel::Refusal::app_unavailable("It went away.");
        Err(away.into())
    }

    async fn rest(
        &self,
        _: &banda_agents::moving::Carried,
        _: uuid::Uuid,
        _: CommandId,
    ) -> Result<(), banda_kernel::Refusal> {
        unreachable!("no Task leaves by it")
    }

    async fn give_back(
        &self,
        _: &banda_agents::moving::There,
        packed: uuid::Uuid,
    ) -> Result<(), banda_kernel::Refusal> {
        self.asked.lock().unwrap().push(format!("back {packed}"));
        let mut answers = self.answers.lock().unwrap();
        match answers.is_empty() {
            true => Ok(()),
            false => answers.remove(0),
        }
    }

    async fn leave(&self, _: &banda_agents::moving::There) -> Result<(), banda_kernel::Refusal> {
        self.asked.lock().unwrap().push("leaves".to_owned());
        Ok(())
    }
}

impl CutAsItLands {
    /// Waits until `count` things were asked, the last of them `last` if
    /// it names one.
    async fn until(&self, count: usize, last: Option<&str>) {
        let done = || {
            let asked = self.asked.lock().unwrap();
            asked.len() >= count && last.is_none_or(|last| asked.last().unwrap() == last)
        };
        let in_time = tokio::time::timeout(Duration::from_secs(20), async {
            while !done() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        assert!(in_time.await.is_ok(), "{:?}", self.asked);
    }
}

/// A Task that was landing as this engine ended is asked back by that very
/// move once the engine opens again, until that machine answers, and only
/// then carried anew. One that machine keeps is said, and not carried; and
/// one deleted here meanwhile is asked back all the same (#3938).
#[test]
fn a_landing_a_restart_cut_short_is_asked_back() {
    let away = Err(banda_kernel::Refusal::app_unavailable("It is away."));
    let kept = Err(banda_kernel::Refusal::conflict("It went on here."));
    let stays = "Banda could not take this Task's copy out of devbox: if it is there, delete the \
                 one you do not need.";
    let cases = [
        (
            vec![away.clone(), Ok(())],
            "back back carried leaves",
            Some("It went away."),
        ),
        (vec![kept], "back leaves", Some(stays)),
        (vec![away], "back back leaves", None),
    ];
    for (answers, asks, ends) in cases {
        let root = tempfile::tempdir().unwrap();
        let carrier = CutAsItLands::default();
        *carrier.answers.lock().unwrap() = answers;
        across_a_restart(
            root.path(),
            || {
                let carries = banda_agents::moving::Carries::new();
                carries.by(Arc::new(carrier.clone()));
                Agents::new(harnesses()).carried_by(carries)
            },
            async |work| {
                let (thread, _) = work.finish(None, "hello").await;
                work.ask_move_to_devbox(&thread, ProjectId::new()).await;
                carrier.until(1, None).await;
                thread
            },
            async |work, thread| {
                // Its Project opens as it is read.
                work.thread(&thread).await;
                if ends.is_none() {
                    carrier.until(2, None).await;
                    work.archive(work.person(), &thread, true).await.unwrap();
                    work.delete(work.person(), &thread).await.unwrap();
                }
                carrier
                    .until(asks.split(' ').count() + 1, Some("leaves"))
                    .await;
                let mut asked = carrier.asked.lock().unwrap().join(" ");
                if ends.is_none() {
                    // Deleted as late as it was carried anew, it is given
                    // back by the job all the same.
                    asked = asked.replace(" carried", "");
                }
                let id = asked.split(' ').nth(1).unwrap();
                assert_eq!(
                    asked,
                    format!("lands {id} {}", asks.replace("back", &format!("back {id}")))
                );
                if let Some(ends) = ends {
                    let says = texts(&work.thread(&thread).await).pop().unwrap();
                    assert!(
                        says.contains("did not move to") && says.ends_with(ends),
                        "{says}"
                    );
                }
            },
        );
    }
}

/// Carries nothing: it says each time who the step is taken as, never
/// comes back from the first, and refuses the rest as `answers` say.
#[derive(Clone, Default)]
struct Refuses {
    asked: Arc<std::sync::Mutex<String>>,
    answers: Arc<std::sync::Mutex<Vec<&'static str>>>,
}

#[async_trait::async_trait]
impl banda_agents::moving::Carrier for Refuses {
    async fn carry(
        &self,
        moved: &banda_agents::moving::Carried,
        watch: &dyn banda_agents::moving::Watch,
    ) -> Result<(), banda_agents::moving::Stayed> {
        watch.arriving(None).await?;
        let first = {
            let mut asked = self.asked.lock().unwrap();
            let by = if moved.by.is_some() {
                "asker "
            } else {
                "owner "
            };
            let first = asked.is_empty();
            asked.push_str(by);
            first
        };
        if first {
            return std::future::pending().await;
        }
        let answer = self.answers.lock().unwrap().remove(0);
        Err(banda_kernel::Refusal::conflict(answer).into())
    }

    async fn rest(
        &self,
        _: &banda_agents::moving::Carried,
        _: uuid::Uuid,
        _: CommandId,
    ) -> Result<(), banda_kernel::Refusal> {
        unreachable!("no Task leaves by it")
    }

    async fn give_back(
        &self,
        _: &banda_agents::moving::There,
        _: uuid::Uuid,
    ) -> Result<(), banda_kernel::Refusal> {
        unreachable!("it goes to no other machine")
    }

    async fn leave(&self, _: &banda_agents::moving::There) -> Result<(), banda_kernel::Refusal> {
        unreachable!("it goes to no other machine")
    }
}

/// A move within this machine cut short as it may have landed is taken as its
/// asker's first, and refused is ended as the owner's. Where that is refused
/// too, the Task's line says only to look for a copy, whatever the asker's
/// refusal says to do, and the log names the ask alone; where nothing landed,
/// that refusal alone. One cut short before it landed goes as its asker's
/// alone.
#[test]
fn a_move_within_the_machine_cut_short_is_its_askers_first() {
    let not_there = "The Task is not there yet.";
    let (why, last) = ("Made up: whywhywhy.", "Made up: lastlastlast.");
    let no_ones = "Banda can't tell who requested this move. This machine has or had another \
                   member, so you'll need to move the Task yourself.";
    let left =
        "The Agent that requested this move has left the Project. Try moving the Task again.";
    let copy = "Check Home for a copy of this Task before trying again.";
    let (alone, both) = ("asker asker ", "asker asker owner ");
    for (landed, answers, asked, ends) in [
        (false, vec![no_ones], alone, no_ones),
        (false, vec![left], alone, left),
        (true, vec![no_ones, not_there], both, no_ones),
        (true, vec![left, not_there], both, left),
        (true, vec![no_ones, last], both, copy),
        (true, vec![left, last], both, copy),
        (true, vec![why, last], both, copy),
    ] {
        let root = tempfile::tempdir().unwrap();
        let carrier = Refuses::default();
        logs();
        *carrier.answers.lock().unwrap() = answers;
        across_a_restart_with(
            root.path(),
            || {
                let carries = banda_agents::moving::Carries::new();
                carries.by(Arc::new(carrier.clone()));
                Agents::new(harnesses()).carried_by(carries)
            },
            async |work| {
                let (home, _) = work.beside("Home").await;
                let (thread, _) = work.finish(None, "hello").await;
                let ask = json!({ "thread": thread, "project": home.project, "name": "Home" });
                let asks = work.call(work.person(), "agents.move_to", ask);
                asks.await.unwrap();
                asked_all(&carrier.asked, "asker ").await;
                let id: String = store_in(root.path(), work.project)
                    .0
                    .query_row("SELECT id FROM agents_moves", [], |row| row.get(0))
                    .unwrap();
                (thread, id)
            },
            |_, project, _| {
                if landed {
                    let id = uuid::Uuid::now_v7();
                    let mark = format!("UPDATE agents_moves SET landings = json_array('{id}')");
                    let (store, _) = store_in(root.path(), project);
                    store.execute_batch(&mark).unwrap();
                }
            },
            async |work, (thread, id)| {
                let says = work
                    .until(&thread, |view| {
                        texts(view).iter().any(|line| line.contains("did not move"))
                    })
                    .await;
                let says = texts(&says).pop().unwrap();
                assert_eq!(
                    says,
                    format!("notice: This Task did not move to Home. {ends}")
                );
                assert_eq!(*carrier.asked.lock().unwrap(), asked);
                let logs = String::from_utf8_lossy(&LOGS.lock().unwrap()).into_owned();
                let said = logs.lines().filter(|line| line.contains(&id)).count();
                assert_eq!(said, usize::from(ends == copy), "the ask is named once");
                assert!(!logs.contains(why) && !logs.contains(last));
            },
        );
    }
}

/// While the job of a move another asked for is at its step, the owner only
/// ends one that landed, and moves nothing anew: also where what is kept of
/// its landing was let go, as the asker's own step was refused.
#[tokio::test]
async fn the_owner_only_ends_a_move_another_asked_for() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new_with(root.path(), carried_by(&given().0, false)).await;
    let (home, _) = work.beside("Home").await;
    let (thread, _) = work.finish(None, "hello").await;
    let busy = work.send(None, "wait").await["task"].clone();
    work.ask_move(&busy, home.project).await.unwrap();
    let theirs = "UPDATE agents_moves SET thread = ?1, arriving = 1, asked =
                    json_set(asked, '$.thread', ?1, '$.by', json(?2))";
    let by = json!(Participant::Agent(AgentId::new())).to_string();
    let (store, _) = store_in(root.path(), work.project);
    let kept = store.execute(theirs, [thread.as_str().unwrap(), &by]);
    assert_eq!(kept.unwrap(), 1);
    let refused = work.move_to(work.person(), &thread, home.project).await;
    assert_eq!(refused.unwrap_err().message, "The Task is not there yet.");
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
}

/// The copy of a Task deleted here meanwhile is asked back all the same;
/// one whose Task went to that very Project since is the Task, and is not
/// (#3938).
#[tokio::test]
async fn a_copy_is_asked_back_unless_its_task_went_there_since() {
    for (went, asks) in [(false, "bbl"), (true, "bl")] {
        let root = tempfile::tempdir().unwrap();
        let away = Err(banda_kernel::Refusal::app_unavailable("It is away."));
        let (agents, asked) = Unheard::agents(vec![away, Ok(())]);
        let work = World::new_with(root.path(), agents).await;
        let (home, _) = work.beside("Home").await;
        let (thread, _) = work.finish(None, "hello").await;
        work.ask_move_to_devbox(&thread, home.project).await;
        asked_all(&asked, "b").await;
        let gone = match went {
            true => work.move_to(work.person(), &thread, home.project).await,
            false => {
                work.archive(work.person(), &thread, true).await.unwrap();
                work.delete(work.person(), &thread).await
            }
        };
        gone.unwrap();
        asked_all(&asked, asks).await;
    }
}

/// A cancel and the job decide by one thing (#3706): until the step that
/// nothing undoes, the cancel stops the move; from then on it is refused,
/// and the Task moves. Its last word is said again under one command, and
/// holds up no turn of the Task, come back meanwhile.
#[tokio::test]
async fn a_move_is_cancelled_until_it_goes_through_and_never_after() {
    let root = tempfile::tempdir().unwrap();
    let carrier = Stepping::new();
    let work = World::new_with(root.path(), carrier.agents()).await;
    carrier.moves_in(&work);
    let (home, _) = work.beside("Home").await;
    let (thread, _) = work.finish(None, "hello").await;
    let cancel = async || {
        let ask = json!({ "thread": thread });
        work.call(work.person(), "agents.cancel_move", ask).await
    };

    work.ask_move(&thread, home.project).await.unwrap();
    assert_eq!(carrier.next().await, "asked");
    cancel().await.unwrap();
    carrier.steps.add_permits(1);
    // The next ask's job waits behind that one, which went no further.
    work.ask_move(&thread, home.project).await.unwrap();
    assert_eq!(carrier.next().await, "asked");
    assert!(work.lists(&thread).await, "cancelled, it stays");

    carrier.steps.add_permits(1);
    assert_eq!(carrier.next().await, "arriving");
    let late = cancel().await.unwrap_err();
    assert_eq!(late.code, Code::Conflict, "{late:?}");
    carrier.steps.add_permits(1);
    assert_eq!(carrier.next().await, "rest");
    assert!(home.lists(&thread).await && !work.lists(&thread).await);
    work.until_moving(&[]).await;

    home.move_to(home.person(), &thread, work.project)
        .await
        .unwrap();
    work.finish(Some(&thread), "back again").await;
    let none = cancel().await.unwrap_err();
    assert_eq!(none.code, Code::NotFound, "that move is over: {none:?}");
    carrier.steps.add_permits(1);
    assert_eq!(carrier.next().await, "rest", "once more");
    // Asked to move again, it goes by the new ask, and the word of the one
    // before is said still.
    work.ask_move(&thread, home.project).await.unwrap();
    work.until_moving(&[&thread]).await;
    assert_eq!(carrier.next().await, "asked");
    carrier.steps.add_permits(1);
    assert_eq!(carrier.next().await, "rest", "and again");
    assert_eq!(carrier.tries(), 3);
    let said = texts(&work.thread(&thread).await).join("\n");
    assert!(!said.contains("did not move"), "{said}");
}

/// A Task that goes to another Project than its job takes it to, as that
/// one arrives, takes its ask along: nothing more is said of it (#3706).
#[tokio::test]
async fn a_task_that_goes_elsewhere_as_its_move_arrives_has_no_last_word() {
    let root = tempfile::tempdir().unwrap();
    let carrier = Stepping::new();
    let work = World::new_with(root.path(), carrier.agents()).await;
    carrier.moves_in(&work);
    let (home, _) = work.beside("Home").await;
    let (other, _) = work.beside("Other").await;
    let (thread, _) = work.finish(None, "hello").await;
    carrier.steps.add_permits(1);
    work.ask_move(&thread, home.project).await.unwrap();
    assert_eq!(carrier.next().await, "asked");
    assert_eq!(carrier.next().await, "arriving");
    work.move_to(work.person(), &thread, other.project)
        .await
        .unwrap();
    carrier.steps.add_permits(8);
    work.until_moving(&[]).await;
    assert!(other.lists(&thread).await && !home.lists(&thread).await);
    assert_eq!(carrier.tries(), 0, "no last word");
}

/// An engine that stops once a Task left, with its last word not said,
/// says it as it starts again, under the same command (#3706). One that
/// stops as it arrives goes on with it, and no cancel comes between.
#[test]
fn a_move_cut_short_goes_on_from_where_it_was_after_a_restart() {
    for (cut, tries) in [("arriving", 1), ("rest", 2)] {
        let root = tempfile::tempdir().unwrap();
        let carrier = Stepping::new();
        across_a_restart(
            root.path(),
            || carrier.agents(),
            async |work| {
                carrier.moves_in(work);
                let (home, _) = work.beside("Home").await;
                let (thread, _) = work.finish(None, "hello").await;
                work.ask_move(&thread, home.project).await.unwrap();
                while carrier.next().await != cut {
                    carrier.steps.add_permits(1);
                }
                (home.project, thread)
            },
            async |work, (home, thread)| {
                carrier.moves_in(work);
                if cut == "arriving" {
                    let ask = json!({ "thread": thread });
                    let late = work.call(work.person(), "agents.cancel_move", ask).await;
                    assert_eq!(late.unwrap_err().code, Code::Conflict);
                    for step in ["asked", "arriving"] {
                        assert_eq!(carrier.next().await, step);
                        carrier.steps.add_permits(1);
                    }
                }
                assert_eq!(carrier.next().await, "rest");
                assert_eq!(carrier.tries(), tries);
                assert!(!work.lists(&thread).await);
                work.until_moving(&[]).await;
                assert!(work.of(home).lists(&thread).await);
            },
        );
    }
}

/// The Person's words for a move land with the Task, as a message that
/// waits in its queue held by the move, and are not said after it
/// (#4779): where that it goes on is not heard there, they wait for its
/// Person, who lets them go, and they run once.
#[tokio::test]
async fn a_moved_tasks_words_wait_in_it_until_it_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let carrier = Stepping::that(true);
    let work = World::new_with(root.path(), carrier.agents()).await;
    carrier.moves_in(&work);
    let (home, _) = work.beside("Home").await;
    let (thread, before) = work.finish(None, "hello").await;
    let side = work.side_chat(&thread).await.unwrap();
    carrier.steps.add_permits(8);
    let ask = json!({ "thread": thread, "project": home.project, "message": "go on" });
    let asked = work.call(work.person(), "agents.move_to", ask).await;
    asked.unwrap();
    for step in ["asked", "arriving", "rest"] {
        assert_eq!(carrier.next().await, step);
    }
    work.until_moving(&[]).await;
    assert_eq!(carrier.tries(), 1, "that it goes on, and no words");
    let tab = home.thread(&side).await;
    assert!(
        !tab.held && tab.turns.is_empty(),
        "only the Task gets the words"
    );
    let view = home.thread(&thread).await;
    assert!(view.held, "held by its move: that it goes on is not heard");
    assert_eq!(view.turns.len(), before.turns.len() + 1);
    let words = view.turns.last().unwrap();
    assert_eq!(words.state, TurnState::Queued);
    let words = json!({ "task": thread, "turn": words.id });
    let resumed = home.call(work.person(), "agents.resume", json!({ "thread": thread }));
    resumed.await.unwrap();
    let view = home.ended(&words).await;
    assert_eq!(state(&view, &words["turn"]), Some(TurnState::Done));
    assert_eq!(view.turns.len(), before.turns.len() + 1, "they ran once");
}

/// A Task moved within the machine with no job, as a drag in the list
/// does, whose turns wait: that they go on is said after a restart too
/// (#3718). One with none has nothing to say.
#[test]
fn the_turns_that_wait_in_a_moved_task_are_let_go_after_a_restart() {
    let root = tempfile::tempdir().unwrap();
    let carrier = Stepping::new();
    across_a_restart(
        root.path(),
        || carrier.agents(),
        async |work| {
            let (home, _) = work.beside("Home").await;
            let (idle, _) = work.finish(None, "hello").await;
            let (thread, _) = work.finish(None, "hello").await;
            waiting_turn(root.path(), work, &thread);
            for one in [&idle, &thread] {
                let moved = work.move_to(work.person(), one, home.project).await;
                moved.unwrap();
            }
            assert_eq!(carrier.next().await, "rest");
            assert!(home.thread(&thread).await.held, "until that is heard");
            assert!(!home.thread(&idle).await.held);
            (home.project, thread)
        },
        async |work, (home, thread)| {
            assert_eq!(carrier.next().await, "rest", "said again");
            assert_eq!(carrier.tries(), 2, "of the one whose turn waits");
            assert_eq!(carrier.told(), [home, home]);
            // Moved on before it was heard, its turns wait still, and the
            // next Project is told so too, beside the tries of the first.
            let home = work.of(home);
            let moved = home.move_to(home.person(), &thread, work.project).await;
            moved.unwrap();
            carrier.steps.add_permits(8);
            while !carrier.told().contains(&work.project) {
                assert_eq!(carrier.next().await, "rest");
            }
        },
    );
}

/// The Person's words for a move and the turns that waited go on in one
/// write where the Task came (#3718): an engine that cannot write the
/// words lets nothing go, and all of it goes when it is said again.
#[tokio::test]
async fn a_task_that_came_with_turns_and_words_goes_on_with_both_or_neither() {
    let (mac, box_) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let m1pro = World::new(mac.path()).await;
    let devbox = World::new(box_.path()).await;
    let (thread, _) = m1pro.finish(None, "hello").await;
    let waits = waiting_turn(mac.path(), &m1pro, &thread);
    let packed = move_across(&m1pro, &devbox, &thread).await.unwrap();
    let moved_on = async || {
        let words = json!({ "move": packed["move"], "text": "go on" });
        devbox.call(devbox.person(), "agents.moved_on", words).await
    };
    let (store, _) = store_in(box_.path(), devbox.project);
    store
        .execute_batch(
            "CREATE TRIGGER cut BEFORE INSERT ON agents_items
             BEGIN SELECT RAISE(ABORT, 'cut'); END",
        )
        .unwrap();
    moved_on().await.unwrap_err();
    let view = devbox.thread(&thread).await;
    assert!(view.held, "nothing went on");
    assert_eq!(state(&view, &waits), Some(TurnState::Queued));

    store.execute_batch("DROP TRIGGER cut").unwrap();
    let sent = moved_on().await.unwrap();
    let view = devbox.ended(&sent).await;
    assert_eq!(state(&view, &waits), Some(TurnState::Done), "before it");
    assert!(!view.held);
}

/// The word that a Task left where it was lets go of what its move held,
/// and of nothing its Person held since (#3718).
#[tokio::test]
async fn the_word_that_a_task_goes_on_leaves_its_persons_own_hold() {
    let (mac, box_) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let m1pro = World::new(mac.path()).await;
    let devbox = World::new(box_.path()).await;
    let person = devbox.person();
    let come = async || {
        let (thread, _) = m1pro.finish(None, "hello").await;
        let waits = waiting_turn(mac.path(), &m1pro, &thread);
        let packed = move_across(&m1pro, &devbox, &thread).await.unwrap();
        (
            thread.clone(),
            json!({ "task": thread, "turn": waits }),
            packed["move"].clone(),
        )
    };

    let (_, waits, moved) = come().await;
    let on = json!({ "move": moved });
    devbox.call(person, "agents.moved_on", on).await.unwrap();
    assert!(!devbox.ended(&waits).await.held, "with no words");

    // The Person lets it go before that word comes, and stops it again.
    let (thread, _, moved) = come().await;
    let on = json!({ "thread": thread });
    devbox.call(person, "agents.resume", on).await.unwrap();
    let slow = devbox.send(Some(&thread), "wait").await;
    let behind = devbox.send(Some(&thread), "and then this").await;
    devbox
        .until(&thread, |v| {
            state(v, &slow["turn"]) == Some(TurnState::Running)
        })
        .await;
    let stop = json!({ "turn": slow["turn"] });
    devbox.call(person, "agents.stop", stop).await.unwrap();
    assert!(devbox.ended(&slow).await.held, "a stop holds the queue");
    let late = json!({ "move": moved });
    devbox.call(person, "agents.moved_on", late).await.unwrap();
    let view = devbox.thread(&thread).await;
    assert!(view.held, "its Person's own");
    assert_eq!(state(&view, &behind["turn"]), Some(TurnState::Queued));
}

/// A Task deleted, or moved by another road, while its move looks for the
/// other machine takes its ask along: the job ends, and nothing says that
/// it moves (#3700).
#[tokio::test]
async fn a_task_that_goes_while_its_move_is_carried_ends_it() {
    let root = tempfile::tempdir().unwrap();
    let (said, heard) = given();
    let work = World::new_with(root.path(), carried_by(&said, true)).await;
    let (home, _) = work.beside("Home").await;
    let (first, _) = work.finish(None, "hello").await;
    let (second, _) = work.finish(None, "good day").await;
    for thread in [&first, &second] {
        work.ask_move(thread, home.project).await.unwrap();
        assert_eq!(next_carried(&heard).await, *thread);
    }
    work.move_to(work.person(), &first, home.project)
        .await
        .unwrap();
    work.until_moving(&[&second]).await;
    work.archive(work.person(), &second, true).await.unwrap();
    work.delete(work.person(), &second).await.unwrap();
    work.until_moving(&[]).await;
}

/// A file in a Project's data moves none of its Tasks, as an engine before
/// #3700 kept its asks in one: an ask is a row, written with its job.
#[test]
fn a_file_of_asks_moves_no_task() {
    let root = tempfile::tempdir().unwrap();
    let (said, heard) = given();
    across_a_restart_with(
        root.path(),
        || carried_by(&said, false),
        async |work| {
            let (home, _) = work.beside("Home").await;
            let thread = work.waiting(None).await["task"].clone();
            work.ask_move(&thread, home.project).await.unwrap();
            thread
        },
        |_, project, _| {
            let (sql, data) = store_in(root.path(), project);
            let row = "DELETE FROM agents_moves RETURNING asked";
            let asked: String = sql.query_row(row, [], |row| row.get(0)).unwrap();
            std::fs::create_dir_all(data.join("moves")).unwrap();
            std::fs::write(data.join("moves/asked.json"), format!("[{asked}]")).unwrap();
        },
        async |work, thread| {
            work.until_moving(&[]).await;
            work.thread(&thread).await;
            assert!(heard.lock().await.try_recv().is_err());
        },
    );
}

#[tokio::test]
async fn a_thread_at_work_that_asks_or_into_no_project_does_not_move() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let stays = async |thread: &Value, why: &str| {
        let refused = work
            .move_to(person, thread, home.project)
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{refused:?}");
        assert!(refused.message.contains(why), "{refused:?}");
        assert!(work.lists(thread).await && !home.lists(thread).await);
        assert!(home.facts("thread.arrived").await.is_empty());
        assert!(work.facts("thread.left").await.is_empty());
    };

    let slow = work.send(None, "slow please").await;
    work.until(&slow["task"], |v| {
        state(v, &slow["turn"]) == Some(TurnState::Running)
    })
    .await;
    stays(&slow["task"], "at work").await;
    work.ended(&slow).await;

    let asks = work.send(None, "please ask first").await;
    work.until(&asks["task"], |v| {
        let open = |i: &banda_agents::model::Item| {
            matches!(
                i.body,
                Body::Question {
                    state: QuestionState::Open,
                    ..
                }
            )
        };
        v.items.iter().any(open)
    })
    .await;
    stays(&asks["task"], "answer it").await;

    let made = work
        .call_in(None, person, "projects.create", json!({ "scratch": true }))
        .await
        .unwrap();
    let scratch: ProjectId = serde_json::from_value(made["id"].clone()).unwrap();
    let refused = work
        .move_to(person, &slow["task"], scratch)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
    assert!(work.lists(&slow["task"]).await);
}

// A message that waits goes with its Task. Behind a queue its Person
// had stopped, it waits there as it did here, until they let it go.
#[tokio::test]
async fn a_thread_moves_with_the_message_that_waits_in_its_held_queue() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let first = work.send(None, "wait").await;
    let thread = first["task"].clone();
    work.until(&thread, |v| {
        state(v, &first["turn"]) == Some(TurnState::Running)
    })
    .await;
    let waits = work.send(Some(&thread), "and then this").await;
    work.call(person, "agents.stop", json!({ "turn": first["turn"] }))
        .await
        .unwrap();
    let view = work.ended(&first).await;
    assert!(view.held, "a stop holds the queue");
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Queued));

    work.move_to(person, &thread, home.project).await.unwrap();
    assert!(!work.lists(&thread).await);
    let view = home.thread(&thread).await;
    assert!(view.held, "held there as it was here");
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Queued));
    home.call(person, "agents.resume", json!({ "thread": thread }))
        .await
        .unwrap();
    let view = home.ended(&waits).await;
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Done));
}

#[tokio::test]
async fn two_moves_of_one_thread_at_once_leave_it_whole_where_it_moved() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, before) = work.finish(None, "hello").await;

    // As from two windows: one moves it, and the other finds it moving,
    // or gone from here.
    let (one, two) = tokio::join!(
        work.move_to(person, &thread, home.project),
        work.move_to(person, &thread, home.project),
    );
    assert!(one.is_ok() != two.is_ok(), "{one:?} {two:?}");
    let refused = one.err().or(two.err()).unwrap();
    assert!(
        matches!(refused.code, Code::Conflict | Code::NotFound),
        "{refused:?}"
    );
    assert!(home.lists(&thread).await && !work.lists(&thread).await);
    assert_eq!(home.facts("thread.arrived").await.len(), 1);
    assert!(home.facts("thread.left").await.is_empty());
    assert_eq!(home.thread(&thread).await.turns, before.turns);
}

#[tokio::test]
async fn a_thread_that_changes_as_it_moves_stays_whole_and_its_copy_is_taken_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let data = |world: &World| {
        let projects = root.path().join(".data/projects");
        projects.join(world.project.to_string())
    };
    let store = |world: &World| {
        let sql = rusqlite::Connection::open(data(world).join("project.sqlite3")).unwrap();
        sql.busy_timeout(Duration::from_secs(5)).unwrap();
        sql
    };
    // A file kept for its message, which the move copies into the other
    // Project's data just before it writes the Thread there.
    let params = json!({ "name": "notes.md", "data": BASE64.encode("# notes") });
    let kept = work.call(person, "agents.keep", params).await.unwrap();
    let path = PathBuf::from(kept["path"].as_str().unwrap());
    let said = format!("remember apples in @{}", path.display());
    let (thread, before) = work.finish(None, &said).await;
    let (other, _) = work.finish(None, "hello").await;
    let copied = data(&home).join(path.strip_prefix(data(&work)).unwrap());
    let (here, there) = (store(&work), store(&home));
    let found = async |world: &World| {
        let words = json!({ "words": "apples" });
        let found = world.call(person, "agents.search", words).await.unwrap();
        let found = found.as_array().unwrap().iter();
        found.map(|one| one["thread"].clone()).collect::<Vec<_>>()
    };
    let asked = TurnId::new();

    // A tab opened after the move was packed belongs here with its
    // Task, even when no existing Thread changed.
    there.execute_batch("BEGIN IMMEDIATE").unwrap();
    let (moved, side) = tokio::join!(work.move_to(person, &thread, home.project), async {
        while !copied.is_file() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let side = work.side_chat(&thread).await.unwrap();
        there.execute_batch("ROLLBACK").unwrap();
        side
    });
    let refused = moved.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(
        refused.message.contains("side chats changed"),
        "{refused:?}"
    );
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
    assert_eq!(work.side_chat(&thread).await.unwrap(), side);
    work.finish(Some(&side), "hello").await;
    std::fs::remove_file(&copied).unwrap();

    // Its Person renames it or its side chat. Then another Thread takes
    // up what its Agent asked, so it is at rest no more.
    for (round, change) in ["renamed", "side", "awaited"].into_iter().enumerate() {
        // The other Project's store is held, so the move waits there to
        // write the Thread, once its files are copied.
        there.execute_batch("BEGIN IMMEDIATE").unwrap();
        let (moved, ()) = tokio::join!(work.move_to(person, &thread, home.project), async {
            while !copied.is_file() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            // Meanwhile it moves: no other move of it, nor a delete.
            let again = work.move_to(person, &thread, home.project).await;
            let deleted = work.delete(person, &thread).await;
            for refused in [again.unwrap_err(), deleted.unwrap_err()] {
                assert_eq!(refused.code, Code::Conflict, "{refused:?}");
                assert!(refused.message.contains("moving to another"), "{refused:?}");
            }
            if change == "renamed" {
                work.rename(&thread, Some("Apples")).await.unwrap();
            } else if change == "side" {
                work.rename(&side, Some("Pears")).await.unwrap();
            } else {
                let opened = here.execute(
                    "INSERT INTO agents_turns
                         (id, thread, agent, author, message, state, created_at, opener, from_thread)
                     SELECT ?1, thread, agent, author, message, 'queued', created_at, 'asked', ?2
                     FROM agents_turns WHERE thread = ?3 LIMIT 1",
                    rusqlite::params![asked, thread.as_str().unwrap(), other.as_str().unwrap()],
                );
                assert_eq!(opened.unwrap(), 1);
            }
            there.execute_batch("ROLLBACK").unwrap();
        });

        let refused = moved.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{refused:?}");
        let why = if change != "awaited" {
            "changed as it moved"
        } else {
            "works on what this one asked"
        };
        assert!(refused.message.contains(why), "{refused:?}");
        // It stays here whole, and its copy there is taken back: written,
        // then gone again to here.
        assert!(work.lists(&thread).await && !home.lists(&thread).await);
        assert_eq!(work.thread(&thread).await.items, before.items);
        let (came, went) = (
            home.facts("thread.arrived").await,
            home.facts("thread.left").await,
        );
        let n = 1 + 2 * round;
        assert_eq!((came.len(), went.len()), (n + 2, n + 2));
        for member in [&thread, &side] {
            let at = |events: &[banda_kernel::Event]| {
                events[n..]
                    .iter()
                    .position(|event| event.payload["thread"] == *member)
                    .unwrap()
                    + n
            };
            let left = &went[at(&went)];
            assert!(came[at(&came)].seq < left.seq);
            assert_eq!(left.payload["to"], json!(work.project));
        }
        let gone = home
            .call(person, "agents.task", json!({ "thread": side }))
            .await;
        assert_eq!(gone.unwrap_err().code, Code::NotFound);
        assert_eq!(json!(work.thread(&side).await.side_of), thread);
        assert_eq!(found(&work).await, std::slice::from_ref(&thread));
        assert!(found(&home).await.is_empty());
        std::fs::remove_file(&copied).unwrap();
    }

    // Once that work is done, it moves.
    let done = here.execute(
        "UPDATE agents_turns SET state = 'done' WHERE id = ?1",
        rusqlite::params![asked],
    );
    assert_eq!(done.unwrap(), 1);
    work.move_to(person, &thread, home.project).await.unwrap();
    assert!(home.lists(&thread).await && !work.lists(&thread).await);
    assert_eq!(found(&home).await, std::slice::from_ref(&thread));
    assert_eq!(home.thread(&side).await.thread.title, "Pears");
}

/// A Thread whose Agent goes on by itself while it moves stays, and that
/// turn of the Agent's own goes on here as it would have: the Thread's
/// session here closes only once it left, so a move that does not happen
/// cuts nothing off.
#[tokio::test]
async fn a_thread_whose_agent_goes_on_by_itself_as_it_moves_stays_and_that_turn_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let data = |world: &World| {
        let projects = root.path().join(".data/projects");
        projects.join(world.project.to_string())
    };
    // A file kept for its message, which the move copies into the other
    // Project's data just before it writes the Thread there.
    let params = json!({ "name": "notes.md", "data": BASE64.encode("# notes") });
    let kept = work.call(person, "agents.keep", params).await.unwrap();
    let path = PathBuf::from(kept["path"].as_str().unwrap());
    let said = format!("background on cue, with @{}", path.display());
    let (thread, _) = work.finish(None, &said).await;
    let copied = data(&home).join(path.strip_prefix(data(&work)).unwrap());
    let cue = work.folder().await.join("cue");
    let there = rusqlite::Connection::open(data(&home).join("project.sqlite3")).unwrap();
    there.busy_timeout(Duration::from_secs(5)).unwrap();

    // The other Project's store is held, so the move waits there to write
    // the Thread, once its files are copied; meanwhile its Agent goes on
    // by itself here.
    there.execute_batch("BEGIN IMMEDIATE").unwrap();
    let (moved, ()) = tokio::join!(work.move_to(person, &thread, home.project), async {
        while !copied.is_file() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        std::fs::write(&cue, "").unwrap();
        work.until(&thread, |v| v.turns.len() == 2).await;
        there.execute_batch("ROLLBACK").unwrap();
    });

    let refused = moved.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(
        refused.message.contains("changed as it moved"),
        "{refused:?}"
    );
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
    assert_eq!(home.rows_of(root.path(), &thread), 0, "its copy taken back");
    // Its Agent's own turn was not cut off: it ends as it would have.
    let view = work
        .until(&thread, |v| v.turns[1].state != TurnState::Running)
        .await;
    assert_eq!(view.turns[1].state, TurnState::Done);
    assert_eq!(
        texts(&view)[2..],
        [
            "notice: Fake went on by itself.",
            "message: The task finished.",
        ]
    );

    // Once at rest, it moves.
    work.move_to(person, &thread, home.project).await.unwrap();
    assert!(home.lists(&thread).await && !work.lists(&thread).await);
    assert_eq!(home.thread(&thread).await.turns, view.turns);
}

#[tokio::test]
async fn a_fork_moves_once_it_has_run_with_a_session_of_its_own() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, first) = work.finish(None, "remember apples").await;
    work.finish(Some(&thread), "remember pears").await;
    let forked = work
        .call(person, "agents.fork", json!({ "turn": first.turns[0].id }))
        .await
        .unwrap();
    let fork = forked["thread"].clone();

    // Its session is still its source's, which says what came after.
    let refused = work.move_to(person, &fork, home.project).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("send it a message"), "{refused:?}");
    assert!(work.lists(&fork).await && !home.lists(&fork).await);

    work.finish(Some(&fork), "remember plums").await;
    work.move_to(person, &fork, home.project).await.unwrap();
    assert!(home.lists(&fork).await && !work.lists(&fork).await);
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_fork_gone_to_another_harness_before_its_session_opened_moves_without_its_sources() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let work = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, first) = work.finish(None, "remember apples").await;
    let (_, (source, _)) = ask_session(&work, Some(&thread)).await;
    let forked = work
        .call(person, "agents.fork", json!({ "turn": first.turns[0].id }))
        .await
        .unwrap();
    let fork = forked["thread"].clone();
    let data = |world: &World| {
        let projects = root.path().join(".data/projects");
        projects.join(world.project.to_string())
    };
    // Its first turn ran on Claude Code and ended before its session
    // opened, as when its process fails to start: the turn names the
    // account, and the fork's session is still its source's.
    let sql = rusqlite::Connection::open(data(&work).join("project.sqlite3")).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    let ran = sql.execute(
        "UPDATE agents_turns SET harness = 'claude-a' WHERE thread = ?1",
        rusqlite::params![fork.as_str().unwrap()],
    );
    assert_eq!(ran.unwrap(), 1);
    // Then it goes to another Harness, and keeps that session for the
    // way back.
    let switch = async |world: &World, harness: &str| {
        let params = json!({ "thread": fork, "harness": harness });
        world.call(person, "agents.switch", params).await
    };
    switch(&work, "other").await.unwrap();
    let (_, view) = work.finish(Some(&fork), "remember plums").await;
    assert_eq!(view.turns.last().unwrap().state, TurnState::Done);
    // Its source's transcript, as Claude Code keeps it in the Project's
    // data, which says what came after the fork too.
    let transcript = |world: &World| {
        let sessions = banda_harnesses::claude_sessions(&data(world));
        sessions.join(format!("{source}.jsonl"))
    };
    std::fs::create_dir_all(transcript(&work).parent().unwrap()).unwrap();
    std::fs::write(transcript(&work), "{\"said\":\"pears\"}\n").unwrap();

    work.move_to(person, &fork, home.project).await.unwrap();
    assert!(home.lists(&fork).await && !work.lists(&fork).await);
    assert!(
        !transcript(&home).exists(),
        "what its source said stays where its source is"
    );
    // Back on Claude Code there, it is handed its history, in a session of
    // its own.
    switch(&home, "claude-a").await.unwrap();
    let (session, read) = ask_read(&home, &fork).await;
    assert_ne!(session, source);
    assert!(read.contains("<history>"), "{read}");
}

#[tokio::test]
async fn a_moved_thread_takes_the_files_kept_for_its_messages_and_names_them_there() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let params = json!({ "name": "notes.md", "data": BASE64.encode("# notes") });
    let kept = work.call(person, "agents.keep", params).await.unwrap();
    let path = PathBuf::from(kept["path"].as_str().unwrap());
    let said = format!("read @{}", path.display());
    let (thread, _) = work.finish(None, &said).await;

    work.move_to(person, &thread, home.project).await.unwrap();

    // Named part by part, as the kernel names it: a `/` would stay in the
    // path on Windows, which the message names with `\`.
    let data = |world: &World| {
        let projects = root.path().join(".data").join("projects");
        projects.join(world.project.to_string())
    };
    let moved = data(&home).join(path.strip_prefix(data(&work)).unwrap());
    assert_eq!(std::fs::read_to_string(&moved).unwrap(), "# notes");
    let said = format!("message: read @{}", moved.display());
    assert_eq!(texts(&home.thread(&thread).await)[0], said);
    assert!(path.is_file(), "the old Project keeps its own");
}

#[tokio::test]
async fn a_moved_thread_names_its_parent_and_its_children_name_it_wherever_they_are() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (parent, view) = work.finish(None, "remember apples").await;
    let sent = work.write(agent_of(&view), None, "look around").await;
    let child = sent.unwrap()["task"].clone();
    work.until(&parent, settled(2)).await;
    let names = |listed: banda_agents::model::ListedThread| listed.parent.map(|p| json!(p));

    // The parent moves: its child here names it still, a Thread of
    // another Project now (ADR 0098, decision 24).
    work.move_to(person, &parent, home.project).await.unwrap();
    assert_eq!(names(work.listed(&child).await), Some(parent.clone()));
    assert_eq!(names(home.listed(&parent).await), None);
    // Then the child: it names its parent there too.
    work.move_to(person, &child, home.project).await.unwrap();
    assert_eq!(names(home.listed(&child).await), Some(parent.clone()));
}

#[tokio::test]
async fn a_moved_thread_takes_its_lanes_and_changed_lines_and_is_found_only_there() {
    use banda_agents::model::SubagentId;
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    // The notes go from one, two, three to one, 2, three, four.
    let (thread, view) = work.finish(None, "edit the notes").await;
    let turn = view.turns[0].id;
    // A lane of its turn, with an entry of its own, as its Harness's
    // sub-agent writes them (ADR 0103).
    let data = root.path().join(".data/projects");
    let sql = data.join(work.project.to_string()).join("project.sqlite3");
    let sql = rusqlite::Connection::open(sql).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    let (lane, anchor, read) = (SubagentId::new(), ItemId::new(), ItemId::new());
    let item = |id: ItemId, body: &Body, sub: Option<SubagentId>| {
        sql.execute(
            "INSERT INTO agents_items (id, thread, turn, author, at, body, sub)
             SELECT ?1, thread, turn, author, at, ?2, ?3 FROM agents_items
             WHERE turn = ?4 AND sub IS NULL ORDER BY rowid DESC LIMIT 1",
            rusqlite::params![id, serde_json::to_string(body).unwrap(), sub, turn],
        )
        .unwrap();
    };
    item(anchor, &Body::Subagent { subagent: lane }, None);
    let looked = Body::Tool {
        about: None,
        title: "Read notes.md".into(),
        tool: ToolKind::Read,
        status: ToolStatus::Done,
        content: Vec::new(),
        output: None,
        more: false,
    };
    item(read, &looked, Some(lane));
    sql.execute(
        "INSERT INTO agents_subagents (id, thread, turn, item, title, state, started_at)
         VALUES (?1, ?2, ?3, ?4, 'Read the notes', 'running', 1)",
        rusqlite::params![lane, thread.as_str().unwrap(), turn, anchor],
    )
    .unwrap();

    // While the lane works, the Thread stays.
    let refused = work
        .move_to(person, &thread, home.project)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("sub-agents end"), "{refused:?}");
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
    sql.execute(
        "UPDATE agents_subagents SET state = 'done', ended_at = 2 WHERE id = ?1",
        rusqlite::params![lane],
    )
    .unwrap();

    let before = work.thread(&thread).await;
    let lines = |listed: banda_agents::model::ListedThread| {
        let lines = listed.changed_lines?;
        Some((lines.added, lines.removed))
    };
    assert_eq!(lines(work.listed(&thread).await), Some((2, 1)));
    let found = async |world: &World| {
        let words = json!({ "words": "notes" });
        let found = world.call(person, "agents.search", words).await.unwrap();
        let found = found.as_array().unwrap().iter();
        found.map(|one| one["thread"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(found(&work).await, std::slice::from_ref(&thread));

    work.move_to(person, &thread, home.project).await.unwrap();

    let view = home.thread(&thread).await;
    assert_eq!(view.subagents, before.subagents, "its lanes");
    assert_eq!(view.subagents[0].id, lane);
    let ids = |view: &ThreadView| view.edits.iter().map(|one| one.id).collect::<Vec<_>>();
    assert_eq!(ids(&view), ids(&before), "their entries");
    assert_eq!(lines(home.listed(&thread).await), Some((2, 1)));
    // Its messages are found where it is, and no more where it was.
    assert_eq!(found(&home).await, std::slice::from_ref(&thread));
    assert!(found(&work).await.is_empty());
}

#[tokio::test]
async fn a_thread_is_never_deleted_as_it_moves_nor_moved_as_it_is_deleted() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    for delete_first in [false, true] {
        let (thread, _) = work.finish(None, "hello").await;
        work.archive(person, &thread, true).await.unwrap();
        let (moved, deleted) = if delete_first {
            let (deleted, moved) = tokio::join!(
                work.delete(person, &thread),
                work.move_to(person, &thread, home.project),
            );
            (moved, deleted)
        } else {
            tokio::join!(
                work.move_to(person, &thread, home.project),
                work.delete(person, &thread),
            )
        };
        // One of them goes, and the other finds it held, or gone.
        assert!(moved.is_ok() != deleted.is_ok(), "{moved:?} {deleted:?}");
        let refused = moved.as_ref().err().or(deleted.as_ref().err()).unwrap();
        assert!(
            matches!(refused.code, Code::Conflict | Code::NotFound),
            "{refused:?}"
        );
        // A deleted Thread has no copy left in the other Project.
        assert!(!work.lists(&thread).await);
        assert_eq!(home.lists(&thread).await, moved.is_ok());
    }
}

// A Thread moves with the lanes its Harness's sub-agents write (ADR 0103,
// step 1), and only once they ended.

impl World {
    /// How many rows of `thread` this Project's store holds: its own, its
    /// turns, its items and its lanes.
    fn rows_of(&self, root: &Path, thread: &Value) -> i64 {
        let data = root.join(".data/projects").join(self.project.to_string());
        let sql = rusqlite::Connection::open(data.join("project.sqlite3")).unwrap();
        sql.busy_timeout(Duration::from_secs(5)).unwrap();
        sql.query_row(
            "SELECT (SELECT COUNT(*) FROM agents_threads WHERE id = ?1)
                  + (SELECT COUNT(*) FROM agents_turns WHERE thread = ?1)
                  + (SELECT COUNT(*) FROM agents_items WHERE thread = ?1)
                  + (SELECT COUNT(*) FROM agents_subagents WHERE thread = ?1)",
            [thread.as_str().unwrap()],
            |row| row.get(0),
        )
        .unwrap()
    }
}

/// A Thread whose sub-agent ended moves with its lane: the lane, its own
/// entries and its edit read the same in the other Project, and no more
/// where it was.
#[tokio::test]
async fn a_thread_whose_sub_agent_ended_moves_with_its_lane_its_entries_and_its_edit() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (sent, before) = work.lanes_end(None, "sub-agents edit", 1).await;
    let thread = &sent["task"];
    let lane = &before.subagents[0];
    assert_eq!(lane.state, SubagentState::Done);
    let own = work.subagent(lane).await;
    assert!(!own.items.is_empty(), "its own entries");
    assert_eq!(before.edits.len(), 1, "its edit");
    // The files its turn changed, its sub-agent's edit among them, each
    // named apart from the folder it is in.
    let changes = async |world: &World| {
        let params = json!({ "thread": thread, "turn": sent["turn"] });
        let mut changed = world.call(person, "agents.changes", params).await.unwrap();
        let files = changed["files"].as_array_mut().unwrap();
        for file in files.iter_mut() {
            let path = file["path"].take();
            assert!(Path::new(path.as_str().unwrap()).ends_with("src/util.ts"));
        }
        (changed["turns"].take(), changed["files"].take())
    };
    let changed = changes(&work).await;
    let lines = |listed: banda_agents::model::ListedThread| {
        let lines = listed.changed_lines?;
        Some((lines.added, lines.removed))
    };
    // Kept as its turn ended, with what its sub-agent edited by then.
    let counted = lines(work.listed(thread).await);

    work.move_to(person, thread, home.project).await.unwrap();

    let view = home.thread(thread).await;
    assert_eq!(view.turns, before.turns);
    assert_eq!(view.items[..before.items.len()], before.items[..]);
    assert_eq!(view.subagents, before.subagents, "its lane");
    assert_eq!(view.edits, before.edits, "its edit");
    let moved = home.subagent(lane).await;
    assert_eq!(
        (moved.thread, moved.subagent, moved.items, moved.subagents),
        (own.thread, own.subagent, own.items, own.subagents),
        "its entries"
    );
    assert_eq!(changes(&home).await, changed);
    assert_eq!(lines(home.listed(thread).await), counted);
    let gone = work
        .call(person, "agents.subagent", json!({ "subagent": lane.id }))
        .await
        .unwrap_err();
    assert_eq!(gone.code, Code::NotFound, "{gone:?}");
    assert_eq!(work.rows_of(root.path(), thread), 0);
}

/// A Thread whose sub-agent works on after its turn ended stays where it
/// is, as one whose turn works, and nothing of it goes to the other
/// Project: its sub-agent goes on undisturbed, and once it ends, the
/// Thread moves with it (ADR 0103, decision 11).
#[tokio::test]
async fn a_thread_whose_sub_agent_works_after_its_turn_stays_and_nothing_of_it_is_copied() {
    let root = tempfile::tempdir().unwrap();
    let harnesses = harnesses_with(&[("FAKE_AGENT_OUTLIVES_BY", "3000")]);
    let work = World::new_with(root.path(), Agents::new(harnesses)).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (sent, view) = work.outlived(None, "sub-agents outlive").await;
    let thread = &sent["task"];
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));

    let refused = work
        .move_to(person, thread, home.project)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(
        refused.message,
        "A sub-agent of this Task is at work: move it once its sub-agents end."
    );
    assert!(work.lists(thread).await && !home.lists(thread).await);
    assert!(home.facts("thread.arrived").await.is_empty());
    assert!(work.facts("thread.left").await.is_empty());
    assert_eq!(home.rows_of(root.path(), thread), 0, "nothing of it there");
    // Its sub-agent was not cut off: it ends as it would have.
    let view = work.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(
        (lane.state, lane.why.as_deref()),
        (SubagentState::Done, None)
    );

    work.move_to(person, thread, home.project).await.unwrap();
    assert_eq!(home.thread(thread).await.subagents, view.subagents);
}

/// A Thread whose sub-agent asks after its turn ended stays where it is
/// until its Person answers, so the Question is answered where it was
/// asked; then it moves (ADR 0103, decision 8).
#[tokio::test]
async fn a_thread_whose_sub_agent_asks_after_its_turn_stays_until_it_is_answered() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let sent = work.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = work.until(thread, |v| asked(v).is_some()).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert_eq!(view.subagents[0].state, SubagentState::Asks);

    let refused = work
        .move_to(person, thread, home.project)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(
        refused.message,
        "This Task asks its Person: answer it before moving it."
    );
    assert!(work.lists(thread).await && !home.lists(thread).await);
    assert_eq!(home.rows_of(root.path(), thread), 0, "nothing of it there");

    let (question, _) = asked(&view).unwrap();
    work.answer(question, "allow-once").await;
    let view = work.until(thread, |v| lanes_ended(v, 1)).await;
    assert_eq!(view.subagents[0].state, SubagentState::Done);
    work.move_to(person, thread, home.project).await.unwrap();
    let moved = home.thread(thread).await;
    assert!(asked(&moved).is_none(), "answered where it was asked");
    assert_eq!(moved.subagents, view.subagents);
}

#[tokio::test]
async fn a_window_carries_a_thread_to_another_project_whole_and_its_session_goes_on_there() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, home_folder) = work.beside("Home").await;
    let work_folder = work.folder().await;
    let person = work.person();
    let shot = work
        .attach(person, "image/png", PNG, Some("shot.png"))
        .await
        .unwrap();
    let sent = work.send_images("what is this", &[&shot]).await;
    let thread = sent["task"].clone();
    work.ended(&sent).await;
    let (_, (session, _)) = ask_session(&work, Some(&thread)).await;
    let listed = work.listed(&thread).await;
    let before = work.thread(&thread).await;

    let packed = carry(&work, &home, &thread).await;
    // Packed and carried, it is still where it was, and not yet there.
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
    let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"] });
    let came = home
        .call(person, "agents.unpack_task", unpack)
        .await
        .unwrap();
    assert_eq!(came["thread"], thread);
    // A window that shows it marks it seen meanwhile: it leaves all the
    // same, and is there as it was packed.
    work.call(person, "agents.read", json!({ "thread": thread }))
        .await
        .unwrap();
    assert!(work.listed(&thread).await.seen.is_some());
    let leave = json!({ "move": packed["move"], "project": home.project });
    work.call(person, "agents.leave_task", leave).await.unwrap();

    // It left, and is there whole, and says it came.
    assert!(!work.lists(&thread).await);
    let left = work.facts("thread.left").await;
    assert_eq!(
        left.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "to": home.project })]
    );
    let there = home.listed(&thread).await;
    assert_eq!(there.thread, listed.thread, "the same Task, at its place");
    let view = home.thread(&thread).await;
    assert_eq!(view.turns, before.turns);
    assert_eq!(view.items[..before.items.len()], before.items[..]);
    assert_eq!(
        texts(&view)[before.items.len()..],
        [format!(
            "notice: Moved here from “Work”. Its Agent works in {} from now on; what it \
             changed in {} stays there.",
            home_folder.display(),
            work_folder.display()
        )]
    );
    let read = home
        .call(person, "agents.image", json!({ "image": shot["id"] }))
        .await
        .unwrap();
    assert_eq!(BASE64.decode(read["data"].as_str().unwrap()).unwrap(), PNG);
    let (_, (again, _)) = ask_session(&home, Some(&thread)).await;
    assert_eq!(again, session, "the same session");

    // The move left nothing of its artefact in either Project's data.
    fn files(folder: &Path, within: bool, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, name) = (entry.path(), entry.file_name());
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                files(&path, within || name == "moves", found);
            } else if within {
                found.push(name.to_string_lossy().into_owned());
            }
        }
    }
    let mut found = Vec::new();
    files(root.path(), false, &mut found);
    assert!(found.is_empty(), "{found:?}");
}

#[tokio::test]
async fn a_thread_that_went_on_as_it_was_carried_stays_and_its_copy_is_given_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, _) = work.finish(None, "hello").await;

    let packed = carry(&work, &home, &thread).await;
    let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"] });
    home.call(person, "agents.unpack_task", unpack)
        .await
        .unwrap();
    // It went on where it was before it left.
    work.finish(Some(&thread), "one more").await;
    let leave = json!({ "move": packed["move"], "project": home.project });
    let refused = work
        .call(person, "agents.leave_task", leave)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(work.lists(&thread).await && home.lists(&thread).await);

    // Looked at there, nothing went on with it.
    home.call(person, "agents.read", json!({ "thread": thread }))
        .await
        .unwrap();
    let back = json!({ "move": packed["move"] });
    home.call(person, "agents.give_back", back.clone())
        .await
        .unwrap();
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
    // Given back again, there is nothing to do.
    home.call(person, "agents.give_back", back).await.unwrap();
}

// A copy can still be given back for a day. An update between its landing
// and its give-back must still read what the previous engine kept.
#[tokio::test]
async fn a_copy_given_back_after_an_update_reads_a_version_three_landing() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (thread, _) = work.finish(None, "remember grapes").await;
    let packed = carry(&work, &home, &thread).await;
    let id = packed["move"].as_str().unwrap();
    let unpack = json!({ "move": id, "sha256": packed["sha256"] });
    home.call(work.person(), "agents.unpack_task", unpack)
        .await
        .unwrap();
    {
        // Version 3 kept only the Task, before adding its arrival notice.
        let (sql, _) = store_in(root.path(), home.project);
        let read = "SELECT came FROM agents_landed WHERE id = ?1";
        let raw: String = sql.query_row(read, [id], |row| row.get(0)).unwrap();
        let mut came: Value = serde_json::from_str(&raw).unwrap();
        let mut rows = came["members"][0][1].take();
        for table in rows.as_array_mut().unwrap() {
            if matches!(
                table["table"].as_str(),
                Some("agents_items" | "agents_notices")
            ) {
                table["rows"].as_array_mut().unwrap().pop().unwrap();
            }
        }
        let old = json!({ "from": work.project, "rows": rows, "words": false });
        let write = "UPDATE agents_landed SET came = ?1 WHERE id = ?2";
        assert_eq!(
            sql.execute(write, rusqlite::params![old.to_string(), id])
                .unwrap(),
            1
        );
    }
    home.call(work.person(), "agents.give_back", json!({ "move": id }))
        .await
        .unwrap();
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
}

/// What tells of a landing goes after a day, as its Project opens: but that a
/// Task came from another Project of this machine stays while the Task does.
#[test]
fn a_landing_is_kept_a_day_or_while_a_task_of_this_machine_is_here() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart_with(
        root.path(),
        || Agents::new(harnesses()),
        async |work| {
            let (away, _) = work.finish(None, "hello").await;
            let (thread, _) = work.finish(None, "hello").await;
            (away, thread)
        },
        |_, project, (away, thread)| {
            let gone = json!(banda_agents::model::ThreadId::new());
            let (sql, _) = store_in(root.path(), project);
            let keep = "INSERT INTO agents_landed (id, thread, came, at) VALUES (?1, ?2, ?3, 0)";
            for (id, thread, came) in [
                ("from another machine", Some(away), Some("{}")),
                ("given back", None, None),
                ("from here, its Task gone", Some(&gone), None),
                ("from here", Some(thread), None),
            ] {
                let thread = thread.map(|one| one.as_str().unwrap());
                sql.execute(keep, rusqlite::params![id, thread, came])
                    .unwrap();
            }
        },
        async |work, (_, thread)| {
            work.thread(&thread).await;
            let (sql, _) = store_in(root.path(), work.project);
            let kept = "SELECT group_concat(id) FROM agents_landed";
            let kept: String = sql.query_row(kept, [], |row| row.get(0)).unwrap();
            assert_eq!(kept, "from here");
        },
    );
}

// A Task whose first landing was not heard of moves again and leaves: the
// word that gives the first copy back, come late, takes nothing out (#3938).
#[tokio::test]
async fn a_copy_given_back_late_is_not_the_task_that_moved_there_since() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, _) = work.finish(None, "hello").await;

    let mut packed = Vec::new();
    for _ in 0..2 {
        let one = carry(&work, &home, &thread).await;
        let unpack = json!({ "move": one["move"], "sha256": one["sha256"] });
        home.call(person, "agents.unpack_task", unpack)
            .await
            .unwrap();
        packed.push(one["move"].clone());
    }
    let leave = json!({ "move": packed[1], "project": home.project });
    work.call(person, "agents.leave_task", leave).await.unwrap();
    home.call(person, "agents.give_back", json!({ "move": packed[0] }))
        .await
        .unwrap();
    assert!(!work.lists(&thread).await && home.lists(&thread).await);
}

// Given back before it landed, as where the road broke off while it did, a
// Task lands no more (#3938).
#[tokio::test]
async fn a_copy_given_back_before_it_lands_does_not_land() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, _) = work.finish(None, "hello").await;
    let packed = carry(&work, &home, &thread).await;
    home.call(
        person,
        "agents.give_back",
        json!({ "move": packed["move"] }),
    )
    .await
    .unwrap();
    let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"] });
    let refused = home.call(person, "agents.unpack_task", unpack).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
}

#[tokio::test]
async fn only_a_person_carries_a_thread_and_only_whole_and_in_order() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, view) = work.finish(None, "hello").await;

    let agent = agent_of(&view);
    let refused = work
        .call(agent, "agents.pack_task", json!({ "thread": thread }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");

    let packed = carry(&work, &home, &thread).await;
    // A piece that is not the next one is refused; one kept already is not.
    let skips = json!({ "move": packed["move"], "at": 1u64 << 40, "data": "aGk=" });
    let refused = home
        .call(person, "agents.take_piece", skips)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    let again = json!({ "move": packed["move"], "at": 0, "data": "" });
    home.call(person, "agents.take_piece", again).await.unwrap();
    // Another hash is not the Thread that was packed.
    let other = json!({ "move": packed["move"], "sha256": "00" });
    let refused = home
        .call(person, "agents.unpack_task", other)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(!home.lists(&thread).await);
    // No move is no path.
    let nowhere = json!({ "move": "../x", "at": 0 });
    let refused = work
        .call(person, "agents.packed", nowhere)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
}

#[tokio::test]
async fn a_window_carries_the_bundle_of_a_folders_work_beside_its_thread() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, _) = work.finish(None, "hello").await;
    let packed = carry(&work, &home, &thread).await;
    let id = packed["move"].as_str().unwrap();

    // The Git App wrote the folder's work beside the Thread's artefact.
    fn named(folder: &Path, name: &str) -> Option<PathBuf> {
        for entry in std::fs::read_dir(folder).ok()?.flatten() {
            let path = entry.path();
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                if let Some(found) = named(&path, name) {
                    return Some(found);
                }
            } else if entry.file_name() == name {
                return Some(path);
            }
        }
        None
    }
    let artefact = named(root.path(), &format!("{id}.tar")).unwrap();
    let bundle = artefact.with_extension("bundle");
    std::fs::write(&bundle, b"a bundle").unwrap();

    let ask = json!({ "move": id, "part": "folder", "at": 0 });
    let piece = work.call(person, "agents.packed", ask).await.unwrap();
    assert_eq!(piece["more"], json!(false));
    let take = json!({ "move": id, "part": "folder", "at": 0, "data": piece["data"] });
    home.call(person, "agents.take_piece", take).await.unwrap();
    let carried = named(root.path(), &format!("{id}.bundle.part")).unwrap();
    assert_eq!(std::fs::read(&carried).unwrap(), b"a bundle");
    assert_ne!(carried.parent(), bundle.parent(), "in the other Project");

    // It goes with the artefact as the Thread leaves.
    let unpack = json!({ "move": id, "sha256": packed["sha256"] });
    home.call(person, "agents.unpack_task", unpack)
        .await
        .unwrap();
    let leave = json!({ "move": id, "project": home.project });
    work.call(person, "agents.leave_task", leave).await.unwrap();
    assert!(!bundle.exists() && !artefact.exists());
    assert!(carried.is_file(), "the Git App's to unpack and take away");
}
