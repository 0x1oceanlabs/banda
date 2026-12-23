//! A machine of `hosts.toml` brought by this machine's own ssh
//! (`network.bring`, #3380): Banda found there and started where it may be,
//! this machine's window paired by the ssh login, and the host key that
//! machine said kept with its row in `brought.json`. From then on it is
//! held as any machine is (`holding.rs`), with ssh as its last road.
//!
//! Where ssh goes is the row's to say ([`crate::ssh::Row`]), never the
//! call's. Only the window of this machine asks, for its Person's gesture:
//! the method is `here`, with no pass, so no Agent and no other device
//! makes this machine start an ssh.
//!
//! - It asks first, which starts nothing (`banda status` there). An engine
//!   that stopped there as asked is started only where the Person's gesture
//!   says so (`start`); any other that does not run is started.
//! - The window is paired there by the login, which gives what the login
//!   already gives (ADR 0124, decision 6): the same device each time.
//! - A machine is believed about its own host key, as ssh reached it. But
//!   the window has one key at every door, so one that named another's host
//!   key could carry its hello on to that door: a key another row proved
//!   is refused.

use crate::by_row::Wanted;
use crate::files::{keep_json, read_or_none};
use crate::going::{At, Hello, Reach};
use crate::holding::Held;
use crate::ssh::{ANSWER, Here, Ran, Row, Signs};
use crate::{Machine, Paired, Seed, internal, tell_changed};
use banda_kernel::devices::{PROTOCOLS, Protocols, pick};
use banda_kernel::{Call, Code, DeviceId, Refusal, Stream, watching_as};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use ts_rs::TS;

mod whose;

/// The first wait after a machine ssh did not reach, before ssh is tried
/// again; each after doubles it, to [`SSH_MOST`].
pub(crate) const SSH_FIRST: Duration = Duration::from_secs(2);
/// The longest such wait.
const SSH_MOST: Duration = Duration::from_secs(60);
/// How long a machine ssh reached and Banda refused waits: what is wrong
/// there changes by a hand.
pub(crate) const REFUSED_WAITS: Duration = Duration::from_secs(10 * 60);

/// What `network.bring` is asked.
#[derive(Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "network/")]
pub struct Bring {
    /// The machine by its name in this machine's `hosts.toml`.
    pub(crate) name: String,
    /// The seed of the window's device key it goes by, as a hold's: held
    /// in memory alone.
    #[schemars(with = "String")]
    #[ts(type = "string")]
    pub(crate) seed: Seed,
    /// Whether its engine is started though it stopped there as asked: as
    /// the Person says, or this machine's Banda starts.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub(crate) start: bool,
    /// What a window from before this method kept of it, so it is not
    /// asked for by ssh again where its door answers.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) was: Option<Was>,
}

/// What a window kept of a machine of `hosts.toml` itself.
#[derive(Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "network/")]
pub struct Was {
    /// The host key it proved.
    host_key: String,
    /// The device the window is there.
    device: DeviceId,
}

/// Why ssh brought no machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Not {
    /// Its engine stopped there as asked, and this go may not start it.
    Stopped,
    /// What it is or says there, which asking again does not change.
    Refused(String),
    /// No `banda` is found there, which is refused so.
    NoBanda(String),
    /// It may pass.
    Away(String),
    /// What was asked did not end in time, which may pass.
    Late(String),
}

impl Not {
    /// Its words, the Person's.
    pub(crate) fn why(&self) -> String {
        match self {
            Not::Stopped => "its Banda was stopped there".to_owned(),
            Not::Refused(why) | Not::NoBanda(why) | Not::Away(why) | Not::Late(why) => why.clone(),
        }
    }

    /// Where it leaves the window there.
    pub(crate) fn held(&self) -> Held {
        let why = self.why();
        match self {
            Not::Stopped => Held {
                stopped: true,
                ..Held::of(Reach::Away { why })
            },
            Not::Refused(_) | Not::NoBanda(_) => Held::of(Reach::Refused {
                code: Code::Forbidden,
                why,
            }),
            Not::Away(_) | Not::Late(_) => Held::of(Reach::Away { why }),
        }
    }
}

/// How long ssh waits before it goes again.
pub(crate) struct Waits(Duration);

impl Default for Waits {
    fn default() -> Self {
        Waits(SSH_FIRST)
    }
}

impl Waits {
    /// The wait after a go that may pass, the next one longer.
    pub(crate) fn next(&mut self) -> Duration {
        let wait = self.0;
        self.0 = (wait * 2).min(SSH_MOST);
        wait
    }

    /// The wait after `not`; none where only the Person has it go again.
    pub(crate) fn after(&mut self, not: &Not) -> Option<Duration> {
        match not {
            Not::Stopped => None,
            Not::Refused(_) | Not::NoBanda(_) => Some(REFUSED_WAITS),
            Not::Away(_) | Not::Late(_) => Some(self.next()),
        }
    }
}

/// A row of `hosts.toml` and the machine its ssh reached.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Brought {
    /// The row's name, and where its ssh went: a row that goes elsewhere
    /// now is another machine's.
    pub(crate) name: String,
    ssh: String,
    /// The window's device key, public, that was paired there.
    pub(crate) key: String,
    /// The host key its Banda said over ssh.
    pub(crate) host_key: String,
    /// The device this machine's window is there.
    pub(crate) device: DeviceId,
}

impl Brought {
    /// The machine it is, by no road of its own.
    pub(crate) fn machine(&self) -> Machine {
        Machine {
            name: self.name.clone(),
            host_key: self.host_key.clone(),
            door: None,
            relay: None,
            device: self.device,
        }
    }
}

/// The rows brought, as `file` keeps them.
pub(crate) fn read(file: &Path) -> Vec<Brought> {
    read_or_none(file)
}

/// What `banda status` says there, of which this reads these: an engine
/// older or newer may say less or more.
#[derive(Deserialize)]
pub(crate) struct Status {
    pub(crate) running: bool,
    #[serde(default)]
    protocol: Option<u32>,
    #[serde(default)]
    protocols: Option<Protocols>,
    #[serde(default)]
    pub(crate) version: Option<String>,
    #[serde(default)]
    pub(crate) build: Option<String>,
    /// The system it runs and its own name and icon, read by hand
    /// (`trying.rs`), so an odd one leaves the rest.
    #[serde(default)]
    pub(crate) system: serde_json::Value,
    #[serde(default)]
    pub(crate) named: serde_json::Value,
    #[serde(default)]
    door: Option<u16>,
    #[serde(default)]
    host_key: Option<String>,
    /// With none running: whether it stopped as asked; none from a Banda
    /// older than the word.
    #[serde(default)]
    stopped: Option<bool>,
}

