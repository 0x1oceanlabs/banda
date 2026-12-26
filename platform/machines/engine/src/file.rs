//! `machine.toml`: this machine's name and icon (ADR 0095, decision 2),
//! whether Banda starts at login here (ADR 0086, decision 1), and when it
//! stays awake (ADR 0097, decisions 1 and 2). It is a file of the host's
//! (ADR 0081, decision 12): only this machine reads it, and a window
//! elsewhere changes it through this machine's engine.
//! The settings know it as every file (ADR 0016): its schema, the text it
//! starts as, and its check. The look resolves it, so Settings → Machines
//! draws its keys as they are and follows a change by hand (ADR 0097); this
//! says what the engine makes of it over what Banda found.

use crate::awake::{Awake, Until};
use banda_kernel::{MachineIcon, NAME_MOST, Named};
use banda_look::{OneFile, Problem, SettingsFile};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;
use ts_rs::TS;

/// Its name in the config folder.
pub const NAME: &str = "machine.toml";

/// `machine.toml` as the settings know it: a machine's name, icon and when
/// it stays awake are its own (ADR 0101, decision 3), and only the Person
/// changes them (ADR 0083).
pub const FILE: SettingsFile = SettingsFile::of::<MachineFile>()
    .class(banda_look::Class::Machine, &[])
    .only_the_person(|parts, _| Some(only_the_person(parts)));

/// Why only the Person changes the key of `parts` in `machine.toml` (ADR 0083),
/// in words of that key (#5046); one it does not know is theirs alone too.
fn only_the_person(parts: &[&str]) -> &'static str {
    match parts.first().copied() {
        Some("name" | "icon") => {
            "Only your Person names this machine, which every window shows. Give them the line, to \
             set it themselves."
        }
        Some("start-at-login" | "awake-while-working" | "awake-plugged-in" | "awake-until") => {
            "Only your Person says whether Banda starts at login on this machine and when it stays \
             awake. Give them the line, to set it themselves."
        }
        Some("serve-door" | "relay") => {
            "Only your Person says how their other devices reach this machine: at its door on \
             their tailnet, or through a relay. Give them the line, to set it themselves."
        }
        Some("updates") => {
            "Only your Person says whether this machine takes Banda's updates. Give them the line, \
             to set it themselves."
        }
        _ => {
            "Only your Person changes this machine's settings. Give them the line, to set it \
             themselves."
        }
    }
}

/// This machine's name and icon, as every window shows it beside its
/// Projects and Tasks, whether Banda starts at login here, and when it
/// stays awake. Each key is optional: Banda finds what is left out.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct MachineFile {
    /// Its name, up to 16 characters. Left out or empty: its hostname, or
    /// a word for a hostname the system made up.
    #[schemars(length(max = 16))]
    pub name: Option<String>,
    /// Its icon: any of Lucide's by its name, as sailboat. Left out: what
    /// Banda finds the machine is, as a laptop by its battery.
    #[serde(default, deserialize_with = "read_icon")]
    #[schemars(length(min = 1, max = 40))]
    pub icon: Option<String>,
    /// Start Banda at login: its engine starts as you log in, so its
    /// Agents and other machines find it running; on Linux with linger on,
    /// as the machine starts. Off, it starts as you open Banda. On by
    /// default; macOS and Linux have it so far.
    pub start_at_login: Option<bool>,
    /// Stay awake while Agents work: this machine does not idle-sleep
    /// while a Turn runs here, and for 10 minutes after, so a message
    /// from another machine finds it awake. Its display still sleeps, and
    /// closing a MacBook's lid still sleeps it. On by default; macOS and
    /// Linux have it so far.
    pub awake_while_working: Option<bool>,
    /// Stay awake while plugged in: on power, this machine does not
    /// idle-sleep, Agents or none, so other machines reach it. One with
    /// no battery is always on power. Off by default.
    pub awake_plugged_in: Option<bool>,
    /// Keep awake by hand, until when: "turned-off" keeps this machine from
    /// idle sleep until you turn it off, and a time, as
    /// 2026-12-17T18:00:00Z, until then. The window writes it as you keep
    /// the machine awake. Empty, the default, or past: not by hand. macOS
    /// and Linux have it so far.
    pub awake_until: Option<String>,
    /// Reach this machine from your other devices: Banda serves its door
    /// on your tailnet with `tailscale serve`, at its machine's name on
    /// 443 (Banda Dev on 8443), and takes it down when this goes off. A
    /// browser, a phone or another machine's window then reaches it there.
    /// Needs Tailscale with HTTPS on in the tailnet; on Linux, you as its
    /// operator (sudo tailscale set --operator=$USER). Off by default.
    pub serve_door: Option<bool>,
    /// The relay this machine is reached through by its host key, with no
    /// tailnet and no open port, as `https://relay.banda.so`: Banda keeps
    /// one connection out to it, and your devices dial the machine there.
    /// None by default. Until a Banda account binds the machine, a relay is
    /// set here by hand. Empty, the default, names none.
    pub relay: Option<String>,
    /// Take Banda's updates: when-idle takes each new engine and restarts
    /// on it once no Agent works here, no terminal it would end is open
    /// and no key reached one for ten minutes; ask takes it and waits for you to
    /// restart; off takes none. when-idle by default.
    pub updates: Option<TakeUpdates>,
}

