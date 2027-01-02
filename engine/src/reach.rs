//! Carries a Task's move for this engine (ADR 0125, decisions 1, 4 and
//! 5): the Agents App's job keeps the ask and waits for the Task's rest
//! (`banda_agents::moving`), and then asks this, which knows every App a
//! move takes a step of. It takes ADR 0116's steps in their order
//! ([`carry`]), by two roads. A Project's move goes by the second
//! ([`Roads`], the kernel's `Mover`: ADR 0184, decision 7), its pieces by
//! the same loop as a Task's ([`send_pieces`]):
//!
//! - **Here**: one of this engine's own methods, as the one who asked,
//!   by their rights then (#2937); an ask kept from before as the
//!   machine's owner. The job packs and lets the Task leave through the
//!   methods a window called.
//! - **There**: the other machine's door, where this engine comes as a
//!   guest, by its host key, as the device that machine's `network.expect`
//!   named. It comes by the network module's one go: the doors that
//!   machine said, on the tailnet, with TLS by the system's certificates,
//!   its key at the relay, then its own ssh to the machine of that name in
//!   this machine's `hosts.toml` (`banda_network::ssh`). At each, the door
//!   must prove the host key the asking device pinned, or nothing is said
//!   to it.
//!
//! A move comes there once: the session its carry came by is kept for its
//! last words, the Person's and the guest's leave ([`Kept`]), so ssh, where
//! that is its road, asks the Person's agent once.
//!
//! The device that asked is never a road: it may be gone.

use crate::Failure;
use crate::client::{Client, Pipe};
use banda_agents::moving::{Carried, Carrier, Stayed, There, Watch, unsure};
use banda_kernel::{
    Caller, Code, CommandId, DeviceId, Kernel, Named, Participant, PersonId, ProjectId, Refusal,
};
use banda_network::ssh::BySsh;
use banda_network::{Gone, Paired, Pinged, door_at};
use banda_system::host::pieces;
use futures::FutureExt;
use futures::future::BoxFuture;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::sync::watch;
use tokio_rustls::rustls;
use uuid::Uuid;

/// How long a carry tries to reach the other machine before it says it
/// cannot: a laptop that wakes, or a tailnet that comes back.
const REACHING: Duration = Duration::from_secs(10 * 60);

/// The same for a Project's move, to when its last try starts: no one
/// cancels it, and its Project is handed off here meanwhile. That machine
/// answered `network.expect` a moment ago, so this is for a road that fell
/// since, not for its sleep.
const REACHING_STEADY: Duration = Duration::from_secs(60);

/// The wait between two tries to reach it, and to ask it the same again.
const AGAIN: Duration = Duration::from_secs(15);

/// How often a command is asked there, each time the session broke off
/// before its answer came.
const TRIES: u32 = 5;

/// What a move's guest says last there: it comes no more.
const LEAVE: &str = "network.leave";

/// How long the session a carry came by waits for the move's next word,
/// so no ssh stays long once the move is over.
const KEPT: Duration = Duration::from_secs(60);

/// How long a session kept has to answer before its word goes anew.
const ANSWERS: Duration = Duration::from_secs(5);

/// How long a word waits for its carry to let go of the session; then it
/// goes anew.
const CARRIED: Duration = Duration::from_secs(10);

/// Why a road did not come to the other machine's door.
enum Unreached {
    /// Nothing answers there now, and the words say what was tried: it
    /// may later, as a machine that sleeps.
    Now(String),
    /// Nothing answers, and no road to it may come yet, as the words say:
    /// a carry has nothing to wait for.
    NoRoad(String),
    /// It answered, and refused: another host key, or a guest it expects
    /// no more.
    Refused(Refusal),
}

/// This engine's carrier, and its two roads.
pub struct Reach {
    pub kernel: Arc<Kernel>,
    pub owner: PersonId,
    pub roads: Roads,
    pub kept: Kept,
}

/// The road to another machine's door, as this machine's guest there: a
/// Task's carry goes by it, and a Project's move, as the kernel's
/// `Mover`. It needs no kernel, so the kernel takes it as it is built.
#[derive(Clone)]
pub struct Roads {
    /// This machine's host key, which signs its `hello` as a guest.
    pub paired: Paired,
    /// Where `hosts.toml` is.
    pub config: PathBuf,
    pub named: watch::Receiver<Named>,
}

/// The session each move came by, by its guest: its carry holds the slot
/// while it goes, so a word queued as the Task left waits for it.
#[derive(Default)]
pub struct Kept(Mutex<HashMap<Stay, Weak<Slot>>>);

/// A machine by its host key, and the guest this one is there.
type Stay = (String, DeviceId);

/// The session kept, for whoever has the lock.
type Slot = tokio::sync::Mutex<Option<Guest>>;

impl Kept {
    /// The slot of the guest at `to`, the one there is or a new one.
    fn slot(&self, to: &There) -> Arc<Slot> {
        let at = (to.host_key.clone(), to.device);
        let mut slots = self.0.lock().unwrap();
        if let Some(slot) = slots.get(&at).and_then(Weak::upgrade) {
            return slot;
        }
        slots.retain(|_, slot| slot.strong_count() > 0);
        let slot = Arc::<Slot>::default();
        slots.insert(at, Arc::downgrade(&slot));
        slot
    }
}

