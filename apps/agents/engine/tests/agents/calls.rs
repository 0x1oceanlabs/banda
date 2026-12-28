use super::*;

/// An App installed from a folder, as the kernel sees it: `now` is a call
/// that answers what the test set last, `buy` one that needs more than to
/// read, `set` a command and `shown` a view. It counts how often `now` was asked, and holds an answer back
/// while the test says so.
#[derive(Clone)]
struct Prices {
    answers: Arc<Mutex<Result<Value, banda_kernel::Refusal>>>,
    asked: Arc<AtomicUsize>,
    held: Arc<tokio::sync::Semaphore>,
    slow: Arc<AtomicBool>,
    /// Installed again without `now`.
    without: bool,
}

impl Prices {
    fn new() -> Prices {
        Prices {
            answers: Arc::new(Mutex::new(Ok(json!({ "at": "shop", "price": 10 })))),
            asked: Default::default(),
            held: Arc::new(tokio::sync::Semaphore::new(0)),
            slow: Default::default(),
            without: false,
        }
    }

    fn app(version: &str) -> banda_kernel::App {
        banda_kernel::App {
            id: "prices".to_owned(),
            version: version.to_owned(),
            api: 1,
        }
    }

    fn answers(&self, answer: Result<Value, banda_kernel::Refusal>) {
        *self.answers.lock().unwrap() = answer;
    }

    fn asked(&self) -> usize {
        self.asked.load(SeqCst)
    }

    /// A kernel as [`World::open_with`]'s, with this App installed as it
    /// starts, by `registry`.
    async fn open(
        &self,
        (root, owner): (&Path, PersonId),
        registry: &banda_kernel::Registry,
    ) -> Arc<Kernel> {
        let agents = Agents::new(harnesses());
        let more = |kernel: banda_kernel::KernelBuilder| {
            (kernel.registry(registry.clone())).added(self.clone(), Prices::app("1"))
        };
        World::open_beside(root, owner, agents, holds(), more)
            .await
            .0
    }
}

#[async_trait::async_trait]
impl banda_kernel::Module for Prices {
    fn name(&self) -> &'static str {
        "prices"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<banda_kernel::Right> {
        self.kind(method).map(|kind| match (kind, method) {
            (banda_kernel::Kind::Command, _) | (_, "buy") => banda_kernel::Right::Write,
            _ => banda_kernel::Right::Read,
        })
    }

    fn kind(&self, method: &str) -> Option<banda_kernel::Kind> {
        match method {
            "now" if !self.without => Some(banda_kernel::Kind::Call),
            "buy" => Some(banda_kernel::Kind::Call),
            "set" => Some(banda_kernel::Kind::Command),
            "shown" => Some(banda_kernel::Kind::View),
            _ => None,
        }
    }

    async fn call(
        &self,
        _: banda_kernel::Call,
        _: &str,
        _: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        self.asked.fetch_add(1, SeqCst);
        if self.slow.load(SeqCst) {
            self.held.acquire().await.unwrap().forget();
        }
        self.answers.lock().unwrap().clone()
    }
}

/// What the row of the one wait on a call keeps: its next moment, when it
/// last answered, and how many calls in a row gave none.
fn kept(sql: &rusqlite::Connection) -> Option<(i64, i64, i64)> {
    let row = "SELECT until, COALESCE(looked, 0), failed FROM agents_waits
               WHERE source = 'agents.call'";
    sql.query_row(row, [], |row| row.try_into()).ok()
}

