//! The one hello this engine lends the network module
//! (`banda_network::Hello`), by which it comes to another machine's door
//! (#3045): at its door on the tailnet, by TLS with the system's
//! certificates, else over a pipe the network module opens through a
//! relay. A device comes as the window's page does, by its key, with the
//! app's origin: to a team's machine, for the Person's Quiet, or as the
//! window's go. This machine comes by its host key, to the machines of its
//! network and to a Task's move. The door must prove the host key it was
//! dialled by, and sign its goodbye by it, or nothing is said to it.

use crate::Failure;
use crate::client::{Client, Pipe};
use crate::there::Kept;
use banda_kernel::api::APP_ORIGIN;
use banda_kernel::{CommandId, DeviceId, Refusal};
use banda_network::{Coming, Gone, Paired, Pinged, Welcomed};
use serde_json::Value;

/// The hello this engine lends at other machines' doors.
pub struct Lent;

#[async_trait::async_trait]
impl banda_network::Hello for Lent {
    async fn tailnet(&self, door: &str) -> Option<Box<dyn banda_kernel::devices::Pipe>> {
        // The go bounds the door on the tailnet, from the connection to
        // its answer.
        Some(Box::new(crate::reach::tailnet(door).await?))
    }

    async fn hello(
        &self,
        pipe: Box<dyn banda_kernel::devices::Pipe>,
        host_key: &str,
        coming: Coming,
    ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
        // The kernel's pipe, as the client takes one.
        let pipe: Box<dyn Pipe> = Box::new(pipe);
        let kept = Kept {
            host_key: host_key.to_owned(),
            device: coming.device,
            door: 0,
        };
        // A device paired from the window's page is held to it by the
        // door: its hello says the app's origin, as the page's does, never
        // the caller's. This machine's says none.
        let origin = if coming.page { APP_ORIGIN } else { "" };
        let at = Client::at_door(
            pipe,
            &kept,
            &*coming.sign,
            origin,
            "No door answers there.",
            coming.page,
            // A goodbye is that machine's own only signed, for a device's
            // go, which keeps it. An engine before 7c43bd48e, as Stable
            // 0.2697's, signs none: this machine's go, which keeps none,
            // takes its words as they are, as before (#3045).
            coming.page,
        );
        match tokio::time::timeout(crate::reach::CONNECTING, at).await {
            Ok(Ok(client)) => Ok(Box::new(Door(client))),
            // A door that proved no host key, or signed no goodbye, said
            // nothing of that machine's: its failure is no refusal.
            Ok(Err(Failure::Refused(refusal))) => Err(Some(refusal)),
            Ok(Err(_)) | Err(_) => Err(None),
        }
    }
}

/// This machine's go to the machine of `host_key`, as `device`, by the
/// network module's one go: the session this engine's hello made there,
/// or why none.
pub(crate) async fn at(
    paired: &Paired,
    host_key: &str,
    device: DeviceId,
    doors: &[String],
) -> Result<Client, Gone> {
    let welcomed = paired.as_machine(host_key, device, doors).await?;
    client(welcomed).map_err(Gone::Refused)
}

/// The session this engine's hello made, back from what it answered: an
/// internal refusal for another's, which this engine lends none of.
fn client(welcomed: Box<dyn Welcomed>) -> Result<Client, Refusal> {
    let door = (welcomed as Box<dyn std::any::Any>).downcast::<Door>();
    door.map(|door| door.0).map_err(|_| Refusal::internal())
}

/// A machine's door that said welcome.
struct Door(Client);

#[async_trait::async_trait]
impl Welcomed for Door {
    async fn ask(&mut self, method: &str, params: Value) -> Result<Value, Option<Refusal>> {
        let asked = self.0.ask(method, None, CommandId::new(), params);
        asked.await.map_err(|failure| match failure {
            Failure::Refused(refusal) => Some(refusal),
            _ => None,
        })
    }

    async fn ping(&mut self, within: std::time::Duration) -> Pinged {
        match self.0.ping(within).await {
            Ok(true) => Pinged::Answered,
            Ok(false) => Pinged::Silent,
            Err(_) => Pinged::Closed,
        }
    }
}
