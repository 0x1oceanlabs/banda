//! The road to the Person's other machines (ADR 0166, decision 6): what
//! a module carries to a Project this machine does not have
//! ([`ModuleProject::deliver`](crate::ModuleProject::deliver),
//! [`ModuleProject::ask`]) goes by it, to the machine that has it. The kernel only asks: the engine
//! knows the network, its machines' doors and this machine's key, and
//! fills the port ([`Kernel::reaches`](crate::Kernel::reaches)).

use crate::{
    Arrives, Carried, CommandId, EventId, Kind, Module, ModuleProject, Participant, PersonId,
    ProjectId, Refusal, Right,
};
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::watch;

/// One command for a Project of another machine, an Agent's or the
/// machine's own (ADR 0182); or one call, an Agent's, which reads there
/// under no receipt ([`ModuleProject::ask`]).
pub struct Bring {
    /// The Project it is for.
    pub to: ProjectId,
    /// The method, by its whole name: `agents.asked`.
    pub method: String,
    /// A command runs once under it, however often it is brought; a call
    /// has none.
    pub command: Option<CommandId>,
    /// The Project of this machine it comes from, and the Agent that
    /// wrote it.
    pub carried: Carried,
    pub params: Value,
}

/// A machine of the network whose Banda is older than a command brought
/// to it, which it refused as one it does not take (ADR 0183, decision
/// 5): by its host key, at the version it said as it welcomed this one,
/// and the words decision 3 says of it, by its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Older {
    pub host_key: String,
    pub version: String,
    /// What the Person calls it.
    pub machine: String,
    /// The refusal it gave, as a client says it ([`methods::older`]).
    ///
    /// [`methods::older`]: crate::methods::older
    pub refused: Refusal,
}

impl Older {
    /// What a sender hears of a command held for it: that it is not lost,
    /// and goes as that machine is updated, so it is not sent twice.
    pub fn words(&self) -> String {
        format!(
            "{} It is held until {} is updated, and goes then: do not send it again.",
            self.refused.message, self.machine
        )
    }
}

/// Why the road did not bring a command: refused, or older there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotBrought {
    Refused(Refusal),
    Older(Box<Older>),
}

impl From<Refusal> for NotBrought {
    fn from(refused: Refusal) -> NotBrought {
        NotBrought::Refused(refused)
    }
}

/// Why [`ModuleProject::deliver`] did not deliver: refused, or held for
/// a machine whose Banda is older, until it is updated (ADR 0183,
/// decision 5). An effect returns the held one as
/// [`Outcome::Held`](crate::Outcome::Held), and it waits so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Undelivered {
    Refused(Refusal),
    Held(Box<Older>),
}

impl From<NotBrought> for Undelivered {
    fn from(not: NotBrought) -> Undelivered {
        match not {
            NotBrought::Refused(refused) => Undelivered::Refused(refused),
            NotBrought::Older(older) => Undelivered::Held(older),
        }
    }
}

impl From<Refusal> for Undelivered {
    fn from(refused: Refusal) -> Undelivered {
        Undelivered::Refused(refused)
    }
}

/// A call that holds nothing, whose caller does not wait, hears which
/// Banda to update: only what an outbox holds says [`Older::words`].
impl From<Undelivered> for Refusal {
    fn from(not: Undelivered) -> Refusal {
        match not {
            Undelivered::Refused(refused) => refused,
            Undelivered::Held(older) => older.refused,
        }
    }
}

/// How long a machine has to be come to and to answer a read of all its
/// Projects ([`Machines::gather`]): no read waits longer for one, as an
/// Agent waits for it.
pub const GATHERING: Duration = Duration::from_secs(5);

/// How long each Project of a machine has to answer such a read, within
/// [`GATHERING`]: one slow Project keeps the others' answers from none.
pub(crate) const EACH_READS: Duration = Duration::from_secs(3);

/// One read of every Project of the Person's other machines: `method`,
/// a call, by its whole name, as the Agent of `carried` makes it (ADR
/// 0166, decision 4).
pub struct Gather {
    pub method: String,
    pub carried: Carried,
    pub params: Value,
}

/// What one other machine gave [`Machines::gather`]: its name, as the
/// network has it; and each of its Projects' answers, null for one that
/// gave none, or none when the machine was away, refused or was late.
#[derive(Clone, Debug, PartialEq)]
pub struct Gathered {
    pub machine: String,
    pub read: Option<Vec<Value>>,
}

