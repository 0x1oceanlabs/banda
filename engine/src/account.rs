//! `banda account` and `banda secret`: filters over the machine's Accounts
//! (ADR 0108, decision 3). stdout holds only the result, one JSON value a
//! line; a refusal goes to stderr as `{"error": …}`, as `said.rs` says every
//! one. A list is a stream narrowed by flags, and a command that takes
//! an ID takes `-` for the IDs on stdin, one a line, as bare IDs or as the
//! list's own lines. A key travels only on a pipe: in on stdin, out only
//! from `secret get`. `banda harness setup` is the same kind: a Harness's
//! setup followed to its end (ADR 0140, decision 2).

use crate::Failure;
use crate::client::Client;
use crate::places::Places;
use banda_harnesses::accounts::AccountList;
use banda_harnesses::model::{AccountKind, HarnessView};
use banda_kernel::CommandId;
use banda_kernel::api::EngineFrame;
use banda_kernel::{Code, Refusal};
use clap::{Subcommand, ValueEnum};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum AccountCommand {
    /// The machine's Accounts, one JSON object a line, each with its
    /// `role` (`default` or `fallback`) when it has one.
    List {
        /// Only the accounts of this Harness, as `claude` or `codex`.
        #[arg(long)]
        of: Option<String>,
        /// Only those of this kind: subscription, api or gateway.
        #[arg(long, value_parser = kind)]
        kind: Option<AccountKind>,
        /// Only those offered for new Threads.
        #[arg(long, conflicts_with = "disabled")]
        enabled: bool,
        /// Only those not offered.
        #[arg(long)]
        disabled: bool,
        /// Only the one with this role.
        #[arg(long)]
        role: Option<Role>,
        /// Print only this field of each, as it is: `--field id` for IDs
        /// to pipe on.
        #[arg(long)]
        field: Option<String>,
    },
    /// Find existing profile folders, including Omarchy's, one JSON object
    /// a line. Does not read credentials.
    Discover,
    /// Who each Account is signed in as and when its sign-in ends, one
    /// JSON object a line: read from the Harness's own files, with no
    /// network. `ends` is in ms since the epoch. No credential is printed.
    SignIns,
    /// Create an Account with a private folder of its own, ready for sign-in.
    Add {
        harness: String,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
    },
    /// Add an Account that reaches its models through a gateway at `url`,
    /// as OpenRouter: its key is read from stdin into the keyring.
    Gateway {
        harness: String,
        #[arg(long)]
        id: String,
        #[arg(long)]
        url: String,
        #[arg(long)]
        name: Option<String>,
    },
    /// Sign a Codex Account in with an OpenAI API key, read from stdin.
    /// Codex keeps it; Banda does not.
    ApiKey { id: String },
    /// Connect an existing profile on the engine's machine, without copying credentials.
    Connect {
        harness: String,
        #[arg(long)]
        id: String,
        #[arg(long)]
        folder: PathBuf,
        #[arg(long)]
        name: Option<String>,
    },
    /// Ask the Harness whether this Account is signed in. Returns no
    /// credentials. `-` reads the IDs from stdin.
    Status { id: String },
    /// Keep the login this Account's folder holds now as the one it was
    /// signed in as, after `sign-ins` said another (`was`). `-` reads the
    /// IDs from stdin.
    Keep { id: String },
    /// Sign in, as one process: it prints `{"login", "harness"}`, then
    /// each `{"output"}` the sign-in prints, then `{"done", "succeeded"}`,
    /// and exits 0 once signed in. Each line on stdin goes to the sign-in,
    /// as a confirmation code. The Person completes the browser step; the
    /// engine finishes the sign-in even if this stops.
    Login {
        id: String,
        #[arg(long)]
        way: Option<String>,
    },
    /// Read sign-in progress and terminal output as JSON.
    LoginStatus { login: String },
    /// Send one line to the sign-in terminal (for example a confirmation code).
    LoginInput { login: String, text: String },
    /// Cancel a running sign-in.
    LoginCancel { login: String },
    /// Let go of an ended sign-in's report; the engine read the Account
    /// again as it ended. Use account status to confirm the identity.
    LoginFinish { login: String },
    /// Remove an Account; its Threads move to the default after their
    /// Turn. `-` reads the IDs from stdin.
    Remove { id: String },
    /// Change the display name; the ID stays.
    Rename { id: String, name: String },
    /// Offer the Account for new Threads. `-` reads the IDs from stdin.
    Enable { id: String },
    /// Stop offering the Account for new Threads. Running Turns continue.
    /// `-` reads the IDs from stdin.
    Disable { id: String },
    /// Choose the default for new Threads.
    Default { id: String },
    /// Choose the fallback for new Threads; without an ID, clear it.
    Fallback { id: Option<String> },
}

