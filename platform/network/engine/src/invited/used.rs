//! What becomes of an invitation as a device uses it: held by that
//! device's key, used once the device is paired, open again where it was
//! not after all, or dropped by who made it.

use super::*;
use std::time::Duration;

/// How long a calling back waits for the kernel's word on the device being
/// taken in: at most one fact written in the machine's log.
const WORD_WITHIN: Duration = Duration::from_secs(10);

/// What a calling back hears once the kernel's word came: refused as its
/// device is in, or dropped as it is not.
pub(crate) type CalledBack = oneshot::Receiver<Result<(), Refusal>>;

/// Why an invitation that let a device in is called back no more.
fn came_in() -> Refusal {
    Refusal::conflict(
        "A device came in by this invitation already: remove it from the machine's \
         members or devices instead.",
    )
}

/// An invitation that let a device in, as `network.list` says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Used {
    /// The invitation, by its `id`.
    pub invitation: String,
    /// The device it let in, or that held it and was paired already.
    pub device: DeviceId,
}

impl Paired {
    /// Of the invitations `keep` holds for: those that may let a device in
    /// still, each by its `id`, one a device is using now too, as it may
    /// not come in by it, and as the kernel may not take it in; and those
    /// that let one in, each while the machine keeps it ([`Invited::kept`]).
    /// Read at once: one that is good is in one of them.
    pub(crate) fn uses(&self, keep: impl Fn(&Holds) -> bool) -> (Vec<String>, Vec<Used>) {
        let now = now_ms();
        let (mut waits, mut used) = (Vec::new(), Vec::new());
        let invitations = self.0.invitations.lock().unwrap();
        // Its key may hold several: the kernel is asked by one of them.
        let asked = |device| (invitations.iter()).any(|one| one.asks_of(device));
        for one in invitations.iter().filter(|one| keep(&one.holds)) {
            let invitation = one.id.clone();
            match one.device {
                Some(device) if asked(device) => waits.push(invitation),
                Some(device) => used.push(Used { invitation, device }),
                None if one.waits(now) => waits.push(invitation),
                None => {}
            }
        }
        (waits, used)
    }
}

impl Invited {
    /// By when the answer to its device goes: a dial's time before the relay
    /// forgets the pass that carries it.
    pub(super) fn answer_by(&self) -> i64 {
        self.until - crate::relayed::DIALS_WITHIN.as_millis() as i64
    }

    /// The device of `key` that held it was not paired by it: it waits
    /// for a device again, unless one came in by it.
    pub(super) fn reopen(&mut self, key: &str) {
        if self.device.is_none() && self.used_by.as_deref() == Some(key) {
            self.used_by = None;
            self.asked = None;
        }
    }

    /// Whether the kernel is asked, or about to be, by it.
    pub(super) fn is_asked(&self) -> bool {
        self.asked.is_some()
    }

    /// Whether the kernel is asked by it if `device` comes in.
    fn asks_of(&self, device: DeviceId) -> bool {
        self.is_asked() && self.device == Some(device)
    }

    /// Whether nothing holds it any more: it was called back, and no device
    /// came in by it.
    fn over(&self) -> bool {
        self.called_back && self.used_by.is_none()
    }
}

impl Paired {
    /// Drops the invitation told by `id`, which let no device in: it lets
    /// none in, one that asks by it now neither. One that is gone already
    /// is dropped; one that let a device in is refused, as that device is
    /// in. While the kernel is asked whether its device may come in it is
    /// neither: it is called back, so it opens for no one again, and what
    /// comes back tells which by the kernel's word ([`Paired::call_back`]).
    pub(crate) fn uninvite(&self, id: &str) -> Result<Option<CalledBack>, Refusal> {
        // A device being paired by it now is in, or not, once that is done.
        let _one = self.0.invitations.pairing.lock().unwrap();
        let mut invitations = self.0.invitations.lock().unwrap();
        let named = (invitations.iter()).find(|one| one.id == id);
        if let Some(device) = named.and_then(|one| one.device) {
            let Some(asked) = word_on(&mut invitations, device) else {
                return Err(came_in());
            };
            let (answer, word) = oneshot::channel();
            asked.calls.retain(|one| !one.is_closed());
            asked.calls.push(answer);
            for one in invitations.iter_mut().filter(|one| one.id == id) {
                one.called_back = true;
            }
            return Ok(Some(word));
        }
        // Under the same lock as the look above: no device uses it between.
        invitations.retain(|one| one.id != id);
        drop(invitations);
        self.invitations_changed();
        Ok(None)
    }

