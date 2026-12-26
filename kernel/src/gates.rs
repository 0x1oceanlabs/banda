//! What an Agent opened in one Person's turn, a stream or a subscription,
//! is that Person's: it ends as a turn of another's starts, before that
//! turn's Harness hears a word, whatever the Agent does or does not call.
//!
//! - **One gate for each**, kept by the store of the Project the Agent works
//!   in ([`Gates`]), as whose turn runs is written there.
//! - **Shut before the commit.** A change of the module that keeps the
//!   Agent's subject ([`Starters`]) that says a fact about that subject
//!   closes its gates on the store's writer, and then commits
//!   ([`Gates::close`]): whose turn it is may be another's from then on.
//!   One made while a change commits is closed by it too.
//! - **Asked as the socket takes a frame** ([`Gate::through`]), under the
//!   lock that closes it, and not as the frame is queued. So each frame is
//!   given to the socket before the change, or is held back.
//! - **Read anew once that is committed** ([`Closing`]), as a read before
//!   finds the turn that was, by a task of its own ([`Gate::stays_read`]), which
//!   no session that is stuck holds up: the same Person, who still may, opens
//!   it, and another ends it. A read that does not go well in time ends it
//!   too. The gates of one Agent share one read ([`Reads`]).
//! - **The change is answered once each gate it closed was read**
//!   ([`Shut::read`]): a turn that starts gives its Harness its first word
//!   after that, so one Person's turn between two of another's is seen.
//!
//! On a machine that never had another member no gate closes: whosever turn
//! it is, is its one Person's ([`Members::had_one`]).

use crate::access::{Members, Right, unread};
use crate::members::{LEARNS_WITHIN, read};
use crate::project::Project;
use crate::{AgentId, Event, Participant, PersonId, Refusal, Starters};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::sync::watch;
use uuid::Uuid;

/// How long after a read that failed the next one is.
const READ_AGAIN: Duration = Duration::from_millis(50);

/// The time a gate is closed as it is made ([`Stand::closed`]).
const MADE: u64 = 1;

/// What an Agent reads of one that ended with its Person's turn.
pub(crate) fn anothers() -> Refusal {
    Refusal::forbidden("This stream was opened for another person. Open it again.")
}

/// The gates of what the Agents of one Project have open, by the subject
/// each works on.
#[derive(Default)]
pub(crate) struct Gates(Mutex<Every>);

#[derive(Default)]
struct Every {
    gates: Vec<Weak<Gate>>,
    /// Those the change that commits now closed, while one does.
    closing: Option<Vec<Shut>>,
}

impl Gates {
    fn every(&self) -> std::sync::MutexGuard<'_, Every> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Closes the gates of each subject `module` says a fact about in `said`,
    /// before it commits them. None is read until what it gives is
    /// [over](Closing::over), or dropped, as where the commit fails.
    pub(crate) fn close(&self, module: &str, said: &[Event]) -> Closing<'_> {
        if !said.is_empty() {
            let mut every = self.every();
            let about = |gate: &Arc<Gate>| {
                let of_it = |event: &Event| event.subject.as_ref() == Some(&gate.subject);
                gate.starters.module() == module && said.iter().any(of_it)
            };
            let gates = every.gates.iter().filter_map(Weak::upgrade).filter(about);
            let closed = gates.filter_map(|gate| gate.close()).collect();
            every.closing = Some(closed);
        }
        Closing(self)
    }

    /// The reads `agent`'s gates of `subject` share.
    fn reads(&self, agent: AgentId, subject: Uuid) -> Arc<Reads> {
        let every = self.every();
        let mut gates = every.gates.iter().filter_map(Weak::upgrade);
        let shares = |gate: &Arc<Gate>| gate.agent == agent && gate.works_on == subject;
        let reads = gates.find(shares).map(|gate| gate.reads.clone());
        reads.unwrap_or_default()
    }

    /// Adds `gate`, closed by the change that commits now, if one does: it
    /// may be of whose turn it is, and a read before it is done finds the
    /// turn that was.
    fn add(&self, gate: &Arc<Gate>) {
        let mut every = self.every();
        every.gates.retain(|gate| gate.strong_count() > 0);
        every.gates.push(Arc::downgrade(gate));
        if let Some(closing) = &mut every.closing {
            closing.extend(gate.close());
        }
    }
}

/// The gates a change closed, while it commits.
pub(crate) struct Closing<'a>(&'a Gates);

