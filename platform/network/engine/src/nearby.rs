//! What is near (ADR 0152, decision 5): the other computers of this
//! machine's tailnet whose door answers as a Banda engine's, each with
//! the name and host key its door's line says. A suggestion, never a
//! trust: whoever says so is asked at its door as any door is, and is
//! held to nothing until it proves its host key there.

use crate::served::WAIT;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use ts_rs::TS;

/// A machine near, as its door says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Near {
    /// Its own name, as its door's line says it: another machine's word.
    pub name: String,
    /// Where its door answers: `https://name.tailnet.ts.net[:port]`.
    pub door: String,
    /// The host key its line says, which it proves once asked there.
    pub host_key: String,
}

/// The most computers of a tailnet asked at once.
const MOST: usize = 64;

/// The most bytes of a door's line read: a name of 64 characters, a host
/// key and the words between.
const LINE_MOST: usize = 512;

/// What `tailscale status --json` says of this computer, its tailnet and
/// the other computers.
#[derive(Deserialize)]
struct Status {
    #[serde(rename = "Self")]
    me: Peer,
    #[serde(rename = "MagicDNSSuffix", default)]
    suffix: String,
    #[serde(rename = "Peer", default)]
    peer: BTreeMap<String, Peer>,
}

#[derive(Deserialize)]
struct Peer {
    #[serde(rename = "DNSName", default)]
    dns: String,
    #[serde(rename = "Online", default)]
    online: bool,
    #[serde(rename = "UserID", default)]
    user: u64,
    #[serde(rename = "Tags", default)]
    tags: Option<Vec<String>>,
    #[serde(rename = "ShareeNode", default)]
    shared: bool,
}

/// The names of the other computers online in `said`, the answer of
/// `tailscale status --json`, as an address takes them: no dot at the end,
/// in order, at most [`MOST`]. Only this tailnet's own, by its name, and
/// of this computer's user or tagged, as a server is: no exit node of a
/// VPN's, no computer shared in from another tailnet, and no one else's.
fn peers_in(said: &str) -> Vec<String> {
    let Ok(status) = serde_json::from_str::<Status>(said) else {
        return Vec::new();
    };
    let suffix = status.suffix.trim_end_matches('.');
    if !suffix.ends_with(".ts.net") {
        return Vec::new();
    }
    let under = format!(".{suffix}");
    let me = status.me.user;
    let mut names: Vec<String> = (status.peer.into_values())
        .filter(|peer| peer.online && !peer.shared)
        .filter(|peer| peer.user == me || peer.tags.as_ref().is_some_and(|tags| !tags.is_empty()))
        .map(|peer| peer.dns.trim_end_matches('.').to_owned())
        .filter(|name| name.ends_with(&under) && plain(name))
        .collect();
    names.sort();
    names.dedup();
    names.truncate(MOST);
    names
}

/// Whether `name` is a plain name: letters, digits, dashes and dots.
fn plain(name: &str) -> bool {
    (name.bytes()).all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

/// The line a door says of its machine, by its `name` and `host_key`, for
/// whoever checks a pipe to it with `curl`, and which [`line_of`] reads
/// on another machine; the desktop's `hosts.door` and a browser's
/// `machineAtDoor` read it too.
pub fn door_line(name: &str, host_key: &str) -> String {
    format!("Banda on {name} · {host_key}\n")
}

/// The name and host key a door's `line` says ([`door_line`]): the name as
/// a window cleans one it draws. None for anything else.
fn line_of(line: &str) -> Option<(String, String)> {
    let rest = line.trim_end().strip_prefix("Banda on ")?;
    let (name, key) = rest.rsplit_once(" · ")?;
    let name = banda_kernel::clean_name(name);
    (!name.is_empty() && crate::is_key(key)).then(|| (name, key.to_owned()))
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
    let Some(client) = direct() else {
        return Vec::new();
    };
    let mut asking = tokio::task::JoinSet::new();
    for name in peers_in(&said) {
        let door = door_of(&name, https);
        asking.spawn(async move {
            let (name, host_key) = line_of(&line_at(client, &door).await?)?;
            Some(Near {
                name,
                door,
                host_key,
            })
        });
    }
    // One machine once, at the same door each time: its first by address.
    let mut by_key: BTreeMap<String, Near> = BTreeMap::new();
    while let Some(answered) = asking.join_next().await {
        if let Ok(Some(one)) = answered
            && one.host_key != own
            && by_key
                .get(&one.host_key)
                .is_none_or(|had| one.door < had.door)
        {
            by_key.insert(one.host_key.clone(), one);
        }
    }
    let mut near: Vec<_> = by_key.into_values().collect();
    near.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.door.cmp(&b.door)));
    near
}