/// Keeps `door` in `slot`, open as `kept`, for [`KEPT`], unless it broke
/// off.
fn keep(slot: &Arc<Slot>, kept: &mut Option<Guest>, door: Guest) {
    if door.gone {
        return;
    }
    *kept = Some(door);
    let slot = slot.clone();
    tokio::spawn(async move {
        tokio::time::sleep(KEPT).await;
        drop(slot);
    });
}

/// A guest's session at another machine's door, in the Project it was
/// expected in.
struct Guest {
    client: Client,
    project: ProjectId,
    /// Its session broke off midway: what was asked last may have run
    /// there, and nothing more is asked by it.
    gone: bool,
}

impl Guest {
    /// One method there, in the Project the guest was expected in.
    async fn call(&mut self, method: &str, params: Value) -> Result<Value, Refusal> {
        self.call_as(CommandId::new(), method, params).await
    }

    /// [`Guest::call`] under `command`: called again under it, it is done
    /// once there.
    async fn call_as(
        &mut self,
        command: CommandId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        // The network's methods are that machine's, and name no Project.
        let project = (!method.starts_with("network.")).then_some(self.project);
        let answer = self.client.ask(method, project, command, params);
        answer.await.map_err(|failure| match failure {
            Failure::Refused(refusal) => refusal,
            other => {
                self.gone = true;
                Refusal::app_unavailable(format!(
                    "The other machine went away as it was carried: {}",
                    other.words()
                ))
            }
        })
    }
}

/// A TLS connection to `name`, by the system's certificates.
async fn tls(name: &str, port: u16) -> std::io::Result<Box<dyn Pipe>> {
    // Read once: the machines of a network meet over and over.
    static CONFIG: std::sync::OnceLock<Arc<rustls::ClientConfig>> = std::sync::OnceLock::new();
    let config = match CONFIG.get() {
        Some(config) => config.clone(),
        None => {
            let mut roots = rustls::RootCertStore::empty();
            for certificate in rustls_native_certs::load_native_certs().certs {
                // One the system keeps that does not read is no reason to trust none.
                let _ = roots.add(certificate);
            }
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let config = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(std::io::Error::other)?
                .with_root_certificates(roots)
                .with_no_client_auth();
            CONFIG.get_or_init(|| Arc::new(config)).clone()
        }
    };
    let server =
        rustls::pki_types::ServerName::try_from(name.to_owned()).map_err(std::io::Error::other)?;
    let socket = tokio::net::TcpStream::connect((name, port)).await?;
    let connector = tokio_rustls::TlsConnector::from(config);
    Ok(Box::new(connector.connect(server, socket).await?))
}

/// A connection to `door`, a door on the tailnet, by TLS; none where it
/// is no door's address or takes none.
pub(crate) async fn tailnet(door: &str) -> Option<Box<dyn Pipe>> {
    let (name, port) = door_at(door)?;
    tls(name, port).await.ok()
}

impl From<Unreached> for Refusal {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::Refused(refusal) => refusal,
            // Not that machine's word, and it may pass: it wakes, or a road
            // to it is set up.
            Unreached::Now(why) | Unreached::NoRoad(why) => Refusal::app_unavailable(why),
        }
    }
}

impl Reach {
    /// One method of this engine, in `project` seen in its Copy `copy`,
    /// where a Task works in one, as `caller`.
    async fn here(
        &self,
        caller: Caller,
        (project, copy): (ProjectId, Option<&str>),
        command: CommandId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let (project, command) = (Some(project), Some(command));
        let answer = (self.kernel)
            .answer_in(caller, method, project, copy, command, None, params)
            .await?;
        Ok(answer.value)
    }

    /// Who takes each step of `moved` on this machine: the one who asked,
    /// by their rights now (#2937): an Agent behind its own Project's
    /// wall, for whom its Task is by then, a member as the member. An ask
    /// kept before goes as the machine's owner.
    fn by(&self, moved: &Carried) -> Caller {
        match moved.by.unwrap_or(Participant::Person(self.owner)) {
            Participant::Agent(agent) => {
                let agent = Caller::agent(agent, moved.from);
                match moved.works_on {
                    Some(task) => agent.in_thread(task.into()),
                    None => agent,
                }
            }
            asker => Caller::from(asker),
        }
    }

    /// Says one last word of a move at the door of `to`, under `command`:
    /// on the session kept, where it still answers.
    async fn say(
        &self,
        to: &There,
        command: CommandId,
        method: &str,
        words: Value,
    ) -> Result<(), Refusal> {
        let slot = self.kept.slot(to);
        let mut kept = tokio::time::timeout(CARRIED, slot.lock()).await.ok();
        let mut held = kept.as_mut().and_then(|kept| kept.take());
        if let Some(guest) = &mut held
            && guest.client.ping(ANSWERS).await != Pinged::Answered
        {
            held = None;
        }
        let mut door = match held {
            Some(door) => door,
            None => self.roads.there(to).await?,
        };
        let said = door.call_as(command, method, words).await;
        if let Some(kept) = &mut kept
            && method != LEAVE
        {
            keep(&slot, kept, door);
        }
        said.map(drop)
    }
}

