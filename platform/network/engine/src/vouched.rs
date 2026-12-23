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

use crate::{Paired, key_bytes, now_ms};
use banda_kernel::DeviceId;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::hkdf;
use std::net::IpAddr;
use tokio::sync::watch;

/// The most machines and devices one telling names, as Banda's relay
/// takes them.
const MACHINES_MOST: usize = 64;
pub(crate) const DEVICES_MOST: usize = 448;
/// The most passes one telling names, as Banda's relay takes them, each
/// for five minutes at most: no invitation is open for longer.
pub(crate) const PASSES_MOST: usize = 8;
const _: () = assert!(crate::INVITED_FOR <= 5 * 60 * 1000);

/// A pass on the wire: its key, then the milliseconds it has left.
const PASS_BYTES: usize = 32 + 8;

/// An invitation's temporary public key and its deadline in Unix milliseconds.
/// The relay is told the time it has left, so no two clocks need agree.
pub(crate) type PassKey = ([u8; 32], i64);

/// What the relay last took. A first list still on its way is different
/// from a relay which takes no list, or only machines and devices.
#[derive(Default)]
pub(crate) enum Latest {
    #[default]
    Pending,
    NoList(String),
    /// It takes the network's list and no passes, and has not taken the
    /// list without them yet.
    NoPasses(String),
    Devices(String, Keys),
    Taken(String, Keys),
}

/// Whether an invitation's link at the relay lets a new device in, by its
/// pass there (`Paired::relay_for_link`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LetsIn {
    /// It took the pass, or goes by no list of the network's.
    Yes,
    /// It has yet to say, and is told the pass.
    Unsaid,
    /// It has yet to say, and is told no such pass.
    Unlikely,
    /// It is told nothing, of a network too large for it, and so never
    /// says: one of no list may let it in still.
    Untold,
    /// It is known to lack the pass.
    No,
}

impl Latest {
    /// Whether the relay at `at` is known to lack `pass`: it said it lets
    /// in by the network's list, and has not taken that pass. Not known
    /// before its word.
    fn lacks(&self, at: &str, pass: &PassKey) -> bool {
        match self {
            Latest::Pending | Latest::NoList(_) => false,
            Latest::NoPasses(of) | Latest::Devices(of, _) => of == at,
            Latest::Taken(of, keys) => of == at && !keys.passes.contains(pass),
        }
    }
}