    /// [`Paired::uninvite`], answered once it is known whether the device
    /// that was coming in by it is in: refused as it is, or dropped as it is
    /// not. `busy` where the kernel's word did not come in time: it is called
    /// back all the same.
    pub(super) async fn call_back(&self, id: String) -> Result<(), Refusal> {
        let paired = self.clone();
        let Some(word) = written(move || paired.uninvite(&id)).await? else {
            return Ok(());
        };
        match tokio::time::timeout(WORD_WITHIN, word).await {
            Ok(Ok(said)) => said,
            // No word, or none that will be heard here.
            _ => Err(network::busy()),
        }
    }

    /// Answers the device of `key`, paired here, that asks again: who it is,
    /// or where the kernel has yet to say whether it comes in, that word once
    /// it is there. Told to ask once more where it was taken back meanwhile.
    pub(crate) fn asked_again(
        &self,
        key: String,
        asking: Asking,
        answer: oneshot::Sender<Result<Came, Refusal>>,
    ) {
        let paired = self.clone();
        // It waits while one is being paired, or taken back.
        tokio::task::spawn_blocking(move || {
            let _one = paired.0.invitations.pairing.lock().unwrap();
            let it = |one: &PairedDevice| paired_from(one, &key, Some(&asking.origin));
            let Some((device, pending)) =
                (paired.recorded(it)).map(|one| (one.id, one.is_pending()))
            else {
                let _ = answer.send(Err(network::busy()));
                return;
            };
            // It needs no invitation, yet one it holds is used by it: the
            // window that made it hears who came, and no other device comes
            // in by it.
            if let Some(proof) = &asking.invited
                && paired.invited(proof, &asking.nonce, &key).is_ok()
            {
                paired.came(&key, device);
            }
            let mut invitations = paired.0.invitations.lock().unwrap();
            match word_on(&mut invitations, device) {
                Some(asked) => {
                    asked.hears.retain(|one| !one.is_closed());
                    asked.hears.push(answer);
                }
                // No word of it will be heard here.
                None if pending => drop(answer.send(Err(network::busy()))),
                None => drop(answer.send(Ok(device.into()))),
            }
        });
    }

    /// The kernel said whether `device` comes in, `yes` or not. Where it does
    /// not, each invitation it used waits for a device again, or goes where
    /// it was called back; so does one called back whose device was removed
    /// meanwhile. Who waits for that word hears it: a calling back, and the
    /// device that asked again. Whether an invitation waited for it.
    pub(super) fn word_came(&self, device: DeviceId, yes: bool) -> bool {
        let here = yes && self.paired_now(device).is_some();
        let mut invitations = self.0.invitations.lock().unwrap();
        let mut waited = Vec::new();
        for one in (invitations.iter_mut()).filter(|one| one.device == Some(device)) {
            if let Some(word) = one.asked.take() {
                one.word_at = now_ms();
                waited.push((word, yes || one.called_back));
            }
            if !yes || one.called_back && !here {
                one.used_by = None;
                one.device = None;
                one.answered = false;
            }
        }
        invitations.retain(|one| !one.over());
        drop(invitations);
        let asked = !waited.is_empty();
        for (Word { hears, calls }, closed) in waited {
            for answer in hears {
                let _ = answer.send(match closed {
                    _ if here => Ok(device.into()),
                    true => Err(used_up()),
                    // It may ask once more: its invitation waits again.
                    false => Err(network::busy()),
                });
            }
            for answer in calls {
                let _ = answer.send(if here { Err(came_in()) } else { Ok(()) });
            }
        }
        self.invitations_changed();
        asked
    }

    /// Takes back the member's device `device`, which the door did not
    /// let in after all: its record goes, and the invitation it used waits
    /// for a device again, so its key may come in by another.
    pub(crate) fn unpaired(&self, device: DeviceId) {
        // No look comes between its record's going and its invitation's.
        let _one = self.0.invitations.pairing.lock().unwrap();
        let taken = self.taken_back(device);
        // With none to take back it stays as it was, as the owner's own.
        self.word_came(device, taken.is_none());
        let Some(one) = taken else {
            return;
        };
        // Its admission failed. A removal while the door waited for it was
        // already reported by that write.
        if one.removed_at.is_none() {
            one.report("device removed", "door");
        }
        // A session it opened before the door said no ends.
        self.0.removals.send_modify(|removed| *removed += 1);
    }

