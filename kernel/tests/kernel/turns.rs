//! What an Agent has open ends as a turn of another Person's starts in its
//! Task, before that turn's Harness hears a word (`kernel/src/gates.rs`).

use super::*;
use std::collections::HashMap;
use tokio::sync::{RwLock, mpsc};
use tokio::task::JoinHandle;

const ANOTHERS: &str = "This stream was opened for another person. Open it again.";

/// Keeps Tasks and whose their turns are in its own table, as the agents
/// module does, and gives a stream what the test puts in it.
#[derive(Clone, Default)]
struct Turns {
    projects: Arc<Mutex<Vec<ModuleProject>>>,
    /// What each stream `watch` opened gives, by its name.
    feeds: Arc<Mutex<HashMap<String, mpsc::Sender<Value>>>>,
    /// A read of whose turn runs waits while this is held, and a stream
    /// opens once the other is not.
    reading: Arc<RwLock<()>>,
    opening: Arc<RwLock<()>>,
    /// Whether that read fails, and how many there were.
    fails: Arc<AtomicBool>,
    reads: Arc<AtomicUsize>,
    /// How often it said that the standing of a Task's Agent fell.
    fell: Arc<AtomicUsize>,
    passes: Arc<Mutex<Vec<Pass>>>,
}

#[async_trait::async_trait]
impl Module for Turns {
    fn name(&self) -> &'static str {
        "turns"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[
            "CREATE TABLE turns_ran (id INTEGER PRIMARY KEY, task TEXT NOT NULL, person TEXT NOT NULL);
           CREATE TABLE turns_of (ran INTEGER REFERENCES turns_ran (id) DEFERRABLE INITIALLY DEFERRED)",
        ]
    }

    fn right(&self, method: &str) -> Option<Right> {
        matches!(method, "watch" | "pass").then_some(Right::Read)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "watch" => Some(Kind::Stream),
            "pass" => Some(Kind::Call),
            _ => None,
        }
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        self.projects.lock().unwrap().push(project);
        Ok(())
    }

    async fn stream(&self, _call: Call, _: &str, params: Value) -> Result<Stream, Refusal> {
        drop(self.opening.read().await);
        let (feed, pieces) = mpsc::channel(1);
        let name = params["name"].as_str().unwrap().to_owned();
        self.feeds.lock().unwrap().insert(name, feed);
        Ok(pieces)
    }

    async fn call(&self, call: Call, _: &str, params: Value) -> Result<Value, Refusal> {
        let (agent, task) = decode::<(AgentId, Option<Uuid>)>(params)?;
        let pass = call.project().pass(agent, task, None)?;
        let secret = pass.secret().to_owned();
        self.passes.lock().unwrap().push(pass);
        Ok(json!(secret))
    }
}

#[async_trait::async_trait]
impl banda_kernel::Starters for Turns {
    fn module(&self) -> &'static str {
        "turns"
    }

    async fn acts_for(
        &self,
        project: &ModuleProject,
        _agent: AgentId,
        task: Option<Uuid>,
    ) -> Result<Option<(Uuid, Vec<Option<PersonId>>, bool)>, Error> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        drop(self.reading.read().await);
        if self.fails.load(Ordering::SeqCst) {
            return Err(Error::Closed);
        }
        let Some(task) = task else { return Ok(None) };
        let persons = project.read(move |sql| {
            let whose = "SELECT person FROM turns_ran WHERE task = ?1 ORDER BY id DESC LIMIT 1";
            Ok(sql.query_row(whose, [task.to_string()], |row| row.get::<_, PersonId>(0))?)
        });
        let now = Some(persons.await?);
        Ok(Some((task, vec![now, now], false)))
    }

    /// As the agents module does, it says so in that Task.
    async fn fell(
        &self,
        project: &ModuleProject,
        task: Uuid,
        _: Option<banda_kernel::access::Role>,
    ) {
        project.write(move |tx| says(tx, task)).await.unwrap();
        self.fell.fetch_add(1, Ordering::SeqCst);
    }
}

impl Turns {
    /// Starts a turn of `person`'s in `task`: what comes after this answers
    /// is what its Harness would do.
    async fn start(&self, task: Uuid, person: PersonId) {
        let project = self.projects.lock().unwrap().last().unwrap().clone();
        let started = project.write(move |tx| {
            ran(tx, &task.to_string(), person)?;
            says(tx, task)
        });
        started.await.unwrap();
    }

    /// [`Turns::start`], beside the test.
    fn starts(&self, task: Uuid, person: PersonId) -> JoinHandle<()> {
        let turns = self.clone();
        tokio::spawn(async move { turns.start(task, person).await })
    }

