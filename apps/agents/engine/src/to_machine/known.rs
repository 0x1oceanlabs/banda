//! What this engine knows by itself of the moves packed here, and not from the
//! bytes that come: whoever brings those may have written them.

use super::protocol::no_move;
use crate::model::ThreadId;
use crate::starters::wrote::Wrote;
use banda_kernel::Refusal;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

/// Who wrote in each Task of a move.
type Writers = Vec<(ThreadId, Wrote)>;

#[derive(Default)]
pub struct Moves {
    /// The hash of each move packed here, and who had written in it, until its
    /// Task left, or the engine ends. A file beside the artefact would not do:
    /// a Project's file that is restored brings such along.
    packed: Mutex<HashMap<Uuid, (String, Writers)>>,
}

impl Moves {
    pub(super) fn packed(&self, id: Uuid, sha: &str, wrote: Writers) {
        let packed = (sha.to_owned(), wrote);
        self.packed.lock().unwrap().insert(id, packed);
    }

    pub(super) fn left(&self, id: Uuid) {
        self.packed.lock().unwrap().remove(&id);
    }

    /// Who wrote in move `id`, whose bytes are of `sha`, where a Project of
    /// this machine packed those very bytes, whoever carries them. Any other
    /// has none where it is said to come `across`, from another machine,
    /// whatever its bytes say, and is refused where it is not, to be packed
    /// again: this engine started since.
    pub(super) fn wrote(
        &self,
        (id, sha): (Uuid, &str),
        across: bool,
    ) -> Result<Option<Writers>, Refusal> {
        match self.packed.lock().unwrap().get(&id) {
            Some((known, wrote)) if known.eq_ignore_ascii_case(sha) => Ok(Some(wrote.clone())),
            _ if across => Ok(None),
            _ => Err(no_move()),
        }
    }
}