#[derive(Subcommand)]
pub enum HarnessCommand {
    /// Set a Harness up, as one process: Git, its CLI, then the sign-in.
    /// It prints the steps as `{"steps", "running", "ready"}` each time
    /// one changes and each `{"output"}` the step that runs prints, and
    /// exits 0 once a Thread can start on it. Each line on stdin goes to
    /// the sign-in, as a confirmation code. The Person completes the
    /// browser step; the engine goes on with the setup even if this stops.
    Setup { id: String },
}

/// A role a new Thread gives an account.
#[derive(Clone, Copy, PartialEq, ValueEnum)]
pub enum Role {
    Default,
    Fallback,
}

#[derive(Subcommand)]
pub enum SecretCommand {
    /// Print a gateway account's key, for its Harness: Claude Code's
    /// apiKeyHelper and Codex's auth command run it. Only the Person and
    /// that account's own Harness process get it.
    Get { account: String },
    /// Keep a new key for a gateway account, read from stdin. It may be a
    /// reference instead: op://… for 1Password, pass:<name> for pass.
    Set { account: String },
}

/// `banda secret`: the key printed as it is, or kept from stdin.
pub async fn secret(places: &Places, what: SecretCommand) -> Result<(), Failure> {
    let (method, account, key) = match what {
        SecretCommand::Get { account } => ("harnesses.secret", account, None),
        SecretCommand::Set { account } => ("harnesses.set_key", account, Some(read_key()?)),
    };
    let mut params = json!({ "harness": account });
    if let Some(key) = key {
        params["key"] = json!(key);
    }
    let mut client = Client::connect(places).await?;
    let answer = one(&mut client, method, params).await?;
    match answer.as_str() {
        // The key alone, for the Harness that asked.
        Some(key) => crate::say!("{key}"),
        None => print(&answer),
    }
    Ok(())
}

/// `banda account`: one method's answer, or a list as a stream.
pub async fn account(places: &Places, what: AccountCommand) -> Result<(), Failure> {
    let plan = plan(what)?;
    let mut client = Client::connect(places).await?;
    match plan {
        Plan::List { narrow, field } => {
            let answer = one(&mut client, "harnesses.accounts", json!({})).await?;
            let list: AccountList = serde_json::from_value(answer).map_err(Failure::broken)?;
            for (account, role) in roles(&list) {
                if !narrow.keeps(account, role) {
                    continue;
                }
                let mut line = serde_json::to_value(account).map_err(Failure::broken)?;
                if let Some(role) = role {
                    line["role"] = json!(role.name());
                }
                match &field {
                    Some(field) => crate::say!("{}", plain(&line[field])),
                    None => crate::say!("{line}"),
                }
            }
        }
        Plan::Lines(method) => {
            let found = one(&mut client, method, json!({})).await?;
            for line in found.as_array().into_iter().flatten() {
                crate::say!("{line}");
            }
        }
        Plan::One(method, params) => print(&one(&mut client, method, params).await?),
        Plan::Login(params) => {
            let status = one(&mut client, "harnesses.login_account", params).await?;
            return login(places, client, status).await;
        }
        Plan::Each(id, method, mut params) => {
            let ids = match id.as_str() {
                "-" => read_ids()?,
                _ => vec![id],
            };
            // Every ID is asked; a refusal of one is said and the rest go on,
            // the last said as the program ends.
            let mut refused = None;
            for id in ids {
                params["harness"] = json!(id);
                match one(&mut client, method, params.clone()).await {
                    Ok(answer) => print(&answer),
                    Err(Failure::Refused(refusal)) => {
                        if let Some(earlier) = refused.replace(refusal) {
                            crate::said::refused(&earlier);
                        }
                    }
                    Err(broken) => return Err(broken),
                }
            }
            if let Some(refusal) = refused {
                return Err(Failure::Refused(refusal));
            }
        }
    }
    Ok(())
}

