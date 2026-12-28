//! Claude Code's limits (ADR 0043, decision 2): Anthropic's
//! `GET /api/oauth/usage`, asked with Claude Code's own access token. The
//! engine reads the token on its host, where Claude Code keeps it: in the
//! entry's configuration folder, or that folder's Keychain item on macOS,
//! named as Claude Code names them. No client reads it, as no client reads
//! the host's disk (ADR 0062, decision 3), so the limits read with no
//! window open too. It asks by the engine's one client
//! ([`banda_system::https`]), which follows no redirect.
//!
//! The token lives only in that one request: it is kept nowhere, written
//! in no log or Problem, sent nowhere but [`USAGE`], never renewed, and
//! never in what is kept. Claude Code renews its own sign-in as it runs.

use super::{Failure, Found, WAIT, WRITTEN, instant, window};
use crate::accounts::Address;
use crate::kinds::Kind;
use crate::model::{LimitWindow, SubscriptionId, WindowKind};
use crate::{Harness, Model};
use banda_system::https::{cause, client};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Where Claude Code's limits are read: the one place the token goes.
pub(crate) const USAGE: &str = "https://api.anthropic.com/api/oauth/usage";

/// How long Anthropic may take to answer, and the Keychain.
const ANSWERING: Duration = Duration::from_secs(10);

/// The variable that names Claude Code's configuration folder.
const CONFIG: &str = crate::kinds::CLAUDE.home.unwrap();

const HOUR: i64 = 60 * 60 * 1000;

/// What Claude Code's sign-in says, and what Anthropic answered. It holds
/// no token.
#[derive(Debug, Default)]
struct Answer {
    /// Whose sign-in Claude Code keeps, when it keeps one.
    of: Option<Of>,
    /// Its plan and tier, as the sign-in has them: `max`,
    /// `default_claude_max_20x`.
    subscription: Option<String>,
    tier: Option<String>,
    /// The address of its account, from Claude Code's `.claude.json`.
    email: Option<String>,
    /// Its token expired, so Anthropic was not asked.
    expired: bool,
    /// Why Anthropic's answer did not come, when it did not.
    unreached: Option<String>,
    status: Option<u16>,
    body: Option<Value>,
}

/// Whose a sign-in is, from the one read of it that gave its token.
#[derive(Debug)]
struct Of {
    /// The account, as Anthropic names it.
    account: Option<String>,
    /// The organization it signed in to, kept beside it.
    organization: Option<String>,
    /// The digest of its refresh token, which only tells two sign-ins
    /// apart.
    renews: Option<[u8; 32]>,
}

impl Of {
    /// The subscription it names: its account, in the organization beside
    /// it. Those that name none are one of their own, apart from any that
    /// does (ADR 0221, decision 1).
    fn subscription(&self) -> Option<SubscriptionId> {
        let organization = self.organization.as_deref().unwrap_or_default();
        let parts = [self.account.as_deref()?, organization];
        Some(SubscriptionId::of(Kind::Claude, parts))
    }

    /// Whether `now` is a sign-in of the same. One that does not name both
    /// its account and its organization is told by its renewing token too.
    fn is(&self, now: &Of) -> bool {
        (&self.account, &self.organization) == (&now.account, &now.organization)
            && (self.account.is_some() && self.organization.is_some() || self.renews == now.renews)
    }
}

/// Where the engine asks for Claude Code's limits: Anthropic, or a test's
/// stand-in.
#[derive(Clone)]
pub(crate) struct Anthropic {
    url: Arc<str>,
}

impl Anthropic {
    pub(crate) fn at(url: &str) -> Self {
        Self { url: url.into() }
    }

    /// What Claude Code's sign-in in `place` says, and what Anthropic
    /// answered when asked with it, unless it had expired by `now`.
    async fn asked(&self, place: &Place, now: i64) -> Result<Answer, Failure> {
        let Some((login, token)) = signed_in(kept(place).await?)? else {
            return Ok(Answer::default());
        };
        let (profile, email) = profile_in(place);
        // An address left from a sign-in before is not this account's.
        let email = email.filter(|_| login.of.account.is_some() && login.of.account == profile);
        let answer = Answer {
            of: Some(login.of),
            subscription: login.subscription,
            tier: login.tier,
            email,
            ..Answer::default()
        };
        if login.expires.is_some_and(|at| at <= now as f64) {
            return Ok(Answer {
                expired: true,
                ..answer
            });
        }
        Ok(match self.usage(&token).await {
            Ok((status, body)) => Answer {
                status: Some(status),
                body,
                ..answer
            },
            Err(why) => Answer {
                unreached: Some(why),
                ..answer
            },
        })
    }