    fn feed(&self, name: &str) -> mpsc::Sender<Value> {
        self.feeds.lock().unwrap().remove(name).unwrap()
    }
}

/// Keeps that a turn of `person`'s runs in `task`.
fn ran(tx: &mut Tx<'_>, task: &str, person: PersonId) -> Result<(), Error> {
    let ran = "INSERT INTO turns_ran (task, person) VALUES (?1, ?2)";
    tx.sql().execute(ran, (task, person))?;
    Ok(())
}

fn says(tx: &mut Tx<'_>, task: Uuid) -> Result<(), Error> {
    let by = Participant::Person(PersonId::new());
    tx.say(Raw("started", &Value::Null), Some(&task.to_string()), by)?;
    Ok(())
}

/// A machine whose owner has a member, Ann, beside them, a Project, and a
/// session of the Agent of `task`, in which Ann's turn runs.
struct World {
    turns: Turns,
    kernel: Arc<Kernel>,
    owner: PersonId,
    ann: PersonId,
    work: ProjectId,
    task: Uuid,
    socket: Socket,
    _root: tempfile::TempDir,
}

impl World {
    async fn new() -> World {
        World::of(true).await
    }

    /// One where Ann was never a member unless she `joined`: then all turns
    /// are the owner's.
    async fn of(joined: bool) -> World {
        let (root, turns) = (tempfile::tempdir().unwrap(), Turns::default());
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
        let open = || {
            Kernel::builder(root.path(), &data, owner)
                .module(turns.clone())
                .module(Desk)
                .starters(turns.clone())
                .machine(&machine)
                .open()
        };
        let kernel = open().await.unwrap();
        let work = create(&kernel, owner, "Work").await.id;
        turns.projects.lock().unwrap().clear();
        let_go(kernel, &data, &[&machine]).await;
        if joined {
            write_role(&machine, owner, ann, json!("member"));
        }
        let kernel = open().await.unwrap();
        let task = Uuid::now_v7();
        turns.start(task, if joined { ann } else { owner }).await;
        let socket = agent(&kernel, owner, work, Some(task)).await;
        World {
            turns,
            kernel,
            owner,
            ann,
            work,
            task,
            socket,
            _root: root,
        }
    }

    async fn asks(&mut self, id: u64, name: &str) {
        let ask = json!({
            "type": "stream", "id": id, "project": self.work, "method": "turns.watch",
            "params": { "name": name }
        });
        say(&mut self.socket, ask).await;
    }

    async fn watch(&mut self, id: u64, name: &str) -> mpsc::Sender<Value> {
        self.asks(id, name).await;
        assert_eq!(self.next().await["ok"]["stream"], id);
        self.turns.feed(name)
    }

    async fn next(&mut self) -> Value {
        next(&mut self.socket).await
    }

    /// Nothing is said for a while.
    async fn silent(&mut self) {
        let said = tokio::time::timeout(Duration::from_millis(200), self.next()).await;
        assert!(said.is_err(), "{said:?}");
    }

    /// The next frame says that `id` ended with the turn it was opened in.
    async fn ends(&mut self, id: u64) {
        let ended = self.next().await;
        let said = json!({
            "type": "result", "id": id, "error": { "code": "forbidden", "message": ANOTHERS }
        });
        assert_eq!(ended, said);
    }
}

/// A session of an Agent in `work`, of `task` if its pass names one.
async fn agent(kernel: &Arc<Kernel>, by: PersonId, work: ProjectId, task: Option<Uuid>) -> Socket {
    let ask = json!([AgentId::new(), task]);
    let pass = kernel.call(Participant::Person(by), "turns.pass", Some(work), None, ask);
    let hello = json!({ "type": "hello", "protocol": 1, "token": pass.await.unwrap() });
    connect(serve(kernel, by).await, hello).await.0
}

/// Whether `turn`, which starts, is answered in a while.
async fn answered(turn: &mut JoinHandle<()>) -> bool {
    (tokio::time::timeout(Duration::from_millis(200), turn).await).is_ok()
}