impl Roads {
    /// Comes to the door of `to` as its guest, by this machine's host
    /// key and the network module's one go: the doors it said, then its
    /// key at the relay, then this machine's own ssh.
    async fn there(&self, to: &There) -> Result<Guest, Unreached> {
        // By the name the device that asked has it under, then by its own.
        let names = to.host.iter().chain([&to.machine]);
        let names: Vec<_> = names.map(String::as_str).collect();
        let ssh =
            (to.port).and_then(|port| BySsh::of(&self.config, &names, port, crate::service::agent));
        let go = crate::hello::at(
            &self.paired,
            &to.host_key,
            to.device,
            &to.doors,
            ssh.as_ref(),
        );
        // The machine's own word, or a door's where no road after it
        // answered; else why none did.
        let why = match go.await.map_err(Gone::refusal) {
            Ok(client) => {
                return Ok(Guest {
                    client,
                    project: to.project,
                    gone: false,
                });
            }
            Err(Ok(refusal)) => return Err(Unreached::Refused(refusal)),
            Err(Err(why)) => why,
        };
        let here = self.named();
        let there = &to.machine;
        let mut why = format!("{there} could not be reached from {here}: {why}.");
        if to.doors.is_empty() && ssh.is_none() {
            why += &format!(
                " Serve {there}'s door on your tailnet, or add {there} to hosts.toml on {here} \
                 with its ssh."
            );
        }
        // A road that may come yet: a door at an address that reads, the
        // relay, as its machine wakes, or an ssh that starts here.
        let may_come = to.doors.iter().any(|door| door_at(door).is_some())
            || self.paired.relay_to(&to.host_key).is_some()
            || ssh.as_ref().is_some_and(BySsh::started);
        Err(if may_come {
            Unreached::Now(why)
        } else {
            Unreached::NoRoad(why)
        })
    }

    fn named(&self) -> String {
        self.named.borrow().name.clone()
    }
}

#[async_trait::async_trait]
impl Carrier for Reach {
    async fn carry(&self, moved: &Carried, watch: &dyn Watch) -> Result<(), Stayed> {
        let Some(to) = &moved.there else {
            // Within this machine: the one step.
            watch.arriving(None).await?;
            let ask = json!({
                "thread": moved.thread, "project": moved.project, "message": moved.message,
            });
            let (by, at) = (self.by(moved), (moved.from, None));
            self.here(by, at, CommandId::new(), "agents.move_task", ask)
                .await?;
            return Ok(());
        };
        let way = Way {
            roads: &self.roads,
            watch,
            to,
            within: REACHING,
        };
        let mut door = way.reach().await?;
        // An engine from before #3717 names one guest for two moves at
        // once: the second carry keeps none.
        let slot = self.kept.slot(to);
        let kept = slot.try_lock();
        let went = carry_there(self, moved, &way, &mut door).await;
        if let Ok(mut kept) = kept {
            keep(&slot, &mut kept, door);
        }
        went
    }

    async fn rest(&self, moved: &Carried, packed: Uuid, command: CommandId) -> Result<(), Refusal> {
        let method = "agents.moved_on";
        let words = json!({ "move": packed, "text": moved.message });
        if let Some(to) = &moved.there {
            return self.say(to, command, method, words).await;
        }
        // The words are who asked's; with none it is Banda's own work, so
        // the machine's owner's: an Agent that asked reaches no Task there.
        let by = match moved.message {
            Some(_) => self.by(moved),
            None => Caller::from(Participant::Person(self.owner)),
        };
        let there = (moved.project, None);
        let said = self.here(by, there, command, method, words);
        said.await.map(drop)
    }

    async fn give_back(&self, there: &There, packed: Uuid) -> Result<(), Refusal> {
        let back = json!({ "move": packed });
        self.say(there, CommandId::new(), "agents.give_back", back)
            .await
    }

    async fn leave(&self, there: &There) -> Result<(), Refusal> {
        self.say(there, CommandId::new(), LEAVE, json!({})).await
    }
}

/// Whether `refusal` says an engine has no such method, as one whose Git
/// App is off, or an older Banda.
fn lacks(refusal: &Refusal) -> bool {
    matches!(refusal.code, Code::NotFound | Code::Invalid)
}

/// What a method answered, read as `T`.
fn said<T: serde::de::DeserializeOwned>(answer: Value) -> Result<T, Refusal> {
    serde_json::from_value(answer).map_err(|error| {
        tracing::warn!(%error, "a move's step answered what its carrier does not read");
        Refusal::internal()
    })
}

/// What `git.folder_for` answers, of which the carrier reads these.
#[derive(Deserialize)]
struct FolderFor {
    git: bool,
    #[serde(default)]
    tips: Vec<String>,
    #[serde(default)]
    has: Vec<String>,
    /// Why the work goes into a Copy there, as git says it.
    #[serde(default)]
    into_copy: Option<Value>,
    /// What an engine before `into_copy` says instead (grace, #2453:
    /// drop once every machine runs a Stable that says it).
    #[serde(default = "yes")]
    free: bool,
    #[serde(default)]
    in_copy: bool,
}

fn yes() -> bool {
    true
}

/// What `agents.unpack_task` answers that the carrier reads: whether
/// the Person's words for the move landed with the Task (#4779).
#[derive(Deserialize)]
struct Unpacked {
    #[serde(default)]
    words: bool,
}

/// What `git.unpack_folder` answers.
#[derive(Default, Deserialize)]
struct UnpackedFolder {
    #[serde(default)]
    copy: Option<String>,
    #[serde(default)]
    branch: Option<String>,
}