impl Closing<'_> {
    /// The change is committed, or never will be: its gates are read from
    /// now on.
    pub(crate) fn over(&self) -> Vec<Shut> {
        let closed = self.0.every().closing.take().unwrap_or_default();
        // Said of each before any is read.
        for shut in &closed {
            shut.gate.reads.changes.fetch_add(1, SeqCst);
        }
        for shut in &closed {
            shut.gate.stand.send_modify(|stand| stand.changes = false);
        }
        closed
    }
}

impl Drop for Closing<'_> {
    fn drop(&mut self) {
        self.over();
    }
}

/// The store closed: nothing says whose turn it is any more.
impl Drop for Gates {
    fn drop(&mut self) {
        for gate in self.every().gates.drain(..) {
            if let Some(gate) = gate.upgrade() {
                gate.gone();
            }
        }
    }
}

/// A gate a change closed, to wait for before the change is answered.
pub(crate) struct Shut {
    gate: Arc<Gate>,
    at: u64,
}

impl Shut {
    /// Waits until it was read since, for as long as a read may take, or is
    /// over.
    pub(crate) async fn read(self) {
        let read = |stand: &Stand| stand.ends() || stand.read >= self.at;
        let _ = self.gate.stand.subscribe().wait_for(read).await;
    }
}

/// The reads of whom one Agent works for, which its gates share: however many
/// a change closed, it is read once after it.
#[derive(Default)]
struct Reads {
    /// How many times a change that closed one of them was over.
    changes: AtomicU64,
    /// How many of those the last read that went well came after.
    read: tokio::sync::Mutex<u64>,
}

/// How a gate stands.
#[derive(Default)]
struct Stand {
    /// How many times it was closed, and the last of those that was read
    /// since: it is open where they are the same.
    closed: u64,
    read: u64,
    /// Whether the change that closed it last still commits: nothing read
    /// now says whose turn it is after it.
    changes: bool,
    /// Whose turn what it guards was opened in, once read: none within for a
    /// Person not known here.
    whose: Option<Option<PersonId>>,
    /// The right that is held by, and whether its Project is trusted, once
    /// decided.
    needs: Option<(Right, bool)>,
    goes: Goes,
}

/// Whether a gate opens again.
#[derive(Default)]
enum Goes {
    /// It does, as whose turn it is is read.
    #[default]
    On,
    /// Its store closed, and closes it no more: it is over once the machine
    /// has another member ([`Gate::alone`]).
    Alone,
    /// No more, and what it guards says so itself: its store closed, whose
    /// log that follows.
    Left,
    /// No more, and why.
    Over(Refusal),
}

impl Goes {
    fn over(&self) -> Option<&Refusal> {
        match self {
            Goes::Over(why) => Some(why),
            _ => None,
        }
    }

    /// Why nothing opens it: one its store left was not read.
    fn why(&self) -> Refusal {
        self.over().cloned().unwrap_or_else(unread)
    }
}

impl Stand {
    fn is_open(&self) -> bool {
        !self.ends() && self.read == self.closed
    }

    fn ends(&self) -> bool {
        matches!(self.goes, Goes::Left | Goes::Over(_))
    }

    fn to_read(&self) -> bool {
        self.read != self.closed && !self.changes
    }
}

/// What stands before what an Agent has open.
pub(crate) struct Gate {
    members: Arc<Members>,
    agent: AgentId,
    /// Where it is read whose turn runs, and by whom.
    project: Weak<Project>,
    starters: Arc<dyn Starters>,
    /// What the Agent works on, and as a fact names it.
    works_on: Uuid,
    subject: String,
    reads: Arc<Reads>,
    /// Whether it guards one who follows the log of that Project.
    follows: bool,
    stand: watch::Sender<Stand>,
}

impl Gate {
    /// One of `gates`, shut until whose turn it is was read.
    fn made(
        gates: &Gates,
        members: &Arc<Members>,
        starters: &Arc<dyn Starters>,
        project: Weak<Project>,
        (agent, subject): (AgentId, Uuid),
        follows: bool,
    ) -> Arc<Gate> {
        let gate = Arc::new(Gate {
            members: members.clone(),
            agent,
            project,
            starters: starters.clone(),
            works_on: subject,
            subject: subject.to_string(),
            reads: gates.reads(agent, subject),
            follows,
            stand: watch::Sender::new(Stand {
                closed: MADE,
                ..Stand::default()
            }),
        });
        gates.add(&gate);
        gate
    }