/// The Agent calls nothing, the read is held, and a piece is ready: neither
/// it nor the one queued behind a socket that takes no more is given, and
/// the turn does not go on before both streams ended.
#[tokio::test]
async fn nothing_is_given_from_another_persons_turn_on_with_no_call_and_a_late_read() {
    let mut world = World::new().await;
    let big = world.watch(1, "big").await;
    let small = world.watch(2, "small").await;
    // Its client reads nothing now: the socket takes some, and no more.
    let lots = "x".repeat(1 << 20);
    let mut given = 0;
    while let Ok(sent) =
        tokio::time::timeout(Duration::from_millis(500), big.send(json!([given, lots]))).await
    {
        sent.unwrap();
        given += 1;
    }
    small.send(json!("queued")).await.unwrap();
    small.send(json!("behind it")).await.unwrap();

    let held = world.turns.reading.clone().write_owned().await;
    let mut turn = world.turns.starts(world.task, world.owner);
    assert!(!answered(&mut turn).await);
    let _ = small.try_send(json!("ready"));
    // It reads all there is: pieces from before the turn alone.
    loop {
        let said = tokio::time::timeout(Duration::from_millis(500), world.next()).await;
        let Ok(said) = said else { break };
        assert_eq!(
            (&said["type"], &said["stream"]),
            (&json!("piece"), &json!(1))
        );
        assert!(said["data"][0].as_u64().unwrap() < given);
    }
    assert!(!answered(&mut turn).await);

    drop(held);
    turn.await.unwrap();
    let mut ended = [world.next().await, world.next().await];
    ended.sort_by_key(|said| said["id"].as_u64());
    for (said, id) in ended.iter().zip([1, 2]) {
        assert_eq!(
            (&said["id"], &said["error"]["message"]),
            (&json!(id), &json!(ANOTHERS))
        );
    }
    world.silent().await;
    assert!(small.is_closed() && big.is_closed());
}

/// However many streams an Agent has open, a change reads once whose turn it
/// is, and each hears it.
#[tokio::test]
async fn the_streams_of_one_agent_share_a_read() {
    let mut world = World::new().await;
    let mut feeds = Vec::new();
    for id in 1..=8 {
        feeds.push(world.watch(id, "feed").await);
    }
    let before = world.turns.reads.load(Ordering::SeqCst);
    world.turns.start(world.task, world.ann).await;
    assert_eq!(world.turns.reads.load(Ordering::SeqCst), before + 1);
    world.turns.start(world.task, world.owner).await;
    assert_eq!(world.turns.reads.load(Ordering::SeqCst), before + 2);
    let mut ended = Vec::new();
    for _ in 1..=8 {
        let said = world.next().await;
        assert_eq!(said["error"]["message"], ANOTHERS);
        ended.push(said["id"].as_u64().unwrap());
    }
    ended.sort_unstable();
    assert_eq!(ended, Vec::from_iter(1..=8));
}

/// A subscription is held as a stream is: what is committed as the other
/// turn starts, and after, is not told.
#[tokio::test]
async fn a_subscription_ends_with_the_turn_it_was_opened_in() {
    let mut world = World::new().await;
    let follow = json!({ "type": "subscribe", "id": 3, "project": world.work, "after": 0 });
    say(&mut world.socket, follow).await;
    assert_eq!(world.next().await["ok"]["subscription"], 3);
    assert_eq!(world.next().await["event"]["kind"], "started");

    let held = world.turns.reading.clone().write_owned().await;
    let mut turn = world.turns.starts(world.task, world.owner);
    world.silent().await;
    assert!(!answered(&mut turn).await);
    drop(held);
    turn.await.unwrap();
    world.ends(3).await;
    world.silent().await;
}

/// A read that does not end, or fails, opens nothing: the stream ends as
/// `busy` in the time a read may take, and the turn goes on then.
#[tokio::test]
async fn a_read_that_never_ends_or_fails_ends_the_stream_and_lets_the_turn_go_on() {
    for fails in [false, true] {
        let mut world = World::new().await;
        let feed = world.watch(1, "feed").await;
        world.turns.fails.store(fails, Ordering::SeqCst);
        let held = match fails {
            true => None,
            false => Some(world.turns.reading.clone().write_owned().await),
        };
        let before = world.turns.reads.load(Ordering::SeqCst);
        let turn = world.turns.starts(world.task, world.owner);
        eventually(|| async { world.turns.reads.load(Ordering::SeqCst) > before }).await;
        let _ = feed.send(json!("ready")).await;
        let ended = world.next().await;
        assert_eq!(ended["error"]["code"], "busy", "{ended}");
        turn.await.unwrap();
        world.silent().await;
        drop(held);
    }
}

/// One read that fails for a moment ends nothing.
#[tokio::test]
async fn a_read_that_fails_for_a_moment_is_made_again() {
    let mut world = World::new().await;
    let feed = world.watch(1, "feed").await;
    world.turns.fails.store(true, Ordering::SeqCst);
    let before = world.turns.reads.load(Ordering::SeqCst);
    let mut turn = world.turns.starts(world.task, world.ann);
    eventually(|| async { world.turns.reads.load(Ordering::SeqCst) > before }).await;
    feed.send(json!("ready")).await.unwrap();
    world.silent().await;
    assert!(!answered(&mut turn).await);
    world.turns.fails.store(false, Ordering::SeqCst);
    assert_eq!(world.next().await["data"], "ready");
    turn.await.unwrap();
}