/// What `git.pack_folder` answers.
#[derive(Deserialize)]
struct PackedFolder {
    #[serde(default)]
    branch: Option<String>,
    head: String,
    size: u64,
    sha256: String,
}

/// What `agents.pack_task` answers.
#[derive(Deserialize)]
struct Packed {
    #[serde(rename = "move")]
    id: Uuid,
    size: u64,
    sha256: String,
    /// The Copy it works in here, and a name for one where it arrives.
    #[serde(default)]
    copy: Option<String>,
    copy_as: String,
    /// The Task's Agent and those of the side chats moving with it.
    #[serde(default)]
    agent: Option<String>,
    #[serde(default)]
    side_agents: Vec<String>,
}

/// What `agents.packed` answers.
#[derive(Deserialize)]
struct Piece {
    data: String,
    more: bool,
}

/// How many bytes a piece's base64 holds.
fn bytes_of(data: &str) -> u64 {
    let padding = data.bytes().rev().take_while(|byte| *byte == b'=').count();
    (data.len() * 3 / 4).saturating_sub(padding) as u64
}

/// The way to another machine's door, while `watch` goes on.
struct Way<'a> {
    roads: &'a Roads,
    watch: &'a dyn Watch,
    to: &'a There,
    /// How long that machine is waited for while it does not answer: a
    /// laptop wakes, a tailnet comes back.
    within: Duration,
}

impl Way<'_> {
    /// Comes to that machine's door, trying again while it does not answer.
    async fn reach(&self) -> Result<Guest, Stayed> {
        let until = tokio::time::Instant::now() + self.within;
        loop {
            match self.roads.there(self.to).await {
                Ok(door) => return Ok(door),
                Err(gone @ (Unreached::Refused(_) | Unreached::NoRoad(_))) => {
                    return Err(Refusal::from(gone).into());
                }
                Err(Unreached::Now(why)) if tokio::time::Instant::now() + AGAIN >= until => {
                    return Err(Stayed::Cannot(why));
                }
                Err(Unreached::Now(_)) => tokio::time::sleep(AGAIN).await,
            }
            self.watch.goes_on().await?;
        }
    }

    /// What a command came to there. Where `door` broke off it may have
    /// run, so that machine is come to again and asked the same command,
    /// which runs once and answers what it did (`Kernel::answer`). One with a
    /// try that was not heard of is never plainly refused: it may have run.
    async fn surely(
        &self,
        door: &mut Guest,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let command = CommandId::new();
        let unheard = |refusal: Refusal| Refusal::new(Code::MayHaveRun, refusal.message);
        let mut tries = 0;
        loop {
            tries += 1;
            let said = door.call_as(command, method, params.clone()).await;
            if !door.gone || tries == TRIES {
                return match tries {
                    1 => said,
                    _ => said.map_err(unheard),
                };
            }
            if tries > 1 {
                tokio::time::sleep(AGAIN).await;
            }
            match self.reach().await {
                Ok(anew) => *door = anew,
                Err(stayed) => return Err(unheard(refused(stayed))),
            }
        }
    }
}

/// Sends a packed file to the door, a piece at a time, each piece from
/// `next` at its byte, by `method` asked `take` and the piece: until the
/// piece that says no more comes. The one piece road of a Task's carry
/// and a Project's move.
async fn send_pieces<F, Pieced>(
    way: &Way<'_>,
    door: &mut Guest,
    method: &str,
    take: Value,
    mut next: F,
) -> Result<(), Stayed>
where
    F: FnMut(u64) -> Pieced,
    Pieced: std::future::Future<Output = Result<Piece, Refusal>>,
{
    let mut at = 0u64;
    loop {
        way.watch.goes_on().await?;
        let piece = next(at).await?;
        let size = bytes_of(&piece.data);
        let mut take = take.clone();
        (take["at"], take["data"]) = (json!(at), Value::String(piece.data));
        if let Err(refusal) = way.surely(door, method, take).await {
            // Cancelled meanwhile, it says so.
            way.watch.goes_on().await?;
            return Err(refusal.into());
        }
        at += size;
        way.watch.carried(size);
        if !piece.more {
            return Ok(());
        }
    }
}

/// The piece of the file at `path` from byte `at`, as `agents.packed`
/// answers one of a Task's.
async fn piece_of(path: PathBuf, at: u64) -> Result<Piece, Refusal> {
    use base64::Engine as _;
    let read = tokio::task::spawn_blocking(move || -> std::io::Result<Piece> {
        let (piece, more) = pieces::read(&path, at)?;
        Ok(Piece {
            more,
            data: base64::engine::general_purpose::STANDARD.encode(piece),
        })
    });
    let read = read.await.map_err(|_| Refusal::internal())?;
    read.map_err(|error| {
        tracing::warn!(%error, "a moved Project's file was not read");
        Refusal::internal()
    })
}

/// A Project's move, which no Person cancels while it is carried: the
/// kernel's `projects.move_to` waits for it whole.
struct Steady;

#[async_trait::async_trait]
impl Watch for Steady {
    async fn goes_on(&self) -> Result<(), Stayed> {
        Ok(())
    }
    fn carrying(&self, _: u64) {}
    fn carried(&self, _: u64) {}
    async fn arriving(&self, _: Option<Uuid>) -> Result<(), Stayed> {
        Ok(())
    }
    async fn not_there(&self, _: Uuid) {}
}