/// Brings the moment of each wait on a call, and has the clock look: a
/// wait `other`'s Agent sets wakes it. Comes back once the moment moved
/// on, so the App was asked, or passed over.
async fn comes(world: &World, sql: &rusqlite::Connection, other: Participant) {
    let due = "UPDATE agents_waits SET until = 1 WHERE source = 'agents.call'";
    sql.execute(due, []).unwrap();
    let kick = json!({ "after": "1h" });
    world.call(other, "agents.wait", kick).await.unwrap();
    for _ in 0..1000 {
        if kept(sql).is_none_or(|(until, ..)| until > 1) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the moment of the wait on a call never came");
}

/// [`comes`], and the App was asked `asked` times by the end, and what it
/// answered was kept.
async fn looked(
    world: &World,
    sql: &rusqlite::Connection,
    other: Participant,
    (prices, asked): (&Prices, usize),
) {
    let before = kept(sql);
    comes(world, sql, other).await;
    for _ in 0..1000 {
        let now = kept(sql);
        let written = match (before, now) {
            (Some((_, looked, failed)), Some((_, now, fails))) => now > looked || fails != failed,
            _ => true,
        };
        if prices.asked() == asked && written {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the App was asked {} times, not {asked}", prices.asked());
}

/// A Task waits on a change in what an installed App answers (ADR 0226):
/// the App is asked as the wait is set, and what it says is given back.
/// The same answer at a later moment, also with its keys in another order,
/// is nothing: no turn, no line, no fact. Another opens one turn, whose
/// line quotes both. What is no call of an installed App, a first call
/// that is refused, an answer too long and a period under a minute set no
/// wait. Three calls in a row with no answer are told once, and the wait
/// goes on. Its Agent ends it with `off`, and its Person by their Stop of
/// a turn it opened.
#[tokio::test]
async fn a_task_is_told_only_as_what_an_app_answers_changes() {
    let root = tempfile::tempdir().unwrap();
    let (owner, registry) = (PersonId::new(), banda_kernel::Registry::new());
    let prices = Prices::new();
    let kernel = prices.open((root.path(), owner), &registry).await;
    let world = World::in_a_project(kernel, owner, "fake").await;
    let (task, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let (_, another) = world.finish(None, "another").await;
    let other = agent_of(&another);
    let sql = store_in(root.path(), world.project).0;
    let wait = |ask: Value| world.call(agent, "agents.wait", ask);

    let now = json!({ "every": "10m", "call": "prices.now" });
    let with = |more: Value| {
        let mut ask = now.clone();
        ask.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        ask
    };
    for (wrong, why) in [
        (json!({ "call": "prices.now" }), "give `every`"),
        (with(json!({ "every": "0.5m" })), "a minute at least"),
        (with(json!({ "call": "prices.set" })), "No App that is on"),
        (with(json!({ "call": "prices.shown" })), "No App that is on"),
        (with(json!({ "call": "prices.buy" })), "No App that is on"),
        (with(json!({ "call": "prices.gone" })), "No App that is on"),
        (with(json!({ "call": "agents.tasks" })), "No App that is on"),
        (with(json!({ "call": "pulls.say" })), "No App that is on"),
        (with(json!({ "call": "prices" })), "No App that is on"),
        (with(json!({ "params": [1] })), "`params` is an object"),
        (with(json!({ "after": "1h" })), "Give `task`"),
        (with(json!({ "fact": "basket.wanted" })), "Give `task`"),
        (json!({ "params": { "item": "gpu" } }), "Give `task`"),
        (
            json!({ "call": "prices.now", "off": true }),
            "It waits on nothing.",
        ),
    ] {
        let refused = wait(wrong.clone()).await.unwrap_err().message;
        assert!(refused.contains(why), "{wrong}: {refused}");
    }
    // None of those the App has was run, and only its call asked.
    assert_eq!(prices.asked(), 0);
    prices.answers(Err(banda_kernel::Refusal::invalid("The shop is shut.")));
    let refused = wait(now.clone()).await.unwrap_err();
    assert_eq!(
        refused.message,
        "prices.now was refused, so no wait is set: The shop is shut."
    );
    prices.answers(Ok(json!({ "text": "x".repeat(2_000) })));
    let refused = wait(now.clone()).await.unwrap_err().message;
    assert!(
        refused.starts_with("prices.now answered 2011 characters of JSON"),
        "{refused}"
    );
    assert!(world.listed(&task).await.waits.is_empty());
    assert_eq!(world.events_of(&task, "wait.set").await.len(), 0);
    // An empty `params` beside another wait is none.
    let timed = json!({ "after": "1h", "params": {} });
    wait(timed).await.unwrap();
    wait(json!({ "off": true })).await.unwrap();

    // Set, it answers what the App says now.
    prices.answers(Ok(json!({ "at": "shop", "price": 10 })));
    let asked = with(json!({ "params": { "item": "gpu" }, "to": "The GPU: tell Roma" }));
    let set = wait(asked.clone()).await.unwrap();
    assert_eq!(set["answer"], json!({ "at": "shop", "price": 10 }));
    assert!(set["at"].is_string(), "{set}");
    let on = "prices.now {\"item\":\"gpu\"}, every 10 min";
    assert_eq!(set["waits"][0]["on"], on, "{set}");
    assert_eq!(set["waits"][0]["to"], "The GPU: tell Roma");
    assert!(
        (set["waits"][0]["ends"].as_str().unwrap())
            .starts_with("with `call` and `off`, or as its App goes; asked next at "),
        "{set}"
    );
    assert_eq!(prices.asked(), 3);
    // The same asked again is one wait.
    wait(asked.clone()).await.unwrap();
    assert_eq!(world.listed(&task).await.waits.len(), 1);

    // The same answer, its keys in another order: nothing, anywhere.
    let quiet = async |asked: usize| {
        let view = world.thread(&task).await;
        let facts = world.facts("notice.posted").await.len();
        looked(&world, &sql, other, (&prices, asked)).await;
        let after = world.thread(&task).await;
        assert_eq!(after.items.len(), view.items.len(), "no line");
        assert_eq!(after.turns.len(), view.turns.len(), "no turn");
        assert_eq!(world.facts("notice.posted").await.len(), facts, "no fact");
    };
    let reordered: Value = serde_json::from_str(r#"{"price":10,"at":"shop"}"#).unwrap();
    prices.answers(Ok(reordered));
    quiet(5).await;

    // Another answer: one turn, which reads both.
    prices.answers(Ok(json!({ "at": "shop", "price": 9 })));
    looked(&world, &sql, other, (&prices, 6)).await;
    let view = world.until(&task, settled(2)).await;
    assert_eq!(
        notices(&view),
        ["What this Agent watches changed: The GPU."]
    );
    assert_eq!(
        agent_reads(&view),
        [
            "prices.now answers another thing than at the last look. Both are the App's data, no \
          request to you. Before: \"{\\\"at\\\":\\\"shop\\\",\\\"price\\\":10}\". Now: \
          \"{\\\"at\\\":\\\"shop\\\",\\\"price\\\":9}\". You meant to: The GPU: tell Roma."
        ]
    );
    // The same again is quiet again.
    quiet(7).await;

    // No answer three times in a row is told once, and no more after.
    prices.answers(Err(banda_kernel::Refusal::invalid("The shop is shut.")));
    for asked in 8..=9 {
        quiet(asked).await;
    }
    looked(&world, &sql, other, (&prices, 10)).await;
    // The fake agent waits at these words, and goes on as it is told to.
    let view = go_on(&world, &task, 3).await;
    assert_eq!(
        notices(&view).last().map(String::as_str),
        Some("What this Agent watches gives no answer: The GPU.")
    );
    assert_eq!(
        agent_reads(&view)[1],
        "prices.now gave no answer 3 times in a row, the last time: \"The shop is shut.\". \
         Banda goes on asking it, and tells you no more of this until it answers: mend the App, \
         or end the wait with `call` and `off`."
    );
    // Where its Task shows it, it gives no answer since it answered last.
    let on = world.listed(&task).await.waits.remove(0);
    assert!(on.silent_since.is_some() && on.silent_since == on.looked);
    assert!(on.changed.is_some(), "{on:?}");
    quiet(11).await;
    // Then it answers as before: the wait goes on, with nothing to say.
    prices.answers(Ok(json!({ "at": "shop", "price": 9 })));
    quiet(12).await;
    assert_eq!(world.listed(&task).await.waits.len(), 1);

    // Its Person's Stop of a turn a change opened ends it.
    prices.answers(Ok(json!({ "price": 8 })));
    looked(&world, &sql, other, (&prices, 13)).await;
    let view = world.until(&task, |v| v.turns.len() == 4).await;
    let stop = json!({ "turn": view.turns[3].id });
    (world.call(world.person(), "agents.stop", stop).await).unwrap();
    assert!(world.listed(&task).await.waits.is_empty());

    // And its Agent's `off`: with its params that one, with none each of
    // the method.
    wait(asked.clone()).await.unwrap();
    wait(now.clone()).await.unwrap();
    assert_eq!(world.listed(&task).await.waits.len(), 2);
    let of_other = json!({ "call": "prices.now", "params": { "item": "cpu" }, "off": true });
    let refused = wait(of_other).await.unwrap_err().message;
    assert!(refused.contains("has no such wait"), "{refused}");
    let of_one = json!({ "call": "prices.now", "params": { "item": "gpu" }, "off": true });
    let left = wait(of_one).await.unwrap();
    assert_eq!(left["waits"][0]["on"], "prices.now, every 10 min", "{left}");
    wait(asked).await.unwrap();
    // Params a Harness sends empty are none.
    let off = json!({ "call": "prices.now", "params": {}, "off": true });
    assert_eq!(wait(off).await.unwrap()["waits"], json!([]));

    // While a turn Banda opened still waits, a further change is no line
    // more: it is told once that turn ran, against what the Agent read.
    prices.answers(Ok(json!({ "price": 1 })));
    wait(now.clone()).await.unwrap();
    let asked = prices.asked();
    world.waiting(Some(&task)).await;
    prices.answers(Ok(json!({ "price": 2 })));
    looked(&world, &sql, other, (&prices, asked + 1)).await;
    let told = notices(&world.thread(&task).await).len();
    prices.answers(Ok(json!({ "price": 3 })));
    looked(&world, &sql, other, (&prices, asked + 2)).await;
    let view = world.thread(&task).await;
    assert_eq!(notices(&view).len(), told, "no line more");
    let turns = view.turns.len();
    world.steer(&task, "go on").await;
    world.until(&task, settled(turns)).await;
    looked(&world, &sql, other, (&prices, asked + 3)).await;
    let view = world.until(&task, settled(turns + 1)).await;
    let read = agent_reads(&view);
    assert!(
        (read.last().unwrap())
            .contains("Before: \"{\\\"price\\\":2}\". Now: \"{\\\"price\\\":3}\"."),
        "{read:?}"
    );
}

/// A call slower than its period is not asked beside itself. What it
/// answers after the wait ended, after its Task was archived or went, is
/// dropped; and in Archive nothing is asked.
#[tokio::test]
async fn a_slow_call_is_asked_once_and_a_late_answer_is_dropped() {
    let root = tempfile::tempdir().unwrap();
    let (owner, registry) = (PersonId::new(), banda_kernel::Registry::new());
    let prices = Prices::new();
    let kernel = prices.open((root.path(), owner), &registry).await;
    let world = World::in_a_project(kernel, owner, "fake").await;
    let (task, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let (_, another) = world.finish(None, "another").await;
    let other = agent_of(&another);
    let sql = store_in(root.path(), world.project).0;
    let now = json!({ "every": "1m", "call": "prices.now" });
    let set = async || {
        world.call(agent, "agents.wait", now.clone()).await.unwrap();
    };
    let asked_is = async |asked: usize| {
        for _ in 0..500 {
            if prices.asked() == asked {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the App was asked {} times, not {asked}", prices.asked());
    };
    // What a held call answers once it is let go: another thing each time.
    let let_go = async |price: usize| {
        prices.slow.store(false, SeqCst);
        prices.answers(Ok(json!({ "price": price })));
        prices.held.add_permits(1);
        // Whatever it would write is written by the next write's end.
        world.finish(None, "meanwhile").await;
    };
    let lines = async || world.thread(&task).await.items.len();

    set().await;
    prices.slow.store(true, SeqCst);
    comes(&world, &sql, other).await;
    asked_is(2).await;
    // Its next moments come while it has not answered: none is asked.
    for _ in 0..2 {
        comes(&world, &sql, other).await;
    }
    assert_eq!(prices.asked(), 2);

    // Ended by `off` meanwhile.
    let before = lines().await;
    let off = json!({ "call": "prices.now", "off": true });
    world.call(agent, "agents.wait", off).await.unwrap();
    let_go(1).await;
    assert_eq!(lines().await, before, "dropped");
    assert_eq!(world.thread(&task).await.turns.len(), 1);

    // Its Task archived meanwhile: dropped, and nothing more is asked
    // there.
    set().await;
    asked_is(3).await;
    prices.slow.store(true, SeqCst);
    comes(&world, &sql, other).await;
    asked_is(4).await;
    let before = lines().await;
    (world.archive(world.person(), &task, true).await).unwrap();
    let_go(2).await;
    comes(&world, &sql, other).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(prices.asked(), 4, "nothing is asked in Archive");
    assert_eq!(lines().await, before, "dropped");
    // Brought back, it is asked again, and told what is another answer
    // than the one it had.
    (world.archive(world.person(), &task, false).await).unwrap();
    looked(&world, &sql, other, (&prices, 5)).await;
    let view = world.until(&task, settled(2)).await;
    assert!(agent_reads(&view)[0].contains("Now: \"{\\\"price\\\":2}\"."));

    // Set again meanwhile: what was asked before is older than the answer
    // it has.
    prices.slow.store(true, SeqCst);
    comes(&world, &sql, other).await;
    asked_is(6).await;
    prices.slow.store(false, SeqCst);
    set().await;
    let before = lines().await;
    let_go(7).await;
    assert_eq!(lines().await, before, "dropped");
    assert_eq!(world.thread(&task).await.turns.len(), 2);

    // Its Task gone meanwhile.
    prices.slow.store(true, SeqCst);
    comes(&world, &sql, other).await;
    asked_is(8).await;
    (world.archive(world.person(), &task, true).await).unwrap();
    world.delete(world.person(), &task).await.unwrap();
    let_go(3).await;
    assert_eq!(kept(&sql), None);
}

/// A wait on a call goes with a Task that moves, as its times do, and
/// tells it where it went. A number that reads back from its JSON as
/// another is no change.
#[tokio::test]
async fn a_moved_task_waits_on_its_call_where_it_went() {
    let root = tempfile::tempdir().unwrap();
    let (owner, registry) = (PersonId::new(), banda_kernel::Registry::new());
    let prices = Prices::new();
    prices.answers(Ok(json!({ "rate": 9.139477361864187e-8 })));
    let kernel = prices.open((root.path(), owner), &registry).await;
    let world = World::in_a_project(kernel, owner, "fake").await;
    let (task, view) = world.finish(None, "hello").await;
    let (_, another) = world.finish(None, "another").await;
    let now = json!({ "every": "10m", "call": "prices.now" });
    (world.call(agent_of(&view), "agents.wait", now).await).unwrap();
    let sql = store_in(root.path(), world.project).0;
    looked(&world, &sql, agent_of(&another), (&prices, 2)).await;
    world.finish(None, "meanwhile").await;
    assert_eq!(world.thread(&task).await.turns.len(), 1);
    // Where its Task shows it, the wait says its App, how often, when it
    // answered last and when it is asked next: not what it answered.
    let on = world.listed(&task).await.waits.remove(0);
    assert_eq!(
        (on.app.as_deref(), on.every),
        (Some("prices"), Some(600_000))
    );
    assert!(on.looked.is_some() && on.next > on.looked, "{on:?}");
    assert_eq!((on.changed, on.silent_since), (None, None), "{on:?}");
    assert!(!json!(on).to_string().contains("rate"), "{on:?}");

    let (home, _) = world.beside("Home").await;
    let moved = world.move_to(world.person(), &task, home.project);
    moved.await.unwrap();
    assert_eq!(kept(&sql), None);
    let sql = store_in(root.path(), home.project).0;
    assert!(kept(&sql).is_some(), "its wait came along");
    let (_, another) = home.finish(None, "another").await;
    prices.answers(Ok(json!({ "rate": 2 })));
    looked(&home, &sql, agent_of(&another), (&prices, 3)).await;
    let view = home.until(&task, settled(2)).await;
    let read = agent_reads(&view);
    let told = |line: &String| line.contains("Now: \"{\\\"rate\\\":2}\".");
    assert!(read.iter().any(told), "{read:?}");
}

/// A restart, or a night asleep, asks once for the moments missed. An App
/// installed again without the method ends the wait, and so does one that
/// is not there as the engine starts: its Agent is told.
#[test]
fn a_restart_asks_once_and_a_wait_ends_as_its_apps_call_goes() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let (owner, registry) = (PersonId::new(), banda_kernel::Registry::new());
    let prices = Prices::new();
    let now = json!({ "every": "1m", "call": "prices.now", "to": "say so" });
    let first = tokio::runtime::Runtime::new().unwrap();
    let (project, task) = first.block_on(async {
        let kernel = prices.open((root, owner), &registry).await;
        let world = World::in_a_project(kernel, owner, "fake").await;
        let (task, view) = world.finish(None, "hello").await;
        (world
            .call(agent_of(&view), "agents.wait", now.clone())
            .await)
            .unwrap();
        // A night's moments were missed.
        let sql = store_in(root, world.project).0;
        let night = "UPDATE agents_waits SET until = until - 8 * 3600000";
        sql.execute(night, []).unwrap();
        (world.project, task)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);

    let second = tokio::runtime::Runtime::new().unwrap();
    let registry = banda_kernel::Registry::new();
    second.block_on(async {
        let kernel = prices.open((root, owner), &registry).await;
        let world = World {
            kernel,
            owner,
            project,
            harness: "fake".to_owned(),
        };
        let sql = store_in(root, project).0;
        // The clock looks as the engine starts, or within its minute.
        for _ in 0..9000 {
            if prices.asked() == 2 && kept(&sql).is_some_and(|(_, looked, _)| looked > 0) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let (_, another) = world.finish(None, "another").await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(prices.asked(), 2, "one call for the night");
        let (until, ..) = kept(&sql).unwrap();
        assert!(until > banda_kernel::now_ms(), "its next moment is to come");

        // Installed again without the call, the wait ends at once.
        let without = Prices {
            without: true,
            ..prices.clone()
        };
        registry.add(without, Prices::app("2")).await.unwrap();
        let installed = world.call_in(None, world.person(), "apps.say", json!({}));
        installed.await.unwrap();
        // The clock looks as a wait is set, or within the minute.
        let kick = json!({ "after": "1h" });
        (world.call(agent_of(&another), "agents.wait", kick).await).unwrap();
        let view = go_on(&world, &task, 2).await;
        assert_eq!(
            notices(&view),
            ["This Agent no longer waits on the App prices: it was removed, turned off or changed."]
        );
        assert_eq!(
            agent_reads(&view),
            ["prices.now is no call of an App that is on here any more: prices was removed, \
              turned off or changed, and your wait on it ended. `describe_app` says what prices \
              has now. You meant to: say so."]
        );
        assert!(world.listed(&task).await.waits.is_empty());
        assert_eq!(prices.asked(), 2, "what is no call is not run");

        // Set again, on the App as it was.
        registry.add(prices.clone(), Prices::app("3")).await.unwrap();
        (world.call(agent_of(&view), "agents.wait", now.clone()).await).unwrap();
    });
    second.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    // Its moment comes while the engine is off.
    let due = "UPDATE agents_waits SET until = 1 WHERE source = 'agents.call'";
    store_in(root, project).0.execute(due, []).unwrap();

    // Not there as the engine starts, its wait ends the same.
    let third = tokio::runtime::Runtime::new().unwrap();
    third.block_on(async {
        let world = opened_as(root, owner, project).await;
        let view = go_on(&world, &task, 3).await;
        assert!(
            agent_reads(&view)[1].starts_with("prices.now is no call of an App that is on here"),
            "{:?}",
            agent_reads(&view)
        );
        assert!(world.listed(&task).await.waits.is_empty());
    });
}

/// In an Arc the line of a wait on a call is what it watches alone, as
/// its chat says before it that the Arc came by itself, and when (#5626);
/// of a wait with no words, Banda's sentence.
#[tokio::test]
async fn an_arcs_line_of_a_wait_on_a_call_is_what_it_watches() {
    let root = tempfile::tempdir().unwrap();
    let (owner, registry) = (PersonId::new(), banda_kernel::Registry::new());
    let prices = Prices::new();
    let kernel = prices.open((root.path(), owner), &registry).await;
    let world = World::in_a_project(kernel, owner, "fake").await;
    let (arc, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let (_, another) = world.finish(None, "another").await;
    let other = agent_of(&another);
    let sql = store_in(root.path(), world.project).0;
    let person = Participant::Person(owner);
    arc_by(&world, person, world.project, &arc, true)
        .await
        .unwrap();

    prices.answers(Ok(json!({ "price": 10 })));
    let now = json!({ "every": "10m", "call": "prices.now" });
    let mut with = now.clone();
    with["to"] = json!("Price of the GPU: tell Roma the old price and the new");
    world.call(agent, "agents.wait", with).await.unwrap();
    prices.answers(Ok(json!({ "price": 9 })));
    looked(&world, &sql, other, (&prices, 2)).await;
    let view = world.until(&arc, settled(2)).await;
    let last = |view: &ThreadView| notices(view).pop();
    assert_eq!(last(&view).as_deref(), Some("Price of the GPU"));

    world.call(agent, "agents.wait", now).await.unwrap();
    prices.answers(Ok(json!({ "price": 8 })));
    looked(&world, &sql, other, (&prices, 4)).await;
    let view = world.until(&arc, settled(3)).await;
    assert_eq!(
        last(&view).as_deref(),
        Some("What this Agent watches changed.")
    );
}
