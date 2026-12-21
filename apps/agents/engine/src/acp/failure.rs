//! How a turn ended, and a failure's class: from ACP's stop reasons and
//! error codes, and the data the adapters attach to an error (`errorKind`
//! from Claude Code's, `codexErrorInfo` from Codex's); a usage limit's
//! reset from Claude Code's rate limit updates.

use super::*;

/// When a rejected account may be used again, from Claude Code's rate
/// limit update: `{status, resetsAt}` in seconds.
pub(super) fn resets(meta: Option<&acp::Meta>) -> Option<i64> {
    let limit = meta?.get("_claude/rateLimit")?;
    let rejected = limit.get("status")?.as_str()? == "rejected";
    let at = limit.get("resetsAt")?.as_i64()?;
    rejected.then_some(at.saturating_mul(1000))
}

/// Whether the request failed because the Harness's process went away.
pub(super) fn gone(error: &acp::Error) -> bool {
    agent_client_protocol::is_connection_terminated(error)
        || agent_client_protocol::is_incoming_transport_closed(error)
}

/// How a turn ends on an error from its Harness: the class from ACP's code
/// and the data the adapter attached, in the Harness's own words when it
/// gave some. A message that `clears` the conversation, refused as invalid, is a refusal in Banda's words, its Harness's going to the log:
/// it would start one the Task's turns before it are not in (#4733). Any
/// other refused so may only have come at a bad time, as Claude Code's
/// `/plugin` while it works, so it keeps those words and may go again.
pub(super) fn failed(name: &str, error: &acp::Error, clears: bool) -> Ending {
    if clears && error.code == acp::ErrorCode::InvalidRequest {
        tracing::info!(%error, "the Harness refused to clear its conversation");
        let reason = format!(
            "{name} cannot clear its conversation inside a Task. Start a new Task for a clean \
             start."
        );
        return Ending::failed(reason, Some(Failure::REFUSED));
    }
    let data = error.data.as_ref();
    let said = |key: &str| data.and_then(|d| d.get(key)).and_then(|v| v.as_str());
    let failure = if error.code == acp::ErrorCode::AuthRequired {
        Failure::SignIn
    } else {
        match said("errorKind").or_else(|| said("codexErrorInfo")) {
            Some("authentication_failed" | "oauth_org_not_allowed" | "unauthorized") => {
                Failure::SignIn
            }
            Some(
                "rate_limit" | "billing_error" | "account_on_hold" | "usageLimitExceeded"
                | "rateLimitExceeded",
            ) => Failure::UsageLimit { until: None },
            _ => Failure::PROVIDER,
        }
    };
    let words = said("message").map(str::to_owned).or_else(|| {
        let message = error.message.trim();
        let title = error.code.to_string();
        let message = message.strip_prefix(&title).unwrap_or(message);
        let message = message.trim_start_matches(':').trim();
        (!message.is_empty()).then(|| message.to_owned())
    });
    let reason = match (failure, words) {
        (Failure::SignIn, _) => format!("{name} needs you to sign in."),
        (_, Some(words)) => words,
        (Failure::UsageLimit { .. }, None) => format!("{name} has reached its usage limit."),
        (_, None) => format!("{name} reported an error."),
    };
    Ending::failed(reason, Some(failure))
}

/// How a turn ends when its Harness could not open a session while the
/// Person's CLI is older than `minimum`: in Banda's words, the Harness's
/// going to the log.
pub(super) fn too_old(name: &str, minimum: &str, error: &acp::Error) -> Ending {
    tracing::info!(%error, minimum, "the Harness could not open a session on an old CLI");
    Ending::failed(
        format!(
            "{name} on this machine is older than {minimum} and cannot start. Update {name}, \
             then try again."
        ),
        Some(Failure::HarnessStopped),
    )
}

pub(super) fn ending(reason: &acp::StopReason) -> Ending {
    let (state, reason) = match reason {
        acp::StopReason::EndTurn => (TurnState::Done, None),
        acp::StopReason::Cancelled => (TurnState::Stopped, None),
        acp::StopReason::MaxTokens => (
            TurnState::Done,
            Some("The Agent reached the most it may write in one turn."),
        ),
        acp::StopReason::MaxTurnRequests => (
            TurnState::Done,
            Some("The Agent reached the most steps it may take in one turn."),
        ),
        acp::StopReason::Refusal => (TurnState::Done, Some("The Agent declined to go on.")),
        _ => (TurnState::Done, None),
    };
    Ending::new(state, reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invalid(message: &str) -> acp::Error {
        acp::Error::new(-32600, message)
    }

    #[test]
    fn a_command_that_would_clear_is_a_refusal_in_bandas_words() {
        let words = "/clear would start a new conversation that this session can't follow.";
        let ended = failed("Claude Code", &invalid(words), true);
        assert_eq!(ended.failure, Some(Failure::REFUSED));
        assert_eq!(
            ended.reason.as_deref(),
            Some(
                "Claude Code cannot clear its conversation inside a Task. Start a new Task for \
                 a clean start."
            ),
        );
    }

    #[test]
    fn another_command_refused_as_invalid_keeps_its_harness_s_words_and_may_go_again() {
        let busy = "/plugin can't run while Claude is working. Try again when the turn ends.";
        let error = invalid(&format!("Invalid request: {busy}"));
        let ended = failed("Claude Code", &error, false);
        assert_eq!(ended.failure, Some(Failure::PROVIDER));
        assert_eq!(ended.reason.as_deref(), Some(busy));
    }

    /// An older Banda reads a refusal as the failure it knows (ADR 0183,
    /// decision 7).
    #[test]
    fn a_refusal_is_a_provider_s_failure_on_the_wire() {
        let said = |failure| serde_json::to_value(failure).unwrap();
        let provider = serde_json::json!({ "class": "provider" });
        assert_eq!(said(Failure::PROVIDER), provider);
        let refused = serde_json::json!({ "class": "provider", "refused": true });
        assert_eq!(said(Failure::REFUSED), refused);
        let read = serde_json::from_value::<Failure>(provider).unwrap();
        assert_eq!(read, Failure::PROVIDER);
    }

    #[test]
    fn a_cli_too_old_to_start_says_so_in_bandas_words() {
        let said = "The Claude Code that CLAUDE_CODE_EXECUTABLE names (/tmp/c) is too old.";
        let ended = too_old(
            "Claude Code",
            "2.1.327",
            &acp::Error::internal_error().data(said),
        );
        assert_eq!(ended.failure, Some(Failure::HarnessStopped));
        assert_eq!(
            ended.reason.as_deref(),
            Some(
                "Claude Code on this machine is older than 2.1.327 and cannot start. Update \
                 Claude Code, then try again."
            )
        );
    }
}
