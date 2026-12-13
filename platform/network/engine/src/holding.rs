//! A machine held (`network.hold`, #3045 PR 4a): while the window hears
//! it, the engine holds its device at that machine and says each change.
//!
//! One hold is kept for each device at each machine, whoever hears it:
//! two windows of one machine are one device, and share one hold and its
//! checks. It ends as the last one stops hearing it.
//!
//! It goes by the one go (`going::go`, under 3b's waits), and keeps the
//! session the go's hello made there. That session is the road's sign: a
//! session that closes ends the road at once; one that answers no `ping`
//! twice, every [`PINGS_EVERY`], ends it too, as a road may die and say
//! nothing. At rest that is two small frames each way a ping, on the
//! session there is: no connection, handshake or stream more.
//!
//! The roads move by the hold alone, each move said with its why. Through
//! the relay, the door on the tailnet is asked again, and taken once it
//! says welcome to a whole hello. A door's session that ends makes a go
//! anew, door first, then the relay. A door asked in vain, or one that
//! held less than [`DOOR_HELD`], is asked again only after a wait that
//! doubles from [`DOOR_FIRST`] to [`DOOR_MOST`]: a road that comes and
//! goes moves no more than that.

use crate::Paired;
use crate::dialled::{DialledTeam, Seed, TeamAt};
use crate::going::{self, AsDevice, At, Coming, DOOR_WITHIN, Reach, Road, Welcomed, Where};
use banda_kernel::{Call, DeviceId, Refusal, Stream, watching_as};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;
use ts_rs::TS;

/// How often a held session is asked whether its door still answers.
pub const PINGS_EVERY: Duration = Duration::from_secs(5);
/// The first wait before the door on the tailnet is asked again, through
/// the relay.
pub const DOOR_FIRST: Duration = Duration::from_secs(10);
/// The longest such wait.
pub const DOOR_MOST: Duration = Duration::from_secs(300);
/// How long a door's session holds before its wait starts anew.
pub const DOOR_HELD: Duration = Duration::from_secs(60);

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
    /// connection, `ws://127.0.0.1:<port>/ws`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub address: Option<String>,
    /// Why it moved or went anew, where the hold did so: said until it
    /// is live again, and with that, so a listener that reads only the
    /// last of a quick change still reads it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<String>,
}

impl Held {
    fn of(reach: Reach) -> Held {
        Held {
            reach,
            address: None,
            why: None,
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
        let own = hold.seed.secret().public();
        let device = (paired.paired_as(&URL_SAFE_NO_PAD.encode(own.as_bytes()), None))
            .filter(|device| call.device().is_none_or(|caller| caller == *device))
            .ok_or_else(|| {
                Refusal::forbidden("That seed is not the key of a device paired here.")
            })?;
        if !(paired.reached(Some(device)).iter()).any(|one| one.host_key == hold.host_key) {
            return Err(Refusal::not_found("This device reaches no such machine."));
        }
        if paired.0.hello.get().is_none() {
            return Err(Refusal::app_unavailable(
                "This engine goes to no machine yet.",
            ));
        }
        let at = (own, crate::dialled::host_of(&hold.host_key)?);
        let hears = paired.held(at, |said| Holding {
            paired: paired.clone(),
            at,
            host_key: hold.host_key,
            seed: hold.seed,
            device,
            said,
            door_wait: DOOR_FIRST,
        });
        Ok(watching_as(hears, |held| serde_json::to_value(held).ok()))
    }
}

impl Paired {
    /// What the hold of `at` says, heard: the one there is, else one
    /// `holding` starts.
    fn held(
        &self,
        at: At,
        holding: impl FnOnce(watch::Sender<Held>) -> Holding,
    ) -> watch::Receiver<Held> {
        let mut holds = self.0.dialler.holds.lock().unwrap();
        if let Some(said) = holds.get(&at) {
            return said.subscribe();
        }
        let (said, hears) = watch::channel(Held::of(Reach::Connecting));
        holds.insert(at, said.clone());
        tokio::spawn(holding(said).run());
        hears
    }
}

/// One device held at one machine.
struct Holding {
    paired: Paired,
    at: At,
    host_key: String,
    seed: Seed,
    device: DeviceId,
    said: watch::Sender<Held>,
    /// How long the door on the tailnet waits before it is asked again.
    door_wait: Duration,
}

/// How a road held ended.
enum Ended {
    /// Nobody hears the hold any more.
    Unheard,
    /// The road stopped answering, for this.
    Dropped(String),
}

impl Holding {
    async fn run(mut self) {
        let mut why = None;
        loop {
            if self.said.is_closed() && self.let_go() {
                return;
            }
            let Some(machine) = self.machine() else {
                let why = "This device reaches that machine no more.".to_owned();
                self.say(Held::of(Reach::Away { why }));
                self.wait().await;
                continue;
            };
            self.say(Held {
                why: why.clone(),
                ..Held::of(Reach::Connecting)
            });
            let (reach, session) = match self.go(&machine).await {
                Ok(went) => went,
                Err(refusal) => (
                    Reach::Away {
                        why: refusal.message,
                    },
                    None,
                ),
            };
            let (Reach::Live { road }, Some(session)) = (&reach, session) else {
                self.say(Held::of(reach));
                self.wait().await;
                continue;
            };
            match self.live(*road, session, &machine, why.take()).await {
                Ended::Unheard => continue,
                Ended::Dropped(dropped) => why = Some(dropped),
            }
        }
    }

