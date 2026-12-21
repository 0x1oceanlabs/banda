//! The CLI's side of the API: it connects as the window does, so people,
//! scripts and Agents can do whatever the window can (ADR 0001, decision 1).
//!
//! An Agent's `banda` acts under its pass. The agents module hands an
//! Agent its pass, and where the engine that gave it listens, in
//! `BANDA_TOKEN` and `BANDA_ENGINE`: to its `banda mcp`, and to the shell
//! it runs commands in (ADR 0019). With `BANDA_ENGINE` set, every command
//! that connects to the engine says hello there with that pass, and works
//! only in the pass's Project. It does nothing without a pass, nor when
//! `BANDA_STATE` names another engine. With no `BANDA_ENGINE`, it says
//! hello as the owner. With `--host`, it goes to another machine's door,
//! as a device of its own there (`there.rs`).

use crate::Failure;
use crate::places::{self, Places};
use banda_kernel::api::{APP_ORIGIN, ClientFrame, EngineFrame};
use banda_kernel::devices::PROTOCOLS;
use banda_kernel::{
    Bring, Carried, Code, CommandId, ENGINE_VARIABLE, Event, EventFilter, Gather, ProjectId,
    Refusal, TOKEN_VARIABLE,
};
use banda_network::Pinged;
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;
use tokio_tungstenite::tungstenite::Message;

// What a connection's bytes go over: a socket of this machine, or an
// ssh's pipes to another machine's door (`banda_network::ssh`).
pub use banda_kernel::devices::Pipe;

type Socket = tokio_tungstenite::WebSocketStream<Box<dyn Pipe>>;

/// An Agent's pass, and where the engine that gave it listens.
pub struct Pass {
    pub engine: String,
    pub token: String,
}

impl Pass {
    /// The pass this program's environment hands it: none without
    /// `BANDA_ENGINE`, and a refusal when that names an engine but
    /// `BANDA_TOKEN` holds no pass for it.
    pub fn from_env() -> Result<Option<Pass>, Failure> {
        let set = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
        let Some(engine) = set(ENGINE_VARIABLE) else {
            return Ok(None);
        };
        let Some(token) = set(TOKEN_VARIABLE) else {
            return Err(Failure::Refused(Refusal::forbidden(format!(
                "{ENGINE_VARIABLE} names the engine at {engine}, but {TOKEN_VARIABLE} \
                 holds no pass for it: the Harness may keep it out of its shells. \
                 Nothing was done."
            ))));
        };
        Ok(Some(Pass { engine, token }))
    }

    /// A `BANDA_STATE` that names a place must name the pass's engine
    /// there: a call meant for another engine, such as a trial's, is
    /// refused rather than made under this pass.
    fn meant(&self, places: &Places) -> Result<(), Failure> {
        if !places::state_named() {
            return Ok(());
        }
        let there = places.running().ok().map(|running| running.url());
        if there.as_deref() == Some(self.engine.as_str()) {
            return Ok(());
        }
        Err(Failure::Refused(Refusal::invalid(format!(
            "BANDA_STATE names another engine than the one at {}, in {ENGINE_VARIABLE}, \
             which gave the pass in {TOKEN_VARIABLE}. Nothing was done.",
            self.engine
        ))))
    }
}

pub struct Client {
    socket: Socket,
    next_id: u64,
    /// What the engine said of its fence as it said welcome; none from an
    /// engine from before the fence.
    fence: Option<banda_kernel::Fence>,
    /// What it said its machine is called and drawn by; none from an
    /// engine that names it nothing.
    named: Option<banda_kernel::Named>,
    /// The log its machine's modules are followed by; none while no module
    /// is.
    machine: Option<ProjectId>,
    /// The Apps it said it runs, with their versions.
    apps: Vec<banda_kernel::App>,
    /// The Copy its calls name beside their Project (ADR 0145, decision
    /// 7); none for the Project's own folder.
    copy: Option<String>,
    /// The Copy it runs in, for an Agent's shell under its Harness's pass,
    /// which names none: what its calls of a Project's module name when
    /// they name no other (ADR 0145, decision 10).
    here: Option<String>,
    /// Its Banda's version, as its welcome said; none from an engine that
    /// says none.
    version: Option<String>,
    /// It asked a door strictly, for what a hand wrote, where an engine
    /// from before ADR 0183 reads no call so: a call `NEEDS` names asks
    /// first whether it has what it needs.
    door: bool,
    /// Where this machine's installed Apps are, for an engine of this
    /// machine: their commands keep a receipt as Banda's own do.
    installed: Option<PathBuf>,
}

/// Whether a door's goodbye, its reason and its signature, is that
/// machine's own.
type Proves<'a> = dyn Fn(&Refusal, Option<&str>) -> bool + Sync + 'a;

/// What a door that does not prove the host key a device paired with is
/// refused by, here and not by it: no word of that machine's.
pub(crate) const NOT_PROVED: &str = "The door there does not prove the host key this device \
     paired with. Nothing was said to it. If Banda was set up anew there, pair again: banda pair \
     <machine>";

/// What a door that holds as many connections as it may, before their
/// keys are proved, says to one more (#3376).
const BUSY: &str = "That machine has too many connections that have not said who they are yet: \
     try again in a moment.";

/// A pipe to what listens `at` on this machine: an engine, or a line to a
/// door (`banda_network::ssh`).
pub(crate) async fn loopback(at: &str) -> std::io::Result<Box<dyn Pipe>> {
    Ok(Box::new(tokio::net::TcpStream::connect(at).await?))
}

