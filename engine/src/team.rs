//! The road by which this engine comes to the door of a team's machine
//! where the Person is a member (#2867; `banda_network::carry`): at its
//! door on the tailnet where main said the window reached it there, by
//! TLS with the system's certificates, else over the pipe the network
//! module opens on the connection the window dialled through its relay;
//! as the device the window is there, by its key. The door must prove
//! the host key it was dialled by, or nothing is said to it.

use crate::Failure;
use crate::client::{Client, Pipe};
use crate::there::Kept;
use banda_kernel::api::APP_ORIGIN;
use banda_kernel::{CommandId, Refusal};
use banda_network::Signer;
use banda_network::carry::Welcomed;
use serde_json::Value;

/// The doors of the team machines the window dialled.
pub struct TeamDoors;

#[async_trait::async_trait]
impl banda_network::carry::TeamDoors for TeamDoors {
    async fn tailnet(&self, door: &str) -> Option<Box<dyn banda_kernel::devices::Pipe>> {
        // The go bounds the door on the tailnet, from the connection to
        // its answer.
        Some(Box::new(crate::reach::tailnet(door).await?))
    }

    async fn hello(
        &self,
        host_key: &str,
        device: banda_kernel::DeviceId,
        pipe: Box<dyn banda_kernel::devices::Pipe>,
        sign: Signer,
    ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
        // The kernel's pipe, as the client takes one.
        let pipe: Box<dyn Pipe> = Box::new(pipe);
        let kept = Kept {
            host_key: host_key.to_owned(),
            device,
            door: 0,
        };
        // The window's device was paired from its page, which the door
        // holds it to: its hello says the app's origin, as the page's
        // does, never the caller's.
        let at = Client::at_door(
            pipe,
            &kept,
            &*sign,
            APP_ORIGIN,
            "No door answers there.",
            true,
            true,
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

/// A team machine's door that said welcome to the window's device.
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
}
