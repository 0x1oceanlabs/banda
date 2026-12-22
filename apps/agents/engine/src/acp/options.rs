//! A session's options and modes: what it runs with, and how a Thread's
//! settings become them. They become the session's options when a turn
//! starts ([`Session::settle`]): the mode maps onto the Harness's own modes
//! where it has Claude Code's or Codex's, never freer than the one chosen.

use super::*;
use crate::model::{OwnMode, Shield};

/// What a session runs with, as the Harness last said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Running {
    /// The Harness has modes of its own and enforces the Thread's mode.
    pub native: bool,
    /// The mode it runs in, when that is one of Banda's.
    pub mode: Option<Mode>,
    /// Its own mode that runs, by its id, but its plan: a Harness with
    /// modes of its own.
    pub own: Option<String>,
    /// Whether this native Harness has no `FullAccess` mode of its own
    /// that Banda may bridge (such as Antigravity, whose freest mode is
    /// `auto` or `accept-edits`, not Claude Code without bypass over its
    /// safety classifier) and currently runs in its freest offered mode,
    /// so Banda fulfills `FullAccess` by answering its permission requests.
    pub bridges_full_access: bool,
    /// It plans before it changes anything.
    pub plan: bool,
    /// Its options, and whether it can plan. Its slash commands and
    /// skills are not here: see `commands`.
    pub offer: Offer,
    /// The commands it said, or `None` before it has: a session that has
    /// not said them yet leaves the Thread's.
    pub commands: Option<Commands>,
    /// The model it runs, by name, as [`lane_runs`] says it.
    pub model: Option<String>,
}

impl Running {
    /// Whether Banda should answer permission requests on the Harness's
    /// behalf for `wanted` (non-native Harnesses, or a native Harness that
    /// bridges `FullAccess` outside plan mode). A mode of the Harness's
    /// own Banda does not know, the Thread's `own`, the Harness enforces,
    /// and Banda answers nothing for it (ADR 0200, decision 2).
    pub(crate) fn answers_by_mode(&self, wanted: Mode, own: Option<&str>) -> bool {
        let unknown =
            |own: &str| (self.offer.modes.iter()).any(|m| m.id == own && m.shield.is_none());
        (!self.native && !own.is_some_and(unknown))
            || (wanted == Mode::FullAccess && !self.plan && self.bridges_full_access)
    }

    /// The mode it runs in, the Thread's settings being `wanted`: Full
    /// access Banda bridges is Full access, and a mode of its own Banda
    /// does not know is none of Banda's.
    pub(crate) fn in_effect(&self, wanted: &Settings) -> Option<Mode> {
        let (mode, own) = (wanted.mode, wanted.own_mode.as_deref());
        self.answers_by_mode(mode, own)
            .then_some(mode)
            .or(self.mode)
    }
}

/// What a session said a message can ask it to run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Commands {
    pub slash_commands: Vec<SlashCommand>,
    pub skills: Vec<Skill>,
    /// The skills it runs as slash commands, as Claude Code does.
    pub slashed: Vec<String>,
}

/// Each mode as the Harnesses with modes of their own name it: Claude
/// Code's first, then Codex's, then Antigravity's; from the strictest to
/// the freest.
const MODES: [(Mode, [&str; 3]); 4] = [
    (Mode::Supervised, ["default", "read-only", "default"]),
    (
        Mode::AcceptEdits,
        ["acceptEdits", "workspace-write", "accept-edits"],
    ),
    (Mode::Auto, ["auto", "agent", "auto"]),
    (
        Mode::FullAccess,
        [
            "bypassPermissions",
            "agent-full-access",
            "bypassPermissions",
        ],
    ),
];
/// Antigravity's column in [`MODES`].
const ANTIGRAVITY: usize = 2;
/// Banda's own rows, by its words for its modes, where it answers an
/// Agent's Questions itself: all three for an Agent with no modes of its
/// own, the last for one whose Full access Banda bridges (ADR 0200,
/// decision 6).
const BANDA_ROWS: [(Mode, &str, &str); 3] = [
    (Mode::Supervised, "supervised", "Ask me"),
    (Mode::AcceptEdits, "accept_edits", "Accept edits"),
    (Mode::FullAccess, "full_access", "Never ask"),
];
/// Planning: one of Claude Code's modes, and Codex's collaboration mode.
const PLAN: &str = "plan";
const WORKING: &str = "default";
const COLLABORATION: &str = "collaboration_mode";
/// What each session has said of itself.
pub(super) type Learned = Arc<Mutex<HashMap<acp::SessionId, Known>>>;

/// A session's options, and whether its modes are Claude Code's or Codex's:
/// decided by the list it opened with, so a later list that leaves the modes
/// out does not change who keeps to the Thread's mode. And what it last
/// said it has used and which slash commands it takes, which may come
/// between turns: Claude Code sends its slash commands just after the
/// session opens.
#[derive(Clone, Default)]
pub(super) struct Known {
    pub(super) native: bool,
    pub(super) options: Vec<acp::SessionConfigOption>,
    pub(super) usage: Option<Usage>,
    /// The commands it said, or `None` before it has.
    pub(super) said: Option<Vec<acp::AvailableCommand>>,
    /// The folder it works in, where its project's skills are.
    pub(super) folder: Option<PathBuf>,
    /// What it said, its skills told by their files: read again only as
    /// what it said or its folder changes, which may come in either order.
    commands: Option<Commands>,
    /// While Banda sets one of its options: what it says it runs then is
    /// Banda's change, not one of its own.
    pub(super) setting: bool,
}

impl Known {
    pub(super) fn new(options: Vec<acp::SessionConfigOption>) -> Known {
        Known {
            native: native(&options),
            options,
            ..Known::default()
        }
    }

    pub(super) fn read_commands(&mut self) {
        self.commands = (self.said.as_ref()).map(|said| commands(said, self.folder.as_deref()));
    }
}

/// Changes what is known of `session`, from nothing if it is new.
pub(super) fn update<R>(
    learned: &Learned,
    session: &acp::SessionId,
    change: impl FnOnce(&mut Known) -> R,
) -> R {
    change(learned.lock().unwrap().entry(session.clone()).or_default())
}

