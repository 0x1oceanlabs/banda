//! `banda devices` (ADR 0124, decision 6): the devices this machine lets
//! in at its door, from its own console. Whoever runs it here is this
//! machine's console, as its owner is: it pairs a device by its public
//! key, lists them, and removes one, which ends that device's sessions at
//! once. A device that asks at the door shows a code: `allow` with that
//! code pairs it, and `refuse` sends it away. The engine keeps them (the
//! network module); this only asks it.

use crate::Failure;
use crate::client::Client;
use crate::places::Places;
use banda_kernel::CommandId;
use banda_network::DeviceKind;
use clap::Subcommand;
use serde_json::{Value, json};

#[derive(Subcommand)]
pub enum DevicesCommand {
    /// Prints this machine's host key, the devices it paired, and the
    /// machines it expects to bring a Task, as JSON.
    List,
    /// Pairs a device by its public key and prints it. One paired already
    /// by that key prints as it is.
    Add {
        /// The device's public key: Ed25519, 32 bytes, as base64url.
        /// One in 64 starts with `-`, and is a key all the same.
        #[arg(long, allow_hyphen_values = true)]
        key: String,
        /// What you read it by; this machine's name for its own window.
        #[arg(long, required_unless_present = "here")]
        name: Option<String>,
        /// desktop, browser, phone or cli.
        #[arg(long, value_parser = kind, default_value = "desktop")]
        kind: DeviceKind,
        /// It is this machine's own window, which pairs itself.
        #[arg(long = "self")]
        here: bool,
        /// The origin of the page it pairs from, as https://arc.example;
        /// none for a program with no page.
        #[arg(long, conflicts_with = "here")]
        origin: Option<String>,
    },
    /// Removes a device, or a machine expected to bring a Task, by its ID
    /// or its name: its sessions end at once.
    Remove { device: String },
    /// Pairs the device that asks at the door with this code, as its own
    /// screen shows it: `banda devices allow 4F7K-92QD`. Prints it.
    Allow { code: String },
    /// Sends the device that asks with this code away.
    Refuse { code: String },
    /// Makes an invitation and prints what it is told by, never its
    /// secret: `banda call network.invitation --params '{"id":"<id>"}'`
    /// reads that, and a link for each place this machine's door is
    /// served. The device that opens the link in five minutes joins with
    /// no one asked, and no second device does.
    Invite,
}

/// `--kind`, as `DeviceKind` names itself.
fn kind(name: &str) -> Result<DeviceKind, String> {
    serde_json::from_value(json!(name)).map_err(|_| format!("{name} is no kind of device"))
}

pub async fn devices(places: &Places, what: DevicesCommand) -> Result<(), Failure> {
    let mut client = Client::connect(places).await?;
    let answer = match what {
        DevicesCommand::List => ask(&mut client, "network.list", json!({})).await?,
        DevicesCommand::Add {
            key,
            name,
            kind,
            here,
            origin,
        } => {
            // Its own window is read by the machine's name.
            let name = name
                .or_else(|| client.named().map(|named| named.name.clone()))
                .unwrap_or_else(|| "This machine".to_owned());
            let params = json!({
                "key": key, "name": name, "kind": kind, "here": here, "origin": origin,
            });
            ask(&mut client, "network.add", params).await?
        }
        DevicesCommand::Remove { device } => {
            let listed = ask(&mut client, "network.list", json!({})).await?;
            let named =
                |one: &&Value| one["id"] == device.as_str() || one["name"] == device.as_str();
            let found: Vec<&Value> = (["devices", "guests"].iter())
                .filter_map(|kept| listed[*kept].as_array())
                .flatten()
                .filter(named)
                .collect();
            let [one] = found[..] else {
                return Err(Failure::broken(match found.len() {
                    0 => format!("This machine has no device {device}. See: banda devices list"),
                    _ => format!("More than one device is named {device}: remove it by its ID."),
                }));
            };
            ask(
                &mut client,
                "network.remove",
                json!({ "device": one["id"] }),
            )
            .await?
        }
        DevicesCommand::Allow { code } => {
            ask(&mut client, "network.allow", json!({ "code": code })).await?
        }
        DevicesCommand::Refuse { code } => {
            ask(&mut client, "network.refuse", json!({ "code": code })).await?
        }
        DevicesCommand::Invite => ask(&mut client, "network.invite", json!({})).await?,
    };
    crate::say!("{}", json!({ "ok": answer }));
    Ok(())
}

async fn ask(client: &mut Client, method: &str, params: Value) -> Result<Value, Failure> {
    client.call(method, None, CommandId::new(), params).await
}

#[cfg(test)]
mod tests {
    use super::DevicesCommand;
    use clap::Parser;

    #[derive(Parser)]
    struct Cli {
        #[command(subcommand)]
        what: DevicesCommand,
    }

    #[test]
    fn a_key_that_starts_with_a_dash_is_a_key() {
        let key = "-sbUl8XNCEjaHjWi4lSjJIAlT1PQ-4YGLmy5QCkqrPk";
        let cli = Cli::try_parse_from(["banda", "add", "--self", "--key", key]).unwrap();
        assert!(
            matches!(cli.what, DevicesCommand::Add { key: said, here: true, .. } if said == key)
        );
        // Its other flags are still flags after it.
        let cli = Cli::try_parse_from(["banda", "add", "--key", key, "--name", "phone"]).unwrap();
        assert!(
            matches!(cli.what, DevicesCommand::Add { name: Some(name), .. } if name == "phone")
        );
    }
}
