//! How a prompt fails for its account, as Claude Code's adapter says it.

use agent_client_protocol::schema::v1::{SessionId, SessionUpdate, UsageUpdate};
use agent_client_protocol::{Client, ConnectionTo, Error};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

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
    if words.contains("this model's limit") {
        let limit = json!({ "status": "rejected", "rateLimitType": "seven_day_overage_included" });
        let data = json!({ "errorKind": "rate_limit", "rateLimit": limit });
        return Error::new(-32003, "You've hit this model's limit.").data(data);
    }
    refused("rate_limit", "You've hit your limit.")
}

/// Says the account reached its limit, which resets in an hour.
pub fn limit_reached(cx: &ConnectionTo<Client>, session: &SessionId) -> Result<(), Error> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let limit = json!({ "status": "rejected", "resetsAt": now.as_secs() + 3600 });
    let meta = json!({ "_claude/rateLimit": limit });
    let usage = UsageUpdate::new(1000, 200_000).meta(meta.as_object().cloned());
    crate::say(cx, session, SessionUpdate::UsageUpdate(usage))
}
