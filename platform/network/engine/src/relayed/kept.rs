//! The one connection this machine keeps to each other machine of its
//! network, by its host key, and the dial that makes it (#5607).

use super::{Connection, GONE, PublicKey};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures::FutureExt;
use futures::future::{BoxFuture, Shared};
use std::collections::HashMap;
use std::sync::Mutex;
use tokio::task::AbortHandle;

/// The connections kept to the network's other machines, by their keys, one
/// for each: a meeting and the calls of Tasks beside it hold one connection
/// of a door's pool, not one each. One is held while its machine is of the
/// network, and no longer ([`KeptDials::keep_only`]).
#[derive(Default)]
pub(crate) struct KeptDials(pub(super) Mutex<HashMap<PublicKey, KeptDial>>);

/// A dial, and then the connection it made: who comes while it goes on waits
/// for that one (#5607).
type Dial = Shared<BoxFuture<'static, Option<Connection>>>;

/// A dial kept, for as long as this is: as it drops, the dial makes no
/// connection, and the one it made closes with the streams on it.
pub(super) struct KeptDial {
    pub(super) dial: Dial,
    task: AbortHandle,
}

impl Drop for KeptDial {
    fn drop(&mut self) {
        self.task.abort();
        if let Some(Some(made)) = self.dial.clone().now_or_never() {
            made.close(GONE, b"it is dialled no more");
        }
    }
}

impl KeptDials {
    /// The connection to the machine of `key`: the one kept, or, where it
    /// ended or made none, one that `dials` anew. One that joined another's
    /// dial, which may have been near its end, dials once more where that
    /// made none, or one that ended at once.
    pub(super) async fn to<D>(&self, key: PublicKey, dials: impl Fn() -> D) -> Option<Connection>
    where
        D: Future<Output = Option<Connection>> + Send + 'static,
    {
        let (dial, joined) = self.dial(key, &dials);
        let made = dial.await;
        if !joined || live(&made) {
            return made;
        }
        self.dial(key, &dials).0.await
    }

    /// Lets go of every dial and connection but those to a machine `stays`
    /// says is of the network.
    pub(crate) fn keep_only(&self, stays: impl Fn(&str) -> bool) {
        let mut kept = self.0.lock().unwrap();
        kept.retain(|key, _| stays(&URL_SAFE_NO_PAD.encode(key.as_bytes())));
    }

    /// The dial to the machine of `key`, and whether it was there.
    fn dial<D>(&self, key: PublicKey, dials: impl Fn() -> D) -> (Dial, bool)
    where
        D: Future<Output = Option<Connection>> + Send + 'static,
    {
        let mut kept = self.0.lock().unwrap();
        if let Some(KeptDial { dial, .. }) = kept.get(&key)
            && dial.peek().is_none_or(live)
        {
            return (dial.clone(), true);
        }
        // A task of its own: it goes on, whoever that waits is let go of, and
        // one that panics made none.
        let made = tokio::spawn(dials());
        let task = made.abort_handle();
        let dial = made.map(|made| made.ok().flatten()).boxed().shared();
        let begun = dial.clone();
        kept.insert(key, KeptDial { dial: begun, task });
        (dial, false)
    }
}

/// Whether a dial made a connection, and it stands.
pub(super) fn live(made: &Option<Connection>) -> bool {
    (made.as_ref()).is_some_and(|one| one.close_reason().is_none())
}
