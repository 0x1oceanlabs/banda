//! How Threads start and messages to an Agent are sent, as the Person
//! chooses (ADR 0016, decision 3): the agents module's own
//! `~/.config/banda/agents.toml`. What Enter does was the window's own
//! choice before; a file holds it now, as every other setting. What a new
//! Thread on each Harness starts with was its entry's in `harnesses.toml`
//! before: that file is the Harnesses' own (ADR 0040, decision 6).
//!
//! The composer runs in the window, so `banda look` resolves it with the
//! look, watches it with the look's files, and names its problems in the
//! same list: the look carries it as `files["agents.toml"]`. The engine
//! reads the file itself as a Thread starts ([`start`]).

use crate::model::{HarnessOption, Mode, Offer, OptionValue, Settings};
use crate::rings::Rings;
use banda_kernel::WORDS_MOST;
use banda_look::{OneFile, Problem};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use ts_rs::TS;

/// Where a message written while the Agent works goes when sent with
/// Enter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "agents/")]
pub enum Enter {
    /// Into the turn: the Agent reads it as it works, as in T3 Code.
    #[default]
    Steer,
    /// Into the queue: it waits until the turn ends.
    Queue,
}

/// The file as Banda writes it first, every default named.
pub const TEMPLATE: &str = include_str!("../agents.toml");

/// How messages to an Agent are sent. Every key is optional.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct AgentsSettings {
    /// What Enter does with a message written while the Agent works.
    /// Ctrl+Enter (⌘+Enter on a Mac) does the other.
    #[schemars(title = "Enter while an Agent works", extend("x-person" = true))]
    pub enter: Option<Enter>,
    /// How a new Task starts: on which account (ADR 0093, decision 7),
    /// and with what on each Harness, by the Harness's ID: `[start.claude]`.
    /// The Agents section sets it from the composer's bar.
    pub start: Option<Starts>,
    /// The models in each Harness's menu, by the Harness's ID, as its
    /// Tasks offer them: `claude = ["default", "opus", "sonnet"]` (ADR
    /// 0114, decision 7). The stars in "All models" set it; with none
    /// named, the menu holds the first three the Harness offers.
    pub models: Option<BTreeMap<String, Vec<String>>>,
    /// How many seconds the focus stays on a Task it only came to, by
    /// the Strip's scroll or a key that moves the focus, or on one whose
    /// turn just ended, before its mark counts as seen: 0 at once. A click
    /// or a key in it counts at once (ADR 0096, decision 3).
    pub seen_after: Option<f64>,
    /// A Task whose Plan has a step that waits for you stays in Your turn
    /// after you saw it, until its Agent says the step waits no more (ADR
    /// 0163, decision 6). Off, it goes to Open once seen, as any Task.
    #[schemars(
        title = "Keep a Task that waits for you in Your turn",
        extend("x-person" = true)
    )]
    pub waits_in_inbox: Option<bool>,
    /// Whom a Task calls as its turn ends or it asks, of those who wrote
    /// in it: the one who wrote last, everyone who wrote, or no one. One
    /// it does not call sees it unread; one who never wrote in it, nothing.
    #[schemars(title = "Whom a Task calls", extend("x-person" = true))]
    pub rings: Option<Rings>,
    /// Every Agent reads them after Banda's own, on every Harness and
    /// account, as its Task starts or comes back. Markdown.
    // ADR 0165, decision 4.
    #[schemars(
        title = "Your words",
        length(max = WORDS_MOST),
        extend("x-person" = true, "contentMediaType" = "text/markdown")
    )]
    pub instructions: Option<String>,
    /// An Agent ends a pull request or issue it opens with “Made in
    /// Banda”, a link to banda.so. A Task reads it as it starts or comes
    /// back.
    // The line is `Made in [Banda](https://banda.so)`, the description's
    // last; in the Tasks that run on this machine.
    #[schemars(title = "Made in Banda", extend("x-person" = true))]
    pub signature: Option<bool>,
    /// An Agent names Banda a co-author of a commit it makes. The Commit
    /// button's commits stay yours alone. A Task reads it as it starts or
    /// comes back.
    // The trailer is `Co-Authored-By: Banda <noreply@banda.so>`; in the
    // Tasks that run on this machine.
    #[schemars(title = "Banda as a co-author", extend("x-person" = true))]
    pub co_author: Option<bool>,
    /// What Banda does for the Arcs on this machine (ADR 0185).
    pub arc: Option<ArcSettings>,
    /// How the sections of a Task's details stand, the same for every
    /// Task: their order, and which are hidden. Edit details sets it.
    pub details: Option<DetailsLayout>,
}