/// Whether this machine takes Banda's updates by itself (ADR 0119,
/// decision 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, export_to = "machines/")]
pub enum TakeUpdates {
    /// Takes each new engine, and restarts on it once nothing runs.
    #[default]
    WhenIdle,
    /// Takes each new engine, and waits for the Person to restart.
    Ask,
    /// Takes none.
    Off,
}

/// What `machine.toml` says, over what Banda found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    /// The machine's name and icon.
    pub named: Named,
    /// Whether Banda starts at login: unless the file says it does not.
    pub at_login: bool,
    /// When the machine stays awake.
    pub awake: Awake,
    /// Whether it takes Banda's updates.
    pub updates: TakeUpdates,
    /// Whether Banda serves its door on the tailnet.
    pub serve_door: bool,
    /// The relay it is reached through by its host key; none by default.
    pub relay: Option<String>,
}

impl OneFile for MachineFile {
    const NAME: &'static str = NAME;
    const TEMPLATE: &'static str = include_str!("../machine.toml");
    /// Its keys over Banda's own: a name and an icon it leaves out stay
    /// out, as only the machine finds them.
    type Resolved = MachineFile;

    /// Banda's own, as [`at_login`] and [`awake`] read a key left out.
    fn defaults() -> Self {
        MachineFile {
            name: None,
            icon: None,
            start_at_login: Some(true),
            awake_while_working: Some(true),
            awake_plugged_in: Some(false),
            awake_until: Some(String::new()),
            serve_door: Some(false),
            relay: Some(String::new()),
            updates: Some(TakeUpdates::WhenIdle),
        }
    }

    fn over(self, under: Self) -> Self {
        MachineFile {
            name: self.name.or(under.name),
            icon: self.icon.or(under.icon),
            start_at_login: self.start_at_login.or(under.start_at_login),
            awake_while_working: self.awake_while_working.or(under.awake_while_working),
            awake_plugged_in: self.awake_plugged_in.or(under.awake_plugged_in),
            awake_until: self.awake_until.or(under.awake_until),
            serve_door: self.serve_door.or(under.serve_door),
            relay: self.relay.or(under.relay),
            updates: self.updates.or(under.updates),
        }
    }

    fn resolved(self) -> Self {
        self
    }

    /// A name that cannot name a machine is named, and left out; so is a
    /// relay that is no web address, and an `awake-until` that is no time.
    fn check(&mut self, path: &Path, _: &str, problems: &mut Vec<Problem>) {
        if let Some(Err(why)) = self.name.as_deref().map(fits) {
            problems.push(Problem::of_key(path, "name", why));
            self.name = None;
        }
        if let Some(Err(why)) = self.relay.as_deref().map(relay_fits) {
            problems.push(Problem::of_key(path, "relay", why));
            self.relay = None;
        }
        if let Some(Err(why)) = self.awake_until.as_deref().map(Until::read) {
            problems.push(Problem::of_key(path, "awake-until", why));
            self.awake_until = None;
        }
    }
}

/// What `text`, the file at `path`, says: a key that is wrong is named in
/// `problems` and left out, as an icon that is no name, and the rest reads.
fn read(path: &Path, text: &str, problems: &mut Vec<Problem>) -> MachineFile {
    banda_look::file::read::<MachineFile>(path, text, problems).unwrap_or_default()
}