    /// The status and, with a good one, the body Anthropic answers `token`;
    /// else why that did not come.
    async fn usage(&self, token: &str) -> Result<(u16, Option<Value>), String> {
        // The client follows no redirect, so the token goes to [`USAGE`]
        // alone.
        let client = client().map_err(|why| format!("{why}."))?;
        // What fails is the network, never the request's headers.
        let lost = |e| format!("Anthropic was not reached: {}.", cause(&e));
        let response = (client.get(&*self.url))
            .bearer_auth(token)
            .header("anthropic-beta", "oauth-2025-04-20")
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(ANSWERING)
            .send()
            .await
            .map_err(lost)?;
        let status = response.status().as_u16();
        if status != 200 {
            return Ok((status, None));
        }
        let body = response.bytes().await.map_err(lost)?;
        let body = serde_json::from_slice(&body)
            .map_err(|_| "Anthropic's answer does not read.".to_owned())?;
        Ok((status, Some(body)))
    }
}

/// Where Claude Code keeps an entry's sign-in on this host.
struct Place {
    /// The configuration folder `CLAUDE_CONFIG_DIR` names, as it names
    /// it; none when no variable names one, for Claude Code's own,
    /// `~/.claude`. Only Claude Code's own has the `.claude.json` beside it
    /// in the home and the Keychain item of no folder, even when a
    /// variable names that same folder: Claude Code decides by the
    /// variable, not by the path.
    named: Option<String>,
    home: PathBuf,
    /// Whether to look in the macOS Keychain first: no more once it did not
    /// answer, as each question may show the Person a prompt.
    keychain: AtomicBool,
}

impl Place {
    /// The entry's `CLAUDE_CONFIG_DIR`, else the engine's own, which the
    /// entry's process inherits; else Claude Code's own folder.
    fn of(harness: &Harness) -> Option<Place> {
        let named = |folder: Option<String>| folder.filter(|folder| !folder.is_empty());
        let folder =
            named(harness.env.get(CONFIG).cloned()).or_else(|| named(std::env::var(CONFIG).ok()));
        Some(Place::new(
            dirs::home_dir()?,
            folder,
            cfg!(target_os = "macos"),
        ))
    }

    fn new(home: PathBuf, named: Option<String>, keychain: bool) -> Place {
        Place {
            named,
            home,
            keychain: AtomicBool::new(keychain),
        }
    }

    /// The Keychain's item; none too where the Keychain is not looked in.
    async fn item(&self) -> Result<Option<String>, Silent> {
        if !self.keychain.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let item = keychain(&service(self.named.as_deref())).await;
        self.keychain.store(item.is_ok(), Ordering::Relaxed);
        item
    }

    /// The configuration folder.
    fn folder(&self) -> PathBuf {
        match &self.named {
            Some(named) => PathBuf::from(named),
            None => self.home.join(crate::kinds::CLAUDE.default_home),
        }
    }
}

/// Claude Code's sign-in, as it keeps it. It has no `Debug`, so its token
/// is printed nowhere.
struct Login {
    token: Option<String>,
    /// When the token expires, in ms since the epoch.
    expires: Option<f64>,
    subscription: Option<String>,
    tier: Option<String>,
    of: Of,
    /// When the sign-in itself ends, in ms since the epoch: its refresh
    /// token's end, which no use of it moves.
    ends: Option<f64>,
}

impl Login {
    /// The sign-in `kept`, Claude Code's credentials, holds under
    /// `claudeAiOauth`; none when it holds none.
    fn read(kept: &str) -> Result<Option<Login>, serde_json::Error> {
        let kept: Value = serde_json::from_str(kept)?;
        let Some(oauth) = kept.get("claudeAiOauth").filter(|oauth| oauth.is_object()) else {
            return Ok(None);
        };
        let text = |key| {
            let said = oauth.get(key).and_then(Value::as_str);
            said.filter(|said| !said.is_empty()).map(str::to_owned)
        };
        Ok(Some(Login {
            token: text("accessToken"),
            expires: oauth.get("expiresAt").and_then(Value::as_f64),
            subscription: text("subscriptionType"),
            tier: text("rateLimitTier"),
            ends: oauth.get("refreshTokenExpiresAt").and_then(Value::as_f64),
            of: Of {
                account: text("accountUuid"),
                organization: (kept.get("organizationUuid").and_then(Value::as_str))
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned),
                renews: crate::accounts::digest(oauth.get("refreshToken").and_then(Value::as_str)),
            },
        }))
    }
}

/// The sign-in `kept`, Claude Code's credentials, holds, with its token;
/// none when it holds none.
fn signed_in(kept: Option<String>) -> Result<Option<(Login, String)>, Failure> {
    let Some(kept) = kept else {
        return Ok(None);
    };
    let login = Login::read(&kept).map_err(|e| {
        Failure::new(format!(
            "Claude Code's sign-in does not read, at line {} column {}.",
            e.line(),
            e.column()
        ))
    })?;
    Ok(login.and_then(|login| {
        let token = login.token.clone()?;
        Some((login, token))
    }))
}

