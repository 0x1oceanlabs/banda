//! A machine held (`network.hold`, #3045 PR 4a): while the window hears
//! it, the engine holds its device at that machine and says each change.
//!
//! One hold is kept for each device at each machine, whoever hears it:
//! two windows of one machine are one device, and share one hold and its
//! checks. It ends as the last one stops hearing it.
//!
//! It goes by the one go (`Paired::go_as`, under `Reaches`' waits), and
//! keeps the session the go's hello made there. That session is the
//! road's sign: one that closes, or answers no `ping` twice, every
//! [`PINGS_EVERY`], ends the road, as a road may die and say nothing. At
//! rest that is two small frames each way a ping, on the session there
//! is: no connection, handshake or stream more. Live at a machine handed,
//! it learns that machine's own roads on the same session. A hold
//! through the relay with no door yet asks again on the door's wait
//! (#2768). Only the signed log gives a member its roads.
//!
//! The roads move by the hold alone, each move said with its why. A road
//! that ends is an away there, and the next go waits as `Reaches` waits:
//! 1 s doubling to 10 s, counted on across a road that held less than
//! [`HELD_LONG`], so a road that comes and goes is dialled ever more
//! slowly. Through the relay, the door on the tailnet is asked again by
//! the one go's door road, and taken once it says welcome; its refusal
//! ends the hold there. A door asked in vain, or one that held less than
//! [`HELD_LONG`], is asked again, where a relay is there, only after a
//! wait that doubles from [`DOOR_FIRST`] to [`DOOR_MOST`]. A door that
//! ends where a relay is there goes to the relay at once, with no away
//! said (#2774).
//!
//! Where a window brings the machine by a row of `hosts.toml`
//! (`network.bring`, `bringing.rs`), this machine's own ssh is its last
//! road ([`ByRow`]), asked beside the others once they had their time: the
//! first welcome is taken. Live by ssh, the door on the tailnet is asked
//! again as it is from a relay, and the road ends as its ssh does too.

use crate::by_row::{ByRow, Came, Wanted};
use crate::dialled::{DialledTeam, Seed, TeamAt};
use crate::going::{At, Gone, HELD_LONG, Hello, Left, Pinged, Reach, Welcomed, reach_of};
use crate::handed::Said;
use crate::road::Road;
use crate::ssh::Line;
use crate::{Machine, Member, Paired};
use banda_kernel::{Call, DeviceId, Refusal, Stream, watching_as};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, MissedTickBehavior, interval_at, sleep_until};
use ts_rs::TS;

/// How often a held session is asked whether its door still answers.
pub const PINGS_EVERY: Duration = Duration::from_secs(5);
/// How many asks a hold keeps waiting for its session: one more waits
/// to be put, within its own bound (`network.unite`'s).
pub(crate) const ASKS_MOST: usize = 8;
/// The first wait before the door on the tailnet is asked again, through
/// the relay.
pub const DOOR_FIRST: Duration = Duration::from_secs(10);
/// The longest such wait.
pub const DOOR_MOST: Duration = Duration::from_secs(300);

/// What a hold asks: the machine, and the device's key it goes by.
#[derive(Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "network/")]
pub struct Hold {
    /// The machine's host key, public: Ed25519, as base64url.
    pub(crate) host_key: String,
    /// The seed of the device key it goes by, as a dial's: held in memory
    /// alone.
    #[schemars(with = "String")]
    #[ts(type = "string")]
    pub(crate) seed: Seed,
}

/// Where a hold has the device at that machine now, and what the page
/// opens there.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Held {
    pub reach: Reach,
    /// Where the page opens its session while live: the door's
    /// `wss://<door>/ws`, or this machine's loopback port on the relay's
    /// connection or ssh's forward, `ws://127.0.0.1:<port>/ws`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub address: Option<String>,
    /// Why it moved or went anew, where the hold did so: said until it
    /// is live again, and with that, so a listener that reads only the
    /// last of a quick change still reads it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<String>,
    /// The device it is there while live, as the hold went: the one the
    /// page says it is as it opens its session, which that machine knows
    /// it by, as it joined this network or not (#3352).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<DeviceId>,
    /// Tailscale's link, while ssh waits for the Person to sign in by it
    /// (`network.bring`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sign_in: Option<String>,
    /// Its engine stopped there as asked: only the Person's gesture starts
    /// it again (`network.bring`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub stopped: bool,
    /// The host key of the machine a row of `hosts.toml` is, once ssh or
    /// the row's door said it (`network.bring`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub host_key: Option<String>,
}

impl Held {
    pub(crate) fn of(reach: Reach) -> Held {
        Held {
            reach,
            address: None,
            why: None,
            device: None,
            sign_in: None,
            stopped: false,
            host_key: None,
        }
    }

    /// On its way, ssh waiting for the Person at `sign_in` where it has a
    /// link.
    pub(crate) fn signs_in(sign_in: Option<String>) -> Held {
        Held {
            sign_in,
            ..Held::of(Reach::Connecting)
        }
    }
}

impl crate::NetworkModule {
    /// Holds the device of `hold.seed` at the machine of `hold.host_key`
    /// while it is heard, and says where it is there as that changes
    /// (`network.hold`): refused for a seed that is no paired device's
    /// key, or not the calling device's, and for a machine it does not
    /// reach.
    pub(crate) async fn hold(&self, call: Call, hold: Hold) -> Result<Stream, Refusal> {
        let paired = &self.paired;
        paired.going_as(call.device(), &hold.host_key, &hold.seed)?;
        let doors = paired.doors()?;
        let at = (
            hold.seed.secret().public(),
            crate::dialled::host_of(&hold.host_key)?,
        );
        let hears = paired.held_at(at, &hold.host_key, &hold.seed, doors, None);
        Ok(watching_as(hears, |held| serde_json::to_value(held).ok()))
    }
}

/// A hold as the engine keeps it: what it says, and where what is asked
/// on the session it keeps goes.
pub(crate) struct KeptHold {
    said: watch::Sender<Held>,
    asks: mpsc::Sender<AskedThere>,
    /// What a window that brings the machine asks of ssh.
    wanted: watch::Sender<Wanted>,
}

/// What is asked on the session a hold keeps, as the device held there
/// (`network.unite`), and where its answer goes: none where it did not
/// answer, or not within two pings' wait.
pub(crate) struct AskedThere {
    pub(crate) method: &'static str,
    pub(crate) params: Value,
    pub(crate) answer: oneshot::Sender<Result<Value, Option<Refusal>>>,
}

impl Paired {
    /// Learn the roads on the session held there, including by ssh. An
    /// answer replaces the last one, even when it names no road. A failed
    /// read leaves it alone. A member says its roads in the log.
    pub(crate) async fn learn_roads(&self, session: &mut dyn Welcomed, host_key: &str) {
        if self.is_other(host_key) {
            return;
        }
        let said = says_there(session)
            .await
            .and_then(|said| self.says_roads(host_key, said).map_err(|no| no.message));
        if let Err(why) = said {
            tracing::debug!(machine = %host_key, %why, "a machine held says no roads of its own here");
        }
    }

    /// A relay session can be the only way to learn a late door. For a
    /// network member the address it shows is just a reason to fetch
    /// its signed log. The hold never writes a member's roads itself.
    async fn missing_door(&self, session: &mut dyn Welcomed, host_key: &str) {
        if !self.is_other(host_key) {
            self.learn_roads(session, host_key).await;
            return;
        }
        if says_there(session)
            .await
            .is_ok_and(|said| said.door.is_some())
        {
            let _ = self.learn_log(session).await;
        }
    }

    /// What the hold of `at` says, heard: the one there is, else a new one
    /// of the device of `seed`'s key at the machine of `host_key`. With
    /// `wanted`, it goes by ssh too from here on.
    pub(crate) fn held_at(
        &self,
        at: At,
        host_key: &str,
        seed: &Seed,
        doors: Arc<dyn Hello>,
        wanted: Option<Wanted>,
    ) -> watch::Receiver<Held> {
        let mut holds = self.0.holds.lock().unwrap();
        if let Some(kept) = holds.get(&at) {
            if let Some(now) = wanted {
                kept.wanted.send_modify(|was| was.and(now));
            }
            return kept.said.subscribe();
        }
        let (said, hears) = watch::channel(Held::of(Reach::Connecting));
        let (asks, asked) = mpsc::channel(ASKS_MOST);
        let (wanted, wants) = watch::channel(wanted.unwrap_or_default());
        let (host_key, seed) = (host_key.to_owned(), seed.clone());
        let by_row = ByRow::new(self.clone(), doors, host_key, seed, wants);
        let holding = Holding::new(at, by_row, said.clone(), asked);
        holds.insert(at, KeptHold { said, asks, wanted });
        tokio::spawn(holding.run());
        hears
    }

    /// Where what is asked of a hold at the machine of `host` goes, while
    /// one is there, and what it says: the hold of `device`, or, for a
    /// program on this machine, as the CLI, one of the window's there, a
    /// live one first. It is asked once that hold is live there.
    pub(crate) fn asks(
        &self,
        device: Option<DeviceId>,
        host: crate::going::PublicKey,
    ) -> Option<(mpsc::Sender<AskedThere>, watch::Receiver<Held>)> {
        let key = match device {
            Some(id) => Some(self.key_of(id)?),
            None => None,
        };
        let holds = self.0.holds.lock().unwrap();
        let there = (holds.iter())
            .filter(|((by, at), _)| *at == host && key.is_none_or(|key| key == *by))
            .map(|(_, kept)| kept);
        let live = |kept: &&KeptHold| matches!(kept.said.borrow().reach, Reach::Live { .. });
        (there.clone().find(live).or_else(|| there.clone().next()))
            .map(|kept| (kept.asks.clone(), kept.said.subscribe()))
    }

    /// The road the hold of the device of key `at.0` is live on at the
    /// machine of `at.1`, by its door or its relay, where one is: what a
    /// go there answers, as it dials nothing that would start that state
    /// anew (#3274). Ssh's is no road a go knows.
    pub(crate) fn held_live(&self, at: &At) -> Option<Reach> {
        let holds = self.0.holds.lock().unwrap();
        match holds.get(at)?.said.borrow().reach {
            Reach::Live {
                road: road @ (Road::Door | Road::Relay),
            } => Some(Reach::Live { road }),
            _ => None,
        }
    }
}

/// One device held at one machine.
struct Holding {
    paired: Paired,
    doors: Arc<dyn Hello>,
    at: At,
    host_key: String,
    seed: Seed,
    said: watch::Sender<Held>,
    /// What is asked on its session, asked there while it is live.
    asks: mpsc::Receiver<AskedThere>,
    /// How long the door on the tailnet waits before it is asked again,
    /// where a relay is there.
    door_wait: Duration,
    /// Until when the door on the tailnet is not asked, where a relay is
    /// there: after it was asked in vain, or held a short while.
    door_after: Option<Instant>,
    /// Whether the next go goes at once, past the wait, as the Person
    /// asking again does: the record changed since the last, or its
    /// door fell to its relay.
    anew: bool,
    /// The relay's connection the last road carried, left as its record
    /// changed for the next go to take again, or let go of then.
    left: Option<Carried>,
    /// Its last road, by ssh, where a window brings the machine so.
    by_row: ByRow,
}

/// What a go of a hold came to: its one go's end, or ssh's session, where
/// that was there first.
enum Went {
    Go(Result<Left, Refusal>),
    Ssh(Came),
}

impl Holding {
    /// The hold of `at`, where `by_row` goes by ssh.
    fn new(
        at: At,
        by_row: ByRow,
        said: watch::Sender<Held>,
        asks: mpsc::Receiver<AskedThere>,
    ) -> Holding {
        Holding {
            paired: by_row.paired.clone(),
            doors: by_row.doors.clone(),
            at,
            host_key: by_row.host_key.clone(),
            seed: by_row.seed.clone(),
            said,
            asks,
            door_wait: DOOR_FIRST,
            door_after: None,
            // As a window that brings it asks to go there now.
            anew: by_row.wants(),
            left: None,
            by_row,
        }
    }

    async fn run(mut self) {
        let said = self.said.clone();
        let (mut why, mut came) = (None, None);
        loop {
            if self.let_go() {
                return;
            }
            // Nobody hearing it ends whatever it does.
            tokio::select! {
                () = said.closed() => came = None,
                next = self.once(&mut why, came.take()) => came = next,
            }
        }
    }