/// `agents.toml`'s `[details]`: the sections of a Task's details by their
/// ids, as `agents.plan`, `git.branch` or `pulls.linked`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
#[ts(export, export_to = "agents/")]
pub struct DetailsLayout {
    /// Their order, the first at the top. One it leaves out stands after the one it comes after by itself, or first.
    pub order: Vec<String>,
    /// The ones not shown.
    pub hidden: Vec<String>,
}

/// `agents.toml`'s `[arc]`: how far Banda goes for an Arc of this machine.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ArcSettings {
    /// How many turns Banda opens for one Arc a day, from midnight on
    /// this machine's clock. Past it, a wake or catch-up waits as a line
    /// its Agent reads in its next turn; news the Arc waits on counts but
    /// still opens its turn. Your messages are never counted. With none,
    /// no bound (ADR 0185, decision 8).
    // Not drawn yet: its row in Settings is the window's (#3300).
    #[schemars(title = "Turns Banda opens for an Arc a day")]
    pub turns_a_day: Option<u32>,
}

/// Whether an Agent signs the pull requests and issues it opens, by
/// default.
pub const SIGNATURE: bool = true;

/// Whether an Agent names Banda a co-author of the commits it makes, by
/// default.
pub const CO_AUTHOR: bool = true;

/// What an Agent signs of what it publishes: the pull requests and
/// issues it opens (`signature`), and the commits it makes
/// (`co-author`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signs {
    pub pulls: bool,
    pub commits: bool,
}

impl Signs {
    /// What it signs by default, and with no `agents.toml`.
    pub const DEFAULT: Signs = Signs {
        pulls: SIGNATURE,
        commits: CO_AUTHOR,
    };
    pub const NONE: Signs = Signs {
        pulls: false,
        commits: false,
    };
}

/// How long the focus stays on a Thread before it is seen, by default.
pub const SEEN_AFTER: f64 = 2.5;

/// How messages to an Agent are sent, every key resolved.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Agents {
    pub enter: Enter,
    /// Seconds the focus stays on a Thread before it is seen; 0 at once.
    pub seen_after: f64,
    /// A Task whose Plan has a step that waits for its Person stays in
    /// Your turn after they saw it (ADR 0163, decision 6).
    pub waits_in_inbox: bool,
    /// The account a new Thread starts on, by its entry's ID: none, the
    /// first one on (ADR 0093, decision 7).
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// The account a new Thread starts on while `account` is out, of any
    /// Harness: none, no other.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// How the sections of a Task's details stand.
    pub details: DetailsLayout,
}

/// `agents.toml`'s `[start]`: the accounts a new Task starts on, and
/// what it starts with on each Harness.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
pub struct Starts {
    /// The account a new Task starts on, by its entry's ID in
    /// harnesses.toml: `account = "work"`. By default the first one on.
    pub account: Option<String>,
    /// The account a new Task starts on while `account` is out, a limit
    /// window spent, when it has room itself; of any Harness:
    /// `fallback = "personal"`. By default none.
    pub fallback: Option<String>,
    /// What a new Task on each Harness starts with, by its ID.
    #[serde(flatten)]
    pub harnesses: BTreeMap<String, Start>,
}

impl OneFile for AgentsSettings {
    const NAME: &'static str = "agents.toml";
    const TEMPLATE: &'static str = TEMPLATE;
    type Resolved = Agents;

    fn defaults() -> Self {
        AgentsSettings {
            enter: Some(Enter::default()),
            start: None,
            models: None,
            seen_after: Some(SEEN_AFTER),
            waits_in_inbox: Some(true),
            rings: Some(Rings::default()),
            // No words of the Person's.
            instructions: Some(String::new()),
            signature: Some(SIGNATURE),
            co_author: Some(CO_AUTHOR),
            // No bound.
            arc: None,
            details: Some(DetailsLayout::default()),
        }
    }

    fn over(self, under: Self) -> Self {
        AgentsSettings {
            enter: self.enter.or(under.enter),
            start: self.start.or(under.start),
            models: self.models.or(under.models),
            seen_after: self.seen_after.or(under.seen_after),
            waits_in_inbox: self.waits_in_inbox.or(under.waits_in_inbox),
            rings: self.rings.or(under.rings),
            instructions: self.instructions.or(under.instructions),
            signature: self.signature.or(under.signature),
            co_author: self.co_author.or(under.co_author),
            arc: self.arc.or(under.arc),
            details: self.details.or(under.details),
        }
    }

