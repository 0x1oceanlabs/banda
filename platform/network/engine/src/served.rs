//! Where this machine's door is served beyond loopback (ADR 0124,
//! decision 4): on the tailnet, where `tailscale serve` hands a name of
//! the machine's to the door's port, with TLS ending in `tailscaled` on
//! the same machine. A browser or a phone reaches the door there, so a
//! window that lets one in on every machine reads each machine's address
//! here to hand it on. The machine itself asks Tailscale: no other machine
//! says where this one is.
//!
//! Where `serve-door` in machine.toml says so, this machine serves its
//! door there itself (ADR 0152, decision 4: [`keep`]), and says how that
//! stands as one value ([`Serving`]), which `network.serving` streams.

use crate::printed::{Unprinted, printed};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::watch;
use ts_rs::TS;

/// How long Tailscale, or another machine's door, has to answer.
pub(crate) const WAIT: Duration = Duration::from_secs(3);

/// Where the `tailscale` program may be: on the host's `PATH`, and in
/// its app on a Mac, which puts none there by itself.
const PROGRAMS: [&str; 2] = [
    "tailscale",
    "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
];

/// What `tailscale serve status --json` says: its TCP ports, and its web
/// handlers.
#[derive(Deserialize)]
struct Status {
    #[serde(rename = "TCP", default)]
    tcp: BTreeMap<String, serde_json::Value>,
    #[serde(rename = "Web", default)]
    web: BTreeMap<String, Site>,
}

#[derive(Deserialize)]
struct Site {
    #[serde(rename = "Handlers", default)]
    handlers: BTreeMap<String, Handler>,
}

#[derive(Deserialize)]
struct Handler {
    #[serde(rename = "Proxy", default)]
    proxy: Option<String>,
}

/// The addresses `said`, the answer of `tailscale serve status --json`,
/// hands to the door on loopback `port`: each site whose root goes there,
/// as `https://name`, with its port where it is not 443. None where it
/// does not read.
fn doors_in(said: &str, port: u16) -> Option<Vec<String>> {
    let status: Status = serde_json::from_str(said).ok()?;
    let doors = (status.web.iter())
        .filter(|(_, site)| root_of(site).is_some_and(|proxy| goes_to(proxy, port)))
        .map(|(site, _)| match site.strip_suffix(":443") {
            Some(name) => format!("https://{name}"),
            None => format!("https://{site}"),
        })
        .collect();
    Some(doors)
}

/// What a site's root goes to.
fn root_of(site: &Site) -> Option<&str> {
    site.handlers.get("/")?.proxy.as_deref()
}

/// Whether `proxy`, a handler's target, is the door on loopback `port`.
fn goes_to(proxy: &str, port: u16) -> bool {
    let at = proxy.strip_prefix("http://").unwrap_or(proxy);
    let at = at.strip_suffix('/').unwrap_or(at);
    [format!("127.0.0.1:{port}"), format!("localhost:{port}")].contains(&at.to_owned())
}

/// What a port of the tailnet's HTTPS serves on this machine.
#[derive(Debug, PartialEq, Eq)]
enum On {
    /// Nothing: the port is free.
    Nothing,
    /// The door: one of the loopback ports asked about.
    Door,
    /// Something else, by what it goes to: the Person's own.
    Else(String),
}

/// What `said` serves on `https`, by any of the machine's names: nothing,
/// the door on one of loopback `doors`, or something else.
fn on_port(said: &str, https: u16, doors: &[u16]) -> On {
    let Ok(status) = serde_json::from_str::<Status>(said) else {
        return On::Nothing;
    };
    let port = https.to_string();
    let site = (status.web.iter()).find(|(name, _)| name.rsplit(':').next() == Some(&*port));
    match site.map(|(_, site)| root_of(site)) {
        Some(Some(proxy)) if doors.iter().any(|door| goes_to(proxy, *door)) => On::Door,
        Some(Some(proxy)) => On::Else(proxy.to_owned()),
        Some(None) => On::Else("a path of a site".to_owned()),
        None if status.tcp.contains_key(&port) => On::Else("a TCP forward".to_owned()),
        None => On::Nothing,
    }
}

/// Where the door on loopback `port` is served now; none where Tailscale
/// is not installed, does not answer in time, or serves no door.
pub async fn doors(port: u16) -> Vec<String> {
    doors_known(port).await.unwrap_or_default()
}

