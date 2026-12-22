//! How the sidebar arranges its Threads (ADR 0008, as ADR 0098 amends
//! it): the Person's `~/.config/banda/sidebar.toml`, over Banda's
//! defaults.
//!
//! It is this machine's, as the look is, so `banda look` resolves it
//! with the look, watches its files with the look's, and names its
//! problems in the same list. The window only draws what it says.

use crate::Places;
use crate::Problem;
use crate::file::OneFile;
use crate::keyed::{Keyed, Retired};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::path::{Path, PathBuf};
use toml::Spanned;
use ts_rs::TS;

/// How the list is grouped (ADR 0098, decision 7, as amended): one list,
/// the Inbox, or by Project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "sidebar/")]
pub enum GroupBy {
    /// One list.
    #[schemars(title = "Inbox")]
    None,
    /// Each Project under its header.
    #[schemars(title = "Projects")]
    Project,
}

/// A sidebar card takes one or two lines (ADR 0098, decision 9, #4976).
/// The default `"section"` and a saved `3` give two lines there and three
/// in the small inbox. On the wire both are `3`, distinguished by
/// [`Sidebar::by_section`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "sidebar/", type = "3 | 2 | 1")]
pub enum Card {
    Section,
    Three,
    Two,
    One,
}

impl TryFrom<toml::Value> for Card {
    type Error = String;

    /// `"auto"`, as the lines by where a card stood were once written, is
    /// no more: it reads as the default, and says so at its line.
    fn try_from(value: toml::Value) -> Result<Card, String> {
        match value {
            toml::Value::Integer(3) => Ok(Card::Three),
            toml::Value::Integer(2) => Ok(Card::Two),
            toml::Value::Integer(1) => Ok(Card::One),
            toml::Value::String(word) if word == "section" => Ok(Card::Section),
            toml::Value::String(word) if word == "auto" => {
                Err("card = \"auto\" is no longer used. Set card = 1 or card = 2.".to_owned())
            }
            value => Err(format!("card is \"section\", 3, 2 or 1, not {value}")),
        }
    }
}

impl Card {
    /// The numeric value sent to clients, including those that predate sections.
    fn lines<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Card::Section | Card::Three => serializer.serialize_u8(3),
            Card::Two => serializer.serialize_u8(2),
            Card::One => serializer.serialize_u8(1),
        }
    }
}

impl<'de> Deserialize<'de> for Card {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Card, D::Error> {
        crate::sound::from_toml(deserializer)
    }
}

impl Serialize for Card {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Card::Section => serializer.serialize_str("section"),
            Card::Three => serializer.serialize_u8(3),
            Card::Two => serializer.serialize_u8(2),
            Card::One => serializer.serialize_u8(1),
        }
    }
}

impl JsonSchema for Card {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Card".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "How many lines a card has in the sidebar. A change also applies to the small inbox.",
            "oneOf": [
                {
                    "const": "section",
                    "title": "Default",
                    "description": "Two lines in the sidebar and three in the small inbox."
                },
                {
                    "const": 3,
                    "title": "3",
                    "description": "Kept for compatibility. Shows the same lines as the default."
                },
                { "const": 2, "title": "2" },
                { "const": 1, "title": "1" },
            ],
        })
    }
}

/// Your turn's order in the Inbox (ADR 0098, decision 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "sidebar/")]
pub enum InboxOrder {
    /// The one that waited longest first: no one waits forever.
    Oldest,
    /// The latest call first.
    Newest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "sidebar/")]
pub enum SortBy {
    /// What needs the Person first, then the latest change.
    Attention,
    /// The latest change first.
    #[schemars(title = "Last changed")]
    Changed,
    /// By title, A to Z.
    Title,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "sidebar/")]
pub enum ProjectOrder {
    /// The Project with the latest change first.
    #[schemars(title = "Last changed")]
    Changed,
    /// By name, A to Z.
    Name,
}

