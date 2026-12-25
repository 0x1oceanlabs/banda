//! Which devices take this machine's pushes, whose each is, and on which
//! of theirs a Person looks at Banda now (ADR 0124, decision 10; ADR 0196,
//! decision 7). Each is a Person's own: where another looks is said to no
//! device of theirs. What calls a Person, and whether it is pushed, are
//! the `notifications` module's to say: this one has the facts, and sends.

use crate::invited::person;
use crate::{NetworkModule, Paired, Pushed, Subscription, asks, written};
use banda_kernel::{Call, DeviceId, Nothing, PersonId, Refusal, Stream, watching_as};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct PushTo {
    /// None to take pushes from this machine no more.
    #[serde(default)]
    #[ts(optional)]
    subscription: Option<Subscription>,
}

impl Paired {
    /// The devices that take pushes from this machine, by whose they are:
    /// the owner's, the network's, and each member's own (ADR 0196,
    /// decision 7).
    pub fn pushed(&self) -> BTreeMap<PersonId, Vec<DeviceId>> {
        let mut pushed: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (id, _) in self.0.pushes.all() {
            if let Some(one) = self.paired_now(id) {
                let person = one.person.unwrap_or(self.0.owner);
                pushed.entry(person).or_default().push(id);
            }
        }
        pushed
    }

    /// Whether `person` looks at Banda on some device that reaches this
    /// machine, as their devices say (`network.front`): they see there
    /// what calls them, and a push would say it twice.
    pub fn looking(&self, person: PersonId) -> bool {
        (self.0.front.borrow().iter()).any(|(whose, _)| *whose == person)
    }

    /// Whether `person` looks at it on `device`.
    pub fn looks_at(&self, person: PersonId, device: DeviceId) -> bool {
        self.0.front.borrow().contains(&(person, device))
    }

    /// Whether `person` looks at it on a device other than `device`, now
    /// and as it changes: where another Person looks is not said. A
    /// session begun by the id a device had before two logs met is ended by
    /// the door as they meet (`Changes::lost`), and its window with it:
    /// until then it may be heard as another device.
    pub(super) fn elsewhere(&self, person: PersonId, device: DeviceId) -> Stream {
        watching_as(self.0.front.subscribe(), move |front| {
            let other = |(whose, one): &(_, _)| *whose == person && *one != device;
            Some(Value::Bool(front.iter().any(other)))
        })
    }

    /// A window of `device` says `person` looks at Banda there, or, with
    /// `looks` false, no more.
    fn looks(&self, person: PersonId, device: DeviceId, looks: bool) {
        let window = (person, device);
        self.0.front.send_modify(|front| {
            if looks {
                front.push(window);
            } else if let Some(at) = front.iter().position(|one| *one == window) {
                front.swap_remove(at);
            }
        });
    }

    /// Keeps where `device`'s pushes go, under the id that stands for it
    /// now: a session begun before two logs met says the id it had then
    /// (#3712). A device paired here no more is refused, and nothing is
    /// kept.
    pub(super) fn keep_push(
        &self,
        device: DeviceId,
        to: Option<Subscription>,
    ) -> Result<(), Refusal> {
        {
            // A member's is removed under `changing`, then let go of.
            let _changing = self.0.changing.lock().unwrap();
            let apart = self.0.members_devices.lock().unwrap();
            if (apart.iter()).any(|one| one.id == device && one.removed_at.is_none()) {
                drop(apart);
                return self.0.pushes.keep(device, to);
            }
        }
        // Held as `settle` holds them, so no change of the log comes between.
        let log = self.0.log.lock().unwrap();
        let known = self.0.known.lock().unwrap();
        let live =
            |id: &DeviceId| (known.iter()).any(|one| one.id == *id && one.removed_at.is_none());
        let now = match live(&device) {
            true => Some(device),
            false => (log.read().now_of(&self.host_key_text(), device)).filter(live),
        };
        // Forgetting is never refused: the file may keep a removed one's.
        let Some(now) = now else {
            return match to {
                None => self.0.pushes.keep(device, None),
                Some(_) => Err(no_device()),
            };
        };
        self.0.pushes.keep(now, to)
    }