/// Keeps the options a session opened with, in `folder`.
pub(super) fn opened(
    learned: &Learned,
    session: &acp::SessionId,
    now: Vec<acp::SessionConfigOption>,
    folder: &Path,
) {
    update(learned, session, |known| {
        known.native = native(&now);
        known.options = now;
        known.folder = Some(folder.to_owned());
        known.read_commands();
    });
}

/// Keeps a session's newest options. An empty list, which is what an update
/// that cannot be read becomes, keeps the last.
pub(super) fn learn(
    learned: &Learned,
    session: &acp::SessionId,
    now: Vec<acp::SessionConfigOption>,
) -> Known {
    learn_in(&mut learned.lock().unwrap(), session, now).clone()
}

fn learn_in<'a>(
    all: &'a mut HashMap<acp::SessionId, Known>,
    session: &acp::SessionId,
    now: Vec<acp::SessionConfigOption>,
) -> &'a mut Known {
    let known = all
        .entry(session.clone())
        .or_insert_with(|| Known::new(Vec::new()));
    if known.options.is_empty() && !known.native {
        known.native = native(&now);
    }
    if !now.is_empty() {
        known.options = now;
    }
    known
}

/// What a session ran and what it runs, as it says new options by
/// itself; a change Banda is setting is no change of its own.
pub(super) fn learn_said(
    learned: &Learned,
    session: &acp::SessionId,
    now: Vec<acp::SessionConfigOption>,
) -> (Running, Running) {
    let mut all = learned.lock().unwrap();
    let ran = (all.get(session))
        .filter(|known| !known.setting)
        .map(running);
    let now = running(learn_in(&mut all, session, now));
    (ran.unwrap_or_else(|| now.clone()), now)
}

/// The choices a choice option offers, in its order; none for any other.
fn choices(option: &acp::SessionConfigOption) -> Vec<&acp::SessionConfigSelectOption> {
    let acp::SessionConfigKind::Select(select) = &option.kind else {
        return Vec::new();
    };
    match &select.options {
        acp::SessionConfigSelectOptions::Ungrouped(choices) => choices.iter().collect(),
        acp::SessionConfigSelectOptions::Grouped(groups) => {
            groups.iter().flat_map(|g| &g.options).collect()
        }
        _ => Vec::new(),
    }
}

/// The values a choice option offers; none for any other.
pub(super) fn values(option: &acp::SessionConfigOption) -> Vec<&str> {
    choices(option).into_iter().map(|c| &*c.value.0).collect()
}

/// The model a session offers that is `wanted`, where it names it
/// otherwise: Claude Code has called one model `fable` and
/// `claude-fable-5-2` in turn, and a Task chosen under one word goes on
/// with that model under the other. Its own word first; else the model
/// whose name the word ends with, as `claude-fable-5-2` ends with "Fable
/// 5.2"; else the newest whose word holds it, as `claude-fable-5-2` holds
/// `fable`. Never the Harness's `default`, which moves on by itself.
fn same_model<'a>(option: &'a acp::SessionConfigOption, wanted: &str) -> Option<&'a str> {
    let offered = choices(option);
    if let Some(own) = offered.iter().find(|c| *c.value.0 == *wanted) {
        return Some(&own.value.0);
    }
    let slug = |name: &str| {
        let words = name
            .to_lowercase()
            .replace(|c: char| !c.is_alphanumeric(), " ");
        words.split_whitespace().collect::<Vec<_>>().join("-")
    };
    let models = || (offered.iter()).filter(|c| *c.value.0 != *DEFAULT_MODEL);
    let named = models().find(|c| {
        let name = slug(&c.name);
        !name.is_empty() && (wanted == name || wanted.ends_with(&format!("-{name}")))
    });
    let holds = || {
        (models())
            .filter(|c| c.value.0.split('-').any(|word| word == wanted))
            .max_by(|a, b| a.value.0.cmp(&b.value.0))
    };
    named.or_else(holds).map(|c| &*c.value.0)
}

fn current(option: &acp::SessionConfigOption) -> Option<OptionValue> {
    match &option.kind {
        acp::SessionConfigKind::Select(select) => {
            Some(OptionValue::Choice(select.current_value.0.to_string()))
        }
        acp::SessionConfigKind::Boolean(toggle) => Some(OptionValue::Toggle(toggle.current_value)),
        _ => None,
    }
}

fn category(option: &acp::SessionConfigOption) -> Option<String> {
    let word = serde_json::to_value(option.category.as_ref()?).ok()?;
    word.as_str().map(str::to_owned)
}

/// What a sub-agent's session runs with, as its options say: the name of
/// the model it runs on, and its role, Claude Code's `agent` option. The
/// model is named as the Thread's picker names it: Claude Code's
/// "Default (recommended)" by the model it stands for, "Opus 5.5", so a
/// row tells it from its parent's by one name (ADR 0103, decision 15).
pub(super) fn lane_runs(options: &[acp::SessionConfigOption]) -> (Option<String>, Option<String>) {
    /// The value an option is set to, and its choice, if it lists one.
    fn chosen(
        option: &acp::SessionConfigOption,
    ) -> Option<(String, Option<&acp::SessionConfigSelectOption>)> {
        let acp::SessionConfigKind::Select(select) = &option.kind else {
            return None;
        };
        let now = &select.current_value;
        let choice = match &select.options {
            acp::SessionConfigSelectOptions::Ungrouped(choices) => {
                choices.iter().find(|c| c.value == *now)
            }
            acp::SessionConfigSelectOptions::Grouped(groups) => (groups.iter())
                .flat_map(|g| &g.options)
                .find(|c| c.value == *now),
            _ => None,
        };
        Some((now.0.to_string(), choice))
    }
    let model = (options.iter())
        .find(|o| o.category == Some(acp::SessionConfigOptionCategory::Model))
        .and_then(chosen)
        .map(|(value, choice)| match choice {
            Some(choice) => match (&*choice.value.0, &choice.description) {
                (DEFAULT_MODEL, Some(model)) => model.clone(),
                _ => choice.name.clone(),
            },
            None => value,
        });
    let role = (options.iter())
        .find(|o| &*o.id.0 == AGENT)
        .and_then(chosen)
        .map(|(value, _)| value);
    (model, role)
}