/// Who comes to another machine's door by [`Client::at_door`]: how its
/// hello reads, and what it takes of the door's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Comes {
    /// A device's go, as the engine's hold of a machine (#3045), with the
    /// app's origin from the page, as the page's hello says it. It is strict; it takes
    /// the door's goodbye as that machine's only signed by its host key,
    /// and a door that proves none, or signs none, as away
    /// ([`NOT_PROVED`]), as only a signed `revoked` refuses it there. And
    /// it says it answers pings, so one gone silent is ended there: a
    /// session it holds open is pinged within the minute, as the hold
    /// pings its own every `PINGS_EVERY` (#3382). Where not from the
    /// `page`, as the hold of the Person's `banda` CLI (#3380), it says
    /// no origin.
    Device { page: bool },
    /// What a hand wrote, as `banda --host`: strict, so a parameter a
    /// method does not take is refused (ADR 0183, decision 9).
    Hand,
    /// This engine to another, as a machine of its network: neither. An
    /// older engine drops a field it has not yet, and a session idle
    /// between asks is not ended for its silence.
    Engine,
}

impl Client {
    /// Connects to this machine's engine: under the pass the environment
    /// hands this program, when it hands one, else as the owner, to the
    /// engine that runs or the one this starts (`control.rs`).
    pub async fn connect(places: &Places) -> Result<Client, Failure> {
        if let Some(machine) = crate::there::named() {
            return crate::there::connect(places, machine).await;
        }
        let installed = Some(places.installed());
        if let Some(pass) = Pass::from_env()? {
            pass.meant(places)?;
            let client = Client::connect_as(&pass).await?;
            return Ok(Client {
                here: here(places),
                installed,
                ..client
            });
        }
        let client = crate::control::connect(places).await?;
        Ok(Client {
            installed,
            ..client
        })
    }

    /// Connects to the engine the pass names, and says hello with it. The
    /// refusal of a pass the engine does not know says so.
    pub async fn connect_as(pass: &Pass) -> Result<Client, Failure> {
        let nowhere = format!(
            "Banda's engine does not answer at {}, where {ENGINE_VARIABLE} says it listens.",
            pass.engine
        );
        let said = Client::hello(&pass.engine, pass.token.clone(), &nowhere, false).await;
        said.map_err(|failure| match failure {
            Failure::Refused(refusal) if refusal.code == Code::Forbidden => {
                Failure::Refused(Refusal::forbidden(format!(
                    "The engine at {} does not know the pass in {TOKEN_VARIABLE}: a pass \
                     lasts while its session does, and a while after an engine restart. \
                     Nothing was done.",
                    pass.engine
                )))
            }
            other => other,
        })
    }

    /// Connects to the engine at `url` and says hello with `token`: the
    /// owner's secret, or an Agent's pass. `nowhere` says that no engine
    /// answers there. `program` says it is `banda` run by the Person, not
    /// under an Agent's pass: what it does that names no device is done
    /// where they are (#4637). It is a claim, and grants nothing.
    pub(crate) async fn hello(
        url: &str,
        token: String,
        nowhere: &str,
        program: bool,
    ) -> Result<Client, Failure> {
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        let nowhere = || Failure::Away(nowhere.to_owned());
        let request = url.into_client_request().map_err(|_| nowhere())?;
        let at = request.uri().authority().ok_or_else(nowhere)?.as_str();
        let pipe = loopback(at).await.map_err(|_| nowhere())?;
        let (socket, _) = tokio_tungstenite::client_async(request, pipe)
            .await
            .map_err(|_| nowhere())?;
        let mut client = Client::over(socket);
        client
            .write(&ClientFrame::Hello {
                protocol: PROTOCOLS.min,
                protocols: Some(PROTOCOLS),
                version: Some(banda_system::version().to_owned()),
                build: banda_kernel::build().map(str::to_owned),
                token,
                // A hand wrote what this sends (ADR 0171, decision 4).
                strict: true,
                pongs: false,
                program,
            })
            .await?;
        client.welcomed(None).await.map(|_| client)
    }

    fn over(socket: Socket) -> Client {
        Client {
            socket,
            next_id: 1,
            fence: None,
            named: None,
            machine: None,
            apps: Vec::new(),
            copy: None,
            here: None,
            version: None,
            door: false,
            installed: None,
        }
    }

    /// This client, whose calls name `copy`, a Copy of their Project: they
    /// act in the Copy's folder.
    pub fn in_copy(mut self, copy: Option<String>) -> Client {
        self.copy = copy;
        self
    }

