//! The one hello this engine lends the network module
//! (`banda_network::Hello`), by which it comes to another machine's door
//! (#3045): at its door on the tailnet, by TLS with the system's
//! certificates, else over a pipe the network module opens through a
//! relay or by ssh. A device comes as the window's page does, by its key, with the
//! app's origin: to a team's machine, for the Person's Quiet, or as the
//! window's go. This machine comes by its host key, to the machines of its
//! network and to a Task's move. The door must prove the host key it was
//! dialled by, and sign its goodbye by it, or nothing is said to it.

use crate::Failure;
use crate::client::{Client, Comes, Pipe};
use crate::there::Kept;
use banda_kernel::{CommandId, DeviceId, Refusal};
use banda_network::ssh::BySsh;
use banda_network::{ComesAs, Coming, Gone, Paired, Pinged, Welcomed};
use serde_json::Value;

/// The hello this engine lends at other machines' doors.
pub struct Lent;

#[async_trait::async_trait]
impl banda_network::Hello for Lent {
    async fn tailnet(&self, door: &str) -> Option<Box<dyn Pipe>> {
        // The go bounds the door on the tailnet, from the connection to
        // its answer.
        crate::reach::tailnet(door).await
    }

    async fn line(&self, at: &str) -> Option<Box<dyn Pipe>> {
        crate::client::loopback(at).await.ok()
    }

    async fn hello(
        &self,
        pipe: Box<dyn Pipe>,
        host_key: &str,
        coming: Coming,
    ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
        let kept = Kept {
            host_key: host_key.to_owned(),
            device: coming.device,
        };
        // A device paired from the window's page comes as it, and the
        // Person's `banda` CLI as it from no page; this machine, by its
        // host key, as an engine. An engine before 7c43bd48e, as Stable
        // 0.2697's, signs no goodbye: this machine's go, which keeps none,
        // takes its words as they are (#3045).
        let comes = match coming.comes {
            ComesAs::Page => Comes::Device { page: true },
            ComesAs::Cli => Comes::Device { page: false },
            ComesAs::Machine => Comes::Engine,
        };
        let at = Client::at_door(pipe, &kept, &*coming.sign, "No door answers there.", comes);
        match at.await {
            Ok(client) => Ok(Box::new(Door(client))),
            // A door that proved no host key, or signed no goodbye, said
            // nothing of that machine's: its failure is no refusal.
            Err(Failure::Refused(refusal)) => Err(Some(refusal)),
            Err(_) => Err(None),
        }
    }
}

/// This machine's go to the machine of `host_key`, as `device`, by the
/// network module's one go, by `ssh` too where it has one: the session
/// this engine's hello made there, or why none.
pub(crate) async fn at(
    paired: &Paired,
    host_key: &str,
    device: DeviceId,
    doors: &[String],
    ssh: Option<&BySsh>,
) -> Result<Client, Gone> {
    let welcomed = paired.as_machine(host_key, device, doors, ssh).await?;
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
            _ => self.0.interrupted(),
        })
    }

    async fn ping(&mut self, within: std::time::Duration) -> Pinged {
        self.0.ping(within).await
    }

    fn revoked(&self) -> Option<Refusal> {
        self.0.revoked()
    }
}

#[cfg(test)]
mod tests {
    use super::{Comes, Door, Welcomed};
    use crate::client::tests::session_by;
    use banda_kernel::{Code, PersonId};
    use serde_json::json;
    use tokio::io::{AsyncReadExt, copy, copy_bidirectional, duplex};

    /// A team machine can remove this device while a carry is on the
    /// way. The call hears the door's refusal even without a later ping.
    #[tokio::test]
    async fn a_carry_hears_a_signed_removal_while_it_waits() {
        for (removed, waiting) in [(true, true), (true, false), (false, true), (false, false)] {
            let machine = crate::peers::tests::machine(PersonId::new()).await;
            let (here, mut near) = duplex(1 << 16);
            let (mut far, there) = duplex(1 << 16);
            let session = session_by(&machine, Comes::Device { page: true }, (here, there));
            let mut door = tokio::select! {
                client = session => Door(client),
                _ = copy_bidirectional(&mut near, &mut far) => panic!("no welcome"),
            };
            // End the session before the call writes or while it is
            // waiting. Only a removal carries the door's goodbye.
            let ask = door.ask("network.quiet", json!({}));
            tokio::pin!(ask);
            if waiting {
                assert!(futures::poll!(&mut ask).is_pending());
                near.read_u8().await.unwrap();
            }
            if removed {
                let devices = machine.call("network.list", json!({})).await;
                let device = &devices["devices"][0]["id"];
                machine
                    .call("network.remove", json!({ "device": device }))
                    .await;
                copy(&mut far, &mut near).await.unwrap();
            }
            let asked = if waiting && removed {
                // A late result must not hide a proved removal. Keep
                // the pipe open, as for a call still running there.
                use futures::FutureExt;
                ask.now_or_never().expect("waited past the signed goodbye")
            } else {
                drop(near);
                ask.await
            };
            assert_eq!(
                asked.unwrap_err().map(|one| one.code),
                removed.then_some(Code::Revoked)
            );
        }
    }
}