    /// The door took in `device`: where an invitation let it in, by the
    /// kernel's word, the askings its key left elsewhere are answered now.
    /// One removed since is not in, and neither is one the file does not
    /// keep as in ([`Paired::accepted`]): it may ask again.
    pub(crate) fn taken_in(&self, device: DeviceId) {
        // No device that asks again looks between the two: it would find
        // neither a word to wait for nor that it is in.
        let one = self.0.invitations.pairing.lock().unwrap();
        if !self.accepted(device) {
            drop(one);
            return self.unpaired(device);
        }
        let asked = self.word_came(device, true);
        drop(one);
        match self.paired_now(device) {
            Some(one) if asked => self.answer_left(&one.key, device),
            Some(_) => {}
            // Removed as the word came: its invitation goes now.
            None => self.drop_invitations(|one| one.device == Some(device)),
        }
    }

    /// The device of `key`, which holds the invitation it used, is
    /// `device`.
    pub(crate) fn came(&self, key: &str, device: DeviceId) {
        let mut invitations = self.0.invitations.lock().unwrap();
        for one in (invitations.iter_mut()).filter(|one| one.used_by.as_deref() == Some(key)) {
            // One the kernel is asked about is that device's until its word,
            // removed meanwhile or not.
            if one.asked.is_none() || one.device.is_none() {
                one.device = Some(device);
            }
        }
    }

    /// Whether the kernel has yet to say if `device` comes in.
    pub(super) fn asked_about(&self, device: DeviceId) -> bool {
        let invitations = self.0.invitations.lock().unwrap();
        invitations.iter().any(|one| one.asks_of(device))
    }

    /// The device of `key` was paired by its invitation as `device`: it is
    /// in now, or once the kernel says so ([`Paired::taken_in`]).
    pub(super) fn joined(&self, key: &str, device: DeviceId) {
        self.came(key, device);
        if !self.asked_about(device) {
            self.answer_left(key, device);
        }
    }

    /// An asking the device of `key` left without an invitation, as from
    /// another page, is answered: it is `device` here.
    fn answer_left(&self, key: &str, device: DeviceId) {
        let left: Vec<Waiting> = {
            let mut waiting = self.0.waiting.lock().unwrap();
            let (left, stay) = waiting.drain(..).partition(|one| one.key == key);
            *waiting = stay;
            left
        };
        for one in left {
            let _ = one.answer.send(Ok(device.into()));
        }
        self.tidy();
    }

    /// Whether the invitation told by `id` still lets the device of `key`
    /// in, which held it a while ago: it was not dropped since, nor taken
    /// by another key, and one with a role let no device in yet. It is
    /// that device's then, and the kernel's to say whether it comes in.
    pub(super) fn still_invited(&self, id: &str, key: &str) -> bool {
        let mut invitations = self.0.invitations.lock().unwrap();
        let Some(one) = invitations.iter_mut().find(|one| one.id == id) else {
            return false;
        };
        if one.called_back
            || one.holds.role.is_some() && one.device.is_some()
            || one.used_by.as_deref().is_some_and(|used| used != key)
        {
            return false;
        }
        one.used_by = Some(key.to_owned());
        // One whose device was paired by it has had that word, or waits.
        if one.device.is_none() {
            one.asked = (!one.holds.owners(self.0.owner)).then(Word::default);
        }
        true
    }

    /// The device of `key`, which held the invitation told by `id`, was
    /// not paired by it: it waits for a device again, unless one came in
    /// by it meanwhile.
    pub(super) fn reopened(&self, id: &str, key: &str) {
        let mut invitations = self.0.invitations.lock().unwrap();
        if let Some(one) = invitations.iter_mut().find(|one| one.id == id) {
            one.reopen(key);
        }
        invitations.retain(|one| !one.over());
        drop(invitations);
        self.invitations_changed();
    }
}

/// Who waits for the kernel's word on `device`, where it has yet to say it.
/// Its key may hold several invitations: the kernel is asked by one of them.
fn word_on(invitations: &mut [Invited], device: DeviceId) -> Option<&mut Word> {
    (invitations
        .iter_mut()
        .filter(|one| one.device == Some(device)))
    .find_map(|one| one.asked.as_mut())
}