    /// Runs `gives`, which gives the socket a frame, if it is open: nothing
    /// closes it meanwhile. None where it is not.
    pub(crate) fn through<T>(&self, gives: impl FnOnce() -> T) -> Option<T> {
        let stand = self.stand.borrow();
        let alone = matches!(stand.goes, Goes::Alone);
        let open = stand.is_open() && (!alone || self.members.had_one());
        open.then(gives)
    }

    /// Waits until it is open: whether it is, and not left by its store. For
    /// ever, once it is over: what holds it says so.
    pub(crate) async fn opens(&self) -> bool {
        let left = |stand: &Stand| matches!(stand.goes, Goes::Left);
        let opens = |stand: &Stand| stand.is_open() || left(stand);
        (self.stand.subscribe().wait_for(opens).await).is_ok_and(|stand| !left(&stand))
    }

    /// Waits until it is over, and says why.
    pub(crate) async fn over(&self) -> Refusal {
        let mut stand = self.stand.subscribe();
        let over = stand.wait_for(|stand| stand.goes.over().is_some()).await;
        over.map_or_else(|_| unread(), |stand| stand.goes.why())
    }

    fn end(&self, why: Refusal) {
        self.goes(Goes::Over(why));
    }

    /// It `goes` so from now on, unless it ended before.
    fn goes(&self, goes: Goes) {
        self.stand.send_if_modified(|stand| {
            let goes_on = !stand.ends();
            if goes_on {
                stand.goes = goes;
            }
            goes_on
        });
    }

    /// Its store closed: it is left to what follows that log, which has a
    /// word of its own for it, or it is over, where there is another member
    /// whose turn may start unseen.
    fn gone(&self) {
        self.goes(match self.follows {
            true => Goes::Left,
            false if self.members.had_one() => Goes::Alone,
            false => Goes::Over(unread()),
        });
    }

    /// Ends it once the machine has another member.
    async fn alone(&self) {
        tokio::select! {
            _ = self.over() => {}
            () = self.members.another() => self.end(unread()),
        }
    }

    /// Closes it, where another's turn may run: none where it is over, or
    /// this machine never had another member. It wakes nothing: what waits
    /// for it to be read does from when the change is [over](Closing::over).
    fn close(self: &Arc<Self>) -> Option<Shut> {
        if self.members.had_one() {
            return None;
        }
        let mut at = None;
        self.stand.send_if_modified(|stand| {
            if !stand.ends() {
                stand.closed += 1;
                stand.changes = true;
                at = Some(stand.closed);
            }
            false
        });
        let gate = self.clone();
        at.map(|at| Shut { gate, at })
    }

    /// Reads whose turn it is each time it was closed, until it is over.
    async fn stays_read(self: Arc<Self>) {
        let mut stand = self.stand.subscribe();
        loop {
            let acts = |stand: &Stand| !matches!(stand.goes, Goes::On) || stand.to_read();
            let (at, first) = match stand.wait_for(acts).await {
                Ok(stand) => match stand.goes {
                    Goes::On => (stand.closed, stand.whose.is_none()),
                    Goes::Alone => break,
                    Goes::Left | Goes::Over(_) => return,
                },
                Err(_) => return,
            };
            let Some(project) = self.project.upgrade() else {
                self.gone();
                continue;
            };
            let asked = project.module(self.starters.module());
            drop(project);
            let changes = self.reads.changes.load(SeqCst);
            let ask = self.members.asks();
            let read = async {
                let mut last = self.reads.read.lock().await;
                // Another of the Agent's read it since. One just made reads
                // itself: no change said to the others may be new to it.
                if *last >= changes && !first {
                    return None;
                }
                loop {
                    let changes = self.reads.changes.load(SeqCst);
                    let on = Some(self.works_on);
                    let read = read(&self.members, &*self.starters, &asked, self.agent, on);
                    if let Some(fell) = read.await {
                        *last = changes;
                        return fell;
                    }
                    tokio::time::sleep(READ_AGAIN).await;
                }
            };
            let Ok(fell) = tokio::time::timeout(LEARNS_WITHIN, read).await else {
                // Cut off here, the read cannot mark itself as failed.
                self.members.unread(self.agent, ask);
                return self.end(unread());
            };
            self.judge(at);
            // Said beside it: what says so is a change that closes this
            // gate, and waits for it to be read.
            if let Some((subject, now)) = fell {
                let starters = self.starters.clone();
                tokio::spawn(async move { starters.fell(&asked, subject, now).await });
            }
        }
        self.alone().await;
    }

