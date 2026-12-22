//! `network.ping`: one go to a machine now, by the roads any go takes
//! (`going.rs`), saying each step as it happens and keeping nothing.

use super::{AsDevice, ComesAs, Gone, Step, Told, Where, first_road, reach_of, tell};
use crate::road::Road;
use banda_kernel::{Call, DeviceId, Refusal, Stream};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// What a ping asks: the machine, and whose go.
#[derive(Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "network/")]
pub struct Ping {
    /// The machine, by its host key or its name.
    pub(crate) machine: String,
    /// This machine goes there by its host key, as its log and the Quiet
    /// do, in place of its window's device.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub(crate) as_machine: bool,
}

impl crate::NetworkModule {
    /// Goes to `ping`'s machine now, saying each step as it happens and
    /// then where the go left the one that went (`network.ping`): as the
    /// device of the window's key this engine was handed in this run, or
    /// as this machine.
    pub(crate) async fn ping(&self, call: Call, ping: Ping) -> Result<Stream, Refusal> {
        // Asked on this machine alone, as a go is: another device goes
        // as itself, by its own dial.
        if call.device().is_some() {
            return Err(Refusal::forbidden("A ping is asked on this machine alone."));
        }
        let (told, steps) = tokio::sync::mpsc::channel(32);
        let paired = self.paired.clone();
        let named = |host_key: &str, name: Option<&str>| {
            ping.machine == host_key || name == Some(ping.machine.as_str())
        };
        if ping.as_machine {
            // One with no road known here is pinged too, and is away.
            let other = (paired.0.members.borrow().iter())
                .find(|one| {
                    let name = crate::machine_name(one.name.clone(), &one.doors);
                    !one.here && named(&one.host_key, name.as_deref())
                })
                .cloned()
                .ok_or_else(|| {
                    Refusal::not_found("No other machine of this network is called so.")
                })?;
            let device = DeviceId::of_machine(&paired.host_key_text());
            let pinged = Some(told.clone());
            heard(told, async move {
                let went =
                    paired.as_machine_told(&other.host_key, device, &other.doors, None, pinged);
                went.await.map(|(road, _)| road)
            });
            return Ok(steps);
        }
        let seed = paired.0.dialler.window_seed().ok_or_else(|| {
            Refusal::conflict(
                "This machine's window has gone to no other machine since Banda started: open it, \
                 or ping as this machine with `\"as_machine\": true`.",
            )
        })?;
        let device = (paired.window_device(&seed))
            .ok_or_else(|| Refusal::conflict("This machine's window is paired here no more."))?;
        let machine = (paired.reached(Some(device)).into_iter())
            .find(|machine| named(&machine.host_key, Some(&machine.name)))
            .ok_or_else(|| {
                Refusal::not_found("This machine's window reaches no machine called so.")
            })?;
        let doors = paired.doors()?;
        let pinged = Some(told.clone());
        heard(told, async move {
            // Kept by nothing: its relay connection is its own, and where
            // the window stands there is not written.
            let mut by = AsDevice {
                device,
                comes: ComesAs::Page,
                told: pinged,
                ..paired.as_device(doors.as_ref(), &machine, &seed)
            };
            let went = first_road(&Where::of(&machine).roads(), &mut by).await;
            went.map(|(road, _)| road)
        });
        Ok(steps)
    }
}

/// Goes a ping's go, `went`, and says where it ended to `told`; a ping
/// nobody hears any more goes no further.
fn heard(told: Told, went: impl Future<Output = Result<Road, Gone>> + Send + 'static) {
    tokio::spawn(async move {
        tokio::select! {
            went = went => tell(Some(&told), || Step::Ended { reach: reach_of(went) }),
            () = told.closed() => {}
        }
    });
}