#[cfg(test)]
impl Paired {
    pub(super) fn is_called_back(&self, id: &str) -> bool {
        let invitations = self.0.invitations.lock().unwrap();
        (invitations.iter()).any(|one| one.id == id && one.called_back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::tests::Unwritten;
    use crate::tests::{asking, bare, holding, until};
    use banda_kernel::Code;
    use banda_kernel::devices::Devices;

    /// A machine with an invitation of `maker`'s, or its owner's, and
    /// how the device of a key asks by it.
    struct Made {
        _at: Arc<tempfile::TempDir>,
        paired: Paired,
        id: String,
        secret: String,
    }

    impl Made {
        fn by(maker: Option<PersonId>, role: Option<Role>) -> Made {
            let at = Arc::new(tempfile::tempdir().unwrap());
            let owner = PersonId::new();
            let paired = Paired::open(at.path(), owner).unwrap();
            Made::on(&at, &paired, maker.unwrap_or(owner), role)
        }

        fn on(
            at: &Arc<tempfile::TempDir>,
            paired: &Paired,
            maker: PersonId,
            role: Option<Role>,
        ) -> Made {
            let name = role.map(|_| "Ann".to_owned());
            let (id, secret, _) = paired.invite(None, maker, role, name).unwrap();
            Made {
                _at: at.clone(),
                paired: paired.clone(),
                id,
                secret,
            }
        }

        /// One more invitation of the same machine.
        fn another(&self, maker: PersonId, role: Option<Role>) -> Made {
            Made::on(&self._at, &self.paired, maker, role)
        }

        fn asks(&self, byte: u8) -> Result<Asked, Refusal> {
            let code = format!("AAAA-{byte:04}");
            (self.paired).ask(holding(asking(byte, "Laptop", &code), &self.secret))
        }

        /// The device the port let in, which the kernel is asked about then.
        async fn comes(&self, byte: u8) -> DeviceId {
            bare(self.asks(byte)).await.unwrap().unwrap().device
        }

        /// Calls it back, and lets that run until it waits for the kernel.
        async fn called_back(&self) -> tokio::task::JoinHandle<Result<(), Refusal>> {
            let (paired, id) = (self.paired.clone(), self.id.clone());
            let back = tokio::spawn(async move { paired.call_back(id).await });
            let called = || self.paired.is_called_back(&self.id) || back.is_finished();
            until("called back", called).await;
            back
        }

        /// The kernel says its word on `device`, `yes` or not.
        async fn word(&self, device: DeviceId, yes: bool) {
            match yes {
                true => Devices::reaches(&self.paired, device).await,
                false => self.paired.unpaired(device),
            }
        }

        /// How many wait for the word, as they asked again.
        fn hears(&self) -> usize {
            let invitations = self.paired.0.invitations.lock().unwrap();
            (invitations.iter().filter_map(|one| one.asked.as_ref()))
                .map(|word| word.hears.len())
                .sum()
        }

        fn listed(&self) -> usize {
            self.paired.listed_apart().len()
        }
    }

    /// Both an admin's for a Person new here and a member's for a device of
    /// their own.
    fn each() -> [Made; 2] {
        let member = || Some(PersonId::new());
        [
            Made::by(member(), Some(Role::Member)),
            Made::by(member(), None),
        ]
    }

    /// One nobody called back waits for a device again, as before.
    #[tokio::test]
    async fn one_refused_opens_again_where_nobody_called_it_back() {
        for made in each() {
            let device = made.comes(1).await;
            made.paired.unpaired(device);
            let other = made.comes(2).await;
            Devices::reaches(&made.paired, other).await;
            assert_eq!(made.listed(), 1);
        }
    }

    /// The device that asks again meanwhile hears the kernel's word, and
    /// nothing before it.
    #[tokio::test]
    async fn a_device_that_asks_again_hears_the_same_word() {
        for comes_in in [true, false] {
            for made in each() {
                let device = made.comes(1).await;
                let again = made.paired.ask(asking(1, "Laptop", "AAAA-0001"));
                let mut heard = [bare(made.asks(1)), bare(again)];
                until("both wait", || made.hears() == 2).await;
                for one in &mut heard {
                    let nothing = oneshot::error::TryRecvError::Empty;
                    assert_eq!(one.try_recv().unwrap_err(), nothing);
                }
                made.word(device, comes_in).await;
                for one in heard {
                    let said = one.await.unwrap().map(|came| came.device);
                    match comes_in {
                        true => assert_eq!(said.unwrap(), device),
                        // Its invitation waits again: it may ask by it.
                        false => assert_eq!(said.unwrap_err().code, Code::Busy),
                    }
                }
            }
        }
    }

    /// Its device removed while the kernel is asked, an invitation is gone
    /// whatever the kernel says, and that device is not in.
    #[tokio::test]
    async fn one_whose_device_was_removed_before_the_word_is_gone() {
        for comes_in in [true, false] {
            for made in each() {
                let device = made.comes(1).await;
                let back = made.called_back().await;
                let again = bare(made.paired.ask(asking(1, "Laptop", "AAAA-0001")));
                until("it waits", || made.hears() == 1).await;
                made.paired.remove_apart(device, None).unwrap();
                assert!(made.asks(1).is_err(), "called back, it pairs no key again");
                made.word(device, comes_in).await;
                back.await.unwrap().expect("it lets no one in");
                assert_eq!(again.await.unwrap().unwrap_err().code, Code::Forbidden);
                assert!(made.paired.holds(&made.id).is_none());
                assert!(
                    !made
                        .paired
                        .invites(&vouched::pass_key(&key_bytes(&made.secret).unwrap()))
                );
            }
        }
    }

    /// A key that holds two invitations is paired by one of them: the other,
    /// called back meanwhile, stays closed too.
    #[tokio::test]
    async fn the_other_invitation_of_its_key_waits_for_the_same_word() {
        let cases = [(true, true), (true, false), (false, true), (false, false)];
        for (made, (yes, late)) in
            (cases.into_iter()).flat_map(|case| each().map(|made| (made, case)))
        {
            let maker = made.paired.holds(&made.id).unwrap();
            let other = made.another(maker.person, maker.role);
            // Both are held before either pairs it, and one of them does.
            let (one, two) = (bare(made.asks(1)), bare(other.asks(1)));
            let (one, two) = (one.await.unwrap(), two.await.unwrap());
            assert!(one.is_ok() != two.is_ok());
            let (used, other) = if one.is_ok() {
                (made, other)
            } else {
                (other, made)
            };
            let device = one.or(two).unwrap().device;
            let (waits, in_by) = used.paired.uses(|_| true);
            assert!(waits.len() == 2 && in_by.is_empty(), "neither let it in");
            let back = other.called_back().await;
            assert!(!back.is_finished(), "it waits for the kernel");
            if late {
                // Its time runs out, and it is let go of before the word.
                for one in (used.paired.0.invitations.lock().unwrap().iter_mut())
                    .filter(|one| one.id == other.id)
                {
                    one.until = now_ms() - 3 * INVITED_FOR;
                }
                used.another(used.paired.0.owner, None);
            }
            assert_eq!(used.paired.holds(&other.id).is_none(), late);
            if yes {
                used.paired.taken_in(device);
                let refused = back.await.unwrap().unwrap_err();
                assert_eq!(refused.code, Code::Conflict);
                continue;
            }
            used.paired.unpaired(device);
            back.await.unwrap().expect("no device is in by it");
            assert!(other.asks(2).is_err());
            // The one nobody called back is open again.
            used.comes(2).await;
        }
    }

    /// While its key is being paired by it, that key's network on another
    /// connection is refused: the invitation is that device's all the same.
    #[tokio::test]
    async fn a_refused_network_opens_none_whose_key_is_being_paired() {
        for made in each() {
            let text = URL_SAFE_NO_PAD.encode([1; 32]);
            assert!(made.paired.still_invited(&made.id, &text));
            let refused = Err(Refusal::forbidden("its network"));
            let who = made.paired.0.invitations.lock().unwrap()[0].came_as(refused, &text);
            assert!(who.is_err());
            let device = DeviceId::new();
            made.paired.joined(&text, device);
            assert!(made.paired.asked_about(device));
            assert!(made.asks(2).is_err(), "no other key comes in by it");
            let back = made.paired.uninvite(&made.id).unwrap();
            assert!(back.is_some(), "it waits for the kernel");
        }
    }

    /// The device is removed while the kernel is asked, and its key comes by
    /// a newer invitation: the word on the first is none on the second.
    #[tokio::test]
    async fn the_word_on_a_device_removed_since_is_none_on_its_next() {
        for made in each() {
            let first = made.comes(1).await;
            made.paired.remove_apart(first, None).unwrap();
            let maker = made.paired.holds(&made.id).unwrap();
            let newer = made.another(maker.person, maker.role);
            let second = newer.comes(1).await;
            assert_ne!(first, second);
            made.paired.unpaired(first);
            assert!(made.asks(2).is_err(), "it went with its device");
            assert!(newer.asks(2).is_err(), "it is used");
            let waits = newer.paired.uninvite(&newer.id).unwrap();
            assert!(waits.is_some(), "it waits for the kernel");
            Devices::reaches(&newer.paired, second).await;
            let refused = newer.paired.uninvite(&newer.id).unwrap_err();
            assert_eq!(refused.code, Code::Conflict);
            assert_eq!(newer.comes(1).await, second);
        }
    }

    /// Its maker's device goes while the kernel is asked: who calls it back
    /// still hears that word.
    #[tokio::test]
    async fn one_dropped_before_the_word_goes_by_it() {
        for comes_in in [true, false] {
            for made in each() {
                let device = made.comes(1).await;
                made.paired.drop_invitations(|one| one.id == made.id);
                let back = made.called_back().await;
                made.word(device, comes_in).await;
                assert_eq!(back.await.unwrap().is_err(), comes_in);
                assert!(made.asks(2).is_err());
            }
        }
    }

    /// Its key is no second device's before the word, whoever pairs it, nor
    /// another page's.
    #[tokio::test]
    async fn a_key_that_waits_for_the_word_is_paired_as_no_other() {
        for made in each() {
            made.comes(1).await;
            let owner = made.paired.0.owner;
            for person in [owner, PersonId::new()] {
                let add = crate::tests::add(&URL_SAFE_NO_PAD.encode([1; 32]), "Phone");
                let refused = made.paired.add_as(add, None, person).unwrap_err();
                assert_eq!(refused.code, Code::Conflict);
            }
            assert_eq!(made.paired.0.members_devices.lock().unwrap().len(), 1);
            assert!(made.paired.listed().is_empty());
        }
    }

    /// The ID a device brought came to name the owner before the kernel's
    /// word, as this machine joined a network: that is no yes to it.
    #[tokio::test]
    async fn a_name_of_the_owners_is_no_yes_to_who_brought_it() {
        let made = Made::by(None, Some(Role::Member));
        let device = made.comes(1).await;
        let owner = made.paired.0.owner;
        let its = |one: &PairedDevice| one.id == device;
        let brought = made.paired.recorded(its).unwrap().person.unwrap();
        let named = [(owner, owner), (brought, owner)].into();
        Devices::members(&made.paired, &named, &Default::default());
        let waits = made.paired.recorded(its).expect("it waits for the word");
        assert!(waits.is_pending());
        made.paired.unpaired(device);
        assert!(made.paired.recorded(its).is_none());
    }

    /// The time of an invitation runs out while the kernel is asked, as the
    /// machine slept: its device that asks again and a calling back wait for
    /// the word all the same.
    #[tokio::test]
    async fn one_whose_time_is_out_waits_for_the_word_all_the_same() {
        for (made, yes) in each()
            .into_iter()
            .zip([true, false])
            .chain(each().into_iter().zip([false, true]))
        {
            let device = made.comes(1).await;
            let long_ago = now_ms() - 3 * INVITED_FOR;
            made.paired.0.invitations.lock().unwrap()[0].until = long_ago;
            // Each of these lets go of those whose time is out.
            made.another(made.paired.0.owner, None);
            let again = tokio::spawn(bare(made.asks(1)));
            until("it waits", || made.hears() == 1 || again.is_finished()).await;
            assert!(!again.is_finished(), "it is told nothing before the word");
            let back = made.called_back().await;
            assert!(!back.is_finished());
            made.word(device, yes).await;
            assert_eq!(again.await.unwrap().unwrap().is_ok(), yes);
            assert_eq!(back.await.unwrap().is_err(), yes);
        }
    }

    /// The kernel's word is a calling back's own: it hears whether the device
    /// is in though no invitation is left here as it comes to read it.
    #[tokio::test]
    async fn who_calls_one_back_hears_the_word_whatever_is_let_go_of() {
        for (made, yes) in
            (each().into_iter().zip([true, false])).chain(each().into_iter().zip([false, true]))
        {
            let device = made.comes(1).await;
            made.paired.0.invitations.lock().unwrap()[0].until = now_ms() - 3 * INVITED_FOR;
            let back = made.called_back().await;
            assert!(!back.is_finished(), "it waits for the kernel");
            // It runs no further before the await below.
            match yes {
                true => made.paired.taken_in(device),
                false => made.paired.unpaired(device),
            }
            made.paired.0.invitations.lock().unwrap().clear();
            assert!(!back.is_finished());
            let said = back.await.unwrap().map_err(|refused| refused.code);
            assert_eq!(said, if yes { Err(Code::Conflict) } else { Ok(()) });
        }
    }

    /// One whose device the kernel took in after its time is kept from that
    /// word on, as long as any other: who calls it back then, or again after
    /// `busy`, hears the device is in. It lets no one else in.
    #[tokio::test]
    async fn one_whose_word_came_after_its_time_is_kept_from_that_word() {
        for made in each() {
            let device = made.comes(1).await;
            made.paired.0.invitations.lock().unwrap()[0].until = now_ms() - 3 * INVITED_FOR;
            made.paired.taken_in(device);
            // Each of these lets go of those whose time is out.
            made.another(made.paired.0.owner, None);
            let refused = made.paired.uninvite(&made.id).unwrap_err();
            assert_eq!(refused.code, Code::Conflict);
            assert!(made.asks(2).is_err());
            let (_, used) = made.paired.uses(|_| true);
            assert_eq!(used.len(), 1, "the window reads who came");
            made.paired.0.invitations.lock().unwrap()[0].word_at -= INVITED_FOR;
            made.another(made.paired.0.owner, None);
            assert!(made.paired.holds(&made.id).is_none(), "not for good");
        }
    }

    /// One whose word no invitation waits for is told nothing of itself.
    #[tokio::test]
    async fn one_asked_about_by_no_invitation_is_told_nothing() {
        for made in each() {
            made.comes(1).await;
            made.paired.0.invitations.lock().unwrap().clear();
            let asking = asking(1, "Laptop", "AAAA-0002");
            let said = bare(made.paired.ask(asking)).await.unwrap();
            assert_eq!(said.unwrap_err().code, Code::Busy);
        }
    }

    /// A telling of the members waits while a device is being paired: between
    /// its record and its being on its way it would be let go of.
    #[tokio::test]
    async fn a_telling_of_the_members_waits_for_a_device_being_paired() {
        let made = Made::by(None, Some(Role::Member));
        let paired = made.paired.clone();
        let pairing = made.paired.0.invitations.pairing.lock().unwrap();
        let told = std::thread::spawn(move || paired.members_now(&[paired.0.owner].into()));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!told.is_finished());
        drop(pairing);
        told.join().unwrap().unwrap();
    }

    /// A device that asks again looks at its record and at who waits for the
    /// word under one lock: it is taken in before both, or after.
    #[tokio::test]
    async fn a_device_is_taken_in_between_no_two_looks_of_one_that_asks_again() {
        for made in each() {
            let device = made.comes(1).await;
            let paired = made.paired.clone();
            let pairing = made.paired.0.invitations.pairing.lock().unwrap();
            let taken = std::thread::spawn(move || paired.taken_in(device));
            std::thread::sleep(std::time::Duration::from_millis(100));
            let its = |one: &PairedDevice| one.id == device;
            assert!(made.paired.recorded(its).unwrap().is_pending());
            assert!(made.paired.asked_about(device));
            drop(pairing);
            taken.join().unwrap();
            assert!(made.paired.paired_now(device).is_some());
        }
    }

    /// The members told from before the kernel took their Person in may come
    /// after that word: the device stays, till they are told without them
    /// once they were a member.
    #[tokio::test]
    async fn a_telling_of_the_members_from_before_the_word_lets_go_of_no_one() {
        let made = Made::by(None, Some(Role::Member));
        let device = made.comes(1).await;
        let owner = made.paired.0.owner;
        let ann = made.paired.recorded(|one| one.id == device).unwrap();
        Devices::reaches(&made.paired, device).await;
        made.paired.members_now(&[owner].into()).unwrap();
        assert!(made.paired.paired_now(device).is_some());
        let members = [owner, ann.person.unwrap()];
        made.paired.members_now(&members.into()).unwrap();
        assert!(made.paired.paired_now(device).is_some());
        made.paired.members_now(&[owner].into()).unwrap();
        assert!(made.paired.paired_now(device).is_none());
    }

    /// An asking its key left without the invitation, as from another page,
    /// is answered by the kernel's word and not before.
    #[tokio::test]
    async fn an_asking_left_elsewhere_is_answered_once_the_device_is_in() {
        for made in each() {
            let left = made.paired.ask(asking(1, "Laptop", "BBBB-0001")).unwrap();
            let mut left = left.answer;
            let device = made.comes(1).await;
            assert!(left.try_recv().is_err(), "the kernel said nothing yet");
            Devices::reaches(&made.paired, device).await;
            assert_eq!(left.await.unwrap().unwrap().device, device);
        }
    }

    /// Its key from another page, once it is in, is refused as ever, and the
    /// kernel is asked nothing anew.
    #[tokio::test]
    async fn a_key_that_is_in_opens_no_word_anew_from_another_page() {
        let made = Made::by(Some(PersonId::new()), None);
        let device = made.comes(1).await;
        Devices::reaches(&made.paired, device).await;
        let page = Asking {
            origin: Some("https://other.example".to_owned()),
            ..asking(1, "Laptop", "AAAA-0001")
        };
        let refused = bare(made.paired.ask(holding(page, &made.secret))).await;
        assert_eq!(refused.unwrap().unwrap_err().code, Code::Conflict);
        let back = made.paired.uninvite(&made.id).unwrap_err();
        assert_eq!(back.code, Code::Conflict, "{back:?}");
        assert_eq!(made.comes(1).await, device);
    }

    /// Nobody takes the owner's right to bring a device of theirs, so theirs
    /// is in as it is paired.
    #[tokio::test]
    async fn the_owners_own_device_is_in_at_once() {
        let made = Made::by(None, None);
        let device = made.comes(1).await;
        let refused = made.paired.call_back(made.id.clone()).await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict);
        assert_eq!(made.comes(1).await, device);
    }

