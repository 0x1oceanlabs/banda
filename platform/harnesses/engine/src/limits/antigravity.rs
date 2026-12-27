//! Antigravity's limits (ADR 0043): `agy usage --json` and `agy login --status`,
//! run in the machine's environment through [`crate::cli::probe`]. Antigravity
//! reads its own sign-in; Banda reads none of its credential files.

use super::{Failure, Found, instant, window};
use crate::accounts::answered::Answered;
use crate::model::{LimitWindow, SignedInAs, WindowKind};
use crate::{Harness, cli};
use banda_kernel::Environment;
use serde_json::Value;
use std::time::Duration;

/// How long `agy usage --json` or `agy login --status` may take.
const ASKING: Duration = Duration::from_secs(10);

const HOUR: i64 = 60 * 60 * 1000;

/// Checks who is signed in to Antigravity via `agy login --status`.
pub(crate) async fn login_status(
    environment: &dyn Environment,
    path: &str,
    harness: &Harness,
) -> Option<SignedInAs> {
    let output = cli::probe(
        environment,
        path,
        vec!["login".to_owned(), "--status".to_owned()],
        harness,
        ASKING,
    )
    .await?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_login_status(&stdout, &stderr, output.status.success())
}

/// Parses `agy login --status` output into [`SignedInAs`].
///
/// Expected stdout when signed in: `"Signed in as user@example.com (Google OAuth)."`
pub(crate) fn parse_login_status(stdout: &str, stderr: &str, ok: bool) -> Option<SignedInAs> {
    let combined = format!("{stdout} {stderr}").to_ascii_lowercase();
    if combined.contains("not signed in") {
        return Some(SignedInAs {
            signed_in: false,
            label: "Not signed in".to_owned(),
            detail: None,
            email: None,
            organization: None,
            email_of_another: false,
        });
    }
    if !ok {
        return None;
    }
    let rest = stdout
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("Signed in as "))?
        .trim_end_matches('.')
        .trim();
    if rest.is_empty() {
        return None;
    }
    let (who, detail) = match rest.rsplit_once(" (") {
        Some((who, tail)) if tail.ends_with(')') => (
            who.trim(),
            Some(tail.trim_end_matches(')').trim().to_owned()),
        ),
        _ => (rest, None),
    };
    let email = who.contains('@').then(|| who.to_owned());
    let label = match detail.as_deref() {
        Some(d) if d.contains("Google") => "Google",
        Some(d) if !d.is_empty() => d,
        _ => "Antigravity",
    };
    Some(SignedInAs {
        signed_in: true,
        label: label.to_owned(),
        detail,
        email,
        organization: None,
        email_of_another: false,
    })
}

pub(super) async fn read(
    environment: &dyn Environment,
    harness: &Harness,
    answered: &Answered,
) -> Result<Found, Failure> {
    let program = harness
        .cli
        .as_ref()
        .map(|cli| cli.program.as_str())
        .or_else(|| (!harness.command.is_empty()).then_some(harness.command.as_str()))
        .unwrap_or("agy");
    let path = cli::located(program)
        .or_else(|| {
            let p = std::path::PathBuf::from(program);
            p.is_file().then_some(p)
        })
        .ok_or_else(|| Failure::new(format!("`{program}` is not installed on this computer.")))?;
    let path = path.display().to_string();
    let asked = answered.asking();
    let status = login_status(environment, &path, harness).await;
    let signed_in = status.as_ref().map(|who| who.signed_in);
    if signed_in == Some(false) {
        answered.keep(asked, harness, signed_in);
        return Ok(Found::none("No one is signed in to Antigravity."));
    }
    let email = status.as_ref().and_then(|who| who.email.clone());
    let output = cli::probe(
        environment,
        &path,
        vec!["usage".to_owned(), "--json".to_owned()],
        harness,
        ASKING,
    )
    .await;
    let read = match &output {
        Some(output) => usage(output, email),
        None => Err(Failure {
            email,
            ..Failure::new("Antigravity's `agy usage --json` did not answer in time.")
        }),
    };
    match &read {
        Ok(_) => answered.used(asked, harness, false),
        Err(_) if output.as_ref().is_some_and(refused) => {
            answered.used(asked, harness, true);
            return Ok(Found::none("No one is signed in to Antigravity."));
        }
        Err(_) => _ = answered.keep(asked, harness, signed_in),
    }
    read
}