/// Whether the sign-in at `place` is still the one `of` says. A Keychain
/// that does not answer now tells of no other.
async fn still(place: &Place, of: Option<&Of>) -> Result<bool, Failure> {
    let kept = match place.item().await {
        Ok(Some(item)) => Some(item),
        Ok(None) => in_file(place)?,
        Err(Silent) => return Ok(true),
    };
    let now = signed_in(kept)?.map(|(login, _)| login.of);
    Ok(match (of, &now) {
        (Some(of), Some(now)) => of.is(now),
        (of, now) => of.is_none() && now.is_none(),
    })
}

/// The text Claude Code keeps its sign-in in at `place`: the Keychain
/// item on macOS, else `.credentials.json` in the folder. None when it is
/// not there.
async fn kept(place: &Place) -> Result<Option<String>, Failure> {
    match place.item().await {
        Ok(Some(item)) => Ok(Some(item)),
        Ok(None) | Err(Silent) => in_file(place),
    }
}

/// The text of `.credentials.json` at `place`; none when it is not there.
fn in_file(place: &Place) -> Result<Option<String>, Failure> {
    let file = place.folder().join(".credentials.json");
    match std::fs::read_to_string(&file) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Failure::new(format!(
            "{} cannot be read: {error}.",
            file.display()
        ))),
    }
}

/// The Keychain item Claude Code keeps its sign-in in on macOS: a folder
/// a variable `named` has its own, named by the first 8 hex digits of the
/// SHA-256 of the name as given, in Unicode's composed form (NFC).
fn service(named: Option<&str>) -> String {
    let Some(folder) = named else {
        return "Claude Code-credentials".to_owned();
    };
    let folder = icu_normalizer::ComposingNormalizerBorrowed::new_nfc().normalize(folder);
    let hash = Sha256::digest(folder.as_bytes());
    let hex: String = hash[..4].iter().map(|byte| format!("{byte:02x}")).collect();
    format!("Claude Code-credentials-{hex}")
}

/// The account Claude Code keeps its Keychain item under: `user`, the
/// `USER` variable, else `system`, this user's name as the system has it;
/// `claude-code-user` for a name of anything but `a-z`, `A-Z`, `0-9`, `.`,
/// `_` and `-`, or none.
fn account(user: Option<String>, system: impl FnOnce() -> Option<String>) -> String {
    let name = user.filter(|user| !user.is_empty()).or_else(system);
    let plain = |name: &String| {
        let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        !name.is_empty() && name.chars().all(allowed)
    };
    name.filter(plain)
        .unwrap_or_else(|| "claude-code-user".to_owned())
}

/// This user's name in the system's user database.
#[cfg(unix)]
fn system_user() -> Option<String> {
    let user = nix::unistd::User::from_uid(nix::unistd::getuid()).ok()??;
    Some(user.name)
}

/// None off Unix: only the macOS Keychain asks it.
#[cfg(not(unix))]
fn system_user() -> Option<String> {
    None
}

/// The Keychain did not answer: in time, or since the Person let Banda not.
struct Silent;