    /// Opens it, as it was closed the time `at`, where the Agent works for
    /// whom it did and still may; else ends it.
    fn judge(&self, at: u64) {
        let agent = Participant::Agent(self.agent);
        let now = self.members.stands_as(&agent);
        let (whose, needs) = {
            let stand = self.stand.borrow();
            (stand.whose.unwrap_or(now), stand.needs)
        };
        let may = match needs {
            _ if whose.map(|person| self.members.named(person)) != now => Err(anothers()),
            Some((right, trusted)) => self.members.allows(&agent, right, trusted),
            None => Ok(()),
        };
        if let Err(why) = may {
            return self.end(why);
        }
        self.stand.send_modify(|stand| {
            stand.whose = Some(whose);
            stand.read = at;
        });
    }
}

/// A gate as what holds the stream it guards has it: dropped, it is over, so
/// nothing waits for it, and what is queued behind it goes nowhere.
pub(crate) struct Opened(Arc<Gate>);

impl Opened {
    /// One for what an Agent of `members`' machine opens from now on: which,
    /// and the subject it `works` on in `project`, as `starters` keeps it. It
    /// `follows` that Project's log or hears another thing. Shut until whose
    /// turn it is was read ([`Opened::judged`]), which nothing here waits
    /// for: what says that its Agent's standing fell is a change that closes
    /// it. On a machine that never had another member it is open at once.
    ///
    /// With no `project`, as that is not open, it stands as one whose
    /// Project closed ([`Gate::gone`]).
    pub(crate) fn new(
        members: &Arc<Members>,
        starters: &Arc<dyn Starters>,
        project: Option<&Arc<Project>>,
        works: (AgentId, Uuid),
        follows: bool,
    ) -> Opened {
        let made =
            |gates: &_, project| Gate::made(gates, members, starters, project, works, follows);
        let gate = match project {
            Some(project) => made(project.store().gates(), Arc::downgrade(project)),
            // Its store closes at once.
            None => made(&Gates::default(), Weak::new()),
        };
        if members.had_one() {
            // Not of a change since: one that closed it meanwhile is read.
            gate.judge(MADE);
        }
        Opened::of(gate)
    }

    fn of(gate: Arc<Gate>) -> Opened {
        tokio::spawn(gate.clone().stays_read());
        Opened(gate)
    }

    /// Waits until whom the Agent works for was read: from then on it is what
    /// that Person's turn opened, and what ends it since is said of it once
    /// it is answered. Why not, where that was not read.
    pub(crate) async fn judged(&self) -> Result<(), Refusal> {
        let mut stand = self.0.stand.subscribe();
        let judged = |stand: &Stand| stand.ends() || stand.whose.is_some();
        match stand.wait_for(judged).await {
            Ok(stand) if stand.whose.is_some() => Ok(()),
            Ok(stand) => Err(stand.goes.why()),
            Err(_) => Err(unread()),
        }
    }

    /// Keeps the right it is held by, asked again each time it is read.
    pub(crate) fn needs(&self, right: Right, trusted: bool) {
        (self.0.stand).send_modify(|stand| stand.needs = Some((right, trusted)));
    }

    pub(crate) fn gate(&self) -> &Arc<Gate> {
        &self.0
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.0.end(unread());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::access::Role;
    use crate::{Error, EventId, ModuleProject};
    use std::collections::BTreeMap;

    struct Turns;

    #[async_trait::async_trait]
    impl Starters for Turns {
        fn module(&self) -> &'static str {
            "turns"
        }

        async fn acts_for(
            &self,
            _: &ModuleProject,
            _: AgentId,
            _: Option<Uuid>,
        ) -> Result<Option<(Uuid, Vec<Option<PersonId>>, bool)>, Error> {
            Ok(None)
        }
    }

    /// Another member comes to the machine of `members`.
    fn another(members: &Members) {
        let two = [
            (members.owner(), Role::Admin),
            (PersonId::new(), Role::Member),
        ];
        members.read_as(BTreeMap::from(two));
    }