/// The port: brings a command to the machine of the Person's network
/// that has its Project, at its door, as this machine.
///
/// Its refusals say what a sender does next:
/// - [`no_project`](crate::no_project): no machine of the network that
///   answered has the Project, which is final;
/// - [`machine_away`](crate::machine_away): a machine did not let this
///   one in, so the Project may be there: it is brought again later;
/// - `may_have_run`: it went, and no answer came back: it may have run;
/// - any other is the receiving machine's own.
///
/// A command the machine with the Project refused as one it does not
/// take, its Banda older than this one's, is [`NotBrought::Older`].
#[async_trait::async_trait]
pub trait Machines: Send + Sync + 'static {
    /// `speaks` is the oldest protocol a machine must speak to be brought
    /// it, as what it carries says ([`Carried::speaks`]): one that speaks
    /// less is not asked. Where no machine asked has the Project, and one
    /// was passed over so, it is refused with words that name that
    /// machine and say to update it (ADR 0183, decision 3).
    async fn bring(&self, bring: Bring, speaks: u32) -> Result<Value, NotBrought>;

    /// Reads at every other machine: what each of its Projects answered,
    /// by machine. A machine away, or one that refuses, says it gave none.
    /// One that speaks less than `speaks`, as [`Machines::bring`] says, is
    /// not asked, and gave none.
    async fn gather(&self, gather: Gather, speaks: u32) -> Vec<Gathered>;

    /// Whether the network has another machine at all: with none, there
    /// is no road, and nothing is kept from it.
    fn leads(&self) -> bool {
        true
    }

    /// The name the network gives the machine whose host key is `key`.
    fn name_of(&self, _key: &str) -> Option<String> {
        None
    }
}

/// The road, once the engine gave it, with whom it asks for whom an Agent
/// acts, and the Projects this machine found as it started and has not
/// opened yet, which a read waits for (#3186).
#[derive(Default)]
pub(crate) struct Peers {
    road: OnceLock<Arc<dyn Machines>>,
    /// The engine gives a road, once every Project is open.
    gives_road: bool,
    starters: Option<Arc<dyn crate::Starters>>,
    untried: watch::Sender<(Arc<[Option<ProjectId>]>, usize)>,
}

/// How long a read waits for the first opening: with [`EACH_READS`], within [`GATHERING`].
const OPENING: Duration = Duration::from_secs(1);

impl Peers {
    /// Those of a machine whose Agents' Persons `starters` says, and
    /// whether its engine is one that gives it a road.
    pub(crate) fn of(starters: Option<Arc<dyn crate::Starters>>, gives_road: bool) -> Peers {
        Peers {
            gives_road,
            starters,
            ..Peers::default()
        }
    }

    /// The engine found `found` and tried the first `tried` of them.
    pub(crate) fn tried(&self, found: &Arc<[Option<ProjectId>]>, tried: usize) {
        self.untried.send_replace((found.clone(), tried));
    }

    /// Waits for the first opening, until each Project found was tried.
    pub(crate) async fn opened(&self) {
        let mut untried = self.untried.subscribe();
        let ended = |(found, tried): &(Arc<[_]>, usize)| *tried >= found.len();
        let _ = untried.wait_for(ended).await;
    }

    /// Waits so, within [`OPENING`]: what it had not opened.
    pub(crate) async fn whole(&self) -> Vec<ProjectId> {
        let _ = tokio::time::timeout(OPENING, self.opened()).await;
        let (found, tried) = &*self.untried.borrow();
        found[*tried..].iter().flatten().copied().collect()
    }

    /// Whether this machine found the Project `id` as it started, and has
    /// not opened it yet.
    pub(crate) fn opening(&self, id: ProjectId) -> bool {
        let (found, tried) = &*self.untried.borrow();
        found[*tried..].contains(&Some(id))
    }

    pub(crate) fn by(&self, road: Arc<dyn Machines>) {
        let _ = self.road.set(road);
    }

    pub(crate) fn road(&self) -> Option<Arc<dyn Machines>> {
        self.road.get().cloned()
    }

    /// Whether the road is still to come, as the engine starts.
    pub(crate) fn road_comes(&self) -> bool {
        self.gives_road && self.road.get().is_none()
    }

    pub(crate) fn starters(&self) -> Option<Arc<dyn crate::Starters>> {
        self.starters.clone()
    }
}

impl ModuleProject {
    /// The road to the Person's other machines, once the engine gave it.
    pub(crate) fn road(&self) -> Option<Arc<dyn Machines>> {
        self.machine().peers.as_ref()?.road()
    }

    /// Who says for whom an Agent of this machine acts, as the engine gave it.
    pub(crate) fn starters(&self) -> Option<Arc<dyn crate::Starters>> {
        self.machine().peers.as_ref()?.starters()
    }