/// The keys a network tells its relay: of its machines that sign, this
/// one's with them, and of the devices not removed and not among its
/// machines, as a key named as both is a machine: the network's own, then
/// those of this machine's members, whom no other machine of the network
/// names (#5168).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Keys {
    pub(crate) machines: Vec<[u8; 32]>,
    pub(crate) devices: Vec<[u8; 32]>,
    /// The members' devices left out, as the relay's bound has no place
    /// for them.
    pub(crate) devices_left: usize,
    /// A pass and when it runs out, in Unix milliseconds. A relay must
    /// be able to drop it while the machine that told it is offline.
    pub(crate) passes: Vec<PassKey>,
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
    /// bytes one after another, in base64url, or with passes
    /// `keys2.<machines>.<devices>.<passes>`, each pass its key and the
    /// milliseconds it has left, big endian. The ordinary list is kept
    /// across restarts; a pass is never on it, even where an older relay
    /// takes no passes.
    pub(crate) fn token(&self) -> String {
        let machines = URL_SAFE_NO_PAD.encode(self.machines.concat());
        let devices = URL_SAFE_NO_PAD.encode(self.devices.concat());
        if self.passes.is_empty() {
            return format!("keys1.{machines}.{devices}");
        }
        let now = now_ms();
        let mut bytes = Vec::with_capacity(self.passes.len() * PASS_BYTES);
        for (key, until) in &self.passes {
            bytes.extend_from_slice(key);
            bytes.extend_from_slice(&((until - now).max(0) as u64).to_be_bytes());
        }
        let passes = URL_SAFE_NO_PAD.encode(bytes);
        format!("keys2.{machines}.{devices}.{passes}")
    }

    /// The keys a token names, as the relay reads them, a pass's deadline
    /// by this clock.
    #[cfg(test)]
    pub(crate) fn read(token: &str) -> Keys {
        let (normal, passes) = match token.strip_prefix("keys2.") {
            None => (token.strip_prefix("keys1.").unwrap(), Vec::new()),
            Some(rest) => {
                let (normal, text) = rest.rsplit_once('.').unwrap();
                let bytes = URL_SAFE_NO_PAD.decode(text).unwrap();
                let passes = bytes
                    .chunks(PASS_BYTES)
                    .map(|record| {
                        let (key, left) = record.split_at(32);
                        let left = u64::from_be_bytes(left.try_into().unwrap());
                        (key.try_into().unwrap(), now_ms() + left as i64)
                    })
                    .collect();
                (normal, passes)
            }
        };
        let (machines, devices) = normal.split_once('.').unwrap();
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
            devices_left: 0,
            passes,
            passes_left: 0,
        }
    }

    /// These keys as told to a relay that reads no passes, where
    /// `ordinary_only`.
    pub(crate) fn told_as(self, ordinary_only: bool) -> Keys {
        match ordinary_only {
            true => Keys {
                passes: vec![],
                ..self
            },
            false => self,
        }
    }

    /// The keys of its passes.
    #[cfg(test)]
    pub(crate) fn pass_keys(&self) -> Vec<[u8; 32]> {
        self.passes.iter().map(|(key, _)| *key).collect()
    }

    pub(crate) fn count(&self) -> usize {
        self.machines.len() + self.devices.len() + self.passes.len()
    }

    /// The relay takes the whole ordinary list or refuses. Only a
    /// pass that expired on the way can be missing from the count.
    pub(crate) fn taken(&self, reason: &str) -> bool {
        let Some(count) = reason
            .strip_prefix("keys1 taken ")
            .and_then(|n| n.parse::<usize>().ok())
        else {
            return false;
        };
        (self.devices.len() + self.machines.len()..=self.count()).contains(&count)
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

    /// What the log says of the passes and the members' devices left out,
    /// once until all fit again, `said` keeping whether it said so.
    pub(crate) fn left_said(&self, said: &mut bool) -> Option<String> {
        let (passes, devices) = (self.passes_left, self.devices_left);
        let left = passes + devices > 0;
        let first = left && !std::mem::replace(said, true);
        *said &= left;
        first.then(|| {
            format!(
                "{passes} open invitations and {devices} members' devices are not told to the \
                 relay: there is no room for them among {DEVICES_MOST} devices, so those devices \
                 come in over this machine's tailnet"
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

    /// Used passes whose device has been added need one place until
    /// that device comes in. Each fresh pass needs two, one for the
    /// device it lets in. Reserve both so the answer can reach it. The
    /// owner's come first, and one that lets in a member's device is told
    /// only where the members' devices among `devices` left it a place.
    fn passes(&self, devices: &[[u8; 32]]) -> (Vec<PassKey>, usize) {
        let now = now_ms();
        let invitations = self.0.invitations.lock().unwrap();
        let owner = self.0.owner;
        let mut open: Vec<_> = (invitations.iter())
            .filter(|one| one.until > now && !one.answered)
            .collect();
        // Of each, one a device asks by now comes before one no device
        // has used.
        open.sort_by_key(|one| (!one.holds.owners(owner), one.used_by.is_none()));
        let all = open.len();
        let (paired, mut waiting): (Vec<_>, Vec<_>) = open.into_iter().partition(|one| {
            one.used_by
                .as_deref()
                .and_then(key_bytes)
                .is_some_and(|key| devices.binary_search(&key).is_ok())
        });
        let owners = waiting.partition_point(|one| one.holds.owners(owner));
        waiting.truncate(owners + members_room(devices.len()));
        let room = DEVICES_MOST.saturating_sub(devices.len());
        let shown =
            (paired.len().min(room) + room.saturating_sub(paired.len()) / 2).min(PASSES_MOST);
        let passes: Vec<_> = paired
            .into_iter()
            .chain(waiting)
            .take(shown)
            .map(|one| (one.pass, one.until))
            .collect();
        let left = all - passes.len();
        (passes, left)
    }

    /// The device of `key` comes in by its own key, so it heard it is
    /// paired: the pass of the invitation it used is told no more. Until
    /// then the pass stays until the invitation expires, as the door's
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

    /// The relay at which to give out a link. The list can reach it while
    /// the doors are looked up. Allow four seconds in all, so losing the
    /// relay cannot take the tailnet away. Only the current relay's word
    /// counts, even when the Person names another as we wait.
    ///
    /// With it, whether it lacks this invitation's pass: one that takes the
    /// network's list, and was not told the pass or takes none. A link
    /// there may yet let in a device whose own key it knows.
    pub(crate) async fn relay_for_link(
        &self,
        pass: PassKey,
        started: tokio::time::Instant,
    ) -> Option<(String, LetsIn)> {
        let mut named = self.0.relay.get()?.clone();
        let mut told = self.0.invitations.told.subscribe();
        let mut invitations = self.0.invitations.changed.subscribe();
        let mut devices = self.changes();
        let by = started + std::time::Duration::from_secs(4);
        loop {
            let at = named
                .borrow_and_update()
                .as_deref()
                .and_then(crate::log::relay_said)?;
            let url = reqwest::Url::parse(&at).ok()?;
            if !may_tell(&url) {
                return Some((at, LetsIn::Yes));
            }
            // One dropped, or left out for room, is on no list to wait for.
            let now = self.vouches();
            let untold = now.too_large().is_some();
            if untold || !now.passes.contains(&pass) {
                let lets_in = match &*told.borrow() {
                    Latest::NoList(of) if *of == at => LetsIn::Yes,
                    last if last.lacks(&at, &pass) => LetsIn::No,
                    _ if untold => LetsIn::Untold,
                    _ => LetsIn::Unlikely,
                };
                return Some((at, lets_in));
            }
            let ready = told.wait_for(|last| match last {
                Latest::Pending => false,
                Latest::NoList(origin) | Latest::NoPasses(origin) | Latest::Devices(origin, _) => {
                    origin == &at
                }
                Latest::Taken(origin, keys) => origin == &at && keys.passes.contains(&pass),
            });
            tokio::select! {
                biased;
                _ = tokio::time::sleep_until(by) => return Some((at, LetsIn::Unsaid)),
                changed = named.changed() => if changed.is_err() {
                    return Some((at, LetsIn::Yes));
                },
                // A dropped pass, or one crowded out by another device,
                // may never appear on any list.
                _ = invitations.changed() => continue,
                _ = devices.changed() => continue,
                last = ready => {
                    let lacks = last.is_ok_and(|last| last.lacks(&at, &pass));
                    return Some((at, if lacks { LetsIn::No } else { LetsIn::Yes }));
                }
            }
        }
    }

    /// Waits until the relay this machine tells has taken a list that
    /// names the key of `device`, let in by an invitation, as it dials by
    /// that key once it hears it is paired, and the relay lets in only the
    /// keys it was told. Not past a dial's time, nor past
    /// [`crate::invited::Invited::answer_by`]: the device dials again in a
    /// while all the same, and the relay is told on. At once where no relay
    /// is told, or none will be told that key, as a member's there is no
    /// place for.
    pub(crate) async fn relay_knows(&self, device: DeviceId) {
        let Some((key, answer_by)) = self.came_by(device) else {
            return;
        };
        let mut told = self.0.invitations.told.subscribe();
        let names = |last: &Latest| match last {
            Latest::Pending | Latest::NoList(_) | Latest::NoPasses(_) => true,
            Latest::Devices(_, keys) | Latest::Taken(_, keys) => keys.devices.contains(&key),
        };
        let left = std::time::Duration::from_millis((answer_by - now_ms()).max(0) as u64);
        let within = crate::relayed::DIALS_WITHIN.min(left);
        if within.is_zero() || !self.vouches().devices.contains(&key) {
            return;
        }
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
        // This machine's members' come after the network's own, and leave
        // each open invitation its pass and the device it lets in: they
        // never make the list too large to be told, nor keep the owner's
        // new device out. The longest paired come first, so a new one puts
        // out none that comes in by it.
        let theirs: Vec<[u8; 32]> = (self.listed_apart().iter())
            .filter_map(|one| key_bytes(&one.key))
            .filter(|key| {
                machines.binary_search(key).is_err() && devices.binary_search(key).is_err()
            })
            .collect();
        let room = members_room(devices.len());
        let shown = theirs.len().min(room);
        devices.extend(&theirs[..shown]);
        devices.sort_unstable();
        let (passes, passes_left) = self.passes(&devices);
        Keys {
            machines,
            devices,
            devices_left: theirs.len() - shown,
            passes,
            passes_left,
        }
    }
}

/// The places members' devices have left where `devices` are named: each
/// open invitation keeps two, its pass's and that of the device it lets in.
fn members_room(devices: usize) -> usize {
    DEVICES_MOST.saturating_sub(devices + 2 * PASSES_MOST)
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

/// What Banda's relay refuses a key in that no machine has told it.
pub(crate) const UNKNOWN: &str = "this relay does not know this key";

/// Whether the relay at `url` refused for `reason` a key no machine of
/// the network has told it: Banda's relay, which this network tells, not
/// knowing a key, as a device not paired yet.
pub(crate) fn unknown(url: &reqwest::Url, reason: &str) -> bool {
    may_tell(url) && reason == UNKNOWN
}

/// A relay that takes ordinary lists but predates invitation passes.
pub(crate) fn unread(reason: &str) -> bool {
    reason == "not a word this relay reads"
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
    fn only_a_pass_may_be_missing_from_the_relays_answer() {
        let mut keys = Keys {
            machines: vec![[1; 32]],
            devices: vec![[2; 32]],
            devices_left: 0,
            passes: vec![([3; 32], 1)],
            passes_left: 0,
        };
        assert!(keys.taken("keys1 taken 3"));
        assert!(keys.taken("keys1 taken 2"));
        assert!(!keys.taken("keys1 taken 1"));
        assert!(!keys.taken("keys1 taken 4"));
        assert!(!keys.taken("keys1 taken x"));
        keys.passes.clear();
        assert!(!keys.taken("keys1 taken 3"));
        assert!(keys.taken("keys1 taken 2"));
    }

    #[test]
    fn a_list_past_the_relays_bounds_is_not_told_in_part() {
        let keys = |machines: usize, devices: usize| Keys {
            machines: vec![[1; 32]; machines],
            devices: vec![[2; 32]; devices],
            devices_left: 0,
            passes: vec![],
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

    /// One last place cannot carry a pass and the paired device
    /// side by side. Keep the pass while its answer is travelling.
    #[tokio::test]
    async fn the_last_pairing_does_not_evict_its_own_pass() {
        use crate::tests::{asking, holding};
        use banda_kernel::devices::Devices;
        let (_at, arc) = crate::joining::tests::machine();
        for n in 0..DEVICES_MOST - 2 {
            let key = URL_SAFE_NO_PAD.encode([n.to_le_bytes(), [0; 8], [0; 8], [1; 8]].concat());
            arc.add_as(crate::tests::add(&key, "Phone"), None, arc.0.owner)
                .unwrap();
        }
        let invite = || arc.invite(None, arc.0.owner, None, None).unwrap().1;
        let secret = invite();
        let first = arc.vouches();
        assert_eq!(first.passes.len(), 1);
        let asking = holding(asking(9, "Phone", "AAAA-0009"), &secret);
        arc.ask(asking).unwrap().answer.await.unwrap().unwrap();
        let sent = arc.vouches();
        assert_eq!(sent.devices.len(), DEVICES_MOST - 1);
        assert!(sent.devices.contains(&[9; 32]));
        assert_eq!(sent.passes, first.passes);
        arc.heard_in(&URL_SAFE_NO_PAD.encode([9; 32]));
        assert!(arc.vouches().passes.is_empty());
        invite();
        let last = arc.vouches();
        assert!(last.passes.is_empty());
        assert_eq!(last.passes_left, 1);
        let key = URL_SAFE_NO_PAD.encode([10; 32]);
        arc.add_as(crate::tests::add(&key, "Phone"), None, arc.0.owner)
            .unwrap();
        assert_eq!(arc.vouches().devices.len(), DEVICES_MOST);
    }

    /// #5168: members' devices fill what the network's own and the open
    /// invitations leave of the bound, the longest paired first. A full
    /// list drops theirs before any of the owner's, and is never too large
    /// for them; a member's invitation has a pass only where its device
    /// has a place.
    #[test]
    fn members_devices_take_the_places_the_owners_and_the_invitations_leave() {
        use banda_kernel::{PersonId, access::Role};
        let (_at, arc) = crate::joining::tests::machine();
        let owner = arc.0.owner;
        let ann = PersonId::new();
        // Their keys sort before the owner's, so no order of keys helps.
        let key = |of: u8, n: usize| -> [u8; 32] {
            let mut key = [of; 32];
            key[1..9].copy_from_slice(&n.to_be_bytes());
            key
        };
        let pair = |key: [u8; 32], person: PersonId| {
            let add = crate::tests::add(&URL_SAFE_NO_PAD.encode(key), "Phone");
            arc.add_as(add, None, person).unwrap().id
        };
        let kept = 2 * PASSES_MOST;
        let owners = 400;
        for n in 0..owners {
            pair(key(200, n), owner);
        }
        let places = DEVICES_MOST - kept - owners;
        let invite = |person: PersonId, role: Option<Role>| {
            let name = role.map(|_| "Ann".to_owned());
            arc.invite(None, person, role, name).unwrap().0
        };
        let first = pair(key(1, 999), ann);
        for n in 1..places - 1 {
            pair(key(1, n), ann);
        }
        // One place is left, for one member's invitation; the owner's own
        // have theirs apart.
        let one = invite(owner, Some(Role::Member));
        let two = invite(ann, None);
        invite(owner, None);
        let told = arc.vouches();
        assert_eq!((told.passes.len(), told.passes_left), (2, 1));
        assert_eq!(
            (told.devices.len(), told.devices_left),
            (owners + places - 1, 0)
        );
        for id in [one, two] {
            arc.uninvite(&id).unwrap();
        }

        for n in 0..5 {
            pair(key(2, n), ann);
        }
        invite(ann, None);
        while arc.0.invitations.lock().unwrap().len() < crate::INVITED_MOST {
            invite(owner, None);
        }
        let told = arc.vouches();
        assert!(told.too_large().is_none());
        assert_eq!(told.devices.len(), DEVICES_MOST - kept);
        assert_eq!(told.devices_left, 4);
        let has = |of: u8| told.devices.iter().filter(|one| one[0] == of).count();
        assert_eq!((has(200), has(1), has(2)), (owners, places - 1, 1));
        assert!(told.devices.contains(&key(1, 999)) && told.devices.contains(&key(2, 0)));
        assert!(told.devices.is_sorted());
        // Each of the owner's invitations keeps its places, theirs none.
        assert_eq!(told.passes.len(), PASSES_MOST - 1);
        assert_eq!(told.passes_left, 1);
        let mut said = false;
        let left = told.left_said(&mut said).unwrap();
        assert!(
            left.starts_with("1 open invitations and 4 members' devices are not told"),
            "{left}"
        );

        // One of theirs that goes gives its place to the next; the owner's
        // own push theirs out, never the other way.
        arc.remove_apart(first, None).unwrap();
        assert!(arc.vouches().devices.contains(&key(2, 1)));
        for n in 0..DEVICES_MOST - owners {
            pair(key(201, n), owner);
        }
        let told = arc.vouches();
        assert!(told.too_large().is_none());
        assert_eq!((told.devices.len(), told.passes.len()), (DEVICES_MOST, 0));
        assert!(told.devices.iter().all(|one| one[0] >= 200));
    }

    /// A clock set back can leave more invitations open than the relay
    /// reads passes: the rest wait, and the telling is still taken.
    #[test]
    fn no_more_passes_than_the_relay_reads() {
        let (_at, arc) = crate::joining::tests::machine();
        let invite = || arc.invite(None, arc.0.owner, None, None).unwrap().0;
        let first = invite();
        for _ in 1..crate::INVITED_MOST {
            invite();
        }
        let until = |set: Option<i64>| {
            let mut list = arc.0.invitations.lock().unwrap();
            let one = list.iter_mut().find(|one| one.id == first).unwrap();
            // Used, and not answered yet: kept past its time.
            one.used_by = Some(URL_SAFE_NO_PAD.encode([9; 32]));
            std::mem::replace(&mut one.until, set.unwrap_or(now_ms() - 1))
        };
        let was = until(None);
        invite();
        until(Some(was));
        let told = arc.vouches();
        assert_eq!((told.passes.len(), told.passes_left), (PASSES_MOST, 1));
    }

    /// Open invitations' passes fill what the network's devices leave of
    /// the relay's bound, those left out said once until they fit.
    #[tokio::test(start_paused = true)]
    async fn passes_fill_what_the_devices_leave_of_the_bound() {
        use crate::joining::tests::machine;
        use std::time::Duration;
        use tokio::time::{Instant, timeout};
        let (_at, arc) = machine();
        for n in 0..DEVICES_MOST - 4 {
            let key = URL_SAFE_NO_PAD.encode([n.to_le_bytes(), [0; 8], [0; 8], [1; 8]].concat());
            let add = crate::tests::add(&key, "Phone");
            arc.add_as(add, None, arc.0.owner).unwrap();
        }
        let invite = || arc.invite(None, arc.0.owner, None, None).unwrap().0;
        let (first, _second, _third) = (invite(), invite(), invite());
        let told = arc.vouches();
        assert_eq!(
            (told.devices.len() + told.passes.len(), told.passes_left),
            (DEVICES_MOST - 2, 1)
        );
        assert!(told.too_large().is_none());
        assert_eq!(
            (told.devices.len(), told.passes.len()),
            (DEVICES_MOST - 4, 2)
        );
        let sent = Keys::read(&told.token());
        assert_eq!(sent.devices, told.devices);
        assert_eq!(sent.pass_keys(), told.pass_keys());
        for ((_, sent), (_, told)) in sent.passes.iter().zip(&told.passes) {
            assert!((told - 1_000..=told + 1_000).contains(sent), "by time left");
        }
        let mut said = false;
        let left = told.left_said(&mut said).unwrap();
        assert!(
            left.starts_with("1 open invitations and 0 members' devices are not told"),
            "{left}"
        );
        assert_eq!(told.left_said(&mut said), None, "said once");
        arc.uninvite(&first).unwrap();
        let fits = arc.vouches();
        assert_eq!(
            (fits.devices.len() + fits.passes.len(), fits.passes_left),
            (DEVICES_MOST - 2, 0)
        );
        assert_eq!(fits.left_said(&mut said), None);
        assert!(
            told.left_said(&mut said).is_some(),
            "said again once it fit"
        );

        // The last pass fits now. A new device uses the room it needs
        // before the relay answers, so its maker need wait no longer.
        let (_set, relay) = watch::channel(Some("https://relay.banda.so".to_owned()));
        arc.0.relay.set(relay).unwrap();
        let pass = *fits.passes.last().unwrap();
        let read = arc.relay_for_link(pass, Instant::now());
        tokio::pin!(read);
        let soon = Duration::from_millis(100);
        assert!(timeout(soon, &mut read).await.is_err());
        let key = URL_SAFE_NO_PAD.encode([10; 32]);
        arc.add_as(crate::tests::add(&key, "Phone"), None, arc.0.owner)
            .unwrap();
        assert_eq!(arc.vouches().passes_left, 1);
        // A relay that goes by the list lacks it, and one with no list
        // lets in any key.
        let at = arc.relay().unwrap();
        let told = &arc.0.invitations.told;
        told.send_replace(Latest::Taken(at.clone(), arc.vouches()));
        let lacks = timeout(soon, read).await.unwrap();
        assert_eq!(lacks, Some((at.clone(), LetsIn::No)));
        told.send_replace(Latest::NoList(at.clone()));
        let read = arc.relay_for_link(pass, Instant::now());
        let listless = timeout(soon, read).await.unwrap();
        assert_eq!(listless, Some((at.clone(), LetsIn::Yes)));
        // Left out, and no word from the relay yet: the door's comes first,
        // and nothing is said to be refused (#5174).
        told.send_replace(Latest::Pending);
        let read = arc.relay_for_link(pass, Instant::now());
        let unsaid = timeout(soon, read).await.unwrap();
        assert_eq!(unsaid, Some((at.clone(), LetsIn::Unlikely)));
        // Told nothing of a network too large for it, it never says.
        for n in 11..15 {
            let add = crate::tests::add(&URL_SAFE_NO_PAD.encode([n; 32]), "Phone");
            arc.add_as(add, None, arc.0.owner).unwrap();
        }
        assert!(arc.vouches().too_large().is_some());
        let read = arc.relay_for_link(pass, Instant::now());
        let never = timeout(soon, read).await.unwrap();
        assert_eq!(never, Some((at, LetsIn::Untold)));
    }
}