/// A macOS Keychain item's secret, by `security`, under the account
/// Claude Code keeps it under; none when it is not there. The Keychain asks
/// the Person once to let Banda read it.
async fn keychain(service: &str) -> Result<Option<String>, Silent> {
    /// What `security` ends with when there is no such item.
    const NOT_FOUND: i32 = 44;
    let account = account(std::env::var("USER").ok(), system_user);
    let asked = banda_system::host::starting(|| {
        tokio::process::Command::new("/usr/bin/security")
            .args(["find-generic-password", "-a", &account, "-s", service, "-w"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output()
    });
    let said = tokio::time::timeout(ANSWERING, asked).await;
    let Ok(Ok(said)) = said else {
        return Err(Silent);
    };
    match said.status.code() {
        Some(0) => {}
        Some(NOT_FOUND) => return Ok(None),
        _ => return Err(Silent),
    }
    let secret = String::from_utf8_lossy(&said.stdout).trim().to_owned();
    Ok((!secret.is_empty()).then_some(secret))
}

/// The account Claude Code's `.claude.json` names, `oauthAccount`: its ID
/// and its address, each when it is there. The file is in the folder a
/// variable names, else in the home.
fn profile_in(place: &Place) -> (Option<String>, Option<String>) {
    let [account, email] = said_in(place, ["accountUuid", "emailAddress"]);
    (account, email)
}

/// What `.claude.json` says of its account under `keys`.
fn said_in<const N: usize>(place: &Place, keys: [&str; N]) -> [Option<String>; N] {
    let file = match &place.named {
        Some(named) => Path::new(named).join(".claude.json"),
        None => place.home.join(".claude.json"),
    };
    let kept = std::fs::read_to_string(file).ok();
    let kept: Option<Value> = kept.and_then(|kept| serde_json::from_str(&kept).ok());
    keys.map(|key| {
        let said = kept.as_ref()?.get("oauthAccount")?.get(key)?.as_str()?;
        (!said.is_empty()).then(|| said.to_owned())
    })
}

/// The account and its organization that `harness`'s folder names: its
/// sign-in's, where that is a file, else `.claude.json`'s, which may be left
/// from a sign-in before. None while the sign-in is being written.
pub(crate) fn whose(harness: &Harness) -> Option<(String, Option<String>)> {
    let place = Place::of(harness)?;
    if !place.keychain.load(Ordering::Relaxed)
        && let Some(kept) = in_file(&place).ok()?
        && let Some(login) = Login::read(&kept).ok()?
        && let Some(account) = login.of.account
    {
        return Some((account, login.of.organization));
    }
    let [account, organization] = said_in(&place, ["accountUuid", "organizationUuid"]);
    Some((account?, organization))
}

/// The login `harness`'s `.claude.json` names, read with no network and
/// no credential file: what an Account Omarchy keeps is offered as.
pub(crate) fn profile(harness: &Harness) -> Option<crate::accounts::Login> {
    let (id, email) = profile_in(&Place::of(harness)?);
    Some(crate::accounts::Login { id: id?, email })
}

/// Who `harness`'s folder is signed in as, read from Claude Code's own
/// files with no network (ADR 0158, decisions 1 and 3); none when it
/// keeps no sign-in to a plan there. The sign-in names the account, and
/// `.claude.json` its address: an address of another account, left from
/// a sign-in before, is not given.
pub(crate) async fn signed(harness: &Harness) -> Option<crate::accounts::SignInHeld> {
    let place = Place::of(harness)?;
    let looks = place.keychain.load(Ordering::Relaxed);
    let kept = kept(&place).await.map_err(|failure| {
        tracing::warn!(account = %harness.id, why = %failure.why, "a sign-in was not read");
    });
    let login = Login::read(&kept.ok()??).ok()??;
    login.token.as_ref()?;
    let (profile, email) = profile_in(&place);
    let own = (login.of.account.as_ref().zip(profile.as_ref())).map(|(id, of)| id == of);
    let id = login.of.account.or(profile)?;
    // The file read for a Keychain that did not answer may be an old one.
    let silent = looks && !place.keychain.load(Ordering::Relaxed);
    let address = (email.clone().zip(own).filter(|_| !silent)).map(|(email, own)| match own {
        true => Address::Own(email),
        false => Address::Another(email),
    });
    let email = email.filter(|_| own != Some(false));
    Some(crate::accounts::SignInHeld {
        login: crate::accounts::Login { id, email },
        address,
        plan: plan(login.subscription.as_deref(), login.tier.as_deref()),
        ends: login.ends.map(|ends| ends as i64),
        digest: login.of.renews,
        folder: dunce::canonicalize(place.folder()).unwrap_or_else(|_| place.folder()),
    })
}

/// Reads `harness`'s limits with its sign-in on this host, from
/// `anthropic`: once more when another signed in meanwhile.
pub(super) async fn read(harness: &Harness, anthropic: &Anthropic) -> Result<Found, Failure> {
    let place = Place::of(harness).ok_or_else(|| {
        Failure::new("This system names no home folder, where Claude Code keeps its sign-in.")
    })?;
    let mut failure = Failure::changed();
    for again in [false, true] {
        // A sign-in that did not read may be one that is being written.
        if again {
            tokio::time::sleep(WRITTEN).await;
        }
        let answer = match anthropic.asked(&place, banda_kernel::now_ms()).await {
            Ok(answer) => answer,
            Err(unread) => {
                failure = unread;
                continue;
            }
        };
        match still(&place, answer.of.as_ref()).await {
            Ok(true) => return found(answer),
            Ok(false) => failure = Failure::changed(),
            Err(unread) => failure = unread,
        }
    }
    Err(failure)
}

/// What the answer says, with whose sign-in it is, the read failed or not.
fn found(answer: Answer) -> Result<Found, Failure> {
    let email = answer.email.clone();
    let subscription = answer.of.as_ref().and_then(Of::subscription);
    match limits(answer) {
        Ok(found) => Ok(Found {
            email,
            subscription,
            ..found
        }),
        Err(failure) => Err(Failure {
            email,
            subscription,
            ..failure
        }),
    }
}

fn limits(answer: Answer) -> Result<Found, Failure> {
    if answer.of.is_none() {
        return Ok(Found::none("No one is signed in to Claude Code."));
    }
    if answer.expired {
        return Err(Failure::new(
            "Claude Code renews its sign-in on its next turn.",
        ));
    }
    if let Some(why) = answer.unreached {
        return Err(Failure::new(why));
    }
    match answer.status {
        Some(200) => {}
        Some(401 | 403) => {
            return Err(Failure::new(
                "Claude Code's sign-in expired: start it, or sign in again, to read its limits.",
            ));
        }
        Some(429) => {
            return Err(Failure {
                wait: Some(WAIT),
                ..Failure::new("Anthropic asked Banda to wait before it reads the limits again.")
            });
        }
        Some(status) => return Err(Failure::new(format!("Anthropic answered {status}."))),
        None => return Err(Failure::new("Anthropic answered nothing.")),
    }
    let windows = windows(&answer.body.unwrap_or_default());
    let note = (windows.is_empty()).then(|| "Anthropic says this account has no limits.".into());
    Ok(Found {
        plan: plan(answer.subscription.as_deref(), answer.tier.as_deref()),
        windows,
        note,
        ..Found::default()
    })
}

/// The windows of Anthropic's answer: the session's and the week's, then
/// each model's own.
fn windows(body: &Value) -> Vec<LimitWindow> {
    let mut windows: Vec<LimitWindow> = (["five_hour", "seven_day"].into_iter())
        .filter_map(|id| {
            let bucket = body.get(id)?;
            let used = bucket.get("utilization")?.as_f64()?;
            let (kind, label, lasts) = scope(id);
            let kind = (kind, label.to_owned());
            Some(window(id.to_owned(), kind, used, resets(bucket), lasts))
        })
        .collect();
    let scoped = body.get("limits").and_then(Value::as_array);
    for entry in scoped.into_iter().flatten() {
        let said = |key| {
            let name = entry.pointer("/scope/model")?.get(key)?.as_str();
            name.filter(|name| !name.is_empty())
        };
        let (name, by_id) = (said("display_name"), said("id"));
        let Some(model) = name.or(by_id) else {
            continue;
        };
        let Some(used) = entry.get("percent").and_then(Value::as_f64) else {
            continue;
        };
        let kind_said = entry.get("kind").and_then(Value::as_str).unwrap_or("");
        let id = format!("{kind_said}:{model}");
        if windows.iter().any(|window| window.id == id) {
            continue;
        }
        let (kind, label, lasts) = scope(kind_said);
        // It is of all versions, though an ID names one.
        let models = name.map_or_else(|| Model::named(model).family(), str::to_owned);
        let kind = (kind, format!("{label} · {models}"));
        windows.push(window(id, kind, used, resets(entry), lasts));
    }
    windows
}

/// A window by what Anthropic names it: `five_hour`, `seven_day`, or a
/// model's kind, `weekly_scoped`.
fn scope(kind: &str) -> (WindowKind, &'static str, Option<i64>) {
    let kind = kind.to_lowercase();
    if kind.contains("month") {
        (WindowKind::Monthly, "Monthly", None)
    } else if kind.contains("week") || kind.contains("seven_day") {
        (WindowKind::Weekly, "Weekly", Some(7 * 24 * HOUR))
    } else if kind.contains("hour") || kind.contains("session") {
        (WindowKind::Session, "Session", Some(5 * HOUR))
    } else {
        (WindowKind::Other, "Limit", None)
    }
}

fn resets(bucket: &Value) -> Option<i64> {
    instant(bucket.get("resets_at")?.as_str()?)
}

/// The plan as Claude Code's sign-in names it: its subscription, with
/// the multiple its tier names, `Max 20x`; a tier says the ceiling, not
/// the plan, so a Team seat on Max's tier is `Team 5x`.
fn plan(subscription: Option<&str>, tier: Option<&str>) -> Option<String> {
    let plan = subscription.filter(|s| !s.is_empty()).map(|s| {
        let mut letters = s.chars();
        letters.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(letters).collect()
        })
    });
    let multiple = tier.and_then(|tier| {
        let tier = tier.to_lowercase();
        let after = &tier[tier.find("max_")? + 4..];
        let digits = after.find(|c: char| !c.is_ascii_digit())?;
        (digits > 0 && after[digits..].starts_with('x')).then(|| after[..=digits].to_owned())
    });
    match (plan, multiple) {
        (plan, Some(multiple)) => Some(format!("{} {multiple}", plan.as_deref().unwrap_or("Max"))),
        (plan, None) => plan,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const NOW: i64 = 1_793_800_000_000;

    /// Claude Code's credentials, with `oauth` as its sign-in.
    fn login(oauth: Value) -> String {
        json!({ "claudeAiOauth": oauth, "organizationUuid": "org-1" }).to_string()
    }

    fn signed(expires: i64) -> Value {
        json!({
            "accessToken": "sk-ant-oat01-secret",
            "expiresAt": expires,
            "accountUuid": "acc-1",
            "subscriptionType": "max",
            "rateLimitTier": "default_claude_max_20x",
        })
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A stand-in for Anthropic on this computer that answers every
    /// request with `status` and `extra` headers and `body`, and hands back
    /// each request's head, in lower case.
    async fn stand_in(
        status: u16,
        extra: &'static str,
        body: &'static str,
    ) -> (Anthropic, tokio::sync::mpsc::UnboundedReceiver<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/api/oauth/usage", listener.local_addr().unwrap());
        let (heard, heads) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut head = Vec::new();
                let mut byte = [0; 1];
                while !head.ends_with(b"\r\n\r\n") && socket.read(&mut byte).await.unwrap() == 1 {
                    head.push(byte[0]);
                }
                let _ = heard.send(String::from_utf8_lossy(&head).to_lowercase());
                let answer = format!(
                    "HTTP/1.1 {status} Said\r\ncontent-type: application/json\r\n{extra}\
                     content-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        (Anthropic::at(&url), heads)
    }

    #[tokio::test]
    async fn the_sign_in_in_claude_codes_folder_asks_anthropic_once_and_the_answer_holds_no_token()
    {
        let home = tempfile::tempdir().unwrap();
        let home = home.path().to_owned();
        write(
            &home.join(".claude/.credentials.json"),
            &login(signed(NOW + 60_000)),
        );
        let (anthropic, mut heads) = stand_in(200, "", r#"{"five_hour":{"utilization":3}}"#).await;
        let answer = anthropic
            .asked(&Place::new(home, None, false), NOW)
            .await
            .unwrap();
        assert!(answer.of.is_some());
        assert_eq!(answer.subscription.as_deref(), Some("max"));
        assert_eq!(answer.tier.as_deref(), Some("default_claude_max_20x"));
        assert_eq!((answer.status, answer.email.as_deref()), (Some(200), None));
        assert_eq!(answer.body.as_ref().unwrap()["five_hour"]["utilization"], 3);
        assert!(!format!("{answer:?}").contains("secret"));
        let head = heads.recv().await.unwrap();
        assert!(
            head.starts_with("get /api/oauth/usage http/1.1\r\n"),
            "{head}"
        );
        for header in [
            "authorization: bearer sk-ant-oat01-secret\r\n",
            "anthropic-beta: oauth-2025-04-20\r\n",
            "accept: application/json\r\n",
        ] {
            assert!(head.contains(header), "{header} in {head}");
        }
        assert!(heads.try_recv().is_err(), "asked once");
    }

    #[tokio::test]
    async fn an_entrys_own_folder_is_read_and_an_expired_or_missing_sign_in_asks_nothing() {
        let home = tempfile::tempdir().unwrap();
        let (home, work) = (home.path().join("home"), home.path().join("work"));
        write(&work.join(".credentials.json"), &login(signed(NOW - 1)));
        let (anthropic, mut heads) = stand_in(200, "", "{}").await;
        let work = Some(work.display().to_string());
        let at = Place::new(home.clone(), work, false);
        let expired = anthropic.asked(&at, NOW).await.unwrap();
        assert!(expired.of.is_some() && expired.expired);
        let at = Place::new(home, None, false);
        let missing = anthropic.asked(&at, NOW).await.unwrap();
        assert!(missing.of.is_none() && missing.email.is_none());
        assert!(heads.try_recv().is_err(), "nothing asked");
    }

    #[tokio::test]
    async fn the_address_signed_in_comes_from_claude_json_beside_the_home_for_its_own_folder() {
        let root = tempfile::tempdir().unwrap();
        let (home, work, gone) = (
            root.path().join("home"),
            root.path().join("work"),
            root.path().join("gone"),
        );
        let account = |email: &str| {
            let account = json!({ "accountUuid": "acc-1", "emailAddress": email });
            json!({ "oauthAccount": account, "projects": {} }).to_string()
        };
        write(
            &home.join(".claude/.credentials.json"),
            &login(signed(NOW + 60_000)),
        );
        write(&home.join(".claude.json"), &account("p@example.com"));
        write(
            &home.join(".claude/.claude.json"),
            &account("not@example.com"),
        );
        write(&work.join(".credentials.json"), &login(signed(NOW - 1)));
        write(&work.join(".claude.json"), &account("w@example.com"));
        write(&gone.join(".claude.json"), "{ not json");
        let (anthropic, mut heads) = stand_in(200, "", "{}").await;
        let at = |folder: Option<&Path>| {
            let folder = folder.map(|folder| folder.display().to_string());
            Place::new(home.clone(), folder, false)
        };
        let own = anthropic.asked(&at(None), NOW).await.unwrap();
        assert_eq!(
            (own.status, own.email.as_deref()),
            (Some(200), Some("p@example.com"))
        );
        let work = anthropic.asked(&at(Some(&work)), NOW).await.unwrap();
        assert_eq!(
            (work.expired, work.email.as_deref()),
            (true, Some("w@example.com"))
        );
        let gone = anthropic.asked(&at(Some(&gone)), NOW).await.unwrap();
        assert!(gone.of.is_none() && gone.email.is_none());
        heads.recv().await.unwrap();
        assert!(heads.try_recv().is_err(), "asked once");
    }

    #[tokio::test]
    async fn an_address_is_given_only_where_it_is_of_the_tokens_account() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("work");
        let at = Place::new(
            root.path().join("home"),
            Some(folder.display().to_string()),
            false,
        );
        let (anthropic, _heads) = stand_in(200, "", "{}").await;
        let mut nameless = signed(NOW - 1);
        nameless["accountUuid"] = Value::Null;
        for (oauth, profile, email) in [
            (signed(NOW - 1), "acc-1", Some("p@example.com")),
            (signed(NOW - 1), "acc-2", None),
            (nameless, "acc-1", None),
        ] {
            write(&folder.join(".credentials.json"), &login(oauth));
            let account = json!({ "accountUuid": profile, "emailAddress": "p@example.com" });
            let profile = json!({ "oauthAccount": account }).to_string();
            write(&folder.join(".claude.json"), &profile);
            let answer = anthropic.asked(&at, NOW).await.unwrap();
            assert_eq!(answer.email.as_deref(), email, "{profile}");
        }
    }

    #[test]
    fn a_sign_in_names_a_subscription_by_its_account_and_the_organization_beside_it() {
        let of = |account: Option<&str>, organization: Option<&str>, renews: u8| Of {
            account: account.map(Into::into),
            organization: organization.map(Into::into),
            renews: Some([renews; 32]),
        };
        let one = of(Some("acc-1"), Some("org-1"), 1);
        assert!(one.subscription().is_some());
        let team = of(Some("acc-1"), Some("org-2"), 1);
        assert_ne!(one.subscription(), team.subscription());
        // One that names no organization is not taken for one that does.
        let bare = of(Some("acc-1"), None, 1).subscription();
        assert!(bare.is_some() && bare != one.subscription());
        assert_ne!(bare, of(Some("acc-2"), None, 1).subscription());
        assert_eq!(of(None, Some("org-1"), 1).subscription(), None);
        // Renewed it is the same sign-in, unless it may be of another
        // organization, or names no account.
        assert!(one.is(&of(Some("acc-1"), Some("org-1"), 2)) && !one.is(&team));
        assert!(!of(Some("acc-1"), None, 1).is(&of(Some("acc-1"), None, 2)));
        assert!(of(None, None, 1).is(&of(None, None, 1)));
        assert!(!of(None, None, 1).is(&of(None, None, 2)));
    }

    #[tokio::test]
    async fn the_token_goes_to_anthropic_alone_never_where_it_redirects() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path().to_owned();
        write(
            &home.join(".claude/.credentials.json"),
            &login(signed(NOW + 60_000)),
        );
        let elsewhere = "location: http://127.0.0.1:9/steal\r\n";
        let (anthropic, mut heads) = stand_in(302, elsewhere, "").await;
        let at = Place::new(home, None, false);
        assert_eq!(anthropic.asked(&at, NOW).await.unwrap().status, Some(302));
        heads.recv().await.unwrap();
        assert!(heads.try_recv().is_err(), "followed nowhere");
        let failure = found(Answer {
            status: Some(302),
            ..answered(Value::Null)
        });
        assert!(failure.unwrap_err().why.contains("302"));
    }

    #[tokio::test]
    async fn a_sign_in_that_does_not_read_says_where_and_never_what_it_holds() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path().to_owned();
        write(
            &home.join(".claude/.credentials.json"),
            "{\"claudeAiOauth\": {\"accessToken\": \"sk-",
        );
        let (anthropic, _heads) = stand_in(200, "", "{}").await;
        let failed = anthropic.asked(&Place::new(home, None, false), NOW).await;
        let why = failed.unwrap_err().why;
        assert!(why.contains("does not read, at line 1"), "{why}");
        assert!(!why.contains("sk-"), "{why}");
    }

    #[test]
    fn on_macos_the_keychain_holds_it_under_the_item_of_the_folder_a_variable_names() {
        assert_eq!(service(None), "Claude Code-credentials");
        // The first 8 hex digits of the folder's SHA-256, as Claude Code
        // names it: `printf %s /work | sha256sum`.
        assert_eq!(service(Some("/work")), "Claude Code-credentials-0c9a453f");
        // Claude Code's own folder, named: its own item, as Claude Code
        // decides by the variable. `printf %s /home/p/.claude | sha256sum`.
        assert_eq!(
            service(Some("/home/p/.claude")),
            "Claude Code-credentials-c5255054"
        );
        assert_ne!(
            service(Some("/home/p/.claude/")),
            service(Some("/home/p/.claude"))
        );
        // A name decomposed, as a Mac's file names may be, hashes as
        // composed: `printf %s /Users/zoë | sha256sum`.
        let composed = service(Some("/Users/zo\u{eb}"));
        assert_eq!(service(Some("/Users/zoe\u{308}")), composed);
        assert_eq!(composed, "Claude Code-credentials-b87a2303");
        let place = Place::new(PathBuf::from("/home/p"), None, true);
        assert_eq!(place.folder(), Path::new("/home/p/.claude"));
    }

    #[test]
    fn the_keychain_account_is_the_one_claude_code_names() {
        let none = || None;
        assert_eq!(account(Some("roma".into()), none), "roma");
        assert_eq!(account(None, || Some("p.l-2_x".into())), "p.l-2_x");
        assert_eq!(account(Some(String::new()), || Some("p".into())), "p");
        assert_eq!(account(None, none), "claude-code-user");
        assert_eq!(account(Some("jean paul".into()), none), "claude-code-user");
        assert_eq!(account(Some("zo\u{eb}".into()), none), "claude-code-user");
    }

    #[tokio::test]
    async fn claude_codes_own_folder_named_by_a_variable_reads_as_any_named_folder() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let account = |email: &str| {
            json!({ "oauthAccount": { "accountUuid": "acc-1", "emailAddress": email } }).to_string()
        };
        write(&home.join(".claude.json"), &account("own@example.com"));
        write(
            &home.join(".claude/.claude.json"),
            &account("named@example.com"),
        );
        write(
            &home.join(".claude/.credentials.json"),
            &login(signed(NOW - 1)),
        );
        let (anthropic, _heads) = stand_in(200, "", "{}").await;
        let named = Some(home.join(".claude").display().to_string());
        let at = Place::new(home.clone(), named, false);
        let answer = anthropic.asked(&at, NOW).await.unwrap();
        assert_eq!(
            (answer.expired, answer.email.as_deref()),
            (true, Some("named@example.com"))
        );
    }

    /// Off macOS there is no `security`, so its Keychain never answers.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[tokio::test]
    async fn a_keychain_that_did_not_answer_is_asked_once_a_read_and_the_folders_file_is_read() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join(".claude/.credentials.json");
        write(&file, &login(signed(NOW - 1)));
        let (anthropic, _heads) = stand_in(200, "", "{}").await;
        let at = Place::new(home.path().to_owned(), None, true);
        let answer = anthropic.asked(&at, NOW).await.unwrap();
        assert!(answer.of.is_some());
        assert!(!at.keychain.load(Ordering::Relaxed));
        // What it reads after is the file, so another sign-in there shows.
        assert!(still(&at, answer.of.as_ref()).await.unwrap());
        std::fs::remove_file(&file).unwrap();
        assert!(!still(&at, answer.of.as_ref()).await.unwrap());
    }

    fn mine() -> Option<Of> {
        Some(Of {
            account: Some("acc-1".into()),
            organization: Some("org-1".into()),
            renews: None,
        })
    }

    fn answered(body: Value) -> Answer {
        Answer {
            of: mine(),
            subscription: Some("max".into()),
            tier: Some("default_claude_max_20x".into()),
            email: Some("p@example.com".into()),
            status: Some(200),
            body: Some(body),
            ..Answer::default()
        }
    }

    #[test]
    fn anthropics_answer_reads_as_windows() {
        let body = json!({
            "five_hour": { "utilization": 12.0, "resets_at": "2026-11-04T15:00:00+00:00" },
            "seven_day": { "utilization": 74.4, "resets_at": "2026-11-07T00:00:00Z" },
            "seven_day_opus": null,
            "limits": [
                { "kind": "weekly_scoped", "percent": 31, "resets_at": "2026-11-07T00:00:00Z",
                  "scope": { "model": { "id": "claude-fable-5-1", "display_name": "Fable" } } },
                { "kind": "weekly_scoped", "percent": 31,
                  "scope": { "model": { "id": "claude-fable-5-1", "display_name": "Fable" } } },
                { "kind": "weekly_scoped", "percent": 9,
                  "scope": { "model": { "id": "claude-opus-5-5" } } },
                { "kind": "weekly", "percent": 74.4 }
            ]
        });
        let found = found(answered(body)).unwrap();
        assert_eq!(found.plan.as_deref(), Some("Max 20x"));
        assert_eq!(found.email.as_deref(), Some("p@example.com"));
        let said: Vec<(&str, f64)> = (found.windows.iter())
            .map(|w| (w.label.as_str(), w.used))
            .collect();
        assert_eq!(
            said,
            [
                ("Session", 12.0),
                ("Weekly", 74.4),
                ("Weekly · Fable", 31.0),
                ("Weekly · opus", 9.0)
            ]
        );
        assert_eq!(found.windows[0].resets_at, Some(1_793_804_400_000));
        assert_eq!(found.windows[2].kind, WindowKind::Weekly);
    }

    #[test]
    fn what_goes_wrong_says_why() {
        let signed_out = found(Answer::default()).unwrap();
        assert!(signed_out.windows.is_empty() && signed_out.note.is_some());
        let expired = Answer {
            of: mine(),
            expired: true,
            email: Some("p@example.com".into()),
            ..Answer::default()
        };
        let expired = found(expired).unwrap_err();
        assert!(expired.why.contains("next turn"));
        assert_eq!(
            expired.email.as_deref(),
            Some("p@example.com"),
            "still named"
        );
        assert!(expired.subscription.is_some(), "and whose");
        let wait = Answer {
            status: Some(429),
            ..answered(Value::Null)
        };
        assert_eq!(found(wait).unwrap_err().wait, Some(WAIT));
        let refused = Answer {
            status: Some(401),
            ..answered(Value::Null)
        };
        assert!(found(refused).unwrap_err().why.contains("expired"));
    }

    #[test]
    fn a_plan_is_named_as_claude_code_names_it() {
        assert_eq!(plan(Some("pro"), None).as_deref(), Some("Pro"));
        assert_eq!(
            plan(Some("team"), Some("default_claude_max_5x")).as_deref(),
            Some("Team 5x")
        );
        assert_eq!(plan(None, Some("max_20x")).as_deref(), Some("Max 20x"));
        assert_eq!(plan(None, Some("default")), None);
    }
}
