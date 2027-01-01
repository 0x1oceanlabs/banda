//! The network a member's device brings by its invitation (#2771), one at
//! a time: vouched for and read whole, it says who she is here; the third
//! one refused spends the invitation. One whose ID this machine knows by
//! another network is refused too, and an admin may let it in by that
//! invitation alone (#5175).

use super::*;
use crate::vouching;

/// How many refused networks spend an invitation (#2771): each did not
/// read, had no fresh word for it, or did not come in time.
const REFUSED_MOST: u8 = 3;

/// What a device hears whose network the door could not take, however it
/// failed: as for an ID this machine knows by another network, so the
/// words never say whom it knows (#2771).
pub(super) const NETWORK_UNREAD: &str = "This device's network could not be read. Ask who invited you to look at the invitation, or to make a new one.";

fn unread() -> Refusal {
    Refusal::forbidden(NETWORK_UNREAD)
}

/// Every name that names a member, with the member it names, and every
/// ID the machine knows a Person by, with the root of the network that
/// brought them.
#[derive(Default)]
pub(crate) struct Persons {
    pub(crate) members: BTreeMap<PersonId, PersonId>,
    pub(crate) roots: BTreeMap<PersonId, Option<String>>,
}

/// What an invitation keeps of the networks devices bring by it.
#[derive(Default)]
pub(super) struct Networks {
    /// One is on its way: one at a time.
    pub(super) coming: bool,
    /// How many were refused.
    refused: u8,
    /// The first of an ID this machine knows by another root, for an admin
    /// to let in.
    claims: Option<Claims>,
}

impl Networks {
    /// Whether the device of `key` waits for an admin to let it in.
    fn keep_waiting(&self, key: &str) -> bool {
        (self.claims.as_ref()).is_some_and(|claims| !claims.let_in && claims.key == key)
    }
}

/// The network an invitation was refused for as this machine knows its ID
/// by another root, or by none (#5175).
struct Claims {
    person: PersonId,
    root: String,
    /// The key of the device that was refused.
    key: String,
    /// An admin lets it in, by this invitation alone: that ID from another
    /// network, or by another invitation, is refused as before.
    let_in: bool,
}

/// Who a device is by the network it brought.
pub(super) struct Brought {
    person: PersonId,
    root: String,
    /// This machine knows the ID by another root, or by none.
    other: bool,
    /// A member has the ID now.
    member: bool,
    /// It is the owner's own network, which comes in as no member.
    owner: bool,
}

/// Which network to let in by an invitation: `claimed` in `network.list`
/// says both.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct LetIn {
    /// The invitation, by its `id`.
    pub(super) id: String,
    /// The ID of the network it was refused for, as the admin read it.
    pub(super) person: PersonId,
}

/// An invitation a device was refused by, as this machine knows the ID its
/// network has by another network: it waits for an admin to let that
/// device in (`network.let_in`) or to drop it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Claimed {
    /// The invitation, by its `id`.
    pub(crate) invitation: String,
    /// The ID the device's network has: `members.known` says the name this
    /// machine knew it by, which may be another Person's.
    pub(crate) person: PersonId,
}

/// Why a device waits while another connection may bring a network, and
/// who calls an invitation back until its device is in or not.
pub(super) fn busy() -> Refusal {
    Refusal::new(
        banda_kernel::Code::Busy,
        "This invitation is being used right now. Try again in a moment.",
    )
}

impl Paired {
    /// Takes the invitation told by `id` for one device that may bring its
    /// network now, until [`Paired::who_comes`] says who it is: so one
    /// network at most is on its way for each, and each refused one
    /// counts. Refused where it let a device in, or another connection
    /// brings one.
    pub(super) fn brings_network(&self, id: &str) -> Result<(), Refusal> {
        let mut invitations = self.0.invitations.lock().unwrap();
        let one = invitations.iter_mut().find(|one| one.id == id);
        let one = one.filter(|one| one.device.is_none()).ok_or_else(used_up)?;
        if one.network.coming {
            return Err(busy());
        }
        one.network.coming = true;
        Ok(())
    }