    fn check(&mut self, path: &Path, _text: &str, problems: &mut Vec<Problem>) {
        if self
            .instructions
            .as_deref()
            .is_some_and(|text| banda_kernel::words(text).is_none())
        {
            let says = format!("instructions holds up to {WORDS_MOST} characters");
            problems.push(Problem::of_key(path, "instructions", says));
            self.instructions = None;
        }
    }

    fn resolved(self) -> Agents {
        let start = self.start.unwrap_or_default();
        Agents {
            enter: self.enter.unwrap_or_default(),
            // Less than none, or no number, is none.
            seen_after: self
                .seen_after
                .filter(|seconds| seconds.is_finite())
                .unwrap_or(SEEN_AFTER)
                .max(0.0),
            waits_in_inbox: self.waits_in_inbox.unwrap_or(true),
            account: start.account,
            fallback: start.fallback,
            details: self.details.unwrap_or_default(),
        }
    }
}

/// What a new Task on a Harness starts with, over the Harness's own:
/// what it leaves out, the Harness chooses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
pub struct Start {
    /// How freely its Agent acts: "supervised", "accept_edits", "auto" or
    /// "full_access".
    pub mode: Option<Mode>,
    /// The Agent makes a plan before it changes anything.
    pub plan: Option<bool>,
    /// The Harness's options by their IDs, as its Tasks offer them:
    /// `model = "opus"`.
    #[serde(flatten)]
    pub options: BTreeMap<String, OptionValue>,
    /// Whether its Harness has modes of its own (`Harness::own_modes`),
    /// which the mode no one chose follows. No file says it: the engine
    /// does, of the entry it starts on.
    #[serde(skip)]
    pub own_modes: bool,
    /// The Copy of its Project's folder it works in, by its name (ADR
    /// 0145), as the engine made it for this Task. No file says it.
    #[serde(skip)]
    pub copy: Option<String>,
    /// What its entry offers on this machine on its own, in any Project
    /// ([`crate::offers`]): its options with the Harness's own values. No
    /// file says it.
    #[serde(skip)]
    #[schemars(skip)]
    pub offered: Option<Offer>,
    /// The options another account of its Harness offers, of its kind,
    /// while its own entry has offered none: the Harness's models and
    /// their efforts, to show before its first turn. Only shown: what it
    /// starts with is never checked against them. No file says it.
    #[serde(skip)]
    #[schemars(skip)]
    pub borrowed: Option<Vec<HarnessOption>>,
}

impl Start {
    /// What a new Thread starts with: the options this names that the
    /// Harness `offer`s, and `unchosen` for its mode when this names none,
    /// as the fence has it (ADR 0083). What this leaves out stays the
    /// Harness's own, never an earlier Thread's (ADR 0114); an option the
    /// Harness does not offer, or a value it has not, is left out too.
    /// Before it offered anything, this goes as written, and the Harness
    /// says what it does not take.
    pub fn over(&self, offer: Option<&Offer>, unchosen: Mode) -> Settings {
        let mut settings = Settings {
            mode: self.mode.unwrap_or(unchosen),
            ..Settings::default()
        };
        let Some(offer) = offer else {
            settings.options = self.options.clone();
            settings.plan = self.plan.unwrap_or_default();
            return settings;
        };
        for option in &offer.options {
            if let Some(value) = self.options.get(&option.id).filter(|v| option.takes(v)) {
                settings.options.insert(option.id.clone(), value.clone());
            }
        }
        if let Some(plan) = self.plan.filter(|_| offer.plans) {
            settings.plan = plan;
        }
        settings
    }
}

/// What a new Thread on `harness` starts with, as the `agents.toml` at
/// `file` says now: read as the Thread starts, so a change shows at the
/// next one with nothing to follow. A file that is not there says nothing,
/// and the Harness chooses; a wrong key is logged and left out, as the
/// look leaves it out, and the rest still reads.
pub fn start(file: &Path, harness: &str) -> Start {
    let read = banda_look::file::read_at::<AgentsSettings>(file);
    let start = read.and_then(|settings| settings.start?.harnesses.remove(harness));
    start.unwrap_or_default()
}

/// Whether the `agents.toml` in the folder `config` keeps a Task whose
/// Plan waits for its Person in Your turn (ADR 0163, decision 6): as by
/// default when it does not say, or is not there.
pub fn waits_in_inbox(config: &Path) -> bool {
    banda_look::file::read_at::<AgentsSettings>(&config.join(AgentsSettings::NAME))
        .and_then(|settings| settings.waits_in_inbox)
        .unwrap_or(true)
}