    /// The machine as this device's record has it now.
    fn machine(&self) -> Option<crate::Machine> {
        (self.paired.reached(Some(self.device)).into_iter())
            .find(|one| one.host_key == self.host_key)
    }

    /// Ends the hold where nobody hears it any more; else, as one came to
    /// hear it meanwhile, goes on.
    fn let_go(&self) -> bool {
        let mut holds = self.paired.0.dialler.holds.lock().unwrap();
        if self.said.receiver_count() > 0 {
            return false;
        }
        holds.remove(&self.at);
        true
    }

    /// Says `held` where it changed.
    fn say(&self, held: Held) {
        self.said
            .send_if_modified(|was| (*was != held).then(|| *was = held).is_some());
    }

    /// One go there, keeping the session its hello made.
    async fn go(
        &self,
        machine: &crate::Machine,
    ) -> Result<(Reach, Option<Box<dyn Welcomed>>), Refusal> {
        let doors = (self.paired.0.hello.get())
            .ok_or_else(|| Refusal::app_unavailable("This engine goes to no machine yet."))?;
        let dialler = &self.paired.0.dialler;
        let there = Where {
            host_key: &machine.host_key,
            door: machine.door.as_deref(),
            relay: machine.relay.as_deref(),
        };
        let by = AsDevice {
            doors: doors.as_ref(),
            dialler,
            host_key: &machine.host_key,
            device: self.device,
            seed: &self.seed,
            told: None,
        };
        going::go(by, &dialler.reaches, there, &self.seed, false).await
    }

    /// Waits for what may change a go's end: the wait of an away, the
    /// Person asking again, or nobody hearing it.
    async fn wait(&self) {
        let reaches = &self.paired.0.dialler.reaches;
        let mut changes = reaches.changes();
        let until = reaches.waits_until(&self.at);
        tokio::select! {
            () = self.said.closed() => {}
            _ = changes.changed() => {}
            () = tokio::time::sleep_until(until.unwrap_or_else(Instant::now)), if until.is_some() => {}
        }
    }

    /// Where the page opens its session on `road`; none where the relay's
    /// port is not there.
    async fn address(&self, road: Road, machine: &crate::Machine) -> Option<String> {
        match road {
            Road::Door => socket(machine.door.as_deref()?),
            Road::Relay => {
                let relay = machine.relay.as_deref()?;
                let dialler = &self.paired.0.dialler;
                let port = (dialler
                    .port_kept(self.seed.clone(), &self.host_key, relay)
                    .await)
                    .ok()?;
                Some(format!("ws://127.0.0.1:{port}/ws"))
            }
        }
    }

