//! The list this machine tells its relay of its network (ADR 0177,
//! decision 6, and ADR 0178, as amended 2026-12-21): the host keys of the
//! machines that sign for it and the keys of its devices, so the relay lets
//! them in while a machine it lets in names them. Only a network's first
//! machine is listed on the relay by hand. How it is told is the relay's
//! adapter's (`relayed.rs`); its form and its bounds are those of Banda's
//! relay, the program of Banda Cloud's (`relay/` in 0x1oceanlabs/banda-cloud).
//!
//! An invitation open here names its pass with the devices (#4960): a key
//! its secret makes, which the device it is for dials by through the
//! relay before it is paired. The pass is only ever a stranger at the
//! door, where the device asks by its own key; it is never paired, never
//! written, and is told no more once the invitation is used or gone.

use crate::invited::Invited;
use crate::{Paired, key_bytes, now_ms};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::hkdf;
use std::net::IpAddr;
use tokio::sync::watch;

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
    /// The passes of open invitations left out, as the devices fill the
    /// relay's bound.
    pub(crate) passes_left: usize,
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
            passes_left: 0,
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

    /// What the log says of the passes left out, once until they fit
    /// again, `said` keeping whether it said so.
    pub(crate) fn passes_said(&self, said: &mut bool) -> Option<String> {
        let left = self.passes_left;
        let first = left > 0 && !std::mem::replace(said, true);
        *said &= left > 0;
        first.then(|| {
            format!(
                "{left} open invitations are not told to the relay: the network's own devices \
                 fill its bound of {DEVICES_MOST}, so a device they are for comes in on the \
                 same network as this machine, or over its tailnet"
            )
        })
    }
}

/// What the pass of an invitation is made from: its secret, by
/// HKDF-SHA256 with no salt and this info. A device reads the secret from
/// the invitation's link (`#<host key>.<secret>`) and makes the same.
const PASS_INFO: &[u8] = b"banda-relay-pass/1";

/// The seed of the pass key an invitation's `secret` makes: Ed25519's 32
/// bytes, as a device's seed is.
pub(crate) fn pass_seed(secret: &[u8; 32]) -> [u8; 32] {
    let made = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]).extract(secret);
    let mut seed = [0; 32];
    // Neither fails: 32 bytes is one block of SHA-256.
    (made.expand(&[PASS_INFO], hkdf::HKDF_SHA256))
        .and_then(|okm| okm.fill(&mut seed))
        .expect("32 bytes of HKDF-SHA256");
    seed
}

/// The pass key an invitation's `secret` makes, which the relay is told.
pub(crate) fn pass_key(secret: &[u8; 32]) -> [u8; 32] {
    *crate::dialled::Seed(pass_seed(secret))
        .secret()
        .public()
        .as_bytes()
}

impl Paired {
    /// Counts the changes that may change what [`Paired::vouches`] says:
    /// the record's, and the invitations'. Ends as either ends, as both
    /// do with `Paired`.
    pub(crate) fn vouching(&self) -> watch::Receiver<u64> {
        let (mut kept, mut invited) = (self.changes(), self.0.invitations.changed.subscribe());
        let (says, said) = watch::channel(0);
        tokio::spawn(async move {
            loop {
                let ended = tokio::select! {
                    changed = kept.changed() => changed.is_err(),
                    changed = invited.changed() => changed.is_err(),
                    () = says.closed() => true,
                };
                if ended {
                    return;
                }
                says.send_modify(|count| *count += 1);
            }
        });
        said
    }

    /// The pass keys of the invitations open now: in their time, and the
    /// device that used one not answered yet, which come first.
    pub(crate) fn passes(&self) -> Vec<[u8; 32]> {
        let now = now_ms();
        let invitations = self.0.invitations.lock().unwrap();
        // Of the owner's own devices alone: a member's is told to no
        // relay yet (#4970), and would be paired, yet kept out of it.
        let owners = |one: &&Invited| one.holds.owners(self.0.owner);
        let mut open: Vec<&Invited> = (invitations.iter())
            // One a device asks by now is kept past its time, until it heard.
            .filter(|one| (one.until > now || one.used_by.is_some()) && one.kept(now))
            .filter(|one| !one.answered)
            .filter(owners)
            .collect();
        // Those a device asks by now first, as the bound leaves room.
        open.sort_by_key(|one| one.used_by.is_none());
        open.into_iter().map(|one| one.pass).collect()
    }

