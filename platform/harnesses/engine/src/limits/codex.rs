//! Codex's limits (ADR 0043, decision 3): the entry's `codex app-server`,
//! with its CLI and its `CODEX_HOME`, asked `initialize`, then
//! `account/rateLimits/read`, and `account/read` for the account's email,
//! and its plan when the limits name none. Codex reads its own sign-in. The process stops after.
//! It is a Harness's CLI, so it starts in the environment of the scope
//! that reads, the machine's (ADR 0084, decision 4).

use super::{Failure, Found, WRITTEN, window};
use crate::accounts::Login;
use crate::kinds::Kind;
use crate::model::{LimitWindow, SubscriptionId, WindowKind};
use crate::{Harness, cli};
use banda_kernel::{Environment, Input, Program};
use banda_system::Started;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{ChildStdin, ChildStdout};
use tokio::time::timeout;

/// How long each question may take.
const ASKING: Duration = Duration::from_secs(8);

const MINUTE: i64 = 60 * 1000;

/// Reads `harness`'s limits, and once more when another signed in to its
/// home meanwhile.
pub(super) async fn read(
    environment: &dyn Environment,
    harness: &Harness,
) -> Result<Found, Failure> {
    let login = || crate::accounts::codex_login(harness);
    for again in [false, true] {
        if again {
            tokio::time::sleep(WRITTEN).await;
        }
        let kept = login();
        let (limits, account) = asked(environment, harness).await?;
        if kept == login() {
            return found(limits, account.as_ref(), kept.as_ref());
        }
    }
    Err(Failure::changed())
}

/// What `harness`'s app-server answers: its limits, and its account when it
/// says that.
async fn asked(
    environment: &dyn Environment,
    harness: &Harness,
) -> Result<(Result<Value, Failure>, Option<Value>), Failure> {
    let program = harness.cli.as_ref().map_or("codex", |cli| &cli.program);
    let path = cli::located(program)
        .ok_or_else(|| Failure::new(format!("`{program}` is not installed on this computer.")))?;
    let args = ["-s", "read-only", "-a", "on-request", "app-server"].map(str::to_owned);
    let mut server = Program::harness_probe(path.display().to_string(), args.to_vec());
    server.env = harness.env.clone();
    let mut started = (environment.spawn(&server, Input::Piped))
        .map_err(|e| Failure::new(format!("Codex's app-server did not start: {e}.")))?;
    // What it says on stderr is heard by no one, and read so it never
    // fills.
    if let Some(mut stderr) = started.stderr.take() {
        tokio::spawn(async move { tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await });
    }
    let mut server = Server::of(&mut started)?;
    let client = json!({ "clientInfo": { "name": "banda", "version": banda_system::version() } });
    server.ask("initialize", client).await?;
    server
        .say(json!({ "method": "initialized", "params": {} }))
        .await?;
    let limits = server.ask("account/rateLimits/read", json!({})).await;
    let account = server.ask("account/read", json!({})).await.ok();
    Ok((limits, account))
}

/// What the app-server's answers say, with `kept`, the login its home names.
fn found(
    limits: Result<Value, Failure>,
    account: Option<&Value>,
    kept: Option<&Login>,
) -> Result<Found, Failure> {
    let signed_in = account.map(|answer| answer.pointer("/account/type").and_then(Value::as_str));
    match signed_in {
        Some(None) => return Ok(Found::none("No one is signed in to Codex.")),
        Some(Some("apiKey")) => {
            return Ok(Found {
                unlimited: true,
                ..Found::none("Codex is signed in with an API key, which has no limits.")
            });
        }
        _ => {}
    }
    let email = (account.and_then(|answer| answer.pointer("/account/email")?.as_str()))
        .filter(|email| !email.is_empty())
        .map(str::to_owned);
    let subscription = subscription(kept, email.as_deref());
    let limits = limits.map_err(|failure| Failure {
        email: email.clone(),
        subscription,
        ..failure
    })?;
    let plan = plan_of(&limits, account).map(plan_name);
    let windows = windows(&limits);
    if windows.is_empty() {
        return Err(Failure {
            email,
            subscription,
            ..Failure::new("Codex's app-server answered no limits.")
        });
    }
    Ok(Found {
        plan,
        email,
        subscription,
        windows,
        note: None,
        unlimited: false,
        shut: shut(&limits),
    })
}