    /// The record that could not be taken out of its file is read no more:
    /// neither its device nor another comes in, and the next write leaves it
    /// out of the file.
    #[cfg(unix)]
    #[tokio::test]
    async fn one_whose_record_stays_in_the_file_is_closed_all_the_same() {
        for made in each() {
            let device = made.comes(1).await;
            let back = made.called_back().await;
            let file = Unwritten::of(&made.paired);
            made.paired.unpaired(device);
            back.await.unwrap().expect("no device is in by it");
            assert!(made.paired.device(device).is_none());
            for key in [1, 2] {
                assert!(made.asks(key).is_err(), "it lets no one in");
            }
            file.back();
            let key = URL_SAFE_NO_PAD.encode([7; 32]);
            let add = crate::tests::add(&key, "Phone");
            made.paired.add_as(add, None, PersonId::new()).unwrap();
            let kept = read_apart(&made.paired.0.members_devices_file).unwrap();
            assert!(kept.iter().all(|one| one.id != device), "{kept:?}");
        }
    }

    /// A Person new here is in though the file did not take their device: it
    /// is written again until it has it, so a start finds them.
    #[cfg(unix)]
    #[tokio::test(start_paused = true)]
    async fn who_is_in_is_in_the_file_once_it_writes() {
        let made = Made::by(Some(PersonId::new()), Some(Role::Member));
        let device = made.comes(1).await;
        let unwritten = Unwritten::of(&made.paired);
        Devices::reaches(&made.paired, device).await;
        assert!(made.paired.paired_now(device).is_some());
        // Tried in vain first.
        tokio::time::sleep(super::pending::AGAIN * 3 / 2).await;
        unwritten.back();
        let file = &made.paired.0.members_devices_file;
        let has = || read_apart(file).is_ok_and(|all| all.iter().any(|one| one.id == device));
        assert!(!has());
        for _ in 0..10 {
            tokio::time::sleep(super::pending::AGAIN).await;
            if has() {
                return;
            }
        }
        panic!("it is not written again");
    }

    /// It waits beside the other commands of its session, and holds up none.
    #[tokio::test]
    async fn a_calling_back_holds_up_no_other_command() {
        let made = Made::by(None, None);
        let module = crate::NetworkModule::new(made.paired.clone(), 443);
        assert!(banda_kernel::Module::runs_on(&module, "uninvite"));
        assert!(!banda_kernel::Module::runs_on(&module, "invite"));
    }

    /// With no word from the kernel the caller is not left waiting, and it
    /// stays called back.
    #[tokio::test(start_paused = true)]
    async fn one_called_back_with_no_word_is_answered_in_time() {
        for made in each() {
            let device = made.comes(1).await;
            let said = made.paired.call_back(made.id.clone()).await;
            assert_eq!(said.unwrap_err().code, Code::Busy);
            made.paired.unpaired(device);
            assert!(made.asks(2).is_err());
            assert!(made.paired.holds(&made.id).is_none(), "it is gone");
        }
    }
}