    /// Live there on `road`, by `session`, until that road ends; through
    /// the relay, moving to the door on the tailnet once it says welcome.
    /// `why` it went anew is said with it.
    async fn live(
        &mut self,
        mut road: Road,
        mut session: Box<dyn Welcomed>,
        machine: &crate::Machine,
        why: Option<String>,
    ) -> Ended {
        let Some(address) = self.address(road, machine).await else {
            return Ended::Dropped("its relay carries no port here".to_owned());
        };
        self.held_at(road, address, why, machine);
        let mut since = Instant::now();
        let mut next_door = since + self.door_wait;
        let mut pings = tokio::time::interval(PINGS_EVERY);
        pings.tick().await;
        let mut missed = 0;
        loop {
            let door = machine.door.as_deref().filter(|_| road == Road::Relay);
            tokio::select! {
                () = self.said.closed() => return Ended::Unheard,
                _ = pings.tick() => match tokio::time::timeout(PINGS_EVERY, session.ping()).await {
                    Ok(true) => missed = 0,
                    Ok(false) => return self.dropped(road, since, "it closed the session"),
                    Err(_) => {
                        missed += 1;
                        if missed >= 2 {
                            return self.dropped(road, since, "it answered no ping twice");
                        }
                    }
                },
                () = tokio::time::sleep_until(next_door), if door.is_some() => {
                    let door = door.unwrap_or_default();
                    match (self.door_again(door).await, socket(door)) {
                        (Some(welcomed), Some(address)) => {
                            (road, session, since, missed) = (Road::Door, welcomed, Instant::now(), 0);
                            self.paired.0.dialler.reaches.set(self.at, Reach::Live { road });
                            let why = "its door on the tailnet answers again".to_owned();
                            self.held_at(road, address, Some(why), machine);
                        }
                        _ => {
                            self.door_wait = (self.door_wait * 2).min(DOOR_MOST);
                            next_door = Instant::now() + self.door_wait;
                        }
                    }
                }
            }
        }
    }

    /// Says the device live there on `road`, at `address`; at the door on
    /// the tailnet, this engine carries the Person's Quiet there too.
    fn held_at(&self, road: Road, address: String, why: Option<String>, machine: &crate::Machine) {
        if let (Road::Door, Some(door)) = (road, &machine.door) {
            let team = DialledTeam {
                device: machine.device,
                name: machine.name.clone(),
            };
            let at = TeamAt {
                host_key: self.host_key.clone(),
                door: door.clone(),
                seed: self.seed.clone(),
                team,
            };
            if let Err(refusal) = self.paired.0.dialler.team_at(at) {
                tracing::debug!(%refusal, "a machine held at its door carries no Quiet there");
            }
        }
        self.say(Held {
            reach: Reach::Live { road },
            address: Some(address),
            why,
        });
    }

    /// `road` ended, held since `since`, for `why`: a door that held less
    /// than [`DOOR_HELD`] waits longer before it is asked again.
    fn dropped(&mut self, road: Road, since: Instant, why: &str) -> Ended {
        let why = match road {
            Road::Door => {
                self.door_wait = match since.elapsed() < DOOR_HELD {
                    true => (self.door_wait * 2).min(DOOR_MOST),
                    false => DOOR_FIRST,
                };
                format!("its door on the tailnet stopped answering: {why}")
            }
            Road::Relay => format!("it stopped answering through its relay: {why}"),
        };
        Ended::Dropped(why)
    }

