//! How a prompt fails for its account, as Claude Code's adapter says it.

use crate::Fake;
use agent_client_protocol::schema::v1::{
    SessionId, SessionUpdate, StopReason, ToolCall, ToolCallStatus, ToolKind, UsageUpdate,
};
use agent_client_protocol::{Client, ConnectionTo, Error};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;

fn refused(kind: &str, says: &str) -> Error {
    Error::new(-32603, format!("Internal error: {says}")).data(json!({ "errorKind": kind }))
}

/// The account itself is stopped, which says no time, if `words` ask it.
pub fn stopped(words: &str) -> Option<Error> {
    if words.contains("on hold") {
        return Some(refused("account_on_hold", "Your account is on hold."));
    }
    let billing = words.contains("billing issue");
    billing.then(|| refused("billing_error", "Your credit balance is too low."))
}

/// The account's limit is spent, or, if `words` ask it, that of the model
/// the session runs alone, which Claude Code does not name.
pub fn over_the_limit(words: &str) -> Error {
    if ["this model's limit", "smart's limit"]
        .iter()
        .any(|one| words.contains(one))
    {
        let limit = json!({ "status": "rejected", "rateLimitType": "seven_day_overage_included" });
        let data = json!({ "errorKind": "rate_limit", "rateLimit": limit });
        return Error::new(-32003, "You've hit this model's limit.").data(data);
    }
    refused("rate_limit", "You've hit your limit.")
}

/// If `words` ask a session that runs `model` for a spent limit: Banda's own
/// word of one asks none, and `smart's limit` is of that model alone.
pub fn asks_a_limit(words: &str, model: &str) -> bool {
    let words = words.replace("A usage limit stopped your", "");
    words.contains("limit") && (!words.contains("smart's limit") || model == "smart")
}

/// Any prompt of a session whose `folder` has the file `over-limit` is over
/// the limit, one Banda opened too, whose words ask nothing. The file's
/// words change that: `no time`, the limit says no reset; `soon`, one in
/// seconds; `at work`, it fails after a call and a piece of its reply; `on
/// cue`, the first alone, once a file `cue` is there; `on word`, as it read
/// a message sent into its turn.
pub async fn by_file(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    steered: &mut mpsc::UnboundedReceiver<String>,
) -> Option<Result<StopReason, Error>> {
    let file = fake.setup(session).folder.join("over-limit");
    let how = std::fs::read_to_string(&file).ok()?;
    if how.contains("on cue") {
        if !fake.failed_once.lock().unwrap().insert(how.clone()) {
            return None;
        }
        if !fake.until_there(session, &file.with_file_name("cue")).await {
            return Some(Ok(StopReason::Cancelled));
        }
    }
    if how.contains("on word") && crate::steered_on(fake, session, steered).await.is_none() {
        return Some(Ok(StopReason::Cancelled));
    }
    Some(over(cx, session, &how))
}

/// Fails a prompt over the limit, as a file `over-limit` says `how`.
fn over(cx: &ConnectionTo<Client>, session: &SessionId, how: &str) -> Result<StopReason, Error> {
    if how.contains("at work") {
        let call = ToolCall::new("over-limit", "pnpm test").kind(ToolKind::Execute);
        let call = call.status(ToolCallStatus::Completed);
        crate::say(cx, session, SessionUpdate::ToolCall(call))?;
        let piece = SessionUpdate::AgentMessageChunk(crate::text("The tests pass."));
        crate::say(cx, session, piece)?;
    }
    if !how.contains("no time") {
        let resets = if how.contains("soon") { 8 } else { HOUR };
        resets_in(cx, session, resets)?;
    }
    Err(over_the_limit(how))
}

/// Says the account reached its limit, which resets in an hour.
pub fn limit_reached(cx: &ConnectionTo<Client>, session: &SessionId) -> Result<(), Error> {
    resets_in(cx, session, HOUR)
}

/// An hour, in seconds.
const HOUR: u64 = 3600;

/// Says the account reached its limit, which resets in so many `seconds`.
fn resets_in(cx: &ConnectionTo<Client>, session: &SessionId, seconds: u64) -> Result<(), Error> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let limit = json!({ "status": "rejected", "resetsAt": now.as_secs() + seconds });
    let meta = json!({ "_claude/rateLimit": limit });
    let usage = UsageUpdate::new(1000, 200_000).meta(meta.as_object().cloned());
    crate::say(cx, session, SessionUpdate::UsageUpdate(usage))
}
