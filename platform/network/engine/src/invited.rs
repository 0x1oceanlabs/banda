//! Invitations (ADR 0152, decision 3; ADR 0179, decision 15), and the
//! devices of members other than this machine's owner, which an
//! invitation lets in: they are kept apart from the network's log, which
//! is the owner's own network, in `members-devices.json`, and each acts as
//! its member. A device is looked up here over both stores, and only the
//! owner's proof ([`Owner`]) writes the network's log.

use super::*;

mod link;
mod network;
mod pending;
mod used;

pub(crate) use network::Persons;
pub use network::{Claimed, LetIn};
pub(crate) use pending::Pending;
pub use used::Used;

/// A device `network.add` pairs: by its key, as the Person or a program
/// names it.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Add {
    /// Its public key: Ed25519, 32 bytes, as base64url.
    pub(crate) key: String,
    /// What the Person reads it by.
    pub(crate) name: String,
    pub(crate) kind: DeviceKind,
    /// The origin of the page it pairs from; none for a program with no
    /// page.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) origin: Option<String>,
    /// It is this machine's own window: it pairs from Banda's window's
    /// origin.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) here: bool,
    /// The Person adds back a device that was removed here, as only they
    /// do, or main's development page, this machine's own window too,
    /// pairs itself again: no other program pairs one again (#4646).
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) again: bool,
}

/// What an invitation a device holds says: who made it, by which
/// device's session, and the role it offers, with the name of the Person
/// it is for.
#[derive(Clone)]
pub(super) struct Holds {
    /// The device whose session made it; none for the console.
    pub(super) by: Option<DeviceId>,
    /// The Person who made it: the device it lets in is theirs, where it
    /// offers no role.
    pub(super) person: PersonId,
    /// The role it offers a Person new to this machine; none for a device
    /// of its maker's.
    pub(super) role: Option<Role>,
    /// The name the others see the Person it brings by, with a role.
    pub(super) name: Option<String>,
}

/// The invitations made and not used yet, with what the relay is told
/// of them: each open one's pass key, so a device it is for comes
/// through the relay before it is paired (#4960).
#[derive(Default)]
pub(super) struct Invitations {
    open: Mutex<Vec<Invited>>,
    /// Counts the invitations made, used and gone: the relay is told anew.
    pub(crate) changed: watch::Sender<u64>,
    /// What the relay last took, while one is told.
    pub(crate) told: watch::Sender<vouched::Latest>,
    /// Held while a device is paired by one, from the look that it still
    /// lets that device in until it is used: no two come in by one at
    /// once. So is it while one the kernel did not take in is taken back.
    pairing: Mutex<()>,
}

impl std::ops::Deref for Invitations {
    type Target = Mutex<Vec<Invited>>;
    fn deref(&self) -> &Self::Target {
        &self.open
    }
}

/// An invitation as it waits to be used.
pub(super) struct Invited {
    /// What the machine and the window tell it by: no secret.
    pub(super) id: String,
    pub(super) secret: [u8; 32],
    /// The pass key its secret makes, which the relay is told.
    pub(super) pass: [u8; 32],
    pub(super) until: i64,
    /// What it says: who made it, and what it offers.
    pub(super) holds: Holds,
    /// The key of the device it let in, which alone it lets in again
    /// until its time is out, as where the door's word was lost on the
    /// way; none while no device used it.
    pub(super) used_by: Option<String>,
    /// That device, once it is paired: `network.list` says it.
    pub(super) device: Option<DeviceId>,
    /// The kernel has yet to say whether that device may come in
    /// (`Members::admit`), from before its record is written: paired, it is
    /// not in yet. Never for the owner's own, whose right nobody takes.
    asked: Option<Word>,
    /// When that word came; 0 before it.
    word_at: i64,
    /// It was called back, or dropped, while the kernel was asked: it is kept
    /// until the kernel's word, and lets no one in by it again.
    called_back: bool,
    /// That device came in by its own key, so it heard it is paired: its
    /// pass is told no more.
    pub(super) answered: bool,
    /// What it keeps of the networks devices bring by it.
    network: network::Networks,
}

/// Who waits for the kernel's word on the device of an invitation.
#[derive(Default)]
struct Word {
    /// Who asked again as that device meanwhile.
    hears: Vec<oneshot::Sender<Result<Came, Refusal>>>,
    /// Who calls it back meanwhile, or another its device holds: each told
    /// whether the device is in, whatever is left here by then.
    calls: Vec<oneshot::Sender<Result<(), Refusal>>>,
}

impl Holds {
    /// Whether it lets in a device of `owner`'s own, this machine's owner:
    /// it offers no role, and is theirs.
    pub(super) fn owners(&self, owner: PersonId) -> bool {
        self.role.is_none() && self.person == owner
    }

    /// Whether it lets in a further device of a member's own, one other
    /// than `owner`: any member may make it, as only an admin offers a role.
    fn members(&self, owner: PersonId) -> bool {
        self.role.is_none() && self.person != owner
    }
}

impl Invited {
    /// Whether the machine keeps it at `now`: until its time is out, and
    /// one a device used as long again, from the kernel's word where that
    /// came later, for the window that made it to read who came at its last
    /// moment, and who calls it back to hear that one did; and one the kernel
    /// is asked by till its word, as that is known by it alone.
    pub(super) fn kept(&self, now: i64) -> bool {
        let until = match self.used_by {
            Some(_) => self.until.max(self.word_at) + INVITED_FOR,
            None => self.until,
        };
        self.is_asked() || until > now
    }
}

/// What `network.invite` is asked: the role it offers a Person new to
/// this machine, with the name the others will see them by; or none, for
/// a device of the caller's own.
#[derive(Debug, Default, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Inviting {
    #[ts(optional)]
    role: Option<Role>,
    /// Their name, as the others will see it: needed with a role, and
    /// at most [`banda_kernel::MEMBER_NAME_MOST`] characters.
    #[ts(optional)]
    name: Option<String>,
}

/// An invitation, by what `network.invite` answered it is told by: the
/// one `network.uninvite` drops, and whose secret `network.invitation`
/// reads.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct InvitationId {
    id: String,
}

/// What `network.invite` answers: what the invitation is told by, and
/// never its secret, as the command's receipt keeps this answer for
/// thirty days; `network.invitation` reads the secret by `id`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Invitation {
    /// This machine's host key, which the device holds its door to.
    pub host_key: String,
    /// What `network.list` tells it by, as it says which device it let
    /// in (`invited`), and `network.invitation` reads its secret by. None
    /// from an engine before it said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id: Option<String>,
    /// When its time is out, in ms since the epoch.
    #[ts(type = "number")]
    pub until: i64,
    /// The device whose session made it, as the device it lets in names
    /// it (`added_by`); none for this machine's console.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by: Option<DeviceId>,
}

/// What `network.invitation` answers: the invitation's secret, as the
/// Person hands it to the device it is for. A `call`'s answer, kept by no
/// receipt.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Link {
    /// What the device proves it holds as it asks: 32 random bytes, as
    /// base64url.
    pub secret: String,
    /// The invitation as a link: first, where machine.toml names a relay,
    /// one through it, `https://<relay>/#<host key>.<secret>` (ADR 0177,
    /// decision 5), which reaches this machine from any network; then one
    /// for each place its door is served beyond loopback,
    /// `https://<door>/#<host key>.<secret>`. The relay's is the last where
    /// the relay is known to lack the invitation's pass (#5168).
    pub links: Vec<String>,
    /// The one of `links` that goes through the relay, as it stands there;
    /// none where none does. It opens nothing in a browser yet: Banda on
    /// the device takes it (#5382). An engine from before it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub relay_link: Option<String>,
    /// The relay is known to lack the invitation's pass, so its link lets
    /// no new device in: a door's does, where `links` has one (#5174). An
    /// engine from before it does not say.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub relay_refuses: bool,
    /// The first link goes through the relay, which has yet to say whether
    /// it takes the invitation's pass: read again, the link says so once it
    /// has (#5222). An engine from before it does not say.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub relay_silent: bool,
}

/// With no params at all it reads as with no role, as it took none
/// before it took a role.
impl<'de> Deserialize<'de> for Inviting {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Default, Deserialize)]
        struct Said {
            #[serde(default)]
            role: Option<Role>,
            #[serde(default)]
            name: Option<String>,
        }
        let said = Option::<Said>::deserialize(deserializer)?.unwrap_or_default();
        Ok(Self {
            role: said.role,
            name: said.name,
        })
    }
}