/// The subscription the login `kept` names, a person in one workspace, where
/// the app-server says that same address: one that says none confirms none.
fn subscription(kept: Option<&Login>, said: Option<&str>) -> Option<SubscriptionId> {
    let Login { id, email } = kept?;
    let email = email.as_deref()?.to_lowercase();
    (said?.to_lowercase() == email).then(|| SubscriptionId::of(Kind::Codex, [id, &email]))
}

/// Whether the server does not say that the plan's own usage is allowed:
/// Codex's protocol has `null` for not known, and asks that no percentage be
/// taken for a yes. An older app-server has no such word.
fn shut(limits: &Value) -> bool {
    (limits.get("ordinaryUsageAllowed")).is_some_and(|allowed| allowed.as_bool() != Some(true))
}

/// Each bucket's windows, the account's own (`codex`) first: a newer
/// app-server names every bucket in `rateLimitsByLimitId`, an older one
/// only the account's in `rateLimits`.
fn windows(limits: &Value) -> Vec<LimitWindow> {
    let mut buckets: Vec<(&str, &Value)> = match limits.get("rateLimitsByLimitId") {
        Some(Value::Object(buckets)) if !buckets.is_empty() => buckets
            .iter()
            .map(|(id, bucket)| (id.as_str(), bucket))
            .collect(),
        _ => limits
            .get("rateLimits")
            .map(|b| ("codex", b))
            .into_iter()
            .collect(),
    };
    buckets.sort_by_key(|(id, _)| *id != "codex");
    let only = buckets.len() == 1;
    let mut windows = Vec::new();
    for (id, bucket) in buckets {
        let name = bucket.get("limitName").and_then(Value::as_str);
        let own = id == "codex" || (only && name.is_none());
        for side in ["primary", "secondary"] {
            let Some(said) = bucket.get(side).filter(|said| said.is_object()) else {
                continue;
            };
            let Some(used) = said.get("usedPercent").and_then(Value::as_f64) else {
                continue;
            };
            let minutes = said.get("windowDurationMins").and_then(Value::as_i64);
            let (kind, label) = span(minutes);
            let label = match (own, name.unwrap_or(id)) {
                (true, _) => label,
                (false, name) => format!("{label} · {name}"),
            };
            let resets = (said.get("resetsAt").and_then(Value::as_i64))
                .filter(|&at| at > 0)
                .map(|seconds| seconds * 1000);
            let lasts = minutes.map(|minutes| minutes * MINUTE);
            windows.push(window(
                format!("{id}:{side}"),
                (kind, label),
                used,
                resets,
                lasts,
            ));
        }
    }
    windows
}

/// A window by how many minutes it lasts.
fn span(minutes: Option<i64>) -> (WindowKind, String) {
    match minutes {
        Some(300) => (WindowKind::Session, "Session".into()),
        Some(10_080) => (WindowKind::Weekly, "Weekly".into()),
        Some(minutes) if minutes >= 28 * 24 * 60 => (WindowKind::Monthly, "Monthly".into()),
        Some(minutes) if minutes > 0 && minutes % (24 * 60) == 0 => {
            (WindowKind::Other, format!("{} days", minutes / (24 * 60)))
        }
        Some(minutes) if minutes > 0 && minutes % 60 == 0 => {
            (WindowKind::Other, format!("{} hours", minutes / 60))
        }
        _ => (WindowKind::Other, "Limit".into()),
    }
}

/// The account's own bucket wins over model-specific limits, regardless
/// of the order the server names them in.
fn plan_of<'a>(limits: &'a Value, account: Option<&'a Value>) -> Option<&'a str> {
    limits
        .pointer("/rateLimitsByLimitId/codex/planType")
        .and_then(Value::as_str)
        .or_else(|| limits.pointer("/rateLimits/planType")?.as_str())
        .or_else(|| account?.pointer("/account/planType")?.as_str())
        .or_else(|| {
            limits
                .get("rateLimitsByLimitId")?
                .as_object()?
                .values()
                .find_map(|bucket| bucket.get("planType")?.as_str())
        })
}

