//! A door's address: the one rule of what it may be, and its parts.

/// A door's address in its parts: its host as it is written, with its
/// port where it says one, then its name and its port, 443 where it says
/// none. It is `https://` and that alone: plain letters, digits, dots
/// and dashes, and a port in digits. The one rule of a door's address.
fn door_parts(door: &str) -> Option<(&str, &str, u16)> {
    let host = door.strip_prefix("https://")?;
    let (name, port) = match host.split_once(':') {
        // In digits alone: a parse takes a sign too.
        Some((name, port)) if port.bytes().all(|digit| digit.is_ascii_digit()) => {
            (name, port.parse().ok().filter(|port| *port > 0)?)
        }
        Some(_) => return None,
        None => (host, 443),
    };
    let plain = |part: &str| {
        !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    (name.len() <= 253 && name.split('.').all(plain)).then_some((host, name, port))
}

/// The host of a door's address, with its port where it has one, as it
/// is put in a page's policy; none for what is no door's address.
pub(crate) fn door_host(door: &str) -> Option<&str> {
    door_parts(door).map(|(host, ..)| host)
}

/// The name and the port a door's address is reached at, for what
/// connects to one; none for what is no door's address.
pub fn door_at(door: &str) -> Option<(&str, u16)> {
    door_parts(door).map(|(_, name, port)| (name, port))
}

/// The name a door says its machine is, as `arc` of
/// `https://arc.example.ts.net`.
pub(crate) fn door_name(door: &str) -> Option<String> {
    door_host(door)?.split('.').next().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A door's address is `https://`, a plain host and its port, and
    /// that alone: what connects to one reads the same rule.
    #[test]
    fn a_door_s_address_is_a_host_and_its_port() {
        assert_eq!(
            door_at("https://arc.example.ts.net"),
            Some(("arc.example.ts.net", 443))
        );
        assert_eq!(
            door_at("https://arc.example.ts.net:8443"),
            Some(("arc.example.ts.net", 8443))
        );
        for other in [
            "http://arc.example.ts.net",
            "https://arc:port",
            "https://arc.example.ts.net:0",
            "https://arc.example.ts.net:+443",
            "https://arc.example.ts.net:",
            "https://arc.example.ts.net.",
            "https://arc.example.ts.net/ws",
            "https://arc example",
        ] {
            assert_eq!(door_at(other), None, "{other}");
        }
    }
}