impl Paired {
    /// Makes an invitation by `by`'s session, none for the console, of
    /// `person`, offering `role` or none: what it is told by, its secret,
    /// and when its time is out. It lets one device in.
    pub(super) fn invite(
        &self,
        by: Option<DeviceId>,
        person: PersonId,
        role: Option<Role>,
        name: Option<String>,
    ) -> Result<(String, String, i64), Refusal> {
        // A Person new to this machine is named for the others.
        let name = member_name(role, name)?;
        let (mut secret, mut id) = ([0u8; 32], [0u8; 9]);
        let random = SystemRandom::new();
        random.fill(&mut secret).map_err(internal)?;
        random.fill(&mut id).map_err(internal)?;
        let id = URL_SAFE_NO_PAD.encode(id);
        let now = now_ms();
        let until = now + INVITED_FOR;
        let mut invitations = self.0.invitations.lock().unwrap();
        invitations.retain(|one| one.kept(now));
        let holds = Holds {
            by,
            person,
            role,
            name,
        };
        let owner = self.0.owner;
        let open = || (invitations.iter().filter(|one| one.until > now)).map(|one| &one.holds);
        let members = || open().filter(|one| one.members(owner));
        let own = holds.members(owner);
        if own && members().filter(|one| one.person == person).count() >= MEMBER_MOST {
            return Err(Refusal::conflict(
                "You have made too many invitations on this machine. Try again in a few minutes.",
            ));
        }
        if open().count() >= INVITED_MOST || own && members().count() >= MEMBERS_MOST {
            return Err(Refusal::conflict(
                "Too many invitations are open on this machine. Try again in a few minutes.",
            ));
        }
        invitations.push(Invited {
            id: id.clone(),
            secret,
            pass: vouched::pass_key(&secret),
            until,
            holds,
            used_by: None,
            device: None,
            asked: None,
            word_at: 0,
            called_back: false,
            answered: false,
            network: network::Networks::default(),
        });
        drop(invitations);
        self.invitations_changed();
        // Its pass is told no more once its time is out.
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let paired = self.clone();
            runtime.spawn(async move {
                // By the clock `passes` reads, which may be set back.
                while now_ms() < until {
                    let left = (until - now_ms()).max(1) as u64;
                    tokio::time::sleep(std::time::Duration::from_millis(left)).await;
                }
                paired.invitations_changed();
            });
        }
        Ok((id, URL_SAFE_NO_PAD.encode(secret), until))
    }

    /// Says the invitations open here changed: the relay is told their
    /// passes anew.
    pub(crate) fn invitations_changed(&self) {
        self.0.invitations.changed.send_modify(|count| *count += 1);
    }

    /// Holds for the device of `key` the invitation that `proof` proves
    /// on the connection the door gave `nonce`: its ID and its terms.
    /// Refused where it proves none that waits, or one another device used,
    /// where a device would use it first too late for the answer to come
    /// back, or while a device may bring its network by it.
    pub(super) fn invited(
        &self,
        proof: &str,
        nonce: &str,
        key: &str,
    ) -> Result<(String, Holds), Refusal> {
        let proof = URL_SAFE_NO_PAD.decode(proof).map_err(|_| used_up())?;
        let message = devices::invited_message(nonce, key);
        let proves = |one: &Invited| {
            let secret = hmac::Key::new(hmac::HMAC_SHA256, &one.secret);
            hmac::verify(&secret, message.as_bytes(), &proof).is_ok()
        };
        let now = now_ms();
        let mut invitations = self.0.invitations.lock().unwrap();
        invitations.retain(|one| one.kept(now));
        let one = (invitations.iter_mut()).find(|one| one.until > now && proves(one));
        let one = one.ok_or_else(used_up)?;
        let first = one.used_by.is_none();
        if first && one.answer_by() <= now {
            return Err(used_up());
        }
        // Whoever asks is told to come again, and holds nothing.
        if one.network.coming {
            return Err(network::busy());
        }
        if one.called_back || one.used_by.as_deref().is_some_and(|used| used != key) {
            return Err(used_up());
        }
        one.used_by = Some(key.to_owned());
        Ok((one.id.clone(), one.holds.clone()))
    }

    /// What the invitation told by `id` says, while the machine keeps it.
    pub(super) fn holds(&self, id: &str) -> Option<Holds> {
        let invitations = self.0.invitations.lock().unwrap();
        (invitations.iter().find(|one| one.id == id)).map(|one| one.holds.clone())
    }

    /// The invitation that let `device` in, while the machine keeps it, the
    /// last where it used more: the key it came by, and by when its answer
    /// goes.
    pub(crate) fn came_by(&self, device: DeviceId) -> Option<([u8; 32], i64)> {
        let invitations = self.0.invitations.lock().unwrap();
        let one = (invitations.iter())
            .filter(|one| one.device == Some(device))
            .max_by_key(|one| one.until)?;
        Some((key_bytes(one.used_by.as_deref()?)?, one.answer_by()))
    }

    /// Pairs the device of `key` that `proof` says holds an invitation,
    /// as asked on the connection the door gave `nonce`, by `add`'s name,
    /// kind and origin, and answers `answer` once its record is written.
    /// The Person allowed it as they made the invitation, so nobody is
    /// asked. With a role it brings a Person, by the ID the network the
    /// device brings says, where it brings one the door takes, or by one
    /// made now (#2771): where the door is to send that network is said
    /// back. With no role it is its maker's, the owner's in the network's
    /// log.
    pub(super) fn ask_invited(
        &self,
        proof: &str,
        nonce: &str,
        add: Add,
        answer: oneshot::Sender<Result<Came, Refusal>>,
    ) -> Result<Option<oneshot::Sender<Option<Value>>>, Refusal> {
        let key = add.key.clone();
        let (id, holds) = self.invited(proof, nonce, &key)?;
        let brings = holds.role.is_some() && crate::vouching::asked_for();
        if brings {
            self.brings_network(&id)?;
        }
        let (network, brought) = brings.then(oneshot::channel).unzip();
        let (paired, nonce) = (self.clone(), nonce.to_owned());
        tokio::spawn(async move {
            let who = match paired.who_comes(brought, &nonce, &id, &key).await {
                Ok(who) => who,
                Err(refused) => {
                    let _ = answer.send(Err(refused));
                    return;
                }
            };
            // The record is written, and what follows it kept, off the
            // runtime's workers.
            let (pairing, at) = (paired.clone(), key.clone());
            let device = tokio::task::spawn_blocking(move || {
                let _one = pairing.0.invitations.pairing.lock().unwrap();
                if !pairing.still_invited(&id, &at) {
                    return Err(used_up());
                }
                let device = pairing.pair_invited(add, holds, who);
                match &device {
                    Ok(came) => pairing.joined(&at, came.device),
                    // It is not used up by a record that was not kept.
                    Err(_) => pairing.reopened(&id, &at),
                }
                device
            });
            let device = (device.await).unwrap_or_else(|error| Err(internal(error)));
            // Its device went before the door took this answer: a member's
            // is taken back. An owner's stays, and its pass with it until
            // its time is out, so the device that asks again by it then
            // hears who it is here.
            if let Err(Ok(came)) = answer.send(device) {
                let _ = tokio::task::spawn_blocking(move || paired.unpaired(came.device)).await;
            }
        });
        Ok(network)
    }

    /// Whether `key` is the pass of an invitation of this machine whose
    /// time is not out.
    pub(crate) fn invites(&self, key: &[u8; 32]) -> bool {
        let now = now_ms();
        let invitations = self.0.invitations.lock().unwrap();
        (invitations.iter()).any(|one| one.until > now && one.pass == *key)
    }

    /// Ends once `key` is the pass of no open invitation of this machine.
    pub(crate) async fn uninvites(&self, key: &[u8; 32]) {
        let mut changed = self.0.invitations.changed.subscribe();
        while self.invites(key) {
            if changed.changed().await.is_err() {
                return;
            }
        }
    }

    /// The device of `seed`'s key where it is a window's: paired now
    /// from Banda's own origin.
    pub(crate) fn window_device(&self, seed: &crate::dialled::Seed) -> Option<DeviceId> {
        let key = seed.public_text();
        let origin = Some(banda_kernel::api::APP_ORIGIN.to_owned());
        self.paired_as(&key, Some(&origin))
    }

    /// The device of `seed`'s key that brings a machine by this machine's
    /// ssh (`network.bring`): the owner's, this machine's window, from
    /// Banda's own origin, or a `banda` CLI of the Person's, of kind `cli`
    /// from no page (#3380). A program on this machine holds that seed, as
    /// only the method's `here` lets one ask: a phone's, a tab's or a
    /// member's device brings none.
    pub(crate) fn bringer(&self, seed: &crate::dialled::Seed) -> Option<PairedDevice> {
        let key = seed.public_text();
        self.find(|one| one.brings(&key))
    }

    /// The device paired now by `key`, the network's or a member's, from
    /// `origin` where it names one.
    pub(super) fn paired_as(&self, key: &str, origin: Option<&Option<String>>) -> Option<DeviceId> {
        self.find(|one| paired_from(one, key, origin))
            .map(|one| one.id)
    }

    /// The device paired now by `key`, the network's or a member's.
    pub(crate) fn paired_by(&self, key: &str) -> Option<PairedDevice> {
        self.find(|one| paired_by(one, key))
    }

    /// The key of the network's device `id`, paired here now: what it stays
    /// known by as a join gives it another id. None for a member's, which
    /// is handed no machine.
    pub(crate) fn key_of(&self, id: DeviceId) -> Option<crate::going::PublicKey> {
        let known = self.0.known.lock().unwrap();
        let one = (known.iter()).find(|one| one.id == id && one.removed_at.is_none())?;
        crate::dialled::host_of(&one.key).ok()
    }

    /// The first device `it` picks, the network's or else a member's:
    /// each store is read under its own lock in turn, and only the one
    /// found is copied. None the kernel has yet to take in ([`Pending`]).
    pub(super) fn find(&self, it: impl Fn(&PairedDevice) -> bool) -> Option<PairedDevice> {
        self.recorded(|one| !one.is_pending() && it(one))
    }

    /// The device `id` as it is paired now, the network's or a member's;
    /// none once it was removed.
    pub(super) fn paired_now(&self, id: DeviceId) -> Option<PairedDevice> {
        self.find(|one| one.id == id && one.removed_at.is_none())
    }

    /// The members' devices paired now, the oldest first: `network.list`
    /// says them beside the network's.
    pub(super) fn listed_apart(&self) -> Vec<PairedDevice> {
        live(&self.0.members_devices.lock().unwrap())
    }

    /// Refused where `add` pairs again a key removed here that no device
    /// has now, but as the Person's gesture (`again`) or as this machine's
    /// own window (#4646); asked under `changing`, so no removal comes
    /// between.
    pub(super) fn not_removed(&self, add: &Add) -> Result<(), Refusal> {
        let removed = |one: &PairedDevice| one.key == add.key && one.removed_at.is_some();
        let live = || self.recorded(|one| paired_by(one, &add.key)).is_some();
        if add.again || add.here || self.recorded(removed).is_none() || live() {
            return Ok(());
        }
        Err(Refusal::conflict(removed_words(add)))
    }

    /// Pairs the device `add` describes, by `by`'s session, as `person`
    /// pairs it ([`Paired::pair_for`]).
    pub(super) fn add_as(
        &self,
        add: Add,
        by: Option<DeviceId>,
        person: PersonId,
    ) -> Result<PairedDevice, Refusal> {
        self.pair_for(add, by, person, false)
    }

    /// Pairs the device `add` describes as `person`'s, `invited` where an
    /// invitation `by` made let it in: in the network's log for the
    /// owner, apart for any other member, as theirs.
    fn pair_for(
        &self,
        add: Add,
        by: Option<DeviceId>,
        person: PersonId,
        invited: bool,
    ) -> Result<PairedDevice, Refusal> {
        match self.owner_of(person) {
            Some(owner) => self.pair(owner, add, by, invited),
            None => {
                // An invitation's is the kernel's to take in; a device of
                // theirs they pair by its key is in as it is paired.
                let pending = invited.then_some(Pending::Device);
                self.pair_apart(add, by, person, pending)
            }
        }
    }

    /// Pairs the device `add` describes as `person`'s, a member other
    /// than the owner, as an invitation `by` made let it in: kept apart
    /// from the network's log, which is the owner's own network, and
    /// `pending` till the kernel takes it in.
    fn pair_apart(
        &self,
        add: Add,
        by: Option<DeviceId>,
        person: PersonId,
        pending: Option<Pending>,
    ) -> Result<PairedDevice, Refusal> {
        let (name, origin) = fitting(&add)?;
        let _changing = self.0.changing.lock().unwrap();
        self.no_machine(&add.key)?;
        self.not_removed(&add)?;
        if self.recorded(|one| paired_by(one, &add.key)).is_some() {
            return Err(Refusal::conflict(
                "This key is paired already. Remove that device first.",
            ));
        }
        let device = PairedDevice {
            id: DeviceId::new(),
            name,
            kind: add.kind,
            key: add.key,
            origin,
            here: false,
            added_at: now_ms(),
            added_by: by,
            invited: pending.is_some(),
            removed_at: None,
            machines: Vec::new(),
            person: Some(person),
            seal: None,
            pending,
        };
        let mut apart = self.0.members_devices.lock().unwrap().clone();
        apart.push(device.clone());
        self.keep_apart(apart)?;
        device.report("device paired", &actor(by));
        Ok(device)
    }

    /// Writes the members' devices' file, whole but for those the kernel has
    /// yet to take in ([`Pending`]), and only then has the door read them so.
    fn keep_apart(&self, apart: Vec<PairedDevice>) -> Result<(), Refusal> {
        // Written for one not taken in yet too: where it would not write, the
        // kernel is not asked.
        let taken: Vec<_> = apart.iter().filter(|one| !one.is_pending()).collect();
        keep_json(&self.0.members_devices_file, &taken).map_err(internal)?;
        *self.0.members_devices.lock().unwrap() = apart;
        self.0.kept.send_modify(|kept| *kept += 1);
        Ok(())
    }

    /// Changes the members' devices by `change`, and keeps them so, where
    /// one of them is as `needs` says: what `change` answers; none where
    /// none is, and nothing is written.
    pub(super) fn change_apart<T>(
        &self,
        needs: impl Fn(&PairedDevice) -> bool,
        change: impl FnOnce(&mut Vec<PairedDevice>) -> T,
    ) -> Result<Option<T>, Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let mut apart = {
            let apart = self.0.members_devices.lock().unwrap();
            if !apart.iter().any(needs) {
                return Ok(None);
            }
            apart.clone()
        };
        let changed = change(&mut apart);
        self.keep_apart(apart)?;
        Ok(Some(changed))
    }

    /// Pairs the device `add` describes as the invitation it holds says:
    /// a member's, theirs and the role it offers, by `who` its network
    /// says they are, or as a Person new here; else its maker's
    /// ([`Paired::pair_for`]).
    fn pair_invited(
        &self,
        add: Add,
        holds: Holds,
        who: Option<(PersonId, String)>,
    ) -> Result<Came, Refusal> {
        let Holds {
            by,
            person,
            role,
            name,
        } = holds;
        let (device, member) = match role {
            None => (self.pair_for(add, by, person, true)?.id, None),
            Some(role) => {
                let (id, root) = match who {
                    // They are a member by now, another device of theirs is
                    // on its way in, or the kernel has yet to say who the
                    // members are: it is asked about one of them at a time.
                    Some((id, _)) if self.may_be_in(id) => {
                        return Err(network::busy());
                    }
                    Some((id, root)) => (id, Some(root)),
                    None => (PersonId::new(), None),
                };
                let device = self.pair_apart(add, by, id, Some(Pending::Person))?.id;
                self.0.coming.lock().unwrap().push(device);
                let member = NewMember {
                    person: id,
                    role,
                    name,
                    root,
                };
                (device, Some(member))
            }
        };
        Ok(Came {
            device,
            by: Some(person),
            member,
        })
    }

    /// Lets go of what any Person who is not one of `members` had here:
    /// their devices are removed, each told so, and the invitations they
    /// made let in no one. A device whose Person the door is taking in
    /// now stays, and is coming no more once they are a member.
    pub(super) fn members_now(&self, members: &BTreeSet<PersonId>) -> Result<(), Refusal> {
        // No device is paired, or taken back, meanwhile.
        let _one = self.0.invitations.pairing.lock().unwrap();
        let member = |one: &PairedDevice| one.person.is_some_and(|one| members.contains(&one));
        let coming = {
            let mut coming = self.0.coming.lock().unwrap();
            let apart = self.0.members_devices.lock().unwrap();
            coming.retain(|id| !apart.iter().any(|one| one.id == *id && member(one)));
            coming.clone()
        };
        self.drop_invitations(|one| !members.contains(&one.holds.person));
        let out = |one: &PairedDevice| {
            one.removed_at.is_none() && !member(one) && !coming.contains(&one.id)
        };
        self.remove_members_devices(out, "membership")?;
        Ok(())
    }

    /// Removes the member's device `device`, marked so it alone is told:
    /// whether it was one paired now.
    pub(super) fn remove_apart(
        &self,
        device: DeviceId,
        by: Option<DeviceId>,
    ) -> Result<bool, Refusal> {
        let live = |one: &PairedDevice| one.id == device && one.removed_at.is_none();
        self.remove_members_devices(live, &actor(by))
    }

    /// A member leaving and a single removal end sessions alike, only
    /// after the changed records have been kept.
    fn remove_members_devices(
        &self,
        out: impl Fn(&PairedDevice) -> bool,
        by: &str,
    ) -> Result<bool, Refusal> {
        let now = now_ms();
        let gone = self.change_apart(&out, |apart| {
            let theirs = apart.iter_mut().filter(|one| out(one));
            (theirs.map(|one| {
                one.removed_at = Some(now);
                one.clone()
            }))
            .collect::<Vec<_>>()
        })?;
        let Some(gone) = gone else {
            return Ok(false);
        };
        for device in gone {
            device.report("device removed", by);
            self.let_go(device.id);
        }
        self.0.removals.send_modify(|removed| *removed += 1);
        Ok(true)
    }

    /// Has each invitation made by, or used by, a device known before as
    /// the first id of `renamed` go on under the second, its id now.
    pub(super) fn follow_invitations(&self, renamed: impl Iterator<Item = (DeviceId, DeviceId)>) {
        let renamed: std::collections::HashMap<DeviceId, DeviceId> = renamed.collect();
        let now = |id: DeviceId| renamed.get(&id).copied().unwrap_or(id);
        for one in self.0.invitations.lock().unwrap().iter_mut() {
            one.holds.by = one.holds.by.map(now);
            one.device = one.device.map(now);
        }
    }

    /// Lets go of what a device that went leaves here: what it invited
    /// comes in no more, and neither does it, by the invitation it holds;
    /// and it is pushed nothing more. A file that would not write keeps a
    /// subscription `push` finds no device for.
    pub(super) fn let_go(&self, device: DeviceId) {
        self.drop_invitations(|one| one.holds.by == Some(device) || one.device == Some(device));
        let _ = self.0.pushes.keep(device, None);
    }

    /// Drops the invitations `out` picks: their passes are told no more. One
    /// whose device the kernel is asked about goes by that word.
    fn drop_invitations(&self, out: impl Fn(&Invited) -> bool) {
        let mut invitations = self.0.invitations.lock().unwrap();
        let before = invitations.len();
        invitations.retain_mut(|one| {
            let goes = out(one);
            one.called_back |= goes;
            !goes || one.is_asked()
        });
        let dropped = invitations.len() < before;
        drop(invitations);
        if dropped {
            self.invitations_changed();
        }
    }

    /// The owner's proof where `person` is this machine's owner, whose own
    /// network the log is.
    pub(super) fn owner_of(&self, person: PersonId) -> Option<Owner> {
        (person == self.0.owner).then_some(Owner(()))
    }
}