/// The plan as Codex's own `/status` names it; one newer than this
/// table keeps its own name, made readable.
fn plan_name(plan: &str) -> String {
    let named = match plan {
        "free" => "Free",
        "go" => "Go",
        "plus" => "Plus",
        "prolite" => "Pro 100",
        "pro" => "Pro 200",
        "promax" => "Pro 500",
        "team" | "self_serve_business_usage_based" => "Business",
        "self_serve_business_prolite" => "Business Premium",
        "business"
        | "enterprise"
        | "ent26"
        | "enterprise_cbp_usage_based"
        | "hc_consumption"
        | "law"
        | "finserv" => "Enterprise",
        "enterprise_cbp_automation" => "Enterprise (Automation)",
        "edu" => "Edu",
        "edu_plus" => "Edu Plus",
        "edu_pro" => "Edu Pro",
        "sci" => "Academic Researchers",
        "sci_plus" => "Academic Researchers Plus",
        "unknown" => "Unknown",
        other => return other.replace('_', " "),
    };
    named.to_owned()
}

/// The app-server, spoken to a line of JSON a message.
struct Server {
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    next: u64,
}

impl Server {
    /// Takes the pipes of `started`, which stops as it drops.
    fn of(started: &mut Started) -> Result<Self, Failure> {
        let (Some(stdin), Some(stdout)) = (started.stdin.take(), started.stdout.take()) else {
            return Err(Failure::new("Codex's app-server has no pipes."));
        };
        Ok(Self {
            stdin,
            lines: BufReader::new(stdout).lines(),
            next: 1,
        })
    }

    async fn say(&mut self, message: Value) -> Result<(), Failure> {
        let mut line = message.to_string();
        line.push('\n');
        (self.stdin.write_all(line.as_bytes()).await)
            .map_err(|_| Failure::new("Codex's app-server stopped."))
    }