    /// One go there, and the road it holds until that ends; then the
    /// wait before the next. `why` it went anew is said with the next
    /// road, and kept anew as this one ends. Where ssh `came` there as the
    /// last waited, it is the road; and so is what this one's wait ends in.
    async fn once(&mut self, why: &mut Option<String>, came: Option<Came>) -> Option<Came> {
        // Watched before it is read, so no change made meanwhile is missed.
        let record = &mut self.record();
        let Some(mut machine) = self.machine() else {
            // Nothing the last road left is kept for one it reaches no more.
            self.left = None;
            let why = "This device reaches that machine no more.".to_owned();
            self.say(Held::of(Reach::Away { why }));
            return self.wait(record, None, None).await;
        };
        let went = match came {
            Some(came) => Went::Ssh(came),
            None => {
                self.say(Held {
                    why: why.clone(),
                    ..Held::of(Reach::Connecting)
                });
                self.goes(&mut machine).await
            }
        };
        let went = match went {
            Went::Go(went) => went,
            Went::Ssh(Came::Live {
                device,
                line,
                session,
            }) => {
                self.left = None;
                let came = (device, line, session);
                return self.live_by_ssh(record, came, &machine, why).await;
            }
            Went::Ssh(Came::Revoked { device, asked, why }) => {
                self.left = None;
                // The concurrent go was dropped before we got here.
                // Publish the same refusal to the window and to a
                // retry with a new invitation at the same address.
                let dialler = &self.paired.0.dialler;
                let reach = dialler.reaches.revoked_by_ssh(self.at, asked, why)?;
                dialler.refused(&self.at).await;
                // The go dropped may have been the one by a new pairing:
                // on from the ID ssh heard refused, not from where it was.
                machine.device = device;
                let (doors, seed) = (self.doors.as_ref(), &self.seed);
                let on = (self.paired).goes_on(doors, &self.at, &mut machine, seed, true);
                let Some(went) = on.await.transpose() else {
                    self.say(Held::of(reach.clone()));
                    return self.wait(record, Some(&machine), Some(&reach)).await;
                };
                self.by_row.goes_on(&went);
                went
            }
        };
        // What the last road left is kept for this go's road where it went
        // by that relay again, which `live` takes; else it is let go of
        // here, as it drops.
        let again = matches!(went, Ok((Reach::Live { road: Road::Relay }, Some(_))));
        if !(again
            && self
                .left
                .as_ref()
                .is_some_and(|left| left.relay == machine.relay))
        {
            self.left = None;
        }
        let (reach, session) = match went {
            Ok(went) => went,
            Err(refusal) => {
                // No state there is kept for it: the record's change is
                // what it waits for.
                self.by_row.others_ended(false);
                self.say(Held::of(Reach::Away {
                    why: refusal.message,
                }));
                return self.wait(record, Some(&machine), None).await;
            }
        };
        let (Reach::Live { road }, Some(session)) = (&reach, session) else {
            (self.by_row).others_ended(matches!(reach, Reach::Refused { .. }));
            self.say(Held::of(reach.clone()));
            return self.wait(record, Some(&machine), Some(&reach)).await;
        };
        self.by_row.rests();
        let since = Instant::now();
        let ended = match self.address(*road, &machine).await {
            Ok(address) => {
                let road = (*road, None);
                self.live(record, road, session, address, &machine, why.take())
                    .await
            }
            Err(why) => {
                self.left = None;
                Reach::Away { why }
            }
        };
        (self.lost(record, ended, since, &machine, why, false)).await
    }

    /// The one go there by its door and its relay, with ssh beside it where
    /// a window brings the machine so: the first that comes to something.
    async fn goes(&mut self, machine: &mut Machine) -> Went {
        let anew = std::mem::take(&mut self.anew);
        self.by_row.goes_again();
        let door = machine.relay.is_none() || self.door_after.is_none_or(|at| at <= Instant::now());
        let (paired, doors, seed) = (self.paired.clone(), self.doors.clone(), self.seed.clone());
        let at = self.at;
        let go = paired.goes_there(doors.as_ref(), &at, machine, &seed, door, anew);
        tokio::pin!(go);
        loop {
            tokio::select! {
                went = &mut go => return Went::Go(went),
                came = self.by_row.next() => match came {
                    Some(came) => return Went::Ssh(came),
                    None => {
                        // It goes now already.
                        self.by_row.asked();
                        self.say(Held::of(Reach::Connecting));
                    }
                },
            }
        }
    }

    /// Live there by ssh, as the device its door let in and at the line it
    /// came by, until that ends; then the wait before the next go.
    async fn live_by_ssh(
        &mut self,
        record: &mut Record,
        (device, line, session): (DeviceId, Line, Box<dyn Welcomed>),
        went: &Machine,
        why: &mut Option<String>,
    ) -> Option<Came> {
        // The go may have learned its roads and paired the window anew.
        let machine = self.machine().unwrap_or_else(|| went.clone());
        let machine = self.paired.let_in_as(machine, device);
        // A door just learned is asked at once, one just asked is not.
        if machine.door.is_some() && machine.door != went.door {
            self.door_after = Some(Instant::now());
        }
        // What was asked while it was on its way, it answers.
        self.by_row.asked();
        self.anew = false;
        let road = Road::Ssh;
        self.paired
            .0
            .dialler
            .reaches
            .set(self.at, Reach::Live { road });
        let since = Instant::now();
        let address = format!("ws://127.0.0.1:{}/ws", line.port);
        let road = (road, Some(line));
        let ended = self.live(record, road, session, address, &machine, why.take());
        let ended = ended.await;
        (self.lost(record, ended, since, &machine, why, true)).await
    }

    /// The road live since `since` ended as `ended`, ssh's where `own`: is
    /// said, and the next go waits as that says, with `why` it went anew.
    async fn lost(
        &mut self,
        record: &mut Record,
        ended: Reach,
        since: Instant,
        machine: &Machine,
        why: &mut Option<String>,
        own: bool,
    ) -> Option<Came> {
        // A road that ended is where the device stands there, and the
        // next go waits as that says: unless another go, a refusal or a
        // connection closed as gone said more meanwhile.
        if let Reach::Away { why: dropped } = &ended {
            *why = Some(dropped.clone());
        }
        let reaches = &self.paired.0.dialler.reaches;
        // An immediate change ends this road without a wait. It
        // does not ask to retry through a refusal that comes before
        // the next go, as a Person's gesture does.
        let anew = std::mem::take(&mut self.anew);
        let reach = reaches.ended(self.at, ended, anew);
        let anew = anew && matches!(reach, Reach::Away { .. });
        let word = (!anew).then(|| Held::of(reach.clone()));
        (self.by_row).lost(word, since.elapsed(), own);
        if anew {
            return None;
        }
        self.say(Held::of(reach.clone()));
        if matches!(reach, Reach::Refused { .. }) {
            self.paired.0.dialler.refused(&self.at).await;
        }
        self.wait(record, Some(machine), Some(&reach)).await
    }

    /// This device's record here, watched.
    fn record(&self) -> Record {
        let paired = &self.paired.0;
        Record {
            kept: paired.kept.subscribe(),
            members: paired.members.subscribe(),
        }
    }

    /// The machine as this device's record has it now, by its key: a join
    /// may give it another id here, and the road stays.
    /// One only ssh brought is reached by that alone.
    fn machine(&self) -> Option<Machine> {
        (self.paired.reached_by(&self.at.0).into_iter())
            .find(|one| one.host_key == self.host_key)
            .or_else(|| self.row())
    }

    /// The pairing learned by ssh, even when this hold goes by a door.
    fn row(&self) -> Option<Machine> {
        self.paired
            .brought_as(&self.host_key, &self.seed.public_text())
    }

    /// Ends the hold where nobody hears it any more; else, as one came to
    /// hear it meanwhile, goes on.
    fn let_go(&self) -> bool {
        let mut holds = self.paired.0.holds.lock().unwrap();
        if self.said.receiver_count() > 0 {
            return false;
        }
        holds.remove(&self.at);
        true
    }

    /// Says `held` where it changed: what ssh comes to, where it goes there
    /// too and no road is live.
    fn say(&self, held: Held) {
        let held = match held.reach {
            Reach::Live { .. } => held,
            _ => self.by_row.says(held),
        };
        crate::tell_changed(&self.said, held);
    }

    /// Waits until the record or the state there is no longer the
    /// `machine` and `reach` its go ended at, or the wait of the away it
    /// ended at ends, or no longer stands, as a connection was made there;
    /// or until ssh came there, with its session, or the Person asked to go
    /// now.
    async fn wait(
        &mut self,
        record: &mut Record,
        machine: Option<&Machine>,
        reach: Option<&Reach>,
    ) -> Option<Came> {
        let reaches = self.paired.0.dialler.reaches.clone();
        let mut changes = reaches.changes();
        if self.machine().as_ref() != machine {
            return None;
        }
        loop {
            if reach.is_some_and(|reach| Some(reach) != reaches.of(&self.at).as_ref()) {
                return None;
            }
            let until = reach.and(reaches.waits_until(&self.at));
            if matches!(reach, Some(Reach::Away { .. })) && until.is_none() {
                return None;
            }
            tokio::select! {
                changed = record.changed() => if !changed || self.machine().as_ref() != machine {
                    return None;
                },
                Ok(()) = changes.changed() => {}
                () = sleep_until(until.unwrap_or_else(Instant::now)), if until.is_some() => return None,
                came = self.by_row.next() => {
                    self.anew |= self.by_row.asked();
                    if came.is_some() || self.anew {
                        return came;
                    }
                    self.say(Held::of(reach.cloned().unwrap_or(Reach::Connecting)));
                }
            }
        }
    }

    /// Where the page opens its session on `road`, or why it has none.
    async fn address(&self, road: Road, machine: &Machine) -> Result<String, String> {
        match road {
            Road::Door => (machine.door.as_deref())
                .and_then(socket)
                .ok_or_else(|| "its door on the tailnet has no address the page opens".to_owned()),
            Road::Relay => {
                let none = || "its relay carries no port here".to_owned();
                let relay = machine.relay.as_deref().ok_or_else(none)?;
                let dialler = &self.paired.0.dialler;
                let port = dialler.port_kept(
                    self.seed.clone(),
                    &self.host_key,
                    relay,
                    Some(team(machine)),
                );
                let port = port.await.map_err(|_| none())?;
                Ok(format!("ws://127.0.0.1:{port}/ws"))
            }
            // Its line says its own (`live_by_ssh`).
            Road::Ssh => Err(crate::going::NO_SSH.to_owned()),
        }
    }