/// What a command does: list, discover, call once, or call for each ID
/// with these params and its `harness`.
enum Plan {
    List {
        narrow: Narrow,
        field: Option<String>,
    },
    /// A method's list, one JSON object a line.
    Lines(&'static str),
    One(&'static str, Value),
    Login(Value),
    Each(String, &'static str, Value),
}

fn plan(what: AccountCommand) -> Result<Plan, Failure> {
    Ok(match what {
        AccountCommand::List {
            of,
            kind,
            enabled,
            disabled,
            role,
            field,
        } => Plan::List {
            narrow: Narrow {
                of,
                kind,
                offered: (enabled || disabled).then_some(enabled),
                role,
            },
            field,
        },
        AccountCommand::Discover => Plan::Lines("harnesses.account_profiles"),
        AccountCommand::SignIns => Plan::Lines("harnesses.sign_ins"),
        AccountCommand::Status { id } => Plan::Each(id, "harnesses.account_status", json!({})),
        AccountCommand::Remove { id } => Plan::Each(id, "harnesses.remove_account", json!({})),
        AccountCommand::Keep { id } => Plan::Each(id, "harnesses.keep_login", json!({})),
        AccountCommand::Enable { id } => {
            Plan::Each(id, "harnesses.update_account", json!({ "enabled": true }))
        }
        AccountCommand::Disable { id } => {
            Plan::Each(id, "harnesses.update_account", json!({ "enabled": false }))
        }
        AccountCommand::Gateway {
            harness,
            id,
            url,
            name,
        } => Plan::One(
            "harnesses.add_gateway",
            json!({ "harness": harness, "id": id, "url": url, "name": name, "key": read_key()? }),
        ),
        AccountCommand::ApiKey { id } => Plan::One(
            "harnesses.api_key",
            json!({ "harness": id, "key": read_key()? }),
        ),
        AccountCommand::Add { harness, id, name } => Plan::One(
            "harnesses.connect_account",
            json!({ "harness": harness, "id": id, "name": name }),
        ),
        AccountCommand::Connect {
            harness,
            id,
            folder,
            name,
        } => Plan::One(
            "harnesses.connect_account",
            json!({ "harness": harness, "id": id, "folder": folder, "name": name }),
        ),
        AccountCommand::Login { id, way } => Plan::Login(json!({ "harness": id, "way": way })),
        AccountCommand::LoginStatus { login } => {
            Plan::One("harnesses.login_status", json!({ "login": login }))
        }
        AccountCommand::LoginInput { login, text } => Plan::One(
            "harnesses.login_input",
            json!({ "login": login, "text": format!("{text}\n") }),
        ),
        AccountCommand::LoginCancel { login } => {
            Plan::One("harnesses.login_cancel", json!({ "login": login }))
        }
        AccountCommand::LoginFinish { login } => {
            Plan::One("harnesses.login_finish", json!({ "login": login }))
        }
        AccountCommand::Rename { id, name } => Plan::One(
            "harnesses.update_account",
            json!({ "harness": id, "name": name }),
        ),
        AccountCommand::Default { id } => Plan::One(
            "harnesses.set_start",
            json!({ "role": "account", "harness": id }),
        ),
        AccountCommand::Fallback { id } => Plan::One(
            "harnesses.set_start",
            json!({ "role": "fallback", "harness": id }),
        ),
    })
}

/// `banda harness`: a Harness's setup, started and followed to its end:
/// its steps on stdout, stdin's lines its sign-in's input, its end the
/// exit code.
pub async fn harness(places: &Places, what: HarnessCommand) -> Result<(), Failure> {
    let HarnessCommand::Setup { id } = what;
    let params = json!({ "harness": id });
    let mut client = Client::connect(places).await?;
    match one(&mut client, "harnesses.setup_start", params.clone()).await {
        // One that runs already, as the window started it, is followed.
        Err(Failure::Refused(refusal)) if refusal.code == Code::Conflict => {}
        started => drop(started?),
    }
    let (login, typed) = tokio::sync::watch::channel(None);
    let typing = tokio::spawn(type_into(places.clone(), typed));
    let ended = setup(&mut client, params, &login).await;
    typing.abort();
    let setup = ended?;
    if setup["ready"] == true {
        return Ok(());
    }
    // Why, as the step that failed says it.
    let steps = setup["steps"].as_array().into_iter().flatten();
    let why = steps.filter_map(|step| step["note"].as_str()).next_back();
    let name = plain(&setup["name"]);
    Err(Failure::Refused(Refusal::conflict(match why {
        Some(why) => format!("The setup ended, and {name} is not ready. {why}"),
        None => format!("The setup ended, and {name} is not ready."),
    })))
}

/// What of `printed` came after `seen`, the last of what a step printed
/// before: all of it past where `seen` ends in it, as the oldest is cut
/// once it is long.
fn unseen<'a>(seen: &str, printed: &'a str) -> &'a str {
    let overlap = (seen.char_indices().map(|(at, _)| &seen[at..]))
        .find(|end| printed.starts_with(end))
        .map_or(0, str::len);
    &printed[overlap..]
}

/// Prints the setup `params` names as it changes, till it runs no more:
/// the setup as it ended. `login` is told the sign-in that waits for a
/// code.
async fn setup(
    client: &mut Client,
    params: Value,
    login: &tokio::sync::watch::Sender<Option<String>>,
) -> Result<Value, Failure> {
    let watch = client.stream_with("harnesses.setup_watch", params).await?;
    let (mut steps, mut output) = (Value::Null, String::new());
    // The step that prints, and whether it printed yet: until it does,
    // the output is still the step's before it, and then it is all new.
    let (mut prints, mut printed_yet) = (None, true);
    loop {
        match client.heard().await? {
            EngineFrame::Piece { stream, mut data } if stream == watch => {
                let printed = plain(&data["output"]);
                let going = (data["steps"].as_array().into_iter().flatten())
                    .find(|step| step["state"] == "running" || step["state"] == "asks")
                    .map(|step| plain(&step["id"]));
                if going.is_some() && going != prints {
                    (prints, printed_yet) = (going, false);
                }
                let new = match printed_yet {
                    true => unseen(&output, &printed),
                    false if printed == output => "",
                    false => &printed,
                };
                printed_yet |= !new.is_empty();
                let now = json!({
                    "steps": data["steps"],
                    "running": data["running"],
                    "ready": data["ready"],
                });
                if now != steps {
                    crate::say!("{now}");
                    steps = now;
                }
                if !new.is_empty() {
                    crate::say!("{}", json!({ "output": new }));
                }
                login.send_if_modified(|waits| {
                    let asks = data["login"].as_str().map(str::to_owned);
                    let changed = *waits != asks;
                    *waits = asks;
                    changed
                });
                if data["running"] != true {
                    return Ok(data.take());
                }
                output = printed;
            }
            EngineFrame::Result {
                id,
                error: Some(refusal),
                ..
            } if id == watch => return Err(Failure::Refused(refusal)),
            EngineFrame::Ended { stream } if stream == watch => {
                return Err(Failure::broken("The engine stopped telling of the setup."));
            }
            _ => {}
        }
    }
}

/// A sign-in the engine started, followed to its end: its events on
/// stdout, stdin's lines its input, its end the exit code (ADR 0108,
/// decisions 3 and 5).
async fn login(places: &Places, mut client: Client, status: Value) -> Result<(), Failure> {
    let login = plain(&status["login"]);
    crate::say!(
        "{}",
        json!({ "login": login, "harness": status["harness"] })
    );
    let (_waits, typed) = tokio::sync::watch::channel(Some(login.clone()));
    let typing = tokio::spawn(type_into(places.clone(), typed));
    let watched = watch(&mut client, &login).await;
    typing.abort();
    let signed_in = watched?;
    crate::say!("{}", json!({ "done": true, "succeeded": signed_in }));
    match signed_in {
        true => Ok(()),
        false => Err(Failure::Refused(Refusal::conflict(
            "The sign-in ended without signing in.",
        ))),
    }
}

/// Each line on stdin, sent to the sign-in `login` names while it names
/// one, on a connection of its own, made once a line comes.
async fn type_into(places: Places, login: tokio::sync::watch::Receiver<Option<String>>) {
    use tokio::io::AsyncBufReadExt;
    let mut lines = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    let mut input = None;
    while let Ok(Some(line)) = lines.next_line().await {
        // A line typed while no sign-in waits is no code of its.
        let Some(login) = login.borrow().clone() else {
            continue;
        };
        let client = match &mut input {
            Some(client) => client,
            None => match Client::connect(&places).await {
                Ok(client) => input.insert(client),
                Err(failure) => return crate::said::aside(failure.words()),
            },
        };
        let text = format!("{line}\n");
        let sent = one(
            client,
            "harnesses.login_input",
            json!({ "login": login, "text": text }),
        );
        if let Err(Failure::Refused(refusal)) = sent.await {
            crate::said::refused(&refusal);
        }
    }
}

/// Prints what the sign-in `login` prints, as it comes, till it is done:
/// whether it signed in.
async fn watch(client: &mut Client, login: &str) -> Result<bool, Failure> {
    let params = json!({ "login": login });
    let watch = client.stream_with("harnesses.login_watch", params).await?;
    let mut seen = 0;
    loop {
        match client.heard().await? {
            EngineFrame::Piece { stream, data } if stream == watch => {
                let output = plain(&data["output"]);
                let written = data["written"].as_u64().unwrap_or_default();
                // The last of it this has not printed: all that is left
                // once the oldest is cut.
                let unseen = usize::try_from(written - seen).unwrap_or(usize::MAX);
                let new = &output[output.len().saturating_sub(unseen)..];
                if !new.is_empty() {
                    crate::say!("{}", json!({ "output": new }));
                }
                seen = written;
                if data["done"] == true {
                    return Ok(data["succeeded"] == true);
                }
            }
            EngineFrame::Result {
                id,
                error: Some(refusal),
                ..
            } if id == watch => return Err(Failure::Refused(refusal)),
            EngineFrame::Ended { stream } if stream == watch => {
                return Err(Failure::broken(
                    "The engine stopped telling of the sign-in.",
                ));
            }
            _ => {}
        }
    }
}

/// `--kind`, as `AccountKind` names itself.
fn kind(name: &str) -> Result<AccountKind, String> {
    serde_json::from_value(json!(name)).map_err(|_| format!("{name} is no kind of account"))
}

/// What `list`'s flags keep.
struct Narrow {
    of: Option<String>,
    kind: Option<AccountKind>,
    offered: Option<bool>,
    role: Option<Role>,
}

impl Narrow {
    fn keeps(&self, account: &HarnessView, role: Option<Role>) -> bool {
        (self.of.as_ref()).is_none_or(|of| *of == account.harness)
            && (self.kind).is_none_or(|kind| kind == account.kind)
            && (self.offered).is_none_or(|on| on == account.enabled)
            && (self.role).is_none_or(|wanted| Some(wanted) == role)
    }
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::Default => "default",
            Role::Fallback => "fallback",
        }
    }
}