    /// The device of `key` comes in by its own key, so it heard it is
    /// paired: the pass of the invitation it used is told no more. Until
    /// then the pass stays as long as the invitation is kept, as the door's
    /// answer may not have reached it.
    pub(crate) fn heard_in(&self, key: &str) {
        let mut invitations = self.0.invitations.lock().unwrap();
        let mut heard = false;
        for one in invitations.iter_mut() {
            if one.used_by.as_deref() == Some(key) && !one.answered {
                (one.answered, heard) = (true, true);
            }
        }
        drop(invitations);
        if heard {
            self.invitations_changed();
        }
    }

    /// Waits until the relay this machine tells has taken a list that
    /// names `key`, as the device of that key dials by it once it hears it
    /// is paired, and the relay lets in only the keys it was told. Not
    /// past a dial's time: the device dials again in a while all the same,
    /// and the relay is told on. At once where no relay is told.
    pub(crate) async fn relay_knows(&self, key: &str) {
        let Some(key) = key_bytes(key) else { return };
        let mut told = self.0.invitations.told.subscribe();
        let names =
            |keys: &Option<Keys>| (keys.as_ref()).is_none_or(|keys| keys.devices.contains(&key));
        let within = crate::relayed::DIALS_WITHIN;
        if tokio::time::timeout(within, told.wait_for(names))
            .await
            .is_err()
        {
            tracing::info!(
                ?within,
                "a device came in by an invitation before the relay took its key: it is answered now, and comes through the relay once the relay has"
            );
        }
    }

    /// The keys this machine tells its relay now, which
    /// [`Paired::vouching`] says may have changed.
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
        drop(known);
        // The passes of open invitations, as the bound leaves room for
        // them: the network's own devices come first.
        let passes = self.passes();
        let room = DEVICES_MOST.saturating_sub(devices.len());
        let passes_left = passes.len().saturating_sub(room);
        devices.extend(passes.into_iter().take(room));
        devices.sort_unstable();
        devices.dedup();
        Keys {
            machines,
            devices,
            passes_left,
        }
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

/// Whether Banda's relay refused a telling for `reason` as one came from
/// this machine less than a second before: the list it took stands.
pub(crate) fn too_soon(reason: &str) -> bool {
    reason == "told again too soon"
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
            passes_left: 0,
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

    /// The pass an invitation's secret makes, as a device makes it too:
    /// what this test pins, the phone's test pins alike.
    #[test]
    fn an_invitations_pass_is_its_secrets_hkdf() {
        let secret = [7; 32];
        assert_eq!(
            URL_SAFE_NO_PAD.encode(pass_seed(&secret)),
            PASS_SEED_OF_SEVENS
        );
        assert_eq!(
            URL_SAFE_NO_PAD.encode(pass_key(&secret)),
            PASS_KEY_OF_SEVENS
        );
        assert_ne!(pass_seed(&secret), pass_seed(&[8; 32]));
    }

    const PASS_SEED_OF_SEVENS: &str = "HmHoNHmr1sksUgmGuAzokbwGOYEP9CBAvoHzJY90Qq4";
    const PASS_KEY_OF_SEVENS: &str = "-axrhc76lrLy7RSWxQsSB-wRbIT2wIhWKRnGKhIPB8I";

    /// Open invitations' passes fill what the network's devices leave of
    /// the relay's bound, those left out said once until they fit.
    #[test]
    fn passes_fill_what_the_devices_leave_of_the_bound() {
        use crate::joining::tests::machine;
        let (_at, arc) = machine();
        for n in 0..DEVICES_MOST - 2 {
            let key = URL_SAFE_NO_PAD.encode([n.to_le_bytes(), [0; 8], [0; 8], [1; 8]].concat());
            let add = crate::tests::add(&key, "Phone");
            arc.add_as(add, None, arc.0.owner).unwrap();
        }
        let invite = || arc.invite(None, arc.0.owner, None, None).unwrap().0;
        let (first, _second, _third) = (invite(), invite(), invite());
        let told = arc.vouches();
        assert_eq!((told.devices.len(), told.passes_left), (DEVICES_MOST, 1));
        assert!(told.too_large().is_none());
        let mut said = false;
        let left = told.passes_said(&mut said).unwrap();
        assert!(
            left.starts_with("1 open invitations are not told"),
            "{left}"
        );
        assert_eq!(told.passes_said(&mut said), None, "said once");
        arc.uninvite(&first).unwrap();
        let fits = arc.vouches();
        assert_eq!((fits.devices.len(), fits.passes_left), (DEVICES_MOST, 0));
        assert_eq!(fits.passes_said(&mut said), None);
        assert!(
            told.passes_said(&mut said).is_some(),
            "said again once it fit"
        );
    }
}