    /// Live there on `road`, at `address`, by `session`, until that road
    /// ends; through the relay, or by ssh, whose line comes with it, moving
    /// to the door on the tailnet once it says welcome. `why` it went anew is said with it. Where the device
    /// stands there as it ends: away, or refused by its door. The relay's
    /// connection kept for it is closed as it ends, or as it is let go of.
    async fn live(
        &mut self,
        record: &mut Record,
        (mut road, mut line): (Road, Option<Line>),
        mut session: Box<dyn Welcomed>,
        address: String,
        machine: &Machine,
        why: Option<String>,
    ) -> Reach {
        let mut carried = self.carried(machine.relay.clone().filter(|_| road == Road::Relay));
        // What the last road left on this relay (`once`) is this one's
        // from here.
        if let Some(mut left) = self.left.take() {
            left.relay = None;
        }
        // A door withdrawn takes its failed dials with it. An address
        // learned while this go was on its way is tried at once too.
        if machine.door.is_none() {
            self.clear_door_wait();
        }
        // The record changed while it went: a road it no longer has is
        // not said.
        let now = self.machine();
        if now.as_ref() != Some(machine) {
            self.leave(&mut carried, line.take(), now.as_ref());
            carried.release().await;
            return self.changed();
        }
        self.held_at(road, address, why, machine);
        let mut since = Instant::now();
        let mut pings = interval_at(Instant::now() + PINGS_EVERY, PINGS_EVERY);
        pings.set_missed_tick_behavior(MissedTickBehavior::Delay);
        // Within the first ping's wait, so a road that dies meanwhile is
        // found as soon. A go by ssh asked it already.
        // A row's roads can both change, even when it still has both.
        let short = machine.door.is_none() || machine.relay.is_none();
        if road != Road::Ssh && (short || self.row().is_some()) {
            self.paired
                .learn_roads(session.as_mut(), &self.host_key)
                .await;
        }
        let door = machine.door.as_deref().and_then(socket);
        // Asking for a missing address belongs to this session. Its
        // wait must never put off a dial of a newly learned door.
        let mut ask_in = DOOR_FIRST;
        let mut ask_at = Instant::now() + ask_in;
        let mut missed = 0;
        let ended = loop {
            // The ask for addresses or a call on this session may
            // have heard its goodbye. Do not wait for another ping.
            if let Some(why) = session.revoked() {
                break reach_of(Err(Gone::Refused(why)));
            }
            let check = match road {
                Road::Relay if machine.door.is_none() => Some(ask_at),
                Road::Relay | Road::Ssh if door.is_some() => Some(self.door_not_before()),
                _ => None,
            };
            tokio::select! {
                _ = pings.tick() => {
                    // A ping whose frame is not even sent in time: its
                    // session is let go of whole.
                    let pinged = tokio::time::timeout(PINGS_EVERY * 2, session.ping(PINGS_EVERY));
                    match pinged.await {
                        Ok(Pinged::Answered) => missed = 0,
                        Ok(Pinged::Closed) => {
                            if let Some(why) = session.revoked() {
                                break reach_of(Err(Gone::Refused(why)));
                            }
                            // Its ssh runs on: the window is there by
                            // another id maybe, as of one network now.
                            if let Some(line) = line.take() {
                                self.by_row.keeps(line);
                            }
                            break self.ended(road, since, "it closed the session");
                        }
                        Ok(Pinged::Silent) => {
                            missed += 1;
                            if missed >= 2 {
                                break self.ended(road, since, "it answered no ping twice");
                            }
                        }
                        Err(_) => break self.ended(road, since, "it took no ping"),
                    }
                }
                Some(asked) = self.asks.recv() => {
                    // One whose asker stopped waiting is not asked.
                    if !asked.answer.is_closed() {
                        // Bound as a ping is, so the road is not left
                        // unwatched long.
                        let asking = session.ask(asked.method, asked.params);
                        let answer = tokio::time::timeout(PINGS_EVERY * 2, asking).await;
                        let _ = asked.answer.send(answer.unwrap_or(Err(None)));
                    }
                }
                code = ends(&mut line) => {
                    let why = format!("its ssh ended (code {code})");
                    break self.ended(road, since, &why);
                }
                changed = record.changed() => {
                    // A record kept no more keeps nothing for a next go.
                    let now = changed.then(|| self.machine()).flatten();
                    if now.as_ref() != Some(machine) {
                        self.leave(&mut carried, line.take(), now.as_ref());
                        break self.changed();
                    }
                },
                () = sleep_until(check.unwrap_or_else(Instant::now)), if check.is_some() => {
                    let Some(address) = door.as_ref() else {
                        self.paired.missing_door(session.as_mut(), &self.host_key).await;
                        ask_at = later(&mut ask_in);
                        continue;
                    };
                    let again = (self.paired)
                        .door_as(self.doors.as_ref(), machine, &self.seed)
                        .await;
                    match again {
                        Ok(welcomed) => {
                            carried.release().await;
                            line = None;
                            (road, session, since, missed) = (Road::Door, welcomed, Instant::now(), 0);
                            self.clear_door_wait();
                            pings.reset();
                            self.paired.0.dialler.reaches.set(self.at, Reach::Live { road });
                            let why = "its door on the tailnet answers again".to_owned();
                            self.held_at(road, address.to_owned(), Some(why), machine);
                        }
                        // Removed there: the relay says no more than its door.
                        Err(refused @ Gone::Refused(_)) => break reach_of(Err(refused)),
                        _ => self.door_later(),
                    }
                }
            }
        };
        // From its door to its relay at once, where one is there: the
        // device is away there at no time (#2774).
        // The door, even one that held long, is asked again only later,
        // from the relay.
        if road == Road::Door && machine.relay.is_some() && matches!(ended, Reach::Away { .. }) {
            self.anew = true;
            self.door_not_before();
        }
        carried.release().await;
        ended
    }

    /// What a road on `relay` carries: the relay's connection, kept for it.
    fn carried(&self, relay: Option<String>) -> Carried {
        Carried {
            paired: self.paired.clone(),
            seed: self.seed.clone(),
            host_key: self.host_key.clone(),
            relay,
        }
    }

    /// The record changed to `now` while `carried` held: a relay it still
    /// names keeps its connection, which the page's session rides
    /// (`port_kept`), for the next go to take again ([`Holding::left`]), so
    /// what the page asks there meanwhile, as Add's, is not cut (#3352).
    /// Another relay, or none, leaves it to `carried` to let go of. An
    /// ssh's `line` is kept so too, for as long as the machine is reached.
    fn leave(&mut self, carried: &mut Carried, line: Option<Line>, now: Option<&Machine>) {
        if let (Some(line), Some(_)) = (line, now) {
            self.by_row.keeps(line);
        }
        if carried.relay.is_some() && now.is_some_and(|now| now.relay == carried.relay) {
            self.left = Some(self.carried(carried.relay.take()));
        }
    }

    /// Says the device live there on `road`, at `address`; at the door on
    /// the tailnet, this engine carries the Person's Quiet there too.
    fn held_at(&self, road: Road, address: String, why: Option<String>, machine: &Machine) {
        if let (Road::Door, Some(door)) = (road, &machine.door) {
            let at = TeamAt {
                host_key: self.host_key.clone(),
                door: door.clone(),
                seed: self.seed.clone(),
                team: team(machine),
            };
            if let Err(refusal) = self.paired.0.dialler.team_at(at) {
                tracing::debug!(%refusal, "a machine held at its door carries no Quiet there");
            }
        }
        self.say(Held {
            reach: Reach::Live { road },
            address: Some(address),
            why,
            device: Some(machine.device),
            ..Held::of(Reach::Connecting)
        });
    }

    /// `road` ended, held since `since`, for `why`: away. A door that held
    /// less than [`HELD_LONG`] is asked again later, and not until then;
    /// one that held is asked again first, where no relay is there to go
    /// to before it (`live`).
    fn ended(&mut self, road: Road, since: Instant, why: &str) -> Reach {
        let why = match road {
            Road::Door => {
                match since.elapsed() < HELD_LONG {
                    true => self.door_later(),
                    false => self.clear_door_wait(),
                }
                format!("its door on the tailnet stopped answering: {why}")
            }
            Road::Relay => format!("it stopped answering through its relay: {why}"),
            Road::Ssh => format!("it stopped answering through ssh: {why}"),
        };
        Reach::Away { why }
    }

    /// The record here changed: away, and the next go goes at once.
    fn changed(&mut self) -> Reach {
        self.anew = true;
        let why = "its record here changed".to_owned();
        Reach::Away { why }
    }

    /// When the door on the tailnet is asked again, from the relay: after
    /// its wait from now, unless a time is set already.
    fn door_not_before(&mut self) -> Instant {
        *(self.door_after).get_or_insert_with(|| Instant::now() + self.door_wait)
    }

    /// The door on the tailnet waits twice as long as the last time, to
    /// [`DOOR_MOST`], before it is asked again.
    fn door_later(&mut self) {
        self.door_after = Some(later(&mut self.door_wait));
    }

    fn clear_door_wait(&mut self) {
        self.door_wait = DOOR_FIRST;
        self.door_after = None;
    }
}

/// The same backoff for learning a door and trying one.
fn later(wait: &mut Duration) -> Instant {
    *wait = (*wait * 2).min(DOOR_MOST);
    Instant::now() + *wait
}

/// The relay's connection a road held keeps, closed as the road ends,
/// moves to the door, or is let go of: one that carries nothing more may
/// not have closed yet, until QUIC's idle timeout, and the next go dials
/// anew.
struct Carried {
    paired: Paired,
    seed: Seed,
    host_key: String,
    relay: Option<String>,
}

impl Carried {
    async fn release(&mut self) {
        if let Some(relay) = self.relay.take() {
            let dialler = &self.paired.0.dialler;
            dialler
                .forget_kept(&self.seed, &self.host_key, &relay)
                .await;
        }
    }
}

impl Drop for Carried {
    fn drop(&mut self) {
        // Let go of mid-road, as nobody hears the hold any more.
        if let Some(relay) = self.relay.take()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            let (paired, seed, host_key) = (
                self.paired.clone(),
                self.seed.clone(),
                self.host_key.clone(),
            );
            runtime.spawn(async move {
                (paired.0.dialler)
                    .forget_kept(&seed, &host_key, &relay)
                    .await;
            });
        }
    }
}

/// Waits until `line`'s ssh ends: the code it ended with; for ever on a
/// road that has none.
async fn ends(line: &mut Option<Line>) -> i32 {
    match line {
        Some(line) => line.ends().await,
        None => std::future::pending().await,
    }
}

/// The roads the machine of `session` says it has itself, asked there
/// (`network.shown`).
async fn says_there(session: &mut dyn Welcomed) -> Result<Said, String> {
    let asked = tokio::time::timeout(PINGS_EVERY, session.ask("network.shown", json!({})));
    match asked.await {
        Ok(Ok(answer)) => Said::from_shown(answer).map_err(|error| error.to_string()),
        Ok(Err(refusal)) => Err(refusal.map_or_else(|| "no answer".to_owned(), |no| no.message)),
        Err(_) => Err("no answer in time".to_owned()),
    }
}

/// This device's record here, watched: what it keeps, and its members.
struct Record {
    kept: watch::Receiver<u64>,
    members: watch::Receiver<Vec<Member>>,
}

impl Record {
    /// Waits until the record changes; false where it is kept no more.
    async fn changed(&mut self) -> bool {
        let changed = tokio::select! {
            changed = self.kept.changed() => changed.is_ok(),
            changed = self.members.changed() => changed.is_ok(),
        };
        // One write may change both: it is read once.
        self.kept.mark_unchanged();
        self.members.mark_unchanged();
        changed
    }
}

/// The team `machine` is reached as, by the device it is there.
fn team(machine: &Machine) -> DialledTeam {
    DialledTeam {
        device: machine.device,
        name: machine.name.clone(),
    }
}