    /// A session at the door on the tailnet at `door`, where it says
    /// welcome to this device's hello in time.
    async fn door_again(&self, door: &str) -> Option<Box<dyn Welcomed>> {
        let doors = self.paired.0.hello.get()?;
        let coming = Coming {
            device: self.device,
            sign: self.seed.signer(),
            page: true,
        };
        let welcomed = async {
            let pipe = going::door_pipe(doors.as_ref(), door).await.ok()?;
            doors.hello(pipe, &self.host_key, coming).await.ok()
        };
        tokio::time::timeout(DOOR_WITHIN, welcomed)
            .await
            .ok()
            .flatten()
    }
}

/// The page's session at the door of `door`: `wss://<host>/ws`, or
/// `ws://` for this machine's own loopback, as a test serves one.
fn socket(door: &str) -> Option<String> {
    let host = crate::door_host(door)?;
    let scheme = if door.starts_with("http://") {
        "ws"
    } else {
        "wss"
    };
    Some(format!("{scheme}://{host}/ws"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Machine;
    use crate::going::Hello;
    use async_trait::async_trait;
    use banda_kernel::Code;
    use banda_kernel::devices::Pipe;
    use iroh::SecretKey;
    use serde_json::Value;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    /// How a held session answers a ping.
    #[derive(Clone, Copy)]
    enum Pong {
        Answers,
        Silent,
        Closed,
    }

    /// A session that answers its pings as set, then answers each.
    struct Session(Arc<Mutex<VecDeque<Pong>>>);

    #[async_trait]
    impl Welcomed for Session {
        async fn ask(&mut self, _: &str, _: Value) -> Result<Value, Option<Refusal>> {
            unreachable!("a hold asks nothing")
        }

        async fn ping(&mut self) -> bool {
            let next = self.0.lock().unwrap().pop_front();
            match next.unwrap_or(Pong::Answers) {
                Pong::Answers => true,
                Pong::Closed => false,
                Pong::Silent => std::future::pending().await,
            }
        }
    }

    /// The doors on the tailnet as a test has them: whether each ask
    /// takes a connection, then always; each hello's answer, then a
    /// welcome; the doors asked.
    #[derive(Default)]
    struct Roads {
        up: Mutex<VecDeque<bool>>,
        hellos: Mutex<VecDeque<Result<(), Option<Refusal>>>>,
        /// How each session welcomed answers its pings, in turn.
        sessions: Mutex<VecDeque<Vec<Pong>>>,
        asked: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl Hello for Roads {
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
            assert!(coming.page, "a device comes as the page");
            self.hellos.lock().unwrap().pop_front().unwrap_or(Ok(()))?;
            let pongs = self
                .sessions
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_default();
            Ok(Box::new(Session(Arc::new(Mutex::new(pongs.into())))))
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

    fn holding(paired: &Paired, device: DeviceId, said: watch::Sender<Held>) -> Holding {
        Holding {
            paired: paired.clone(),
            at: at(),
            host_key: host(),
            seed: Seed([1; 32]),
            device,
            said,
            door_wait: DOOR_FIRST,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn through_the_relay_a_hold_moves_to_the_door_once_it_says_welcome_and_says_why() {
        let roads = Arc::new(Roads::default());
        roads.up.lock().unwrap().push_back(false);
        let (_dir, paired, device, machine) = here(roads.clone(), Some("http://127.0.0.1:9"));
        let (said, mut hears) = watch::channel(Held::of(Reach::Connecting));
        let mut held = holding(&paired, device, said);
        let started = Instant::now();
        let session = Box::new(Session(Arc::default()));
        let live =
            tokio::spawn(async move { held.live(Road::Relay, session, &machine, None).await });

        // Live through the relay, at this machine's port on its connection.
        tokio::time::timeout(WAITS_LONG, hears.changed())
            .await
            .expect("said in time")
            .unwrap();
        let now = hears.borrow_and_update().clone();
        assert_eq!(now.reach, Reach::Live { road: Road::Relay });
        assert!(
            now.address
                .as_deref()
                .unwrap()
                .starts_with("ws://127.0.0.1:"),
            "{now:?}"
        );
        assert_eq!(now.why, None);
        // The door is asked after 10 s and does not answer, then 20 s
        // after that it says welcome: the hold moves there, and says why.
        tokio::time::timeout(WAITS_LONG, hears.changed())
            .await
            .expect("said in time")
            .unwrap();
        let now = hears.borrow_and_update().clone();
        assert_eq!(now.reach, Reach::Live { road: Road::Door });
        assert_eq!(now.address.as_deref(), Some("wss://arc.example.ts.net/ws"));
        assert_eq!(
            now.why.as_deref(),
            Some("its door on the tailnet answers again")
        );
        assert_eq!(*roads.asked.lock().unwrap(), [DOOR, DOOR]);
        assert!(
            started.elapsed() >= DOOR_FIRST * 3,
            "{:?}",
            started.elapsed()
        );
        // It is this device's state there for whoever reads it.
        let reach = paired.0.dialler.reaches.of(&at());
        assert_eq!(reach, Some(Reach::Live { road: Road::Door }));
        // At the door, the engine carries the Person's Quiet there too.
        let doors = paired.0.dialler.team_doors().borrow().clone();
        assert_eq!(doors[0].door.as_deref(), Some(DOOR));
        drop(hears);
        assert!(matches!(live.await.unwrap(), Ended::Unheard));
    }

    #[tokio::test(start_paused = true)]
    async fn a_road_ends_as_its_session_closes_or_answers_no_ping_twice_never_on_one() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, device, machine) = here(roads, None);
        let (said, _hears) = watch::channel(Held::of(Reach::Connecting));
        let mut held = holding(&paired, device, said);

        // One ping unanswered, then answered, then two: it ends at the
        // second of those, some four pings on.
        let pongs = [Pong::Silent, Pong::Answers, Pong::Silent, Pong::Silent];
        let session = Box::new(Session(Arc::new(Mutex::new(pongs.into()))));
        let started = Instant::now();
        let Ended::Dropped(why) = held.live(Road::Door, session, &machine, None).await else {
            panic!("it is heard")
        };
        assert_eq!(
            why,
            "its door on the tailnet stopped answering: it answered no ping twice"
        );
        assert!(
            started.elapsed() >= PINGS_EVERY * 4,
            "{:?}",
            started.elapsed()
        );
        // A session that closes ends it at the next ping.
        let session = Box::new(Session(Arc::new(Mutex::new([Pong::Closed].into()))));
        let started = Instant::now();
        let Ended::Dropped(why) = held.live(Road::Door, session, &machine, None).await else {
            panic!("it is heard")
        };
        assert!(why.ends_with("it closed the session"), "{why}");
        assert!(started.elapsed() <= PINGS_EVERY, "{:?}", started.elapsed());
    }

    #[tokio::test(start_paused = true)]
    async fn a_door_that_held_less_than_a_minute_waits_twice_as_long_and_one_that_held_starts_anew()
    {
        let (_dir, paired, device, _) = here(Arc::default(), None);
        let (said, _hears) = watch::channel(Held::of(Reach::Connecting));
        let mut held = holding(&paired, device, said);
        let now = Instant::now();
        held.dropped(Road::Door, now, "gone");
        assert_eq!(held.door_wait, DOOR_FIRST * 2);
        held.dropped(Road::Door, now, "gone");
        assert_eq!(held.door_wait, DOOR_FIRST * 4);
        for _ in 0..10 {
            held.dropped(Road::Door, now, "gone");
        }
        assert_eq!(held.door_wait, DOOR_MOST, "at most five minutes");
        // The relay's end leaves the door's wait as it is.
        held.dropped(Road::Relay, now, "gone");
        assert_eq!(held.door_wait, DOOR_MOST);
        tokio::time::advance(DOOR_HELD).await;
        held.dropped(Road::Door, now, "gone");
        assert_eq!(held.door_wait, DOOR_FIRST);
    }

    #[tokio::test(start_paused = true)]
    async fn two_who_hear_one_machine_share_one_hold_which_ends_with_the_last() {
        let roads = Arc::new(Roads::default());
        let (_dir, paired, device, _) = here(roads.clone(), None);
        let start = |said| holding(&paired, device, said);
        let mut one = paired.held(at(), start);
        let two = paired.held(at(), |_| unreachable!("one hold for a device at a machine"));
        assert_eq!(paired.0.dialler.holds.lock().unwrap().len(), 1);
        heard(&mut one, |held| {
            held.reach == Reach::Live { road: Road::Door }
        })
        .await;
        assert_eq!(
            two.borrow().address.as_deref(),
            Some("wss://arc.example.ts.net/ws")
        );
        assert_eq!(roads.asked.lock().unwrap().len(), 1, "one go for both");
        drop(one);
        tokio::time::sleep(PINGS_EVERY * 2).await;
        assert_eq!(
            paired.0.dialler.holds.lock().unwrap().len(),
            1,
            "one still hears it"
        );
        drop(two);
        tokio::time::sleep(PINGS_EVERY).await;
        assert!(
            paired.0.dialler.holds.lock().unwrap().is_empty(),
            "nothing left held"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_hold_refused_there_dials_no_more_until_the_person_asks_again() {
        let roads = Arc::new(Roads::default());
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        roads.hellos.lock().unwrap().push_back(Err(Some(removed)));
        let (_dir, paired, device, _) = here(roads.clone(), None);
        let mut hears = paired.held(at(), |said| holding(&paired, device, said));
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

    #[tokio::test(start_paused = true)]
    async fn a_door_s_session_that_ends_makes_a_go_anew_said_with_its_why() {
        let roads = Arc::new(Roads::default());
        roads.sessions.lock().unwrap().push_back(vec![Pong::Closed]);
        let (_dir, paired, device, _) = here(roads.clone(), None);
        let mut hears = paired.held(at(), |said| holding(&paired, device, said));
        let live = heard(&mut hears, |held| held.address.is_some()).await;
        assert_eq!(live.why, None);
        // Its session closes: the hold goes again, and the road it holds
        // after says why, as a listener may read only that.
        let again = heard(&mut hears, |held| {
            held.why.is_some() && held.address.is_some()
        })
        .await;
        assert_eq!(again.reach, Reach::Live { road: Road::Door });
        let why = "its door on the tailnet stopped answering: it closed the session";
        assert_eq!(again.why.as_deref(), Some(why));
        assert_eq!(roads.asked.lock().unwrap().len(), 2);
    }

    /// What `hears` says once `said` holds, failing where no hold says it
    /// in [`WAITS_LONG`], rather than waiting on.
    async fn heard(hears: &mut watch::Receiver<Held>, said: impl FnMut(&Held) -> bool) -> Held {
        let heard = tokio::time::timeout(WAITS_LONG, hears.wait_for(said));
        heard.await.expect("said in time").unwrap().clone()
    }

    /// Longer than any wait a hold keeps of its own.
    const WAITS_LONG: Duration = Duration::from_secs(600);
}
