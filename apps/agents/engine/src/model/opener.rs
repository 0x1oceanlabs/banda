//! The model's word for who opened a turn. Kept apart from `model.rs`
//! for its size; the model's, as the rest.

use serde::{Deserialize, Serialize};

/// Who opened a turn, and how (ADR 0018, decision 2). The turn keeps it,
/// so "by itself" is read from it, not from the turn's message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opener {
    /// A Person's message.
    Person,
    /// A Person tried a turn's message again.
    Retry,
    /// A message its turn could not take waits for a turn of its own.
    Requeue,
    /// The Agent went on by itself between turns.
    ByItself,
    /// Another Thread's Agent wrote to this one; when the turn ends, its
    /// last reply goes back there (ADR 0019, decision 4).
    Asked,
    /// Another Thread's Agent answers what this Thread's Agent asked.
    Answered,
    /// Another Task's Agent tells this one something, and waits for no
    /// reply (ADR 0166, decision 5).
    Tell,
    /// Banda told the Agent of a fact its Task waits on (ADR 0159): the
    /// turn's message is Banda's notice.
    Told,
}

impl Opener {
    /// The openers of a message another Task's Agent wrote that asks for
    /// no reply: no Task waits for the end of such a turn.
    pub const NO_REPLY: [Opener; 2] = [Opener::Answered, Opener::Tell];

    /// The openers whose message is a notice of Banda's ([`Self::by_notice`]).
    pub const BY_NOTICE: [Opener; 2] = [Opener::ByItself, Opener::Told];

    /// The Agent went on by itself between turns.
    pub fn by_itself(self) -> bool {
        self == Opener::ByItself
    }

    /// Its message is a notice of Banda's, not what anyone wrote to the
    /// Agent: the Agent's own turn, or one Banda opened by telling it. It
    /// is not tried again, as the window works out from the notice.
    pub fn by_notice(self) -> bool {
        Self::BY_NOTICE.contains(&self)
    }

    /// It is a Person's word: it may join the turn that runs and let a
    /// held queue go on. Another Thread's Agent's message only waits.
    /// ADR 0018's writer (step 3) gives it to `rules::next` as a fact.
    pub fn by_person(self) -> bool {
        !matches!(
            self,
            Opener::ByItself | Opener::Asked | Opener::Answered | Opener::Tell | Opener::Told
        )
    }
}