    /// Reads whom `author`, an Agent of this Project, works for now, as its
    /// word goes with no call of its before it (#5369): with one member too,
    /// as it may be one no more. Whether that was read, or there is nothing
    /// to read.
    pub(crate) async fn learns(&self, author: Participant) -> bool {
        let (Participant::Agent(agent), Some(starters)) = (author, self.starters()) else {
            return true;
        };
        let asked = self.project.module(starters.module());
        crate::members::learned(self.project.members(), &*starters, &asked, agent, None).await
    }

    /// Who began the Task that news of `agent`'s is of, or a read of whom to
    /// wake where it `asks`: by them alone it is judged, whoever wrote there
    /// since, between machines and between two Projects of one (#5302,
    /// #5429). Read by `learned` where it is not known yet, as it stays once
    /// it is. News goes whether that was read or not; a read is `busy`, never
    /// an answer that reads as whole.
    pub(crate) async fn news_of(
        &self,
        agent: crate::AgentId,
        asks: bool,
        learned: impl Future<Output = bool>,
    ) -> Result<Option<PersonId>, Refusal> {
        let members = self.project.members();
        let learned = members.knows_beginner(agent) || learned.await || members.had_one();
        let began = members.beginner_of(agent);
        match asks && (!learned || began.is_none()) {
            true => Err(crate::access::unread()),
            false => Ok(began),
        }
    }

    /// Carries `method` to `to`, which this machine does not have, by the
    /// road ([`ModuleProject::road_for`]): a command with its ID, a call
    /// with none. With no road, there is no such Project; before the
    /// engine gave its road, as it starts, that is not known yet, and it
    /// is refused for now (#4952).
    pub(crate) async fn by_road(
        &self,
        to: ProjectId,
        method: &str,
        command: Option<CommandId>,
        by: (Participant, Option<PersonId>),
        params: Value,
    ) -> Result<Value, Undelivered> {
        // Asked first: a road given meanwhile is taken.
        let comes = (self.machine().peers.as_ref()).is_some_and(|peers| peers.road_comes());
        let learned = self.learns(by.0);
        let Some((road, carried)) = self.road_for(method, by, learned).await? else {
            return Err(match comes {
                true => crate::machine_away().into(),
                false => crate::no_project().into(),
            });
        };
        let speaks = carried.speaks();
        let bring = Bring {
            to,
            method: format!("{}.{method}", self.module),
            command,
            carried,
            params,
        };
        Ok(road.bring(bring, speaks).await?)
    }

    /// The road to the Person's other machines for `method`, which this
    /// Project says as `author`, and what goes by it: the one place what
    /// leaves this machine goes by. None where there is none, for a call
    /// that stands as a member at most, which the road would not carry
    /// so, and for a Person's word, which never goes between machines.
    ///
    /// An Agent's word goes as the owner's where its Task is the owner's
    /// own ([`Members::crosses`]). Any other names the Persons its Task
    /// is for ([`Members::persons_of`]), `whose` it is first where that is
    /// said, for the machine it reaches to judge them (ADR 0166, decision 6, amended 2026-12-22), and is
    /// refused where the one it works for is not known; as `busy`, to be tried
    /// again, where whom it is for could not be read. It is `learned` here at
    /// each use, as an effect goes with no call of its Agent's before it.
    ///
    /// News the module sends of its own ([`Arrives::NewsFromProjects`])
    /// goes whoever its Task is for. An answer, an end or a wake names none
    /// to judge: so to a Banda that judges no Persons too. The read of whom
    /// to wake names a member who began the Task to judge, so a Banda that
    /// judges none is not asked it; where who began it is not known it asks
    /// no machine, as `busy`.
    ///
    /// The owner's own word and news say who began the Task
    /// ([`Carried::began`], #5302).
    ///
    /// [`Members::crosses`]: crate::access::Members::crosses
    /// [`Members::persons_of`]: crate::access::Members::persons_of
    pub(crate) async fn road_for(
        &self,
        method: &str,
        (author, whose): (Participant, Option<PersonId>),
        learned: impl Future<Output = bool>,
    ) -> Result<Option<(Arc<dyn Machines>, Carried)>, Refusal> {
        let road = (self.road()).filter(|road| !self.at_most_member && road.leads());
        let Some(road) = road else {
            return Ok(None);
        };
        let from = self.id();
        let carried = |author, persons, began| {
            let carried = Carried {
                from,
                author,
                persons,
                began,
            };
            Ok(Some((road, carried)))
        };
        let agent = match author {
            Participant::Person(_) => return Ok(None),
            Participant::Machine(_) => return carried(None, Vec::new(), None),
            Participant::Agent(agent) => agent,
        };
        let members = self.project.members();
        let news = (self.itself().ok())
            .filter(|module| module.arrives(method) == Arrives::NewsFromProjects);
        let named = |began: Option<PersonId>| began.map(|person| members.as_named(person));
        if let Some(news) = news {
            let asks = news.kind(method) == Some(Kind::Call);
            let began = named(self.news_of(agent, asks, learned).await?);
            let judged = (began.iter()).filter(|began| asks && !members.is_owner(began.person));
            let persons = judged.cloned().collect();
            return carried(Some(agent), persons, began);
        }
        if !learned.await {
            return Err(crate::access::unread());
        }
        // One that waited is `whose` it was written for, whoever's turn it
        // is by now.
        let anothers = whose.is_some_and(|whose| !members.is_owner(whose));
        let refused = match members.crosses(agent) {
            Ok(()) if !anothers => {
                return carried(Some(agent), Vec::new(), named(members.beginner_of(agent)));
            }
            Ok(()) => crate::access::unread(),
            Err(refused) => refused,
        };
        match members.persons_of(agent, whose) {
            Some(persons) => carried(Some(agent), persons, None),
            None => Err(refused),
        }
    }