    /// Pushes `pushed` to `device`, where it said a push reaches it; or
    /// says why none went.
    pub async fn push(&self, device: DeviceId, pushed: &Pushed) -> Result<(), Refusal> {
        if self.paired_now(device).is_none() {
            return Err(no_device());
        }
        let took = self.0.pushes.has(device);
        let sent = self.0.pushes.push(device, pushed).await;
        // Its push service may say it is gone: it takes no more.
        if took && !self.0.pushes.has(device) {
            self.0.kept.send_modify(|kept| *kept += 1);
        }
        sent
    }
}

/// What a call about a device this machine has not paired now is told.
fn no_device() -> Refusal {
    Refusal::not_found("This machine has no such device.")
}

impl NetworkModule {
    pub(super) async fn push_to(&self, call: Call, to: PushTo) -> Result<(), Refusal> {
        let (paired, device) = (self.paired.clone(), asks(&call)?);
        written(move || {
            paired.keep_push(device, to.subscription)?;
            paired.0.kept.send_modify(|kept| *kept += 1);
            Ok(())
        })
        .await
    }

    pub(super) async fn front(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        let (device, person) = (asks(&call)?, person(&call)?);
        let (says, stream) = tokio::sync::mpsc::channel(1);
        let paired = self.paired.clone();
        paired.looks(person, device, true);
        tokio::spawn(async move {
            let _ = says.send(Value::Bool(true)).await;
            // Its device stopped hearing it, or its session ended.
            says.closed().await;
            paired.looks(person, device, false);
        });
        Ok(stream)
    }

    pub(super) async fn elsewhere(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(self.paired.elsewhere(person(&call)?, asks(&call)?))
    }

    pub(super) async fn push_try(&self, call: Call, _: Nothing) -> Result<(), Refusal> {
        let pushed = Pushed {
            title: "Banda".to_owned(),
            body: "Pushes from this machine reach this device.".to_owned(),
            tag: "banda.try".to_owned(),
            to: None,
            calls: None,
            at: None,
        };
        self.paired.push(asks(&call)?, &pushed).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_device_hears_that_its_person_looks_at_another_and_not_at_itself() {
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(state.path(), owner).unwrap();
        let (mac, phone) = (DeviceId::new(), DeviceId::new());
        let mut heard = paired.elsewhere(owner, mac);
        assert_eq!(heard.recv().await, Some(Value::Bool(false)));
        // Its own window in front is not another device's.
        paired.looks(owner, mac, true);
        assert_eq!(heard.recv().await, Some(Value::Bool(false)));
        assert!(paired.looking(owner));
        assert!(paired.looks_at(owner, mac) && !paired.looks_at(owner, phone));
        // Two of the phone's windows: it looks there until both let go.
        paired.looks(owner, phone, true);
        assert_eq!(heard.recv().await, Some(Value::Bool(true)));
        paired.looks(owner, phone, true);
        assert_eq!(heard.recv().await, Some(Value::Bool(true)));
        paired.looks(owner, phone, false);
        assert_eq!(heard.recv().await, Some(Value::Bool(true)));
        paired.looks(owner, phone, false);
        assert_eq!(heard.recv().await, Some(Value::Bool(false)));
        paired.looks(owner, mac, false);
        assert!(!paired.looking(owner));
    }

    #[tokio::test]
    async fn where_one_person_looks_is_said_to_no_other_persons_device() {
        let state = tempfile::tempdir().unwrap();
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let paired = Paired::open(state.path(), owner).unwrap();
        let (mac, phone, laptop) = (DeviceId::new(), DeviceId::new(), DeviceId::new());
        paired.looks(owner, mac, true);
        assert!(paired.looking(owner) && !paired.looking(ann));
        let said = async |person, device| paired.elsewhere(person, device).recv().await;
        assert_eq!(said(ann, phone).await, Some(Value::Bool(false)));
        // Hers in front is said to her other device, and not to the
        // owner's.
        paired.looks(owner, mac, false);
        paired.looks(ann, laptop, true);
        assert!(!paired.looking(owner) && paired.looking(ann));
        assert_eq!(said(ann, phone).await, Some(Value::Bool(true)));
        assert_eq!(said(owner, mac).await, Some(Value::Bool(false)));
    }
}
