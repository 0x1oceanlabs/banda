//! Carries a Task's move for this engine (ADR 0125, decisions 1, 4 and
//! 5): the Agents App's job keeps the ask and waits for the Task's rest
//! (`banda_agents::moving`), and then asks this, which knows every App a
//! move takes a step of. It takes ADR 0116's steps in their order
//! ([`carry`]), by two roads:
//!
//! - **Here**: one of this engine's own methods, as its Person. The job
//!   packs and lets the Task leave through the methods a window called.
//! - **There**: the other machine's door, where this engine comes as a
//!   guest, by its host key, as the device that machine's `network.expect`
//!   named. It tries the doors that machine said, on the tailnet, with
//!   TLS by the system's certificates; then its own ssh to the machine of
//!   that name in this machine's `hosts.toml`, as `banda --host` goes
//!   (`there.rs`). At each, the door must prove the host key the asking
//!   device pinned, or nothing is said to it.
//!
//! The device that asked is never a road: it may be gone.

use crate::Failure;
use crate::client::{Client, Pipe};
use crate::there::{self, Kept};
use banda_agents::moving::{Carried, Carrier, Stayed, There, Watch};
use banda_kernel::devices::Devices as _;
use banda_kernel::{
    Caller, Code, CommandId, Kernel, Named, Participant, PersonId, ProjectId, Refusal,
};
use banda_network::{Paired, door_at};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio_rustls::rustls;

/// How long a door on the tailnet has to take a connection.
pub(crate) const CONNECTING: Duration = Duration::from_secs(10);

/// How long a carry tries to reach the other machine before it says it
/// cannot: a laptop that wakes, or a tailnet that comes back.
const REACHING: Duration = Duration::from_secs(10 * 60);

/// The wait between two tries to reach it.
const AGAIN: Duration = Duration::from_secs(15);

/// Why a road did not come to the other machine's door.
enum Unreached {
    /// Nothing answers there now, and the words say what was tried: it
    /// may later, as a machine that sleeps.
    Now(String),
    /// It answered, and refused: another host key, a guest it expects no
    /// more, or no road set up at all.
    Refused(Refusal),
}

/// This engine's carrier, and its two roads.
pub struct Reach {
    pub kernel: Arc<Kernel>,
    pub owner: PersonId,
    /// This machine's host key, which signs its `hello` as a guest.
    pub paired: Paired,
    /// Where `hosts.toml` is.
    pub config: PathBuf,
    pub named: watch::Receiver<Named>,
}

/// A guest's session at another machine's door, in the Project it was
/// expected in.
struct Guest {
    client: Client,
    project: ProjectId,
}

