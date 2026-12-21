//! The list this machine tells its relay of its network (ADR 0177,
//! decision 6, and ADR 0178, as amended 2026-12-21): the host keys of the
//! machines that sign for it and the keys of its devices, so the relay lets
//! them in while a machine it lets in names them. Only a network's first
//! machine is listed on the relay by hand. How it is told is the relay's
//! adapter's (`relayed.rs`); its form and its bounds are those of Banda's
//! relay, the program of Banda Cloud's (`relay/` in 0x1oceanlabs/banda-cloud).

use crate::Paired;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use std::net::IpAddr;

/// The most machines and devices one telling names, as Banda's relay
/// takes them.
const MACHINES_MOST: usize = 64;
pub(crate) const DEVICES_MOST: usize = 448;

/// The keys a network tells its relay: of its machines that sign, this
/// one's with them, and of its devices not removed and not among its
/// machines, as a key named as both is a machine. A device of another
/// member of a team is in no list of this one's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Keys {
    pub(crate) machines: Vec<[u8; 32]>,
    pub(crate) devices: Vec<[u8; 32]>,
}

impl Keys {
    /// The keys of `texts`, in order, each once.
    fn of<'a>(texts: impl Iterator<Item = &'a String>) -> Vec<[u8; 32]> {
        let mut keys: Vec<[u8; 32]> = texts.filter_map(|one| crate::key_bytes(one)).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// The connection's token: `keys1.<machines>.<devices>`, each the keys'
    /// bytes one after another, in base64url.
    pub(crate) fn token(&self) -> String {
        let said = |keys: &[[u8; 32]]| URL_SAFE_NO_PAD.encode(keys.concat());
        format!("keys1.{}.{}", said(&self.machines), said(&self.devices))
    }

    /// The keys a token names, as the relay reads them.
    #[cfg(test)]
    pub(crate) fn read(token: &str) -> Keys {
        let (machines, devices) = token
            .strip_prefix("keys1.")
            .unwrap()
            .split_once('.')
            .unwrap();
        let keys = |text: &str| {
            let bytes = URL_SAFE_NO_PAD.decode(text).unwrap();
            bytes
                .chunks(32)
                .map(|one| one.try_into().unwrap())
                .collect()
        };
        Keys {
            machines: keys(machines),
            devices: keys(devices),
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.machines.len() + self.devices.len()
    }

    /// Why the relay would not take it whole, in words for the log: a part
    /// of it is never told, as it would drop the keys left out.
    pub(crate) fn too_large(&self) -> Option<String> {
        let (machines, devices) = (self.machines.len(), self.devices.len());
        (machines > MACHINES_MOST || devices > DEVICES_MOST).then(|| {
            format!(
                "this network of {machines} machines and {devices} devices is too large for its \
                 relay, which takes {MACHINES_MOST} machines and {DEVICES_MOST} devices: the relay \
                 is not told of it, and machines and devices removed from it are not told to the \
                 relay until it is smaller. Remove the machines and devices no longer used."
            )
        })
    }
}

impl Paired {
    /// The keys this machine tells its relay now, which
    /// [`Paired::changes`] says may have changed.
    pub(crate) fn vouches(&self) -> Keys {
        // One at a time: readers take `members` and `known` in both orders.
        let machines = Keys::of(self.0.members.borrow().iter().map(|one| &one.host_key));
        // A machine the network removed lately is let in as a device, so it
        // is reached to be told it is out: a device's word lets no one in.
        let removed = self.removed_lately();
        let known = self.0.known.lock().unwrap();
        let paired = known.iter().filter(|one| one.removed_at.is_none());
        let out = removed.iter().map(|one| &one.host_key);
        let mut devices = Keys::of(paired.map(|one| &one.key).chain(out));
        // A key named as both is a machine, as the relay takes it.
        devices.retain(|key| machines.binary_search(key).is_err());
        Keys { machines, devices }
    }
}

/// Banda's relay, the one Banda names (ADR 0177, decisions 3 and 6).
const BANDAS_RELAY: &str = "relay.banda.so";

/// Whether the network's keys may go to the relay at `url`:
/// Banda's, over https, or one at a loopback or tailnet address, the
/// Person's own as a trial's, where no one on the road reads them. A
/// relay elsewhere on the internet, a team's or another's, is told nothing
/// of the network.
pub(crate) fn may_tell(url: &reqwest::Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    if url.scheme() == "https" && host == BANDAS_RELAY {
        return true;
    }
    let host = host.trim_start_matches('[').trim_end_matches(']');
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            ip.is_loopback() || (ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64)
        }
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
        Err(_) => host == "localhost",
    }
}

