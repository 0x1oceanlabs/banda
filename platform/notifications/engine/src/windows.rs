//! The windows that hear which Tasks to tell their Person of (ADR 0196,
//! decision 3): each is said only what its device is to tell.

use crate::{Said, Tell};
use banda_kernel::{DeviceId, PersonId, Stream};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, watch};
use tokio::task::AbortHandle;

/// How many words wait for a window that does not read them: one further
/// behind misses what comes then.
const WAIT: usize = 64;

/// The windows that hear this machine, whosesoever.
#[derive(Clone, Default)]
pub struct Windows(Arc<Inner>);

#[derive(Default)]
struct Inner {
    heard: Mutex<Vec<Window>>,
    /// Moves as a window comes or goes.
    changes: watch::Sender<u64>,
}

struct Window {
    person: PersonId,
    device: DeviceId,
    says: mpsc::Sender<Value>,
    /// It heard what called its Person as it came.
    knows: bool,
    /// What takes it out as it lets go.
    ends: AbortHandle,
}

impl Drop for Window {
    /// Its stream ends, though it let go of nothing: `ends` holds it too.
    fn drop(&mut self) {
        self.ends.abort();
    }
}

impl Window {
    /// Whether it heard `said`: a full one misses it.
    fn hears(&self, said: &Said) -> bool {
        let sent = self.says.try_send(json!(said));
        if let Err(TrySendError::Full(_)) = &sent {
            tracing::warn!(device = %self.device, "a window that does not read missed what calls its Person");
        }
        sent.is_ok()
    }
}

impl Windows {
    /// What a window of `person`'s on `device` hears from now until it
    /// lets go: nothing before their Tasks are read once more ([`tell`]).
    ///
    /// [`tell`]: Windows::tell
    pub(crate) fn hear(&self, person: PersonId, device: DeviceId) -> Stream {
        let (says, stream) = mpsc::channel(WAIT);
        let (windows, ends) = (self.clone(), says.clone());
        let ends = tokio::spawn(async move {
            ends.closed().await;
            windows.change(|heard| heard.retain(|window| !window.says.same_channel(&ends)));
        });
        self.change(|heard| {
            heard.push(Window {
                person,
                device,
                says,
                knows: false,
                ends: ends.abort_handle(),
            });
        });
        stream
    }

    /// Says `tells`, what is news to `person`, to each window of theirs
    /// whose device is to tell them, as `goes` says; and `calling`, all
    /// that calls them now, to each that came since the last time.
    pub(crate) fn tell(
        &self,
        person: PersonId,
        goes: impl Fn(DeviceId) -> bool,
        calling: Vec<Tell>,
        tells: Vec<Tell>,
    ) {
        let news = !tells.is_empty();
        let (calling, tells) = (Said::Calling(calling), Said::Tell(tells));
        let mut heard = self.0.heard.lock().unwrap();
        for window in heard.iter_mut().filter(|window| window.person == person) {
            if !window.knows {
                window.knows = window.hears(&calling);
            } else if news && goes(window.device) {
                window.hears(&tells);
            }
        }
    }

    /// Ends what `person`'s windows hear, as nobody reads their Tasks any
    /// more: each tells them by itself from then on.
    pub(crate) fn let_go(&self, person: PersonId) {
        if self.persons().contains(&person) {
            self.change(|heard| heard.retain(|window| window.person != person));
        }
    }

    /// Whose windows hear.
    pub(crate) fn persons(&self) -> BTreeSet<PersonId> {
        (self.0.heard.lock().unwrap().iter())
            .map(|window| window.person)
            .collect()
    }

    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.0.changes.subscribe()
    }

    fn change(&self, change: impl FnOnce(&mut Vec<Window>)) {
        change(&mut self.0.heard.lock().unwrap());
        self.0.changes.send_modify(|count| *count += 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Chime;

    #[tokio::test]
    async fn a_window_hears_what_its_device_is_to_tell_its_person_of() {
        let windows = Windows::default();
        let (ann, bob) = (PersonId::new(), PersonId::new());
        let (mac, phone, laptop) = (DeviceId::new(), DeviceId::new(), DeviceId::new());
        let mut changes = windows.changes();
        let mut on_mac = windows.hear(ann, mac);
        let mut on_phone = windows.hear(ann, phone);
        let mut bobs = windows.hear(bob, laptop);
        assert!(changes.has_changed().unwrap());
        let call = |task: &str, chime| Tell {
            task: task.to_owned(),
            chime,
            by: None,
        };
        let said = json!([{ "task": "one", "chime": "asking" }]);
        // As each comes it hears all that calls its Person, news or not,
        // wherever they look: whether to tell of it is the window's.
        let one = || vec![call("one", Chime::Asking)];
        windows.tell(ann, |device| device == mac, one(), one());
        for stream in [&mut on_mac, &mut on_phone] {
            assert_eq!(stream.recv().await, Some(json!({ "calling": said })));
        }
        // From then on what is news, where its device is to tell it.
        windows.tell(ann, |_| true, one(), Vec::new());
        windows.tell(ann, |device| device == mac, one(), one());
        assert_eq!(on_mac.recv().await, Some(json!({ "tell": said })));
        assert!(on_phone.try_recv().is_err(), "it is not to tell");
        assert!(bobs.try_recv().is_err(), "another Person's");

        // Their Tasks are read no more: their windows hear that it ends.
        windows.let_go(ann);
        assert_eq!(on_mac.recv().await, None);
        assert_eq!(on_phone.recv().await, None);
        assert_eq!(windows.persons(), BTreeSet::from([bob]));

        // One that lets go is no more.
        changes.mark_unchanged();
        drop(bobs);
        changes.changed().await.unwrap();
        assert!(windows.persons().is_empty());
    }
}
