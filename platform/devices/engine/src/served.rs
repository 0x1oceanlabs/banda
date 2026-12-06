//! Where this machine's door is served beyond loopback (ADR 0124,
//! decision 4): on the tailnet, where `tailscale serve` hands a name of
//! the machine's to the door's port, with TLS ending in `tailscaled` on
//! the same machine. A browser or a phone reaches the door there, so a
//! window that lets one in on every machine reads each machine's address
//! here to hand it on. The machine itself asks Tailscale: no other machine
//! says where this one is.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::time::Duration;

/// How long Tailscale has to answer.
const WAIT: Duration = Duration::from_secs(3);

/// Where the `tailscale` program may be: on the host's `PATH`, and in
/// its app on a Mac, which puts none there by itself.
const PROGRAMS: [&str; 2] = [
    "tailscale",
    "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
];

/// What `tailscale serve status --json` says, of which only the web
/// handlers count.
#[derive(Deserialize)]
struct Serving {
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
/// as `https://name`, with its port where it is not 443.
pub fn doors_in(said: &str, port: u16) -> Vec<String> {
    let Ok(serving) = serde_json::from_str::<Serving>(said) else {
        return Vec::new();
    };
    let to_door = |proxy: &str| goes_to(proxy, port);
    (serving.web.iter())
        .filter(|(_, site)| {
            (site.handlers.get("/")).is_some_and(|root| root.proxy.as_deref().is_some_and(to_door))
        })
        .map(|(site, _)| match site.strip_suffix(":443") {
            Some(name) => format!("https://{name}"),
            None => format!("https://{site}"),
        })
        .collect()
}

/// Whether `proxy`, a handler's target, is the door on loopback `port`.
fn goes_to(proxy: &str, port: u16) -> bool {
    let at = proxy.strip_prefix("http://").unwrap_or(proxy);
    let at = at.strip_suffix('/').unwrap_or(at);
    [format!("127.0.0.1:{port}"), format!("localhost:{port}")].contains(&at.to_owned())
}

/// What a port of the tailnet's HTTPS serves on this machine, as Banda
/// asks before it serves or takes down its door there.
#[derive(Debug, PartialEq, Eq)]
pub enum On {
    /// Nothing: the port is free.
    Nothing,
    /// The door: one of the loopback ports Banda asked about.
    Door,
    /// Something else, by what it goes to: the Person's own.
    Else(String),
}

/// What `said`, the answer of `tailscale serve status --json`, serves on
/// `https`, by any of the machine's names: nothing, the door on one of
/// loopback `doors`, or something else.
pub fn on_port(said: &str, https: u16, doors: &[u16]) -> On {
    #[derive(Deserialize)]
    struct Ports {
        #[serde(rename = "TCP", default)]
        tcp: BTreeMap<String, serde_json::Value>,
        #[serde(rename = "Web", default)]
        web: BTreeMap<String, Site>,
    }
    let Ok(ports) = serde_json::from_str::<Ports>(said) else {
        return On::Nothing;
    };
    let port = https.to_string();
    let site = (ports.web.iter()).find(|(name, _)| name.rsplit(':').next() == Some(port.as_str()));
    match site {
        Some((_, site)) => {
            let root = site.handlers.get("/").and_then(|root| root.proxy.clone());
            match root {
                Some(proxy) if doors.iter().any(|door| goes_to(&proxy, *door)) => On::Door,
                Some(proxy) => On::Else(proxy),
                None => On::Else("a path of a site".to_owned()),
            }
        }
        None if ports.tcp.contains_key(&port) => On::Else("a TCP forward".to_owned()),
        None => On::Nothing,
    }
}

/// What this machine serves on its tailnet now, as Tailscale says; or why
/// it does not say.
pub async fn serving() -> Result<String, String> {
    tailscale(&["serve", "status", "--json"], WAIT).await
}

/// Where the door on loopback `port` is served now; none where Tailscale
/// is not installed, does not answer in time, or serves no door.
pub async fn doors(port: u16) -> Vec<String> {
    match tailscale(&["serve", "status", "--json"], WAIT).await {
        Ok(said) => doors_in(&said, port),
        Err(_) => Vec::new(),
    }
}

/// How long Tailscale has to serve the door, or take it down: it asks its
/// coordination server, and one whose tailnet has HTTPS off waits for the
/// Person instead, which is a refusal here.
const SERVE_WAIT: Duration = Duration::from_secs(20);

/// Serves the door on loopback `door` on the tailnet, at this machine's
/// name on `https` (ADR 0152, decision 4), in the background, so it
/// stays as the engine stops; or says why not, in the Person's words.
pub async fn serve(https: u16, door: u16) -> Result<(), String> {
    let https = format!("--https={https}");
    let target = format!("http://127.0.0.1:{door}");
    tailscale(&["serve", "--bg", &https, &target], SERVE_WAIT)
        .await
        .map(drop)
}

/// Takes down what serves on `https`, as [`serve`] put it up.
pub async fn unserve(https: u16) -> Result<(), String> {
    let https = format!("--https={https}");
    tailscale(&["serve", &https, "off"], SERVE_WAIT)
        .await
        .map(drop)
}

/// What the host's `tailscale` printed for `args`, given `within`; or why
/// not, in the Person's words.
async fn tailscale(args: &[&str], within: Duration) -> Result<String, String> {
    for program in PROGRAMS {
        // Not on this host: the next place it may be.
        let Ok(mut command) = banda_kernel::host::command(program) else {
            continue;
        };
        let asked = command
            .args(args)
            .stdin(std::process::Stdio::null())
            .output();
        return match tokio::time::timeout(within, asked).await {
            Ok(Ok(said)) if said.status.success() => {
                Ok(String::from_utf8_lossy(&said.stdout).into_owned())
            }
            Ok(Ok(said)) => Err(refused(&String::from_utf8_lossy(&said.stderr))),
            Ok(Err(error)) => Err(format!("Tailscale did not start: {error}.")),
            Err(_) => Err(LATE.to_owned()),
        };
    }
    Err("Tailscale is not on this machine.".to_owned())
}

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
            doors_in(SERVING, 22633),
            [
                "https://arc.example.ts.net",
                "https://arc.example.ts.net:8443"
            ]
        );
        // Another port's door is not this one's.
        assert_eq!(doors_in(SERVING, 22632), Vec::<String>::new());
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
    fn nothing_served_and_words_that_do_not_read_are_no_door() {
        assert_eq!(doors_in("{}", 22633), Vec::<String>::new());
        assert_eq!(doors_in("", 22633), Vec::<String>::new());
        assert_eq!(
            doors_in("Tailscale is stopped.", 22633),
            Vec::<String>::new()
        );
    }
}