impl Status {
    /// Why this Banda does not speak with that one; none where it does.
    pub(crate) fn unspoken(&self) -> Option<String> {
        let spoken = self.protocol.unwrap_or(0);
        let theirs = self.protocols.unwrap_or(Protocols {
            min: spoken,
            max: spoken,
        });
        pick(theirs, None).err()?;
        let Protocols { min, max } = theirs;
        let version = (self.version.as_deref()).map(|version| format!(" ({version})"));
        let older = match max < PROTOCOLS.min {
            true => format!("Banda there{}", version.unwrap_or_default()),
            false => "this window's Banda".to_owned(),
        };
        Some(format!(
            "the engine there speaks protocols {min} to {max}, this window {} to {}: update {older}",
            PROTOCOLS.min, PROTOCOLS.max
        ))
    }
}

/// What `banda` prints as it refuses.
#[derive(Deserialize)]
struct Refused {
    error: Refusal,
}

/// What `banda devices add` prints.
#[derive(Deserialize)]
struct Added {
    ok: AddedDevice,
}

#[derive(Deserialize)]
struct AddedDevice {
    id: DeviceId,
}

/// What a command there came to by itself.
pub(crate) struct There {
    pub(crate) lines: Vec<String>,
    pub(crate) errors: Vec<String>,
    pub(crate) code: i32,
}

impl There {
    fn first(&self) -> &str {
        self.lines.first().map_or("", String::as_str)
    }
}

/// Banda's words for a line from `banda` there that is not Banda's.
pub(crate) const UNEXPECTED: &str = "banda there said something unexpected";

impl Row {
    /// What `command` came to there ([`Row::ran`]): what it printed, what it
    /// said on its stderr and the code it ended with; or why none of it is
    /// that command's own: ssh did not get through, or there is no `banda`
    /// to run.
    pub(crate) async fn comes(
        &self,
        here: &Here,
        command: &str,
        within: Duration,
        signs: &Signs,
        prints: &(dyn Fn(&str) + Sync),
    ) -> Result<There, Not> {
        let ran = self.ran(here, command, within, signs, prints).await;
        let ssh = self.ssh();
        let Ran::Ended {
            lines,
            errors,
            code,
        } = ran.map_err(Not::Away)?
        else {
            return Err(Not::Late(format!("{ssh} did not answer in time")));
        };
        match code {
            None => Err(Not::Away(format!("ssh to {ssh} was killed"))),
            Some(255) => Err(Not::Away(format!("ssh could not reach {ssh}"))),
            // What a shell ends with where it finds no program.
            Some(127) => Err(Not::NoBanda(match self.banda() {
                None => format!("no {} found there; set banda in hosts.toml", here.own.name),
                Some(banda) => format!("no {banda} there; check banda in hosts.toml"),
            })),
            Some(code) => Ok(There {
                lines,
                errors,
                code,
            }),
        }
    }

    /// Its own refusal, where `said` is one, for the log its words, and the
    /// Person's for what it comes to.
    pub(crate) fn refusal(&self, said: &There) -> Option<(Code, String)> {
        let Refused { error } = serde_json::from_str(said.first()).ok()?;
        let words = crate::ssh::plain(&error.message);
        tracing::warn!(machine = self.name(), "its banda refused: {words}");
        let why = match &error.code {
            Code::Protocol => "Banda there is of another build, which does not speak this one's \
                               protocol"
                .to_owned(),
            code => format!("banda there refused ({code})"),
        };
        Some((error.code, why))
    }

    /// What `banda <words>` said there in its first line, read as `T`; or
    /// why it said none.
    async fn says<T: DeserializeOwned>(
        &self,
        here: &Here,
        words: &str,
        signs: &Signs,
    ) -> Result<T, Not> {
        (self.answers(here, words, signs).await).map_err(|(not, _)| not)
    }

    /// [`Row::says`], and the code of what banda there refused it with.
    async fn answers<T: DeserializeOwned>(
        &self,
        here: &Here,
        words: &str,
        signs: &Signs,
    ) -> Result<T, (Not, Option<Code>)> {
        let command = self.command(here, words);
        let said = (self.comes(here, &command, ANSWER, signs, &|_| {}).await)
            .map_err(|not| (not, None))?;
        match said.code {
            0 => {
                if let Ok(said) = serde_json::from_str(said.first()) {
                    return Ok(said);
                }
            }
            // What `banda start` ends with where it could start none, as
            // on a Mac with nobody logged in at its screen.
            2 if words == "start" => {
                return Err((
                    Not::Away(format!(
                        "{} could not start there, or nobody is logged in there",
                        here.own.name
                    )),
                    None,
                ));
            }
            _ => {}
        }
        Err(match self.refusal(&said) {
            Some((code, why)) => (Not::Refused(why), Some(code)),
            None => (Not::Away(UNEXPECTED.to_owned()), None),
        })
    }

    /// How its Banda runs there, started where it may be: the host key it
    /// says and the port of its door.
    async fn runs(&self, here: &Here, start: bool, signs: &Signs) -> Result<(String, u16), Not> {
        let asks: &[&str] = if start {
            &["start"]
        } else {
            &["status", "start"]
        };
        let mut found: Option<Status> = None;
        for words in asks {
            let status: Status = self.says(here, words, signs).await?;
            let stays = !status.running && *words == "status" && status.stopped != Some(false);
            if stays {
                return Err(Not::Stopped);
            }
            let running = status.running;
            found = Some(status);
            if running {
                break;
            }
        }
        let Some(status) = found.filter(|status| status.running) else {
            return Err(Not::Away(format!("{} did not start there", here.own.name)));
        };
        if let Some(why) = status.unspoken() {
            return Err(Not::Refused(why));
        }
        match (status.host_key, status.door) {
            (Some(host_key), Some(door)) if door > 0 && crate::host_key_fits(&host_key).is_ok() => {
                Ok((host_key, door))
            }
            _ => Err(Not::Refused(format!(
                "{} there is older than its door; update it there",
                here.own.name
            ))),
        }
    }

