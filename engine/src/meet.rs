//! The road by which this machine meets the other machines of its
//! network (ADR 0164, decision 6; `banda_network::meeting`): the network
//! module's one go, as this machine ([`Paired::as_machine`]), to the doors
//! each says in the network's log, then its key at the relay. It comes
//! in by this machine's host key, as the device that key makes it, and
//! the door must prove the host key the log names, or nothing is said
//! to it.

use crate::Failure;
use crate::client::Client;
use banda_kernel::{CommandId, DeviceId, Kernel, Refusal};
use banda_network::{Member, Paired};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

/// How long a machine has to answer what it was asked, a whole log
/// either way, or one command a Project delivers there (`peers.rs`):
/// less than it lets a machine of the network stay.
pub(crate) const ANSWERING: Duration = Duration::from_secs(30);

/// A session at the doors of `other`, a machine of the network, as this
/// machine: by its host key, as the device that key makes it, and only
/// where the door proves the host key the log names. Else what a door
/// refused it with, or none where no door answered: the network says it
/// not met then, and as they meet again each says so, so what did not
/// reach it meanwhile, as an Arc's wake, is caught up (#3170). `kernel`
/// hears the version it says as it welcomes this one, which wakes what
/// was held for it (ADR 0183, decision 5).
pub async fn at_member(
    paired: &Paired,
    kernel: &Kernel,
    other: &Member,
) -> Result<Client, Option<Refusal>> {
    let device = DeviceId::of_machine(&paired.host_key_text());
    let hello = crate::hello::at(paired, &other.host_key, device, &other.doors, None).await;
    let client = hello.map_err(|gone| {
        paired.away(other);
        gone.refusal().ok()
    })?;
    if let Some(version) = client.version() {
        kernel.machine_said(&other.host_key, version).await;
    }
    Ok(client)
}

/// The doors of the network's machines, come to as this machine; and the
/// kernel, told which machines are in the network, for what it holds for
/// one (ADR 0183, decision 5).
pub struct Doors(pub Paired, pub Arc<Kernel>);

#[async_trait::async_trait]
impl banda_network::meeting::Doors for Doors {
    async fn ask(&self, other: &Member, method: &str, params: Value) -> Result<Value, Refusal> {
        let away = || Refusal::app_unavailable("None of that machine's doors answers now.");
        let mut client = (at_member(&self.0, &self.1, other).await)
            .map_err(|refused| refused.unwrap_or_else(away))?;
        let asked = client.ask(method, None, CommandId::new(), params);
        match tokio::time::timeout(ANSWERING, asked).await {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(Failure::Refused(refusal))) => Err(refusal),
            Ok(Err(_)) | Err(_) => Err(away()),
        }
    }

    async fn others_are(&self, others: &[String]) {
        self.1.others_are(others).await;
    }
}
