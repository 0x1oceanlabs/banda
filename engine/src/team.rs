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
use banda_network::{Signer, TeamDoor};
use serde_json::Value;

/// How long a door on the tailnet has to take a connection.
const CONNECTING: std::time::Duration = std::time::Duration::from_secs(10);

/// The doors of the team machines the window dialled.
pub struct TeamDoors;

#[async_trait::async_trait]
impl banda_network::carry::TeamDoors for TeamDoors {
    async fn ask(
        &self,
        door: &TeamDoor,
        pipe: Box<dyn banda_kernel::devices::Pipe>,
        sign: Signer,
        method: &str,
        params: Value,
    ) -> Result<Value, Option<Refusal>> {
        let refused = |failure| match failure {
            Failure::Refused(refusal) => Some(refusal),
            _ => None,
        };
        // The kernel's pipe, as the client takes one.
        let pipe: Box<dyn Pipe> = Box::new(pipe);
        let kept = Kept {
            host_key: door.host_key.clone(),
            device: door.device,
            door: 0,
        };
        // The window's device was paired from its page, which the door
        // holds it to: its hello says the app's origin, as the page's does.
        let at = Client::at_door(pipe, &kept, &*sign, APP_ORIGIN, "No door answers there.");
        let mut client = at.await.map_err(refused)?;
        let asked = client.ask(method, None, CommandId::new(), params);
        asked.await.map_err(refused)
    }

    async fn tailnet(&self, door: &str) -> Option<Box<dyn banda_kernel::devices::Pipe>> {
        let (name, port) = banda_network::door_at(door)?;
        let connecting = crate::reach::tls(name, port);
        let pipe = tokio::time::timeout(CONNECTING, connecting)
            .await
            .ok()?
            .ok()?;
        Some(Box::new(pipe))
    }
}