    /// Pairs the window of the public key `key` there, by the ssh login,
    /// or the `banda` CLI where `cli`, from no page, as `banda --host`
    /// comes: the device it is there.
    async fn pairs(
        &self,
        here: &Here,
        key: &str,
        cli: bool,
        signs: &Signs,
    ) -> Result<DeviceId, Not> {
        // Its name there holds nothing the shell reads, in double quotes.
        let (name, origin) = match cli {
            true => (crate::ssh::cli_name(&here.name), None),
            false => (own_name(&here.name), Some(banda_kernel::api::APP_ORIGIN)),
        };
        let kind = |word: fn(&str) -> String| match origin {
            None => "cli".to_owned(),
            Some(at) => format!("desktop --origin {}", word(at)),
        };
        let words = format!(
            "devices add --key {key} --name \"{name}\" --kind {}",
            kind(str::to_owned)
        );
        match self.answers::<Added>(here, &words, signs).await {
            Ok(added) => Ok(added.ok.id),
            // A device removed there is added back by the Person alone
            // (#4646). banda there says which of the two it is, in words
            // that are not passed on.
            Err((_, Some(Code::Conflict))) => {
                let (there, this) = (self.name(), if cli { "banda" } else { "window" });
                let shell = crate::ssh::for_shell;
                Err(Not::Refused(format!(
                    "{there} did not pair this {this}. Either it was removed there, or its key is \
                     paired there as another kind of device. To let it in again, run on {there}: \
                     banda devices add --key {key} --name {} --kind {} --again",
                    shell(&name),
                    kind(shell),
                )))
            }
            Err((not, _)) => {
                tracing::warn!(machine = self.name(), ?not, "it did not pair this device");
                Err(Not::Away("it did not pair this device".to_owned()))
            }
        }
    }
}

/// What this device is called there.
fn own_name(name: &str) -> String {
    match crate::ssh::name_there(name, 64) {
        none if none.is_empty() => "This device".to_owned(),
        name => name,
    }
}

/// Why a machine that says another's host key is refused.
const ANOTHER_S: &str = "it says the host key that another machine proved";

/// Row `name` as `hosts.toml` has it now. One that does not read may be
/// half written: it is read again soon.
pub(crate) fn row_of(here: &Here, name: &str) -> Result<Row, Not> {
    let rows = crate::ssh::rows(&here.config).map_err(|no| Not::Away(no.message))?;
    Row::among(rows, name).map_err(|no| Not::Refused(no.message))
}

impl Paired {
    /// Takes what this machine starts an ssh of its own with, for the
    /// window's machines.
    pub fn by_ssh(&self, here: Here) {
        let _ = self.0.here.set(here);
        // Whoever hears the machines hears their rows from now on.
        self.rows_read();
    }

    /// Asks the machine of row `name` how its Banda runs, starts it where
    /// it may be (`start` where it stopped there as asked too), and pairs
    /// the window of `seed` there, unless that is kept already and not
    /// asked anew (`pairs`). The row, what is kept of it, and the port of
    /// its door there.
    pub(crate) async fn brings(
        &self,
        name: &str,
        seed: &Seed,
        start: bool,
        pairs: bool,
        signs: &Signs,
    ) -> Result<(Row, Brought, u16), Not> {
        let here = self.ssh_here()?;
        let row = row_of(here, name)?;
        if let Some(why) = row.forwards().await {
            return Err(Not::Refused(why));
        }
        let (host_key, port) = row.runs(here, start, signs).await?;
        let other = self.proved_by_another(here, name, &host_key);
        if let Some(other) = other.map_err(|no| Not::Away(no.message))? {
            tracing::warn!(
                machine = name,
                other,
                "it says the host key that another machine proved, and is not reached"
            );
            return Err(Not::Refused(ANOTHER_S.to_owned()));
        }
        let was = (self.brought(name, seed)).filter(|was| !pairs && was.host_key == host_key);
        let brought = match was {
            Some(was) => {
                self.heard_again(&was);
                was
            }
            None => self.pairs_there(here, &row, host_key, seed, signs).await?,
        };
        Ok((row, brought, port))
    }

    /// Pairs the window of `seed` at the machine of `row`, whose Banda says
    /// `host_key`, and keeps that.
    pub(crate) async fn pairs_there(
        &self,
        here: &Here,
        row: &Row,
        host_key: String,
        seed: &Seed,
        signs: &Signs,
    ) -> Result<Brought, Not> {
        let key = seed.public_text();
        let brought = Brought {
            name: row.name().to_owned(),
            ssh: row.ssh().to_owned(),
            device: row
                .pairs(
                    here,
                    &key,
                    self.comes_as(seed) == crate::ComesAs::Cli,
                    signs,
                )
                .await?,
            key,
            host_key,
        };
        if self.keep_brought(here, &brought, true).is_err() {
            // Paired there already: the file may be only half saved now.
            tokio::time::sleep(crate::ssh::followed::SETTLE).await;
            (self.keep_brought(here, &brought, true)).map_err(|no| Not::Away(no.message))?;
        }
        self.heard_again(&brought);
        Ok(brought)
    }

    pub(crate) fn ssh_here(&self) -> Result<&Here, Not> {
        (self.0.here.get()).ok_or_else(|| Not::Away("this engine starts no ssh".to_owned()))
    }

    /// Rows still going where they went when brought, by the rows last told:
    /// a half-written file lets go of none, and brings back none it had let
    /// go of.
    pub(crate) fn brought_rows(&self) -> Vec<Brought> {
        let mut brought = self.0.brought.lock().unwrap().clone();
        if !brought.is_empty() {
            let rows = self.rows_read();
            brought.retain(|one| rows.iter().any(|row| one.came_by(row)));
        }
        brought
    }

    /// The row asked for by name, as it was brought for the window of
    /// `seed`. While `hosts.toml` does not read, keep its pairing.
    pub(crate) fn brought(&self, name: &str, seed: &Seed) -> Option<Brought> {
        let (here, key) = (self.0.here.get()?, seed.public_text());
        let one = {
            let brought = self.0.brought.lock().unwrap();
            (brought.iter())
                .find(|one| one.name == name && one.key == key)
                .cloned()?
        };
        if let Ok(rows) = crate::ssh::rows(&here.config) {
            let row = rows.iter().find(|row| row.name == name)?;
            if !one.came_by(row) {
                return None;
            }
        }
        Some(one)
    }

