//! Invitations (ADR 0152, decision 3; ADR 0179, decision 15), and the
//! devices of members other than this machine's owner, which an
//! invitation lets in: they are kept apart from the network's log, which
//! is the owner's own network, in `members-devices.json`, and each acts as
//! its member.

use super::*;

/// What an invitation a device holds says: who made it, by which
/// device's session, and the role it offers.
#[derive(Clone, Copy)]
pub(super) struct Holds {
    by: Option<DeviceId>,
    person: PersonId,
    role: Option<Role>,
}

/// An invitation as it waits to be used.
pub(super) struct Invited {
    /// What the machine and the window tell it by: no secret.
    pub(super) id: String,
    pub(super) secret: [u8; 32],
    pub(super) until: i64,
    /// The device whose session made it; none for the console.
    pub(super) by: Option<DeviceId>,
    /// The Person who made it: the device it lets in is theirs, where it
    /// offers no role.
    pub(super) person: PersonId,
    /// The role it offers a Person new to this machine; none for a device
    /// of its maker's.
    pub(super) role: Option<Role>,
    /// The key of the device it let in, which alone it lets in again
    /// until its time is out, as where the door's word was lost on the
    /// way; none while no device used it.
    pub(super) used_by: Option<String>,
    /// That device, once it is paired: `network.list` says it.
    pub(super) device: Option<DeviceId>,
}

impl Invited {
    /// Whether the machine keeps it at `now`: until its time is out, and
    /// one a device used as long again, for the window that made it to
    /// read who came at its last moment.
    pub(super) fn kept(&self, now: i64) -> bool {
        let read_for = if self.used_by.is_some() {
            INVITED_FOR
        } else {
            0
        };
        self.until + read_for > now
    }
}

/// What `network.invite` is asked: the role it offers a Person new to
/// this machine, or none, for a device of the caller's own.
#[derive(Debug, Default, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Inviting {
    #[ts(optional)]
    role: Option<Role>,
}