/// When the bar's middle shows the sidebar's counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "sidebar/")]
pub enum BarShow {
    /// While the sidebar is closed: it shows the same.
    #[schemars(title = "While the sidebar is hidden")]
    Closed,
    /// Always, the sidebar open or not.
    Always,
    /// Never.
    Never,
}

/// What the bar's middle shows with nothing to count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "sidebar/")]
pub enum BarEmpty {
    /// Nothing.
    #[schemars(title = "Nothing")]
    Hide,
    /// The calm square: the counts stay in their place.
    #[schemars(title = "A calm mark")]
    Mark,
}

/// What the bar's middle counts, each with its mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "sidebar/")]
pub enum Count {
    /// Tasks that ask the Person, or failed: they need an answer.
    #[schemars(title = "Ask you")]
    Asking,
    /// Tasks that finished and the Person has not seen.
    Done,
    /// Both of those: every Task that waits for the Person.
    #[schemars(title = "Your turn")]
    Waiting,
    /// Tasks at work.
    #[schemars(title = "At work")]
    Working,
}

/// How another machine shows on its rows (ADR 0095, decision 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "sidebar/")]
pub enum MachineRows {
    /// Its icon and its name, after the Project.
    #[schemars(title = "Icon and name")]
    Named,
    /// Its icon alone.
    #[schemars(title = "Icon")]
    Icon,
    /// Not at all: its label and its Panes' headers still name it.
    #[schemars(title = "Off")]
    Off,
}