    /// The machine of `host_key` as a row of `hosts.toml` brought it for
    /// the window of `key`, by no road of its own: ssh is all it is
    /// reached by, until it says others.
    pub(crate) fn brought_as(&self, host_key: &str, key: &str) -> Option<Machine> {
        let brought = self.0.brought.lock().unwrap();
        let one = (brought.iter()).rfind(|one| one.host_key == host_key && one.key == key)?;
        Some(one.machine())
    }

    /// Keeps `now` in place of what its row brought that window before, and
    /// lets go of the rows `hosts.toml` has no more, where it reads. One not
    /// `heard` by ssh now, but remembered, is older than all there are.
    /// None is kept, nor let go of, where the file has no row of its name
    /// any more, or another row proved the key while it was paired; nor a
    /// key new to its row while the file does not read.
    fn keep_brought(&self, here: &Here, now: &Brought, heard: bool) -> Result<(), Refusal> {
        let rows = crate::ssh::rows(&here.config);
        let _changing = self.0.changing.lock().unwrap();
        let mut brought = self.0.brought.lock().unwrap().clone();
        if brought.contains(now) {
            return Ok(());
        }
        let rows = match rows {
            Ok(rows) => {
                if (self.another_of(&rows, &now.name, &now.host_key)?).is_some() {
                    return Err(Refusal::forbidden(ANOTHER_S));
                }
                Some(rows)
            }
            Err(unread) => {
                let own = |one: &Brought| {
                    one.name == now.name && one.ssh == now.ssh && one.host_key == now.host_key
                };
                if !brought.iter().any(own) {
                    return Err(unread);
                }
                None
            }
        };
        brought.retain(|one| {
            (one.name != now.name || one.key != now.key)
                && (rows.as_ref()).is_none_or(|rows| rows.iter().any(|row| row.name == one.name))
        });
        let at = if heard { brought.len() } else { 0 };
        brought.insert(at, now.clone());
        keep_json(&self.0.brought_file, &brought).map_err(internal)?;
        *self.0.brought.lock().unwrap() = brought;
        self.0.kept.send_modify(|kept| *kept += 1);
        Ok(())
    }

    /// What ssh heard again is its row's last word, where another device here
    /// heard another key by the same ssh since: in this run also where it
    /// cannot be written.
    fn heard_again(&self, was: &Brought) {
        let _changing = self.0.changing.lock().unwrap();
        let mut brought = self.0.brought.lock().unwrap().clone();
        // Its device may be another by now.
        let same = |one: &Brought| {
            one.name == was.name && one.key == was.key && one.host_key == was.host_key
        };
        let Some(at) = brought.iter().position(same) else {
            return;
        };
        let other = |one: &Brought| {
            one.name == was.name && one.ssh == was.ssh && one.host_key != was.host_key
        };
        if !brought[at..].iter().any(other) {
            return;
        }
        brought[at..].rotate_left(1);
        *self.0.brought.lock().unwrap() = brought.clone();
        self.0.kept.send_modify(|kept| *kept += 1);
        if let Err(error) = keep_json(&self.0.brought_file, &brought) {
            tracing::warn!(%error, "which machine ssh heard last was not kept");
        }
    }

    /// The rows that brought `now` go by its device from now on, no more
    /// by one ssh heard before a new pairing, in this run also where it
    /// cannot be written (#5166).
    pub(crate) fn brought_anew(&self, key: &str, now: &Machine) -> Result<(), Refusal> {
        let other = |one: &Brought| {
            one.key == key && one.host_key == now.host_key && one.device != now.device
        };
        if !self.0.brought.lock().unwrap().iter().any(other) {
            return Ok(());
        }
        let _changing = self.0.changing.lock().unwrap();
        let mut brought = self.0.brought.lock().unwrap().clone();
        for one in brought.iter_mut().filter(|one| other(one)) {
            one.device = now.device;
        }
        *self.0.brought.lock().unwrap() = brought.clone();
        self.0.kept.send_modify(|kept| *kept += 1);
        keep_json(&self.0.brought_file, &brought).map_err(internal)
    }

    /// Keeps `was`, which a window from before kept of row `name`, where
    /// nothing is kept of that row yet.
    fn adopts(&self, name: &str, seed: &Seed, was: Was) -> Result<(), Refusal> {
        crate::host_key_fits(&was.host_key)?;
        let key = seed.public_text();
        let kept = |one: &Brought| one.name == name && one.key == key;
        let (Some(here), false) = (
            self.0.here.get(),
            self.0.brought.lock().unwrap().iter().any(kept),
        ) else {
            return Ok(());
        };
        // As a key ssh hears: one another row proved is not this one's.
        if (self.proved_by_another(here, name, &was.host_key)?).is_some() {
            return Ok(());
        }
        let brought = Brought {
            name: name.to_owned(),
            ssh: Row::of(&here.config, name)?.ssh().to_owned(),
            key,
            host_key: was.host_key,
            device: was.device,
        };
        self.keep_brought(here, &brought, false)
    }

    /// Brings the machine of `ask`'s row and holds the window, or the
    /// `banda` CLI, there while it is heard (`network.bring`): the hold's
    /// word as it changes, with the host key of the machine held.
    pub fn bring(&self, mut ask: Bring) -> Result<Stream, Refusal> {
        self.bringer(&ask.seed).ok_or_else(|| {
            Refusal::forbidden(
                "Only this machine's own window, or a banda CLI of yours, connects a machine by \
                 ssh.",
            )
        })?;
        let doors = self.doors()?;
        if let Some(was) = ask.was.take() {
            self.adopts(&ask.name, &ask.seed, was)?;
        }
        let (said, hears) = watch::channel(Held::of(Reach::Connecting));
        let paired = self.clone();
        tokio::spawn(async move {
            tokio::select! {
                () = said.closed() => {
                    // Main lets go of the old bring when hosts.toml is
                    // edited outside Settings. There is no unhand then.
                    if said.borrow().host_key.is_some() && paired.brought(&ask.name, &ask.seed).is_none() {
                        paired.rows_settled();
                        paired.0.kept.send_modify(|kept| *kept += 1);
                    }
                }
                () = paired.bringing(&doors, &ask, &said) => {}
            }
        });
        Ok(watching_as(hears, |held| serde_json::to_value(held).ok()))
    }