/// Whom a Task calls of those who wrote in it, as `rings` in the
/// `agents.toml` in the folder `config` says (#3425): the one who wrote
/// last when it does not say, is not there, or an engine keeps none.
pub fn rings(config: Option<&Path>) -> Rings {
    config
        .and_then(|config| {
            banda_look::file::read_at::<AgentsSettings>(&config.join(AgentsSettings::NAME))
        })
        .and_then(|settings| settings.rings)
        .unwrap_or_default()
}

/// How many turns Banda opens for one Arc a day, as `[arc] turns-a-day`
/// in the `agents.toml` in the folder `config` says: none, no bound, as
/// with no file or one that does not read.
pub fn turns_a_day(config: &Path) -> Option<u32> {
    banda_look::file::read_at::<AgentsSettings>(&config.join(AgentsSettings::NAME))
        .and_then(|settings| settings.arc?.turns_a_day)
}

/// What `file` has a session told as it opens: what its Agent signs of
/// what it publishes, as `signature` and `co-author` say, and its
/// Person's words (ADR 0165, decision 4). It signs unless the file says
/// not, and with no file; a file, or one of the two keys, that does not
/// read may have said not, so none signs by it. The words are none when
/// it says none, or none that holds more than a blank.
pub fn told(file: &Path) -> (Signs, Option<String>) {
    let Ok(text) = std::fs::read_to_string(file) else {
        let signs = if file.exists() {
            Signs::NONE
        } else {
            Signs::DEFAULT
        };
        return (signs, None);
    };
    // As the look reads it, what is wrong said in the log.
    let mut problems = Vec::new();
    let read = banda_look::file::read::<AgentsSettings>(file, &text, &mut problems);
    for problem in &problems {
        tracing::warn!(%problem, file = AgentsSettings::NAME);
    }
    let (Some(read), Ok(table)) = (read, text.parse::<toml::Table>()) else {
        return (Signs::NONE, None);
    };
    // A key the file names but that did not read may have said not: one
    // with a wrong value, or one that fell under a table's heading.
    let says = |read: Option<bool>, key: &str, default: bool| {
        read.unwrap_or(default && !names(&table, key))
    };
    let signs = Signs {
        pulls: says(read.signature, "signature", SIGNATURE),
        commits: says(read.co_author, "co-author", CO_AUTHOR),
    };
    let words = (read.instructions.as_deref())
        .and_then(banda_kernel::words)
        .filter(|words| !words.is_empty())
        .map(str::to_owned);
    (signs, words)
}

