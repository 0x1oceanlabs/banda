//! How an Agent told news leaves its Person no word, by the one word the
//! agents engine offers it (`rules::message::silence`).

use crate::{Fake, say, text};
use agent_client_protocol::schema::v1::{MessageId, SessionId, SessionUpdate, StopReason};
use agent_client_protocol::{Client, ConnectionTo, Error};

/// The turn that says it, in two pieces, as `words` ask: `on cue`, `look
/// first`, `show a picture`; `and work on`, it goes on after, until it is stopped.
pub async fn keep(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    words: &str,
) -> Result<StopReason, Error> {
    if words.contains("on cue") {
        let cue = fake.setup(session).folder.join("cue");
        if !fake.until_there(session, &cue).await {
            return Ok(StopReason::Cancelled);
        }
    }
    if words.contains("look first") {
        let looks = SessionUpdate::AgentMessageChunk(text("I look."));
        say(cx, session, looks)?;
        let thinks = SessionUpdate::AgentThoughtChunk(text("Nothing."));
        say(cx, session, thinks)?;
    }
    if words.contains("show a picture") {
        let shows = SessionUpdate::AgentMessageChunk(text("The bar: ![bar](bar.png)"));
        say(cx, session, shows)?;
        let thinks = SessionUpdate::AgentThoughtChunk(text("Nothing."));
        say(cx, session, thinks)?;
    }
    for piece in ["SIL", "ENT"] {
        let chunk = text(piece).message_id(MessageId::new("silence"));
        say(cx, session, SessionUpdate::AgentMessageChunk(chunk))?;
    }
    if words.contains("and work on") {
        let never = fake.setup(session).folder.join("never");
        fake.until_there(session, &never).await;
        return Ok(StopReason::Cancelled);
    }
    Ok(StopReason::EndTurn)
}