/// Each account of the answer, with the role the engine gave it.
fn roles(list: &AccountList) -> impl Iterator<Item = (&HarnessView, Option<Role>)> {
    list.accounts.iter().map(|account| {
        let is = |named: &Option<String>| named.as_deref() == Some(&*account.id);
        let role = if is(&list.default) {
            Some(Role::Default)
        } else if is(&list.fallback) {
            Some(Role::Fallback)
        } else {
            None
        };
        (account, role)
    })
}

/// A field as a line of text: a string as it is, else its JSON.
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The IDs on stdin, one a line: a bare ID, or a JSON object's `id`, as
/// `list` prints them.
fn read_ids() -> Result<Vec<String>, Failure> {
    use std::io::BufRead;
    let mut ids = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(Failure::broken)?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let id = match serde_json::from_str::<Value>(line) {
            Ok(Value::Object(mut object)) => match object.remove("id") {
                Some(Value::String(id)) => id,
                _ => {
                    return Err(Failure::Refused(Refusal::invalid(format!(
                        "A line on stdin has no \"id\": {line}"
                    ))));
                }
            },
            _ => line.to_owned(),
        };
        ids.push(id);
    }
    Ok(ids)
}

/// One call's answer.
async fn one(client: &mut Client, method: &str, params: Value) -> Result<Value, Failure> {
    client.call(method, None, CommandId::new(), params).await
}