    /// Who the device of `key`, which holds the invitation told by `id`,
    /// is by the network `brought` takes, on the connection the door gave
    /// `nonce`: none where the device brings none, and the Person and root
    /// its network says where the door takes it ([`Paired::whose`]).
    /// Refused where it does not or it did not come, and the invitation
    /// waits for a device again or is spent ([`Invited::came_as`]).
    pub(super) async fn who_comes(
        &self,
        brought: Option<oneshot::Receiver<Option<Value>>>,
        nonce: &str,
        id: &str,
        key: &str,
    ) -> Result<Option<(PersonId, String)>, Refusal> {
        let Some(brought) = brought else {
            return Ok(None);
        };
        let who = match brought.await {
            Ok(None) => Ok(None),
            Err(_) => Err(unread()),
            // As it was: nothing is read again till an admin let it in.
            Ok(Some(_)) if self.waits_for_admin(id, key) => Err(unread()),
            // Off the async workers: a long log is a second's work.
            Ok(Some(network)) => {
                let (paired, nonce, at) = (self.clone(), nonce.to_owned(), key.to_owned());
                written(move || paired.whose(network, &nonce, &at))
                    .await
                    .map(Some)
            }
        };
        let mut invitations = self.0.invitations.lock().unwrap();
        let who = match invitations.iter_mut().find(|one| one.id == id) {
            Some(one) => one.came_as(who, key),
            None => who.and(Err(used_up())),
        };
        drop(invitations);
        self.drop_invitations(|one| one.network.refused >= REFUSED_MOST);
        who
    }

    /// Whether the device of `key` was refused by the invitation told by
    /// `id` and waits for an admin to let it in.
    fn waits_for_admin(&self, id: &str, key: &str) -> bool {
        let invitations = self.0.invitations.lock().unwrap();
        (invitations.iter()).any(|one| one.id == id && one.network.keep_waiting(key))
    }

    /// The kernel did not take in the member `device` brings: a network an
    /// admin let in by its invitation waits for an admin again.
    pub(crate) fn not_taken_in(&self, device: DeviceId) {
        let mut invitations = self.0.invitations.lock().unwrap();
        let theirs = (invitations.iter_mut()).filter(|one| one.device == Some(device));
        for claims in theirs.filter_map(|one| one.network.claims.as_mut()) {
            claims.let_in = false;
        }
    }

    /// Who the device of `key` is by the network it brought: the Person
    /// that network is, and its root, the host key that signed its first
    /// entry, where a machine of it vouches for `key` on this connection
    /// ([`vouching::said`], #2771). Refused in the same words where none
    /// does or it does not read; whether this machine knows that ID, a
    /// member's now or before, by another root or by none, is said back.
    /// One by the same root who is a member now is told so, before anything
    /// is kept under their ID: their other devices come by an invitation of
    /// their own.
    fn whose(&self, network: Value, nonce: &str, key: &str) -> Result<Brought, Refusal> {
        let said = vouching::said(network, nonce, &self.host_key_text(), key);
        let (person, root) = said.ok_or_else(unread)?;
        let known = self.0.persons.lock().unwrap();
        let other = (known.roots.get(&person)).is_some_and(|held| held.as_ref() != Some(&root));
        // Whom the name names, the kernel says.
        let names = known.members.get(&person).copied();
        let member = names.is_some();
        if member && !other {
            return Err(Refusal::conflict(format!(
                "{person} is a member of this machine already."
            )));
        }
        Ok(Brought {
            person,
            root,
            other,
            member,
            owner: names == Some(self.0.owner),
        })
    }

    /// Whether `person` may be a member as their device is paired: they
    /// are, the kernel took them in or may and has not said so yet, or it
    /// said of no one. What it says of this device would be read as said of
    /// the other, and the other way round.
    pub(super) fn may_be_in(&self, person: PersonId) -> bool {
        // One look: the members may be told at any time.
        let may = {
            let members = &self.0.persons.lock().unwrap().members;
            members.is_empty() || members.contains_key(&person)
        };
        may || self.brought_already(person)
    }

    /// The invitations that wait for an admin to let their device in.
    pub(crate) fn claimed(&self) -> Vec<Claimed> {
        let now = now_ms();
        let invitations = self.0.invitations.lock().unwrap();
        let waits = |one: &Invited| {
            let claims = one.network.claims.as_ref()?;
            (!claims.let_in && one.waits(now)).then(|| Claimed {
                invitation: one.id.clone(),
                person: claims.person,
            })
        };
        invitations.iter().filter_map(waits).collect()
    }