    /// Connects to another machine's door over `pipe`, and says hello as
    /// the device `kept` names, by the key `sign` signs with (ADR 0124,
    /// decision 3): a device's own, or this machine's host key where it
    /// comes as a guest (ADR 0125). The door
    /// must prove the host key kept, in its challenge and in its welcome,
    /// before and after this device says who it is. `nowhere` says that
    /// no door answers there. Who comes (`Comes`) says how its hello reads,
    /// with the origin a door holds a device paired from the page to, and
    /// what it takes of the door's answer.
    pub(crate) async fn at_door(
        pipe: Box<dyn Pipe>,
        kept: &crate::there::Kept,
        sign: &(dyn Fn(&[u8]) -> Vec<u8> + Sync),
        nowhere: &str,
        comes: Comes,
    ) -> Result<Client, Failure> {
        use banda_kernel::devices::{
            DeviceFrame, DoorFrame, challenge_message, goodbye_message, hello_message,
            welcome_message,
        };
        use base64::Engine as _;
        use base64::engine::general_purpose::URL_SAFE_NO_PAD;
        use ring::rand::SecureRandom;
        use ring::signature::{ED25519, UnparsedPublicKey};
        let strict = comes != Comes::Engine;
        let (signed, origin) = match comes {
            Comes::Device { page } => (true, if page { APP_ORIGIN } else { "" }),
            Comes::Hand | Comes::Engine => (false, ""),
        };
        // No word of that machine's: what a go hears as none, what a Person
        // reads as a refusal.
        let another = || match signed {
            true => Failure::Away(NOT_PROVED.to_owned()),
            false => Failure::Refused(Refusal::forbidden(NOT_PROVED)),
        };
        let host = URL_SAFE_NO_PAD
            .decode(&kept.host_key)
            .map_err(|_| another())?;
        let proves = |message: String, sig: &str| {
            let sig = URL_SAFE_NO_PAD.decode(sig).map_err(|_| another())?;
            UnparsedPublicKey::new(&ED25519, &host)
                .verify(message.as_bytes(), &sig)
                .map_err(|_| another())
        };
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        // The door answers no one's name: any Host serves.
        let mut request = "ws://door/ws"
            .into_client_request()
            .map_err(Failure::broken)?;
        if !origin.is_empty() {
            let origin = origin.parse().map_err(Failure::broken)?;
            request.headers_mut().insert("origin", origin);
        }
        // It breaks off once that machine is gone.
        let pipe = crate::alive::over(pipe);
        let (socket, _) = tokio_tungstenite::client_async(request, pipe)
            .await
            .map_err(|_| Failure::Away(nowhere.to_owned()))?;
        let mut client = Client::over(socket);
        // A door full of connections with no key proved says `busy` before
        // its challenge, signed by no key: a word to come again (#3376).
        let first: Value = client.read().await?;
        if let Ok(EngineFrame::Goodbye { reason, .. }) = EngineFrame::deserialize(&first)
            && reason.code == Code::Busy
        {
            return Err(Failure::Away(BUSY.to_owned()));
        }
        let challenge: DoorFrame = serde_json::from_value(first).map_err(Failure::broken)?;
        let DoorFrame::Challenge {
            nonce: door_nonce,
            host_key,
            time,
            protocol,
            sig,
        } = challenge
        else {
            return Err(Failure::broken("The door did not say its challenge."));
        };
        if host_key != kept.host_key {
            return Err(another());
        }
        proves(
            challenge_message(&door_nonce, &host_key, time, protocol),
            &sig,
        )?;
        // The door says its version only once it welcomes.
        banda_kernel::devices::pick(protocol, None).map_err(Failure::Refused)?;
        let mut mine = [0u8; 32];
        ring::rand::SystemRandom::new()
            .fill(&mut mine)
            .map_err(Failure::broken)?;
        let nonce = URL_SAFE_NO_PAD.encode(mine);
        let said = hello_message(&door_nonce, &host_key, origin, &nonce);
        let hello = DeviceFrame::Hello {
            protocol: PROTOCOLS,
            version: Some(banda_system::version().to_owned()),
            build: banda_kernel::build().map(str::to_owned),
            device: kept.device,
            nonce: nonce.clone(),
            sig: URL_SAFE_NO_PAD.encode(sign(said.as_bytes())),
            strict,
            pongs: signed,
        };
        client.write(&hello).await?;
        // Where `signed`, its goodbye is its own only as the host key
        // signed it over this hello: no pipe on the way says one for it.
        // A door from before 7c43bd48e signs none, so only a device's go
        // asks it (#3045).
        let goodbye = |reason: &Refusal, sig: Option<&str>| {
            sig.is_some_and(|sig| {
                proves(goodbye_message(&door_nonce, origin, &hello, reason), sig).is_ok()
            })
        };
        let proved: Option<&Proves<'_>> = if signed { Some(&goodbye) } else { None };
        match client.welcomed(proved).await? {
            Some(proved) if proved.host_key == kept.host_key => {
                proves(welcome_message(&nonce, proved.device), &proved.sig)?;
                client.door = strict;
                Ok(client)
            }
            _ => Err(another()),
        }
    }

    /// Reads the engine's answer to a hello: its welcome, kept, and who the
    /// two ends proved to be at a door; or its goodbye, as a refusal. At a
    /// door, a goodbye `proved` does not hold, by its signature, is no
    /// word of that machine's (#3045).
    async fn welcomed(
        &mut self,
        proved: Option<&Proves<'_>>,
    ) -> Result<Option<banda_kernel::devices::Proved>, Failure> {
        let client = self;
        match client.read::<EngineFrame>().await? {
            EngineFrame::Welcome {
                fence,
                named,
                machine,
                apps,
                door,
                version,
                ..
            } => {
                client.fence = fence;
                client.named = named;
                client.machine = machine;
                client.apps = apps;
                client.version = version;
                Ok(door)
            }
            EngineFrame::Goodbye { reason, sig } => match proved {
                Some(proved) if !proved(&reason, sig.as_deref()) => {
                    Err(Failure::Away(NOT_PROVED.to_owned()))
                }
                _ => Err(Failure::Refused(reason)),
            },
            _ => Err(Failure::broken("The engine did not say welcome.")),
        }
    }