/// Claude Code's model choice that stands for another, which its
/// description names: "Default (recommended)", "Opus 5.5".
const DEFAULT_MODEL: &str = "default";

/// Claude Code's option for the kind of agent a session is, which a
/// sub-agent's session says.
const AGENT: &str = "agent";

/// The Harness's own permission modes.
pub(super) fn is_mode(option: &acp::SessionConfigOption) -> bool {
    option.category == Some(acp::SessionConfigOptionCategory::Mode)
}

/// Codex's switch between planning and working.
fn is_collaboration(option: &acp::SessionConfigOption) -> bool {
    &*option.id.0 == COLLABORATION || category(option).as_deref() == Some(COLLABORATION)
}

/// Banda's mode for one of the modes Banda knows by its id, its shield
/// (ADR 0200); none for any other.
pub fn mode_of(value: &str) -> Option<Mode> {
    (MODES.iter())
        .find(|(_, values)| values.contains(&value))
        .map(|(mode, _)| *mode)
        .or_else(|| {
            (BANDA_ROWS.iter())
                .find(|(_, id, _)| *id == value)
                .map(|(mode, ..)| *mode)
        })
}

/// The known Harness whose mode values `offers` carry — Claude Code (`0`),
/// Codex (`1`) or Antigravity (`2`) — told by the two strictest, which
/// each offers always. Another Harness's mode named `default` is not
/// enough.
fn harness_of(offers: &[&str]) -> Option<usize> {
    (0..3).find(|&harness| {
        MODES[..2]
            .iter()
            .all(|(_, names)| offers.contains(&names[harness]))
    })
}

/// Whether the Harness has modes Banda knows: Claude Code's, Codex's or
/// Antigravity's, told by the two strictest, which each offers always.
/// Another Harness's mode named `default` is not enough.
pub(super) fn native(options: &[acp::SessionConfigOption]) -> bool {
    options
        .iter()
        .find(|o| is_mode(o))
        .is_some_and(|modes| harness_of(&values(modes)).is_some())
}

/// What a session runs with, from its options.
pub(super) fn running(known: &Known) -> Running {
    let (native, options) = (known.native, &known.options);
    let modes = options.iter().find(|o| is_mode(o));
    let collaboration = options.iter().find(|o| is_collaboration(o));
    let now = |option: Option<&acp::SessionConfigOption>| match option.and_then(current) {
        Some(OptionValue::Choice(value)) => Some(value),
        _ => None,
    };
    let (mode_now, planning_now) = (now(modes), now(collaboration));
    let own = (mode_now.clone()).filter(|now| now != PLAN);
    let plans = [modes, collaboration]
        .into_iter()
        .flatten()
        .any(|o| values(o).contains(&PLAN));
    let mut offered: Vec<HarnessOption> = options
        .iter()
        .filter(|o| !is_mode(o) && !(native && is_collaboration(o)))
        .filter_map(harness_option)
        .collect();
    let rank = |o: &HarnessOption| match o.category.as_deref() {
        Some("model") => 0,
        Some("thought_level") => 1,
        Some("model_config") => 2,
        _ => 3,
    };
    offered.sort_by_key(rank);
    // Banda's word for it, where Banda knows its modes: Gemini's `default`
    // is none of Claude Code's.
    let mode = mode_now.as_deref().and_then(mode_of).filter(|_| native);
    let offers = modes.map(values);
    let offers_mode = |wanted| {
        offers
            .as_deref()
            .is_some_and(|vs| vs.iter().any(|v| mode_of(v) == Some(wanted)))
    };
    let offers_auto = offers_mode(Mode::Auto);
    // Antigravity has no FullAccess mode over ACP (its freest is `auto`, or
    // `accept-edits` on older CLIs), so Banda bridges Full access over its
    // freest mode. Claude Code without bypassPermissions still offers `auto`
    // and never bridges over its safety classifier.
    let may_bridge = native
        && offers.as_deref().is_some_and(|vs| {
            !offers_mode(Mode::FullAccess) && (!offers_auto || harness_of(vs) == Some(ANTIGRAVITY))
        });
    let freest = if offers_auto {
        Mode::Auto
    } else {
        Mode::AcceptEdits
    };
    let bridges_full_access = may_bridge && mode == Some(freest);
    let banda = |rows: &[(Mode, &str, &str)]| -> Vec<OwnMode> {
        (rows.iter())
            .map(|&(mode, id, name)| OwnMode {
                id: id.to_owned(),
                name: name.to_owned(),
                about: None,
                shield: Some(mode.into()),
            })
            .collect()
    };
    let listed = match modes {
        // Where Banda bridges Full access, its own row stands for it (ADR
        // 0200, decision 6).
        // Modes Banda does not know are listed by their names, with no
        // shield.
        Some(modes) => {
            let mut listed = own_modes(modes, native);
            if may_bridge {
                listed.extend(banda(&BANDA_ROWS[2..]));
            }
            listed
        }
        // A Harness with no modes: Banda's rows, by which it answers.
        None if !native => banda(&BANDA_ROWS),
        // A Harness of known modes that said none this time.
        None => Vec::new(),
    };
    Running {
        native,
        mode,
        own: own.clone(),
        bridges_full_access,
        plan: native
            && [mode_now, planning_now]
                .iter()
                .any(|v| v.as_deref() == Some(PLAN)),
        offer: Offer {
            options: offered,
            modes: listed,
            own,
            plans: native && plans,
            slash_commands: Vec::new(),
            skills: Vec::new(),
            no_images: false,
            outdated: None,
            cli: None,
        },
        commands: known.commands.clone(),
        model: lane_runs(&known.options).0,
    }
}

/// The commands a session in `folder` said, its slash commands apart
/// from its skills: Codex says each of its skills as a command named `$`
/// and the skill's name, which a message names anywhere in its text.
/// Claude Code says its skills as slash commands: one whose `SKILL.md` is
/// in the folder or the home folder is a skill too (issue #149).
fn commands(said: &[acp::AvailableCommand], folder: Option<&Path>) -> Commands {
    let home = dirs::home_dir();
    let mut commands = Commands::default();
    for command in said {
        let skill = |name: &str| Skill {
            name: name.to_owned(),
            description: command.description.clone(),
        };
        match command.name.strip_prefix('$') {
            Some("") => {}
            Some(name) => commands.skills.push(skill(name)),
            None => {
                if crate::skills::file(&command.name, folder, home.as_deref()).is_some() {
                    commands.skills.push(skill(&command.name));
                    commands.slashed.push(command.name.clone());
                }
                commands.slash_commands.push(slash_command(command));
            }
        }
    }
    commands
}