/// The page's session at the door of `door`: `wss://<host>/ws`.
fn socket(door: &str) -> Option<String> {
    Some(format!("wss://{}/ws", crate::door_host(door)?))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::PairedDevice;
    use crate::going::{Attempt, Coming, WAITS_FIRST};
    use async_trait::async_trait;
    use banda_kernel::Code;
    use banda_kernel::devices::Pipe;
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use iroh::SecretKey;
    use serde_json::Value;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    /// How a held session answers a ping.
    #[derive(Clone, Copy)]
    enum Pong {
        Answers,
        Revoked,
        Silent,
        Closed,
    }

    /// A session that answers its pings as set, then answers each;
    /// `network.shown` and `network.log` as set, else nothing; and any
    /// other ask by its name.
    struct Session(VecDeque<Pong>, Option<Value>, bool, Option<Value>);

    impl Session {
        fn of(pongs: impl IntoIterator<Item = Pong>) -> Box<dyn Welcomed> {
            Box::new(Session(pongs.into_iter().collect(), None, false, None))
        }
    }

    #[async_trait]
    impl Welcomed for Session {
        async fn ask(&mut self, method: &str, _: Value) -> Result<Value, Option<Refusal>> {
            match method {
                "network.shown" => self.1.clone().ok_or(None),
                "network.log" => self.3.clone().ok_or(None),
                "revoked" => {
                    self.2 = true;
                    Err(None)
                }
                _ => Ok(json!({ "asked": method })),
            }
        }

        fn revoked(&self) -> Option<Refusal> {
            self.2.then(|| Refusal::new(Code::Revoked, "Removed here."))
        }

        async fn ping(&mut self, within: Duration) -> Pinged {
            match self.0.pop_front().unwrap_or(Pong::Answers) {
                Pong::Answers => Pinged::Answered,
                Pong::Revoked => {
                    self.2 = true;
                    Pinged::Closed
                }
                Pong::Closed => Pinged::Closed,
                Pong::Silent => {
                    tokio::time::sleep(within).await;
                    Pinged::Silent
                }
            }
        }
    }

    /// The doors on the tailnet as a test has them: whether each ask
    /// takes a connection, then always; each hello's answer, then a
    /// welcome; how each session welcomed answers its pings; the doors
    /// asked.
    #[derive(Default)]
    pub(crate) struct Roads {
        up: Mutex<VecDeque<bool>>,
        hellos: Mutex<VecDeque<Result<(), Option<Refusal>>>>,
        sessions: Mutex<VecDeque<Vec<Pong>>>,
        asked: Mutex<Vec<String>>,
        /// The device each hello came as.
        pub(crate) comers: Mutex<Vec<DeviceId>>,
        /// What each session there answers `network.shown`.
        shown: Mutex<Option<Value>>,
        /// What it answers `network.log`.
        log: Mutex<Option<Value>>,
        /// What a window hands the device here as the first hello is said.
        hands: Mutex<Option<(Paired, DeviceId, Machine)>>,
    }

    impl Roads {
        /// Its door says no to a hello by each of `says` in turn, then
        /// takes one.
        pub(crate) fn says(says: Vec<Refusal>) -> Self {
            let hellos = says.into_iter().map(|no| Err(Some(no))).collect();
            Self {
                hellos: Mutex::new(hellos),
                ..Self::default()
            }
        }

        /// Its door takes a hello, with `log` for its network's, and says
        /// `no` to the next.
        pub(crate) fn takes_then_says(log: Value, no: Refusal) -> Self {
            Self {
                hellos: Mutex::new([Ok(()), Err(Some(no))].into()),
                log: Mutex::new(Some(log)),
                ..Self::default()
            }
        }
    }

    #[async_trait]
    impl Hello for Roads {
        async fn line(&self, _: &str) -> Option<Box<dyn Pipe>> {
            Some(Box::new(tokio::io::duplex(8).0))
        }

        async fn tailnet(&self, door: &str) -> Option<Box<dyn Pipe>> {
            self.asked.lock().unwrap().push(door.to_owned());
            let up = self.up.lock().unwrap().pop_front().unwrap_or(true);
            up.then(|| Box::new(tokio::io::duplex(8).0) as Box<dyn Pipe>)
        }

        async fn hello(
            &self,
            _: Box<dyn Pipe>,
            _: &str,
            coming: Coming,
        ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
            assert_eq!(
                coming.comes,
                crate::ComesAs::Page,
                "a device comes as the page"
            );
            self.comers.lock().unwrap().push(coming.device);
            if let Some((paired, window, now)) = self.hands.lock().unwrap().take() {
                let owner = crate::invited::Owner::machine();
                paired.hand(owner, window, vec![now]).unwrap();
            }
            self.hellos.lock().unwrap().pop_front().unwrap_or(Ok(()))?;
            let pongs = self.sessions.lock().unwrap().pop_front();
            let shown = self.shown.lock().unwrap().clone();
            Ok(Box::new(Session(
                pongs.unwrap_or_default().into(),
                shown,
                false,
                self.log.lock().unwrap().clone(),
            )))
        }
    }

    fn host() -> String {
        URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[2; 32]).public().as_bytes())
    }

    const DOOR: &str = "https://arc.example.ts.net";

    /// This machine going by `roads`, with the window's device of seed
    /// `[1; 32]` handed arc at `relay` beside its door.
    fn here(
        roads: Arc<Roads>,
        relay: Option<&str>,
    ) -> (tempfile::TempDir, Paired, DeviceId, Machine) {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        paired.goes_by(roads);
        let key = URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[1; 32]).public().as_bytes());
        let added = paired.add_as(crate::tests::add(&key, "window"), None, paired.0.owner);
        let device = added.unwrap().id;
        let machine = Machine {
            name: "arc".to_owned(),
            host_key: host(),
            door: Some(DOOR.to_owned()),
            relay: relay.map(str::to_owned),
            device: DeviceId::new(),
        };
        let owner = crate::invited::Owner::machine();
        paired.hand(owner, device, vec![machine.clone()]).unwrap();
        (dir, paired, device, machine)
    }

    fn at() -> At {
        let host = crate::dialled::host_of(&host()).unwrap();
        (SecretKey::from_bytes(&[1; 32]).public(), host)
    }

    fn holding(
        paired: &Paired,
        said: watch::Sender<Held>,
        asks: mpsc::Receiver<AskedThere>,
    ) -> Holding {
        let (doors, wants) = (paired.doors().unwrap(), watch::channel(Wanted::default()).1);
        let by_row = ByRow::new(paired.clone(), doors, host(), Seed([1; 32]), wants);
        Holding::new(at(), by_row, said, asks)
    }

    /// The window's hold at arc, heard.
    fn hears(paired: &Paired) -> watch::Receiver<Held> {
        let doors = paired.doors().unwrap();
        paired.held_at(at(), &host(), &Seed([1; 32]), doors, None)
    }

    /// A hold that nobody hears, to drive by hand.
    fn unheard(paired: &Paired) -> Holding {
        holding(
            paired,
            watch::channel(Held::of(Reach::Connecting)).0,
            mpsc::channel(1).1,
        )
    }

    /// What `hears` says once `said` holds, failing where no hold says it
    /// in [`WAITS_LONG`], rather than waiting on.
    async fn heard(hears: &mut watch::Receiver<Held>, said: impl FnMut(&Held) -> bool) -> Held {
        let heard = tokio::time::timeout(WAITS_LONG, hears.wait_for(said));
        heard.await.expect("said in time").unwrap().clone()
    }

    /// A member's own word on an open session gives no address.
    /// Only the entries this network takes can give it one.
    #[tokio::test]
    async fn a_members_late_door_comes_only_from_its_signed_log() {
        use crate::joining::tests::{machine, pair};

        struct Answer(Value);
        #[async_trait]
        impl Welcomed for Answer {
            async fn ask(&mut self, method: &str, _: Value) -> Result<Value, Option<Refusal>> {
                match method {
                    "network.shown" => Ok(
                        json!({ "machines": [{ "here": true, "doors": ["https://wrong.example"] }] }),
                    ),
                    "network.log" => Ok(self.0.clone()),
                    _ => panic!("unexpected {method}"),
                }
            }

            async fn ping(&mut self, _: Duration) -> Pinged {
                Pinged::Answered
            }
        }

        let (_base, paired) = machine();
        let (_there, remote) = machine();
        let (_elsewhere, unrelated) = machine();
        pair(&paired, &remote);
        let host = remote.host_key_text();
        remote.served_at(vec![DOOR.into()]);
        remote.say_doors().unwrap();
        let before = paired.entries();
        let doors = || {
            paired
                .machines()
                .into_iter()
                .find(|m| m.host_key == host)
                .unwrap()
                .doors
        };
        assert!(doors().is_empty());
        paired
            .missing_door(&mut Answer(json!(unrelated.entries())), &host)
            .await;
        assert_eq!(paired.entries(), before);
        assert!(doors().is_empty());
        paired
            .missing_door(&mut Answer(json!(remote.entries())), &host)
            .await;
        assert_eq!(doors(), [DOOR]);
        assert_eq!(paired.entries(), remote.entries());
    }

    /// The machine first served no door, then missed a read.
    /// The existing relay session stays up between both checks.
    #[tokio::test(start_paused = true)]
    async fn a_door_first_served_after_connect_is_learned_on_the_live_relay() {
        struct Late(usize);
        #[async_trait]
        impl Welcomed for Late {
            async fn ask(&mut self, method: &str, _: Value) -> Result<Value, Option<Refusal>> {
                assert_eq!(method, "network.shown");
                self.0 += 1;
                match self.0 {
                    1 => Ok(json!({ "machines": [{ "here": true, "doors": [] }] })),
                    2 => Err(None),
                    _ => Ok(json!({ "machines": [{ "here": true, "doors": [DOOR] }] })),
                }
            }

            async fn ping(&mut self, _: Duration) -> Pinged {
                Pinged::Answered
            }
        }

        let (_dir, paired, device, mut machine) = here(Arc::default(), Some("http://127.0.0.1:9"));
        machine.door = None;
        paired
            .hand(
                crate::invited::Owner::machine(),
                device,
                vec![machine.clone()],
            )
            .unwrap();
        let (said, hears) = watch::channel(Held::of(Reach::Connecting));
        let mut held = holding(&paired, said, mpsc::channel(1).1);
        let mut record = held.record();
        let began = Instant::now();
        // A door since withdrawn had stopped answering.
        held.door_wait = DOOR_MOST;
        held.door_after = Some(began + DOOR_MOST);
        let live = held.live(
            &mut record,
            (Road::Relay, None),
            Box::new(Late(0)),
            "ws://127.0.0.1:9/ws".to_owned(),
            &machine,
            None,
        );
        let ended = tokio::time::timeout(DOOR_FIRST * 4, live)
            .await
            .expect("never asked again");
        assert!(
            matches!(ended, Reach::Away { .. }) && held.anew,
            "go again at once"
        );
        assert_eq!(hears.borrow().reach, Reach::Live { road: Road::Relay });
        assert!(began.elapsed() >= DOOR_FIRST * 3);
        assert_eq!(held.machine().unwrap().door.as_deref(), Some(DOOR));
        assert_eq!(held.door_after, None, "try the new door on the next go");
        assert_eq!(held.door_wait, DOOR_FIRST);
    }

    #[tokio::test]
    async fn a_door_said_before_or_during_a_join_is_no_member_address() {
        use crate::invited::Owner;
        use crate::joining::tests::{machine, pair};

        struct Joins(Paired, Paired);
        #[async_trait]
        impl Welcomed for Joins {
            async fn ask(&mut self, method: &str, _: Value) -> Result<Value, Option<Refusal>> {
                assert_eq!(method, "network.shown");
                pair(&self.0, &self.1);
                Ok(json!({ "machines": [{ "here": true, "doors": [DOOR] }] }))
            }

            async fn ping(&mut self, _: Duration) -> Pinged {
                Pinged::Answered
            }
        }

        for during in [true, false] {
            let ((_here, here), (_there, there)) = (machine(), machine());
            let host = there.host_key_text();
            let add = crate::tests::add(&URL_SAFE_NO_PAD.encode([7; 32]), "phone");
            let phone = here.add_as(add, None, here.0.owner).unwrap().id;
            let handed = Machine {
                name: "arc".to_owned(),
                host_key: host.clone(),
                door: None,
                relay: Some("https://relay.example".to_owned()),
                device: DeviceId::new(),
            };
            here.hand(Owner::machine(), phone, vec![handed.clone()])
                .unwrap();
            if during {
                here.missing_door(&mut Joins(here.clone(), there.clone()), &host)
                    .await;
                assert!(!here.0.says.lock().unwrap().contains_key(&host));
            } else {
                let said = Said {
                    door: Some(DOOR.to_owned()),
                    relay: None,
                };
                assert!(here.says_roads(&host, said).unwrap());
                assert_eq!(here.other_doors(), ["arc.example.ts.net"]);
                pair(&here, &there);
            }
            assert!(here.is_other(&host));
            assert_eq!(here.reached(Some(phone)), [handed]);
            assert!(here.other_doors().is_empty());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_door_learned_after_a_relay_closes_is_tried_on_the_next_go() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, device, mut machine) = here(roads.clone(), Some("http://127.0.0.1:9"));
        let missing = Machine {
            door: None,
            ..machine.clone()
        };
        let owner = crate::invited::Owner::machine();
        paired.hand(owner, device, vec![missing.clone()]).unwrap();
        let mut held = unheard(&paired);
        let mut record = held.record();
        let live = held.live(
            &mut record,
            (Road::Relay, None),
            Session::of([Pong::Answers, Pong::Answers, Pong::Closed]),
            "ws://127.0.0.1:9/ws".to_owned(),
            &missing,
            None,
        );
        assert!(matches!(live.await, Reach::Away { .. }));
        // A missed address check on the relay was no failed door dial.
        paired.hand(owner, device, vec![machine.clone()]).unwrap();
        assert_eq!(held.door_after, None, "new door left waiting");
        held.goes(&mut machine).await;
        assert_eq!(*roads.asked.lock().unwrap(), [DOOR]);
    }

    #[tokio::test(start_paused = true)]
    async fn through_the_relay_a_hold_moves_to_the_door_once_it_says_welcome_and_says_why() {
        let roads = Arc::new(Roads::default());
        roads.up.lock().unwrap().push_back(false);
        let (_dir, paired, _, machine) = here(roads.clone(), Some("http://127.0.0.1:9"));
        let (said, mut hears) = watch::channel(Held::of(Reach::Connecting));
        let mut held = holding(&paired, said, mpsc::channel(1).1);
        let started = Instant::now();
        // Live through the relay, at this machine's port on its connection.
        let address = held.address(Road::Relay, &machine).await.unwrap();
        assert!(address.starts_with("ws://127.0.0.1:"), "{address}");
        let live = tokio::spawn(async move {
            let record = &mut held.record();
            held.live(
                record,
                (Road::Relay, None),
                Session::of([]),
                address,
                &machine,
                None,
            )
            .await
        });
        let now = heard(&mut hears, |held| {
            held.reach == Reach::Live { road: Road::Relay }
        })
        .await;
        assert_eq!(now.why, None);
        // The door is asked after 10 s and does not answer, then 20 s
        // after that it says welcome: the hold moves there, and says why.
        let now = heard(&mut hears, |held| {
            held.reach == Reach::Live { road: Road::Door }
        })
        .await;
        assert_eq!(now.address.as_deref(), Some("wss://arc.example.ts.net/ws"));
        let why = "its door on the tailnet answers again";
        assert_eq!(now.why.as_deref(), Some(why));
        assert_eq!(*roads.asked.lock().unwrap(), [DOOR, DOOR]);
        let waited = started.elapsed();
        assert!(waited >= DOOR_FIRST * 3, "{waited:?}");
        // It is this device's state there for whoever reads it.
        let reach = paired.0.dialler.reaches.of(&at());
        assert_eq!(reach, Some(Reach::Live { road: Road::Door }));
        // At the door, the engine carries the Person's Quiet there too.
        let doors = paired.0.dialler.team_doors().borrow().clone();
        assert!(
            doors.iter().any(|one| one.door.as_deref() == Some(DOOR)),
            "{doors:?}"
        );
        live.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn a_new_hold_after_a_record_change_inherits_no_away_or_wait() {
        for gone in [false, true] {
            let (_dir, paired, _, machine) = here(Arc::default(), Some("http://127.0.0.1:9"));
            let mut held = unheard(&paired);
            let reaches = &paired.0.dialler.reaches;
            reaches.set(at(), Reach::Live { road: Road::Relay });
            let mut record = held.record();
            // The relay can already have said the old road was gone.
            if gone {
                reaches.gone(at(), "closed");
                assert!(reaches.waits_until(&at()).is_some());
            }
            let changes = reaches.changes();
            let mut why = None;
            let ended = held.changed();
            let next = held.lost(
                &mut record,
                ended,
                Instant::now(),
                &machine,
                &mut why,
                false,
            );
            assert!(next.await.is_none());
            assert_eq!(why.as_deref(), Some("its record here changed"));
            assert!(changes.has_changed().unwrap(), "the old road ended");
            // A join replaces the hold before the next go on the old one.
            // The same key goes at once, with no explicit retry.
            assert_eq!(reaches.waits_until(&at()), None);
            drop(
                reaches
                    .going(at(), Attempt::Normal)
                    .expect("no failure to wait for"),
            );
            assert_eq!(reaches.of(&at()), None, "no live road left either");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_changed_record_does_not_retry_over_a_signed_refusal() {
        for early in [true, false] {
            let roads = Arc::new(Roads::default());
            let (_dir, paired, _, mut machine) = here(roads.clone(), None);
            let mut held = unheard(&paired);
            let mut record = held.record();
            let mut why = None;
            let mut before = machine.clone();
            before.name = "before".to_owned();
            let ended = held.changed();
            let refused = Reach::Refused {
                code: Code::Revoked,
                why: "removed".to_owned(),
            };
            // A go there may hear the removal on either side of the change.
            let reaches = &paired.0.dialler.reaches;
            reaches.set(at(), Reach::Live { road: Road::Door });
            if early {
                reaches.set(at(), refused.clone());
            }
            let next = held.lost(&mut record, ended, Instant::now(), &before, &mut why, false);
            assert!(next.await.is_none());
            if !early {
                reaches.set(at(), refused.clone());
            }
            let went = held.goes(&mut machine).await;
            assert!(
                roads.asked.lock().unwrap().is_empty(),
                "dialled after removal"
            );
            assert!(matches!(went, Went::Go(Ok((reach, None))) if reach == refused));
        }
    }

    /// #3352: as a record changes, as Add's hand changes it, a relay it
    /// still names keeps the connection the hold carried, which the
    /// page's session rides, until a next go takes it or not; another
    /// relay lets it go.
    #[tokio::test]
    async fn a_record_that_changed_keeps_the_relay_s_connection_it_still_names() {
        use crate::dialled::tests::{a_door_near, get, kept, near_here};
        let (_held, _door, near, host_key) = a_door_near().await;
        let (_dir, here) = near_here(&near);
        here.goes_by(Arc::new(Roads::default()));
        let (relay, seed) = ("http://127.0.0.1:9", Seed([9; 32]));
        let mut held = Holding {
            host_key: host_key.clone(),
            seed: seed.clone(),
            ..unheard(&here)
        };
        let dialler = &here.0.dialler;
        let open = || async {
            let port = dialler.port_kept(seed.clone(), &host_key, relay, None);
            let answered = tokio::time::timeout(Duration::from_secs(20), get(port.await.unwrap()));
            assert!(
                answered
                    .await
                    .expect("the door answers")
                    .ends_with("the door")
            );
            assert_eq!(kept(dialler).await, 1, "the go's connection is kept");
        };
        let machine = |relay: Option<&str>| Machine {
            name: "devbox".to_owned(),
            host_key: host_key.clone(),
            door: None,
            relay: relay.map(str::to_owned),
            device: DeviceId::new(),
        };
        open().await;
        // Its device changed, its relay did not: the connection stays, for
        // the next go to take again.
        let mut carried = held.carried(Some(relay.to_owned()));
        held.leave(&mut carried, None, Some(&machine(Some(relay))));
        drop(carried);
        tokio::task::yield_now().await;
        assert_eq!(kept(dialler).await, 1, "kept for the next go");
        // A next go that does not take it, as it went by the door, lets it go.
        held.left = None;
        let gone = async {
            while kept(dialler).await > 0 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let gone = tokio::time::timeout(Duration::from_secs(5), gone).await;
        gone.expect("let go of as nobody takes it");
        // Its relay went: the road lets the connection go as it ends.
        open().await;
        let mut carried = held.carried(Some(relay.to_owned()));
        held.leave(&mut carried, None, Some(&machine(None)));
        assert!(held.left.is_none(), "nothing left for a next go");
        carried.release().await;
        assert_eq!(kept(dialler).await, 0, "let go of");
    }

    #[tokio::test(start_paused = true)]
    async fn a_door_that_refuses_the_device_through_the_relay_ends_the_hold_there() {
        let roads = Arc::new(Roads::default());
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        roads.hellos.lock().unwrap().push_back(Err(Some(removed)));
        let (_dir, paired, _, machine) = here(roads.clone(), Some("http://127.0.0.1:9"));
        let mut held = unheard(&paired);
        let address = "ws://127.0.0.1:1/ws".to_owned();
        let record = &mut held.record();
        let ended = held
            .live(
                record,
                (Road::Relay, None),
                Session::of([]),
                address,
                &machine,
                None,
            )
            .await;
        assert!(
            matches!(
                ended,
                Reach::Refused {
                    code: Code::Revoked,
                    ..
                }
            ),
            "{ended:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_road_ends_as_its_session_closes_or_answers_no_ping_twice_never_on_one() {
        let (_dir, paired, _, machine) = here(Arc::default(), None);
        let mut held = unheard(&paired);
        let address = || "wss://arc.example.ts.net/ws".to_owned();
        // One ping unanswered, then answered, then two: it ends at the
        // second of those, some four pings on.
        let pongs = [Pong::Silent, Pong::Answers, Pong::Silent, Pong::Silent];
        let started = Instant::now();
        let record = &mut held.record();
        let ended = held
            .live(
                record,
                (Road::Door, None),
                Session::of(pongs),
                address(),
                &machine,
                None,
            )
            .await;
        let why = "its door on the tailnet stopped answering: it answered no ping twice";
        assert_eq!(
            ended,
            Reach::Away {
                why: why.to_owned()
            }
        );
        let waited = started.elapsed();
        assert!(waited >= PINGS_EVERY * 4, "{waited:?}");
        // A session that closes ends it at the next ping.
        let started = Instant::now();
        let ended = held.live(
            record,
            (Road::Door, None),
            Session::of([Pong::Closed]),
            address(),
            &machine,
            None,
        );
        let ended = ended.await;
        assert!(matches!(&ended, Reach::Away { why } if why.ends_with("it closed the session")));
        assert!(started.elapsed() <= PINGS_EVERY, "{:?}", started.elapsed());
    }

    #[tokio::test(start_paused = true)]
    async fn a_door_that_held_less_than_a_minute_waits_twice_as_long_and_one_that_held_starts_anew()
    {
        let (_dir, paired, _, _) = here(Arc::default(), None);
        let mut held = unheard(&paired);
        let now = Instant::now();
        held.ended(Road::Door, now, "gone");
        assert_eq!(held.door_wait, DOOR_FIRST * 2);
        assert_eq!(held.door_after, Some(now + DOOR_FIRST * 2));
        held.ended(Road::Door, now, "gone");
        assert_eq!(held.door_wait, DOOR_FIRST * 4);
        for _ in 0..10 {
            held.ended(Road::Door, now, "gone");
        }
        assert_eq!(held.door_wait, DOOR_MOST, "at most five minutes");
        // The relay's end leaves the door's wait as it is.
        held.ended(Road::Relay, now, "gone");
        assert_eq!(held.door_wait, DOOR_MOST);
        tokio::time::advance(HELD_LONG).await;
        held.ended(Road::Door, now, "gone");
        assert_eq!((held.door_wait, held.door_after), (DOOR_FIRST, None));
    }

    #[tokio::test(start_paused = true)]
    async fn two_who_hear_one_machine_share_one_hold_which_ends_with_the_last() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, _, _) = here(roads.clone(), None);
        let mut one = hears(&paired);
        let two = hears(&paired);
        assert_eq!(paired.0.holds.lock().unwrap().len(), 1);
        heard(&mut one, |held| {
            held.reach == Reach::Live { road: Road::Door }
        })
        .await;
        let address = two.borrow().address.clone();
        assert_eq!(address.as_deref(), Some("wss://arc.example.ts.net/ws"));
        assert_eq!(roads.asked.lock().unwrap().len(), 1, "one go for both");
        drop(one);
        tokio::time::sleep(PINGS_EVERY * 2).await;
        assert_eq!(
            paired.0.holds.lock().unwrap().len(),
            1,
            "one still hears it"
        );
        drop(two);
        tokio::time::sleep(PINGS_EVERY).await;
        assert!(
            paired.0.holds.lock().unwrap().is_empty(),
            "nothing left held"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn an_ssh_removal_supersedes_the_old_welcome_restored_by_a_cancelled_dial() {
        let reaches = crate::going::Reaches::default();
        let live = Reach::Live { road: Road::Door };
        reaches.set(at(), live.clone());
        let pending = reaches.going(at(), Attempt::Normal).unwrap();
        tokio::time::advance(Duration::from_secs(3)).await;
        let asked = Instant::now();
        assert!(
            reaches
                .revoked_by_ssh(at(), asked, "late".to_owned())
                .is_none()
        );
        drop(pending);
        assert_eq!(reaches.of(&at()), Some(live));
        let heard = reaches.revoked_by_ssh(at(), asked, "removed".to_owned());
        assert!(matches!(
            heard,
            Some(Reach::Refused {
                code: Code::Revoked,
                ..
            })
        ));
    }

    /// ssh says the old ID removed first, and drops the go that was on its
    /// way to the new pairing: the hold still goes by it (#5166).
    #[tokio::test(start_paused = true)]
    async fn a_removal_on_the_ssh_forward_hides_no_pairing_handed_since() {
        for known in [false, true] {
            let (_dir, paired, seed, window) = crate::bringing::tests::at_arc();
            let old = paired.brought("arc", &seed).unwrap().machine();
            let new = Machine {
                door: Some(DOOR.to_owned()),
                device: DeviceId::new(),
                ..old.clone()
            };
            let owner = crate::invited::Owner::machine();
            paired.hand(owner, window, vec![new.clone()]).unwrap();
            if known {
                // It was let in as the new one while ssh said the old.
                paired.known_as(&seed.public_text(), &new, &[]);
            }
            let roads = Arc::new(Roads::default());
            paired.goes_by(roads.clone());
            let (doors, wants) = (paired.doors().unwrap(), watch::channel(Wanted::default()).1);
            let there = (seed.secret().public(), at().1);
            let by_row = ByRow::new(paired.clone(), doors, host(), seed, wants);
            let (said, mut hears) = watch::channel(Held::of(Reach::Connecting));
            let mut hold = Holding::new(there, by_row, said, mpsc::channel(1).1);
            let came = Came::Revoked {
                device: old.device,
                asked: Instant::now(),
                why: "removed".to_owned(),
            };
            tokio::spawn(async move { hold.once(&mut None, Some(came)).await });
            let live = heard(&mut hears, |held| held.address.is_some()).await;
            assert_eq!(live.device, Some(new.device));
            assert_eq!(*roads.comers.lock().unwrap(), [new.device]);
        }
    }

    /// ssh was let in as one ID while a window handed a later one: the
    /// page is not told it is live as the ID no door took (#5208).
    #[tokio::test(start_paused = true)]
    async fn live_by_ssh_is_never_said_by_an_id_handed_as_the_hello_was_on_its_way() {
        let (_dir, paired, seed, window) = crate::bringing::tests::at_arc();
        let old = Machine {
            door: Some(DOOR.to_owned()),
            ..paired.brought("arc", &seed).unwrap().machine()
        };
        paired.goes_by(drops());
        let new = Machine {
            device: DeviceId::new(),
            ..old.clone()
        };
        let owner = crate::invited::Owner::machine();
        for (handed, live) in [(&old, true), (&new, false)] {
            paired.hand(owner, window, vec![handed.clone()]).unwrap();
            let (doors, wants) = (paired.doors().unwrap(), watch::channel(Wanted::default()).1);
            let there = (seed.secret().public(), at().1);
            let by_row = ByRow::new(paired.clone(), doors, host(), seed.clone(), wants);
            let (said, hears) = watch::channel(Held::of(Reach::Connecting));
            let mut hold = Holding::new(there, by_row, said, mpsc::channel(1).1);
            let came = Came::Live {
                device: old.device,
                line: Line::stands(9),
                session: Session::of([]),
            };
            let mut why = None;
            let once = hold.once(&mut why, Some(came));
            let ended = tokio::time::timeout(Duration::from_secs(1), once).await;
            let held = hears.borrow().clone();
            let says = (held.address.is_some(), held.device == Some(old.device));
            assert_eq!((ended.is_err(), says), (live, (live, live)));
        }
    }

    /// What a hold at arc says from its ssh's word on that `old` was
    /// removed there; no other road of it answers.
    async fn held_since_a_removal(
        paired: &Paired,
        seed: Seed,
        old: DeviceId,
    ) -> watch::Receiver<Held> {
        let (doors, wants) = (
            paired.doors().unwrap(),
            watch::channel(Wanted::of("arc", false, None)).1,
        );
        let there = (seed.secret().public(), at().1);
        let mut by_row = ByRow::new(paired.clone(), doors, host(), seed, wants);
        by_row.comes(Came::Revoked {
            device: old,
            asked: Instant::now(),
            why: "removed".to_owned(),
        });
        let mut came = by_row.next().await;
        assert!(matches!(came, Some(Came::Revoked { .. })));
        let (said, hears) = watch::channel(Held::of(Reach::Connecting));
        let mut hold = Holding::new(there, by_row, said, mpsc::channel(1).1);
        tokio::spawn(async move {
            loop {
                came = hold.once(&mut None, came).await;
            }
        });
        hears
    }

    /// Roads that connect, and whose every hello drops.
    fn drops() -> Arc<Roads> {
        let roads = Roads::default();
        *roads.hellos.lock().unwrap() = (0..20).map(|_| Err(None)).collect();
        Arc::new(roads)
    }

    /// Only ssh reaches it, and its door refused the old ID over the
    /// forward: ssh sleeps, until a new pairing is handed (#5208).
    #[tokio::test(start_paused = true)]
    async fn ssh_asleep_since_a_removal_goes_again_by_the_pairing_handed_then() {
        let (dir, paired, seed, window) = crate::bringing::tests::at_arc();
        paired.goes_by(drops());
        // Half written, so its go says that before it starts any ssh.
        std::fs::write(dir.path().join("hosts.toml"), "[[").unwrap();
        let old = Machine {
            door: Some(DOOR.to_owned()),
            ..paired.brought("arc", &seed).unwrap().machine()
        };
        let owner = crate::invited::Owner::machine();
        paired.hand(owner, window, vec![old.clone()]).unwrap();
        let mut hears = held_since_a_removal(&paired, seed, old.device).await;
        let refused = |held: &Held| matches!(held.reach, Reach::Refused { .. });
        heard(&mut hears, refused).await;
        tokio::time::sleep(WAITS_LONG).await;
        assert!(refused(&hears.borrow()), "ssh goes by the ID refused");
        let new = Machine {
            device: DeviceId::new(),
            ..old
        };
        paired.hand(owner, window, vec![new]).unwrap();
        let ssh =
            |held: &Held| matches!(&held.reach, Reach::Away { why } if why.contains("hosts.toml"));
        heard(&mut hears, ssh).await;
    }

    /// The new pairing's roads drop: ssh, whose go ended with the removal,
    /// is tried again beside them.
    #[tokio::test(start_paused = true)]
    async fn ssh_goes_again_where_the_pairing_handed_since_is_away() {
        let (_dir, paired, window, old) = here(drops(), None);
        let new = Machine {
            device: DeviceId::new(),
            ..old.clone()
        };
        let owner = crate::invited::Owner::machine();
        paired.hand(owner, window, vec![new]).unwrap();
        let mut hears = held_since_a_removal(&paired, Seed([1; 32]), old.device).await;
        // Until then the row says why it is away, for the Person to retry.
        let away = |held: &Held| matches!(held.reach, Reach::Away { .. });
        let first = heard(&mut hears, away).await;
        assert!(!format!("{first:?}").contains("starts no ssh"));
        let ssh = |held: &Held| matches!(&held.reach, Reach::Away { why } if why.contains("starts no ssh"));
        heard(&mut hears, ssh).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_removal_on_the_ssh_forward_stops_all_roads_until_a_retry() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, _, machine) = here(roads.clone(), None);
        let (said, mut hears) = watch::channel(Held::of(Reach::Connecting));
        let mut hold = holding(&paired, said, mpsc::channel(1).1);
        let reaches = &paired.0.dialler.reaches;
        reaches.set(
            at(),
            Reach::Away {
                why: "no relay".to_owned(),
            },
        );
        let asked = Instant::now();
        let came = Came::Revoked {
            device: machine.device,
            asked,
            why: "removed".to_owned(),
        };
        let task = tokio::spawn(async move { hold.once(&mut None, Some(came)).await });
        let refused = heard(&mut hears, |held| {
            matches!(held.reach, Reach::Refused { .. })
        })
        .await;
        assert_eq!(reaches.of(&at()), Some(refused.reach.clone()));
        tokio::time::sleep(WAITS_LONG).await;
        let go = |retry| paired.go(None, host(), Seed([1; 32]), retry);
        assert_eq!(go(false).await.unwrap().reach, Some(refused.reach));
        assert!(roads.asked.lock().unwrap().is_empty());
        let live = Reach::Live { road: Road::Door };
        assert_eq!(go(true).await.unwrap().reach, Some(live.clone()));
        assert!(task.await.unwrap().is_none());
        assert!(
            reaches
                .revoked_by_ssh(at(), asked, "late".to_owned())
                .is_none()
        );
        assert_eq!(reaches.of(&at()), Some(live));
    }

    #[tokio::test(start_paused = true)]
    async fn a_hold_refused_there_dials_no_more_until_the_person_asks_again() {
        let roads = Arc::new(Roads::default());
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        roads.hellos.lock().unwrap().push_back(Err(Some(removed)));
        let (_dir, paired, _, _) = here(roads.clone(), None);
        let mut hears = hears(&paired);
        heard(&mut hears, |held| {
            matches!(held.reach, Reach::Refused { .. })
        })
        .await;
        tokio::time::sleep(WAITS_LONG).await;
        assert_eq!(
            roads.asked.lock().unwrap().len(),
            1,
            "no dial while refused"
        );
        // The Person asks again, and the door lets this device in now.
        let retried = paired.go(None, host(), Seed([1; 32]), true).await.unwrap();
        assert_eq!(retried.reach, Some(Reach::Live { road: Road::Door }));
        let held = heard(&mut hears, |held| held.address.is_some()).await;
        assert_eq!(held.reach, Reach::Live { road: Road::Door });
    }

    /// A relay's refusal says no removal, so a new pairing can be handed
    /// by the same roads while the row is only away (#5166): the go that
    /// hears the removal of the old ID goes in by the new, whether the
    /// Person asked for it or its wait ended.
    #[tokio::test(start_paused = true)]
    async fn from_away_it_goes_by_the_new_pairing_once_the_old_is_said_removed() {
        use crate::joining::tests::{machine, pair};

        enum Log {
            Proves,
            Before,
            Lost,
        }
        for (asked, log) in [
            (true, Log::Proves),
            (false, Log::Proves),
            (false, Log::Before),
            (false, Log::Lost),
        ] {
            let ((_state, here), (_far, there)) = (machine(), machine());
            let owner = crate::invited::Owner::machine();
            let host = there.host_key_text();
            let key = URL_SAFE_NO_PAD.encode(at().0.as_bytes());
            pair(&here, &there);
            there.served_at(vec![DOOR.to_owned()]);
            there.say_doors().unwrap();
            let window = || crate::tests::add(&key, "window");
            let added = there.add_as(window(), None, there.0.owner);
            let old = added.unwrap().id;
            here.take(owner, there.entries()).unwrap();
            let before = json!(there.entries());
            there.remove(owner, old, None).unwrap();
            let again = there.add_as(crate::tests::back(window()), None, there.0.owner);
            let new = again.unwrap().id;
            let says = match log {
                Log::Proves => Some(json!(there.entries())),
                Log::Before => Some(before),
                Log::Lost => None,
            };
            let removed = Refusal::new(Code::Revoked, "Removed here.");
            let door = Arc::new(Roads {
                up: Mutex::new([false].into()),
                hellos: Mutex::new([Err(Some(removed))].into()),
                log: Mutex::new(says),
                ..Roads::default()
            });
            here.goes_by(door.clone());
            let go = |retry| here.go(None, host.clone(), Seed([1; 32]), retry);
            let away = go(true).await.unwrap().reach;
            assert!(matches!(away, Some(Reach::Away { .. })), "{away:?}");
            let mut handed = here.going_as(None, &host, &Seed([1; 32])).unwrap();
            assert_eq!((handed.device, handed.door.as_deref()), (old, Some(DOOR)));
            handed.device = new;
            here.hand(owner, old, vec![handed]).unwrap();
            tokio::time::sleep(WAITS_LONG).await;
            let live = go(asked).await.unwrap().reach;
            assert_eq!(*door.comers.lock().unwrap(), [old, new]);
            if !matches!(log, Log::Proves) {
                // The member's log does not say the new one is this key's;
                // or it did not come, and a wait asks for it again.
                let refused = matches!(live, Some(Reach::Refused { .. }));
                assert_eq!(refused, matches!(log, Log::Before), "{live:?}");
                // The removal in between does not start the waits anew.
                let there = (at().0, crate::dialled::host_of(&host).unwrap());
                let waits = here.0.dialler.reaches.waits_until(&there);
                let second = waits.is_some_and(|at| at > Instant::now() + WAITS_FIRST);
                assert_eq!(second, matches!(log, Log::Lost), "{waits:?}");
                assert_eq!(here.paired_as(&key, None), Some(old));
                continue;
            }
            assert_eq!(live, Some(Reach::Live { road: Road::Door }));
            assert_eq!(here.paired_as(&key, None), Some(new));
        }
    }

    /// The window's own retry meets the go on its way and is not heard:
    /// that go takes the pairing handed meanwhile, also where ssh had
    /// said the old one (#5166).
    #[tokio::test(start_paused = true)]
    async fn a_pairing_handed_while_a_go_hears_the_old_removed_is_gone_by_at_once() {
        for (ssh, drops, stranger) in [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (true, true, false),
            (true, false, true),
            (false, false, true),
        ] {
            let (_dir, paired, window, old, seed) = if ssh {
                let (dir, paired, seed, window) = crate::bringing::tests::at_arc();
                let old = Machine {
                    door: Some(DOOR.to_owned()),
                    ..paired.brought("arc", &seed).unwrap().machine()
                };
                (dir, paired, window, old, seed)
            } else {
                let (dir, paired, window, old) = here(Arc::new(Roads::default()), None);
                (dir, paired, window, old, Seed([1; 32]))
            };
            let new = Machine {
                device: DeviceId::new(),
                ..old.clone()
            };
            // A stranger's ID there is one it does not know, not one removed;
            // and the road drops as the new one says hello.
            let no = match stranger {
                true => Refusal::forbidden("Not paired here."),
                false => Refusal::new(Code::Revoked, "Removed here."),
            };
            let then = if drops { Err(None) } else { Ok(()) };
            let door = Roads {
                hellos: Mutex::new([Err(Some(no)), then].into()),
                hands: Mutex::new(Some((paired.clone(), window, new.clone()))),
                ..Roads::default()
            };
            let there = (seed.secret().public(), at().1);
            let mut goes = old.clone();
            let mut list = paired.machines_of(crate::Asks::Device(window));
            list.recv().await.unwrap();
            let went = paired
                .goes_there(&door, &there, &mut goes, &seed, true, false)
                .await
                .unwrap();
            assert_eq!(*door.comers.lock().unwrap(), [old.device, new.device]);
            if drops {
                // Its waits dial the new one again: no removal is said of it.
                assert!(matches!(went.0, Reach::Away { .. }), "{:?}", went.0);
                continue;
            }
            assert_eq!(went.0, Reach::Live { road: Road::Door });
            assert_eq!(goes.device, new.device, "the hold goes on as the new");
            // The next go starts as the new one, and so does ssh's.
            let next = paired.going_as(None, &host(), &seed).unwrap();
            assert_eq!(next.device, new.device);
            let row = paired.brought("arc", &seed).map(|one| one.device);
            assert_eq!(row, ssh.then_some(new.device));
            let mut said = Value::Null;
            while let Ok(Some(one)) = tokio::time::timeout(PINGS_EVERY, list.recv()).await {
                said = one;
            }
            assert_eq!(said[0]["device"], json!(new.device), "the window's list");
        }
    }

    /// Another ID it was handed, which the machine does not take either,
    /// leaves what the first go came to: a signed removal, with no dial
    /// until the Person asks, or an away, dialled again after its wait.
    #[tokio::test(start_paused = true)]
    async fn another_hand_that_does_not_get_in_changes_nothing() {
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        let stranger = Refusal::forbidden("Not paired here.");
        for (first, second, dials) in [
            (removed.clone(), stranger.clone(), 2),
            (stranger, removed, 3),
        ] {
            let (_dir, paired, seed, window) = crate::bringing::tests::at_arc();
            let row = paired.brought("arc", &seed).unwrap().machine();
            let other = Machine {
                device: DeviceId::new(),
                door: Some(DOOR.to_owned()),
                ..row.clone()
            };
            let owner = crate::invited::Owner::machine();
            paired.hand(owner, window, vec![other.clone()]).unwrap();
            let roads = Arc::new(Roads::default());
            let gone = first.code == Code::Revoked;
            *roads.hellos.lock().unwrap() = [Err(Some(first)), Err(Some(second))].into();
            paired.goes_by(roads.clone());
            let go = || paired.go(None, host(), seed.clone(), false);
            let went = go().await.unwrap().reach;
            assert_eq!(matches!(went, Some(Reach::Refused { .. })), gone);
            // One go is one away: its wait is the first.
            let there = (seed.secret().public(), at().1);
            let waits = paired.0.dialler.reaches.waits_until(&there);
            let first = Instant::now() + WAITS_FIRST;
            assert_eq!(waits.is_some_and(|until| until <= first), !gone);
            tokio::time::sleep(WAITS_LONG).await;
            go().await.unwrap();
            let comers = roads.comers.lock().unwrap().clone();
            assert_eq!(comers.len(), dials);
            assert_eq!(comers[..2], [other.device, row.device]);
        }
    }

    /// An ID handed there before the one refused was paired may be the one
    /// the machine takes; a road that drops as it goes does not hide the
    /// signed removal.
    #[tokio::test(start_paused = true)]
    async fn an_older_hand_whose_road_drops_leaves_the_removal() {
        let older = DeviceId::new();
        let (_dir, paired, seed, window) = crate::bringing::tests::at_arc();
        let row = paired.brought("arc", &seed).unwrap().machine();
        assert!(older < row.device);
        let handed = Machine {
            device: older,
            door: Some(DOOR.to_owned()),
            ..row.clone()
        };
        let owner = crate::invited::Owner::machine();
        paired.hand(owner, window, vec![handed]).unwrap();
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        let roads = Arc::new(Roads::default());
        *roads.hellos.lock().unwrap() = [Err(Some(removed)), Err(None)].into();
        paired.goes_by(roads.clone());
        let went = paired.go(None, host(), seed, false).await.unwrap().reach;
        assert!(matches!(went, Some(Reach::Refused { .. })), "{went:?}");
        assert_eq!(*roads.comers.lock().unwrap(), [row.device, older]);
    }

    /// A go to a machine a hold is live at answers the hold's state, and
    /// dials nothing that would start it anew or overwrite it (#3274).
    #[tokio::test(start_paused = true)]
    async fn a_go_where_a_hold_is_live_answers_the_hold_and_dials_nothing() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, _, _) = here(roads.clone(), None);
        let mut hears = hears(&paired);
        heard(&mut hears, |held| held.address.is_some()).await;
        for retry in [false, true] {
            let went = paired.go(None, host(), Seed([1; 32]), retry).await;
            assert_eq!(went.unwrap().reach, Some(Reach::Live { road: Road::Door }));
        }
        assert_eq!(*roads.asked.lock().unwrap(), [DOOR], "the hold's go alone");
        let reach = paired.0.dialler.reaches.of(&at());
        assert_eq!(reach, Some(Reach::Live { road: Road::Door }));
    }

    #[tokio::test(start_paused = true)]
    async fn a_door_s_session_that_ends_makes_a_go_anew_said_with_its_why() {
        let roads = Arc::new(Roads::default());
        roads.sessions.lock().unwrap().push_back(vec![Pong::Closed]);
        let (_dir, paired, _, _) = here(roads.clone(), None);
        let mut hears = hears(&paired);
        let live = heard(&mut hears, |held| held.address.is_some()).await;
        assert_eq!(live.why, None);
        let started = Instant::now();
        // Its session closes: it is away there, waits as an away does,
        // goes again, and the road it holds after says why, as a
        // listener may read only that.
        let away = heard(&mut hears, |held| matches!(held.reach, Reach::Away { .. })).await;
        let why = "its door on the tailnet stopped answering: it closed the session";
        assert_eq!(
            away.reach,
            Reach::Away {
                why: why.to_owned()
            }
        );
        let again = heard(&mut hears, |held| held.address.is_some()).await;
        assert_eq!(again.reach, Reach::Live { road: Road::Door });
        assert_eq!(again.why.as_deref(), Some(why));
        assert_eq!(roads.asked.lock().unwrap().len(), 2);
        let waited = started.elapsed();
        assert!(waited >= PINGS_EVERY + WAITS_FIRST, "{waited:?}");
    }

    /// The door said this session was revoked. Its relay may have
    /// already forgotten the device and cannot say why.
    #[tokio::test(start_paused = true)]
    async fn a_signed_removal_while_live_is_refused_without_asking_the_relay() {
        let roads = Arc::new(Roads::default());
        roads
            .sessions
            .lock()
            .unwrap()
            .push_back(vec![Pong::Revoked]);
        let (_dir, paired, _, _) = here(roads.clone(), Some("http://127.0.0.1:9"));
        let mut hears = hears(&paired);
        let live = heard(&mut hears, |held| held.address.is_some()).await;
        assert_eq!(live.reach, Reach::Live { road: Road::Door });
        let refused = heard(&mut hears, |held| held.address.is_none()).await;
        assert_eq!(
            refused.reach,
            Reach::Refused {
                code: Code::Revoked,
                why: "Removed here.".to_owned()
            }
        );
        tokio::time::sleep(WAITS_LONG).await;
        assert_eq!(*roads.asked.lock().unwrap(), [DOOR]);
        assert_eq!(paired.0.dialler.reaches.of(&at()), Some(refused.reach));
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_that_hears_the_signed_goodbye_ends_the_hold_before_the_next_ping() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, device, _) = here(roads, None);
        let mut hears = hears(&paired);
        heard(&mut hears, |held| held.address.is_some()).await;
        let started = Instant::now();
        let (answer, answered) = oneshot::channel();
        let asked = AskedThere {
            method: "revoked",
            params: json!({}),
            answer,
        };
        paired
            .asks(Some(device), at().1)
            .unwrap()
            .0
            .send(asked)
            .await
            .ok()
            .unwrap();
        assert!(answered.await.unwrap().is_err());
        let refused = heard(&mut hears, |held| held.address.is_none()).await;
        assert!(matches!(
            refused.reach,
            Reach::Refused {
                code: Code::Revoked,
                ..
            }
        ));
        assert!(started.elapsed() < PINGS_EVERY);
    }

    #[tokio::test(start_paused = true)]
    async fn a_door_that_ends_where_a_relay_is_there_goes_to_it_at_once_with_no_away_said() {
        let roads = Arc::new(Roads::default());
        roads.sessions.lock().unwrap().push_back(vec![Pong::Closed]);
        let (_dir, paired, _, _) = here(roads.clone(), Some("http://127.0.0.1:9"));
        let mut hears = hears(&paired);
        let live = heard(&mut hears, |held| held.address.is_some()).await;
        assert_eq!(live.reach, Reach::Live { road: Road::Door });
        // Its door's session closes: the relay is gone to at once, the
        // door's end its why; the first away said is the relay's own, as
        // nothing answers there (#2774).
        let away = heard(&mut hears, |held| matches!(held.reach, Reach::Away { .. })).await;
        let Reach::Away { why } = &away.reach else {
            unreachable!()
        };
        assert!(!why.starts_with("its door on the tailnet"), "{why}");
        // The door, which held less than a minute, was not asked again.
        assert_eq!(roads.asked.lock().unwrap().len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_road_that_comes_and_goes_is_dialled_ever_more_slowly() {
        let roads = Arc::new(Roads::default());
        for _ in 0..4 {
            roads.sessions.lock().unwrap().push_back(vec![Pong::Closed]);
        }
        let (_dir, paired, _, _) = here(roads.clone(), None);
        let _hears = hears(&paired);
        // Each session closes at its first ping, 5 s on: the waits after
        // double, 1 s, 2 s, 4 s, 8 s, as it never held a minute. Goes at
        // 0 s, 6 s, 13 s, 22 s and 35 s, never one each ping.
        tokio::time::sleep(Duration::from_secs(34)).await;
        assert_eq!(roads.asked.lock().unwrap().len(), 4);
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(roads.asked.lock().unwrap().len(), 5);
        // It holds now: a minute on, no go more.
        tokio::time::sleep(HELD_LONG).await;
        assert_eq!(roads.asked.lock().unwrap().len(), 5);
    }

    #[tokio::test(start_paused = true)]
    async fn a_hold_comes_to_a_machine_as_the_device_that_machine_paired() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, device, machine) = here(roads.clone(), None);
        let mut hears = hears(&paired);
        let live = heard(&mut hears, |held| held.address.is_some()).await;
        // Handed, not of this machine's network: its id there is not the
        // one this engine knows the window by.
        assert_ne!(machine.device, device);
        assert_eq!(*roads.comers.lock().unwrap(), [machine.device]);
        // The page is told it, to come there as the same device (#3352).
        assert_eq!(live.device, Some(machine.device));
    }

    #[tokio::test(start_paused = true)]
    async fn a_join_that_gives_the_device_another_id_moves_neither_its_hold_nor_its_list() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, device, machine) = here(roads.clone(), None);
        let mut says = paired.machines_of(crate::Asks::Device(device));
        assert_eq!(says.recv().await.unwrap()[0]["name"], "arc");
        let mut hears = hears(&paired);
        heard(&mut hears, |held| held.address.is_some()).await;
        // The network it joins knows the window's key by an id of its own.
        let (_there, there) = crate::joining::tests::machine();
        let key = URL_SAFE_NO_PAD.encode(at().0.as_bytes());
        let added = there.add_as(crate::tests::add(&key, "window"), None, there.0.owner);
        let now = added.unwrap().id;
        assert_ne!(now, device);
        hears.mark_unchanged();
        crate::joining::tests::pair(&there, &paired);
        assert!(
            paired.paired_now(device).is_none(),
            "known by the other id now"
        );
        tokio::time::sleep(PINGS_EVERY * 3).await;
        assert!(!hears.has_changed().unwrap(), "the road stayed as it was");
        assert_eq!(*roads.comers.lock().unwrap(), [machine.device], "one go");
        assert!(
            paired.asks(Some(now), at().1).is_some(),
            "asked by its id now"
        );
        assert!(
            paired.asks(Some(device), at().1).is_none(),
            "not by the old"
        );
        // The list named it each time it was said, and says what changes yet.
        let mut said = Vec::new();
        while let Ok(Some(one)) = tokio::time::timeout(PINGS_EVERY, says.recv()).await {
            said.push(one);
        }
        assert!(said.iter().all(|one| one[0]["name"] == "arc"), "{said:?}");
        paired
            .unhand(crate::invited::Owner::machine(), now, &host())
            .unwrap();
        let left = tokio::time::timeout(WAITS_LONG, says.recv()).await;
        assert_eq!(left.expect("said in time").unwrap(), json!([]));
        heard(&mut hears, |held| matches!(held.reach, Reach::Away { .. })).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_list_says_a_device_s_machines_once_the_log_says_it_and_never_a_member_s() {
        let owner = crate::invited::Owner::machine;
        let (_there, there) = crate::joining::tests::machine();
        let (_dir, paired, _, machine) = here(Arc::default(), None);
        crate::joining::tests::pair(&there, &paired);
        let key = URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[3; 32]).public().as_bytes());
        let tab = there.add_as(crate::tests::add(&key, "tab"), None, there.0.owner);
        let tab = tab.unwrap();
        // Asked before this machine took the log that says it.
        let mut says = paired.machines_of(crate::Asks::Device(tab.id));
        assert_eq!(says.recv().await.unwrap(), json!([]));
        paired.take(owner(), there.entries()).unwrap();
        paired.hand(owner(), tab.id, vec![machine]).unwrap();
        let said = tokio::time::timeout(WAITS_LONG, says.recv()).await;
        assert_eq!(said.expect("said in time").unwrap()[0]["name"], "arc");
        // A member's device of the same key is another: told none of them.
        let hers = PairedDevice {
            id: DeviceId::new(),
            ..tab
        };
        let id = hers.id;
        paired.0.members_devices.lock().unwrap().push(hers);
        let mut says = paired.machines_of(crate::Asks::Device(id));
        assert_eq!(says.recv().await.unwrap(), json!([]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_hold_keeps_the_roads_a_machine_handed_says_where_it_was_handed_none() {
        const RELAY: &str = "https://relay.example.net";
        let roads = Arc::new(Roads::default());
        *roads.shown.lock().unwrap() = Some(json!({
            "machines": [{ "here": true, "doors": ["https://arc.other.ts.net"], "added_at": 1 }],
            "devices": [{ "name": "a tablet", "kind": "tablet", "added_at": 1 }],
            "relay": RELAY,
            "later": true,
        }));
        // Handed at its door alone, as a window that never learned its relay.
        let (dir, paired, device, machine) = here(roads.clone(), None);
        let mut hears = hears(&paired);
        let roads_of = |paired: &Paired| {
            let mut reached = paired.reached(Some(device)).into_iter();
            let arc = reached.find(|one| one.host_key == host()).unwrap();
            (arc.door, arc.relay)
        };
        // Its relay is learned, read past a kind and a field of a later
        // Banda; its door stays the one it was handed.
        let said = (Some(DOOR.to_owned()), Some(RELAY.to_owned()));
        let learned = tokio::time::timeout(WAITS_LONG, async {
            while roads_of(&paired) != said {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
        learned.await.expect("learned in time");
        heard(&mut hears, |held| {
            held.reach == Reach::Live { road: Road::Door }
        })
        .await;
        assert_eq!(paired.other_doors(), ["arc.example.ts.net"]);
        // A window hands it again as it knew it: what it says stands.
        let owner = crate::invited::Owner::machine();
        paired.hand(owner, device, vec![machine.clone()]).unwrap();
        assert_eq!(roads_of(&paired), said);
        // Kept on disk with it, for the engine's next start.
        let again = Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        assert_eq!(roads_of(&again), said);
    }

    #[tokio::test(start_paused = true)]
    async fn a_row_held_at_its_door_refreshes_both_roads_without_another_ssh() {
        let (_dir, paired, seed, device) = crate::bringing::tests::at_arc();
        let old = Said {
            door: Some(DOOR.to_owned()),
            relay: Some("https://relay.example.net".to_owned()),
        };
        paired.says_roads(&host(), old.clone()).unwrap();
        // A session that gives no answer leaves both roads as they were.
        let mut silent = Session::of([]);
        paired.learn_roads(silent.as_mut(), &host()).await;
        assert_eq!(paired.0.says.lock().unwrap()[&host()], old);

        let roads = Arc::new(Roads::default());
        let moved = "https://new.example.ts.net";
        *roads.shown.lock().unwrap() = Some(json!({
            "machines": [{ "here": true, "doors": [moved] }],
        }));
        paired.goes_by(roads.clone());
        let at = (SecretKey::from_bytes(&seed.0).public(), at().1);
        // This hold asks for no ssh. It still refreshes the row's roads.
        let mut hears = paired.held_at(at, &host(), &seed, roads.clone(), None);
        heard(&mut hears, |held| held.address == socket(moved)).await;
        let reached = paired.reached(Some(device));
        assert_eq!(reached[0].door.as_deref(), Some(moved));
        assert_eq!(reached[0].relay, None);
        assert_eq!(*roads.asked.lock().unwrap(), [DOOR, moved]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_row_edited_away_tells_whoever_hears_its_machines_as_main_lets_go() {
        let (dir, paired, seed, device) = crate::bringing::tests::at_arc();
        paired.goes_by(Arc::new(Roads::default()));
        let said = Said {
            door: Some(DOOR.to_owned()),
            relay: None,
        };
        paired.says_roads(&host(), said).unwrap();
        let mut row = paired
            .bring(crate::Bring {
                name: "arc".to_owned(),
                seed,
                start: false,
                was: None,
            })
            .unwrap();
        tokio::time::timeout(WAITS_LONG, async {
            while row.recv().await.unwrap()["reach"]["state"] != "live" {}
        })
        .await
        .unwrap();
        let mut machines = paired.machines_of(crate::Asks::Device(device));
        assert_eq!(machines.recv().await.unwrap()[0]["name"], "arc");
        std::fs::write(dir.path().join("hosts.toml"), "").unwrap();
        drop(row);
        let next = tokio::time::timeout(Duration::from_secs(1), machines.recv()).await;
        assert_eq!(next.unwrap().unwrap(), json!([]));
    }

    /// What is asked of a hold is asked on the session it keeps there,
    /// once it is live, and answered back (`network.unite`).
    #[tokio::test(start_paused = true)]
    async fn a_hold_asks_on_its_session_what_is_asked_of_it() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, device, _) = here(roads.clone(), None);
        let asks = |paired: &Paired| paired.asks(Some(device), at().1);
        assert!(asks(&paired).is_none(), "no hold, nowhere to ask");
        let _hears = hears(&paired);
        let (answer, answered) = oneshot::channel();
        let asked = AskedThere {
            method: "network.list",
            params: json!({}),
            answer,
        };
        asks(&paired).unwrap().0.send(asked).await.ok().unwrap();
        let answered = tokio::time::timeout(WAITS_LONG, answered).await;
        assert_eq!(
            answered.expect("answered in time").unwrap().ok(),
            Some(json!({ "asked": "network.list" }))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_door_that_held_long_and_ends_where_a_relay_is_there_goes_to_it_first() {
        let roads = Arc::new(Roads::default());
        let pongs = (0..13).map(|_| Pong::Answers).chain([Pong::Closed]);
        roads.sessions.lock().unwrap().push_back(pongs.collect());
        let (_dir, paired, _, _) = here(roads.clone(), Some("http://127.0.0.1:9"));
        let mut hears = hears(&paired);
        let live = heard(&mut hears, |held| held.address.is_some()).await;
        assert_eq!(live.reach, Reach::Live { road: Road::Door });
        // It held more than a minute, then its session closes: the relay
        // is gone to before its door is asked again.
        let away = heard(&mut hears, |held| matches!(held.reach, Reach::Away { .. })).await;
        let Reach::Away { why } = &away.reach else {
            unreachable!()
        };
        assert!(!why.starts_with("its door on the tailnet"), "{why}");
        assert_eq!(roads.asked.lock().unwrap().len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_machine_away_is_dialled_again_within_ten_seconds_however_often_it_was_away() {
        let roads = Arc::new(Roads::default());
        for _ in 0..6 {
            roads.sessions.lock().unwrap().push_back(vec![Pong::Closed]);
        }
        let (_dir, paired, _, _) = here(roads.clone(), None);
        let _hears = hears(&paired);
        // Goes at 0 s, 6 s, 13 s, 22 s and 35 s, as the waits double; the
        // sixth, whose wait is 16 s, 10 s after the fifth ended: at 50 s.
        tokio::time::sleep(Duration::from_secs(49)).await;
        assert_eq!(roads.asked.lock().unwrap().len(), 5);
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(roads.asked.lock().unwrap().len(), 6);
    }

    /// Longer than any wait a hold keeps of its own.
    const WAITS_LONG: Duration = Duration::from_secs(600);

    /// #2767: an ssh that waits for the Person holds no other road back:
    /// the door is asked again by its own waits, and taken as it answers.
    #[tokio::test(start_paused = true)]
    async fn an_ssh_that_waits_for_the_person_holds_no_door_back() {
        let roads = Arc::new(Roads::default());
        roads.up.lock().unwrap().extend([false, false]);
        let (_dir, paired, _, _) = here(roads.clone(), None);
        let (said, mut hears) = watch::channel(Held::of(Reach::Connecting));
        let wants = watch::channel(Wanted::of("arc", false, None)).1;
        let doors = paired.doors().unwrap();
        let mut by_row = ByRow::new(paired.clone(), doors, host(), Seed([1; 32]), wants);
        by_row.pends();
        let held = Holding::new(at(), by_row, said, mpsc::channel(1).1);
        let held = tokio::spawn(held.run());
        let live = heard(&mut hears, |held| held.address.is_some()).await;
        assert_eq!(live.reach, Reach::Live { road: Road::Door });
        assert_eq!(roads.asked.lock().unwrap().len(), 3);
        held.abort();
    }

    /// A door that refuses the device while ssh reaches nothing: refused,
    /// and no away of ssh's in its place.
    #[tokio::test(start_paused = true)]
    async fn a_door_s_refusal_stands_where_ssh_does_not_reach_the_machine() {
        let roads = Arc::new(Roads::default());
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        roads.hellos.lock().unwrap().push_back(Err(Some(removed)));
        let (_dir, paired, _, _) = here(roads, None);
        let (doors, wanted) = (paired.doors().unwrap(), Wanted::of("arc", false, None));
        let mut hears = paired.held_at(at(), &host(), &Seed([1; 32]), doors, Some(wanted));
        let held = heard(&mut hears, |held| held.reach != Reach::Connecting).await;
        let Reach::Refused { code, .. } = held.reach else {
            panic!("{held:?}");
        };
        assert_eq!(code, Code::Revoked);
    }
}