/// The devices of `all` paired now, in their order: none the kernel has yet
/// to take in ([`Pending`]).
pub(super) fn live(all: &[PairedDevice]) -> Vec<PairedDevice> {
    (all.iter()
        .filter(|one| one.removed_at.is_none() && !one.is_pending()))
    .cloned()
    .collect()
}

/// The proof that a change of the network's log is its owner's: every
/// method of [`Paired`] that writes the log takes one. A call gives it
/// only as the owner's ([`NetworkModule::owners`]).
#[derive(Clone, Copy)]
pub(super) struct Owner(());

impl Owner {
    /// The machine's own doing, of no call: what it says of itself, and
    /// the log another machine of its network shares with it.
    pub(super) fn machine() -> Owner {
        Owner(())
    }
}

/// Why an invitation lets no device in, whichever way it went.
fn used_up() -> Refusal {
    Refusal::forbidden(
        "This invitation was used already, or its time is out. Make a new one on that machine.",
    )
}

/// Why an admin who is not this machine's owner is refused a change of
/// the network's log: the owner's own machines and devices.
fn only_the_owner() -> Refusal {
    Refusal::forbidden(
        "Only this machine's owner changes their network: its machines, their devices and their recovery phrase.",
    )
}

/// The Person who calls, as the kernel names them (`Call::person`): an
/// invitation, or a machine expected, is theirs. An Agent reaches none of
/// this module's methods: the machine's wall refuses its pass.
pub(super) fn person(call: &Call) -> Result<PersonId, Refusal> {
    (call.person())
        .ok_or_else(|| Refusal::forbidden("Only a Person invites, or expects a machine."))
}