fn slash_command(command: &acp::AvailableCommand) -> SlashCommand {
    SlashCommand {
        name: command.name.clone(),
        description: command.description.clone(),
        hint: match &command.input {
            Some(acp::AvailableCommandInput::Unstructured(input)) => Some(input.hint.clone()),
            _ => None,
        },
    }
}

/// The Agent's own modes in its mode option, in its order, each with the
/// shield Banda knows it by; not the one it plans in, which Banda's Plan
/// stands for (ADR 0200, decision 7).
fn own_modes(option: &acp::SessionConfigOption, known: bool) -> Vec<OwnMode> {
    (choices(option).into_iter())
        .filter(|c| &*c.value.0 != PLAN)
        .map(|c| OwnMode {
            id: c.value.0.to_string(),
            name: c.name.clone(),
            about: c.description.clone(),
            shield: (mode_of(&c.value.0).filter(|_| known)).map(Shield::from),
        })
        .collect()
}

fn harness_option(option: &acp::SessionConfigOption) -> Option<HarnessOption> {
    let choices = choices(option);
    let category = category(option);
    let levels = category.as_deref() == Some("thought_level");
    Some(HarnessOption {
        id: option.id.0.to_string(),
        name: option.name.clone(),
        description: option.description.clone(),
        value: current(option)?,
        choices: choices
            .into_iter()
            .map(|c| OptionChoice {
                value: c.value.0.to_string(),
                name: levels
                    .then(|| level_name(&c.value.0))
                    .flatten()
                    .map_or_else(|| c.name.clone(), str::to_owned),
                description: c.description.clone(),
                preview: None,
            })
            .collect(),
        category,
    })
}

/// The effort levels from the least, by the words Codex has for them,
/// each with its name, the same from each Harness: Claude Code says
/// "Xhigh".
const LEVELS: [(&str, &str); 7] = [
    ("none", "None"),
    ("minimal", "Minimal"),
    ("low", "Low"),
    ("medium", "Medium"),
    ("high", "High"),
    ("xhigh", "Extra high"),
    ("max", "Max"),
];
/// No thinking at all: not a level a short run is lowered to, as some
/// models take none.
const NO_THINKING: &str = "none";

/// An effort level's name, the same from each Harness.
fn level_name(value: &str) -> Option<&'static str> {
    LEVELS
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, name)| *name)
}

/// The effort option among `options`, by its id and name, and the least
/// level it offers, but for `none`; none when it has no effort, offers
/// no level Banda knows, or is at the least already.
pub(super) fn least_effort(
    options: &[acp::SessionConfigOption],
) -> Option<(String, String, String)> {
    let effort = (options.iter())
        .find(|o| o.category == Some(acp::SessionConfigOptionCategory::ThoughtLevel))?;
    let offers = values(effort);
    let (least, _) = (LEVELS.iter())
        .filter(|(level, _)| *level != NO_THINKING)
        .find(|(level, _)| offers.contains(level))?;
    match current(effort) {
        Some(OptionValue::Choice(now)) if now == *least => None,
        _ => Some((
            effort.id.0.to_string(),
            effort.name.clone(),
            least.to_string(),
        )),
    }
}

/// The value `option` should have for a session to run as `wanted`, if it
/// offers one.
fn wanted_value(
    option: &acp::SessionConfigOption,
    native: bool,
    wanted: &Settings,
) -> Option<OptionValue> {
    let offers = values(option);
    let choice = |value: &str| {
        offers
            .contains(&value)
            .then(|| OptionValue::Choice(value.to_owned()))
    };
    if native && is_mode(option) {
        if wanted.plan && offers.contains(&PLAN) {
            return choice(PLAN);
        }
        // The Agent's own mode chosen. Each writer of the settings keeps
        // its shield the Thread's mode (`full_access::own_mode_kept`);
        // this holds it too, so a freer own mode never runs past it.
        if let Some(own) = wanted.own_mode.as_deref()
            && own != PLAN
            && mode_of(own).is_none_or(|shield| shield == wanted.mode)
            && let Some(own) = choice(own)
        {
            return Some(own);
        }
        // The chosen mode, or else the freest one below it.
        let at = MODES.iter().position(|(m, _)| *m == wanted.mode)?;
        return MODES[..=at]
            .iter()
            .rev()
            .flat_map(|(_, values)| values)
            .find_map(|value| choice(value));
    }
    if native && is_collaboration(option) {
        return choice(if wanted.plan { PLAN } else { WORKING });
    }
    // A mode of its own Banda does not know, picked; or else the Task's
    // value of the option, as an older Task keeps it; or else its first,
    // so one let go of runs no more.
    if is_mode(option) {
        if let Some(own) = wanted.own_mode.as_deref().and_then(choice) {
            return Some(own);
        }
        if !wanted.options.contains_key(&*option.id.0) {
            return offers.first().and_then(|first| choice(first));
        }
    }
    match (wanted.options.get(&*option.id.0)?, &option.kind) {
        (OptionValue::Choice(value), acp::SessionConfigKind::Select(_)) if is_model(option) => {
            same_model(option, value).and_then(choice)
        }
        (OptionValue::Choice(value), acp::SessionConfigKind::Select(_)) => choice(value),
        (OptionValue::Toggle(on), acp::SessionConfigKind::Boolean(_)) => {
            Some(OptionValue::Toggle(*on))
        }
        _ => None,
    }
}

fn is_model(option: &acp::SessionConfigOption) -> bool {
    option.category == Some(acp::SessionConfigOptionCategory::Model)
}