impl Guest {
    /// One method there, in the Project the guest was expected in.
    async fn call(&mut self, method: &str, params: Value) -> Result<Value, Refusal> {
        // The network's methods are that machine's, and name no Project.
        let project = (!method.starts_with("network.")).then_some(self.project);
        let answer = self.client.ask(method, project, CommandId::new(), params);
        answer.await.map_err(|failure| match failure {
            Failure::Refused(refusal) => refusal,
            other => Refusal::app_unavailable(format!(
                "The other machine went away as the Task was carried: {}",
                other.words()
            )),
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

/// Says hello at the door `pipe` carries, by this machine's host key, as
/// the device `kept` names.
async fn hello(paired: &Paired, pipe: Box<dyn Pipe>, kept: &Kept) -> Result<Client, Failure> {
    let sign = |said: &[u8]| paired.sign(said).to_vec();
    Client::at_door(pipe, kept, &sign, "", "No door answers there.", false).await
}

/// A connection to `door`, a door on the tailnet, by TLS; none where it
/// is no door's address or takes none.
pub(crate) async fn tailnet(door: &str) -> Option<Box<dyn Pipe>> {
    let (name, port) = door_at(door)?;
    tls(name, port).await.ok()
}

/// A session at the first of `doors`, on the tailnet, that lets this
/// machine in as the device `kept` names; where none answers, at its
/// door by its host key, through this machine's relay (#2828). Else what
/// the last door that answered refused it with, the machine's own word
/// or another machine's that has its name; or none where no door
/// answered.
pub(crate) async fn at_doors(
    paired: &Paired,
    doors: &[String],
    kept: &Kept,
) -> Result<Client, Option<Refusal>> {
    let mut refused = None;
    for door in doors {
        let came = async { Some(hello(paired, tailnet(door).await?, kept).await) };
        match tokio::time::timeout(CONNECTING, came).await {
            Ok(Some(Ok(client))) => return Ok(client),
            Ok(Some(Err(Failure::Refused(refusal)))) => refused = Some(refusal),
            Ok(Some(Err(_)) | None) | Err(_) => {}
        }
    }
    // Then, for a machine of the network, its key at this machine's
    // relay, which bounds its own dial (#2828).
    if refused.is_some() {
        return Err(refused);
    }
    let Some(pipe) = paired.by_key(&kept.host_key).await else {
        return Err(None);
    };
    let pipe: Box<dyn Pipe> = Box::new(pipe);
    match tokio::time::timeout(CONNECTING, hello(paired, pipe, kept)).await {
        Ok(Ok(client)) => Ok(client),
        Ok(Err(Failure::Refused(refusal))) => Err(Some(refusal)),
        Ok(Err(_)) | Err(_) => Err(None),
    }
}

/// What this machine keeps of the machine `to` names, to come to its door.
fn kept(to: &There) -> Kept {
    Kept {
        host_key: to.host_key.clone(),
        device: to.device,
        door: to.port.unwrap_or_default(),
    }
}

impl Reach {
    /// Says hello at the door `pipe` carries, as the guest `to` names.
    async fn hello(&self, pipe: Box<dyn Pipe>, to: &There) -> Result<Client, Failure> {
        hello(&self.paired, pipe, &kept(to)).await
    }
}

impl Reach {
    /// One method of this engine, in `project`, as its Person.
    async fn here(
        &self,
        project: ProjectId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        self.here_in(project, None, method, params).await
    }

    /// One method of this engine, in `project` seen in its Copy `copy`,
    /// where a Task works in one, as its Person.
    async fn here_in(
        &self,
        project: ProjectId,
        copy: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let person = Participant::Person(self.owner);
        self.here_as(person, project, copy, method, params).await
    }

    /// One method of this engine, in `project` seen in `copy`, as
    /// `caller`.
    async fn here_as(
        &self,
        caller: impl Into<Caller>,
        project: ProjectId,
        copy: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let command = Some(CommandId::new());
        let answer = (self.kernel)
            .answer_in(caller, method, Some(project), copy, command, None, params)
            .await?;
        Ok(answer.value)
    }

    /// Comes to the door of `to` as its guest, by this machine's host
    /// key: by the doors it said, then by this machine's own ssh.
    async fn there(&self, to: &There) -> Result<Guest, Unreached> {
        let guest = |client| Guest {
            client,
            project: to.project,
        };
        match at_doors(&self.paired, &to.doors, &kept(to)).await {
            Ok(client) => return Ok(guest(client)),
            // The machine's own word, or another machine's door.
            Err(Some(refusal)) => return Err(Unreached::Refused(refusal)),
            Err(None) => {}
        }
        let mut tried: Vec<String> = (to.doors.iter())
            .map(|door| match door_at(door) {
                Some(_) => format!("its door at {door} does not answer"),
                None => format!("{door} is no door's address"),
            })
            .collect();
        // Then this machine's own ssh to it, where hosts.toml names it: by
        // the name the device that asked has it under, then by its own.
        let mut named = false;
        for name in to.host.iter().chain([&to.machine]) {
            let Some(port) = to.port else { break };
            let Some(pipe) = there::pipe(&self.config, name, port).await else {
                continue;
            };
            named = true;
            match self.hello(pipe, to).await {
                Ok(client) => return Ok(guest(client)),
                Err(Failure::Refused(refusal)) => return Err(Unreached::Refused(refusal)),
                Err(_) => tried.push(format!("its door does not answer through ssh to {name}")),
            }
        }
        if !named && tried.is_empty() {
            return Err(Unreached::Refused(Refusal::conflict(format!(
                "{here} has no road to {there}: serve {there}'s door on your tailnet, or add \
                 {there} to hosts.toml on {here} with its ssh.",
                here = self.named(),
                there = to.machine
            ))));
        }
        Err(Unreached::Now(format!(
            "{} could not be reached from {}: {}.",
            to.machine,
            self.named(),
            tried.join(", and ")
        )))
    }

    fn named(&self) -> String {
        self.named.borrow().name.clone()
    }
}

#[async_trait::async_trait]
impl Carrier for Reach {
    async fn carry(&self, moved: &Carried, watch: &dyn Watch) -> Result<(), Stayed> {
        carry(self, moved, watch).await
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
    id: String,
    size: u64,
    sha256: String,
    /// The Copy it works in here, and a name for one where it arrives.
    #[serde(default)]
    copy: Option<String>,
    copy_as: String,
    /// Its Agent here.
    #[serde(default)]
    agent: Option<String>,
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

/// Comes to the other machine's door, trying again while it does not
/// answer: a laptop wakes, a tailnet comes back.
async fn reach(roads: &Reach, watch: &dyn Watch, to: &There) -> Result<Guest, Stayed> {
    let until = tokio::time::Instant::now() + REACHING;
    loop {
        match roads.there(to).await {
            Ok(door) => return Ok(door),
            Err(Unreached::Refused(refusal)) => return Err(refusal.into()),
            Err(Unreached::Now(why)) if tokio::time::Instant::now() >= until => {
                return Err(Stayed::Cannot(why));
            }
            Err(Unreached::Now(_)) => tokio::time::sleep(AGAIN).await,
        }
        watch.goes_on().await?;
    }
}

/// Carries the Task of `moved`, as ADR 0116's decision 4 orders it.
async fn carry(roads: &Reach, moved: &Carried, watch: &dyn Watch) -> Result<(), Stayed> {
    let (thread, from) = (moved.thread, moved.from);
    let Some(to) = &moved.there else {
        // Within this machine: the one step, then the message, there, as
        // the one who asked, by their rights now (#2937): an Agent behind
        // its own Project's wall.
        let by = match moved.by {
            Some(Participant::Agent(agent)) => Caller::agent(agent, from),
            Some(asker) => Caller::from(asker),
            None => Caller::from(Participant::Person(roads.owner)),
        };
        let ask = json!({ "thread": thread, "project": moved.project });
        roads
            .here_as(by.clone(), from, None, "agents.move_task", ask)
            .await?;
        if let Some(text) = &moved.message {
            let send = json!({ "thread": thread, "text": text });
            let sent = roads
                .here_as(by, moved.project, None, "agents.send", send)
                .await;
            if let Err(refusal) = sent {
                tracing::warn!(%refusal, "a moved Task did not take its Person's message");
            }
        }
        return Ok(());
    };
    let mut door = reach(roads, watch, to).await?;

    // The two keep a Task the same way, or nothing is packed.
    let ours = roads.here(from, "agents.keeps", json!({})).await?;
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
    let packed: Packed = said(roads.here(from, "agents.pack_task", ask).await?)?;
    let (id, ours_in) = (&packed.id, packed.copy.as_deref());
    watch.goes_on().await?;
    // What an Agent started here that listens: its line there names it
    // (ADR 0150, decision 10). A machine that knows none says none.
    let listening: Vec<Value> = match roads.here(from, "terminal.servers", json!({})).await {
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
    let looked = roads.here_in(from, ours_in, "git.folder_for", ask).await;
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
            let packed = roads.here_in(from, ours_in, "git.pack_folder", ask).await?;
            Some(said::<PackedFolder>(packed)?)
        }
        None => None,
    };
    watch.carrying(packed.size + folder.as_ref().map_or(0, |folder| folder.size));
    let parts = [folder.as_ref().map(|_| "folder"), Some("thread")];
    for part in parts.into_iter().flatten() {
        let mut at = 0u64;
        loop {
            watch.goes_on().await?;
            let ask = json!({ "move": id, "part": part, "at": at });
            let piece: Piece = said(roads.here(from, "agents.packed", ask).await?)?;
            let size = bytes_of(&piece.data);
            let take = json!({ "move": id, "part": part, "at": at, "data": piece.data });
            door.call("agents.take_piece", take).await?;
            at += size;
            watch.carried(size);
            if !piece.more {
                break;
            }
        }
    }
    watch.goes_on().await?;
    // From here the other machine changes: it goes through.
    watch.arriving();
    let mut landed = None;
    if let (Some(folder), Some((_, copy))) = (&folder, &goes) {
        let unpack = json!({
            "move": id, "thread": thread, "branch": folder.branch, "head": folder.head,
            "sha256": folder.sha256, "copy": copy,
        });
        let unpacked = door.call("git.unpack_folder", unpack).await?;
        // An answer of nothing is one of the folder itself.
        landed = Some(said::<Option<UnpackedFolder>>(unpacked)?.unwrap_or_default());
    }
    let copy = landed.as_ref().and_then(|landed| landed.copy.as_deref());
    let unpack = json!({
        "move": id, "sha256": packed.sha256, "from": roads.named(), "on": to.machine,
        "folder": folder.is_some(), "copy": copy, "listening": listening,
    });
    if let Err(refusal) = door.call("agents.unpack_task", unpack).await {
        let Some(landed) = &landed else {
            return Err(refusal.into());
        };
        let on = match &landed.branch {
            Some(branch) => format!(", on {branch}"),
            None => String::new(),
        };
        let inside = match &landed.copy {
            Some(copy) => format!(", in the Copy {copy}"),
            None => String::new(),
        };
        return Err(Stayed::Cannot(format!(
            "{} The folder's work is on {} already{inside}{on}.",
            refusal.message, to.machine
        )));
    }
    let leave = json!({
        "move": id, "project": moved.project, "machine": to.machine,
        "folder": folder.is_some(),
    });
    if let Err(refusal) = roads.here(from, "agents.leave_task", leave).await {
        // It stays where it was, so its copy goes: asked only now, as
        // after a Task left its copy is the Task.
        let _ = door.call("agents.give_back", json!({ "move": id })).await;
        return Err(refusal.into());
    }
    // It moved. What is left is said to the other machine, where the
    // Task is now: a failure here undoes nothing.
    // The tabs its Agent opened here close: this machine's browser is
    // not where it works any more (ADR 0150, decision 6).
    if let Some(agent) = &packed.agent {
        let left = json!({ "agent": agent });
        if let Err(refusal) = roads.here(from, "browser.left", left).await {
            tracing::warn!(%refusal, "a moved Task's tabs stay open here");
        }
    }
    // The messages that waited in it get their turns there now, and
    // after them the Person's words for the move. Where this word does
    // not arrive, its queue waits there for its Person.
    let words = json!({ "move": id, "text": moved.message });
    if let Err(refusal) = door.call("agents.moved_on", words).await {
        tracing::warn!(%refusal, "a moved Task did not go on with its Person's messages");
    }
    let _ = door.call("network.leave", json!({})).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_s_base64_says_how_many_bytes_it_holds() {
        use base64::Engine as _;
        for size in [0usize, 1, 2, 3, 4, 511, 512] {
            let data = base64::engine::general_purpose::STANDARD.encode(vec![7u8; size]);
            assert_eq!(bytes_of(&data), size as u64, "{size}");
        }
    }
}