/// How the sidebar arranges Tasks: every key is optional.
#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct SidebarSettings {
    /// How the list is grouped: one list, or each Project under its
    /// header.
    #[schemars(title = "Group by", extend("x-person" = true))]
    pub group: Option<GroupBy>,
    /// How many lines a card has in the sidebar. A change also applies to the small inbox.
    #[schemars(title = "Card lines", extend("x-person" = true))]
    pub card: Option<Card>,
    /// What the Inbox shows, and in what order.
    #[serde(default)]
    pub inbox: InboxSettings,
    /// Their order in a section.
    #[serde(default)]
    pub sort: SortSettings,
    /// The Projects in the list.
    #[serde(default)]
    pub projects: ProjectsSettings,
    /// The counts in the bar's middle: who waits for you, who works.
    #[serde(default)]
    pub bar: BarSettings,
    /// The Later's presets (ADR 0074).
    #[serde(default)]
    pub later: LaterSettings,
    /// How machines are named, with another machine in hosts.toml
    /// (ADR 0095).
    #[serde(default)]
    pub machines: MachinesSettings,
    /// The Tasks an Arc leads.
    #[serde(default)]
    pub arcs: ArcsSettings,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ArcsSettings {
    /// Off, a Task an Arc leads leaves the list unless you pinned it; its
    /// Arc's Tasks still show it.
    #[schemars(
        title = "Show Arc's Tasks in the sidebar",
        extend("x-person" = true)
    )]
    pub tasks: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct InboxSettings {
    /// Your turn's order: the oldest call first, or the newest.
    #[schemars(title = "Your turn first", extend("x-person" = true))]
    pub order: Option<InboxOrder>,
    /// Kept for older clients. Use the Open heading to fold the section.
    pub open: Option<bool>,
    /// Kept for older clients. Use the Working heading to fold the section.
    pub working: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct MachinesSettings {
    /// Show another machine's icon with its name where space allows,
    /// show only its icon, or hide both.
    pub rows: Option<MachineRows>,
    /// Include this machine on cards and Pane headers when there is
    /// another machine in hosts.toml.
    pub this_too: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct LaterSettings {
    /// The times the Later's picker offers, in its field's words, up to
    /// eight: "1h", "18:00", "tomorrow 9:00", "mon 9:00".
    #[schemars(with = "Option<Vec<String>>")]
    pub presets: Option<Vec<Spanned<String>>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct SortSettings {
    /// Kept for older clients. The Window ignores this sort order.
    #[schemars(title = "Sort by", extend("x-person" = true))]
    pub by: Option<SortBy>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ProjectsSettings {
    /// Show Tasks from the same repository together across machines. Files stay where they are.
    #[schemars(title = "Group projects by Git origin", extend("x-person" = true))]
    pub origin: Option<bool>,
    /// Kept for older clients. The Window ignores this Project order.
    #[schemars(title = "Projects order", extend("x-person" = true))]
    pub order: Option<ProjectOrder>,
    /// Show counts and Marks on folded Project headings.
    pub rollup: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct BarSettings {
    /// When they show.
    #[schemars(title = "Shows")]
    pub show: Option<BarShow>,
    /// What is counted, in this order; a count of none is left out.
    pub counts: Option<Vec<Count>>,
    /// A question in the attention colour, a failure in red, done in green.
    #[schemars(title = "Colour")]
    pub color: Option<bool>,
    /// Words beside the numbers.
    pub words: Option<bool>,
    /// What shows with nothing to count.
    #[schemars(title = "With nothing to count")]
    pub empty: Option<BarEmpty>,
}

/// The arrangement the window draws, every key resolved.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "sidebar/")]
pub struct Sidebar {
    /// Where the Person's `sidebar.toml` is, there or not: the view menu
    /// writes its keys into it, and opens it. [`resolve`] says it; a
    /// value resolved by the file alone leaves it empty.
    pub file: String,
    pub group: GroupBy,
    /// The saved line count. The default `"section"` is sent as 3.
    /// The sidebar draws 3 as two lines. The small inbox keeps all three.
    #[serde(serialize_with = "Card::lines")]
    pub card: Card,
    /// Whether `card` is `"section"` in the settings.
    pub by_section: bool,
    pub inbox: Inbox,
    pub sort: Sort,
    pub projects: Projects,
    pub bar: BarCounts,
    pub later: Later,
    pub machines: Machines,
    pub arcs: Arcs,
}

/// The Tasks an Arc leads (#2742, row 17).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "sidebar/")]
pub struct Arcs {
    /// They stand in the list; else only one pinned or archived does, and
    /// the Arc's Tasks show the rest.
    pub tasks: bool,
}

/// What the Inbox shows, and in what order (ADR 0098, decision 3).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "sidebar/")]
pub struct Inbox {
    /// Your turn's order.
    pub order: InboxOrder,
    /// Whether to include Open in a client with Inbox tabs.
    pub open: bool,
    /// Whether to include Working in a client with Inbox tabs.
    pub working: bool,
}

/// How the window names the machines (ADR 0095): with no other machine
/// in hosts.toml, it names none.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "sidebar/")]
pub struct Machines {
    /// How another machine shows on its rows.
    pub rows: MachineRows,
    /// This machine is named as the others are: a label over its
    /// Projects, its rows where no label names it, its Panes' headers.
    pub this_too: bool,
}

/// The Later's picker (ADR 0074, decision 9).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "sidebar/")]
pub struct Later {
    /// The times it offers, in its field's words; the window reads each
    /// against its clock.
    pub presets: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "sidebar/")]
pub struct Sort {
    pub by: SortBy,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "sidebar/")]
pub struct Projects {
    pub origin: bool,
    pub order: ProjectOrder,
    /// A Project shows its loudest mark and how many need the Person.
    pub rollup: bool,
}

/// The counts in the bar's middle, as the window draws them.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "sidebar/")]
pub struct BarCounts {
    pub show: BarShow,
    /// What is counted, in this order.
    pub counts: Vec<Count>,
    pub color: bool,
    pub words: bool,
    pub empty: BarEmpty,
}

/// What ADR 0098 put out of use: the presets and their sections and rows
/// (decisions 7 and 9, as amended), the list of Projects
/// (decision 16), a Project's New Thread, as the sidebar starts no Thread
/// (decision 19, as Roma amended it on 2026-11-12), and `[hold]`, as the
/// order always keeps still under the pointer (decision 6, as Roma
/// amended it on 2026-11-14). A file that
/// still says them is told so, and the rest of it holds.
const RETIRED: &[Retired] = &[
    Retired {
        at: "preset",
        table: false,
        says: "preset is no longer used: group = \"none\" or \"project\" groups the list",
    },
    Retired {
        at: "group",
        table: true,
        says: "[group] is no longer used: group = \"none\" or \"project\" groups the list",
    },
    Retired {
        at: "row",
        table: true,
        says: "[row] is no longer used: card = \"section\", 3, 2 or 1 says a card's lines",
    },
    Retired {
        at: "hold",
        table: true,
        says: "[hold] is no longer used: the list's order keeps still under the pointer",
    },
    Retired {
        at: "projects.list",
        table: false,
        says: "projects.list is no longer used",
    },
    Retired {
        at: "projects.new-thread",
        table: false,
        says: "projects.new-thread is no longer used: a Task starts in the New Task Pane",
    },
];

/// What the view menu writes when there is no `sidebar.toml` yet: every
/// key with its default, commented out.
pub const TEMPLATE: &str = include_str!("../../sidebar.toml");

impl OneFile for SidebarSettings {
    const NAME: &'static str = "sidebar.toml";
    const TEMPLATE: &'static str = TEMPLATE;
    type Resolved = Sidebar;
    const RETIRED: &'static [Retired] = RETIRED;

    /// `self` laid over `under`: what `self` says wins, key by key.
    fn over(self, under: SidebarSettings) -> SidebarSettings {
        SidebarSettings {
            group: self.group.or(under.group),
            card: self.card.or(under.card),
            inbox: InboxSettings {
                order: self.inbox.order.or(under.inbox.order),
                open: self.inbox.open.or(under.inbox.open),
                working: self.inbox.working.or(under.inbox.working),
            },
            sort: SortSettings {
                by: self.sort.by.or(under.sort.by),
            },
            projects: ProjectsSettings {
                order: self.projects.order.or(under.projects.order),
                origin: self.projects.origin.or(under.projects.origin),
                rollup: self.projects.rollup.or(under.projects.rollup),
            },
            bar: BarSettings {
                show: self.bar.show.or(under.bar.show),
                counts: self.bar.counts.or(under.bar.counts),
                color: self.bar.color.or(under.bar.color),
                words: self.bar.words.or(under.bar.words),
                empty: self.bar.empty.or(under.bar.empty),
            },
            later: LaterSettings {
                presets: self.later.presets.or(under.later.presets),
            },
            machines: MachinesSettings {
                rows: self.machines.rows.or(under.machines.rows),
                this_too: self.machines.this_too.or(under.machines.this_too),
            },
            arcs: ArcsSettings {
                tasks: self.arcs.tasks.or(under.arcs.tasks),
            },
        }
    }

    /// Banda's defaults: the bottom layer, one list.
    fn defaults() -> SidebarSettings {
        SidebarSettings {
            group: Some(GroupBy::None),
            card: Some(Card::Section),
            inbox: InboxSettings {
                order: Some(InboxOrder::Oldest),
                open: Some(true),
                working: Some(true),
            },
            sort: SortSettings {
                by: Some(SortBy::Attention),
            },
            projects: ProjectsSettings {
                order: Some(ProjectOrder::Changed),
                origin: Some(true),
                rollup: Some(true),
            },
            bar: BarSettings {
                show: Some(BarShow::Closed),
                counts: Some(vec![Count::Asking, Count::Done, Count::Working]),
                color: Some(true),
                words: Some(false),
                empty: Some(BarEmpty::Mark),
            },
            later: LaterSettings {
                presets: Some(
                    (crate::later::PRESETS.iter())
                        .map(|word| Spanned::new(0..0, (*word).to_owned()))
                        .collect(),
                ),
            },
            machines: MachinesSettings {
                rows: Some(MachineRows::Named),
                this_too: Some(false),
            },
            arcs: ArcsSettings { tasks: Some(true) },
        }
    }

    /// The arrangement, from a layer over the defaults.
    fn resolved(self) -> Sidebar {
        let all = self.over(SidebarSettings::defaults());
        Sidebar {
            // Where the file is, [`resolve`] says: a value knows no folder.
            file: String::new(),
            group: all.group.unwrap_or(GroupBy::None),
            card: all.card.unwrap_or(Card::Section),
            by_section: all.card.unwrap_or(Card::Section) == Card::Section,
            inbox: Inbox {
                order: all.inbox.order.unwrap_or(InboxOrder::Oldest),
                open: all.inbox.open.unwrap_or(true),
                working: all.inbox.working.unwrap_or(true),
            },
            sort: Sort {
                by: all.sort.by.unwrap_or(SortBy::Attention),
            },
            projects: Projects {
                order: all.projects.order.unwrap_or(ProjectOrder::Changed),
                origin: all.projects.origin.unwrap_or(true),
                rollup: all.projects.rollup.unwrap_or(true),
            },
            bar: BarCounts {
                show: all.bar.show.unwrap_or(BarShow::Closed),
                counts: all.bar.counts.unwrap_or_default(),
                color: all.bar.color.unwrap_or(true),
                words: all.bar.words.unwrap_or(false),
                empty: all.bar.empty.unwrap_or(BarEmpty::Mark),
            },
            later: Later {
                presets: (all.later.presets.unwrap_or_default().into_iter())
                    .map(Spanned::into_inner)
                    .collect(),
            },
            machines: Machines {
                rows: all.machines.rows.unwrap_or(MachineRows::Named),
                this_too: all.machines.this_too.unwrap_or(false),
            },
            arcs: Arcs {
                tasks: all.arcs.tasks.unwrap_or(true),
            },
        }
    }

    /// A time the Later's picker does not read is named and left out,
    /// and so is a ninth. A key ADR 0098 put out of use is [`RETIRED`],
    /// and a value it no longer has does not read: `card = "auto"`.
    fn check(&mut self, path: &Path, text: &str, problems: &mut Vec<Problem>) {
        let Some(presets) = &mut self.later.presets else {
            return;
        };
        let (kept, unread): (Vec<_>, Vec<_>) = std::mem::take(presets)
            .into_iter()
            .partition(|word| crate::later::reads(word.get_ref()));
        for word in unread {
            let says = format!(
                "later.presets: \"{}\" is no time the picker reads, as 1h, 18:00, \
                 tomorrow 9:00 or mon 9:00",
                word.get_ref()
            );
            problems.push(Problem::at(path, text, Some(word.span()), &says));
        }
        *presets = kept;
        if presets.len() > crate::later::MOST {
            let past = presets[crate::later::MOST].span();
            problems.push(Problem::at(
                path,
                text,
                Some(past),
                "later.presets holds eight at most: the rest are left out",
            ));
            presets.truncate(crate::later::MOST);
        }
    }
}

/// Resolves the sidebar on this machine, as [`crate::file::resolve`]
/// does, and says where its file is.
pub fn resolve(
    places: &Places,
    problems: &mut Vec<Problem>,
    watched: &mut Vec<PathBuf>,
) -> (Sidebar, Keyed) {
    let (sidebar, keyed) = crate::file::resolve::<SidebarSettings>(places, problems, watched);
    let file = places
        .config
        .join(SidebarSettings::NAME)
        .display()
        .to_string();
    (Sidebar { file, ..sidebar }, keyed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(config: &Path) -> Places {
        Places::at(config)
    }

    fn resolved(config: &Path) -> (Sidebar, Vec<Problem>) {
        let mut problems = Vec::new();
        let (sidebar, _) = resolve(&places(config), &mut problems, &mut Vec::new());
        (sidebar, problems)
    }

    /// The sidebar `text`, as `sidebar.toml`, resolves to.
    fn with(text: &str) -> (Sidebar, Vec<Problem>) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("sidebar.toml"), text).unwrap();
        resolved(dir.path())
    }

    /// Each problem's line and what it says.
    fn said(problems: &[Problem]) -> Vec<(u32, &str)> {
        (problems.iter())
            .map(|p| (p.line.unwrap(), p.message.as_str()))
            .collect()
    }

    #[test]
    fn no_file_is_the_inbox() {
        let dir = tempfile::tempdir().unwrap();
        let (sidebar, problems) = resolved(dir.path());
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(sidebar.group, GroupBy::None);
        assert_eq!(sidebar.card, Card::Section);
        assert_eq!(
            sidebar.inbox,
            Inbox {
                order: InboxOrder::Oldest,
                open: true,
                working: true
            }
        );
        assert_eq!(sidebar.bar.show, BarShow::Closed);
        assert_eq!(
            sidebar.bar.counts,
            [Count::Asking, Count::Done, Count::Working]
        );
        assert_eq!(sidebar.machines.rows, MachineRows::Named);
        assert!(!sidebar.machines.this_too, "this machine is not named");
        assert!(sidebar.arcs.tasks, "an Arc's Tasks stand in the list");
    }

    #[test]
    fn the_view_s_keys_are_the_person_s_to_change() {
        let (sidebar, problems) = with(
            "group = \"project\"\ncard = 1\n\
             [inbox]\norder = \"newest\"\nopen = false\nworking = false\n",
        );
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(sidebar.group, GroupBy::Project);
        assert_eq!(sidebar.card, Card::One);
        assert_eq!(
            sidebar.inbox,
            Inbox {
                order: InboxOrder::Newest,
                open: false,
                working: false
            }
        );
    }

    /// ADR 0098, decisions 7 and 9 as amended: a file that still names a
    /// preset, a card's lines by where it stands or the machine grouping
    /// still reads, as one list of cards by section, and is told of each.
    #[test]
    fn presets_auto_cards_and_machine_grouping_are_named_and_the_rest_holds() {
        let (sidebar, problems) = with(
            "preset = \"projects\"\ncard = \"auto\"\ngroup = \"machine\"\n[sort]\nby = \"title\"\n",
        );
        let lines: Vec<_> = said(&problems).into_iter().map(|(line, _)| line).collect();
        assert_eq!(lines, [1, 2, 3], "{problems:?}");
        assert!(problems[0].message.starts_with("preset is no longer used"));
        assert_eq!(
            problems[1].message,
            "card = \"auto\" is no longer used. Set card = 1 or card = 2."
        );
        assert_eq!(problems[1].column, Some(8), "at its value");
        assert!(problems[2].message.contains("machine"), "{problems:?}");
        assert!(problems.iter().all(|p| !p.left_out), "{problems:?}");
        assert_eq!(sidebar.group, GroupBy::None);
        assert_eq!(sidebar.card, Card::Section);
        assert_eq!(sidebar.sort.by, SortBy::Title, "the rest holds");
    }

    /// A file keeps its value, including 3 and "section" (ADR 0098, decision 9).
    #[test]
    fn a_card_has_as_many_lines_as_the_person_picks() {
        let read = |sidebar: &Sidebar| {
            let json = serde_json::to_value(sidebar).unwrap();
            (json["card"].clone(), json["bySection"].clone())
        };
        for (lines, card) in [(3, Card::Three), (2, Card::Two), (1, Card::One)] {
            let (sidebar, problems) = with(&format!("card = {lines}\n"));
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(sidebar.card, card);
            assert_eq!(read(&sidebar), (lines.into(), false.into()));
            assert_eq!(serde_json::to_value(card).unwrap(), lines, "written so");
        }
        // By section the window reads 3 beside it, which a Banda of the
        // last Stable draws as it did.
        let (sidebar, problems) = with("card = \"section\"\n");
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(sidebar.card, Card::Section);
        assert_eq!(read(&sidebar), (3.into(), true.into()));
        assert_eq!(serde_json::to_value(Card::Section).unwrap(), "section");
    }

    #[test]
    fn keys_out_of_use_are_named_and_the_rest_holds() {
        let (sidebar, problems) = with(
            "[group]\nby = \"project\"\nstates = [\"active\", \"settled\"]\nlimit = 0\n\
             [projects]\nlist = true\norder = \"name\"\nnew-thread = false\n\
             [row]\nlines = 1\nhide = [\"harness\"]\nline1 = [\"mark\"]\n\
             [machines]\nrows = \"icon\"\n",
        );
        assert_eq!(
            said(&problems),
            [
                (
                    1,
                    "[group] is no longer used: group = \"none\" or \"project\" groups the list"
                ),
                (6, "projects.list is no longer used"),
                (
                    8,
                    "projects.new-thread is no longer used: a Task starts in the New Task Pane"
                ),
                (
                    9,
                    "[row] is no longer used: card = \"section\", 3, 2 or 1 says a card's lines"
                ),
            ]
        );
        assert_eq!(problems[0].column, Some(2), "at the table's name");
        assert!(problems.iter().all(|p| !p.left_out), "{problems:?}");
        assert_eq!(sidebar.group, GroupBy::None, "not by");
        assert_eq!(sidebar.projects.order, ProjectOrder::Name);
        assert_eq!(sidebar.machines.rows, MachineRows::Icon);
    }

    #[test]
    fn keys_out_of_use_are_named_however_they_are_written() {
        let (sidebar, problems) = with(
            "row.lines = 2\nprojects = { list = true, order = \"name\" }\n\
             group = { by = \"project\" }\n",
        );
        let keys: Vec<_> = (problems.iter())
            .map(|p| (p.line.unwrap(), p.key.as_deref().unwrap()))
            .collect();
        assert_eq!(keys, [(1, "row"), (2, "projects.list"), (3, "group")]);
        assert_eq!(sidebar.projects.order, ProjectOrder::Name, "beside it");
        assert_eq!(sidebar.group, GroupBy::None);
    }

    #[test]
    fn the_later_pickers_presets_are_t3s_unless_the_person_names_others() {
        let dir = tempfile::tempdir().unwrap();
        let (sidebar, _) = resolved(dir.path());
        assert_eq!(sidebar.later.presets, crate::later::PRESETS);
        let (sidebar, problems) = with("[later]\npresets = [\"30m\", \"someday\", \"fri 14\"]\n");
        assert_eq!(sidebar.later.presets, ["30m", "fri 14"]);
        let said: Vec<_> = problems.iter().map(|p| p.message.as_str()).collect();
        assert!(
            said.iter().any(|m| m.contains("\"someday\"")),
            "it names the one it cannot read: {said:?}"
        );
    }

    #[test]
    fn the_bar_s_counts_are_the_person_s_to_change() {
        let (sidebar, problems) =
            with("[bar]\nshow = \"always\"\ncounts = [\"waiting\", \"working\"]\nwords = true\n");
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(sidebar.bar.show, BarShow::Always);
        assert_eq!(sidebar.bar.counts, [Count::Waiting, Count::Working]);
        assert!(sidebar.bar.words);
        assert!(sidebar.bar.color, "Banda's");
        assert_eq!(sidebar.bar.empty, BarEmpty::Mark, "Banda's");
    }

    #[test]
    fn how_the_machines_are_named_is_the_person_s_to_change() {
        let (sidebar, problems) =
            with("group = \"project\"\n[machines]\nrows = \"icon\"\nthis-too = true\n");
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(sidebar.machines.rows, MachineRows::Icon);
        assert!(sidebar.machines.this_too);
    }

    #[test]
    fn whether_an_arc_s_tasks_stand_in_the_list_is_the_person_s() {
        let (sidebar, problems) = with("[arcs]\ntasks = false\n");
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!sidebar.arcs.tasks);
    }

    #[test]
    fn a_way_to_show_a_machine_that_is_none_is_named_at_its_line() {
        let (sidebar, problems) = with("[machines]\nrows = \"chip\"\nthis-too = true\n");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].message.contains("chip"), "{problems:?}");
        assert_eq!(problems[0].line, Some(2));
        assert_eq!(sidebar.machines.rows, MachineRows::Named, "left out");
        assert!(sidebar.machines.this_too, "the rest of the file holds");
    }

    #[test]
    fn a_wrong_key_is_named_where_it_is() {
        let (sidebar, problems) = with("group = \"project\"\n[sort]\nby = 5\n");
        assert_eq!(sidebar.sort.by, SortBy::Attention, "left out");
        assert_eq!(sidebar.group, GroupBy::Project, "the rest holds");
        assert_eq!((problems[0].line, problems[0].column), (Some(3), Some(6)));

        let (sidebar, problems) = with("card = 5\n");
        assert_eq!(sidebar.card, Card::Section, "left out");
        assert_eq!(problems[0].message, "card is \"section\", 3, 2 or 1, not 5");

        let (_, problems) = with("group = \"colour\"\n");
        assert!(problems[0].message.contains("colour"), "{problems:?}");

        let (_, problems) = with("[inbox]\nordr = \"newest\"\n");
        assert!(problems[0].message.contains("ordr"), "{problems:?}");
    }

    /// The settings Pane draws a row of each key from the schema: the keys
    /// of ADR 0098, and none it put out of use.
    #[test]
    fn the_schema_has_the_view_s_keys_and_none_out_of_use() {
        let file = crate::FILES.iter().find(|f| f.name == "sidebar.toml");
        let schema = serde_json::to_value(file.unwrap().schema()).unwrap();
        let def = |name: &str| &schema["$defs"][name];
        let consts = |name: &str| -> Vec<String> {
            (def(name)["oneOf"].as_array().unwrap().iter())
                .map(|way| way["const"].as_str().unwrap().to_owned())
                .collect()
        };
        let keys = |at: &serde_json::Value| -> Vec<String> {
            let mut keys: Vec<_> = at["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect();
            keys.sort();
            keys
        };
        assert_eq!(
            keys(&schema),
            [
                "arcs", "bar", "card", "group", "inbox", "later", "machines", "projects", "sort"
            ]
        );
        assert_eq!(schema["properties"]["group"]["$ref"], "#/$defs/GroupBy");
        assert_eq!(consts("GroupBy"), ["none", "project"]);
        let ways = def("Card")["oneOf"].as_array().unwrap();
        let ways: Vec<_> = ways.iter().map(|way| way["const"].clone()).collect();
        assert_eq!(
            serde_json::Value::from(ways),
            serde_json::json!(["section", 3, 2, 1])
        );
        assert_eq!(keys(def("InboxSettings")), ["open", "order", "working"]);
        assert_eq!(consts("InboxOrder"), ["oldest", "newest"]);
        assert_eq!(keys(def("ProjectsSettings")), ["order", "origin", "rollup"]);
        assert_eq!(keys(def("ArcsSettings")), ["tasks"]);
    }

    #[test]
    fn the_template_parses() {
        let mut problems = Vec::new();
        crate::file::read::<SidebarSettings>(Path::new("sidebar.toml"), TEMPLATE, &mut problems)
            .unwrap();
        assert!(problems.is_empty(), "{problems:?}");
    }

    /// The template's commented keys are the defaults, so a Person who
    /// uncomments one changes only what they change.
    #[test]
    fn the_template_says_the_defaults() {
        fn key(line: &str) -> Option<&str> {
            let rest = line.strip_prefix("# ")?;
            let starts = rest.starts_with('[')
                || rest
                    .split_once(" = ")
                    .is_some_and(|(k, _)| k.chars().all(|c| c.is_ascii_lowercase() || c == '-'));
            starts.then_some(rest)
        }
        let uncommented: String = TEMPLATE
            .lines()
            .map(|line| key(line).unwrap_or(line))
            .collect::<Vec<_>>()
            .join("\n");
        let mut problems = Vec::new();
        let settings =
            crate::file::read::<SidebarSettings>(Path::new("t"), &uncommented, &mut problems)
                .unwrap_or_else(|| panic!("{problems:?}\n{uncommented}"));
        assert!(problems.is_empty(), "{problems:?}\n{uncommented}");
        let template = settings.resolved();
        let defaults = SidebarSettings::default().resolved();
        assert_eq!(template, defaults);
    }
}