/// Ann's turn, another's, and Ann's again, with nothing between: the other
/// is seen, as their turn's start is answered once it was read.
#[tokio::test]
async fn another_persons_turn_between_two_of_ones_own_is_seen() {
    let mut world = World::new().await;
    let feed = world.watch(1, "feed").await;
    world.turns.start(world.task, world.owner).await;
    world.turns.start(world.task, world.ann).await;
    let _ = feed.send(json!("ready")).await;
    world.ends(1).await;
    world.silent().await;
}

/// The same Person's next turn ends nothing: each piece goes once and in
/// order, those held back as whose turn it is was read too.
#[tokio::test]
async fn ones_own_next_turn_goes_on_with_each_piece_once_and_in_order() {
    let mut world = World::new().await;
    let feed = world.watch(1, "feed").await;
    let gives = tokio::spawn(async move {
        for n in 0..200 {
            feed.send(json!(n)).await.unwrap();
        }
    });
    let (turns, task, ann) = (world.turns.clone(), world.task, world.ann);
    let runs = tokio::spawn(async move {
        for _ in 0..20 {
            turns.start(task, ann).await;
        }
    });
    for n in 0..200 {
        assert_eq!(world.next().await["data"], n);
    }
    let ended = world.next().await;
    assert_eq!(ended, json!({ "type": "ended", "stream": 1 }));
    gives.await.unwrap();
    runs.await.unwrap();
}

/// A turn that starts as the stream opens counts as one after it.
#[tokio::test]
async fn a_turn_that_starts_as_a_stream_opens_ends_it() {
    let mut world = World::new().await;
    let opening = world.turns.opening.clone().write_owned().await;
    world.asks(1, "feed").await;
    // The call, and none for the gate: it was read as the call was.
    eventually(|| async { world.turns.reads.load(Ordering::SeqCst) > 0 }).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    world.turns.start(world.task, world.owner).await;
    drop(opening);
    assert_eq!(world.next().await["ok"]["stream"], 1);
    world.ends(1).await;
}

/// What an Agent is refused in one Person's turn, and asked to hear once it
/// may, opens in no other's.
#[tokio::test]
async fn what_an_agent_is_refused_opens_in_no_turn_of_anothers() {
    let mut world = World::new().await;
    // The turn of one who is no member: their Agent may hear nothing.
    world.turns.start(world.task, PersonId::new()).await;
    let ask = json!({
        "type": "stream", "id": 1, "project": world.work, "method": "turns.watch",
        "params": { "name": "kept" }, "again": true
    });
    say(&mut world.socket, ask).await;
    assert_eq!(world.next().await["error"]["code"], "forbidden");
    world.turns.start(world.task, world.ann).await;
    // What it asks in her turn is hers, and is all that opens.
    let _hers = world.watch(2, "hers").await;
    world.silent().await;
}

/// A client that reads nothing holds no turn back.
#[tokio::test]
async fn a_client_that_reads_nothing_holds_no_turn_back() {
    let mut world = World::new().await;
    let feed = world.watch(1, "feed").await;
    let lots = json!("x".repeat(1 << 20));
    while (tokio::time::timeout(Duration::from_millis(500), feed.send(lots.clone())).await).is_ok()
    {
    }
    let started = world.turns.start(world.task, world.owner);
    (tokio::time::timeout(Duration::from_secs(1), started).await).expect("the turn starts");
}

/// Whose turn it is, is read once that is committed, however long that
/// takes: before, a read finds the turn that was.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_that_is_long_in_committing_is_read_after_it() {
    let mut world = World::new().await;
    let project = world.turns.projects.lock().unwrap()[0].clone();
    for id in 1..=20 {
        world.turns.start(world.task, world.ann).await;
        let _feed = world.watch(id, "feed").await;
        let (task, owner) = (world.task, world.owner);
        let started = project.write(move |tx| {
            ran(tx, &"x".repeat(3 << 19), owner)?;
            ran(tx, &task.to_string(), owner)?;
            says(tx, task)
        });
        started.await.unwrap();
        world.ends(id).await;
    }
}