/// Keep the spelling on disk. Validate while reading the key so a
/// malformed icon reports its line and leaves the other keys intact.
fn read_icon<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    let name = String::deserialize(input)?;
    MachineIcon::try_from(name.clone()).map_err(serde::de::Error::custom)?;
    Ok(Some(name))
}

/// Why `name` cannot name a machine. Empty, it names none: Banda finds one.
fn fits(name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.chars().count() > NAME_MOST {
        Err(format!("name is {NAME_MOST} characters at most"))
    } else if name.chars().any(char::is_control) {
        Err("name is one line, with no tab".to_owned())
    } else {
        Ok(())
    }
}

/// Why `relay` cannot name a relay: it is an http or https address, or
/// empty for none.
fn relay_fits(relay: &str) -> Result<(), String> {
    if relay.is_empty() {
        return Ok(());
    }
    match url::Url::parse(relay) {
        Ok(url) if ["http", "https"].contains(&url.scheme()) && url.host().is_some() => Ok(()),
        _ => Err("relay is a web address, as https://relay.example.com".to_owned()),
    }
}

/// What the file at `path` holds; none while it is not there. One that
/// cannot be read is named in the log, and is none.
pub(crate) fn held(path: &Path) -> Option<Vec<u8>> {
    match std::fs::read(path) {
        Ok(held) => Some(held),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            tracing::warn!(%error, file = NAME, "not read: the machine is named as Banda found it");
            None
        }
    }
}

/// What `held`, the file at `path`, says, over what Banda `found`: with no
/// file, or one that is not UTF-8, what was found, and Banda starting at
/// login. What is wrong in it goes to the log, as the look names it to the
/// Person.
pub(crate) fn said(path: &Path, held: Option<&[u8]>, found: &Named) -> Said {
    let file = logged(path, held);
    let name = (file.name.as_deref().map(str::trim)).filter(|name| !name.is_empty());
    Said {
        named: Named {
            name: name.map_or_else(|| found.name.clone(), str::to_owned),
            icon: file
                .icon
                .clone()
                .and_then(|word| word.try_into().ok())
                .unwrap_or_else(|| found.icon.clone()),
        },
        at_login: at_login(&file),
        awake: awake(&file),
        updates: file.updates.unwrap_or_default(),
        serve_door: file.serve_door.unwrap_or(false),
        relay: file.relay.filter(|relay| !relay.is_empty()),
    }
}

/// Whether Banda starts at login, as `file` says: unless it says not.
pub(crate) fn at_login(file: &MachineFile) -> bool {
    file.start_at_login.unwrap_or(true)
}

/// When the machine stays awake, as `file` says: while Agents work unless
/// it says not, while plugged in only where it says so, and by hand until
/// when it says.
pub(crate) fn awake(file: &MachineFile) -> Awake {
    Awake {
        while_working: file.awake_while_working.unwrap_or(true),
        plugged_in: file.awake_plugged_in.unwrap_or(false),
        by_hand: (file.awake_until.as_deref()).and_then(|text| Until::read(text).ok().flatten()),
    }
}