/// Whether `table` names `key`, at its top or in a table of its own.
fn names(table: &toml::Table, key: &str) -> bool {
    table.contains_key(key)
        || table
            .values()
            .filter_map(toml::Value::as_table)
            .any(|inner| names(inner, key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_look::Places;
    use banda_look::Problem;
    use banda_look::keyed::Keyed;

    fn resolved(text: Option<&str>) -> (Agents, Keyed, Vec<Problem>) {
        let folder = tempfile::tempdir().unwrap();
        if let Some(text) = text {
            std::fs::write(folder.path().join("agents.toml"), text).unwrap();
        }
        let (mut problems, mut watched) = (Vec::new(), Vec::new());
        let (agents, keyed) = banda_look::file::resolve::<AgentsSettings>(
            &Places::at(folder.path()),
            &mut problems,
            &mut watched,
        );
        assert_eq!(watched, vec![folder.path().join("agents.toml")]);
        (agents, keyed, problems)
    }

    #[test]
    fn enter_steers_unless_the_file_says_queue() {
        let (agents, keyed, problems) = resolved(None);
        assert_eq!(agents.enter, Enter::Steer);
        assert_eq!(keyed["enter"].from.layer, "defaults");
        assert!(problems.is_empty());
        let (agents, _, problems) = resolved(Some(TEMPLATE));
        assert_eq!(agents.enter, Enter::Steer);
        assert!(problems.is_empty());
        let (agents, keyed, _) = resolved(Some("\nenter = \"queue\"\n"));
        assert_eq!(agents.enter, Enter::Queue);
        assert_eq!(keyed["enter"].from.line, Some(2));
    }

    #[test]
    fn agents_sign_what_they_publish_unless_the_file_says_not() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("agents.toml");
        let signs = |text: Option<&str>| {
            if let Some(text) = text {
                std::fs::write(&file, text).unwrap();
            }
            told(&file).0
        };
        let only = |pulls, commits| Signs { pulls, commits };
        assert_eq!(signs(None), Signs::DEFAULT, "with no file");
        let unsaid = signs(Some("enter = \"queue\"\n"));
        assert_eq!(unsaid, Signs::DEFAULT, "with a file that does not say");
        // Each key says its own.
        assert_eq!(signs(Some("signature = false\n")), only(false, true));
        assert_eq!(signs(Some("co-author = false\n")), only(true, false));
        // What does not read may have said not.
        let broken = signs(Some("signature = false\nenter = \"\n"));
        assert_eq!(broken, Signs::NONE, "a file");
        let wrong = signs(Some("signature = \"false\"\nco-author = 0\n"));
        assert_eq!(wrong, Signs::NONE, "a value");
        // One key that does not read leaves the other as it is.
        assert_eq!(signs(Some("co-author = 0\n")), only(true, false));
        assert_eq!(signs(Some("signature = 0\n")), only(false, true));
        // One that fell under a table's heading said it all the same.
        let under = signs(Some("[start.claude]\nmode = \"auto\"\nco-author = false\n"));
        assert_eq!(under, only(true, false), "under a heading");
        // Its Person's words come with it.
        std::fs::write(&file, "instructions = \"Answer in Russian.\"\n").unwrap();
        let words = Some("Answer in Russian.".to_owned());
        assert_eq!(told(&file), (Signs::DEFAULT, words));
        let (_, keyed, problems) = resolved(Some("signature = false\n"));
        assert_eq!(keyed["signature"].from.line, Some(1));
        assert!(problems.is_empty());
    }

    #[test]
    fn a_thread_is_seen_after_the_focus_rests_on_it_as_the_file_says() {
        let (agents, _, _) = resolved(None);
        assert_eq!(agents.seen_after, SEEN_AFTER);
        let (agents, keyed, problems) = resolved(Some("seen-after = 0\n"));
        assert_eq!(agents.seen_after, 0.0);
        assert_eq!(keyed["seen-after"].from.line, Some(1));
        assert!(problems.is_empty());
        let (agents, _, _) = resolved(Some("seen-after = 1.5\n"));
        assert_eq!(agents.seen_after, 1.5);
        let (agents, _, _) = resolved(Some("seen-after = -3.0\n"));
        assert_eq!(agents.seen_after, 0.0, "less than none is none");
    }

    #[test]
    fn a_wrong_value_is_a_problem() {
        let (agents, _, problems) = resolved(Some("enter = \"send\"\n"));
        assert_eq!(agents.enter, Enter::Steer);
        assert_eq!(problems.len(), 1);
        assert_eq!(
            problems[0].key.as_deref(),
            Some("enter"),
            "its row shows it"
        );
    }

    #[test]
    fn a_new_thread_starts_as_the_file_says_for_its_harness() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("agents.toml");
        assert_eq!(start(&file, "claude"), Start::default(), "no file");
        let text = "[start.claude]\nmode = \"auto\"\nmodel = \"opus\"\n";
        std::fs::write(&file, text).unwrap();
        let claude = start(&file, "claude");
        assert_eq!(claude.mode, Some(Mode::Auto));
        assert_eq!(
            claude.options,
            BTreeMap::from([("model".to_owned(), OptionValue::Choice("opus".to_owned()))])
        );
        assert_eq!(start(&file, "codex"), Start::default(), "another's");
        let wrong = "enter = \"send\"\n\n[start.claude]\nmodel = \"opus\"\n";
        std::fs::write(&file, wrong).unwrap();
        assert!(
            !start(&file, "claude").options.is_empty(),
            "a wrong key elsewhere leaves the rest"
        );
    }

    #[test]
    fn start_names_the_accounts_beside_each_harness_s_own() {
        let text = "[start]\naccount = \"work\"\nfallback = \"personal\"\n\n[start.claude]\nmode = \"auto\"\n";
        let (agents, _, problems) = resolved(Some(text));
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(agents.account.as_deref(), Some("work"));
        assert_eq!(agents.fallback.as_deref(), Some("personal"));
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("agents.toml");
        std::fs::write(&file, text).unwrap();
        assert_eq!(start(&file, "claude").mode, Some(Mode::Auto));
        assert_eq!(start(&file, "account"), Start::default(), "no Harness's");
        let (agents, _, _) = resolved(None);
        assert_eq!((agents.account, agents.fallback), (None, None));
    }
}
