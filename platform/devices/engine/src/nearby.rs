//! What is near (ADR 0152, decision 5): the other computers of this
//! machine's tailnet whose door answers as a Banda engine's, each with
//! the name and host key its door's line says. A suggestion, never a
//! trust: whoever says so is asked at its door as any door is, and is
//! held to nothing until it proves its host key there.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;
use ts_rs::TS;

/// A machine near, as its door says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "devices/")]
pub struct Near {
    /// Its own name, as its door's line says it: another machine's word.
    pub name: String,
    /// Where its door answers: `https://name.tailnet.ts.net[:port]`.
    pub door: String,
    /// The host key its line says, which it proves once asked there.
    pub host_key: String,
}

/// How long Tailscale, and then each door, has to answer.
const WAIT: Duration = Duration::from_secs(3);

/// The most computers of a tailnet asked at once.
const MOST: usize = 64;

/// The most bytes of a door's line read: a name of 64 characters, a host
/// key and the words between.
const LINE_MOST: usize = 512;

/// What `tailscale status --json` says of the other computers.
#[derive(Deserialize)]
struct Status {
    #[serde(rename = "Peer", default)]
    peer: BTreeMap<String, Peer>,
}

#[derive(Deserialize)]
struct Peer {
    #[serde(rename = "DNSName", default)]
    dns: String,
    #[serde(rename = "Online", default)]
    online: bool,
}

/// The names of the other computers online in `said`, the answer of
/// `tailscale status --json`, as an address takes them: no dot at the end,
/// in order, at most [`MOST`].
fn peers_in(said: &str) -> Vec<String> {
    let Ok(status) = serde_json::from_str::<Status>(said) else {
        return Vec::new();
    };
    let mut names: Vec<String> = (status.peer.into_values())
        .filter(|peer| peer.online)
        .map(|peer| peer.dns.trim_end_matches('.').to_owned())
        .filter(|name| plain(name))
        .collect();
    names.sort();
    names.dedup();
    names.truncate(MOST);
    names
}

/// Whether `name` is a plain name of the tailnet: letters, digits, dashes
/// and dots, under `ts.net`.
fn plain(name: &str) -> bool {
    name.ends_with(".ts.net")
        && (name.bytes()).all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

/// The name and host key a door's `line` says: `Banda on <name> · <host
/// key>`. None for anything else.
fn line_of(line: &str) -> Option<(String, String)> {
    let rest = line.trim_end().strip_prefix("Banda on ")?;
    let (name, key) = rest.rsplit_once(" · ")?;
    let name = name.trim();
    let named =
        !name.is_empty() && name.chars().count() <= 64 && !name.chars().any(char::is_control);
    let keyed = key.len() == 43
        && (key.bytes()).all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    (named && keyed).then(|| (name.to_owned(), key.to_owned()))
}

/// The door of the computer `name` on the tailnet's HTTPS port `https`.
fn door_of(name: &str, https: u16) -> String {
    match https {
        443 => format!("https://{name}"),
        port => format!("https://{name}:{port}"),
    }
}

/// The machines near: each computer of the tailnet online whose door on
/// `https` answers with a Banda engine's line, but the one whose host key
/// is `own`, this machine's; one machine once. None where Tailscale is not
/// on this machine or does not answer in time.
pub async fn nearby(https: u16, own: &str) -> Vec<Near> {
    let Ok(said) = crate::served::tailscale(&["status", "--json"], WAIT).await else {
        return Vec::new();
    };
    // Straight to the tailnet: a proxy of the system's reaches none of it.
    let Ok(client) = (reqwest::Client::builder())
        .no_proxy()
        .timeout(WAIT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return Vec::new();
    };
    let mut asking = tokio::task::JoinSet::new();
    for name in peers_in(&said) {
        let door = door_of(&name, https);
        let client = client.clone();
        asking.spawn(async move {
            let (name, host_key) = line_of(&line_at(&client, &door).await?)?;
            Some(Near {
                name,
                door,
                host_key,
            })
        });
    }
    let mut near: Vec<Near> = Vec::new();
    while let Some(answered) = asking.join_next().await {
        if let Ok(Some(one)) = answered
            && one.host_key != own
            && !near.iter().any(|other| other.host_key == one.host_key)
        {
            near.push(one);
        }
    }
    near.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.door.cmp(&b.door)));
    near
}

/// The first bytes of what answers at `door`, as text; none where nothing
/// answers well in time.
async fn line_at(client: &reqwest::Client, door: &str) -> Option<String> {
    let mut answer = (client.get(format!("{door}/")))
        .header("accept", "text/plain")
        .send()
        .await
        .ok()?;
    if !answer.status().is_success() {
        return None;
    }
    let mut read = Vec::new();
    while read.len() < LINE_MOST {
        match answer.chunk().await.ok()? {
            Some(chunk) => read.extend_from_slice(&chunk),
            None => break,
        }
    }
    read.truncate(LINE_MOST);
    Some(String::from_utf8_lossy(&read).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_computers_online_are_asked_by_their_names_on_the_tailnet() {
        let said = r#"{
            "Self": {"DNSName": "m1pro.tail1234.ts.net."},
            "Peer": {
                "a": {"DNSName": "harbor.tail1234.ts.net.", "Online": true},
                "b": {"DNSName": "arc.tail1234.ts.net.", "Online": true},
                "c": {"DNSName": "away.tail1234.ts.net.", "Online": false},
                "d": {"DNSName": "bad name;.ts.net.", "Online": true},
                "e": {"DNSName": "", "Online": true}
            }
        }"#;
        assert_eq!(
            peers_in(said),
            ["arc.tail1234.ts.net", "harbor.tail1234.ts.net"]
        );
        assert!(peers_in("not json").is_empty());
        assert!(peers_in("{}").is_empty());
    }

    #[test]
    fn a_door_says_its_name_and_host_key_in_one_line() {
        let key = "k".repeat(43);
        assert_eq!(
            line_of(&format!("Banda on harbor · {key}\n")),
            Some(("harbor".to_owned(), key.clone()))
        );
        assert_eq!(
            line_of(&format!("Banda on Roma's Mac · {key}")),
            Some(("Roma's Mac".to_owned(), key.clone()))
        );
        // Anything else is no Banda's door.
        for said in [
            "<html>".to_owned(),
            format!("Banda on  · {key}"),
            format!("Banda on harbor · {}", "k".repeat(42)),
            format!("Banda on harbor · {}!", "k".repeat(42)),
            format!("Banda on {} · {key}", "n".repeat(65)),
            format!("Banda on a\u{7}b · {key}"),
        ] {
            assert_eq!(line_of(&said), None, "{said}");
        }
    }

    #[test]
    fn a_door_on_another_port_says_it() {
        assert_eq!(door_of("arc.t.ts.net", 443), "https://arc.t.ts.net");
        assert_eq!(door_of("arc.t.ts.net", 8443), "https://arc.t.ts.net:8443");
    }
}