/// Runs `sent` until `left` ends, which drops it where it is: a piece on its
/// way, or a wait for a road. Where both end in one poll, `left` wins.
async fn unless<T>(
    mut left: BoxFuture<'static, Refusal>,
    sent: impl Future<Output = Result<T, Refusal>>,
) -> Result<T, Refusal> {
    let sent = tokio::select! {
        biased;
        left = &mut left => return Err(left),
        sent = sent => sent,
    };
    // Both may have ended in that poll.
    left.now_or_never().map_or(sent, Err)
}

/// How a refused carry is said to the kernel.
fn refused(stayed: Stayed) -> Refusal {
    match stayed {
        Stayed::Cannot(why) => Refusal::conflict(why),
        Stayed::Cancelled => Refusal::conflict("The move was cancelled."),
    }
}

/// A Project's move to another machine of the Person's network (ADR
/// 0184, decision 7; #3064): the kernel packs its file and fences it, and
/// this carries the file by the road a Task's carry goes by, as the guest
/// the target's `network.expect` named in the Project (`door` is the
/// [`There`] it answered), and lands it there.
#[async_trait::async_trait]
impl banda_kernel::Mover for Roads {
    fn until_left(&self, door: &Value) -> BoxFuture<'static, Refusal> {
        let to = match said::<There>(door.clone()) {
            Ok(to) => to,
            Err(refusal) => return std::future::ready(refusal).boxed(),
        };
        let gone = format!("{} is no longer in this machine's network", to.machine);
        let left = self.paired.until_left(&to.host_key);
        // Unconstrained: a task that spent its budget must not hide a removal
        // from the one look before that machine is asked to land.
        tokio::task::unconstrained(left)
            .map(|()| Refusal::conflict(gone))
            .boxed()
    }

    async fn carry(
        &self,
        door: &Value,
        id: &str,
        file: &std::path::Path,
        mut arrive: Value,
        left: BoxFuture<'static, Refusal>,
    ) -> Result<bool, (Refusal, bool)> {
        // Till it is asked to land, nothing landed there.
        let sent = async {
            let to: There = said(door.clone())?;
            let way = Way {
                roads: self,
                watch: &Steady,
                to: &to,
                within: REACHING_STEADY,
            };
            let mut door = way.reach().await.map_err(refused)?;
            let next = |at| piece_of(file.to_owned(), at);
            let take = json!({ "project": to.project, "move": id });
            let sent = send_pieces(&way, &mut door, "projects.take_piece", take, next);
            sent.await.map_err(refused)?;
            Ok::<_, Refusal>(door)
        };
        let sent = unless(left, sent).await;
        let mut door = sent.map_err(|refusal| (refusal, false))?;
        // From here it may land, so this goes through, whoever left: only that
        // machine's word says whether it did.
        let asks = arrive.as_object_mut().and_then(|ask| ask.remove("asks"));
        let landed = door.call("projects.arrive", arrive).await;
        // Refused, it is asked at once whether it landed all the same: a guest
        // that left is told nothing.
        let mut may_be_there = true;
        if landed.is_err() && !door.gone {
            let (method, params): (String, Value) = said(json!(asks)).map_err(|why| (why, true))?;
            let there = door.call(&method, params).await;
            may_be_there = !matches!(there, Ok(Value::Bool(false)));
        }
        if !door.gone && (landed.is_ok() || !may_be_there) {
            let _ = door.call(LEAVE, json!({})).await;
        }
        let landed = landed.map_err(|refusal| (refusal, may_be_there))?;
        Ok(landed["trusted"] == true)
    }

    /// Asks once, with no wait for a machine away: the kernel reads
    /// silence as silence.
    async fn ask(&self, door: &Value, method: &str, params: Value) -> Result<Value, Refusal> {
        let to: There = said(door.clone())?;
        let mut door = self.there(&to).await?;
        let answer = door.call(method, params).await;
        // It is there: this guest carries nothing more.
        if matches!(answer, Ok(Value::Bool(true))) {
            let _ = tokio::time::timeout(ANSWERS, door.call(LEAVE, json!({}))).await;
        }
        answer
    }
}