    async fn bringing(&self, doors: &Arc<dyn Hello>, ask: &Bring, said: &watch::Sender<Held>) {
        let (mut start, mut waits) = (ask.start, Waits::default());
        // The door's port there, as a first go just heard it.
        let mut port = None;
        loop {
            let Some(Brought { host_key, .. }) = self.brought(&ask.name, &ask.seed) else {
                tell_changed(said, Held::of(Reach::Connecting));
                let (signs, mut link) = watch::channel(None);
                let brings = self.brings(&ask.name, &ask.seed, start, true, &signs);
                tokio::pin!(brings);
                let brought = loop {
                    tokio::select! {
                        brought = &mut brings => break brought,
                        Ok(()) = link.changed() => {
                            tell_changed(said, Held::signs_in(link.borrow_and_update().clone()));
                        }
                    }
                };
                let not = match brought {
                    // It runs: one stopped there from now on stays so.
                    Ok((_, _, there)) => {
                        (start, port) = (false, Some(there));
                        continue;
                    }
                    Err(not) => not,
                };
                tracing::info!(machine = ask.name, ?not, "ssh brought it not");
                tell_changed(said, not.held());
                match waits.after(&not) {
                    // Only the Person's gesture starts it, which asks anew.
                    None => std::future::pending().await,
                    Some(wait) => tokio::time::sleep(wait).await,
                }
                continue;
            };
            waits = Waits::default();
            let start = std::mem::take(&mut start);
            let asks = Wanted::of(&ask.name, start, port.take());
            self.brings_held(doors, ask, &host_key, asks, said).await;
            // Held no more, or the row is another machine's now.
            tokio::time::sleep(SSH_FIRST).await;
        }
    }

    /// Holds the window at the machine of `host_key`, by ssh as `asks` says
    /// too, and says each change to `said`, until the hold ends or the row
    /// is another machine.
    async fn brings_held(
        &self,
        doors: &Arc<dyn Hello>,
        ask: &Bring,
        host_key: &str,
        asks: Wanted,
        said: &watch::Sender<Held>,
    ) {
        let Ok(host) = crate::dialled::host_of(host_key) else {
            return;
        };
        let at: At = (ask.seed.secret().public(), host);
        let mut kept = self.0.kept.subscribe();
        let mut held = self.held_at(at, host_key, &ask.seed, doors.clone(), Some(asks));
        loop {
            let now = held.borrow_and_update().clone();
            let host_key = Some(host_key.to_owned());
            tell_changed(said, Held { host_key, ..now });
            tokio::select! {
                changed = held.changed() => if changed.is_err() { return },
                _ = kept.changed() => {
                    let now = self.brought(&ask.name, &ask.seed);
                    if now.map(|now| now.host_key) != said.borrow().host_key { return }
                }
            }
        }
    }
}