/// An answer on its own line; nothing for one that says nothing.
fn print(answer: &Value) {
    if !answer.is_null() {
        crate::say!("{answer}");
    }
}

/// A key from stdin: its first line, typed unseen at a terminal.
fn read_key() -> Result<String, Failure> {
    use std::io::{BufRead, IsTerminal, Write};
    let stdin = std::io::stdin();
    let mut line = String::new();
    if stdin.is_terminal() {
        eprint!("Key: ");
        let _ = std::io::stderr().flush();
        read_unseen(&stdin, &mut line)
    } else {
        stdin.lock().read_line(&mut line)
    }
    .map_err(Failure::broken)?;
    let key = line.trim();
    if key.is_empty() {
        return Err(Failure::broken("No key was given on stdin."));
    }
    Ok(key.to_owned())
}

/// Reads a line typed at the terminal, with its echo off where it can be.
fn read_unseen(stdin: &std::io::Stdin, line: &mut String) -> std::io::Result<usize> {
    use std::io::BufRead;
    #[cfg(unix)]
    {
        use rustix::termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr};
        if let Ok(was) = tcgetattr(stdin) {
            let mut quiet = was.clone();
            quiet.local_modes.remove(LocalModes::ECHO);
            if tcsetattr(stdin, OptionalActions::Now, &quiet).is_ok() {
                let read = stdin.lock().read_line(line);
                let _ = tcsetattr(stdin, OptionalActions::Now, &was);
                eprintln!();
                return read;
            }
        }
    }
    stdin.lock().read_line(line)
}

#[cfg(test)]
mod tests {
    use super::unseen;

    #[test]
    fn only_what_a_step_printed_since_is_new() {
        assert_eq!(unseen("", "one\n"), "one\n");
        assert_eq!(unseen("one\n", "one\ntwo\n"), "two\n");
        assert_eq!(unseen("one\ntwo\n", "one\ntwo\n"), "");
        // Its oldest lines cut, as a long output's are.
        assert_eq!(unseen("one\ntwo\n", "two\nthree\n"), "three\n");
        // Nothing of it seen before: another step's.
        assert_eq!(unseen("one\n", "Sign in at…\n"), "Sign in at…\n");
        assert_eq!(unseen("я", "яя"), "я");
    }
}