/// Carries the Task of `moved` by `way` to another machine, through its
/// `door`, as ADR 0116's decision 4 orders it.
async fn carry_there(
    roads: &Reach,
    moved: &Carried,
    way: &Way<'_>,
    door: &mut Guest,
) -> Result<(), Stayed> {
    let (to, watch) = (way.to, way.watch);
    let (thread, from) = (moved.thread, moved.from);
    let by = roads.by(moved);
    let here = |project, copy, method, params| {
        roads.here(
            by.clone(),
            (project, copy),
            CommandId::new(),
            method,
            params,
        )
    };

    // The two keep a Task the same way, or nothing is packed.
    let ours = here(from, None, "agents.keeps", json!({})).await?;
    let theirs = match door.call("agents.keeps", json!({})).await {
        Ok(theirs) => theirs,
        Err(refusal) if lacks(&refusal) => Value::Null,
        Err(refusal) => return Err(refusal.into()),
    };
    if ours != theirs {
        return Err(Stayed::Cannot(format!(
            "{} keeps a Task another way than this machine: update Banda on both, then move \
             the Task.",
            to.machine
        )));
    }

    // Packed first: it says whether the Task works in a Copy here, whose
    // work is what goes (ADR 0150, decision 2).
    let ask = json!({ "thread": thread });
    let packed: Packed = said(here(from, None, "agents.pack_task", ask).await?)?;
    let (id, ours_in) = (&packed.id, packed.copy.as_deref());
    watch.goes_on().await?;
    // What an Agent started here that listens: its line there names it
    // (ADR 0150, decision 10). A machine that knows none says none.
    let listening: Vec<Value> = match here(from, None, "terminal.servers", json!({})).await {
        Ok(found) => (found["servers"].as_array().into_iter().flatten())
            .filter(|server| server["by"] == "agent")
            .map(|server| json!({ "port": server["port"], "program": server["program"] }))
            .collect(),
        Err(_) => Vec::new(),
    };

    // What the move does with the folder's work (ADR 0116, decision 8).
    let folder_of = |answer: Result<Value, Refusal>| match answer {
        Ok(answer) => said::<FolderFor>(answer).map(Some),
        Err(refusal) if lacks(&refusal) => Ok(None),
        Err(refusal) => Err(refusal),
    };
    let ask = json!({ "commits": [] });
    let looked = here(from, ours_in, "git.folder_for", ask).await;
    let ours = folder_of(looked)?;
    // The commits the other folder has, and whether the work goes into
    // a Copy there, as that folder's git says (ADR 0150, decision 1).
    let mut goes = None;
    if let Some(ours) = ours.filter(|ours| ours.git) {
        let ask = json!({ "commits": ours.tips, "copied": ours_in.is_some() });
        let theirs = folder_of(door.call("git.folder_for", ask).await)?;
        if let Some(theirs) = theirs.filter(|theirs| theirs.git && !theirs.has.is_empty()) {
            // An older engine says none: its own rule then (grace).
            let copy =
                theirs.into_copy.is_some() || ours_in.is_some() || !theirs.free || theirs.in_copy;
            goes = Some((theirs.has, copy.then_some(&packed.copy_as)));
        }
    }
    let folder = match &goes {
        Some((have, _)) => {
            let ask = json!({ "move": id, "thread": thread, "have": have });
            let packed = here(from, ours_in, "git.pack_folder", ask).await?;
            Some(said::<PackedFolder>(packed)?)
        }
        None => None,
    };
    watch.carrying(packed.size + folder.as_ref().map_or(0, |folder| folder.size));
    let parts = [folder.as_ref().map(|_| "folder"), Some("thread")];
    for part in parts.into_iter().flatten() {
        let next = |at: u64| {
            let ask = json!({ "move": id, "part": part, "at": at });
            let packed = here(from, None, "agents.packed", ask);
            async move { said::<Piece>(packed.await?) }
        };
        let take = json!({ "move": id, "part": part });
        send_pieces(way, door, "agents.take_piece", take, next).await?;
    }
    // From here the other machine changes: it goes through.
    watch.arriving(Some(*id)).await?;
    let mut landed = None;
    if let (Some(folder), Some((_, copy))) = (&folder, &goes) {
        let unpack = json!({
            "move": id, "thread": thread, "branch": folder.branch, "head": folder.head,
            "sha256": folder.sha256, "copy": copy,
        });
        let unpacked = match door.call("git.unpack_folder", unpack).await {
            Ok(unpacked) => unpacked,
            Err(refusal) => {
                // Not where it may have run there all the same.
                if !door.gone && !unsure(&refusal) {
                    watch.not_there(*id).await;
                }
                return Err(refusal.into());
            }
        };
        // An answer of nothing is one of the folder itself.
        landed = Some(said::<Option<UnpackedFolder>>(unpacked)?.unwrap_or_default());
    }
    let copy = landed.as_ref().and_then(|landed| landed.copy.as_deref());
    let unpack = json!({
        "move": id, "sha256": packed.sha256, "from": roads.roads.named(), "on": to.machine,
        "folder": folder.is_some(), "copy": copy, "listening": listening,
        "message": moved.message,
    });
    let unpacked = way.surely(door, "agents.unpack_task", unpack).await;
    // Whether the Person's words landed with it: an engine before #4779
    // takes none, and they are said once it left, as before.
    let words = (unpacked.as_ref().ok())
        .and_then(|unpacked| said::<Unpacked>(unpacked.clone()).ok())
        .is_some_and(|unpacked| unpacked.words);
    if let Err(refusal) = unpacked {
        // Its engine ended midway, or a try was not heard of again.
        let maybe = unsure(&refusal);
        let mut why = refusal.message;
        if let Some(landed) = &landed {
            // Given back, a Task takes the Copy made for it along.
            let is = match maybe && landed.copy.is_some() {
                true => "may be",
                false => "is",
            };
            let on = match &landed.branch {
                Some(branch) => format!(", on {branch}"),
                None => String::new(),
            };
            let inside = match &landed.copy {
                Some(copy) => format!(", in the Copy {copy}"),
                None => String::new(),
            };
            why += &format!(
                " The folder's work {is} on {} already{inside}{on}.",
                to.machine
            );
        }
        if !maybe {
            watch.not_there(*id).await;
        }
        return Err(Stayed::Cannot(why));
    }
    let leave = json!({
        "move": id, "project": moved.project, "machine": to.machine,
        "folder": folder.is_some(), "words": words,
    });
    if let Err(refusal) = here(from, None, "agents.leave_task", leave).await {
        // It stays where it was: the job asks its copy back, as it began
        // to land (`Watch::arriving`).
        return Err(refusal.into());
    }
    // The tabs its Agent opened here close: this machine's browser is
    // not where it works any more (ADR 0150, decision 6).
    for agent in packed.agent.iter().chain(&packed.side_agents) {
        let left = json!({ "agent": agent });
        if let Err(refusal) = here(from, None, "browser.left", left).await {
            tracing::warn!(%refusal, "a moved Task's tabs stay open here");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peers::tests::{InMemory, machine};
    use banda_kernel::Mover;

    #[test]
    fn a_piece_s_base64_says_how_many_bytes_it_holds() {
        use base64::Engine as _;
        for size in [0usize, 1, 2, 3, 4, 511, 512] {
            let data = base64::engine::general_purpose::STANDARD.encode(vec![7u8; size]);
            assert_eq!(bytes_of(&data), size as u64, "{size}");
        }
    }

    /// What a failed go to `to` from the machine of `paired` says, where
    /// its `hosts.toml` names no machine.
    async fn fails(paired: &Paired, to: &There) -> Unreached {
        paired.goes_by(Arc::new(crate::hello::Lent));
        roads(paired).there(to).await.err().expect("no road")
    }

    /// The roads of the machine of `paired`, arc, with no `hosts.toml`.
    fn roads(paired: &Paired) -> Roads {
        let named = Named {
            name: "arc".to_owned(),
            icon: "laptop".into(),
        };
        Roads {
            paired: paired.clone(),
            config: PathBuf::from("/nowhere"),
            named: watch::channel(named).1,
        }
    }

    /// The machine of `host_key`, whose door is at `doors` on the tailnet.
    fn devbox(host_key: String, doors: &[&str]) -> There {
        There {
            machine: "devbox".to_owned(),
            host: None,
            host_key,
            device: banda_kernel::DeviceId::new(),
            project: ProjectId::new(),
            doors: doors.iter().map(|&door| door.to_owned()).collect(),
            port: None,
        }
    }

    /// A machine of the network with no door on the tailnet may be asleep
    /// at its relay, so a move waits for it (#3185); with no relay set
    /// here, or for a machine of no network of this one's, it has no road.
    #[tokio::test]
    async fn a_move_waits_for_a_machine_only_a_relay_may_reach() {
        let owner = PersonId::new();
        let (arc, other) = (machine(owner).await, machine(owner).await);
        let to = devbox(other.paired.host_key_text(), &[]);
        arc.joins(&other).await;
        let gone = fails(&arc.paired, &to).await;
        assert!(matches!(&gone, Unreached::NoRoad(why) if why.contains("hosts.toml on arc")));

        // A relay where nothing answers.
        let (_says, relay) = watch::channel(Some("http://127.0.0.1:9".to_owned()));
        arc.paired.answer_at_key(relay, arc.door.clone());
        let gone = fails(&arc.paired, &to).await;
        assert!(matches!(&gone, Unreached::Now(why) if why.contains("127.0.0.1")));

        let stranger = devbox("A".repeat(43), &[]);
        let gone = fails(&arc.paired, &stranger).await;
        assert!(matches!(gone, Unreached::NoRoad(_)));
    }

    /// What is no door's address is said to be none, and a move with no
    /// other road waits for nothing (#3185).
    #[tokio::test]
    async fn a_move_to_what_is_no_door_s_address_says_so_at_once() {
        let arc = crate::peers::tests::machine(PersonId::new()).await;
        let to = devbox(arc.paired.host_key_text(), &["devbox.example.ts.net"]);
        let Unreached::NoRoad(why) = fails(&arc.paired, &to).await else {
            panic!("it waits for an address that never reads");
        };
        let said = "devbox.example.ts.net is no door's address";
        assert!(why.contains(said), "{why}");
        assert!(
            why.contains("has no relay set"),
            "no relay was asked: {why}"
        );
    }

    /// Arc carries a Project's file of three pieces to devbox, a machine of
    /// its network, which arc removes as devbox answers: the first piece, and
    /// no answer comes any more; or, `landing`, the ask to land it. What the
    /// carry answered, and how many bytes of the file devbox had.
    async fn carries(landing: bool) -> ((Refusal, bool), u64) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let owner = PersonId::new();
        let (arc, there) = (machine(owner).await, machine(owner).await);
        let (arc, there) = (Arc::new(arc), Arc::new(there));
        arc.joins(&there).await;
        let mut to = devbox(
            there.paired.host_key_text(),
            &["https://devbox.example.ts.net"],
        );
        let expect = json!({
            "key": arc.paired.host_key_text(), "name": "arc", "project": to.project, "moves": true,
        });
        let expected = there.call("network.expect", expect).await;
        to.device = said(expected["guest"]["id"].clone()).unwrap();

        // The way between the two, where devbox's answers are looked at.
        let (door, mut pipes) = tokio::sync::mpsc::channel(1);
        arc.paired.goes_by(Arc::new(InMemory(door)));
        let (here, devbox) = (arc.clone(), there.clone());
        tokio::spawn(async move {
            let (near, _) = pipes.recv().await.unwrap();
            let (far, at_door) = tokio::io::duplex(1 << 16);
            devbox.door.send((Box::new(at_door), None)).await.unwrap();
            let (mut asks, mut hears) = tokio::io::split(near);
            let (mut answers, mut asked) = tokio::io::split(far);
            tokio::spawn(async move { tokio::io::copy(&mut asks, &mut asked).await });
            let (mut answer, mut came, mut removed) = (vec![0; 1 << 16], false, false);
            while let Ok(size @ 1..) = answers.read(&mut answer).await {
                // Its file waits from its first piece until it was asked to land.
                let waits = !devbox.moves().is_empty();
                came |= waits;
                if !removed && came && waits != landing {
                    removed = true;
                    let gone = json!({ "host_key": devbox.paired.host_key_text() });
                    here.call("network.remove_machine", gone).await;
                    if !landing {
                        return std::future::pending().await;
                    }
                    // Long enough for a carry that would end by it.
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
                let _ = hears.write_all(&answer[..size]).await;
            }
        });

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.banda");
        std::fs::write(&file, vec![7; 2 * pieces::PIECE + 1]).unwrap();
        let id = Uuid::new_v4().to_string();
        let arrive = json!({
            "project": to.project, "move": id, "sha256": "another file's", "folder": "/nowhere",
            "trusted": true, "asks": ["projects.landed", { "project": to.project, "epoch": 1 }],
        });
        let door = serde_json::to_value(&to).unwrap();
        let roads = roads(&arc.paired);
        let (left, removed) = (roads.until_left(&door), roads.until_left(&door));
        let carried = roads.carry(&door, &id, &file, arrive, left);
        let carried = tokio::time::timeout(Duration::from_secs(20), carried).await;
        let refused = carried.expect("it ends").unwrap_err();
        assert!(removed.now_or_never().is_some(), "it was removed meanwhile");
        let size = |one: PathBuf| std::fs::metadata(one).unwrap().len();
        let had = there.moves().into_iter().map(size).sum();
        (refused, had)
    }

    /// A Project's move ends as its machine is removed, a piece on its way
    /// too: nothing more goes there, and it was not asked to land it.
    #[tokio::test]
    async fn a_projects_move_ends_as_its_machine_is_removed() {
        let ((refusal, may_be_there), had) = carries(false).await;
        assert_eq!(
            refusal.message,
            "devbox is no longer in this machine's network"
        );
        assert!(!may_be_there);
        assert_eq!(had, pieces::PIECE as u64, "the first piece alone");
    }

    /// Asked to land it, that machine's word alone says whether it did: its
    /// removal then cuts nothing.
    #[tokio::test]
    async fn a_move_asked_to_land_hears_the_answer_of_a_machine_removed() {
        let ((refusal, may_be_there), _) = carries(true).await;
        assert!(
            refusal.message.contains("did not come whole"),
            "{refusal:?}"
        );
        assert!(!may_be_there, "it says it has none");
    }

    /// A machine removed just as the last piece went is not asked to land
    /// it, and nothing goes to it after. One from outside is moved to as ever.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_machine_removed_as_the_last_piece_went_is_asked_nothing() {
        let owner = PersonId::new();
        let (arc, other) = (machine(owner).await, machine(owner).await);
        let to = devbox(other.paired.host_key_text(), &[]);
        let (roads, door) = (roads(&arc.paired), serde_json::to_value(&to).unwrap());
        let goes = async |left| unless(left, async { Ok(1) }).await;
        let outside = roads.until_left(&door);
        assert_eq!(goes(roads.until_left(&door)).await, Ok(1));
        arc.joins(&other).await;
        assert_eq!(goes(roads.until_left(&door)).await, Ok(1));
        // Its removal and the last of what is sent, in one poll, by a task
        // that has polled all it may for now.
        let last = async {
            let gone = json!({ "host_key": to.host_key });
            let runtime = tokio::runtime::Handle::current();
            let removal = || runtime.block_on(arc.call("network.remove_machine", gone));
            std::thread::scope(|scope| scope.spawn(removal).join().map(drop).unwrap());
            while tokio::task::consume_budget().now_or_never().is_some() {}
            Ok(1)
        };
        let left = unless(roads.until_left(&door), last).await.unwrap_err();
        assert_eq!(
            left.message,
            "devbox is no longer in this machine's network"
        );
        assert_eq!(goes(roads.until_left(&door)).await, Err(left), "removed");
        assert_eq!(goes(outside).await, Ok(1), "from outside as it began");
    }

    /// A machine leaves this one's network as another machine removes both,
    /// and this one hears it at once: it begins a network of its own, whose
    /// log says nothing of the other.
    #[tokio::test]
    async fn a_machine_removed_with_this_one_left_its_network() {
        let owner = PersonId::new();
        let (arc, devbox) = (machine(owner).await, machine(owner).await);
        let mac = machine(owner).await;
        devbox.joins(&mac).await;
        arc.joins(&mac).await;
        let left = arc.paired.until_left(&devbox.paired.host_key_text());
        let mut left = Box::pin(left);
        for gone in [&devbox, &arc] {
            let gone = json!({ "host_key": gone.paired.host_key_text() });
            mac.call("network.remove_machine", gone).await;
        }
        assert!((&mut left).now_or_never().is_none());
        let log = mac.call("network.log", json!({})).await;
        arc.call("network.take", json!({ "entries": log })).await;
        assert!(left.now_or_never().is_some());
    }
}
