//! An issue the Person sent with no GitHub to file it, as the one event it
//! goes as, `issue` (ADR 0172): its title and its body as the Person sent
//! them, the Problem's fingerprint, and the issue it comments on, with
//! Banda's version, channel and system. It goes because the Person pressed
//! Send, whatever sharing has on, with a random ID of its own, never the
//! one sharing keeps (decision 2).

use crate::exception::Banda;
use banda_problems::Issue;
use serde_json::{Value, json};

/// `issue` as the event `issue`, sent with the random `id`.
pub fn issue(issue: &Issue, id: &str, banda: &Banda) -> Value {
    let own = json!({
        "title": issue.title,
        "body": issue.body,
        "fingerprint": issue.fingerprint,
        "comment_on": issue.comment_on,
    });
    banda.event("issue", id, own)
}

/// What "Sent by Banda" says of it, in one line: its title, or the issue
/// it adds to.
pub fn about(issue: &Issue) -> String {
    match issue.comment_on {
        Some(number) => format!("Added to #{number} · {}", issue.title),
        None => issue.title.clone(),
    }
}