    /// Whether the fence around the engine's Harnesses holds, as it said
    /// in its welcome.
    pub fn fence(&self) -> Option<&banda_kernel::Fence> {
        self.fence.as_ref()
    }

    /// What the engine said its machine is called and drawn by, as it said
    /// welcome.
    pub fn named(&self) -> Option<&banda_kernel::Named> {
        self.named.as_ref()
    }

    /// The log the engine's machine modules are followed by, as it said
    /// welcome.
    pub fn machine(&self) -> Option<ProjectId> {
        self.machine
    }

    /// The Apps the engine runs, with their versions, as it said welcome;
    /// none from an engine older than the list.
    pub fn apps(&self) -> &[banda_kernel::App] {
        &self.apps
    }

    /// Returns once the engine closed the connection, or it broke.
    pub async fn closed(mut self) {
        while self.read::<EngineFrame>().await.is_ok() {}
    }

    /// Its `pong` to a `ping`: sent whole, then waited for `within`.
    pub async fn ping(&mut self, within: std::time::Duration) -> Pinged {
        let id = self.next_id();
        if self.write(&ClientFrame::Ping { id }).await.is_err() {
            return Pinged::Closed;
        }
        // Any frame, as one this engine does not know may come; an engine
        // from before `ping` answers `result`.
        let pong = async {
            while let Ok(frame) = self.read::<Value>().await {
                if frame["id"] == id && matches!(frame["type"].as_str(), Some("pong" | "result")) {
                    return Pinged::Answered;
                }
            }
            Pinged::Closed
        };
        let pinged = tokio::time::timeout(within, pong).await;
        pinged.unwrap_or(Pinged::Silent)
    }

    fn next_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    async fn write(&mut self, frame: &impl serde::Serialize) -> Result<(), Failure> {
        let text = serde_json::to_string(frame).map_err(Failure::broken)?;
        self.socket
            .send(Message::text(text))
            .await
            .map_err(Failure::broken)
    }