/// A change that is not kept, by its module or as it commits, changes no
/// Person: the stream goes on.
#[tokio::test]
async fn a_change_that_is_rolled_back_ends_nothing() {
    let mut world = World::new().await;
    let feed = world.watch(1, "feed").await;
    let project = world.turns.projects.lock().unwrap()[0].clone();
    for at_commit in [false, true] {
        let (task, owner) = (world.task, world.owner);
        let failed = project.write(move |tx| {
            ran(tx, &task.to_string(), owner)?;
            says(tx, task)?;
            match at_commit {
                true => (tx.sql()).execute("INSERT INTO turns_of (ran) VALUES (0)", [])?,
                false => return Err::<(), _>(Error::Closed),
            };
            Ok(())
        });
        assert!(failed.await.is_err());
        feed.send(json!(at_commit)).await.unwrap();
        assert_eq!(world.next().await["data"], at_commit);
    }
}

/// What says that the Agent's standing fell, as it opens a stream, is a
/// change of its Task too: the stream opens, and the Task's next turn starts.
#[tokio::test]
async fn a_stream_opens_as_its_agents_standing_falls() {
    let mut world = World::new().await;
    // A Task the owner began, whose session is read as theirs.
    world.task = Uuid::now_v7();
    world.turns.start(world.task, world.owner).await;
    world.socket = agent(&world.kernel, world.owner, world.work, Some(world.task)).await;
    world.turns.start(world.task, world.ann).await;

    let feed = world.watch(3, "hers").await;
    eventually(|| async { world.turns.fell.load(Ordering::SeqCst) == 1 }).await;
    feed.send(json!("one")).await.unwrap();
    assert_eq!(world.next().await["data"], "one");
    world.turns.start(world.task, world.owner).await;
    world.ends(3).await;
}

/// A subscription is answered once it was read whose it is: asked for as
/// another's turn starts, it is theirs, and ends with that turn.
#[tokio::test]
async fn a_subscription_is_of_whose_turn_it_is_as_it_is_answered() {
    let mut world = World::new().await;
    let held = world.turns.reading.clone().write_owned().await;
    let follow = json!({ "type": "subscribe", "id": 3, "project": world.work, "after": 2 });
    say(&mut world.socket, follow).await;
    world.silent().await;
    let mut turn = world.turns.starts(world.task, world.owner);
    assert!(!answered(&mut turn).await);
    drop(held);
    turn.await.unwrap();
    let said = world.next().await;
    assert_eq!(said["ok"]["subscription"], 3, "{said}");
    world.turns.start(world.task, world.owner).await;
    assert_eq!(world.next().await["event"]["kind"], "started");
    world.turns.start(world.task, world.ann).await;
    world.ends(3).await;
    world.silent().await;
}

/// As its Project closes, a subscription waits for it to be open again, as a
/// Person's does, and a stream of the machine's opens still where whose turn
/// it is is known without it.
#[tokio::test]
async fn an_agents_project_that_closed_ends_no_subscription() {
    for joined in [false, true] {
        let mut world = World::of(joined).await;
        let follow = json!({ "type": "subscribe", "id": 1, "project": world.work, "after": 1 });
        say(&mut world.socket, follow).await;
        assert_eq!(world.next().await["ok"]["subscription"], 1);
        let gone = json!({ "project": world.work });
        projects(&world.kernel, world.owner, "remove", gone)
            .await
            .unwrap();
        world.turns.projects.lock().unwrap().clear();
        world.silent().await;
        let apps = json!({ "type": "stream", "id": 2, "method": "machine.apps", "params": {} });
        say(&mut world.socket, apps).await;
        let said = world.next().await;
        match joined {
            false => assert_eq!(said["ok"]["stream"], 2, "{said}"),
            true => assert_eq!(said["error"]["code"], "busy", "{said}"),
        }
    }
}

/// Where there never was another member nothing is read as a turn starts.
#[tokio::test]
async fn a_machine_of_one_reads_nothing_as_a_turn_starts() {
    let mut world = World::of(false).await;
    let feed = world.watch(1, "feed").await;
    let before = world.turns.reads.load(Ordering::SeqCst);
    for n in 0..10 {
        world.turns.start(world.task, world.owner).await;
        feed.send(json!(n)).await.unwrap();
        assert_eq!(world.next().await["data"], n);
    }
    assert_eq!(world.turns.reads.load(Ordering::SeqCst), before);
}

/// A pass that names no Task, as a Harness process's shells share, stands as
/// no Person beside another member: what it has open is no one's turn's.
#[tokio::test]
async fn what_a_pass_with_no_task_has_open_goes_on_whoever_works() {
    let mut world = World::new().await;
    world.socket = agent(&world.kernel, world.owner, world.work, None).await;
    let feed = world.watch(1, "shell").await;
    world.turns.start(world.task, world.owner).await;
    feed.send(json!("one")).await.unwrap();
    assert_eq!(world.next().await["data"], "one");
}
