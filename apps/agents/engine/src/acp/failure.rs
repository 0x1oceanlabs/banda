//! How a turn ended, and a failure's class: from ACP's stop reasons and
//! error codes, and the data the adapters attach to an error (`errorKind`
//! from Claude Code's, `codexErrorInfo` from Codex's); a usage limit's
//! reset from Claude Code's error or its rate limit updates.

use super::*;
use banda_harnesses::model::AccountStop;

/// When a rejected account may be used again, from Claude Code's rate
/// limit update: `{status, resetsAt}` in seconds.
pub(super) fn resets(meta: Option<&acp::Meta>) -> Option<i64> {
    let limit = meta?.get("_claude/rateLimit")?;
    let rejected = limit.get("status")?.as_str()? == "rejected";
    let at = limit.get("resetsAt")?.as_i64()?;
    rejected.then_some(at.saturating_mul(1000))
}

/// A time as Claude Code's adapter says it in an error's data, when every
/// limit in its way has reset, in milliseconds since the epoch.
fn instant(said: &str) -> Option<i64> {
    let at = chrono::DateTime::parse_from_rfc3339(said).ok()?;
    Some(at.timestamp_millis())
}

/// Whether the request failed because the Harness's process went away.
pub(super) fn gone(error: &acp::Error) -> bool {
    agent_client_protocol::is_connection_terminated(error)
        || agent_client_protocol::is_incoming_transport_closed(error)
}