/// The client that asks the tailnet's doors, made once: straight to the
/// tailnet, as a proxy of the system's reaches none of it, unlike the
/// kernel's own (`banda_kernel::https`), and following no redirect.
fn direct() -> Option<&'static reqwest::Client> {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    let made = CLIENT.get_or_init(|| {
        (reqwest::Client::builder())
            .no_proxy()
            .timeout(WAIT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .ok()
    });
    made.as_ref()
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
            "Self": {"DNSName": "m1pro.tail1234.ts.net.", "UserID": 7},
            "MagicDNSSuffix": "tail1234.ts.net",
            "Peer": {
                "a": {"DNSName": "harbor.tail1234.ts.net.", "Online": true, "UserID": 7},
                "b": {"DNSName": "arc.tail1234.ts.net.", "Online": true, "UserID": 7},
                "c": {"DNSName": "away.tail1234.ts.net.", "Online": false, "UserID": 7},
                "d": {"DNSName": "bad name;.tail1234.ts.net.", "Online": true, "UserID": 7},
                "e": {"DNSName": "", "Online": true, "UserID": 7},
                "f": {"DNSName": "ci.tail1234.ts.net.", "Online": true, "UserID": 9, "Tags": ["tag:server"]},
                "g": {"DNSName": "colleague.tail1234.ts.net.", "Online": true, "UserID": 9},
                "h": {"DNSName": "de-fra-wg-001.mullvad.ts.net.", "Online": true, "UserID": 7},
                "i": {"DNSName": "theirs.tail9999.ts.net.", "Online": true, "UserID": 7},
                "j": {"DNSName": "lent.tail1234.ts.net.", "Online": true, "UserID": 7, "ShareeNode": true}
            }
        }"#;
        assert_eq!(
            peers_in(said),
            [
                "arc.tail1234.ts.net",
                "ci.tail1234.ts.net",
                "harbor.tail1234.ts.net"
            ]
        );
        assert!(peers_in("not json").is_empty());
        assert!(peers_in("{}").is_empty());
    }

    #[test]
    fn a_door_says_its_name_and_host_key_in_one_line() {
        let key = "k".repeat(43);
        // As this machine's door writes it, another machine reads it.
        assert_eq!(
            line_of(&door_line("harbor", &key)),
            Some(("harbor".to_owned(), key.clone()))
        );
        // The name as a window cleans it: what hides goes, and it is cut.
        assert_eq!(
            line_of(&format!("Banda on Roma's\u{202E} Mac · {key}")),
            Some(("Roma's Mac".to_owned(), key.clone()))
        );
        assert_eq!(
            line_of(&format!("Banda on {} · {key}", "n".repeat(65))),
            Some(("n".repeat(16), key.clone()))
        );
        // Anything else is no Banda's door.
        for said in [
            "<html>".to_owned(),
            format!("Banda on  · {key}"),
            format!("Banda on \u{200B} · {key}"),
            format!("Banda on harbor · {}", "k".repeat(42)),
            format!("Banda on harbor · {}!", "k".repeat(42)),
            format!("Banda on harbor · {}", "-".repeat(44)),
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
