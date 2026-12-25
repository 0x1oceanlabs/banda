//! The devices that ask to join this machine and wait for the Person, who
//! lets each in or sends it away by the code both screens show (ADR 0124,
//! decision 6). One that holds an invitation waits for nobody (invited.rs).

use super::*;

/// A device that asks to be paired, as `network.asking` says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Ask {
    /// The code its own screen shows: the Person allows it only where
    /// the two are the same.
    pub code: String,
    /// What it says it is called.
    pub name: String,
    pub kind: DeviceKind,
    /// The origin of the page that asks; none for a program with no page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<String>,
    /// When it asked, in ms since the epoch.
    #[ts(type = "number")]
    pub asked_at: i64,
    /// When its time is out.
    #[ts(type = "number")]
    pub until: i64,
}

/// An asking as it waits: what the Person sees of it, the key it proved,
/// and who hears the answer at the door.
pub(super) struct Waiting {
    pub(super) ask: Ask,
    pub(super) key: String,
    pub(super) answer: oneshot::Sender<Result<Came, Refusal>>,
}

/// The asking the Person answers, by its code.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Answer {
    /// As both screens show it: `4F7K-92QD`.
    code: String,
}

/// A code as the Person typed it, as the door says them: in capitals,
/// with its dash, and each letter that reads as a digit taken for it.
pub(super) fn typed(code: &str) -> String {
    let letters: String = code
        .chars()
        .filter(|letter| letter.is_ascii_alphanumeric())
        .map(|letter| match letter.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            letter => letter,
        })
        .collect();
    match letters.len() {
        8 => format!("{}-{}", &letters[..4], &letters[4..]),
        _ => letters,
    }
}

impl Paired {
    /// Keeps `one` until the Person answers it or its time is out.
    pub(super) fn waits(&self, one: Waiting) -> Result<(), Refusal> {
        {
            let mut waiting = self.0.waiting.lock().unwrap();
            // One device asks once: asked again, as from a page opened
            // anew, its older asking goes.
            waiting.retain(|other| other.key != one.key);
            if waiting.len() >= ASKING_MOST {
                return Err(Refusal::conflict(
                    "Too many devices ask to join this machine now. Try again in a few minutes.",
                ));
            }
            // A code names one asking: another key that came to the same
            // one asks again, on a new connection, for another.
            if waiting.iter().any(|other| other.ask.code == one.ask.code) {
                return Err(Refusal::conflict(
                    "Another device asks under this code now. Ask again.",
                ));
            }
            waiting.push(one);
        }
        self.tidy();
        Ok(())
    }

    /// Lets go of each asking whose time is out, or whose device went
    /// from the door, and says what is left to who hears them.
    pub(super) fn tidy(&self) {
        let now = now_ms();
        let mut waiting = self.0.waiting.lock().unwrap();
        waiting.retain(|one| one.ask.until > now && !one.answer.is_closed());
        let left: Vec<Ask> = waiting.iter().map(|one| one.ask.clone()).collect();
        self.0.asking.send_if_modified(|said| {
            let changed = *said != left;
            if changed {
                *said = left;
            }
            changed
        });
    }

    /// Takes the asking with `code` out, as the Person answers it; none
    /// with that code waits, as when its time ran out.
    fn answered(&self, code: &str) -> Result<Waiting, Refusal> {
        self.tidy();
        let code = typed(code);
        let mut waiting = self.0.waiting.lock().unwrap();
        let at = (waiting.iter().position(|one| one.ask.code == code)).ok_or_else(|| {
            Refusal::not_found("No device asks with this code now: its time may be out.")
        })?;
        Ok(waiting.remove(at))
    }

    /// Pairs the device that asks with `code`, by `by`'s session, and
    /// tells it at the door.
    pub(super) fn allow(
        &self,
        code: &str,
        by: Option<DeviceId>,
        person: PersonId,
    ) -> Result<PairedDevice, Refusal> {
        let Waiting { ask, key, answer } = self.answered(code)?;
        let add = Add {
            key,
            name: ask.name,
            kind: ask.kind,
            origin: ask.origin,
            here: false,
            // The Person allows it: one removed here comes back.
            again: true,
        };
        let paired = self.add_as(add, by, person);
        // Told either way: a device that was not paired asks again.
        let _ = answer.send(paired.clone().map(|device| device.id.into()));
        self.tidy();
        paired
    }

    /// Sends the device that asks with `code` away.
    pub(super) fn refuse(&self, code: &str) -> Result<(), Refusal> {
        let refused = Refusal::forbidden("This device was not allowed to join this machine.");
        let _ = self.answered(code)?.answer.send(Err(refused));
        self.tidy();
        Ok(())
    }
}

impl NetworkModule {
    pub(super) async fn asking(&self, _: Call, _: Nothing) -> Result<Stream, Refusal> {
        self.paired.tidy();
        Ok(watching(self.paired.0.asking.subscribe()))
    }

    pub(super) async fn allow(
        &self,
        call: Call,
        Answer { code }: Answer,
    ) -> Result<PairedDevice, Refusal> {
        let (paired, by, person) = (self.paired.clone(), call.device(), person(&call)?);
        written(move || paired.allow(&code, by, person)).await
    }

    pub(super) async fn refuse(&self, _: Call, Answer { code }: Answer) -> Result<(), Refusal> {
        self.paired.refuse(&code)
    }
}