/// How a turn ends on an error from its Harness: the class from ACP's code
/// and the data the adapter attached, in the Harness's own words when it
/// gave some. A message that `clears` the conversation, refused as invalid,
/// is a refusal in Banda's words, its Harness's going to the log: the
/// command alone Banda runs itself, and this had more after it (#4733). Any
/// other refused so may only have come at a bad time, as Claude Code's
/// `/plugin` while it works, so it keeps those words and may go again.
pub(super) fn failed(name: &str, error: &acp::Error, clears: bool) -> Ending {
    if clears && error.code == acp::ErrorCode::InvalidRequest {
        tracing::info!(%error, "the Harness refused to clear its conversation");
        let reason = "Nothing was cleared: only /clear on its own, sent by you, does that.";
        return Ending::failed(reason, Some(Failure::REFUSED));
    }
    let data = error.data.as_ref();
    let said = |key: &str| data.and_then(|d| d.get(key)).and_then(|v| v.as_str());
    // Claude Code's says of the window beside it which it is, and whether
    // that rejected it.
    let window = |key: &str| data?.get("rateLimit")?.get(key)?.as_str();
    let kind = said("errorKind").or_else(|| said("codexErrorInfo"));
    let limit = match kind {
        Some("account_on_hold") => Limit::Account(AccountStop::OnHold),
        Some("billing_error") => Limit::Account(AccountStop::Billing),
        Some("rateLimitExceeded") => Limit::Brief,
        Some("rate_limit") if window("errorCode") == Some("credits_required") => {
            let all = matches!(window("rateLimitType"), Some("five_hour" | "seven_day"));
            // Told with a spent window of all models, that one is the limit.
            match all && window("status") == Some("rejected") {
                true => Limit::Window,
                false => Limit::Credits(None),
            }
        }
        Some("rate_limit") if window("status").is_some_and(|is| is != "rejected") => Limit::Brief,
        Some("rate_limit") => match window("rateLimitType") {
            Some("seven_day_opus") => Limit::Models(Some("Opus".to_owned())),
            // Of the models whose use beyond the plan is paid apart, as
            // Fable: it does not say which.
            Some("seven_day_overage_included") => Limit::Models(None),
            // `seven_day_sonnet` too: on some plans it is the whole week.
            _ => Limit::Window,
        },
        _ => Limit::Window,
    };
    let failure = if error.code == acp::ErrorCode::AuthRequired {
        Failure::SignIn
    } else {
        match kind {
            Some("authentication_failed" | "oauth_org_not_allowed" | "unauthorized") => {
                Failure::SignIn
            }
            Some(
                "rate_limit" | "billing_error" | "account_on_hold" | "usageLimitExceeded"
                | "rateLimitExceeded",
            ) => Failure::UsageLimit {
                until: said("resetsAt").and_then(instant),
                account: limit.account(),
            },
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
        // The card's own title for it, which quotes any other words.
        (Failure::UsageLimit { account, .. }, None) => match account {
            Some(AccountStop::OnHold) => format!("{name}'s account is on hold."),
            Some(AccountStop::Billing) => format!("{name}'s account has a billing issue."),
            None => format!("{name} has reached its usage limit."),
        },
        (_, None) => format!("{name} reported an error."),
    };
    Ending {
        limit,
        ..Ending::failed(reason, Some(failure))
    }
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
            Some("Nothing was cleared: only /clear on its own, sent by you, does that."),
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

    /// As claude-agent-acp 0.118.1 says it: a turn refused before its first
    /// usage has the time in its error alone, and where two limits are
    /// passed, that of the later.
    #[test]
    fn a_limit_ends_when_claude_codes_error_says() {
        let error = |data| acp::Error::new(-32003, "You've hit your limit.").data(data);
        let mut data = serde_json::json!({ "errorKind": "rate_limit",
            "resetsAt": "2026-12-31T09:00:00.000Z",
            "rateLimit": { "status": "rejected", "resetsAt": 1_798_600_000 } });
        let until = |data: &serde_json::Value| {
            let ended = failed("Claude Code", &error(data.clone()), false);
            match ended.resets(Some(5)).failure {
                Some(Failure::UsageLimit { until, .. }) => until,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(until(&data), Some(1_798_707_600_000));
        data["resetsAt"] = "soon".into();
        assert_eq!(until(&data), Some(5));
    }

    #[test]
    fn a_limit_is_of_many_requests_at_once_a_window_or_the_account() {
        let limit = |data| failed("Fake", &acp::Error::internal_error().data(data), false).limit;
        let window = |is: &str| serde_json::json!({ "errorKind": "rate_limit", "rateLimit": { "status": is } });
        assert_eq!(limit(window("allowed_warning")), Limit::Brief);
        assert_eq!(limit(window("rejected")), Limit::Window);
        for (key, kind, is) in [
            ("codexErrorInfo", "rateLimitExceeded", Limit::Brief),
            ("codexErrorInfo", "usageLimitExceeded", Limit::Window),
            (
                "errorKind",
                "billing_error",
                Limit::Account(AccountStop::Billing),
            ),
            (
                "errorKind",
                "account_on_hold",
                Limit::Account(AccountStop::OnHold),
            ),
            // It names no window, as where Claude Code said that before.
            ("errorKind", "rate_limit", Limit::Window),
        ] {
            assert_eq!(limit(serde_json::json!({ key: kind })), is, "{kind}");
        }

        // Which window it was, where Claude Code says it (#5570).
        for (window, is) in [
            ("five_hour", Limit::Window),
            ("seven_day", Limit::Window),
            ("overage", Limit::Window),
            ("seven_day_opus", Limit::Models(Some("Opus".to_owned()))),
            ("seven_day_sonnet", Limit::Window),
            ("seven_day_overage_included", Limit::Models(None)),
        ] {
            let rate = serde_json::json!({ "status": "rejected", "rateLimitType": window });
            let data = serde_json::json!({ "errorKind": "rate_limit", "rateLimit": rate });
            assert_eq!(limit(data), is, "{window}");
        }
        for (status, window, is) in [
            ("rejected", None, Limit::Credits(None)),
            ("allowed_warning", Some("seven_day"), Limit::Credits(None)),
            ("rejected", Some("seven_day"), Limit::Window),
        ] {
            let rate = serde_json::json!({ "status": status, "errorCode": "credits_required",
                "rateLimitType": window });
            let data = serde_json::json!({ "errorKind": "rate_limit", "rateLimit": rate });
            assert_eq!(limit(data), is, "{status} {window:?}");
        }
    }

    /// An older Banda reads the limit it knows, and what it wrote reads as
    /// one that names no stop.
    #[test]
    fn a_stopped_account_is_a_usage_limit_on_the_wire() {
        for (kind, account, reason) in [
            ("account_on_hold", "on_hold", "Fake's account is on hold."),
            (
                "billing_error",
                "billing",
                "Fake's account has a billing issue.",
            ),
        ] {
            let data = serde_json::json!({ "errorKind": kind });
            let ended = failed("Fake", &acp::Error::internal_error().data(data), false);
            let said = serde_json::to_value(ended.failure).unwrap();
            let is = serde_json::json!({ "class": "usage_limit", "account": account });
            assert_eq!(said, is);
            assert_eq!(ended.reason.as_deref(), Some(reason));
        }
        let before = serde_json::json!({ "class": "usage_limit", "until": 5 });
        let read = serde_json::from_value::<Failure>(before.clone()).unwrap();
        let (until, account) = (Some(5), None);
        assert_eq!(read, Failure::UsageLimit { until, account });
        assert_eq!(serde_json::to_value(read).unwrap(), before);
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