    /// One of `task` that is open, as its first read leaves it, on a machine
    /// that has another member. Its Project is gone, so the next one ends it.
    pub(crate) fn opened(gates: &Gates, task: Uuid, follows: bool) -> Opened {
        let members = Arc::new(Members::of(PersonId::new()));
        another(&members);
        opened_of(&members, gates, task, follows)
    }

    fn opened_of(members: &Arc<Members>, gates: &Gates, task: Uuid, follows: bool) -> Opened {
        let (starters, works): (Arc<dyn Starters>, _) = (Arc::new(Turns), (AgentId::new(), task));
        let gate = Gate::made(gates, members, &starters, Weak::new(), works, follows);
        if gates.every().closing.is_none() {
            gate.judge(MADE);
        }
        Opened::of(gate)
    }

    fn started(task: Uuid) -> [Event; 1] {
        [Event {
            seq: 1,
            id: EventId::new(),
            module: "turns".to_owned(),
            kind: "turns.started".to_owned(),
            version: 1,
            subject: Some(task.to_string()),
            author: Participant::Person(PersonId::new()),
            at: 0,
            payload: serde_json::Value::Null,
            source: None,
        }]
    }

    /// Nothing is read while what closed a gate still commits, as the turn
    /// that was is all a read finds then; not of a gate made meanwhile
    /// either.
    #[tokio::test]
    async fn a_gate_is_read_once_what_closed_it_is_committed() {
        let (gates, task) = (Gates::default(), Uuid::now_v7());
        for fails in [false, true] {
            let before = opened(&gates, task, false);
            assert!(before.gate().through(|| ()).is_some());
            let closing = gates.close("turns", &started(task));
            let meanwhile = opened(&gates, task, false);
            for _ in 0..100 {
                tokio::task::yield_now().await;
            }
            for gate in [before.gate(), meanwhile.gate()] {
                assert!(gate.through(|| ()).is_none());
                assert!(gate.stand.borrow().goes.over().is_none(), "it was read");
            }
            if fails {
                drop(closing);
            } else {
                assert_eq!(closing.over().len(), 2);
            }
            for opened in [before, meanwhile] {
                let over = tokio::time::timeout(LEARNS_WITHIN, opened.gate().over()).await;
                assert_eq!(over.unwrap().code, unread().code);
            }
        }
    }

    /// On a machine of one, what an Agent has open goes on as its Project
    /// closes; it ends as another member comes, whose turn would start there
    /// unseen.
    #[tokio::test]
    async fn on_a_machine_of_one_a_closed_project_ends_nothing_until_another_comes() {
        let (gates, members) = (Gates::default(), Arc::new(Members::of(PersonId::new())));
        let opened = opened_of(&members, &gates, Uuid::now_v7(), false);
        drop(gates);
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
        assert!(opened.gate().through(|| ()).is_some());
        another(&members);
        assert!(opened.gate().through(|| ()).is_none());
        let over = tokio::time::timeout(LEARNS_WITHIN, opened.gate().over()).await;
        assert_eq!(over.unwrap().code, unread().code);
    }

    /// What an Agent opens while its Project is not open is opened on a
    /// machine of one, till another member comes, and refused on another's.
    #[tokio::test]
    async fn what_opens_in_a_project_that_is_closed_ends_as_another_comes() {
        let members = Arc::new(Members::of(PersonId::new()));
        let starters: Arc<dyn Starters> = Arc::new(Turns);
        let works = (AgentId::new(), Uuid::now_v7());
        let opens = || Opened::new(&members, &starters, None, works, false);
        let opened = opens();
        assert!(opened.judged().await.is_ok());
        assert!(opened.gate().through(|| ()).is_some());
        another(&members);
        assert!(opened.gate().through(|| ()).is_none());
        let over = tokio::time::timeout(LEARNS_WITHIN, opened.gate().over()).await;
        assert_eq!(over.unwrap().code, unread().code);
        assert_eq!(opens().judged().await.unwrap_err().code, unread().code);
    }

    /// What was read whose it is was opened, though another's turn ended it
    /// before that was seen: it is answered, and then said to end.
    #[tokio::test]
    async fn one_that_ended_once_it_was_read_was_opened() {
        let gates = Gates::default();
        let opened = opened(&gates, Uuid::now_v7(), false);
        opened.gate().end(anothers());
        assert!(opened.judged().await.is_ok());
        assert_eq!(opened.gate().over().await, anothers());
    }
}
