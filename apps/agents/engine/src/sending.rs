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
//!
//! Its command is here too (P5-3): a message sent into a Task or as the
//! first of a new one (`Send`, `send`), with how a Task starts
//! (`start_thread`) and what with, as the composer shows it (`fresh`).

use crate::arcs::NewArc;
use crate::live::Live;
use crate::model::{
    Calls, Fact, HarnessOption, ImageId, ItemId, Mode, Offer, OptionValue, Settings, SideDraft,
    ThreadId, ThreadSummary, WrittenFrom,
};
use crate::rings::Rings;
use crate::{
    Sent, arcs, effects, emit, full_access, points, questions, queue, rules, starters, store, talk,
};
use banda_kernel::{
    AgentId, Error, Fence, ModuleProject, Participant, ProjectId, Refusal, Tx, WORDS_MOST,
};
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

/// Where what a message goes with stands: the Agent, its model and what
/// it may do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "agents/")]
pub enum MessageBox {
    /// In a quiet line under the box, which holds the words alone.
    #[schemars(title = "Under the box")]
    Under,
    /// In the box's own row, beside Send.
    #[default]
    #[schemars(title = "In the box")]
    In,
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
    /// Where the model and access stand.
    #[schemars(title = "Message box", extend("x-person" = true))]
    pub message_box: Option<MessageBox>,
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
    /// Their order, the first at the top. One it leaves out stands where it does by itself.
    pub order: Vec<String>,
    /// The ones not shown.
    pub hidden: Vec<String>,
}

/// `agents.toml`'s `[arc]`: how far Banda goes for an Arc of this machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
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
    /// When something needs you: a Task asks, waits on its Plan, or
    /// fails, or an account nears its limit. What else happened it reads
    /// when you ask.
    // ADR 0207, decision 2: what the Person writes, and what the Arc
    // waits for itself, open its turn whatever this says.
    #[schemars(title = "Your Arc tells you by itself", extend("x-person" = true))]
    pub tells: Option<Tells>,
}

/// What opens an Arc's turn by itself, of its Person's Tasks' news (ADR
/// 0207, decision 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Tells {
    /// A Task that asks, waits for you on a step of its Plan or failed,
    /// and an account near its limit.
    #[default]
    #[schemars(title = "What needs me")]
    Needs,
    /// That, and a Task that ends its turn or wakes from Later.
    #[schemars(title = "Everything that happens")]
    All,
    /// Nothing: your Arc reads your Tasks when you ask it.
    #[schemars(title = "Nothing, only when I ask")]
    Asked,
}

impl Tells {
    /// Its name, as `agents.toml` writes it.
    pub fn name(self) -> &'static str {
        match self {
            Tells::Needs => "needs",
            Tells::All => "all",
            Tells::Asked => "asked",
        }
    }

    /// Whether news of `cause`, a Task at its Person's turn, or with none
    /// an account near its limit, opens the Arc's turn.
    pub fn lets(self, cause: Option<Calls>) -> bool {
        match self {
            Tells::Asked => false,
            Tells::All => true,
            Tells::Needs => !matches!(cause, Some(Calls::Done | Calls::Woke)),
        }
    }
}

impl ArcSettings {
    /// What news opens its Arc's turn: `needs` where it says none.
    pub fn tells(self) -> Tells {
        self.tells.unwrap_or_default()
    }