/// Whether `agy usage --json` failed for want of a sign-in.
fn refused(output: &std::process::Output) -> bool {
    let said = [&output.stdout, &output.stderr]
        .map(|said| String::from_utf8_lossy(said).to_ascii_lowercase());
    !output.status.success()
        && (said.iter()).any(|said| said.contains("not signed in") || said.contains("agy login"))
}

/// The limits `agy usage --json` answered.
fn usage(output: &std::process::Output, email: Option<String>) -> Result<Found, Failure> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let why = stderr
            .lines()
            .chain(stdout.lines())
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("Antigravity's `agy usage --json` failed.");
        return Err(Failure {
            email,
            ..Failure::new(why)
        });
    }
    let body: Value = serde_json::from_str(&stdout).map_err(|e| Failure {
        email: email.clone(),
        ..Failure::new(format!("Antigravity's usage output did not read: {e}."))
    })?;
    found(&body, email)
}

fn found(body: &Value, email: Option<String>) -> Result<Found, Failure> {
    let windows = windows(body);
    if windows.is_empty() {
        return Err(Failure {
            email,
            ..Failure::new("Antigravity answered no limits.")
        });
    }
    Ok(Found {
        plan: None,
        email,
        // Its CLI says an address alone, which names no subscription (ADR
        // 0221, decision 1).
        subscription: None,
        windows,
        note: None,
        unlimited: false,
        shut: false,
    })
}

