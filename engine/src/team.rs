//! The road by which this engine comes to the door of a team's machine
//! where the Person is a member (#2867; `banda_network::carry`): over the
//! pipe the network module opens on the connection the window dialled,
//! as the device the window is there, by its key. The door must prove
//! the host key it was dialled by, or nothing is said to it.

use crate::Failure;
use crate::client::{Client, Pipe};
use crate::there::Kept;
use banda_kernel::api::APP_ORIGIN;
use banda_kernel::{CommandId, Refusal};
use banda_network::{Signer, TeamDoor};
use serde_json::Value;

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
}
