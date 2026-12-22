//! A client's hello at a machine's door. The same proof holds a
//! device's session to that door from its challenge to its goodbye.

use super::{Client, Pipe};
use crate::Failure;
use banda_kernel::api::{APP_ORIGIN, EngineFrame};
use banda_kernel::devices::PROTOCOLS;
use banda_kernel::{Code, Refusal};
use futures::FutureExt;
use serde::Deserialize;
use serde_json::Value;

/// Whether a door's goodbye, its reason and its signature, is that
/// machine's own.
pub(super) type Proves = dyn Fn(&Refusal, Option<&str>) -> bool + Send + Sync;

/// What a door that does not prove the host key a device paired with is
/// refused by, here and not by it: no word of that machine's.
pub(super) const NOT_PROVED: &str = "The door there does not prove the host key this device \
     paired with. Nothing was said to it. If Banda was set up anew there, pair again: banda pair \
     <machine>";

/// What a door that holds as many connections as it may, before their
/// keys are proved, says to one more (#3376).
pub(super) const BUSY: &str = "That machine has too many connections that have not said who they are yet: \
     try again in a moment.";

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
        let another = move || match signed {
            true => Failure::Away(NOT_PROVED.to_owned()),
            false => Failure::Refused(Refusal::forbidden(NOT_PROVED)),
        };
        let host: [u8; 32] = URL_SAFE_NO_PAD
            .decode(&kept.host_key)
            .map_err(|_| another())?
            .try_into()
            .map_err(|_| another())?;
        let proves = move |message: String, sig: &str| {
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
        if signed {
            client.goodbye = Some(Box::new(move |reason, sig| {
                sig.is_some_and(|sig| {
                    proves(goodbye_message(&door_nonce, origin, &hello, reason), sig).is_ok()
                })
            }));
        }
        match client.welcomed().await? {
            Some(proved) if proved.host_key == kept.host_key => {
                proves(welcome_message(&nonce, proved.device), &proved.sig)?;
                client.door = strict;
                Ok(client)
            }
            _ => Err(another()),
        }
    }

    /// Whether a call or ping heard the door revoke this session.
    pub(crate) fn revoked(&self) -> Option<Refusal> {
        self.revoked.clone()
    }

    /// A door can send its goodbye and close before the call writes.
    /// Take a goodbye waiting there, without waiting on a broken pipe.
    pub(crate) fn interrupted(&mut self) -> Option<Refusal> {
        if self.revoked.is_none()
            && self.goodbye.is_some()
            && let Some(Ok(EngineFrame::Goodbye { reason, sig })) = self.read().now_or_never()
        {
            self.heard_goodbye(reason, sig);
        }
        self.revoked()
    }

    /// Only the door can revoke a held session, by signing this hello.
    pub(super) fn heard_goodbye(&mut self, reason: Refusal, sig: Option<String>) {
        if reason.code == Code::Revoked
            && self
                .goodbye
                .as_ref()
                .is_some_and(|proved| proved(&reason, sig.as_deref()))
        {
            self.revoked = Some(reason);
        }
    }
}