/// With no params at all it reads as with no role, as it took none
/// before it took a role.
impl<'de> Deserialize<'de> for Inviting {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Said {
            #[serde(default)]
            role: Option<Role>,
        }
        let said = Option::<Said>::deserialize(deserializer)?;
        Ok(Self {
            role: said.and_then(|said| said.role),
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
    ) -> Result<(String, String, i64), Refusal> {
        let (mut secret, mut id) = ([0u8; 32], [0u8; 9]);
        let random = SystemRandom::new();
        random.fill(&mut secret).map_err(internal)?;
        random.fill(&mut id).map_err(internal)?;
        let id = URL_SAFE_NO_PAD.encode(id);
        let now = now_ms();
        let until = now + INVITED_FOR;
        let mut invitations = self.0.invitations.lock().unwrap();
        invitations.retain(|one| one.kept(now));
        if invitations.iter().filter(|one| one.until > now).count() >= INVITED_MOST {
            return Err(Refusal::conflict(
                "Too many invitations wait to be used on this machine. Use one, or try again \
                 in a few minutes.",
            ));
        }
        invitations.push(Invited {
            id: id.clone(),
            secret,
            until,
            by,
            person,
            role,
            used_by: None,
            device: None,
        });
        Ok((id, URL_SAFE_NO_PAD.encode(secret), until))
    }

    /// Holds for the device of `key` the invitation that `proof` proves
    /// on the connection the door gave `nonce`: what it says, and whether
    /// this device is the first to use it. Refused where it proves none
    /// that waits, or one another device used.
    pub(super) fn invited(
        &self,
        proof: &str,
        nonce: &str,
        key: &str,
    ) -> Result<(Holds, bool), Refusal> {
        let refused = || {
            Refusal::forbidden(
                "This invitation was used already, or its time is out. Make a new one on \
                 that machine.",
            )
        };
        let proof = URL_SAFE_NO_PAD.decode(proof).map_err(|_| refused())?;
        let message = devices::invited_message(nonce, key);
        let proves = |one: &Invited| {
            let secret = hmac::Key::new(hmac::HMAC_SHA256, &one.secret);
            hmac::verify(&secret, message.as_bytes(), &proof).is_ok()
        };
        let now = now_ms();
        let mut invitations = self.0.invitations.lock().unwrap();
        invitations.retain(|one| one.kept(now));
        let one = (invitations.iter_mut()).find(|one| one.until > now && proves(one));
        let one = one.ok_or_else(refused)?;
        let first = one.used_by.is_none();
        if one.used_by.as_deref().is_some_and(|used| used != key) {
            return Err(refused());
        }
        one.used_by = Some(key.to_owned());
        let holds = Holds {
            by: one.by,
            person: one.person,
            role: one.role,
        };
        Ok((holds, first))
    }

    /// The invitations of this machine that let a device in, each while
    /// the machine keeps it ([`Invited::kept`]).
    pub(super) fn used(&self) -> Vec<Used> {
        let invitations = self.0.invitations.lock().unwrap();
        let used = |one: &Invited| {
            one.device.map(|device| Used {
                invitation: one.id.clone(),
                device,
            })
        };
        invitations.iter().filter_map(used).collect()
    }

    /// The device of `key`, which holds the invitation it used, is
    /// `device`.
    pub(super) fn came(&self, key: &str, device: DeviceId) {
        let mut invitations = self.0.invitations.lock().unwrap();
        for one in invitations.iter_mut() {
            if one.used_by.as_deref() == Some(key) {
                one.device = Some(device);
            }
        }
    }

    /// The device of `key` came in by its invitation as `device`: an
    /// asking it left without one, as from another page, is answered so.
    pub(super) fn joined(&self, key: &str, device: DeviceId) {
        self.came(key, device);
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

    /// The device of `key` was not paired after all: the invitation it
    /// was the first to use waits for a device again.
    pub(super) fn uninvited(&self, key: &str) {
        let mut invitations = self.0.invitations.lock().unwrap();
        for one in invitations.iter_mut() {
            if one.used_by.as_deref() == Some(key) {
                one.used_by = None;
                one.device = None;
            }
        }
    }

    /// The members' devices paired now, the oldest first: `network.list`
    /// says them beside the network's.
    pub(super) fn listed_apart(&self) -> Vec<PairedDevice> {
        let apart = self.0.members_devices.lock().unwrap();
        (apart.iter().filter(|one| one.removed_at.is_none()))
            .cloned()
            .collect()
    }

    /// Whether `device` is a member's device, not the owner's.
    pub(super) fn is_apart(&self, device: DeviceId) -> bool {
        let apart = self.0.members_devices.lock().unwrap();
        apart.iter().any(|one| one.id == device)
    }

    /// Pairs the device `add` describes, by `by`'s session, as `person`
    /// pairs it: in the network's log for the owner, apart for any other
    /// admin, as theirs.
    pub(super) fn add_as(
        &self,
        add: Add,
        by: Option<DeviceId>,
        person: PersonId,
    ) -> Result<PairedDevice, Refusal> {
        match person == self.0.owner {
            true => self.add(add, by),
            false => self.pair_apart(add, by, person, false),
        }
    }

    /// Whether `key` is a member's device's, paired now.
    pub(super) fn apart(&self, key: &str) -> bool {
        let apart = self.0.members_devices.lock().unwrap();
        (apart.iter()).any(|one| one.removed_at.is_none() && one.key == key)
    }

    /// Pairs the device `add` describes as `person`'s, a member other
    /// than the owner, as an invitation `by` made let it in: kept apart
    /// from the network's log, which is the owner's own network.
    pub(super) fn pair_apart(
        &self,
        add: Add,
        by: Option<DeviceId>,
        person: PersonId,
        invited: bool,
    ) -> Result<PairedDevice, Refusal> {
        let (name, origin) = fitting(&add)?;
        let _changing = self.0.changing.lock().unwrap();
        self.no_machine(&add.key)?;
        if self.paired_as(&add.key, None).is_some() {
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
            invited,
            removed_at: None,
            machines: Vec::new(),
            person: Some(person),
        };
        let mut apart = self.0.members_devices.lock().unwrap().clone();
        apart.push(device.clone());
        self.keep_apart(apart)?;
        Ok(device)
    }

    /// Writes the members' devices' file, whole, and only then has the
    /// door read them so.
    pub(super) fn keep_apart(&self, apart: Vec<PairedDevice>) -> Result<(), Refusal> {
        keep_json(&self.0.members_devices_file, &apart).map_err(internal)?;
        *self.0.members_devices.lock().unwrap() = apart;
        self.0.kept.send_modify(|kept| *kept += 1);
        Ok(())
    }

    /// Pairs the device `add` describes as the invitation it holds says:
    /// a new member's, theirs and the role it offers; else its maker's,
    /// in the network's log where that is the owner.
    pub(super) fn pair_invited(&self, add: Add, holds: Holds) -> Result<Came, Refusal> {
        let Holds { by, person, role } = holds;
        let Some(role) = role else {
            let device = match person == self.0.owner {
                true => self.pair(add, by, true)?,
                false => self.pair_apart(add, by, person, true)?,
            };
            return Ok(device.id.into());
        };
        let member = NewMember {
            person: PersonId::new(),
            role,
            by: person,
        };
        let device = self.pair_apart(add, by, member.person, true)?;
        Ok(Came {
            device: device.id,
            member: Some(member),
        })
    }

    /// Takes back the member's device `device`, which the door did not
    /// let in after all: its record goes, and the invitation it used waits
    /// for a device again, so its key may come in by another.
    pub(super) fn unpaired(&self, device: DeviceId) {
        let _changing = self.0.changing.lock().unwrap();
        let mut apart = self.0.members_devices.lock().unwrap().clone();
        let Some(at) = apart.iter().position(|one| one.id == device) else {
            return;
        };
        let key = apart.remove(at).key;
        if let Err(refusal) = self.keep_apart(apart) {
            tracing::warn!(?refusal, "a member's device not let in stays in its file");
        }
        self.uninvited(&key);
    }

    /// Lets go of what `person`, taken out of this machine's members, had
    /// here: their devices are removed, each told so, and the invitations
    /// they made let in no one.
    pub(super) fn member_out(&self, person: PersonId) -> Result<(), Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let mut apart = self.0.members_devices.lock().unwrap().clone();
        let now = now_ms();
        let mut theirs = Vec::new();
        for one in apart.iter_mut() {
            if one.person == Some(person) && one.removed_at.is_none() {
                one.removed_at = Some(now);
                theirs.push(one.id);
            }
        }
        (self.0.invitations.lock().unwrap()).retain(|one| one.person != person);
        if theirs.is_empty() {
            return Ok(());
        }
        self.keep_apart(apart)?;
        for device in theirs {
            let _ = self.0.pushes.keep(device, None);
        }
        self.0.removals.send_modify(|removed| *removed += 1);
        Ok(())
    }

    /// Removes the member's device `device`, marked so it alone is told:
    /// whether it was one paired now.
    pub(super) fn remove_apart(&self, device: DeviceId) -> Result<bool, Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let mut apart = self.0.members_devices.lock().unwrap().clone();
        let live = |one: &&mut PairedDevice| one.id == device && one.removed_at.is_none();
        let Some(one) = apart.iter_mut().find(live) else {
            return Ok(false);
        };
        one.removed_at = Some(now_ms());
        self.keep_apart(apart)?;
        // As for a device of the network's log ([`Paired::settle`]).
        (self.0.invitations.lock().unwrap())
            .retain(|one| one.by != Some(device) && one.device != Some(device));
        let _ = self.0.pushes.keep(device, None);
        self.0.removals.send_modify(|removed| *removed += 1);
        Ok(true)
    }
}