    /// Whether `person` is the owner of this machine, by any name of theirs,
    /// and whether they are a member of it now: `(true, true)` for the owner,
    /// `(false, true)` for a member, `(false, false)` for one removed, and
    /// none for one it never had. With it, of one who was ever removed, the
    /// fact that did it last, or that made them a member again since: what
    /// they had going before is over (#5369). It names that change, whatever
    /// the clock said, and orders nothing. It never says `(true, false)`. The
    /// owner goes by one ID here and may by another on another machine of
    /// theirs, as the table of names has it now (ADR 0179, decision 8). A
    /// module asks it of a Person its own rows name: those of a Project
    /// another machine began keep the ID that machine knew the owner by
    /// (#5215), and one no member now may have been one as the rows were
    /// written. It says no more than the members' facts do.
    pub fn known(&self, person: PersonId) -> Option<(bool, bool, Option<EventId>)> {
        let members = self.project.members();
        let (owner, member) = members.stood(person)?;
        let anew = (members.about_of(members.named(person))).and_then(|about| about.anew);
        Some((owner, member, anew))
    }

    /// Asks `method`, a call of this module named without its prefix, of
    /// the same module in `to`, another Project of this machine or of
    /// another machine of the Person's network, for `author`, an Agent:
    /// by the way of [`ModuleProject::deliver`], under no receipt, so
    /// what it answers is kept nowhere there. Only a method the module
    /// says arrives from Projects, which needs `Read` and no more
    /// ([`reads_only`]), by the Agent's rights there with no trust, walled
    /// there. What a module reads of one other Project at
    /// length, as a file's pieces, goes so.
    pub async fn ask(
        &self,
        to: ProjectId,
        method: &str,
        author: Participant,
        params: Value,
    ) -> Result<Value, Refusal> {
        let Participant::Agent(_) = author else {
            return Err(Refusal::forbidden(
                "Only an Agent's call is asked of another Project.",
            ));
        };
        reads_only(&*self.itself()?, method)?;
        let learned = self.learns(author);
        let arrival = (self.arrival(to, method, (author, None), &params, None, learned)).await;
        match arrival {
            Ok(arrival) => arrival.read(method, params).await,
            // Not of this machine: by the road, as a command goes.
            Err(refused) if refused == crate::no_project() => Ok(self
                .by_road(to, method, None, (author, None), params)
                .await?),
            Err(refused) => Err(refused),
        }
    }
}

/// Refused where `method` of `module` is a call that needs more than
/// `Read`: a call asked of another Project under no receipt only reads
/// (ADR 0166, decision 6, amended 2026-12-11), and every role has `Read`
/// on its whole machine (ADR 0179, decision 5), so no role there is
/// asked for more. Both ends hold it: the one that asks and the one
/// asked.
pub(crate) fn reads_only(module: &dyn Module, method: &str) -> Result<(), Refusal> {
    // What is no call is refused as the arrival refuses it.
    match (module.kind(method), module.right(method)) {
        (Some(Kind::Call), Some(right)) if right != Right::Read => {
            Err(Refusal::forbidden(format!(
                "{}.{method} is asked of another Project with no receipt, so it only reads: it needs \
             more than Read.",
                module.name()
            )))
        }
        _ => Ok(()),
    }
}