    /// Has the invitation told by `id` let in the network of `person` it
    /// keeps ([`Claims`]) as its device asks again. Refused
    /// where it waits no more or for none of theirs, and while a member has
    /// that ID: the kernel binds it to another root only once an admin
    /// freed it (`members.free`).
    pub(super) fn let_in(&self, LetIn { id, person }: LetIn) -> Result<(), Refusal> {
        let member = self.0.persons.lock().unwrap().members.contains_key(&person);
        let now = now_ms();
        let mut invitations = self.0.invitations.lock().unwrap();
        let one = (invitations.iter_mut()).find(|one| one.id == id && one.waits(now));
        let network = &mut one.ok_or_else(used_up)?.network;
        let claims = network.claims.as_mut();
        let claims = claims.filter(|claims| claims.person == person);
        let claims = claims.ok_or_else(|| {
            Refusal::conflict("No device of that Person waits to be let in by this invitation.")
        })?;
        if member {
            return Err(Refusal::conflict(format!(
                "{person} is a member of this machine: take them out of it first."
            )));
        }
        claims.let_in = true;
        // What was refused before is not held against the one let in.
        network.refused = 0;
        Ok(())
    }
}

impl NetworkModule {
    /// Lets in, by the invitation it asked by, the network this machine
    /// knows the ID of by another ([`Paired::let_in`]).
    pub(crate) async fn let_in(&self, _: Call, waits: LetIn) -> Result<(), Refusal> {
        self.paired.let_in(waits)
    }
}

impl Invited {
    /// Whether it is good at `now` and has let no device in yet.
    pub(super) fn waits(&self, now: i64) -> bool {
        self.until > now && self.device.is_none()
    }

    /// Who the device of `key` comes in as by `who`, what its network
    /// says, and none where it brought none. One refused counts, but where
    /// it is a member's, told so, the read broke here, or the device waits
    /// for an admin, and the invitation waits for a device again, but where
    /// its key is being paired by it meanwhile, on another connection.
    pub(super) fn came_as(
        &mut self,
        who: Result<Option<Brought>, Refusal>,
        key: &str,
    ) -> Result<Option<(PersonId, String)>, Refusal> {
        self.network.coming = false;
        let who = match who {
            Ok(Some(brought)) if brought.other => self.claimed_by(brought, key).map(Some),
            Ok(who) => Ok(who.map(|brought| (brought.person, brought.root))),
            Err(why) => {
                let counts = why.code == banda_kernel::Code::Forbidden;
                self.network.refused += u8::from(counts && !self.network.keep_waiting(key));
                Err(why)
            }
        };
        if who.is_err() && !self.is_asked() {
            self.reopen(key);
        }
        who
    }

    /// A network of an ID this machine knows by another root, let in where
    /// an admin let it in and no member has that ID; else refused in the
    /// words of one that did not read. The first is kept for an admin to
    /// ([`Claims`]), but the owner's own: the refused count from anew then,
    /// and it is not one of them. A second before one is let in spends the
    /// invitation: an admin cannot tell which of two holds the link they
    /// made. That network by another device's key counts, and one an admin
    /// let in whose ID a member has by now waits for an admin again.
    fn claimed_by(&mut self, brought: Brought, key: &str) -> Result<(PersonId, String), Refusal> {
        let Brought { person, root, .. } = brought;
        match &mut self.network.claims {
            Some(kept) if kept.person == person && kept.root == root => {
                // Let in, it is the device that comes that would wait again.
                if kept.let_in {
                    kept.key = key.to_owned();
                    if !brought.member {
                        return Ok((person, root));
                    }
                    kept.let_in = false;
                }
                self.network.refused += u8::from(kept.key != key);
            }
            _ if brought.owner => self.network.refused += 1,
            Some(kept) if kept.let_in => self.network.refused += 1,
            Some(_) => self.network.refused = REFUSED_MOST,
            None => {
                self.network.refused = 0;
                self.network.claims = Some(Claims {
                    person,
                    root,
                    key: key.to_owned(),
                    let_in: false,
                });
            }
        }
        Err(unread())
    }
}