/// The same as [`doors_known`], but nowhere where Tailscale is not
/// installed, which says as much (#5132).
pub(crate) async fn doors_said(port: u16) -> Option<Vec<String>> {
    doors_of(status().await, port)
}

fn doors_of(said: Result<String, Failed>, port: u16) -> Option<Vec<String>> {
    match said {
        Ok(said) => doors_in(&said, port),
        Err(why) => (why == MISSING).then(Vec::new),
    }
}

/// Where the door on loopback `port` is served now, as Tailscale says;
/// none where it does not say, as not installed or late, so what was
/// known before still holds.
pub(crate) async fn doors_known(port: u16) -> Option<Vec<String>> {
    doors_in(&status().await.ok()?, port)
}

/// What this machine serves on its tailnet now, as Tailscale says.
async fn status() -> Result<String, Failed> {
    tailscale(&["serve", "status", "--json"], WAIT).await
}

/// How this machine's door on the tailnet stands, as [`keep`] says it
/// (ADR 0152, decision 4), and `network.serving` streams.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Serving {
    /// Its machine.toml asks for it to be served (`serve-door`).
    pub wanted: bool,
    /// Banda asks Tailscale now; what follows says how it went.
    pub pending: bool,
    /// Where it is served, as `https://name[:port]`; none where it is not,
    /// or Banda did not ask, as with the key off and nothing of its own to
    /// take down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at: Option<String>,
    /// Why it is not as asked, in the Person's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<String>,
}

/// How long Tailscale has to serve the door, or take it down: it asks its
/// coordination server, and one whose tailnet has HTTPS off waits for the
/// Person instead, which is a refusal here.
const SERVE_WAIT: Duration = Duration::from_secs(20);

/// How long the door is let be before it is asked again: while on, to
/// serve it again where it was taken down, or to find a refusal gone;
/// while off, a take-down that failed.
pub(crate) const SERVE_AGAIN: Duration = Duration::from_secs(5 * 60);

/// What this Banda served on the tailnet, kept in its state so a run
/// after takes down only that: the tailnet's HTTPS port, and the loopback
/// port of the door it went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct Kept {
    https: u16,
    door: u16,
}

/// Why Tailscale did not do as asked, in the Person's words.
type Failed = String;

/// Keeps the door on loopback `door` served on the tailnet, on `https`,
/// as `wanted` says (ADR 0152, decision 4), and tells how it stands to
/// `told`.
///
/// - On, at the engine's start too, as the door's port may differ from
///   the last run's: served, unless the port serves something else, the
///   Person's own, which is not replaced: that is said, as why not. One
///   that goes to this door already is left as it is. While on, it is
///   asked again in a while, so a door taken down meanwhile is served
///   again, and a refusal the Person dealt with goes.
/// - Off: what this Banda served is taken down, and only that, at the
///   start too, as the key may have gone off while no engine ran; a door
///   the Person served by hand, and anything else on the port, stays.
///
/// What it served is kept in `file`. A key that changes while Tailscale
/// is asked is told at once, and acted on as that ask ends.
pub async fn keep(
    door: u16,
    file: PathBuf,
    mut wanted: watch::Receiver<bool>,
    https: u16,
    told: watch::Sender<Serving>,
) {
    loop {
        let on = *wanted.borrow_and_update();
        let kept = (std::fs::read(&file).ok())
            .and_then(|bytes| serde_json::from_slice::<Kept>(&bytes).ok());
        // Off with nothing of its own to take down: Tailscale is not asked.
        let asks = on || kept.is_some();
        told.send_replace(Serving {
            wanted: on,
            pending: asks,
            ..Serving::default()
        });
        let pass = async {
            let done = if on {
                serve(https, door, kept, &file).await
            } else if let Some(kept) = kept {
                unserve(kept, door, &file).await
            } else {
                Ok(())
            };
            let at = match asks {
                true => served_on(door, https).await,
                false => None,
            };
            (done, at)
        };
        tokio::pin!(pass);
        // The key as it is now, told while the ask runs.
        let (done, at) = loop {
            tokio::select! {
                ended = &mut pass => break ended,
                changed = wanted.changed() => match changed {
                    Ok(()) => told.send_modify(|now| now.wanted = *wanted.borrow()),
                    Err(_) => return,
                },
            }
        };
        let why = done.err();
        if let Some(why) = &why {
            tracing::warn!(%why, https, on, "the door is not as machine.toml asks");
        }
        let again = on || why.is_some();
        told.send_replace(Serving {
            wanted: *wanted.borrow(),
            pending: false,
            at,
            why,
        });
        // Turned meanwhile: acted on now.
        if *wanted.borrow() != on {
            continue;
        }
        tokio::select! {
            changed = wanted.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(SERVE_AGAIN), if again => {}
        }
    }
}