    /// These keys, each over `under`'s where it says none.
    fn over(self, under: ArcSettings) -> ArcSettings {
        ArcSettings {
            turns_a_day: self.turns_a_day.or(under.turns_a_day),
            tells: self.tells.or(under.tells),
        }
    }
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
    /// Where the model and access stand: in the message box, or under it.
    pub message_box: MessageBox,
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
            message_box: Some(MessageBox::default()),
            start: None,
            models: None,
            seen_after: Some(SEEN_AFTER),
            waits_in_inbox: Some(true),
            rings: Some(Rings::default()),
            // No words of the Person's.
            instructions: Some(String::new()),
            signature: Some(SIGNATURE),
            co_author: Some(CO_AUTHOR),
            // No bound on the turns a day; what needs the Person opens one.
            arc: Some(ArcSettings {
                turns_a_day: None,
                tells: Some(Tells::default()),
            }),
            details: Some(DetailsLayout::default()),
        }
    }

    fn over(self, under: Self) -> Self {
        AgentsSettings {
            enter: self.enter.or(under.enter),
            message_box: self.message_box.or(under.message_box),
            start: self.start.or(under.start),
            models: self.models.or(under.models),
            seen_after: self.seen_after.or(under.seen_after),
            waits_in_inbox: self.waits_in_inbox.or(under.waits_in_inbox),
            rings: self.rings.or(under.rings),
            instructions: self.instructions.or(under.instructions),
            signature: self.signature.or(under.signature),
            co_author: self.co_author.or(under.co_author),
            // Key by key: a file that bounds the turns keeps the default
            // of what opens one.
            arc: match (self.arc, under.arc) {
                (Some(mine), Some(under)) => Some(mine.over(under)),
                (mine, under) => mine.or(under),
            },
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
            message_box: self.message_box.unwrap_or_default(),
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

/// What Banda does for an Arc, as `[arc]` in the `agents.toml` in the
/// folder `config` says: how many turns it opens a day and for what news,
/// both unset with no file, or one that does not read, or an engine that
/// keeps none.
pub fn arc(config: Option<&Path>) -> ArcSettings {
    config
        .and_then(|config| {
            banda_look::file::read_at::<AgentsSettings>(&config.join(AgentsSettings::NAME))
        })
        .and_then(|settings| settings.arc)
        .unwrap_or_default()
}

/// What `file` has a session told as it opens: what its Agent signs of
/// what it publishes, as `signature` and `co-author` say, and its
/// Person's words (ADR 0165, decision 4). It signs unless the file says
/// not, and with no file; a file, or one of the two keys, that does not
/// read may have said not, so none signs by it. The words are none when
/// it says none, or none that holds more than a blank. And its `[arc]`,
/// as an Arc's session is told it: none set where it does not read.
pub fn told(file: &Path) -> (Signs, Option<String>, ArcSettings) {
    let Ok(text) = std::fs::read_to_string(file) else {
        let signs = if file.exists() {
            Signs::NONE
        } else {
            Signs::DEFAULT
        };
        return (signs, None, ArcSettings::default());
    };
    // As the look reads it, what is wrong said in the log.
    let mut problems = Vec::new();
    let read = banda_look::file::read::<AgentsSettings>(file, &text, &mut problems);
    for problem in &problems {
        tracing::warn!(%problem, file = AgentsSettings::NAME);
    }
    let (Some(read), Ok(table)) = (read, text.parse::<toml::Table>()) else {
        return (Signs::NONE, None, ArcSettings::default());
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
    (signs, words, read.arc.unwrap_or_default())
}

/// Whether `table` names `key`, at its top or in a table of its own.
fn names(table: &toml::Table, key: &str) -> bool {
    table.contains_key(key)
        || table
            .values()
            .filter_map(toml::Value::as_table)
            .any(|inner| names(inner, key))
}

// A message in a Task, or the first one of a new Task on a Harness. No doc:
// each Agent would pay for it.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct Send {
    /// The Task to write into, as `tasks` lists it.
    #[serde(default, rename = "task", alias = "thread")]
    #[ts(optional = nullable, rename = "thread")]
    pub(crate) thread: Option<ThreadId>,
    /// The Project of that Task, when another of your Person's: words
    /// only. An Arc starts one there on a `harness`.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub(crate) project: Option<ProjectId>,
    /// Or the Harness a new Task starts on, as `tasks` names them.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub(crate) harness: Option<String>,
    /// What you write.
    #[serde(default)]
    #[ts(as = "Option<String>", optional)]
    pub(crate) text: String,
    /// The images it carries, each added with `agents.attach` first.
    #[serde(default)]
    #[ts(as = "Option<Vec<ImageId>>", optional)]
    #[schemars(skip)]
    pub(crate) images: Vec<ImageId>,
    /// What a new Task starts with, instead of its Harness's defaults;
    /// or the Task's settings from this turn on.
    #[serde(default)]
    #[ts(optional = nullable)]
    #[schemars(skip)]
    pub(crate) settings: Option<Settings>,
    /// It goes into the turn that runs, if one does, instead of waiting
    /// for a turn of its own.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    #[schemars(skip)]
    pub(crate) steer: bool,
    /// Where the Person writes it from: their window's machine, and
    /// whether that is the Task's (ADR 0122). A window says it.
    #[serde(default)]
    #[ts(optional = nullable)]
    #[schemars(skip)]
    pub(crate) from: Option<WrittenFrom>,
    /// Whether a new Task works in a Copy of its Project's folder, a git
    /// worktree on a branch of its own, or in the folder itself, for
    /// good. Left out, as its Project's settings say; `true` is refused
    /// where the folder is no git repository.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub(crate) copy: Option<bool>,
    /// The new Task is an Arc from its first message (ADR 0185): a
    /// Person's to start, in a Project they trust.
    #[serde(default)]
    #[ts(optional = nullable)]
    #[schemars(skip)]
    pub(crate) arc: Option<NewArc>,
    /// The message of the Task it answers, by its entry: the Harness reads
    /// it first, and a window draws it as a quote over it (#2742, row 68).
    /// A window says it.
    #[serde(default)]
    #[ts(optional = nullable)]
    #[schemars(skip)]
    pub(crate) replies: Option<ItemId>,
    /// The Question in a Task that the Person is discussing in its side
    /// chat. Only its entry is kept. This never answers it (ADR 0209).
    #[serde(default)]
    #[ts(optional = nullable)]
    #[schemars(skip)]
    pub(crate) discusses: Option<ItemId>,
    /// A Person asks a side chat to draft an answer to the Question
    /// in `discusses`, or a message to its Task. Sent alone.
    #[serde(default)]
    #[ts(optional = nullable)]
    #[schemars(skip)]
    pub(crate) draft: Option<SideDraft>,
    /// The Question the Person saw waiting in the Task as they wrote. The
    /// message says no to it, just this once, if it is the Task's own
    /// Agent's and waits still (ADR 0103, decision 28). A window says it.
    #[serde(default)]
    #[ts(optional = nullable)]
    #[schemars(skip)]
    pub(crate) asked: Option<ItemId>,
}

impl Send {
    /// A draft request supplies its own words for the history. Only a
    /// Person in a side chat can make one or discuss a Question. The
    /// queue checks the Task and card as it keeps the message.
    pub(crate) fn prepare(&mut self, author: Participant) -> Result<(), Refusal> {
        if (self.discusses.is_some() || self.draft.is_some())
            && (self.thread.is_none() || !matches!(author, Participant::Person(_)))
        {
            return Err(Refusal::invalid(
                "A Person discusses a Question or asks for a draft in a side chat.",
            ));
        }
        if self.asked.is_some() && !matches!(author, Participant::Person(_)) {
            return Err(Refusal::invalid(
                "Only a Person's message says no to a Question.",
            ));
        }
        // Pictures alone, or a draft asked for, say no to nothing.
        if self.text.is_empty() {
            self.asked = None;
        }
        let Some(draft) = self.draft else {
            return rules::message::may_send(&self.text, &self.images);
        };
        if !self.text.is_empty()
            || !self.images.is_empty()
            || self.steer
            || self.replies.is_some()
            || self.settings.is_some()
        {
            return Err(Refusal::invalid("Ask for a draft on its own."));
        }
        self.text = match (draft, self.discusses) {
            (SideDraft::Message, None) => "You asked for a draft message",
            (SideDraft::Answer { .. }, Some(_)) => "You asked for a draft answer",
            _ => {
                return Err(Refusal::invalid(
                    "Choose a Question only for a draft answer.",
                ));
            }
        }
        .to_owned();
        Ok(())
    }
}

/// The message of `author`'s says no to the Question they `saw` in its
/// Thread, if they saw one and it takes such a no
/// ([`questions::says_no`]); the Arcs that pointed at it hear it, as of an
/// answer given by itself.
pub(crate) fn says_no(
    tx: &mut Tx<'_>,
    live: &Live,
    author: Participant,
    here: ProjectId,
    saw: Option<(ThreadId, ItemId)>,
) -> Result<(), Error> {
    if let Some((thread, asked)) = saw
        && questions::says_no(tx, live, author, thread, asked)?
    {
        points::tell(tx, here, asked)?;
    }
    Ok(())
}

/// What a Person writes to an Agent: text, images, or both.
pub(crate) struct Message {
    pub(crate) text: String,
    pub(crate) images: Vec<ImageId>,
}

/// Where a message goes: into a Thread, or into a new one on a Harness.
pub(crate) enum Target {
    Thread(ThreadId),
    /// A new Thread on a Harness, what its entry starts one with, and the
    /// Arc it is, in its Project, if it is one.
    New(
        String,
        Box<Start>,
        Option<Box<(arcs::NewArc, ModuleProject)>>,
    ),
}

/// What a new Thread on `harness` starts with, as the composer shows it:
/// its entry's `start`, over what the Harness offers; and that offer, with
/// the Harness's own values, not an earlier Thread's (ADR 0114).
pub(crate) fn fresh(
    sql: &rusqlite::Connection,
    harness: &str,
    start: &Start,
    fence: &Fence,
) -> Result<(Settings, Offer), Error> {
    // The Project's own, with its folder's commands and skills, and the
    // options with their own values a new session of the entry offered on
    // the machine; or either alone.
    let own = start.offered.as_ref();
    let offer = match store::latest_offer(sql, harness)? {
        Some(mut here) => {
            if let Some(own) = own {
                here.options.clone_from(&own.options);
                here.cli.clone_from(&own.cli);
            }
            Some(here)
        }
        None => own.cloned(),
    };
    let settings = start.over(
        offer.as_ref(),
        full_access::unchosen(fence, start.own_modes),
    );
    // With neither, another account's of its Harness, to show only.
    let offer = offer.unwrap_or_else(|| Offer {
        options: start.borrowed.clone().unwrap_or_default(),
        ..Offer::default()
    });
    Ok((settings, offer))
}

/// Refused where `thread` is closed for everyone (#3425): it takes no
/// message, a Person's nor an Agent's, but one that `answers` what its own
/// Agent asked, which goes back whatever it does.
pub(crate) fn may_take(
    sql: &rusqlite::Connection,
    thread: ThreadId,
    answers: bool,
) -> Result<(), Error> {
    match answers {
        true => Ok(()),
        false => crate::marks::open(sql, thread),
    }
}

/// A message in a Thread, or the first of a new Thread on a Harness, and
/// a turn that waits behind the Thread's earlier turns; or, to `steer`, a
/// message into the turn that runs, if one does. A new Thread starts with
/// `settings`; an existing one changes to them, if they are given. It
/// `replies` to a message of the same Thread, if it names one. `by`
/// says how another Thread's Agent wrote it, and from which Thread: then
/// the rules of ADR 0019 (decision 4) say whether it may; a Task of
/// another Project it names too, and the message keeps that. Only a Person's
/// word joins the turn that runs or lets a held queue go on. `fence` is the
/// fence as it stands, which a new Thread's mode follows and a mode chosen
/// is marked with (ADR 0083).
pub(crate) fn send(
    tx: &mut Tx<'_>,
    author: Participant,
    target: Target,
    Message { text, images }: Message,
    (settings, steer, links): (Option<Settings>, bool, queue::Links),
    by: Option<talk::By>,
    fence: &Fence,
) -> Result<Sent, Error> {
    let from_thread = by.as_ref().map(|by| by.thread);
    let images = store::unsent_images(tx.sql(), &images, author)?;
    rules::message::may_carry(&images)?;
    let (thread, agent) = match target {
        Target::Thread(id) => {
            let (title, agent) = store::title_and_agent(tx.sql(), id)?
                .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
            let answers =
                (by.as_ref()).is_some_and(|by| by.opener == crate::model::Opener::Answered);
            may_take(tx.sql(), id, answers)?;
            if let Some(by) = &by {
                by.may_write(tx, id, &title)?;
            }
            if let Some(replies) = links.replies {
                queue::may_reply(tx.sql(), id, replies)?;
            }
            if let Some(settings) = settings {
                full_access::configure(tx, author, id, settings, fence, None)?;
            }
            (id, agent)
        }
        Target::New(harness, start, arc) => {
            let given = arc.as_ref().map(|arc| arc.0.named()).transpose()?;
            let given = given.flatten();
            let named = given.is_some();
            let title = given.unwrap_or_else(|| rules::message::title(&text, &images));
            // An Agent's new Thread is the child of the Thread it writes
            // from (ADR 0098, decision 24).
            let of = (ThreadId::new(), title, from_thread);
            let (thread, agent) = start_new(tx, author, (harness, &start), of, settings, fence)?;
            if let Some(arc) = arc {
                let (arc, project) = *arc;
                // Trusted now, not as its Copy began to be made.
                arcs::start(tx, author, project.trusted(), thread, arc)?;
                if named {
                    store::settle_title(tx.sql(), thread)?;
                }
            }
            (thread, agent)
        }
    };
    let message = effects::Message { text, images };
    queue::post(
        tx,
        author,
        (thread, agent),
        message,
        match steer {
            true => queue::Goes::Steers,
            false => queue::Goes::Waits,
        },
        by,
        links,
    )
}

/// A new Thread on `harness` by `author`, as `of` names it: its ID, its
/// title and the Thread whose Agent started it. With `settings` no one
/// chose, as the composer would have shown it, from its entry's `start`;
/// in the Copy `start` names, never one another Thread works in.
pub(crate) fn start_new(
    tx: &mut Tx<'_>,
    author: Participant,
    (harness, start): (String, &Start),
    (id, title, parent): (ThreadId, String, Option<ThreadId>),
    settings: Option<Settings>,
    fence: &Fence,
) -> Result<(ThreadId, AgentId), Error> {
    let settings = match settings {
        // An own mode picked in its draft sets the mode, as it would in
        // a Thread there is.
        Some(settings) => full_access::own_mode_kept(&Settings::default(), settings, &[]),
        None => fresh(tx.sql(), &harness, start, fence)?.0,
    };
    let chosen = full_access::chosen(settings.mode, fence);
    // Its Copy was made for it: one a Thread works in already, by a name
    // that happened to be the same, is not its own.
    if let Some(copy) = &start.copy
        && store::threads_in_copy(tx.sql(), copy)? > 0
    {
        return Err(Refusal::conflict(format!(
            "Another Task works in the Copy {copy}: send it again for a Copy of its own."
        ))
        .into());
    }
    let copy = start.copy.as_deref();
    let of = Starting {
        id,
        harness,
        title,
        parent,
        copy,
        side_of: None,
    };
    start_thread(tx, author, of, &settings, chosen)
}

/// What a Thread is as it starts, and stays: its ID, its Harness, its
/// first title, the Thread whose Agent started it, and the Copy it works
/// in.
pub(crate) struct Starting<'a> {
    pub(crate) id: ThreadId,
    pub(crate) harness: String,
    pub(crate) title: String,
    pub(crate) parent: Option<ThreadId>,
    pub(crate) copy: Option<&'a str>,
    /// The Task it is a side chat of (`sides.rs`).
    pub(crate) side_of: Option<ThreadId>,
}

/// A new Thread as `of` says it, and its own Agent, the only one: in
/// `settings`, its Full access marked as `chosen` (ADR 0083). A Copy
/// another Thread works in is not its own to take.
pub(crate) fn start_thread(
    tx: &mut Tx<'_>,
    author: Participant,
    Starting {
        id,
        harness,
        title,
        parent,
        copy,
        side_of,
    }: Starting<'_>,
    settings: &Settings,
    chosen: Option<full_access::Chosen>,
) -> Result<(ThreadId, AgentId), Error> {
    let summary = ThreadSummary {
        id,
        harness,
        title,
        updated_at: tx.now(),
        was: None,
        copy: copy.map(str::to_owned),
        plan: Vec::new(),
        kind: Default::default(),
        main: false,
    };
    let agent = AgentId::new();
    store::insert_thread(tx.sql(), &summary, agent, author, settings)?;
    store::set_full_access(tx.sql(), summary.id, chosen)?;
    if let Some(parent) = parent {
        store::set_parent(tx.sql(), summary.id, parent)?;
    }
    if let Participant::Agent(_) = author {
        starters::keep(tx.sql(), summary.id, author)?;
    }
    if let Some(copy) = copy {
        store::set_copy(tx.sql(), summary.id, copy)?;
    }
    let fact = Fact::ThreadStarted {
        plan_mode: settings.plan,
        thread: summary.id,
        title: summary.title,
        harness: Some(summary.harness),
        agent: Some(agent),
        parent,
        copy: summary.copy,
        side_of,
    };
    emit(tx, author, summary.id, &fact)?;
    Ok((summary.id, agent))
}

#[cfg(test)]
mod tests {
    use super::*;

    use banda_look::Places;
    use banda_look::Problem;
    use banda_look::keyed::Keyed;

    /// Words say no to the Question their Person saw; pictures alone, and a
    /// draft asked for, say no to nothing (#4071).
    #[test]
    fn only_words_say_no_to_a_question() {
        let (author, asked) = (
            Participant::Person(banda_kernel::PersonId::new()),
            ItemId::new(),
        );
        let says_no = |more: serde_json::Value| {
            let mut said = serde_json::json!({ "thread": ThreadId::new(), "asked": asked });
            (said.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
            let mut send: Send = serde_json::from_value(said).unwrap();
            send.prepare(author).unwrap();
            send.asked == Some(asked)
        };
        assert!(says_no(serde_json::json!({ "text": "no, this" })));
        let picture = serde_json::json!({ "text": "", "images": [ImageId::new()] });
        assert!(!says_no(picture));
        let draft = serde_json::json!({ "text": "", "draft": { "kind": "message" } });
        assert!(!says_no(draft));
    }

    /// What each of `[arc] tells` lets open an Arc's turn (ADR 0207,
    /// decision 2): `needs` all but a turn that ended well and a Task that
    /// woke, `all` everything, `asked` nothing; none is `needs`.
    #[test]
    fn each_tells_lets_in_its_news() {
        let news = [
            Some(Calls::Asking),
            Some(Calls::Held),
            Some(Calls::Failed),
            None,
            Some(Calls::Done),
            Some(Calls::Woke),
        ];
        let lets = |tells: Tells| news.map(|one| tells.lets(one));
        assert_eq!(lets(Tells::Needs), [true, true, true, true, false, false]);
        assert_eq!(lets(Tells::All), [true; 6]);
        assert_eq!(lets(Tells::Asked), [false; 6]);
        assert_eq!(ArcSettings::default().tells(), Tells::Needs);
    }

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
    fn the_model_stands_in_the_message_box_unless_the_file_says_under() {
        let (agents, keyed, problems) = resolved(None);
        assert_eq!(agents.message_box, MessageBox::In);
        assert_eq!(keyed["message-box"].from.layer, "defaults");
        assert!(problems.is_empty());
        let (agents, _, problems) = resolved(Some(TEMPLATE));
        assert_eq!(agents.message_box, MessageBox::In);
        assert!(problems.is_empty());
        let (agents, keyed, _) = resolved(Some("\nmessage-box = \"under\"\n"));
        assert_eq!(agents.message_box, MessageBox::Under);
        assert_eq!(keyed["message-box"].from.line, Some(2));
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
        assert_eq!(told(&file), (Signs::DEFAULT, words, ArcSettings::default()));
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
