//! The network a member's device brings by its invitation (#2771), one at
//! a time: read whole, it says who she is here; the third one refused
//! spends the invitation.

use super::*;

/// Whether the door asks a device for its network: no engine does until
/// the rest of #2771 is in, and every member is a Person new here till
/// then. Held by engine/tests/door.rs (`invited_in`).
pub(super) const ASKED_FOR: bool = cfg!(test);

/// How many refused networks spend an invitation (#2771): each did not
/// read, or did not come in time.
const REFUSED_MOST: u8 = 3;

/// What a device hears whose network the door could not take, however it
/// failed: as for an ID this machine knows by another network, so the
/// words never say whom it knows (#2771).
pub(super) const NETWORK_UNREAD: &str =
    "This device's network could not be read: ask for a new invitation.";

fn unread() -> Refusal {
    Refusal::forbidden(NETWORK_UNREAD)
}

/// Why a device waits while another connection may bring a network.
pub(super) fn busy() -> Refusal {
    Refusal::conflict("This invitation is being used right now. Try again in a moment.")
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
        if one.brings {
            return Err(busy());
        }
        one.brings = true;
        Ok(())
    }

    /// Who the device of `key`, which holds the invitation told by `id`,
    /// is by the network `brought` takes: none where the device brings
    /// none, and the Person and root its network says where it reads
    /// ([`Paired::whose`]). Refused where it does not or did not come, and
    /// the invitation waits for a device again or is spent.
    pub(super) async fn who_comes(
        &self,
        brought: Option<oneshot::Receiver<Option<Vec<Value>>>>,
        id: &str,
        key: &str,
    ) -> Result<Option<(PersonId, String)>, Refusal> {
        let Some(brought) = brought else {
            return Ok(None);
        };
        let who = match brought.await {
            Ok(None) => Ok(None),
            Err(_) => Err(unread()),
            // Off the async workers: a long log is a second's work.
            Ok(Some(entries)) => {
                let (paired, at) = (self.clone(), key.to_owned());
                written(move || paired.whose(entries, &at)).await.map(Some)
            }
        };
        let mut invitations = self.0.invitations.lock().unwrap();
        if let Some(one) = invitations.iter_mut().find(|one| one.id == id) {
            one.brings = false;
            if let Err(why) = &who {
                // Not a member's, told so, nor a read that broke here.
                one.refused += u8::from(why.code == banda_kernel::Code::Forbidden);
                one.reopen(key);
            }
        }
        invitations.retain(|one| one.refused < REFUSED_MOST);
        who
    }

    /// Who the device of `key` is by the network it brought: the Person
    /// that network is, and its root, the host key that signed its first
    /// entry, where its log reads whole and has `key` as a device (#2771).
    /// Refused in the same words where it does not read, where
    /// its entries are more than a log holds, or where this machine knows
    /// that ID, a member's now or before, by another root or by none. One
    /// by the same root who is a member now is told so, before anything is
    /// kept under their ID: their other devices come by an invitation of
    /// their own.
    fn whose(&self, entries: Vec<Value>, key: &str) -> Result<(PersonId, String), Refusal> {
        let (person, root) = said(entries, key).ok_or_else(unread)?;
        let known = self.0.persons.lock().unwrap();
        if (known.roots.get(&person)).is_some_and(|held| held.as_ref() != Some(&root)) {
            return Err(unread());
        }
        if known.members.contains(&person) {
            return Err(Refusal::conflict(format!(
                "{person} is a member of this machine already."
            )));
        }
        Ok((person, root))
    }
}

/// The Person and the root the network of `entries` says, where it reads
/// whole and has `key` as a device.
fn said(entries: Vec<Value>, key: &str) -> Option<(PersonId, String)> {
    let entries: Vec<log::Entry> = serde_json::from_value(Value::Array(entries)).ok()?;
    let read = log::Log::brought(entries).ok()?;
    read.devices.iter().find(|one| one.stands(key))?;
    Some((read.begun?, read.root()?.to_owned()))
}