    async fn read<T: serde::de::DeserializeOwned>(&mut self) -> Result<T, Failure> {
        loop {
            match self.socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    return serde_json::from_str(&text).map_err(Failure::broken);
                }
                Some(Ok(Message::Close(_))) | None => {
                    return Err(Failure::broken("The engine closed the connection."));
                }
                Some(Ok(_)) => {}
                Some(Err(error)) => return Err(Failure::broken(error)),
            }
        }
    }

    /// Calls one method. A command runs once per `command`, so a call that
    /// broke off can be repeated safely with the same ID; the failure says
    /// whether it can.
    pub async fn call(
        &mut self,
        method: &str,
        project: Option<ProjectId>,
        command: CommandId,
        params: Value,
    ) -> Result<Value, Failure> {
        self.ask(method, project, command, params)
            .await
            .map_err(|failure| {
                let receipt = crate::methods::keeps_receipt(method, self.installed.as_deref());
                failure.cut_short(method, command, receipt)
            })
    }

    /// Calls one method, and says nothing of how to repeat it.
    pub async fn ask(
        &mut self,
        method: &str,
        project: Option<ProjectId>,
        command: CommandId,
        params: Value,
    ) -> Result<Value, Failure> {
        if self.door
            && let Some(needs) = banda_kernel::methods::needs(banda_network::NEEDS, method, &params)
            && !self.has(needs.needs).await?
        {
            let machine = self
                .named
                .as_ref()
                .map_or("that machine", |named| &named.name);
            let version = self.version.as_deref().unwrap_or("older");
            return Err(Failure::Refused(banda_kernel::methods::wanting(
                needs, machine, version,
            )));
        }
        let id = self.asked(method, project, command, params).await?;
        match self.answered(id).await {
            Err(Failure::Refused(refusal)) => Err(Failure::Refused(self.said(refusal, method))),
            answered => answered,
        }
    }

    /// Whether the engine has `method`, a read that takes nothing: only
    /// an engine without it says it has none (ADR 0183, decision 4).
    async fn has(&mut self, method: &str) -> Result<bool, Failure> {
        let id = self
            .asked(method, None, CommandId::new(), Value::Null)
            .await?;
        match self.answered(id).await {
            Err(Failure::Refused(refusal)) if crate::methods::lacks(&refusal, method) => Ok(false),
            Err(Failure::Refused(_)) | Ok(_) => Ok(true),
            Err(failure) => Err(failure),
        }
    }

    /// The engine's answer to the frame `id`: a call's, or that it took a
    /// stream or a subscription, which it says before the first line.
    pub(crate) async fn answered(&mut self, id: u64) -> Result<Value, Failure> {
        loop {
            if let EngineFrame::Result {
                id: answered,
                ok,
                error,
                ..
            } = self.read::<EngineFrame>().await?
                && answered == id
            {
                return match error {
                    Some(refusal) => Err(Failure::Refused(refusal)),
                    None => Ok(ok.unwrap_or(Value::Null)),
                };
            }
        }
    }

    /// `refusal` of a call of `method` as this banda says it: a call an
    /// engine older than it does not take, and this banda does, says which
    /// Banda to update (ADR 0183, decision 4). A name no Banda takes is
    /// left as it is, for `banda call` to say the names near it.
    fn said(&self, refusal: Refusal, method: &str) -> Refusal {
        self.older("", &refusal, method)
            .map_or(refusal, |older| older.refused)
    }

    /// The engine as one older than this banda, where it refused a call
    /// of `method` as one it does not take and this banda takes it: by
    /// its version and name, and the refusal as this banda says it,
    /// which Banda to update (ADR 0183, decisions 3 and 4). None for any
    /// other refusal. `host_key` is the machine's, where the caller knows
    /// it.
    pub fn older(
        &self,
        host_key: &str,
        refusal: &Refusal,
        method: &str,
    ) -> Option<banda_kernel::Older> {
        let mine = env!("BANDA_VERSION");
        let theirs = self.version.as_deref()?;
        if !self.is_older() || !knows(method, refusal) {
            return None;
        }
        let here = if self.door {
            "that machine"
        } else {
            "this machine"
        };
        let machine = self.named.as_ref().map_or(here, |named| &named.name);
        let words = format!("this banda's {mine}");
        Some(banda_kernel::Older {
            host_key: host_key.to_owned(),
            version: theirs.to_owned(),
            machine: machine.to_owned(),
            refused: banda_kernel::methods::older(refusal.clone(), machine, theirs, &words),
        })
    }

    /// Whether the engine is of a Banda older than this banda, as its
    /// welcome said, or said no version, as one from before it did.
    pub(crate) fn is_older(&self) -> bool {
        (self.version.as_deref())
            .is_none_or(|theirs| banda_updates::feed::is_above(env!("BANDA_VERSION"), theirs))
    }

    /// Its Banda's version, as its welcome said; none from an engine that
    /// said none.
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// Sends one call and waits for nothing: its answer comes as a
    /// [`Client::heard`] `result` of the ID this returns, beside those of
    /// the other calls sent so. The engine answers them as each ends, not
    /// in the order they were sent. [`Client::ask`] drops the answers it
    /// does not wait for, so no call is asked that way while these wait.
    pub async fn asked(
        &mut self,
        method: &str,
        project: Option<ProjectId>,
        command: CommandId,
        params: Value,
    ) -> Result<u64, Failure> {
        let id = self.next_id();
        let frame = ClientFrame::Call {
            id,
            method: method.to_owned(),
            project,
            copy: self.copy_for(method),
            command: Some(command),
            not_after: None,
            carried: None,
            params,
        };
        self.write(&frame).await.map(|()| id)
    }

    /// Brings one command to the engine it speaks to, as one a Project of
    /// this machine delivers to a Project of that one (ADR 0166, decision
    /// 6), and waits for its answer. That engine takes it only from a
    /// machine of the Person's network, and runs it once under its
    /// command, however often it is brought; or one call with none, an
    /// Agent's read of that Project alone.
    pub async fn bring(&mut self, bring: &Bring) -> Result<Value, Failure> {
        let (to, command) = (Some(bring.to), bring.command);
        let params = bring.params.clone();
        (self.carry(&bring.method, to, command, bring.carried, params)).await
    }

    /// Reads at the engine it speaks to, as a Project of this machine
    /// reads every Project of that one (ADR 0166, decision 4): what each
    /// answered.
    pub async fn gather(&mut self, gather: &Gather) -> Result<Value, Failure> {
        let params = gather.params.clone();
        (self.carry(&gather.method, None, None, gather.carried, params)).await
    }

    /// Sends `method` as carried from a Project of this machine, for the
    /// Project `project` and under the command `command` it names, and
    /// waits for its answer.
    async fn carry(
        &mut self,
        method: &str,
        project: Option<ProjectId>,
        command: Option<CommandId>,
        carried: Carried,
        params: Value,
    ) -> Result<Value, Failure> {
        let id = self.next_id();
        let frame = ClientFrame::Call {
            id,
            method: method.to_owned(),
            project,
            copy: None,
            command,
            not_after: None,
            carried: Some(carried),
            params,
        };
        self.write(&frame).await?;
        self.answered(id).await
    }

    /// The Copy a call of `method` names: the one asked for, else the
    /// one this program runs in, for a method that acts in a folder.
    fn copy_for(&self, method: &str) -> Option<String> {
        (self.copy.clone()).or_else(|| {
            self.here
                .clone()
                .filter(|_| banda_kernel::takes_copy(method))
        })
    }

    /// Follows `project`'s events after `after`, beside what else this
    /// client follows: they come as [`Client::heard`] frames of the
    /// subscription this returns. A refusal comes as a `result` of it.
    /// With `view`, its caller reads what it follows again on a `resync`,
    /// which the engine sends rather than every event far behind (#4826).
    pub async fn subscribe(
        &mut self,
        project: ProjectId,
        after: i64,
        filter: EventFilter,
        view: bool,
    ) -> Result<u64, Failure> {
        let id = self.next_id();
        let frame = ClientFrame::Subscribe {
            id,
            project,
            after,
            filter,
            view,
            // It decodes each frame strictly: it is told no `passed`.
            passed: false,
        };
        self.write(&frame).await.map(|()| id)
    }

    /// Stops a subscription or a stream.
    pub async fn unsubscribe(&mut self, subscription: u64) -> Result<(), Failure> {
        let id = self.next_id();
        let frame = ClientFrame::Unsubscribe { id, subscription };
        self.write(&frame).await
    }

    /// Hears one of this machine's streams, such as `machine.named`, beside
    /// what else this client follows: its pieces come as [`Client::heard`]
    /// frames of the stream this returns.
    pub async fn stream(&mut self, method: &str) -> Result<u64, Failure> {
        self.stream_with(method, Value::Null).await
    }

    /// Hears the machine's stream `method`, asked with `params`.
    pub async fn stream_with(&mut self, method: &str, params: Value) -> Result<u64, Failure> {
        self.stream_in(method, None, params).await
    }

    /// Hears the stream `method` of `project`, or of the machine.
    async fn stream_in(
        &mut self,
        method: &str,
        project: Option<ProjectId>,
        params: Value,
    ) -> Result<u64, Failure> {
        let id = self.next_id();
        let frame = ClientFrame::Stream {
            id,
            project,
            copy: project.and_then(|_| self.copy_for(method)),
            method: method.to_owned(),
            params,
            again: false,
        };
        self.write(&frame).await.map(|()| id)
    }

    /// The next frame the engine sends; an error once it closed the
    /// connection. One a caller stops waiting for is not lost.
    pub async fn heard(&mut self) -> Result<EngineFrame, Failure> {
        self.read::<EngineFrame>().await
    }

    /// The next frame, or none once `until` says the wait is over.
    async fn next(&mut self, until: &Until) -> Result<Option<EngineFrame>, Failure> {
        if until.count == Some(0) {
            return Ok(None);
        }
        let Some(by) = until.by else {
            return self.read::<EngineFrame>().await.map(Some);
        };
        match tokio::time::timeout_at(by, self.read::<EngineFrame>()).await {
            Ok(frame) => frame.map(Some),
            Err(_) => Ok(None),
        }
    }

    /// Hands each piece of the stream `method`, asked with `params` in
    /// `project`, to `each`, until the stream ends or `until` says so.
    pub async fn hear(
        &mut self,
        method: &str,
        project: Option<ProjectId>,
        params: Value,
        mut until: Until,
        mut each: impl FnMut(&Value),
    ) -> Result<(), Failure> {
        let id = self.stream_in(method, project, params).await?;
        self.answered(id).await?;
        until.waits();
        while let Some(frame) = self.next(&until).await? {
            match frame {
                EngineFrame::Piece { stream, data } if stream == id => {
                    each(&data);
                    until.took();
                }
                EngineFrame::Ended { stream } if stream == id => break,
                EngineFrame::Result {
                    id: of,
                    error: Some(refusal),
                    ..
                } if of == id => {
                    let installed = self.installed.as_deref();
                    let cut = crate::methods::cut_off(method, refusal, installed);
                    return Err(Failure::Refused(cut));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Hands each event of `project` after `after` to `each`, until the
    /// engine closes the connection or `until` says so.
    pub async fn follow(
        &mut self,
        project: ProjectId,
        after: i64,
        filter: EventFilter,
        mut until: Until,
        mut each: impl FnMut(&Event),
    ) -> Result<(), Failure> {
        // It has the events alone: it hears each of them.
        let id = self.subscribe(project, after, filter, false).await?;
        self.answered(id).await?;
        until.waits();
        let mut last = after;
        while let Some(frame) = self.next(&until).await? {
            match frame {
                EngineFrame::Event { event, .. } => {
                    last = event.seq;
                    each(&event);
                    until.took();
                }
                EngineFrame::Resync { .. } => {
                    return Err(Failure::broken(format!(
                        "The engine could not go on. Follow again with --after {last}; if that \
                         ends so too, the Project has another log, as from a backup: --after 0."
                    )));
                }
                EngineFrame::Result {
                    id: of,
                    error: Some(refusal),
                    ..
                } if of == id => return Err(Failure::Refused(refusal)),
                _ => {}
            }
        }
        Ok(())
    }
}

/// When `banda follow` and a stream of `banda call` end, though more may
/// come: after so many lines, or once none came for so long. With
/// neither, never.
#[derive(clap::Args, Clone, Copy, Debug, Default)]
pub struct Until {
    /// Ends after so many lines.
    #[arg(long, value_name = "LINES")]
    count: Option<u64>,
    /// Ends once no line came for so many seconds: `--until-idle=0.5`.
    /// One second when none is given.
    #[arg(
        long = "until-idle",
        value_name = "SECONDS",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "1",
        value_parser = seconds
    )]
    idle: Option<std::time::Duration>,
    /// By when the next line comes, counted from the last one given, not
    /// from any frame. A wait too long for the clock has no end.
    #[arg(skip)]
    by: Option<tokio::time::Instant>,
}

impl Until {
    /// Whether any end was asked for.
    pub fn is_asked(&self) -> bool {
        self.count.is_some() || self.idle.is_some()
    }

    fn waits(&mut self) {
        let now = tokio::time::Instant::now();
        self.by = self.idle.and_then(|idle| now.checked_add(idle));
    }

    fn took(&mut self) {
        self.count = self.count.map(|left| left.saturating_sub(1));
        self.waits();
    }
}

/// Whether this banda takes what an engine refused as one it does not take
/// (ADR 0183, decision 4): the method, where the engine said it has none;
/// else each parameter it named, by the first of its names.
fn knows(method: &str, refusal: &Refusal) -> bool {
    let known = crate::methods::known(None);
    let Some(known) = known.iter().find(|known| known.method == method) else {
        return false;
    };
    if crate::methods::lacks(refusal, method) {
        return true;
    }
    let (Some(unknown), Some(takes)) = (&refusal.unknown, known.takes()) else {
        return false;
    };
    let fields = takes["properties"].as_object();
    let first = |name: &str| name.split('.').next().unwrap_or(name).to_owned();
    fields.is_some_and(|fields| {
        unknown
            .split(", ")
            .all(|name| fields.contains_key(&first(name)))
    })
}

/// A count of seconds, as `--until-idle` takes it.
fn seconds(said: &str) -> Result<std::time::Duration, String> {
    let seconds = said.parse().ok();
    seconds
        .and_then(|seconds| std::time::Duration::try_from_secs_f64(seconds).ok())
        .ok_or_else(|| format!("{said:?} is no count of seconds, as 2 or 0.5"))
}

/// The Copy of its Project this program runs in, under a pass that
/// says which Project (`BANDA_PROJECT`, as a Harness's shells have).
fn here(places: &Places) -> Option<String> {
    let project = std::env::var(banda_kernel::PROJECT_VARIABLE).ok()?;
    let folder = std::env::current_dir().ok()?;
    banda_kernel::copy_at(&places.root, project.parse().ok()?, &folder)
}

#[cfg(test)]
mod tests {
    use super::{BUSY, Client, Comes, NOT_PROVED, knows};
    use crate::Failure;
    use crate::there::Kept;
    use banda_kernel::api::APP_ORIGIN;
    use banda_kernel::api::EngineFrame;
    use banda_kernel::devices::{
        DeviceFrame, DoorFrame, PROTOCOLS, challenge_message, goodbye_message,
    };
    use banda_kernel::methods::none;
    use banda_kernel::{Code, DeviceId, Refusal};
    use banda_network::{PINGS_EVERY, Pinged};
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use futures::{SinkExt, StreamExt};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::time::Duration;
    use tokio_tungstenite::tungstenite::Message;

    /// A door that proves its host key, then says goodbye `revoked`,
    /// signed by it where `signs`; and what a device's go hears of it.
    async fn goodbye(signs: bool, comes: Comes) -> Failure {
        goodbye_of(Code::Revoked, signs, comes).await
    }

    /// [`goodbye`], for the reason `code`.
    async fn goodbye_of(code: Code, signs: bool, comes: Comes) -> Failure {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let host = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let host_key = URL_SAFE_NO_PAD.encode(host.public_key().as_ref());
        let (mine, theirs) = tokio::io::duplex(1 << 16);
        let said = host_key.clone();
        tokio::spawn(async move {
            let mut door = tokio_tungstenite::accept_async(theirs).await.unwrap();
            let nonce = "door-nonce".to_owned();
            let message = challenge_message(&nonce, &said, 1, PROTOCOLS);
            let challenge = DoorFrame::Challenge {
                nonce: nonce.clone(),
                host_key: said.clone(),
                time: 1,
                protocol: PROTOCOLS,
                sig: URL_SAFE_NO_PAD.encode(host.sign(message.as_bytes()).as_ref()),
            };
            let text = serde_json::to_string(&challenge).unwrap();
            door.send(Message::text(text)).await.unwrap();
            let Some(Ok(Message::Text(hello))) = door.next().await else {
                panic!("no hello")
            };
            let hello: DeviceFrame = serde_json::from_str(&hello).unwrap();
            let reason = Refusal::new(code, "This device was removed from this machine.");
            let message = goodbye_message(&nonce, "app://banda", &hello, &reason);
            let sig = signs.then(|| URL_SAFE_NO_PAD.encode(host.sign(message.as_bytes()).as_ref()));
            let goodbye = EngineFrame::Goodbye { reason, sig };
            let text = serde_json::to_string(&goodbye).unwrap();
            door.send(Message::text(text)).await.unwrap();
        });
        let kept = crate::there::Kept {
            host_key,
            device: DeviceId::new(),
        };
        let sign = |_: &[u8]| vec![7; 64];
        let at = Client::at_door(Box::new(mine), &kept, &sign, "none", comes);
        match at.await {
            Ok(_) => panic!("welcomed"),
            Err(failure) => failure,
        }
    }

    /// A goodbye is that machine's word only as its host key signed it
    /// over the hello it answers: no pipe on the way says one (#3045).
    #[tokio::test]
    async fn a_goodbye_the_host_key_did_not_sign_is_no_word_of_that_machine_s() {
        let Failure::Refused(signed) = goodbye(true, Comes::Device { page: true }).await else {
            panic!("not refused")
        };
        assert_eq!(signed.code, Code::Revoked);
        let Failure::Away(unsigned) = goodbye(false, Comes::Device { page: true }).await else {
            panic!("not away")
        };
        assert_eq!(unsigned, NOT_PROVED);
        // Who does not ask it hears the door's words, as a door from
        // before 7c43bd48e signs none.
        let Failure::Refused(said) = goodbye(false, Comes::Hand).await else {
            panic!("not refused")
        };
        assert_eq!(said.code, Code::Revoked);
    }

    /// A newer door's goodbye, with a code this build does not know, is
    /// still that machine's word: its signature is over the code as the
    /// door said it (#3588).
    #[tokio::test]
    async fn a_signed_goodbye_with_a_code_not_known_here_is_that_machine_s() {
        let code = Code::Unknown("asleep".to_owned());
        let Failure::Refused(said) =
            goodbye_of(code.clone(), true, Comes::Device { page: true }).await
        else {
            panic!("not refused")
        };
        assert_eq!(said.code, code);
    }

    /// A door full of connections that proved no key says `busy` before
    /// its challenge: whoever comes hears to come again, and no refusal
    /// of that machine's (#3376).
    #[tokio::test]
    async fn a_door_that_is_busy_before_its_challenge_is_away_for_now() {
        for comes in [Comes::Device { page: true }, Comes::Hand] {
            let (mine, theirs) = tokio::io::duplex(1 << 16);
            tokio::spawn(async move {
                let mut door = tokio_tungstenite::accept_async(theirs).await.unwrap();
                let reason = Refusal::new(Code::Busy, "Try again in a moment.");
                let goodbye = EngineFrame::Goodbye { reason, sig: None };
                let text = serde_json::to_string(&goodbye).unwrap();
                door.send(Message::text(text)).await.unwrap();
            });
            let kept = crate::there::Kept {
                host_key: URL_SAFE_NO_PAD.encode([1; 32]),
                device: DeviceId::new(),
            };
            let sign = |_: &[u8]| vec![7; 64];
            let at = Client::at_door(Box::new(mine), &kept, &sign, "none", comes).await;
            let Err(Failure::Away(said)) = at else {
                panic!("not away")
            };
            assert_eq!(said, BUSY);
        }
    }

    /// A session as `comes`, at `door`'s machine, as a device of its own:
    /// paired from the window's page for a device's go, else as a program.
    async fn session(door: &crate::peers::tests::Machine, comes: Comes) -> Client {
        session_by(door, comes, tokio::io::duplex(1 << 16)).await
    }

    /// [`session`], by the two ends of a way, this one's and the door's.
    async fn session_by(
        door: &crate::peers::tests::Machine,
        comes: Comes,
        (here, there): (tokio::io::DuplexStream, tokio::io::DuplexStream),
    ) -> Client {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let mine = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let origin = (comes == Comes::Device { page: true }).then_some(APP_ORIGIN);
        let add = serde_json::json!({
            "key": URL_SAFE_NO_PAD.encode(mine.public_key().as_ref()),
            "name": "window", "kind": "desktop", "origin": origin,
        });
        let added = door.call("network.add", add).await;
        let kept = Kept {
            host_key: door.paired.host_key_text(),
            device: serde_json::from_value(added["id"].clone()).unwrap(),
        };
        door.door.send((Box::new(there), None)).await.unwrap();
        let sign = |said: &[u8]| mine.sign(said).as_ref().to_vec();
        let Ok(client) = Client::at_door(Box::new(here), &kept, &sign, "none", comes).await else {
            panic!("not welcomed")
        };
        client
    }

    /// A device's go, the hold's, says it answers pings: kept while it
    /// pings as the hold does, past the minute a session may be silent,
    /// and ended at the door once it says nothing for that minute. This
    /// engine's own, which reads only while it asks, is kept however long
    /// it says nothing (#3382).
    #[tokio::test]
    async fn a_device_s_go_that_goes_silent_is_ended_at_the_door_and_an_engine_s_idle_one_is_not() {
        let door = crate::peers::tests::machine(banda_kernel::PersonId::new()).await;
        let mut held = session(&door, Comes::Device { page: true }).await;
        let mut engine = session(&door, Comes::Engine).await;
        let minute = Duration::from_secs(61);
        tokio::time::pause();
        let until = tokio::time::Instant::now() + minute;
        while tokio::time::Instant::now() < until {
            tokio::time::sleep(PINGS_EVERY).await;
            let pinged = held.ping(PINGS_EVERY).await;
            assert_eq!(pinged, Pinged::Answered, "kept while it pings");
        }
        tokio::time::sleep(minute).await;
        assert_ne!(
            held.ping(PINGS_EVERY).await,
            Pinged::Answered,
            "ended once silent"
        );
        assert_eq!(
            engine.ping(PINGS_EVERY).await,
            Pinged::Answered,
            "an idle engine's is kept"
        );
    }

    /// An answer of another machine is awaited while its door pings, as it
    /// does well within the silence this takes; and not once that machine
    /// is gone with no end of the connection (#3768).
    #[tokio::test]
    async fn another_machine_s_answer_is_awaited_only_while_its_door_is_heard() {
        let door = crate::peers::tests::machine(banda_kernel::PersonId::new()).await;
        // The way between, which a machine asleep carries nothing over.
        let (here, mut near) = tokio::io::duplex(1 << 16);
        let (mut far, there) = tokio::io::duplex(1 << 16);
        let (sleeps, mut asleep) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(async move {
            tokio::select! {
                _ = tokio::io::copy_bidirectional(&mut near, &mut far) => {}
                _ = &mut asleep => std::future::pending().await,
            }
        });
        let mut engine = session_by(&door, Comes::Engine, (here, there)).await;
        tokio::time::pause();
        let hour = Duration::from_secs(60 * 60);
        // An answer that does not come, of a call never made.
        let awaited = tokio::time::timeout(hour, engine.answered(99)).await;
        assert!(awaited.is_err(), "it went on while the door pinged");
        sleeps.send(()).unwrap();
        let ended = tokio::time::timeout(hour, engine.answered(99)).await;
        assert!(matches!(ended, Ok(Err(Failure::Broken(_)))), "it ended");
    }

    /// Only what this banda takes is said to want a newer Banda: a name
    /// mistyped is no method of any, and stays the engine's (ADR 0183,
    /// decision 4).
    #[test]
    fn only_a_method_or_a_parameter_this_banda_takes_wants_a_newer_banda() {
        assert!(knows("agents.tasks", &none("agents.tasks")));
        assert!(!knows("agnets.tasks", &none("agnets.tasks")));
        let param = |name: &str| Refusal::invalid("It takes no such.").unknown(name);
        assert!(knows("network.invite", &param("role")));
        assert!(knows("network.invite", &param("role, name")));
        assert!(!knows("network.invite", &param("rle")));
        assert!(!knows(
            "network.invite",
            &Refusal::invalid("Something else.")
        ));
    }
}