/// Whether the relay at `url` refused for `reason` a key no machine of
/// the network has told it: Banda's relay, which this network tells, not
/// knowing a key, as a device not paired yet.
pub(crate) fn unknown(url: &reqwest::Url, reason: &str) -> bool {
    may_tell(url) && reason == "this relay does not know this key"
}

/// Whether Banda's relay refused a telling for `reason` as it takes the
/// one that told for a device, as a machine the network removed: until a
/// machine's list names it a machine, it refuses it so again.
pub(crate) fn not_a_machine(reason: &str) -> bool {
    reason == "only a machine tells its network's keys"
}

/// The keys Banda's relay says it took, from the reason it refused a
/// telling with: `keys1 taken <n>`.
pub(crate) fn taken(reason: &str) -> Option<usize> {
    reason.strip_prefix("keys1 taken ")?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_go_to_bandas_relay_or_to_a_loopback_or_tailnet_address_alone() {
        let told = |url: &str| may_tell(&reqwest::Url::parse(url).unwrap());
        for url in [
            "https://relay.banda.so",
            "https://100.74.190.39:8443",
            "http://127.0.0.1:3340",
            "http://localhost:3340",
            "http://[::1]:3340",
            "http://100.74.190.39:43352",
            "http://100.127.0.1",
            "http://[fd7a:115c:a1e0::1]:3340",
        ] {
            assert!(told(url), "{url}");
        }
        for url in [
            "http://relay.banda.so",
            "https://relay.team.example",
            "https://10.0.0.1:8443",
            "http://10.0.0.1",
            "http://100.128.0.1",
            "http://[fd00::1]",
        ] {
            assert!(!told(url), "{url}");
        }
    }

    #[test]
    fn a_list_past_the_relays_bounds_is_not_told_in_part() {
        let keys = |machines: usize, devices: usize| Keys {
            machines: vec![[1; 32]; machines],
            devices: vec![[2; 32]; devices],
        };
        assert!(keys(MACHINES_MOST, DEVICES_MOST).too_large().is_none());
        let past = keys(MACHINES_MOST + 1, 0).too_large().unwrap();
        assert!(
            past.contains("65 machines") && past.contains("too large"),
            "{past}"
        );
        assert!(keys(0, DEVICES_MOST + 1).too_large().is_some());
        let told = keys(1, 2);
        assert_eq!(Keys::read(&told.token()), told);
    }

    #[test]
    fn the_list_is_the_machines_that_sign_and_the_devices_not_removed() {
        use crate::joining::tests::{machine, pair};
        use banda_kernel::devices::Devices;
        let ((_at_arc, arc), (_at_mac, mac)) = (machine(), machine());
        let key = URL_SAFE_NO_PAD.encode([9; 32]);
        let phone = arc.add_as(crate::tests::add(&key, "Phone"), None, arc.0.owner);
        let phone = phone.unwrap().id;
        let told = || arc.vouches();
        assert_eq!(told().machines, [arc.host_key()]);
        assert!(told().devices.contains(&[9; 32]));
        pair(&arc, &mac);
        assert!(told().machines.contains(&mac.host_key()) && told().machines.len() == 2);
        arc.remove(crate::invited::Owner::machine(), phone, None)
            .unwrap();
        assert!(!told().devices.contains(&[9; 32]));
        let gone = mac.host_key_text();
        arc.remove_machine(crate::invited::Owner::machine(), &gone, None)
            .unwrap();
        assert_eq!(told().machines, [arc.host_key()]);
    }
}