/// Refused to one who only reads here, a viewer: they bring no device in
/// (#3418).
async fn brings_in(call: &Call) -> Result<(), Refusal> {
    (call.allowed(Right::Write).await)
        .map_err(|_| Refusal::forbidden("A viewer reads here and invites no one."))
}

impl NetworkModule {
    /// The owner's proof, where the caller is this machine's owner, whose
    /// own network the log is; refused to anyone else.
    pub(super) fn owners(&self, call: &Call) -> Result<Owner, Refusal> {
        (self.paired.owner_of(person(call)?)).ok_or_else(only_the_owner)
    }

    pub(super) async fn invite(
        &self,
        call: Call,
        Inviting { role, name }: Inviting,
    ) -> Result<Invitation, Refusal> {
        // A Person new to this machine is an admin's to bring; a device of
        // one's own, any member's (ADR 0179, decision 15). A viewer reads
        // and brings nothing in (#3418).
        if role.is_some() {
            call.allowed(Right::Administer).await?;
        } else {
            brings_in(&call).await?;
        }
        // Not given out until what a viewer reads has been read whole
        // (#3418, Roma 2026-12-14); one who is a viewer already stays one.
        if role == Some(Role::Viewer) {
            return Err(Refusal::invalid(
                "The viewer role is not given out yet: an invitation brings a member or an \
                 admin.",
            ));
        }
        let person = person(&call)?;
        self.way_in().await?;
        let by = call.device();
        let (id, _, until) = self.paired.invite(by, person, role, name)?;
        Ok(Invitation {
            host_key: self.paired.host_key_text(),
            id: Some(id),
            until,
            by,
        })
    }

    /// Drops an invitation: its maker's to drop, and one with a role, an
    /// admin's, as it was an admin's to make (ADR 0179, decision 15).
    pub(super) async fn uninvite(
        &self,
        call: Call,
        InvitationId { id }: InvitationId,
    ) -> Result<(), Refusal> {
        let Some(holds) = self.paired.holds(&id) else {
            return Ok(());
        };
        if holds.role.is_some() {
            call.allowed(Right::Administer).await?;
        } else if holds.person != person(&call)? {
            return Err(Refusal::forbidden(
                "Only who made this invitation drops it.",
            ));
        }
        // It waits while a device is being paired, and taken in.
        self.paired.call_back(id).await
    }
}

/// The name an invitation with `role` gives the Person it brings, as it
/// was asked: trimmed, and needed with a role, which alone takes one.
fn member_name(role: Option<Role>, name: Option<String>) -> Result<Option<String>, Refusal> {
    let name = (name.map(|name| name.trim().to_owned())).filter(|name| !name.is_empty());
    match (role, name) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err(Refusal::invalid(
            "A name is for a Person new to this machine: give the role they come in as too.",
        )),
        (Some(_), None) => Err(Refusal::invalid(
            "Give the Person's name, as the others will see it.",
        )),
        (Some(_), Some(name)) => Ok(Some(banda_kernel::member_name(&name)?.to_owned())),
    }
}