impl crate::NetworkModule {
    /// Brings a row of `hosts.toml` (`network.bring`): for this machine's
    /// own window, or a `banda` CLI of the Person's, as the Person's
    /// gesture there. An Agent's pass does not reach the method, and a
    /// device at the door is refused by `here`; one that came this far is
    /// refused here too.
    pub(crate) async fn bring(&self, call: Call, ask: Bring) -> Result<Stream, Refusal> {
        if call.device().is_some() {
            return Err(Refusal::forbidden(
                "A machine is brought by ssh on this machine alone.",
            ));
        }
        self.paired.bring(ask)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::invited::Owner;
    use crate::{Add, Asks, DeviceKind};
    use serde_json::json;

    /// The host key of seed `[seed; 32]`.
    pub(crate) fn key(seed: u8) -> String {
        Seed([seed; 32]).public_text()
    }

    pub(crate) const ARC: &str = "[[hosts]]\nname = \"arc\"\nssh = \"roma@arc\"\n";
    const DEVBOX: &str = "[[hosts]]\nname = \"devbox\"\nssh = \"devbox\"\n";

    /// This machine, `hosts` its `hosts.toml`, with a window of seed
    /// `[7; 32]`.
    pub(crate) fn here(hosts: &str) -> (tempfile::TempDir, Paired, Seed) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("hosts.toml"), hosts).unwrap();
        let paired = Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        let own = crate::ssh::Banda {
            folder: "banda-dev",
            name: "Banda Dev",
        };
        paired.by_ssh(Here {
            config: dir.path().to_owned(),
            own,
            every: &[],
            agent: || None,
            name: "here".to_owned(),
            install: None,
        });
        (dir, paired, Seed([7; 32]))
    }

    fn was(host: u8) -> Was {
        Was {
            host_key: key(host),
            device: DeviceId::new(),
        }
    }

    /// Row `arc` brought for `seed`'s window from the machine of
    /// `host_key`.
    pub(crate) fn adopt(paired: &Paired, seed: &Seed, host_key: String) {
        let device = DeviceId::new();
        paired
            .adopts("arc", seed, Was { host_key, device })
            .unwrap();
    }

    #[test]
    fn an_engine_that_speaks_no_protocol_of_this_one_s_says_which_to_update() {
        let status = |more: serde_json::Value| -> Status {
            let mut said = json!({ "running": true });
            (said.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
            serde_json::from_value(said).unwrap()
        };
        let (min, max) = (PROTOCOLS.min, PROTOCOLS.max);
        let range = |min: u32, max: u32| json!({ "protocols": { "min": min, "max": max } });
        for spoken in [
            json!({ "protocol": max }),
            range(max, max + 4),
            range(0, min),
        ] {
            assert_eq!(status(spoken.clone()).unspoken(), None, "{spoken}");
        }
        let newer = status(range(max + 1, max + 2)).unspoken().unwrap();
        assert!(newer.ends_with("update this window's Banda"), "{newer}");
        // One that says none is from before any was said.
        let mut older = status(json!({ "version": "0.1.0" }));
        older.protocols = Some(serde_json::from_value(json!({ "min": 0, "max": 0 })).unwrap());
        let older = older.unspoken().unwrap();
        assert!(older.ends_with("update Banda there (0.1.0)"), "{older}");
        assert!(
            status(range(max + 1, min)).unspoken().is_some(),
            "no range at all"
        );
    }

    /// #3380, E: a row is brought by the key of this machine's window, or
    /// of a `banda` CLI the Person paired here, which is paired there as a
    /// CLI; a phone's, a tab's, a CLI's paired from a page and a key paired
    /// nowhere bring none. An Agent's pass and a device at the door do not
    /// reach the method (`engine/tests`).
    #[test]
    fn the_window_and_the_person_s_cli_bring_a_row_and_no_other_device_does() {
        let (_dir, paired, window) = here(ARC);
        let pair = |seed: u8, kind: &str, origin: Option<&str>, here: bool| {
            let add = json!({
                "key": key(seed), "name": "it", "kind": kind, "origin": origin, "here": here,
            });
            let add: Add = serde_json::from_value(add).unwrap();
            paired.add_as(add, None, paired.0.owner).unwrap();
            Seed([seed; 32])
        };
        let window = pair(window.0[0], "desktop", None, true);
        let cli = pair(1, "cli", None, false);
        let bringer = |seed: &Seed| paired.bringer(seed).map(|one| (one.kind, one.origin));
        let window_origin = Some(banda_kernel::api::APP_ORIGIN.to_owned());
        assert_eq!(bringer(&window), Some((DeviceKind::Desktop, window_origin)));
        assert_eq!(bringer(&cli), Some((DeviceKind::Cli, None)));
        let others = [
            pair(2, "phone", Some("https://arc.example"), false),
            pair(3, "browser", Some("https://arc.example"), false),
            pair(4, "cli", Some("https://arc.example"), false),
            pair(5, "desktop", None, false),
            Seed([6; 32]),
        ];
        for seed in others {
            assert!(paired.bringer(&seed).is_none(), "{}", seed.public_text());
            let ask = Bring {
                name: "arc".to_owned(),
                seed,
                start: false,
                was: None,
            };
            let refused = paired.bring(ask).err().unwrap();
            assert_eq!(refused.code, Code::Forbidden, "{refused}");
        }
    }

    #[test]
    fn this_device_s_name_goes_there_with_nothing_a_shell_reads() {
        assert_eq!(own_name("Roma's MacBook"), "Romas MacBook");
        assert_eq!(own_name("a\"; rm -rf ~ #$(x)`y`"), "a rm -rf  xy");
        assert_eq!(
            own_name("\u{43d}\u{43e}\u{443}\u{442}"),
            "\u{43d}\u{43e}\u{443}\u{442}"
        );
        assert_eq!(own_name(" $() "), "This device");
        assert_eq!(own_name(&"x".repeat(200)).len(), 64);
        assert_eq!(crate::ssh::cli_name("Roma's MacBook"), "Romas MacBook CLI");
        assert_eq!(crate::ssh::cli_name(" $() "), "banda CLI");
    }

    /// The window of this machine paired at arc by ssh.
    pub(crate) fn at_arc() -> (tempfile::TempDir, Paired, Seed, DeviceId) {
        let (dir, paired, seed) = here(ARC);
        let window = Add {
            kind: DeviceKind::Desktop,
            origin: Some(banda_kernel::api::APP_ORIGIN.to_owned()),
            ..crate::tests::add(&seed.public_text(), "window")
        };
        let id = paired.add_as(window, None, paired.0.owner).unwrap().id;
        paired.adopts("arc", &seed, was(2)).unwrap();
        (dir, paired, seed, id)
    }

    #[test]
    fn a_row_uses_what_its_machine_says_for_its_device_alone_while_it_goes_there() {
        use crate::handed::Said;
        let before = DeviceId::new();
        let (dir, paired, seed, window) = at_arc();
        let row = paired.brought("arc", &seed).unwrap();
        let other = crate::tests::add(&key(3), "other");
        let other = paired.add_as(other, None, paired.0.owner).unwrap().id;
        let reached = || paired.reached(Some(window));
        let door = Some("https://arc.example.ts.net".to_owned());
        let relay = Some("https://relay.example.net".to_owned());
        let say = |door, relay| {
            paired
                .says_roads(&row.host_key, Said { door, relay })
                .unwrap()
        };
        assert!(reached().is_empty());
        say(door.clone(), relay.clone());
        assert_eq!(
            reached(),
            [Machine {
                door,
                relay: relay.clone(),
                ..row.machine()
            }]
        );
        assert!(paired.bringer(&seed).unwrap().machines.is_empty());
        assert!(paired.reached(Some(other)).is_empty());
        assert!(paired.other_doors().is_empty());

        // A hand from before a new pairing still names the door, but
        // the device must be the one ssh heard since.
        let handed = Machine {
            name: "before".to_owned(),
            device: before,
            door: Some("https://handed.example.ts.net".to_owned()),
            ..row.machine()
        };
        paired
            .hand(Owner::machine(), window, vec![handed.clone()])
            .unwrap();
        say(None, relay.clone());
        assert_eq!(
            reached(),
            [Machine {
                device: row.device,
                relay: relay.clone(),
                ..handed
            }]
        );
        paired
            .unhand(Owner::machine(), window, &row.host_key)
            .unwrap();
        assert_eq!(
            reached(),
            [Machine {
                door: None,
                relay,
                ..row.machine()
            }]
        );
        say(None, None);
        assert!(reached().is_empty());

        say(Some("https://moved.example.ts.net".to_owned()), None);
        let hosts = dir.path().join("hosts.toml");
        let moved = ARC.replace("roma@arc", "elsewhere");
        for text in [
            format!("{moved}{ARC}"),
            moved,
            String::new(),
            "[[".to_owned(),
        ] {
            std::fs::write(&hosts, text).unwrap();
            assert!(reached().is_empty());
        }
        std::fs::write(&hosts, ARC).unwrap();
        assert_eq!(reached().len(), 1);
    }

    /// Of two IDs this device was said to have there every road goes by
    /// the later, whoever heard it, until a door lets it in: that one is
    /// both from then on, also after a start (#5208).
    #[test]
    fn every_road_goes_by_the_later_id_there_until_a_door_lets_one_in() {
        let earlier = DeviceId::new();
        let (dir, paired, seed, window) = at_arc();
        let row = paired.brought("arc", &seed).unwrap();
        let by = seed.secret().public();
        let handed = |device| Machine {
            door: Some("https://arc.example.ts.net".to_owned()),
            device,
            ..row.machine()
        };
        let goes_by = |ids: &[DeviceId]| {
            assert_eq!(paired.reached(Some(window)), [handed(ids[0])]);
            assert_eq!(paired.ids_there(&by, &row.host_key), ids);
        };
        let hand = |id| paired.hand(Owner::machine(), window, vec![handed(id)]);
        hand(earlier).unwrap();
        goes_by(&[row.device, earlier]);
        let later = DeviceId::new();
        hand(later).unwrap();
        goes_by(&[later, row.device]);
        // The login pairs it anew.
        let here = paired.0.here.get().unwrap();
        let again = Brought {
            device: DeviceId::new(),
            ..row.clone()
        };
        paired.keep_brought(here, &again, true).unwrap();
        goes_by(&[again.device, later]);
        // Its door takes the earliest, as one whose clock went back.
        let let_in = |id, refused: &[DeviceId]| {
            paired.known_as(&seed.public_text(), &handed(id), refused);
        };
        let_in(earlier, &[again.device, later]);
        goes_by(&[earlier]);
        let opened = Paired::open(dir.path(), paired.0.owner).unwrap();
        assert_eq!(opened.reached(Some(window)), [handed(earlier)]);
        assert_eq!(opened.ids_there(&by, &row.host_key), [earlier]);
        // This run goes by it also where neither file can be written.
        for file in [&paired.0.handed_file, &paired.0.brought_file] {
            std::fs::remove_file(file).unwrap();
            std::fs::create_dir(file).unwrap();
        }
        let_in(row.device, &[]);
        goes_by(&[row.device]);
        // One handed while the hello by the last was on its way stands.
        let newest = DeviceId::new();
        paired.0.known.lock().unwrap()[0].machines[0].device = newest;
        let_in(row.device, &[]);
        goes_by(&[newest, row.device]);
    }

    /// Another machine of the network may have made a member's ID, by a
    /// clock of its own: ssh's word goes first there, whichever is later.
    #[test]
    fn at_a_member_ssh_goes_by_its_own_word_first_and_then_by_the_hand() {
        use crate::joining::tests::{machine, pair};
        let (_dir, paired, seed) = here(ARC);
        let (_other, arc) = machine();
        adopt(&paired, &seed, arc.host_key_text());
        let window = crate::tests::add(&seed.public_text(), "window");
        let window = paired.add_as(window, None, paired.0.owner).unwrap().id;
        let row = paired.brought("arc", &seed).unwrap();
        let handed = Machine {
            door: Some("https://arc.example.ts.net".to_owned()),
            device: DeviceId::new(),
            ..row.machine()
        };
        let later = handed.device;
        paired.hand(Owner::machine(), window, vec![handed]).unwrap();
        let ids = || paired.ids_there(&seed.secret().public(), &row.host_key);
        assert_eq!(ids(), [later, row.device]);
        pair(&paired, &arc);
        assert_eq!(ids(), [row.device, later]);
    }

    #[tokio::test(start_paused = true)]
    async fn removing_a_row_tells_whoever_hears_its_machines_even_with_no_hand() {
        let (dir, paired, _, device) = at_arc();
        let said = crate::handed::Said {
            door: Some("https://arc.example.ts.net".to_owned()),
            relay: None,
        };
        paired.says_roads(&key(2), said).unwrap();
        let mut machines = paired.machines_of(Asks::Device(device));
        assert_eq!(machines.recv().await.unwrap()[0]["name"], "arc");
        let mut rows = paired.machines_of(Asks::Program(Some(device)));
        assert_eq!(rows.recv().await.unwrap()[0]["row"], "arc");
        std::fs::write(dir.path().join("hosts.toml"), "").unwrap();
        paired.unhand(Owner::machine(), device, &key(2)).unwrap();
        for hears in [&mut machines, &mut rows] {
            let next = tokio::time::timeout(Duration::from_secs(1), hears.recv()).await;
            assert_eq!(next.unwrap().unwrap(), json!([]));
        }
    }

    /// An editor empties the file before it writes: whoever hears it
    /// meanwhile hears the rows as they were, until the file settled.
    #[tokio::test(start_paused = true)]
    async fn a_file_emptied_and_written_back_leaves_a_machine_its_roads() {
        let (dir, paired, _, device) = at_arc();
        let relay = Some("https://relay.example.net".to_owned());
        let said = crate::handed::Said { door: None, relay };
        paired.says_roads(&key(2), said).unwrap();
        for asks in [Asks::Program(Some(device)), Asks::Device(device)] {
            let hosts = dir.path().join("hosts.toml");
            std::fs::write(&hosts, ARC).unwrap();
            paired.rows_settled();
            let mut machines = paired.machines_of(asks);
            assert_eq!(
                machines.recv().await.unwrap()[0]["relay"],
                "https://relay.example.net"
            );
            std::fs::write(&hosts, "").unwrap();
            paired.0.kept.send_modify(|kept| *kept += 1);
            let next = tokio::time::timeout(Duration::from_secs(1), machines.recv()).await;
            assert!(next.is_err(), "{next:?}");
            paired.rows_settled();
            let next = tokio::time::timeout(Duration::from_secs(1), machines.recv()).await;
            assert_eq!(next.unwrap().unwrap(), json!([]));
        }
    }

    #[test]
    fn a_row_never_restores_a_member_s_roads() {
        use crate::handed::Said;
        use crate::joining::tests::{machine, pair};
        let (_dir, paired, seed) = here(ARC);
        let (_other, arc) = machine();
        let cli = Add {
            kind: DeviceKind::Cli,
            origin: None,
            ..crate::tests::add(&seed.public_text(), "cli")
        };
        let id = paired.add_as(cli, None, paired.0.owner).unwrap().id;
        let host_key = arc.host_key_text();
        let row = Was {
            host_key: host_key.clone(),
            device: DeviceId::new(),
        };
        paired.adopts("arc", &seed, row).unwrap();
        let say = |door| {
            paired
                .says_roads(
                    &host_key,
                    Said {
                        door,
                        relay: Some("https://relay.example.net".to_owned()),
                    },
                )
                .unwrap()
        };
        let reached = || paired.reached(Some(id));
        let relay = Some("https://relay.example.net");
        say(None);
        assert_eq!(reached()[0].relay.as_deref(), relay);
        say(Some("https://arc.example.ts.net".to_owned()));
        assert_eq!(reached()[0].relay.as_deref(), relay);
        // Membership supersedes both roads, even after removal.
        pair(&paired, &arc);
        assert!(reached().is_empty());
        paired
            .remove_machine(Owner::machine(), &host_key, None)
            .unwrap();
        assert!(reached().is_empty());
    }

    #[test]
    fn what_a_window_kept_of_a_row_is_taken_once_and_never_another_machine_s_key() {
        let (dir, paired, seed) = here(&format!("{ARC}{DEVBOX}"));
        let host = |name: &str| paired.brought(name, &seed).map(|one| one.host_key);
        paired.adopts("arc", &seed, was(1)).unwrap();
        assert_eq!(host("arc"), Some(key(1)));
        // What this engine keeps stands before what a window says again.
        paired.adopts("arc", &seed, was(2)).unwrap();
        assert_eq!(host("arc"), Some(key(1)));
        // A key arc proved is not devbox's: devbox is asked by ssh.
        paired.adopts("devbox", &seed, was(1)).unwrap();
        assert_eq!(host("devbox"), None);
        assert!(paired.adopts("nowhere", &seed, was(3)).is_err());
        let odd = Was {
            host_key: "odd".to_owned(),
            ..was(1)
        };
        assert!(paired.adopts("devbox", &seed, odd).is_err());
        // Kept on disk; and a row that goes elsewhere now is another machine.
        let again = Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        assert_eq!(
            *again.0.brought.lock().unwrap(),
            *paired.0.brought.lock().unwrap()
        );
        let moved = ARC.replace("roma@arc", "roma@elsewhere");
        std::fs::write(dir.path().join("hosts.toml"), moved).unwrap();
        assert_eq!(host("arc"), None);
    }

    #[test]
    fn a_key_is_another_s_while_hosts_toml_has_the_row_that_proved_it() {
        let door = "[[hosts]]\nname = \"harbor\"\ndoor = \"https://harbor.tail1.ts.net\"\n";
        let (dir, paired, seed) = here(&format!("{ARC}{DEVBOX}{door}"));
        let here = paired.0.here.get().unwrap();
        let another =
            |name: &str, host: u8| (paired.proved_by_another(here, name, &key(host))).unwrap();
        paired.adopts("arc", &seed, was(1)).unwrap();
        assert_eq!(another("devbox", 1).as_deref(), Some("arc"));
        assert_eq!(another("arc", 1), None, "its own");
        // One reached at its door alone proved it to a window that handed it.
        let window = crate::tests::add(&seed.public_text(), "window");
        let window = paired.add_as(window, None, paired.0.owner).unwrap().id;
        let harbor = Machine {
            name: "harbor".to_owned(),
            host_key: key(2),
            door: Some("https://harbor.tail1.ts.net".to_owned()),
            relay: None,
            device: DeviceId::new(),
        };
        paired.hand(Owner::machine(), window, vec![harbor]).unwrap();
        assert_eq!(another("devbox", 2).as_deref(), Some("harbor"));
        std::fs::write(dir.path().join("hosts.toml"), DEVBOX).unwrap();
        assert_eq!((another("devbox", 1), another("devbox", 2)), (None, None));
    }

    /// `hosts.toml` as the Person is writing it says nothing: no machine is
    /// let go of, none is another's, and it is read again soon.
    #[test]
    fn a_hosts_toml_that_does_not_read_lets_go_of_no_machine() {
        let (dir, paired, seed) = here(&format!("{ARC}{DEVBOX}"));
        let here = paired.0.here.get().unwrap();
        paired.adopts("arc", &seed, was(1)).unwrap();
        paired.adopts("devbox", &seed, was(2)).unwrap();
        let file = dir.path().join("hosts.toml");
        std::fs::write(&file, format!("{ARC}[[hosts]]\nname = \"dev")).unwrap();
        let devbox = paired.brought("devbox", &seed).unwrap();
        let again = Brought {
            device: DeviceId::new(),
            ..devbox
        };
        paired.keep_brought(here, &again, true).unwrap();
        let host = |name: &str| paired.brought(name, &seed).map(|one| one.host_key);
        assert_eq!((host("arc"), host("devbox")), (Some(key(1)), Some(key(2))));
        assert!(paired.proved_by_another(here, "devbox", &key(1)).is_err());
        assert!(matches!(row_of(here, "arc"), Err(Not::Away(_))));
        std::fs::write(&file, ARC).unwrap();
        assert!(matches!(row_of(here, "devbox"), Err(Not::Refused(_))));
        assert_eq!((host("arc"), host("devbox")), (Some(key(1)), None));
    }

    /// An editor empties the file before it writes: with the row asked for
    /// gone too, it does not say whose a key is, and no pairing is let go of.
    #[test]
    fn a_hosts_toml_emptied_for_a_moment_lets_no_key_in_and_no_machine_go() {
        let (dir, paired, seed) = here(&format!("{ARC}{DEVBOX}"));
        let here = paired.0.here.get().unwrap();
        paired.adopts("arc", &seed, was(1)).unwrap();
        paired.adopts("devbox", &seed, was(2)).unwrap();
        let kept = || paired.0.brought.lock().unwrap().clone();
        let before = kept();
        let paired_anew = |host: u8| Brought {
            device: DeviceId::new(),
            host_key: key(host),
            ..paired.brought("devbox", &seed).unwrap()
        };
        let (own, arc_s) = (paired_anew(2), paired_anew(1));
        let file = dir.path().join("hosts.toml");
        for text in [Some(""), None] {
            match text {
                Some(text) => std::fs::write(&file, text).unwrap(),
                None => std::fs::remove_file(&file).unwrap(),
            }
            assert!(paired.proved_by_another(here, "devbox", &key(1)).is_err());
            assert!(paired.keep_brought(here, &own, true).is_err());
            assert!(paired.keep_brought(here, &arc_s, true).is_err());
            assert_eq!(kept(), before);
        }
        std::fs::write(&file, "[[hosts]]\nname = \"dev").unwrap();
        assert!(paired.keep_brought(here, &arc_s, true).is_err());
        assert_eq!(kept(), before);
        // Written back, its own is kept; arc's is not, though it was heard
        // before arc's row proved it.
        std::fs::write(&file, format!("{ARC}{DEVBOX}")).unwrap();
        assert!(paired.keep_brought(here, &arc_s, true).is_err());
        paired.keep_brought(here, &own, true).unwrap();
        assert_eq!(kept(), [before[1].clone(), own]);
    }
}