/// What `held`, the file at `path`, holds: nothing with no file, or one
/// that is not UTF-8. What is wrong in it goes to the log.
pub(crate) fn logged(path: &Path, held: Option<&[u8]>) -> MachineFile {
    let text = held.and_then(|held| {
        (std::str::from_utf8(held).inspect_err(|error| {
            tracing::warn!(%error, file = NAME, "not UTF-8: the machine is named as Banda found it");
        }))
        .ok()
    });
    let mut problems = Vec::new();
    let file = text.map_or_else(MachineFile::default, |text| read(path, text, &mut problems));
    for problem in &problems {
        tracing::warn!(%problem, file = NAME);
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Named {
        Named {
            name: "arc".to_owned(),
            icon: "server".into(),
        }
    }

    /// An Agent is refused every key, each in words of that key (#5046): one
    /// added later says no other's.
    #[test]
    fn each_key_is_the_person_s_alone_in_words_of_its_own() {
        let why = |key: &str| (FILE.person_alone(&[key], Some("\"x\""))).unwrap();
        let other = why("no-such-key");
        for (key, says) in [
            ("name", "names this machine"),
            ("icon", "names this machine"),
            ("start-at-login", "at login"),
            ("awake-while-working", "stays awake"),
            ("awake-plugged-in", "stays awake"),
            ("awake-until", "stays awake"),
            ("serve-door", "door"),
            ("relay", "relay"),
            ("updates", "updates"),
        ] {
            assert!(why(key).contains(says), "{key}: {}", why(key));
        }
        let schema = serde_json::to_value(schemars::schema_for!(MachineFile)).unwrap();
        for key in schema["properties"].as_object().unwrap().keys() {
            assert_ne!(why(key), other, "{key}");
        }
        assert!(FILE.person_alone(&[], None).is_some());
    }

    fn named(path: &Path, held: Option<&[u8]>, found: &Named) -> Named {
        said(path, held, found).named
    }

    fn template() -> String {
        FILE.template()
    }

    fn read_text(text: &str) -> (Named, Vec<Problem>) {
        let path = Path::new("/c/machine.toml");
        (
            named(path, Some(text.as_bytes()), &found()),
            FILE.check(path, text),
        )
    }

    #[test]
    fn what_the_file_leaves_out_is_what_banda_found() {
        let path = Path::new("/c/machine.toml");
        assert_eq!(named(path, None, &found()), found());
        for text in ["", "name = \"\"\n", "name = \"   \"\n", &template()] {
            let (named, problems) = read_text(text);
            assert_eq!(named, found(), "{text:?}");
            assert!(problems.is_empty(), "{text:?}: {problems:?}");
        }
    }

    #[test]
    fn the_file_names_the_machine_trimmed() {
        let (named, problems) = read_text("name = \"  studio \"\nicon = \"tower\"\n");
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            named,
            Named {
                name: "studio".to_owned(),
                icon: "tower".into()
            }
        );
        let (named, _) = read_text("name = \"Сервер у окна №1\"\n");
        assert_eq!(named.name, "Сервер у окна №1", "16 characters, not bytes");
    }

    #[test]
    fn a_name_too_long_or_an_icon_that_is_no_name_is_named_and_found_again() {
        let (named, problems) = read_text("name = \"a-name-of-17-char\"\nicon = \"laptop\"\n");
        assert_eq!(named.name, "arc");
        assert_eq!(named.icon, "laptop".into(), "the rest reads");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].key.as_deref(), Some("name"));
        assert!(problems[0].message.contains("16 characters"));

        let (named, problems) = read_text("name = \"studio\"\nicon = \"A toaster\"\n");
        assert_eq!(named.name, "studio");
        assert_eq!(named.icon, "server".into());
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].line, Some(2));
        assert!(
            problems[0].message.contains("a Lucide name"),
            "{problems:?}"
        );
        // Any other name is one: which there are, the window knows.
        let (named, problems) = read_text("icon = \"tree-pine\"\n");
        assert_eq!(named.icon, "tree-pine".into());
        assert!(problems.is_empty(), "{problems:?}");

        let (named, problems) = read_text("name = \"two\\nlines\"\nnote = 1\n");
        assert_eq!(named, found());
        assert_eq!(problems.len(), 2, "{problems:?}");
    }

    #[test]
    fn a_file_that_is_not_toml_or_not_utf8_names_what_banda_found() {
        let (said, problems) = read_text("name = \nicon = \"tower\"\n");
        assert_eq!(said, found(), "no key of a file that does not read");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].line, Some(1));

        let path = Path::new("/c/machine.toml");
        let latin1 = b"name = \"caf\xe9\"\n";
        assert_eq!(named(path, Some(latin1), &found()), found());
    }

    #[test]
    fn banda_starts_at_login_unless_the_file_says_it_does_not() {
        let path = Path::new("/c/machine.toml");
        let at_login = |text: &str| said(path, Some(text.as_bytes()), &found()).at_login;
        assert!(said(path, None, &found()).at_login, "with no file");
        assert!(at_login(&template()));
        assert!(at_login("start-at-login = true\n"));
        assert!(!at_login("start-at-login = false\n"));
        assert!(!at_login("name = \"studio\"\nstart-at-login = false\n"));
        // A file that does not read leaves it on.
        assert!(at_login("start-at-login = \"no\"\n"));
        let (_, problems) = read_text("start-at-login = \"no\"\n");
        assert_eq!(problems.len(), 1, "{problems:?}");
    }

    #[test]
    fn the_machine_stays_awake_while_agents_work_and_plugged_in_only_as_the_file_says() {
        let path = Path::new("/c/machine.toml");
        let awake = |text: &str| said(path, Some(text.as_bytes()), &found()).awake;
        let default = Awake {
            while_working: true,
            plugged_in: false,
            by_hand: None,
        };
        let plugged = Awake {
            plugged_in: true,
            ..default
        };
        assert_eq!(said(path, None, &found()).awake, default, "with no file");
        assert_eq!(awake(&template()), default);
        assert_eq!(awake("name = \"studio\"\n"), default);
        assert_eq!(
            awake("awake-while-working = false\nawake-plugged-in = true\n"),
            Awake {
                while_working: false,
                ..plugged
            }
        );
        assert_eq!(awake("awake-plugged-in = true\n"), plugged);
        let by_hand = |until| Awake {
            by_hand: Some(until),
            ..default
        };
        assert_eq!(
            awake("awake-until = \"turned-off\"\n"),
            by_hand(Until::TurnedOff)
        );
        assert_eq!(
            awake("awake-until = \"2026-12-17T18:00:00Z\"\n"),
            by_hand(Until::At(1_797_530_400_000))
        );
        assert_eq!(awake("awake-until = \"\"\n"), default);
        assert_eq!(awake("awake-until = \"18:00\"\n"), default);
        let (_, problems) = read_text("awake-until = \"18:00\"\n");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].key.as_deref(), Some("awake-until"));
        // A file that does not read leaves both as they are by default,
        // and is named.
        assert_eq!(awake("awake-plugged-in = \"yes\"\n"), default);
        let (_, problems) = read_text("awake-plugged-in = \"yes\"\n");
        assert_eq!(problems.len(), 1, "{problems:?}");
        let (_, problems) = read_text("awake-plugged-in = true\nawake-while-working = false\n");
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn a_relay_is_a_web_address_and_none_by_default() {
        let path = Path::new("/c/machine.toml");
        let relay = |text: &str| said(path, Some(text.as_bytes()), &found()).relay;
        assert_eq!(said(path, None, &found()).relay, None, "with no file");
        assert_eq!(relay(&template()), None);
        let ours = "relay = \"https://relay.example.com\"\n";
        assert_eq!(relay(ours).as_deref(), Some("https://relay.example.com"));
        let (_, problems) = read_text(ours);
        assert!(problems.is_empty(), "{problems:?}");
        for wrong in [
            "relay = \"relay.example.com\"\n",
            "relay = \"ftp://r.example\"\n",
        ] {
            assert_eq!(relay(wrong), None, "{wrong:?}");
            let (_, problems) = read_text(wrong);
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert_eq!(problems[0].key.as_deref(), Some("relay"));
        }
    }

    #[test]
    fn the_look_reads_each_key_as_the_engine_does() {
        let path = Path::new("/c/machine.toml");
        let texts = [
            "",
            "start-at-login = false\n",
            "awake-while-working = false\nawake-plugged-in = true\n",
            "awake-plugged-in = \"yes\"\n",
            &template(),
        ];
        for text in texts {
            let mut problems = Vec::new();
            let looked = read(path, text, &mut problems).over(MachineFile::defaults());
            let said = said(path, Some(text.as_bytes()), &found());
            assert_eq!(looked.start_at_login, Some(said.at_login), "{text:?}");
            let awake = (looked.awake_while_working, looked.awake_plugged_in);
            let engine = (Some(said.awake.while_working), Some(said.awake.plugged_in));
            assert_eq!(awake, engine, "{text:?}");
        }
    }

    #[test]
    fn its_schema_says_what_an_icon_is_and_bounds_the_name() {
        let schema = serde_json::to_value(FILE.schema()).unwrap();
        assert_eq!(schema["title"], NAME);
        assert_eq!(schema["properties"]["name"]["maxLength"], 16);
        let icon = &schema["properties"]["icon"];
        assert_eq!(icon["type"], "string", "{icon}");
        assert_eq!(icon["maxLength"], 40, "{icon}");
        assert!(FILE.about().starts_with("This machine's name and icon"));
        let login = &schema["properties"]["start-at-login"];
        assert!(
            login["description"]
                .as_str()
                .unwrap()
                .starts_with("Start Banda at login")
        );
        for (key, words) in [
            ("awake-while-working", "Stay awake while Agents work"),
            ("awake-plugged-in", "Stay awake while plugged in"),
        ] {
            let key = &schema["properties"][key];
            assert_eq!(key["type"], "boolean", "{key}");
            assert!(key["description"].as_str().unwrap().starts_with(words));
        }
    }
}