/// The members' devices `file` keeps; none where there is no file, or
/// where it does not read, which is put aside ([`read_or_set_aside`]).
pub(super) fn read_apart(file: &Path) -> std::io::Result<Vec<PairedDevice>> {
    Ok(read_or_set_aside(file, "the members' devices file")?.unwrap_or_default())
}

/// What `network.add` says of a key removed here: the line that adds it
/// back (#4646).
pub(crate) fn removed_words(add: &Add) -> String {
    let kind = serde_json::to_value(add.kind).unwrap_or_default();
    let origin = (add.origin.as_ref()).map_or(String::new(), |at| {
        format!(" --origin {}", crate::ssh::for_shell(at))
    });
    format!(
        "This device was removed from this machine. Only you can add it back: banda devices add \
         --again --kind {} --key {} --name {}{origin}",
        kind.as_str().unwrap_or_default(),
        add.key,
        crate::ssh::for_shell(add.name.trim()),
    )
}

impl PairedDevice {
    /// Whether this device may bring a row by ssh with `key` and use the
    /// roads it learned there.
    pub(crate) fn brings(&self, key: &str) -> bool {
        paired_by(self, key)
            && self.person.is_none()
            && match self.kind {
                crate::DeviceKind::Cli => self.origin.is_none(),
                crate::DeviceKind::Desktop => {
                    self.origin.as_deref() == Some(banda_kernel::api::APP_ORIGIN)
                }
                _ => false,
            }
    }
}

/// Whether `one` is paired now by `key`.
pub(crate) fn paired_by(one: &PairedDevice, key: &str) -> bool {
    one.removed_at.is_none() && one.key == key
}