/// Parses `command.data.groups` from `agy usage --json`.
///
/// The Gemini group comes first with plain labels (`Session`, `Weekly`);
/// additional groups (such as third-party models) follow with their group
/// name attached. Within each group, `5h` (Session) precedes `weekly`.
fn windows(body: &Value) -> Vec<LimitWindow> {
    let Some(groups) = body
        .pointer("/command/data/groups")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut ordered: Vec<&Value> = groups.iter().collect();
    ordered.sort_by_key(|group| {
        let name = group.get("name").and_then(Value::as_str).unwrap_or("");
        !name.to_ascii_lowercase().contains("gemini")
    });
    let only = ordered.len() == 1;
    let mut result = Vec::new();
    for (idx, group) in ordered.into_iter().enumerate() {
        let group_name = group.get("name").and_then(Value::as_str).unwrap_or("");
        let primary = idx == 0 && (only || group_name.to_ascii_lowercase().contains("gemini"));
        let Some(buckets) = group.get("buckets").and_then(Value::as_array) else {
            continue;
        };
        let mut group_windows: Vec<(u8, LimitWindow)> = Vec::new();
        for bucket in buckets {
            let Some(remaining) = bucket.get("remaining_fraction").and_then(Value::as_f64) else {
                continue;
            };
            let span = bucket.get("window").and_then(Value::as_str).unwrap_or("");
            let id = bucket
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{group_name}:{span}"));
            let (order, kind, base_label, lasts) = match span {
                "5h" => (0, WindowKind::Session, "Session", Some(5 * HOUR)),
                "weekly" => (1, WindowKind::Weekly, "Weekly", Some(7 * 24 * HOUR)),
                "monthly" => (2, WindowKind::Monthly, "Monthly", None),
                _ => {
                    let name = bucket
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Limit");
                    (3, WindowKind::Other, name, None)
                }
            };
            let label = if primary || group_name.is_empty() {
                base_label.to_owned()
            } else {
                format!("{base_label} · {group_name}")
            };
            let used = ((1.0 - remaining) * 100.0).clamp(0.0, 100.0);
            let resets_at = bucket
                .get("reset_time")
                .and_then(Value::as_str)
                .and_then(instant);
            group_windows.push((order, window(id, (kind, label), used, resets_at, lasts)));
        }
        group_windows.sort_by_key(|(order, _)| *order);
        result.extend(group_windows.into_iter().map(|(_, w)| w));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn only_a_failure_for_want_of_a_sign_in_is_a_refusal() {
        use std::os::unix::process::ExitStatusExt;
        let refused = |code: i32, stderr: &str| {
            refused(&std::process::Output {
                status: std::process::ExitStatus::from_raw(code << 8),
                stdout: Vec::new(),
                stderr: stderr.into(),
            })
        };
        assert!(refused(1, "Run `agy login` first.") && refused(1, "Not signed in."));
        assert!(!refused(1, "No network."));
        assert!(!refused(0, "An MCP server is not signed in."));
    }

    #[test]
    fn parses_agy_login_status() {
        let signed =
            parse_login_status("Signed in as alice@example.com (Google OAuth).\n", "", true)
                .unwrap();
        assert!(signed.signed_in);
        assert_eq!(signed.label, "Google");
        assert_eq!(signed.email.as_deref(), Some("alice@example.com"));
        assert_eq!(signed.detail.as_deref(), Some("Google OAuth"));

        let out = parse_login_status(
            "",
            "Error: not signed in; run 'agy login' to sign in\n",
            false,
        )
        .unwrap();
        assert!(!out.signed_in);
        assert_eq!(out.email, None);

        // Exit 0 with "Not signed in." must still report signed_in = false.
        let out_zero = parse_login_status("Not signed in.\n", "", true).unwrap();
        assert!(!out_zero.signed_in);

        // Leading update banner before the status line is skipped.
        let banner = parse_login_status(
            "Update available: 1.6.0\nSigned in as bob@example.com (Google OAuth).\n",
            "",
            true,
        )
        .unwrap();
        assert!(banner.signed_in);
        assert_eq!(banner.email.as_deref(), Some("bob@example.com"));

        // Unrecognized stdout with exit 0 returns None, not a false positive.
        assert_eq!(parse_login_status("Something unexpected\n", "", true), None);
    }

    #[test]
    fn parses_agy_usage_json_with_session_before_weekly() {
        let sample = serde_json::json!({
            "status": "SUCCESS",
            "command": {
                "name": "usage",
                "data": {
                    "groups": [
                        {
                            "name": "Gemini Models",
                            "buckets": [
                                {
                                    "id": "gemini-weekly",
                                    "name": "Weekly Limit Remaining",
                                    "window": "weekly",
                                    "remaining_fraction": 0.97,
                                    "reset_time": "2026-12-14T18:17:38Z"
                                },
                                {
                                    "id": "gemini-5h",
                                    "name": "Five Hour Limit Remaining",
                                    "window": "5h",
                                    "remaining_fraction": 0.90,
                                    "reset_time": "2026-12-11T01:14:48Z"
                                }
                            ]
                        },
                        {
                            "name": "Claude and GPT models",
                            "buckets": [
                                {
                                    "id": "3p-weekly",
                                    "name": "Weekly Limit Remaining",
                                    "window": "weekly",
                                    "remaining_fraction": 1.0
                                },
                                {
                                    "id": "3p-5h",
                                    "name": "Five Hour Limit Remaining",
                                    "window": "5h",
                                    "remaining_fraction": 0.75
                                }
                            ]
                        }
                    ]
                }
            }
        });
        let parsed = found(&sample, Some("alice@example.com".into())).unwrap();
        assert_eq!(parsed.email.as_deref(), Some("alice@example.com"));
        assert_eq!(parsed.windows.len(), 4);
        assert_eq!(parsed.windows[0].id, "gemini-5h");
        assert_eq!(parsed.windows[0].kind, WindowKind::Session);
        assert_eq!(parsed.windows[0].label, "Session");
        assert!((parsed.windows[0].used - 10.0).abs() < 0.01);
        assert!(parsed.windows[0].resets_at.is_some());
        assert_eq!(parsed.windows[1].id, "gemini-weekly");
        assert_eq!(parsed.windows[1].kind, WindowKind::Weekly);
        assert_eq!(parsed.windows[1].label, "Weekly");
        assert!((parsed.windows[1].used - 3.0).abs() < 0.01);
        assert_eq!(parsed.windows[2].id, "3p-5h");
        assert_eq!(parsed.windows[2].label, "Session · Claude and GPT models");
        assert!((parsed.windows[2].used - 25.0).abs() < 0.01);
        assert_eq!(parsed.windows[3].id, "3p-weekly");
        assert_eq!(parsed.windows[3].label, "Weekly · Claude and GPT models");
    }
}