    /// Asks `method` and waits for its answer, past the notifications
    /// between.
    async fn ask(&mut self, method: &str, params: Value) -> Result<Value, Failure> {
        let id = self.next;
        self.next += 1;
        self.say(json!({ "id": id, "method": method, "params": params }))
            .await?;
        let answer = timeout(ASKING, async {
            while let Ok(Some(line)) = self.lines.next_line().await {
                let Ok(message) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if message.get("id").and_then(Value::as_u64) == Some(id) {
                    return Some(message);
                }
            }
            None
        });
        let message = (answer.await)
            .map_err(|_| Failure::new(format!("Codex's app-server did not answer {method}.")))?
            .ok_or_else(|| Failure::new(format!("Codex's app-server stopped before {method}.")))?;
        if let Some(error) = message.get("error") {
            let said = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("an error");
            return Err(Failure::new(format!(
                "Codex's app-server answered {method} with {said}."
            )));
        }
        Ok(message.get("result").cloned().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::refused::Shows;

    /// What Codex 0.166.0's app-server answered on 2026-11-04.
    fn answered() -> Value {
        json!({
            "ordinaryUsageAllowed": true,
            "rateLimits": {
                "limitId": "codex", "limitName": null,
                "primary": { "usedPercent": 5, "windowDurationMins": 10080, "resetsAt": 1_793_774_984 },
                "secondary": null, "planType": "pro"
            },
            "rateLimitsByLimitId": {
                "codex": {
                    "limitId": "codex", "limitName": null,
                    "primary": { "usedPercent": 5, "windowDurationMins": 10080, "resetsAt": 1_793_774_984 },
                    "secondary": null, "planType": "pro"
                }
            }
        })
    }

    /// As for a workspace with no credits left, whose windows have room.
    #[test]
    fn windows_show_room_only_where_the_server_allows_a_turn() {
        let mut limits = answered();
        for (allowed, room) in [
            (Some(json!(true)), true),
            (Some(json!(false)), false),
            (Some(Value::Null), false),
            (None, true),
        ] {
            match &allowed {
                Some(allowed) => limits["ordinaryUsageAllowed"] = allowed.clone(),
                None => drop(
                    limits
                        .as_object_mut()
                        .unwrap()
                        .remove("ordinaryUsageAllowed"),
                ),
            }
            let found = found(Ok(limits.clone()), None, None).unwrap();
            let shows = if room { vec![Shows::Windows] } else { vec![] };
            assert_eq!(found.rooms(), shows, "{allowed:?}");
        }
    }

    #[test]
    fn the_app_servers_answer_reads_as_windows() {
        let found = found(Ok(answered()), None, None).unwrap();
        assert_eq!(found.plan.as_deref(), Some("Pro 200"));
        assert_eq!(found.windows.len(), 1, "one view of the bucket, not both");
        let week = &found.windows[0];
        assert_eq!((week.label.as_str(), week.used), ("Weekly", 5.0));
        assert_eq!(week.resets_at, Some(1_793_774_984_000));
        assert_eq!(week.lasts, Some(7 * 24 * 60 * MINUTE));
    }

    #[test]
    fn the_plan_comes_from_the_account_before_any_model_bucket() {
        let mut limits = answered();
        limits["rateLimitsByLimitId"]["astra"] = json!({ "planType": "plus" });
        for (plan, label) in [
            ("prolite", "Pro 100"),
            ("pro", "Pro 200"),
            ("promax", "Pro 500"),
            ("self_serve_business_prolite", "Business Premium"),
            ("future_plan", "future plan"),
        ] {
            limits["rateLimitsByLimitId"]["codex"]["planType"] = json!(plan);
            assert_eq!(
                plan_of(&limits, None).map(plan_name).as_deref(),
                Some(label)
            );
        }
        limits["rateLimitsByLimitId"]["codex"]["planType"] = Value::Null;
        assert_eq!(plan_of(&limits, None), Some("pro"));
        limits["rateLimits"]["planType"] = Value::Null;
        let account = json!({ "account": { "planType": "promax" } });
        assert_eq!(plan_of(&limits, Some(&account)), Some("promax"));
        assert_eq!(plan_of(&limits, None), Some("plus"));
    }

    #[test]
    fn a_models_bucket_is_named_after_the_accounts() {
        let mut limits = answered();
        limits["rateLimitsByLimitId"]["fast"] = json!({
            "limitName": "GPT-6 Fast",
            "primary": { "usedPercent": 40, "windowDurationMins": 300 }
        });
        let labels: Vec<String> = (windows(&limits).into_iter()).map(|w| w.label).collect();
        assert_eq!(labels, ["Weekly", "Session · GPT-6 Fast"]);
    }

    #[test]
    fn an_account_with_no_limits_says_why() {
        let refused = || Err(Failure::new("wants ChatGPT"));
        let key = json!({ "account": { "type": "apiKey" } });
        let free = found(refused(), Some(&key), None).unwrap();
        assert!(free.unlimited);
        assert!(free.note.unwrap().contains("API key"));
        let none = json!({ "account": null });
        let nobody = found(refused(), Some(&none), None).unwrap();
        assert!(!nobody.unlimited);
        assert!(nobody.note.unwrap().contains("No one"));
        let plan = json!({ "account": { "type": "chatgpt", "planType": "plus" } });
        let mut limits = answered();
        limits["rateLimitsByLimitId"]["codex"]["planType"] = Value::Null;
        limits["rateLimits"]["planType"] = Value::Null;
        assert_eq!(
            found(Ok(limits), Some(&plan), None)
                .unwrap()
                .plan
                .as_deref(),
            Some("Plus")
        );
    }

    #[test]
    fn the_account_names_its_email_and_the_limits_their_plan() {
        let account = json!({
            "account": { "type": "chatgpt", "email": "p@example.com", "planType": "plus" }
        });
        let found = found(Ok(answered()), Some(&account), None).unwrap();
        assert_eq!(found.email.as_deref(), Some("p@example.com"));
        assert_eq!(
            found.plan.as_deref(),
            Some("Pro 200"),
            "the limits' plan first"
        );
    }

    #[test]
    fn a_login_names_a_subscription_only_where_the_app_server_says_its_address() {
        let login = |id: &str, email: Option<&str>| Login {
            id: id.into(),
            email: email.map(Into::into),
        };
        let mine = login("space-1", Some("P@example.com"));
        let known = subscription(Some(&mine), Some("p@example.com"));
        assert!(known.is_some());
        for (kept, said) in [
            (Some(&mine), Some("w@example.com")),
            (Some(&mine), None),
            (Some(&login("space-1", None)), Some("p@example.com")),
            (None, Some("p@example.com")),
        ] {
            assert_eq!(subscription(kept, said), None, "{kept:?} {said:?}");
        }
        let team = login("space-2", Some("p@example.com"));
        assert_ne!(subscription(Some(&team), Some("p@example.com")), known);
        // A read that failed still says whose it is.
        let account = json!({ "account": { "type": "chatgpt", "email": "p@example.com" } });
        let failed = found(Err(Failure::new("busy")), Some(&account), Some(&mine)).unwrap_err();
        assert_eq!(failed.subscription, known);
    }
}