/// Why an admin who is not this machine's owner is refused a change of
/// the network's log: the owner's own machines and devices.
pub(super) fn only_the_owner() -> Refusal {
    Refusal::forbidden(
        "Only this machine's owner changes their network: its machines, their devices and their Quiet.",
    )
}

impl NetworkModule {
    /// Refused where the caller is not this machine's owner, whose own
    /// network the log is ([`only_the_owner`]).
    pub(super) fn owners(&self, call: &Call) -> Result<(), Refusal> {
        match person(call)? == self.paired.0.owner {
            true => Ok(()),
            false => Err(only_the_owner()),
        }
    }
}

/// The Person who calls: an invitation, or a machine expected, is theirs.
/// An Agent reaches none of this module's methods: the machine's wall
/// refuses its pass.
pub(super) fn person(call: &Call) -> Result<PersonId, Refusal> {
    match call.participant() {
        banda_kernel::Participant::Person(person) => Ok(person),
        banda_kernel::Participant::Agent(_) => Err(Refusal::forbidden(
            "Only a Person invites, or expects a machine.",
        )),
    }
}

impl NetworkModule {
    pub(super) async fn invite(
        &self,
        call: Call,
        Inviting { role }: Inviting,
    ) -> Result<Invitation, Refusal> {
        // A Person new to this machine is an admin's to bring; a device of
        // one's own, any member's (ADR 0179, decision 15).
        if role.is_some() {
            call.allowed(Right::Administer).await?;
        }
        let person = person(&call)?;
        // Its relay first, which reaches it from any network; then its
        // doors on the tailnet.
        let doors: Vec<String> = self
            .paired
            .relay()
            .into_iter()
            .chain(self.doors().await)
            .collect();
        if doors.is_empty() {
            return Err(Refusal::conflict(
                "Nothing serves this machine's door beyond the machine itself, so no other \
                 device could use an invitation. Serve its door on your tailnet, or name a \
                 relay in machine.toml.",
            ));
        }
        let by = call.device();
        let (id, secret, until) = self.paired.invite(by, person, role)?;
        let host_key = self.paired.host_key_text();
        let link = |door: String| format!("{door}/#{host_key}.{secret}");
        let links = doors.into_iter().map(link).collect();
        Ok(Invitation {
            secret,
            host_key,
            id: Some(id),
            until,
            links,
            by,
        })
    }
}

/// The listener that hears who is taken out of this machine's members.
/// The members' devices `file` keeps; none where there is no file. One
/// that does not read is put aside, as `.unread`, and said in the log, so
/// no write that follows takes its place unseen.
pub(super) fn read_apart(file: &Path) -> std::io::Result<Vec<PairedDevice>> {
    match std::fs::read(file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(devices) => Ok(devices),
            Err(error) => {
                tracing::warn!(%error, "the members' devices file does not read: it is put aside");
                set_aside(file, "unread")?;
                Ok(Vec::new())
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}