/// Where the door on loopback `door` is served on `https`; else on any
/// other port, as the Person may have served it by hand.
async fn served_on(door: u16, https: u16) -> Option<String> {
    let doors = doors(door).await;
    let on_https = |at: &&String| match at.rsplit_once(':') {
        Some((_, port)) if !port.contains('/') => port == https.to_string(),
        _ => https == 443,
    };
    doors.iter().find(on_https).or(doors.first()).cloned()
}

/// Serves the door on loopback `door` on `https`, where the port is free
/// or goes to the door `kept` served; leaves one that goes to `door`
/// already as it is; and keeps what it served in `file`.
async fn serve(
    https: u16,
    door: u16,
    kept: Option<Kept>,
    file: &std::path::Path,
) -> Result<(), Failed> {
    let said = status().await?;
    let before = kept.map_or(door, |kept| kept.door);
    match on_port(&said, https, &[door, before]) {
        On::Else(what) => {
            return Err(format!(
                "Port {https} of your tailnet serves something else here ({what}). Banda \
                 leaves it as it is: take it down, or serve the door by hand."
            ));
        }
        // The door already, by hand or by this Banda: as it is, and one
        // served by hand stays the Person's.
        On::Door if on_port(&said, https, &[door]) == On::Door => return Ok(()),
        _ => {
            let https = format!("--https={https}");
            let target = format!("http://127.0.0.1:{door}");
            tailscale(&["serve", "--bg", &https, &target], SERVE_WAIT).await?;
        }
    }
    let bytes = serde_json::to_vec(&Kept { https, door }).map_err(|error| error.to_string())?;
    banda_system::host::write_private(file, &bytes).map_err(|error| error.to_string())
}

/// Takes down what this Banda served (`kept`), where its port still goes
/// to a door of Banda's, `kept`'s or this run's (`door`); and forgets it.
async fn unserve(kept: Kept, door: u16, file: &std::path::Path) -> Result<(), Failed> {
    let said = status().await?;
    if on_port(&said, kept.https, &[kept.door, door]) == On::Door {
        let https = format!("--https={}", kept.https);
        tailscale(&["serve", &https, "off"], SERVE_WAIT)
            .await
            .map_err(|why| format!("Banda could not take its door down. {why}"))?;
    }
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
        _ => Ok(()),
    }
}

/// What the host's `tailscale` printed for `args`, given `within`; or why
/// not, in the Person's words.
pub(crate) async fn tailscale(args: &[&str], within: Duration) -> Result<String, Failed> {
    for program in PROGRAMS {
        return match printed(program, args, within).await {
            // The next place it may be.
            Err(Unprinted::Missing) => continue,
            Ok(said) if said.status.success() => {
                Ok(String::from_utf8_lossy(&said.stdout).into_owned())
            }
            Ok(said) => Err(refused(&String::from_utf8_lossy(&said.stderr))),
            Err(Unprinted::Broken(error)) => Err(format!("Tailscale did not start: {error}.")),
            Err(Unprinted::Late) => Err(LATE.to_owned()),
        };
    }
    Err(MISSING.to_owned())
}

const MISSING: &str = "Tailscale is not on this machine.";

/// Banda's words for a `tailscale serve` that waits for the Person: as one
/// whose tailnet has HTTPS off, which asks them to turn it on.
const LATE: &str = "Tailscale did not answer in time. HTTPS may be off in your tailnet: \
                    turn it on in Tailscale's admin console (DNS, HTTPS certificates).";

