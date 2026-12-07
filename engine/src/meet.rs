//! The road by which this machine meets the other machines of its
//! network (ADR 0164, decision 6; `banda_devices::meeting`): the doors
//! each says in the network's log, on the tailnet, with TLS by the
//! system's certificates, as a Task's move goes (`reach.rs`). It comes
//! in by this machine's host key, as the device that key makes it, and
//! the door must prove the host key the log names, or nothing is said
//! to it.

use crate::Failure;
use crate::there::Kept;
use banda_devices::{Member, Paired};
use banda_kernel::{CommandId, DeviceId, Refusal};
use serde_json::Value;
use std::time::Duration;

/// How long a machine has to answer what it was asked, a whole log
/// either way: less than it lets a machine of the network stay.
const ANSWERING: Duration = Duration::from_secs(30);

/// The doors of the network's machines, come to as this machine.
pub struct Doors(pub Paired);

#[async_trait::async_trait]
impl banda_devices::meeting::Doors for Doors {
    async fn ask(&self, other: &Member, method: &str, params: Value) -> Result<Value, Refusal> {
        let away = || Refusal::app_unavailable("None of that machine's doors answers now.");
        let kept = Kept {
            host_key: other.host_key.clone(),
            device: DeviceId::of_machine(&self.0.host_key_text()),
            door: 0,
        };
        let mut client = (crate::reach::at_doors(&self.0, &other.doors, &kept).await)
            .map_err(|refused| refused.unwrap_or_else(away))?;
        let asked = client.ask(method, None, CommandId::new(), params);
        match tokio::time::timeout(ANSWERING, asked).await {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(Failure::Refused(refusal))) => Err(refusal),
            Ok(Err(_)) | Err(_) => Err(away()),
        }
    }
}