/// The model a Task keeps, `wanted`'s, against what its session runs
/// once it is settled, `known`: the option's ID and the word the session
/// runs it by, when the Task keeps another word for it, or a model the
/// session offers under none, which it then names. The Task keeps what
/// runs, so the window shows it and a missing model is said once.
pub(super) fn kept_model(known: &Known, wanted: &Settings) -> Option<KeptModel> {
    let option = known.options.iter().find(|o| is_model(o))?;
    let Some(OptionValue::Choice(value)) = wanted.options.get(&*option.id.0) else {
        return None;
    };
    let Some(OptionValue::Choice(now)) = current(option) else {
        return None;
    };
    if *value == now {
        return None;
    }
    let missing = same_model(option, value).is_none().then(|| value.clone());
    Some(KeptModel {
        option: option.id.0.to_string(),
        value: now,
        missing,
    })
}

/// What a Task keeps as its model, by [`kept_model`].
#[derive(Debug, PartialEq)]
pub struct KeptModel {
    pub option: String,
    pub value: String,
    /// The model it chose that its session offers under no word.
    pub missing: Option<String>,
}

/// The next option to set for a session to run as `wanted`: the mode, the
/// plan, the model, then the rest in the Harness's order. `tried` are the
/// options set already this time.
pub(super) fn next_change(
    known: &Known,
    wanted: &Settings,
    tried: &[String],
) -> Option<(String, acp::SessionConfigOptionValue)> {
    let (native, options) = (known.native, &known.options);
    let order = |o: &acp::SessionConfigOption| {
        if native && is_mode(o) {
            0
        } else if native && is_collaboration(o) {
            1
        } else if is_model(o) {
            2
        } else {
            3
        }
    };
    let mut candidates: Vec<_> = options
        .iter()
        .filter(|o| !tried.iter().any(|t| **t == *o.id.0))
        .collect();
    candidates.sort_by_key(|o| order(o));
    candidates.into_iter().find_map(|option| {
        let value = wanted_value(option, native, wanted)?;
        (current(option)? != value).then(|| {
            let value = match value {
                OptionValue::Choice(id) => acp::SessionConfigOptionValue::value_id(id),
                OptionValue::Toggle(on) => acp::SessionConfigOptionValue::boolean(on),
            };
            (option.id.0.to_string(), value)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn select(id: &str, now: &str, values: &[&str]) -> acp::SessionConfigOption {
        let choices = values
            .iter()
            .map(|v| acp::SessionConfigSelectOption::new(v.to_string(), *v))
            .collect::<Vec<_>>();
        acp::SessionConfigOption::select(id.to_owned(), id.to_owned(), now.to_owned(), choices)
    }

    fn codex() -> Vec<acp::SessionConfigOption> {
        use acp::SessionConfigOptionCategory as Category;
        vec![
            select(
                "mode",
                "agent",
                &["read-only", "workspace-write", "agent", "agent-full-access"],
            )
            .category(Category::Mode),
            select("reasoning_effort", "medium", &["low", "medium", "high"])
                .category(Category::ThoughtLevel),
            select("model", "gpt", &["gpt", "gpt-mini"]).category(Category::Model),
            select(COLLABORATION, WORKING, &[WORKING, PLAN])
                .category(Category::Other(COLLABORATION.to_owned())),
        ]
    }

    /// Sets each next change in turn, as the Harness would take it.
    fn settle(options: Vec<acp::SessionConfigOption>, wanted: &Settings) -> Vec<String> {
        settle_known(&mut Known::new(options), wanted)
    }

    fn settle_known(known: &mut Known, wanted: &Settings) -> Vec<String> {
        let mut tried = Vec::new();
        let mut set = Vec::new();
        while let Some((id, value)) = next_change(known, wanted, &tried) {
            let value = value.as_value_id().unwrap().0.to_string();
            set.push(format!("{id}={value}"));
            let option = known.options.iter_mut().find(|o| *o.id.0 == *id).unwrap();
            if let acp::SessionConfigKind::Select(select) = &mut option.kind {
                select.current_value = acp::SessionConfigValueId::new(value);
            }
            tried.push(id);
        }
        set
    }

    /// Claude Code's models as one version or the next names them: Fable
    /// 5.2 as `claude-fable-5-2`, or as `fable`.
    fn claude_models(fable: &str) -> Vec<acp::SessionConfigOption> {
        let choices = [
            ("default", "Default (recommended)"),
            ("opus", "Opus 5.5"),
            (fable, "Fable 5.2"),
            ("sonnet", "Sonnet 5.5"),
            ("claude-fable-5-1", "Fable 5.1"),
        ];
        let choices = (choices.iter())
            .map(|(value, name)| acp::SessionConfigSelectOption::new(value.to_string(), *name))
            .collect::<Vec<_>>();
        let model = acp::SessionConfigOption::select("model", "Model", "opus", choices)
            .category(acp::SessionConfigOptionCategory::Model);
        vec![model]
    }

    #[test]
    fn a_model_kept_under_one_word_runs_where_the_harness_names_it_another() {
        let wanting = |model: &str| Settings {
            options: [("model".to_owned(), OptionValue::Choice(model.to_owned()))].into(),
            ..Settings::default()
        };
        let full = claude_models("claude-fable-5-2");
        let short = claude_models("fable");
        // Chosen as `fable`, offered as `claude-fable-5-2`, and back.
        assert_eq!(
            settle(full.clone(), &wanting("fable")),
            ["model=claude-fable-5-2"]
        );
        assert_eq!(
            settle(short.clone(), &wanting("claude-fable-5-2")),
            ["model=fable"]
        );
        // Its own word first, and an older model is no newer one.
        assert_eq!(
            settle(full, &wanting("claude-fable-5-1")),
            ["model=claude-fable-5-1"]
        );
        let opus = wanting("claude-opus-5-5");
        assert!(
            settle(short.clone(), &opus).is_empty(),
            "it runs Opus 5.5 already"
        );

        // Settled under the other word, the Task keeps that word; under
        // its own, nothing.
        let fable = wanting("claude-fable-5-2");
        let mut settled = Known::new(short.clone());
        settle_known(&mut settled, &fable);
        let kept = kept_model(&settled, &fable).unwrap();
        assert_eq!(
            (&*kept.option, &*kept.value, kept.missing),
            ("model", "fable", None)
        );
        assert_eq!(kept_model(&settled, &wanting("fable")), None);
        // One it offers under no word is named.
        let gone = wanting("claude-fable-4");
        assert!(settle(short.clone(), &gone).is_empty());
        let kept = kept_model(&Known::new(short), &gone).unwrap();
        let said = Some("claude-fable-4".to_owned());
        assert_eq!((&*kept.value, kept.missing), ("opus", said));

        // Never the default, and the newest of those its word holds,
        // whatever their order.
        let choices = [
            ("default", "Sonnet 5.5"),
            ("claude-sonnet-4-5", "Sonnet 4.5"),
            ("claude-sonnet-5-5", "Sonnet 5.5"),
        ];
        let choices = (choices.iter())
            .map(|(value, name)| acp::SessionConfigSelectOption::new(value.to_string(), *name))
            .collect::<Vec<_>>();
        let model = acp::SessionConfigOption::select("model", "Model", "default", choices)
            .category(acp::SessionConfigOptionCategory::Model);
        let older_first = vec![model];
        let newest = ["model=claude-sonnet-5-5"];
        assert_eq!(settle(older_first.clone(), &wanting("sonnet")), newest);
        assert_eq!(
            settle(older_first, &wanting("claude-sonnet-5-5-x")),
            Vec::<String>::new()
        );
    }

    #[test]
    fn codex_gets_its_own_modes_and_plans_in_its_collaboration_mode() {
        let wanted = Settings {
            plan: true,
            ..Settings::default()
        };
        assert_eq!(
            settle(codex(), &wanted),
            ["mode=agent-full-access", "collaboration_mode=plan"]
        );
        let running = running(&Known::new(codex()));
        assert!(running.native && running.offer.plans);
        assert_eq!(running.mode, Some(Mode::Auto));
        let offered: Vec<_> = running
            .offer
            .options
            .iter()
            .map(|o| o.id.as_str())
            .collect();
        assert_eq!(
            offered,
            ["model", "reasoning_effort"],
            "the model first; the modes stand apart"
        );
    }

    #[test]
    fn effort_levels_have_the_same_names_from_each_harness() {
        use acp::SessionConfigOptionCategory as Category;
        let claude = select("effort", "xhigh", &["default", "low", "xhigh", "max"])
            .category(Category::ThoughtLevel);
        let names: Vec<_> = harness_option(&claude)
            .unwrap()
            .choices
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(names, ["default", "Low", "Extra high", "Max"]);
        let model = select("model", "xhigh", &["xhigh"]).category(Category::Model);
        assert_eq!(harness_option(&model).unwrap().choices[0].name, "xhigh");
    }

    #[test]
    fn a_short_run_takes_the_least_effort_the_harness_offers() {
        use acp::SessionConfigOptionCategory as Category;
        let effort = |now: &str, values: &[&str]| {
            vec![
                select("model", "opus", &["opus", "sonnet"]).category(Category::Model),
                select("effort", now, values).category(Category::ThoughtLevel),
            ]
        };
        // Claude Code's, with its own "default".
        let claude = effort("xhigh", &["default", "xhigh", "low", "max"]);
        assert_eq!(
            least_effort(&claude),
            Some(("effort".into(), "effort".into(), "low".into()))
        );
        // Codex's: no thinking at all is no level for it.
        let codex = effort("high", &["none", "high", "minimal", "low"]);
        assert_eq!(least_effort(&codex).unwrap().2, "minimal");
        // At the least already, with no effort, or none Banda knows: as it is.
        assert_eq!(least_effort(&effort("low", &["low", "high"])), None);
        assert_eq!(least_effort(&claude[..1]), None);
        assert_eq!(least_effort(&effort("fast", &["fast", "deep"])), None);
    }

    /// ADR 0200: a known Agent's own modes, in its order and but its
    /// plan, each with its shield, or none where Banda does not know it.
    /// The one chosen runs while its shield is the Thread's mode; one set
    /// since by Banda's word runs in its place.
    #[test]
    fn an_agents_own_modes_are_listed_and_the_one_chosen_runs() {
        let ids = [
            "default",
            "acceptEdits",
            "plan",
            "auto",
            "dontAsk",
            "bypassPermissions",
        ];
        let claude =
            vec![select("mode", "default", &ids).category(acp::SessionConfigOptionCategory::Mode)];
        let offer = running(&Known::new(claude.clone())).offer;
        let listed: Vec<_> = (offer.modes.iter()).map(|m| (&*m.id, m.shield)).collect();
        assert_eq!(
            listed,
            [
                ("default", Some(Shield::Asks)),
                ("acceptEdits", Some(Shield::Edits)),
                ("auto", Some(Shield::Decides)),
                ("dontAsk", None),
                ("bypassPermissions", Some(Shield::Full)),
            ]
        );
        let own = |id: &str, mode| Settings {
            mode,
            own_mode: Some(id.to_owned()),
            ..Settings::default()
        };
        assert_eq!(
            settle(claude.clone(), &own("dontAsk", Mode::Auto)),
            ["mode=dontAsk"]
        );
        let edits = own("acceptEdits", Mode::AcceptEdits);
        assert_eq!(settle(claude.clone(), &edits), ["mode=acceptEdits"]);
        let since = own("acceptEdits", Mode::Auto);
        assert_eq!(settle(claude.clone(), &since), ["mode=auto"]);
        // One it no longer offers falls to the Thread's mode.
        assert_eq!(settle(claude, &own("gone", Mode::Auto)), ["mode=auto"]);
    }

    #[test]
    fn a_mode_the_harness_lacks_falls_to_the_freest_one_below_it() {
        // Claude Code offers no bypass when it runs as root.
        let claude = vec![
            select(
                "mode",
                "default",
                &["default", "acceptEdits", "plan", "auto"],
            )
            .category(acp::SessionConfigOptionCategory::Mode),
        ];
        assert_eq!(settle(claude.clone(), &Settings::default()), ["mode=auto"]);
        let planning = Settings {
            mode: Mode::AcceptEdits,
            plan: true,
            ..Settings::default()
        };
        assert_eq!(settle(claude.clone(), &planning), ["mode=plan"]);
        let supervised = Settings {
            mode: Mode::Supervised,
            ..Settings::default()
        };
        assert!(settle(claude, &supervised).is_empty(), "it runs so already");
    }

    /// ADR 0200 (#4033): where Banda bridges Full access, the menu ends
    /// with Banda's own row for it, and picking it runs the freest mode
    /// the Agent has; an Agent with a freer mode of its own gets none.
    /// What runs is told by the Agent's own id, but its plan.
    #[test]
    fn where_banda_bridges_full_access_the_menu_ends_with_never_ask() {
        use acp::SessionConfigOptionCategory as Category;
        let agy = vec![
            select("mode", "default", &["default", "accept-edits", "plan"])
                .category(Category::Mode),
        ];
        let run = running(&Known::new(agy.clone()));
        let listed: Vec<_> = (run.offer.modes.iter())
            .map(|m| (&*m.id, m.shield))
            .collect();
        assert_eq!(
            listed,
            [
                ("default", Some(Shield::Asks)),
                ("accept-edits", Some(Shield::Edits)),
                ("full_access", Some(Shield::Full)),
            ]
        );
        assert_eq!(run.own.as_deref(), Some("default"));
        let never = Settings {
            own_mode: Some("full_access".into()),
            ..Settings::default()
        };
        assert_eq!(settle(agy, &never), ["mode=accept-edits"]);
        assert_eq!(mode_of("full_access"), Some(Mode::FullAccess));

        let claude_root = vec![
            select("mode", "plan", &["default", "acceptEdits", "auto", "plan"])
                .category(Category::Mode),
        ];
        let run = running(&Known::new(claude_root));
        assert!(run.offer.modes.iter().all(|m| m.id != "full_access"));
        assert_eq!(run.own, None, "its plan is no mode of its own");
    }

    /// An Agent with no modes of its own gets Banda's three rows, each by
    /// its shield, and runs none of its own.
    #[test]
    fn an_agent_with_no_modes_gets_bandas_rows() {
        let model = vec![select("model", "fast", &["fast", "deep"])];
        let run = running(&Known::new(model));
        let listed: Vec<_> = (run.offer.modes.iter())
            .map(|m| (&*m.id, &*m.name, m.shield))
            .collect();
        assert_eq!(
            listed,
            [
                ("supervised", "Ask me", Some(Shield::Asks)),
                ("accept_edits", "Accept edits", Some(Shield::Edits)),
                ("full_access", "Never ask", Some(Shield::Full)),
            ]
        );
        assert_eq!(run.own, None);
        assert_eq!(mode_of("supervised"), Some(Mode::Supervised));
        assert_eq!(mode_of("accept_edits"), Some(Mode::AcceptEdits));
    }

    #[test]
    fn antigravity_gets_its_own_modes_and_plans() {
        use acp::SessionConfigOptionCategory as Category;
        let agy = vec![
            select(
                "model",
                "gemini-4-neon",
                &["gemini-4-neon", "gemini-4-hydrogen"],
            )
            .category(Category::Model),
            select("thought_level", "high", &["low", "medium", "high", "xhigh"])
                .category(Category::ThoughtLevel),
            select("mode", "default", &["default", "accept-edits", "plan"])
                .category(Category::Mode),
        ];
        assert!(native(&agy));
        let run = running(&Known::new(agy.clone()));
        assert!(run.native && run.offer.plans);
        assert_eq!(run.mode, Some(Mode::Supervised));
        assert!(!run.bridges_full_access);
        assert_eq!(
            run.offer
                .options
                .iter()
                .map(|o| o.id.as_str())
                .collect::<Vec<_>>(),
            ["model", "thought_level"]
        );
        // Full access settles to the freest native mode (`accept-edits`)
        // and sets `bridges_full_access`; Plan mode switches natively to `plan`.
        assert_eq!(
            settle(agy.clone(), &Settings::default()),
            ["mode=accept-edits"]
        );
        let accepted = vec![
            select("mode", "accept-edits", &["default", "accept-edits", "plan"])
                .category(Category::Mode),
        ];
        assert!(running(&Known::new(accepted)).bridges_full_access);
        // Claude Code without bypassPermissions still offers `auto`, so it
        // never bridges FullAccess over its safety classifier.
        for current in ["acceptEdits", "auto"] {
            let claude_root = vec![
                select("mode", current, &["default", "acceptEdits", "auto", "plan"])
                    .category(Category::Mode),
            ];
            let run = running(&Known::new(claude_root));
            assert!(!run.bridges_full_access);
            assert!(run.offer.modes.iter().all(|m| m.id != "full_access"));
        }
        let planning = Settings {
            plan: true,
            ..Settings::default()
        };
        assert_eq!(settle(agy, &planning), ["mode=plan"]);
    }

    #[test]
    fn antigravity_with_auto_still_bridges_never_ask() {
        use acp::SessionConfigOptionCategory as Category;
        let offered = &["default", "accept-edits", "auto", "plan"];
        let agy = |now| vec![select("mode", now, offered).category(Category::Mode)];
        let run = running(&Known::new(agy("default")));
        let listed: Vec<_> = (run.offer.modes.iter())
            .map(|m| (&*m.id, m.shield))
            .collect();
        assert_eq!(
            listed,
            [
                ("default", Some(Shield::Asks)),
                ("accept-edits", Some(Shield::Edits)),
                ("auto", Some(Shield::Decides)),
                ("full_access", Some(Shield::Full)),
            ]
        );
        let never = Settings {
            mode: Mode::FullAccess,
            own_mode: Some("full_access".into()),
            ..Settings::default()
        };
        // Full access settles to Antigravity's freest mode (`auto`) and
        // bridges only once the session runs in `auto`.
        assert_eq!(settle(agy("default"), &never), ["mode=auto"]);
        assert_eq!(settle(agy("default"), &Settings::default()), ["mode=auto"]);
        assert!(!running(&Known::new(agy("accept-edits"))).bridges_full_access);

        let in_auto = running(&Known::new(agy("auto")));
        assert!(in_auto.bridges_full_access);
        assert!(in_auto.answers_by_mode(Mode::FullAccess, Some("full_access")));
        assert_eq!(in_auto.in_effect(&never), Some(Mode::FullAccess));

        // Choosing Auto itself lets Antigravity ask as its Auto mode does.
        let auto = Settings {
            mode: Mode::Auto,
            own_mode: Some("auto".into()),
            ..Settings::default()
        };
        assert!(!in_auto.answers_by_mode(Mode::Auto, Some("auto")));
        assert_eq!(in_auto.in_effect(&auto), Some(Mode::Auto));

        // Plan mode never answers permission requests.
        let in_plan = running(&Known::new(agy("plan")));
        assert!(!in_plan.bridges_full_access);
        assert!(!in_plan.answers_by_mode(Mode::FullAccess, Some("full_access")));

        // If Antigravity ever offers a native FullAccess mode, Banda does not
        // bridge or duplicate Never ask.
        let native_full = vec![
            select(
                "mode",
                "auto",
                &[
                    "default",
                    "accept-edits",
                    "auto",
                    "bypassPermissions",
                    "plan",
                ],
            )
            .category(Category::Mode),
        ];
        let run = running(&Known::new(native_full));
        assert!(!run.bridges_full_access);
        assert!(run.offer.modes.iter().all(|m| m.id != "full_access"));
    }

    #[test]
    fn a_mode_named_default_alone_is_not_claude_codes() {
        let other = vec![
            select("mode", "default", &["default", "autoEdit", "yolo"])
                .category(acp::SessionConfigOptionCategory::Mode),
        ];
        assert!(!native(&other));
        assert!(native(&codex()));
    }

    /// Options a session says by itself change what it runs from what it
    /// ran; those it says while Banda sets one are Banda's change.
    #[test]
    fn a_change_banda_sets_is_none_of_the_sessions_own() {
        let learned = Learned::default();
        let session = acp::SessionId::new("s");
        let claude = |mode| {
            vec![
                select("mode", mode, &["default", "acceptEdits", "auto", "plan"])
                    .category(acp::SessionConfigOptionCategory::Mode),
            ]
        };
        let (ran, now) = learn_said(&learned, &session, claude("default"));
        assert_eq!(ran, now, "a session first heard ran nothing else");
        assert!(now.native);
        let (ran, now) = learn_said(&learned, &session, claude("auto"));
        assert_eq!(
            (ran.own.as_deref(), now.own.as_deref()),
            (Some("default"), Some("auto"))
        );
        update(&learned, &session, |known| known.setting = true);
        let (ran, now) = learn_said(&learned, &session, claude("acceptEdits"));
        assert_eq!(ran, now);
    }

    #[test]
    fn a_session_keeps_who_enforces_its_mode_and_its_last_options() {
        let learned = Learned::default();
        let session = acp::SessionId::new("s");
        assert!(learn(&learned, &session, codex()).native);
        let kept = learn(&learned, &session, Vec::new());
        assert_eq!(
            kept.options.len(),
            codex().len(),
            "an empty list keeps the last"
        );
        let model = vec![codex().remove(2)];
        let now = learn(&learned, &session, model);
        assert!(
            now.native,
            "a list without the modes changes nothing about them"
        );
        assert_eq!(now.options.len(), 1);
    }

    /// Modes Banda does not know are the menu's, by their own names and
    /// with no shield, Gemini's `default` none of Claude Code's: the one
    /// picked runs, and Banda answers nothing for it (ADR 0200, decision
    /// 2). An older Task's value of the option still runs.
    #[test]
    fn modes_banda_does_not_know_are_listed_with_no_shield() {
        let gemini = vec![
            select("mode", "default", &["default", "autoEdit", "yolo"])
                .category(acp::SessionConfigOptionCategory::Mode),
        ];
        let running = running(&Known::new(gemini.clone()));
        assert!(!running.native && !running.offer.plans);
        assert!(running.offer.options.is_empty(), "the mode is the menu's");
        let listed: Vec<_> = (running.offer.modes.iter())
            .map(|m| (&*m.id, m.shield))
            .collect();
        assert_eq!(
            listed,
            [("default", None), ("autoEdit", None), ("yolo", None)]
        );
        assert_eq!(running.own.as_deref(), Some("default"));

        let mut older = Settings::default();
        older
            .options
            .insert("mode".into(), OptionValue::Choice("autoEdit".into()));
        assert_eq!(settle(gemini.clone(), &older), ["mode=autoEdit"]);
        let picked = Settings {
            own_mode: Some("yolo".into()),
            ..older.clone()
        };
        assert_eq!(settle(gemini.clone(), &picked), ["mode=yolo"]);
        older
            .options
            .insert("mode".into(), OptionValue::Choice("gone".into()));
        assert!(
            settle(gemini.clone(), &older).is_empty(),
            "a value it no longer offers"
        );

        let full = Mode::FullAccess;
        assert!(running.answers_by_mode(full, None), "an older Task's");
        assert!(!running.answers_by_mode(full, Some("yolo")));
        let yolo_settings = Settings {
            mode: full,
            own_mode: Some("yolo".into()),
            ..Settings::default()
        };
        assert_eq!(running.in_effect(&yolo_settings), None);
        let let_go = Settings {
            own_mode: None,
            ..Settings::default()
        };
        let mut yolo = Known::new(gemini);
        settle_known(&mut yolo, &picked);
        assert_eq!(
            settle_known(&mut yolo, &let_go),
            ["mode=default"],
            "one let go of runs no more"
        );
    }

    #[test]
    fn a_lane_names_its_model_as_the_picker_does() {
        let model = |now: &str| {
            let choices = vec![
                acp::SessionConfigSelectOption::new("default", "Default (recommended)")
                    .description("Opus 5.5".to_owned()),
                acp::SessionConfigSelectOption::new("haiku", "Haiku 5.5")
                    .description("Fastest for quick answers".to_owned()),
                acp::SessionConfigSelectOption::new("bare", "Bare"),
            ];
            let option =
                acp::SessionConfigOption::select("model", "Model", now.to_owned(), choices)
                    .category(acp::SessionConfigOptionCategory::Model);
            lane_runs(&[option]).0
        };
        // The default by the model it stands for, as the picker says it.
        assert_eq!(model("default").as_deref(), Some("Opus 5.5"));
        // Any other by its name; one the Harness does not list, by its value.
        assert_eq!(model("haiku").as_deref(), Some("Haiku 5.5"));
        assert_eq!(model("bare").as_deref(), Some("Bare"));
        assert_eq!(model("gone").as_deref(), Some("gone"));
    }
}