/// As [`paired_by`], and from `origin` where one is named.
pub(crate) fn paired_from(one: &PairedDevice, key: &str, origin: Option<&Option<String>>) -> bool {
    paired_by(one, key) && origin.is_none_or(|origin| one.origin == *origin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::MEMBER_NAME_MOST;

    #[test]
    fn an_invitation_with_a_role_names_its_person_trimmed_and_short() {
        let named = |role, name: Option<&str>| member_name(role, name.map(str::to_owned));
        assert_eq!(named(None, None).unwrap(), None);
        let lena = named(Some(Role::Member), Some("  Lena "));
        assert_eq!(lena.unwrap().as_deref(), Some("Lena"));
        for name in [None, Some("  ")] {
            let refused = named(Some(Role::Viewer), name).unwrap_err();
            assert_eq!(
                refused.message,
                "Give the Person's name, as the others will see it."
            );
        }
        assert!(named(Some(Role::Admin), Some(&"x".repeat(MEMBER_NAME_MOST + 1))).is_err());
        assert!(named(Some(Role::Admin), Some(&"é".repeat(MEMBER_NAME_MOST))).is_ok());
        assert!(named(None, Some("Lena")).is_err());
    }

    /// Tells `paired` who the members are, as the door does: its owner, and
    /// `others`, each name with the member it names.
    fn told_members(
        paired: &Paired,
        others: impl IntoIterator<Item = (PersonId, PersonId)>,
        roots: &BTreeMap<PersonId, Option<String>>,
    ) {
        let members = std::iter::once((paired.0.owner, paired.0.owner)).chain(others);
        banda_kernel::devices::Devices::members(paired, &members.collect(), roots);
    }

    /// A network of `person`'s own, begun by a machine of theirs, with the
    /// device of `byte`'s key in it, as that machine vouches for it at the
    /// door of `door` on the connection `asking` names; and its root.
    fn her_network(person: PersonId, byte: u8, door: &Paired) -> (Value, String) {
        use crate::vouching::tests::{NONCE, brought, her_machine, nonce};
        let (hers, laptop) = her_machine(person, byte);
        let brought = brought(&hers, laptop, &nonce(NONCE), &door.host_key_text());
        (brought, hers.host_key_text())
    }

    /// #2771: a member's device that brings its own network comes in as
    /// the Person it is, with its root. One that brings none comes in as a
    /// Person new here. A network that did not come, that does not hold the
    /// device, that no machine of it vouches for, or that names a member
    /// here by another root, is refused in one sentence, and the invitation
    /// waits again; the third spends it.
    #[tokio::test]
    async fn a_member_comes_in_as_her_own_network_says_and_three_refused_spend_it() {
        use crate::tests::{asking, holding};
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(state.path(), owner).unwrap();
        let invite = || {
            let role = Some(Role::Member);
            let (id, secret, _) = paired
                .invite(None, owner, role, Some("Ann".into()))
                .unwrap();
            (id, secret)
        };
        let open = |id: &str| paired.holds(id).is_some();
        // The device of `byte` asks by `secret`, and brings `network`; none
        // where it says it brings one and it does not come.
        let comes = async |byte: u8, secret: &str, network: Option<Option<Value>>| {
            let code = format!("AAAA-{byte:04}");
            let asked = paired.ask(holding(asking(byte, "Laptop", &code), secret));
            let Asked {
                answer,
                network: sent,
                ..
            } = asked.unwrap();
            let sent = sent.expect("a member's invitation takes a network");
            match network {
                Some(network) => sent.send(network).unwrap(),
                None => drop(sent),
            }
            answer.await.unwrap()
        };
        let ann = PersonId::new();
        // The machine knows Ann's ID by `root`, as a member's or not.
        let knows = |member: bool, root: Option<String>| {
            let roots = BTreeMap::from([(ann, root)]);
            told_members(&paired, member.then_some((ann, ann)), &roots);
        };

        // Who is a member is not known as the door starts: none comes yet
        // by a network, as its Person may be one.
        let (_, secret) = invite();
        let (entries, _) = her_network(ann, 1, &paired);
        let early = comes(1, &secret, Some(Some(entries))).await;
        assert_eq!(early.unwrap_err().code, banda_kernel::Code::Busy);
        told_members(&paired, None, &BTreeMap::new());

        // Her own network: she is its Person, by its root.
        let (id, secret) = invite();
        let (entries, root) = her_network(ann, 1, &paired);
        let came = comes(1, &secret, Some(Some(entries.clone())))
            .await
            .unwrap();
        let member = came.member.unwrap();
        assert_eq!(
            (member.person, member.root.as_deref()),
            (ann, Some(root.as_str()))
        );
        assert!(open(&id), "used, and kept to be read");
        // Another device of hers, by another invitation, waits for the
        // kernel's word on this one, removed meanwhile or not.
        paired.remove_apart(came.device, None).unwrap();
        let (_, other) = invite();
        let (too, _) = her_network(ann, 11, &paired);
        let second = comes(11, &other, Some(Some(too))).await;
        assert_eq!(second.unwrap_err().code, banda_kernel::Code::Busy);
        paired.taken_in(came.device);
        // So it does till the members are told with her; told so as its
        // network was read already, it waits all the same.
        assert!(paired.may_be_in(ann), "on her way in");
        knows(true, Some(root.clone()));
        assert!(paired.may_be_in(ann), "a member");
        knows(false, Some(root));
        assert!(!paired.may_be_in(ann), "one no more");

        // None: a Person new here, as before.
        let (_, secret) = invite();
        let member = comes(2, &secret, Some(None)).await.unwrap().member.unwrap();
        assert!(member.person != ann && member.root.is_none());

        // Refused thrice, each in the same words; the third spends it.
        let (id, secret) = invite();
        let unread = |came: Result<Came, Refusal>| {
            assert_eq!(came.unwrap_err().message, network::NETWORK_UNREAD)
        };
        unread(comes(3, &secret, None).await);
        assert!(open(&id), "it waits again");
        let (not_hers, _) = her_network(ann, 9, &paired);
        unread(comes(4, &secret, Some(Some(not_hers))).await);
        // Her log alone, with no machine's word for the device.
        let (alone, _) = her_network(ann, 5, &paired);
        let changed = paired.0.invitations.changed.subscribe();
        unread(comes(5, &secret, Some(Some(alone["entries"].clone()))).await);
        assert!(!open(&id), "spent");
        assert!(changed.has_changed().unwrap(), "and said to have gone");
        assert!(
            paired
                .ask(holding(asking(6, "Laptop", "AAAA-0006"), &secret))
                .is_err()
        );

        // An ID known here, a member's now or before, by another root or by
        // none: the same words; by the same root, she is that Person.
        let (_, secret) = invite();
        let (entries, root) = her_network(ann, 7, &paired);
        knows(false, None);
        unread(comes(7, &secret, Some(Some(entries.clone()))).await);
        let other = Some("another network's".to_owned());
        knows(false, other);
        unread(comes(7, &secret, Some(Some(entries.clone()))).await);
        knows(false, Some(root));
        let (_, secret) = invite();
        assert_eq!(
            comes(7, &secret, Some(Some(entries)))
                .await
                .unwrap()
                .member
                .unwrap()
                .person,
            ann
        );

        // A member now is told so, and nothing is kept under her ID.
        let (_, secret) = invite();
        let (entries, root) = her_network(ann, 10, &paired);
        knows(true, Some(root));
        let kept = paired.0.members_devices.lock().unwrap().len();
        let refused = comes(10, &secret, Some(Some(entries))).await.unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Conflict);
        assert_eq!(paired.0.members_devices.lock().unwrap().len(), kept);
    }

    /// #5175: a network whose ID this machine knows by another root waits
    /// for an admin, and comes in by its own invitation alone once let in:
    /// not by another, nor a third network with that ID by this one, nor
    /// while a member has the ID. Asked again meanwhile, it does not spend
    /// the invitation.
    #[tokio::test]
    async fn an_admin_lets_in_a_network_this_machine_knows_the_id_of_by_that_invitation_alone() {
        use crate::tests::{asking, holding};
        let state = tempfile::tempdir().unwrap();
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let paired = Paired::open(state.path(), owner).unwrap();
        let invite = || {
            let role = Some(Role::Member);
            let made = paired.invite(None, owner, role, Some("Ann".into()));
            let (id, secret, _) = made.unwrap();
            (id, secret)
        };
        let comes = async |byte: u8, secret: &str, network: &Value| {
            let code = format!("AAAA-{byte:04}");
            let asked = paired.ask(holding(asking(byte, "Laptop", &code), secret));
            let asked = asked?;
            asked.network.unwrap().send(Some(network.clone())).unwrap();
            asked.answer.await.unwrap()
        };
        let knows = |member: bool| {
            let roots = [(ann, Some("her first".to_owned())), (owner, None)].into();
            told_members(&paired, member.then_some((ann, ann)), &roots);
        };
        let refused = |came: Result<Came, Refusal>| {
            assert_eq!(came.unwrap_err().message, network::NETWORK_UNREAD)
        };
        knows(false);
        let (id, secret) = invite();
        let lets_in = |person: PersonId| {
            let id = id.clone();
            paired.let_in(LetIn { id, person })
        };
        let (hers, root) = her_network(ann, 1, &paired);
        assert_eq!(
            lets_in(ann).unwrap_err().code,
            banda_kernel::Code::Conflict,
            "no one waits yet"
        );
        for _ in 0..5 {
            refused(comes(1, &secret, &hers).await);
        }
        // Nothing it brings is read while it waits for an admin.
        refused(comes(1, &secret, &serde_json::json!({})).await);
        assert_eq!(paired.uses(|_| true).0, std::slice::from_ref(&id));
        let claimed = || {
            let of = |one: network::Claimed| (one.invitation, one.person);
            paired.claimed().into_iter().map(of).collect::<Vec<_>>()
        };
        assert_eq!(claimed(), [(id.clone(), ann)]);
        // The owner's own is nobody's to let in, and hides no other.
        let (another, elsewhere) = invite();
        refused(comes(1, &elsewhere, &hers).await);
        let (owners, _) = her_network(owner, 3, &paired);
        refused(comes(3, &elsewhere, &owners).await);
        assert_eq!(claimed(), [(id.clone(), ann), (another.clone(), ann)]);
        assert!(lets_in(owner).is_err(), "another than waits");

        // Nor is a name the kernel says is the owner's.
        let phone = PersonId::new();
        let roots = [
            (ann, Some("her first".to_owned())),
            (owner, None),
            (phone, None),
        ];
        told_members(&paired, [(phone, owner)], &roots.into());
        let (theirs, _) = her_network(phone, 6, &paired);
        refused(comes(6, &elsewhere, &theirs).await);
        assert_eq!(claimed().len(), 2, "both wait as before");

        knows(true);
        let taken = lets_in(ann).unwrap_err();
        assert_eq!(taken.code, banda_kernel::Code::Conflict);
        knows(false);
        lets_in(ann).unwrap();
        assert_eq!(claimed(), [(another, ann)], "it waits for no admin now");
        // Another network with her ID, by this one; and hers by another.
        let (other, _) = her_network(ann, 2, &paired);
        refused(comes(2, &secret, &other).await);
        refused(comes(1, &elsewhere, &hers).await);
        // Someone became a member by that ID since: an admin is asked again.
        knows(true);
        refused(comes(1, &secret, &hers).await);
        assert_eq!(claimed()[0], (id.clone(), ann));
        knows(false);
        lets_in(ann).unwrap();

        // The device went before it heard: it is let in still. The kernel
        // did not take it in: an admin is asked again.
        let device = comes(1, &secret, &hers).await.unwrap().device;
        assert!(paired.uses(|_| true).1.is_empty(), "not in yet");
        paired.unpaired(device);
        let device = comes(1, &secret, &hers).await.unwrap().device;
        banda_kernel::devices::Devices::unpaired(&paired, device);
        assert_eq!(claimed()[0], (id.clone(), ann));
        refused(comes(1, &secret, &hers).await);
        lets_in(ann).unwrap();

        let member = comes(1, &secret, &hers).await.unwrap().member.unwrap();
        assert_eq!((member.person, member.root), (ann, Some(root)));
        assert!(lets_in(ann).is_err(), "used");

        // Two that did not read before hers do not spend it with her; a
        // second network with an ID known here does, as an admin could not
        // tell whom they let in.
        let (third, secret) = invite();
        for _ in 0..2 {
            refused(comes(4, &secret, &serde_json::json!({})).await);
        }
        let (again, _) = her_network(ann, 5, &paired);
        refused(comes(5, &secret, &again).await);
        assert_eq!(claimed().last(), Some(&(third.clone(), ann)));
        refused(comes(2, &secret, &other).await);
        assert!(claimed().iter().all(|(id, _)| *id != third));
        assert!(
            paired
                .let_in(LetIn {
                    id: third,
                    person: ann
                })
                .is_err()
        );
    }

    /// #5272: a member whose ID the owner goes by on another machine is
    /// that member here, as the kernel says, so their Banda set up anew
    /// waits for an admin as any member's does.
    #[tokio::test]
    async fn a_member_with_an_id_of_the_owners_elsewhere_waits_for_an_admin() {
        use crate::tests::{asking, holding};
        let state = tempfile::tempdir().unwrap();
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let paired = Paired::open(state.path(), owner).unwrap();
        tell_changed(&paired.0.owners, vec![owner, ann]);
        let roots = [(ann, Some("her first".to_owned())), (owner, None)].into();
        told_members(&paired, [(ann, ann)], &roots);
        let role = Some(Role::Member);
        let (id, secret, _) = (paired.invite(None, owner, role, Some("Ann".into()))).unwrap();
        let (hers, _) = her_network(ann, 1, &paired);
        let asked = paired.ask(holding(asking(1, "Laptop", "AAAA-0001"), &secret));
        let asked = asked.unwrap();
        asked.network.unwrap().send(Some(hers)).unwrap();
        let refused = asked.answer.await.unwrap().unwrap_err();
        assert_eq!(refused.message, network::NETWORK_UNREAD);
        let claimed = paired.claimed().into_iter();
        let claimed: Vec<_> = claimed.map(|one| (one.invitation, one.person)).collect();
        assert_eq!(claimed, [(id, ann)]);
    }

    /// While a network waits for an admin, what other devices bring counts,
    /// another of that network's too: the third spends the invitation, and
    /// what the waiting one asks again does not.
    #[tokio::test]
    async fn a_network_that_waits_for_an_admin_counts_by_another_of_its_devices() {
        use crate::tests::{add, asking, holding};
        use crate::vouching::tests::{NONCE, brought, her_machine, nonce};
        let state = tempfile::tempdir().unwrap();
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let paired = Paired::open(state.path(), owner).unwrap();
        let roots = [(ann, Some("her first".to_owned())), (owner, None)].into();
        told_members(&paired, None, &roots);
        let role = Some(Role::Member);
        let (id, secret, _) = (paired.invite(None, owner, role, Some("Ann".into()))).unwrap();
        let (hers, laptop) = her_machine(ann, 1);
        let phone = add(&nonce(2), "Ann's phone");
        let phone = hers.pair(Owner::machine(), phone, None, false);
        let phone = phone.unwrap().id;
        let comes = async |byte: u8, device: DeviceId| {
            let network = brought(&hers, device, &nonce(NONCE), &paired.host_key_text());
            let code = format!("AAAA-{byte:04}");
            let asked = paired.ask(holding(asking(byte, "Hers", &code), &secret));
            let asked = asked.unwrap();
            asked.network.unwrap().send(Some(network)).unwrap();
            let refused = asked.answer.await.unwrap().unwrap_err();
            assert_eq!(refused.message, network::NETWORK_UNREAD);
        };
        comes(1, laptop).await;
        for _ in 0..2 {
            comes(2, phone).await;
            comes(1, laptop).await;
        }
        assert_eq!(paired.uses(|_| true).0, std::slice::from_ref(&id));
        assert_eq!(paired.claimed().len(), 1);
        // Let in, and come by the other device as a member has the ID: it is
        // that device that waits now, and asks as often as it likes.
        paired.let_in(LetIn { id, person: ann }).unwrap();
        let knows = |member: bool| {
            told_members(&paired, member.then_some((ann, ann)), &roots);
        };
        knows(true);
        for _ in 0..3 {
            comes(2, phone).await;
        }
        knows(false);
        assert_eq!(paired.claimed().len(), 1);
        // The first is another of its devices now, and counts from anew.
        for _ in 0..2 {
            comes(1, laptop).await;
        }
        assert_eq!(paired.claimed().len(), 1);
        comes(1, laptop).await;
        assert!(paired.uses(|_| true).0.is_empty(), "spent");
        assert!(paired.claimed().is_empty());
    }

    /// One invitation lets in one member, whatever comes on however many
    /// connections of one key: a network refused once a device came in
    /// opens it no more, each network counts, and one that comes as the
    /// invitation was dropped lets no one in (#2771).
    #[tokio::test]
    async fn an_invitation_lets_in_one_member_on_however_many_connections() {
        use crate::tests::{asking, holding};
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(state.path(), owner).unwrap();
        let invite = || {
            let (id, secret, _) = paired
                .invite(None, owner, Some(Role::Member), Some("Ann".into()))
                .unwrap();
            (id, secret)
        };
        let asks = |byte: u8, secret: &str| {
            let code = format!("AAAA-{byte:04}");
            let asked = paired.ask(holding(asking(byte, "Laptop", &code), secret));
            asked.map(|asked| (asked.network.unwrap(), asked.answer))
        };
        let (entries, _) = her_network(PersonId::new(), 4, &paired);

        // While one connection may bring a network, no other does; once a
        // device is in, none.
        let (_, secret) = invite();
        let (sent, first) = asks(1, &secret).unwrap();
        for key in [1, 2] {
            let busy = asks(key, &secret).err().unwrap();
            assert_eq!(busy.code, banda_kernel::Code::Busy);
        }
        sent.send(None).unwrap();
        let device = first.await.unwrap().unwrap().device;
        assert!(asks(2, &secret).is_err(), "used");
        assert_eq!(paired.0.members_devices.lock().unwrap().len(), 1);
        // The door took its member in no more: a session it has ends, and
        // the invitation waits again.
        let removals = paired.removals();
        paired.unpaired(device);
        assert!(removals.has_changed().unwrap());
        let (sent, answer) = asks(2, &secret).unwrap();
        sent.send(None).unwrap();
        assert!(answer.await.unwrap().is_ok());

        // Dropped by who made it while its device brings its network.
        let (id, secret) = invite();
        let (sent, answer) = asks(4, &secret).unwrap();
        paired.uninvite(&id).unwrap();
        sent.send(Some(entries)).unwrap();
        assert!(answer.await.unwrap().is_err());
        assert_eq!(paired.0.members_devices.lock().unwrap().len(), 1);
    }

    /// The secret's pass key, as the relay is told it.
    fn pass_of(secret: &str) -> [u8; 32] {
        vouched::pass_key(&key_bytes(secret).unwrap())
    }

    /// Whether a file under `folder` holds `text`.
    fn kept_in(folder: &std::path::Path, text: &[u8]) -> bool {
        std::fs::read_dir(folder).unwrap().flatten().any(|one| {
            let path = one.path();
            match path.is_dir() {
                true => kept_in(&path, text),
                false => (std::fs::read(&path).unwrap_or_default())
                    .windows(text.len())
                    .any(|at| at == text),
            }
        })
    }

    /// An open invitation names its pass to the relay until the device it
    /// let in heard so, or it is dropped or out of its time; the pass is
    /// never a device and never written.
    #[tokio::test]
    async fn an_open_invitation_names_its_pass_until_its_device_heard() {
        use crate::tests::{asking, holding};
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(state.path(), owner).unwrap();
        let told = || paired.vouches().pass_keys();
        let mut vouching = paired.vouching();
        let (_, secret, _) = paired.invite(None, owner, None, None).unwrap();
        vouching.changed().await.unwrap();
        let pass = pass_of(&secret);
        assert!(told().contains(&pass));
        assert!(!paired.comes(&pass), "the pass is no device at the door");

        let asked = paired.ask(holding(asking(1, "Phone", "AAAA-0001"), &secret));
        asked.unwrap().answer.await.unwrap().unwrap();
        assert!(paired.vouches().devices.contains(&[1; 32]) && told().contains(&pass));
        // The list of used links can be read after the deadline, but
        // the pass no longer lets even a returning device through.
        let until = {
            let mut list = paired.0.invitations.lock().unwrap();
            std::mem::replace(&mut list[0].until, now_ms() - 1)
        };
        assert!(!told().contains(&pass), "a used pass still expires");
        (paired.0.invitations.lock().unwrap())[0].until = until;
        // It comes in by its own key: it heard.
        paired.heard_in(&URL_SAFE_NO_PAD.encode([1; 32]));
        assert!(!told().contains(&pass));
        assert!(!paired.comes(&pass));
        let pass_text = URL_SAFE_NO_PAD.encode(pass);
        assert!(!kept_in(state.path(), pass_text.as_bytes()));
        assert!(!kept_in(state.path(), &pass));

        let (id, secret, _) = paired.invite(None, owner, None, None).unwrap();
        assert!(told().contains(&pass_of(&secret)));
        paired.uninvite(&id).unwrap();
        assert!(!told().contains(&pass_of(&secret)), "dropped");
        let (_, secret, _) = paired.invite(None, owner, None, None).unwrap();
        (paired.0.invitations.lock().unwrap().last_mut().unwrap()).until = now_ms() - 1;
        assert!(!told().contains(&pass_of(&secret)), "out of its time");
    }

    /// #5168: an invitation for a member, and a member's for a further
    /// device of theirs, name a pass as the owner's does; the devices they
    /// let in are named while they are paired, and never in the log.
    #[tokio::test]
    async fn a_member_s_invitations_and_devices_are_named_to_the_relay() {
        use crate::tests::{asking, bare, holding};
        let (_at, paired) = crate::joining::tests::machine();
        let owner = paired.0.owner;
        let mut vouching = paired.vouching();
        let role = Some(Role::Member);
        let (_, secret, _) = paired
            .invite(None, owner, role, Some("Ann".into()))
            .unwrap();
        assert_eq!(paired.vouches().pass_keys(), [pass_of(&secret)]);
        let phone = holding(asking(1, "Ann's phone", "AAAA-0001"), &secret);
        let phone = bare(paired.ask(phone)).await.unwrap().unwrap();
        let ann = phone.member.expect("a new member").person;
        // Once the kernel took it in, and not before.
        assert!(paired.vouches().devices.is_empty());
        assert!(paired.uses(|_| true).1.is_empty());
        paired.taken_in(phone.device);
        assert_eq!(paired.vouches().devices, [[1; 32]]);
        paired.members_now(&BTreeSet::from([owner, ann])).unwrap();
        assert_eq!(paired.uses(|_| true).1[0].device, phone.device);
        paired.heard_in(&URL_SAFE_NO_PAD.encode([1; 32]));
        assert!(paired.vouches().passes.is_empty(), "heard by its own key");

        let (_, secret, _) = paired.invite(Some(phone.device), ann, None, None).unwrap();
        assert_eq!(paired.vouches().pass_keys(), [pass_of(&secret)]);
        let laptop = holding(asking(2, "Ann's laptop", "AAAA-0002"), &secret);
        let laptop = bare(paired.ask(laptop)).await.unwrap().unwrap();
        assert_eq!(paired.vouches().devices, [[1; 32]]);
        paired.taken_in(laptop.device);
        assert_eq!(paired.vouches().devices, [[1; 32], [2; 32]]);
        assert!(paired.listed().is_empty(), "none is in the network's log");

        // The relay is told anew as each goes.
        let within = std::time::Duration::from_secs(5);
        for goes in ["one removed", "their Person"] {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            vouching.borrow_and_update();
            match goes {
                "one removed" => {
                    paired.remove_apart(laptop.device, None).unwrap();
                    assert_eq!(paired.vouches().devices, [[1; 32]], "{goes}");
                }
                _ => {
                    paired.members_now(&BTreeSet::from([owner])).unwrap();
                    assert!(paired.vouches().devices.is_empty(), "{goes}");
                }
            }
            let changed = tokio::time::timeout(within, vouching.changed());
            changed.await.expect(goes).unwrap();
        }
    }

    /// A pass is told until its device comes in by its own key: not as
    /// it left before it heard, nor as it is told who it is by the pass;
    /// and again as its invitation opens again. The invitations of a
    /// device that went are dropped, passes and all.
    #[tokio::test]
    async fn a_pass_stays_told_until_its_device_heard_and_goes_with_its_maker() {
        use crate::tests::{asking, holding};
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(state.path(), owner).unwrap();
        let told = || paired.vouches().pass_keys();
        let (_, secret, _) = paired.invite(None, owner, None, None).unwrap();
        let pass = pass_of(&secret);
        let phone = || holding(asking(1, "Phone", "AAAA-0001"), &secret);
        drop(paired.ask(phone()).unwrap().answer);
        while !paired.vouches().devices.contains(&[1; 32]) {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(told().contains(&pass), "it went before it heard");
        let came = paired.ask(phone()).unwrap().answer.await.unwrap().unwrap();
        assert!(
            told().contains(&pass),
            "heard by the pass, not by its own key"
        );
        let key = URL_SAFE_NO_PAD.encode([1; 32]);
        paired.heard_in(&key);
        assert!(!told().contains(&pass), "come by its own key");
        paired.word_came(came.device, false);
        assert!(told().contains(&pass), "open again");

        let mut vouching = paired.vouching();
        let (_, secret, _) = paired.invite(Some(came.device), owner, None, None).unwrap();
        vouching.changed().await.unwrap();
        assert!(told().contains(&pass_of(&secret)));
        paired.let_go(came.device);
        let changed = tokio::time::timeout(std::time::Duration::from_secs(5), vouching.changed());
        changed.await.expect("the relay is told anew").unwrap();
        assert!(!told().contains(&pass_of(&secret)));
    }

    #[tokio::test]
    async fn an_invitation_near_its_end_leaves_its_answer_time() {
        use crate::tests::{asking, holding};
        let (_at, paired) = crate::joining::tests::machine();
        let told = &paired.0.invitations.told;
        told.send_replace(vouched::Latest::Taken(
            "https://relay.banda.so".into(),
            paired.vouches(),
        ));
        let (_, secret, _) = paired.invite(None, paired.0.owner, None, None).unwrap();
        let ends_in = |ms: i64| {
            (paired.0.invitations.lock().unwrap().last_mut().unwrap()).until = now_ms() + ms;
        };
        // Too late for an answer to come back by the pass: not taken.
        ends_in(10_000);
        let phone = || holding(asking(1, "Phone", "AAAA-0001"), &secret);
        assert!(paired.ask(phone()).is_err());
        // A second past a dial's time: it waits for the relay that second.
        ends_in(16_000);
        let came = paired.ask(phone()).unwrap().answer.await.unwrap().unwrap();
        let known = paired.relay_knows(came.device);
        let known = tokio::time::timeout(std::time::Duration::from_secs(3), known).await;
        known.expect("the answer goes while the pass works");
        // Let in by a later one as well, it has the later one's time.
        let (_, later, _) = paired.invite(None, paired.0.owner, None, None).unwrap();
        let again = holding(asking(1, "Phone", "AAAA-0002"), &later);
        let again = paired.ask(again).unwrap().answer.await.unwrap().unwrap();
        assert_eq!(again.device, came.device);
        let (key, answer_by) = paired.came_by(came.device).unwrap();
        assert_eq!(key, [1; 32]);
        assert!(answer_by > now_ms() + 60_000);
    }

    /// A device an invitation let in hears so once the relay this machine
    /// tells took a list that names it, as it dials by its own key then;
    /// past a dial's time it hears all the same.
    #[tokio::test]
    async fn an_invited_device_hears_it_is_in_once_the_relay_names_it() {
        use crate::tests::{asking, bare, holding};
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(state.path(), owner).unwrap();
        let told = &paired.0.invitations.told;
        // A relay is told: what it took names neither device yet.
        told.send_replace(vouched::Latest::Taken(
            "https://relay.banda.so".into(),
            paired.vouches(),
        ));
        // As the door: the port's answer, then until the device hears it.
        let comes = async |key: u8, role: Option<Role>| {
            let name = role.map(|_| "Ann".to_owned());
            let (_, secret, _) = paired.invite(None, owner, role, name).unwrap();
            let asking = holding(asking(key, "Phone", &format!("AAAA-000{key}")), &secret);
            let device = bare(paired.ask(asking)).await.unwrap().unwrap().device;
            paired.taken_in(device);
            device
        };

        for (key, role) in [(1, None), (2, Some(Role::Member))] {
            let device = comes(key, role).await;
            assert!(paired.vouches().devices.contains(&[key; 32]));
            let mut hears = std::pin::pin!(paired.relay_knows(device));
            let soon = tokio::time::timeout(std::time::Duration::from_millis(300), &mut hears);
            assert!(soon.await.is_err(), "not before the relay names it");
            told.send_replace(vouched::Latest::Taken(
                "https://relay.banda.so".into(),
                paired.vouches(),
            ));
            let heard = tokio::time::timeout(std::time::Duration::from_secs(5), hears);
            heard.await.expect("heard once the relay names it");
        }

        let device = comes(3, None).await;
        tokio::time::pause();
        let started = tokio::time::Instant::now();
        paired.relay_knows(device).await;
        assert!(started.elapsed() > std::time::Duration::from_millis(300));
        // The timer rounds up to its next tick.
        let most = crate::relayed::DIALS_WITHIN + std::time::Duration::from_millis(100);
        assert!(started.elapsed() <= most);
    }
}

/// An invitation's role and name, which an engine from before roles drops
/// unread at its door, so that a device's own invitation is made with
/// every right (ADR 0183, decision 9). It goes once the previous Stable
/// has roles.
pub const NEEDS: &[banda_kernel::Needs] = &[banda_kernel::Needs {
    method: "network.invite",
    params: &["role", "name"],
    needs: "members.list",
    words: "Banda on {machine} is {version}, which cannot let another Person in: update Banda \
            on {machine}.",
}];

#[cfg(test)]
mod needs {
    /// Writes [`super::NEEDS`] beside the types ts-rs writes, so the
    /// window's client asks what `banda --host` asks.
    #[test]
    fn export_what_an_invitation_needs() {
        let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") else {
            return;
        };
        let file = std::path::Path::new(&dir).join("network/NEEDS.ts");
        let table = serde_json::to_string(super::NEEDS).unwrap();
        let text = format!(
            "// Written by platform/network/engine/src/invited.rs. Do not edit this file manually.\n\n\
             /** Parameters a caller sends only to an engine that has another\n \
             * method, as an older engine drops them unread at its door\n \
             * (ADR 0183, decision 9). */\n\
             export const NEEDS = {table}\n"
        );
        if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
        }
    }
}