/// What Tailscale `said` on its stderr as it refused, in the Person's
/// words: what to do where Banda knows, else its own first line, cut
/// short, as it is another program's word.
fn refused(said: &str) -> String {
    // Tailscale's operator is Linux's alone.
    if cfg!(target_os = "linux") && (said.contains("Access denied") || said.contains("operator")) {
        return "Tailscale lets only root or its operator serve: run \
                sudo tailscale set --operator=$USER once."
            .to_owned();
    }
    let first = said.lines().map(str::trim).find(|line| !line.is_empty());
    match first {
        Some(line) => {
            let line: String = line.chars().take(200).collect();
            format!("Tailscale said: {line}")
        }
        None => "Tailscale refused, and said nothing.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVING: &str = r#"{
      "TCP": { "443": { "HTTPS": true }, "8443": { "HTTPS": true } },
      "Web": {
        "arc.example.ts.net:443": {
          "Handlers": { "/": { "Proxy": "http://127.0.0.1:22633" } }
        },
        "arc.example.ts.net:8443": {
          "Handlers": { "/": { "Proxy": "http://localhost:22633/" } }
        },
        "arc.example.ts.net:10000": {
          "Handlers": { "/": { "Proxy": "http://127.0.0.1:3000" } }
        },
        "arc.example.ts.net:10001": {
          "Handlers": { "/docs": { "Proxy": "http://127.0.0.1:22633" } }
        }
      }
    }"#;

    #[test]
    fn a_door_is_served_where_a_sites_root_goes_to_its_port() {
        assert_eq!(
            doors_in(SERVING, 22633).unwrap(),
            [
                "https://arc.example.ts.net",
                "https://arc.example.ts.net:8443"
            ]
        );
        // Another port's door is not this one's.
        assert_eq!(doors_in(SERVING, 22632), Some(Vec::new()));
    }

    #[test]
    fn a_port_serves_nothing_the_door_or_the_persons_own() {
        // SERVING: 443 and 8443 go to 22633, 10000 elsewhere, 10001 a path.
        assert_eq!(on_port(SERVING, 443, &[22633]), On::Door);
        assert_eq!(on_port(SERVING, 8443, &[1, 22633]), On::Door);
        assert_eq!(
            on_port(SERVING, 443, &[22632]),
            On::Else("http://127.0.0.1:22633".to_owned())
        );
        assert_eq!(
            on_port(SERVING, 10000, &[22633]),
            On::Else("http://127.0.0.1:3000".to_owned())
        );
        assert_eq!(
            on_port(SERVING, 10001, &[22633]),
            On::Else("a path of a site".to_owned())
        );
        assert_eq!(on_port(SERVING, 9443, &[22633]), On::Nothing);
        let forward = r#"{ "TCP": { "9443": { "TCPForward": "127.0.0.1:22" } } }"#;
        assert_eq!(
            on_port(forward, 9443, &[22633]),
            On::Else("a TCP forward".to_owned())
        );
        assert_eq!(on_port("not json", 443, &[22633]), On::Nothing);
    }

    #[test]
    fn a_refusal_says_what_to_do_where_banda_knows_and_tailscales_own_line_else() {
        let denied = "Access denied: serve config denied\nUse 'sudo tailscale serve'";
        let words = refused(denied);
        match cfg!(target_os = "linux") {
            true => assert!(words.contains("sudo tailscale set --operator=$USER")),
            false => assert!(words.starts_with("Tailscale said: Access denied")),
        }
        assert_eq!(
            refused("\n  error: invalid port\nmore"),
            "Tailscale said: error: invalid port"
        );
        assert_eq!(refused(""), "Tailscale refused, and said nothing.");
        assert_eq!(refused(&"x".repeat(500)).chars().count(), 216);
    }

    #[test]
    fn nothing_served_is_no_door_and_words_that_do_not_read_say_nothing() {
        assert_eq!(doors_in("{}", 22633), Some(Vec::new()));
        assert_eq!(doors_in("", 22633), None);
        assert_eq!(doors_in("Tailscale is stopped.", 22633), None);
    }

    #[test]
    fn only_a_tailscale_that_answers_or_is_not_there_says_no_door_is_served() {
        let asked = |said: Result<&str, &str>| {
            doors_of(said.map(str::to_owned).map_err(str::to_owned), 22633)
        };
        assert_eq!(asked(Ok(SERVING)).unwrap().len(), 2);
        assert_eq!(asked(Ok("{}")), Some(Vec::new()));
        assert_eq!(asked(Err(MISSING)), Some(Vec::new()));
        for silent in [Err(LATE), Err("Tailscale said: no."), Ok("not json")] {
            assert_eq!(asked(silent), None, "{silent:?}");
        }
    }
}
