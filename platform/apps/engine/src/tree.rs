//! The Tree an App's view answers: its screen as data, catalogue components
//! and their props, which each client draws with its own (ADR 0062,
//! decision 7).
//!
//! ```json
//! { "title": "Clients", "about": "The people I work with.",
//!   "children": [
//!     { "node": "Table", "rows": [{ "name": "Anna", "city": "Berlin" }],
//!       "columns": [{ "key": "name", "title": "Name" }, { "key": "city", "title": "City" }] },
//!     { "node": "Form", "title": "Add a client", "command": "add" } ] }
//! ```
//!
//! The engine reads what the App's code answered before any client sees
//! it ([`resolved`]): a client is trusted and a Tree is not. What it
//! refuses it refuses by where it is in the Tree, in words the App's
//! author puts right from. A control names one of the App's own commands
//! that its `methods.json` marks `ui`, and nothing else. A Form's fields
//! come from that command's params, so the App does not write them twice.

mod resolve;

pub use resolve::resolved;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use ts_rs::TS;

/// The most nodes a Tree holds.
const NODES: usize = 500;
/// The most rows a Table shows, and items a List.
const ROWS: usize = 1000;
/// The most columns a Table has.
const COLUMNS: usize = 12;
/// The most columns a Grid sets its nodes in, and lines a Chart draws.
const ACROSS: usize = 6;

/// An App's screen, as its view answers it and the engine read it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/")]
pub struct Tree {
    /// The place in the Project's log it shows: a client that follows
    /// the App's events from here misses none, and reads it again on one.
    #[ts(type = "number")]
    pub at: i64,
    pub title: String,
    /// What the screen is for, in a line under its title.
    pub about: Option<String>,
    pub children: Vec<Node>,
}

/// One component of a Tree, by its `node`.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "node")]
#[ts(export, export_to = "apps/", rename = "TreeNode")]
pub enum Node {
    Card(Card),
    Grid(Grid),
    Tabs(Tabs),
    Accordion(Accordion),
    Dialog(Dialog),
    Table(Table),
    List(List),
    Chart(Chart),
    Stat(Stat),
    Progress(Progress),
    Form(Form),
    Button(Button),
    Link(Link),
    Badge(Badge),
    Alert(Alert),
    Empty(Empty),
    Separator(Separator),
    Markdown(Markdown),
}

/// What a node says by its colour: nothing, that it is well, a warning,
/// or that it is wrong or cannot be undone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "apps/", rename = "TreeTone")]
pub enum Tone {
    #[default]
    Plain,
    Good,
    Warn,
    Bad,
}

/// A box around other nodes, with a title when it has one.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeCard")]
pub struct Card {
    pub title: Option<String>,
    /// A line under its title.
    pub about: Option<String>,
    pub children: Vec<Node>,
}

/// Nodes side by side, in columns that fold where the Pane is narrow.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeGrid")]
pub struct Grid {
    /// How many across: as many as fit when unsaid.
    pub columns: Option<u8>,
    pub children: Vec<Node>,
}

/// Nodes under a title: a tab of Tabs, an item of an Accordion.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeSection")]
pub struct Section {
    pub title: String,
    pub children: Vec<Node>,
}

/// Sections one at a time, chosen by their titles in a row.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeTabs")]
pub struct Tabs {
    pub tabs: Vec<Section>,
}

/// Sections one under another, each opened by its title.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeAccordion")]
pub struct Accordion {
    pub items: Vec<Section>,
}

/// A button that opens nodes over the screen: a Form to fill, or more
/// of one thing.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeDialog")]
pub struct Dialog {
    /// The words on its button.
    pub label: String,
    pub title: String,
    pub about: Option<String>,
    pub children: Vec<Node>,
}

/// Rows by column.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeTable")]
pub struct Table {
    pub columns: Vec<Column>,
    /// Each a row by its columns' keys: text, a number, true, false or
    /// null. A row may hold more keys than columns, as its id, for an
    /// action to take.
    #[ts(type = "Array<Record<string, string | number | boolean | null>>")]
    pub rows: Vec<Map<String, Value>>,
    /// What it says with no row.
    pub empty: Option<String>,
    /// Whether it has a field that finds rows by their text.
    pub search: bool,
    /// The view a click on a row opens.
    pub open: Option<Open>,
    /// What can be done with each row.
    pub actions: Vec<Action>,
}

/// One column of a Table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeColumn")]
pub struct Column {
    /// The key of a row its cells come from.
    pub key: String,
    pub title: String,
    /// How a cell is shown: as text when unsaid.
    #[serde(rename = "as", default)]
    pub shown: Shown,
    /// The tone of a badge by its cell's text: `{ "won": "good" }`.
    #[serde(default)]
    pub tones: BTreeMap<String, Tone>,
}

/// How a Table shows a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "apps/", rename = "TreeShown")]
pub enum Shown {
    #[default]
    Text,
    Badge,
    /// True as a tick, false as nothing.
    Check,
    /// A number from 0 to 100 as a bar.
    Progress,
}

/// Another of the App's views, opened in the screen's place: a record's
/// own screen from its row, the same list by another filter. The Pane
/// keeps the way back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeOpen")]
pub struct Open {
    /// The App's view, without the App's prefix.
    pub view: String,
    /// The params written here.
    #[serde(default)]
    #[ts(type = "Record<string, unknown>")]
    pub params: Map<String, Value>,
    /// The params it takes from its row, each by the row's key.
    #[serde(default)]
    pub take: BTreeMap<String, String>,
}

/// Words that open another of the App's views.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeLink")]
pub struct Link {
    pub label: String,
    #[serde(flatten)]
    pub open: Open,
}

/// What can be done with a row of a Table or an item of a List: one of
/// the App's commands, sent at once, after a question, or from a form.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeAction")]
pub struct Action {
    pub label: String,
    /// The App's command it sends, without the App's prefix.
    pub command: String,
    /// The params written here.
    #[ts(type = "Record<string, unknown>")]
    pub params: Map<String, Value>,
    /// The params it takes from its row, each by the row's key.
    pub take: BTreeMap<String, String>,
    /// The question it asks first.
    pub confirm: Option<String>,
    /// The form it opens first, filled from the row.
    pub form: Option<Form>,
    pub tone: Tone,
}

/// Items of two lines, for what reads badly in columns.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeList")]
pub struct List {
    pub items: Vec<Item>,
    /// What it says with no item.
    pub empty: Option<String>,
}

/// One item of a List.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeItem")]
pub struct Item {
    pub title: String,
    /// Its second line.
    pub about: Option<String>,
    pub badge: Option<String>,
    /// Its badge's tone.
    pub tone: Tone,
    /// The view a click on it opens.
    pub open: Option<Open>,
    /// What can be done with it.
    pub actions: Vec<Action>,
}

/// Numbers drawn: bars, lines or areas along `x`, or the parts of a
/// whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeChart")]
pub struct Chart {
    pub kind: ChartKind,
    pub title: Option<String>,
    /// The key of a row that names it: along the bottom, or a part.
    pub x: String,
    /// What is drawn of each row: one number each. A pie draws the first.
    pub series: Vec<Series>,
    #[ts(type = "Array<Record<string, string | number | boolean | null>>")]
    pub rows: Vec<Map<String, Value>>,
}

/// One number of a Chart's rows, and its name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeSeries")]
pub struct Series {
    pub key: String,
    pub title: String,
}

/// How a Chart draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "apps/", rename = "TreeChartKind")]
pub enum ChartKind {
    Bar,
    Line,
    Area,
    Pie,
}

/// One number that matters, large, under what it counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeStat")]
pub struct Stat {
    pub label: String,
    /// Text or a number.
    #[ts(type = "string | number")]
    pub value: Value,
    /// A line under it: against what, or since when.
    pub about: Option<String>,
    /// The tone of that line.
    #[serde(default)]
    pub tone: Tone,
}

/// How far along, as a bar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeProgress")]
pub struct Progress {
    pub value: f64,
    /// What `value` is out of: 100 when unsaid.
    #[serde(default = "hundred")]
    pub max: f64,
    pub label: Option<String>,
}

fn hundred() -> f64 {
    100.0
}

/// Words that must be seen, in a box of their tone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeAlert")]
pub struct Alert {
    pub title: String,
    pub about: Option<String>,
    #[serde(default)]
    pub tone: Tone,
}

/// A line between what is above and below.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeSeparator")]
pub struct Separator {}

/// A form that sends one of the App's commands, a field a param.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeForm")]
pub struct Form {
    pub title: Option<String>,
    /// The App's command it sends, without the App's prefix.
    pub command: String,
    /// The words on its button.
    pub submit: String,
    /// The params it sends as written, beside what its fields fill: the
    /// id of what it changes.
    #[ts(type = "Record<string, unknown>")]
    pub params: Map<String, Value>,
    pub fields: Vec<Field>,
}

/// One field of a Form: one param of its command.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeField")]
pub struct Field {
    /// The param it fills.
    pub name: String,
    pub label: String,
    pub kind: FieldKind,
    /// Whether the command requires it.
    pub required: bool,
    pub placeholder: Option<String>,
    /// A line under it.
    pub about: Option<String>,
    /// What it holds as the form opens.
    #[ts(type = "string | number | boolean | null")]
    pub value: Option<Value>,
    /// A number's least, most and step, from the param.
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    /// What a `select` or a `radio` offers.
    pub options: Vec<Choice>,
}

/// One thing a `select` offers: the value the command gets, and the
/// words shown for it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "apps/", rename = "TreeChoice")]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// What a field is filled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "apps/", rename = "TreeFieldKind")]
pub enum FieldKind {
    Text,
    Textarea,
    Date,
    Time,
    Datetime,
    Email,
    Url,
    Password,
    Number,
    Slider,
    Select,
    Radio,
    Checkbox,
    Switch,
}

impl FieldKind {
    /// What kinds one param may be shown as: those of one family.
    fn family(self) -> u8 {
        match self {
            Self::Text
            | Self::Textarea
            | Self::Date
            | Self::Time
            | Self::Datetime
            | Self::Email
            | Self::Url
            | Self::Password => 0,
            Self::Number | Self::Slider => 1,
            Self::Select | Self::Radio => 2,
            Self::Checkbox | Self::Switch => 3,
        }
    }
}

/// A button that sends one of the App's commands with the params written
/// here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeButton")]
pub struct Button {
    pub label: String,
    /// The App's command it sends, without the App's prefix.
    pub command: String,
    #[serde(default)]
    #[ts(type = "Record<string, unknown>")]
    pub params: Map<String, Value>,
    /// The question it asks first.
    pub confirm: Option<String>,
    #[serde(default)]
    pub tone: Tone,
}

/// A word or a count, set apart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeBadge")]
pub struct Badge {
    pub text: String,
    #[serde(default)]
    pub tone: Tone,
}

/// What to say where there is nothing yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeEmpty")]
pub struct Empty {
    pub title: String,
    pub about: Option<String>,
}

/// Text in Markdown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "apps/", rename = "TreeMarkdown")]
pub struct Markdown {
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::{Declared, Folder};
    use banda_kernel::{Kind, Right};
    use serde_json::json;

    fn method(name: &str, kind: Kind, ui: bool, params: Value) -> Declared {
        Declared {
            name: name.to_owned(),
            kind,
            right: Right::Write,
            about: "It does.".to_owned(),
            params,
            tool: true,
            ui,
        }
    }

    fn clients() -> Folder {
        let add = json!({
            "type": "object",
            "properties": {
                "name": { "type": "string" },
                "city": { "type": "string", "title": "Town" },
                "vip": { "type": "boolean" },
                "tier": { "type": "string", "enum": ["a", "b"] },
                "tags": { "type": "array" },
                "first_seen": { "type": "integer" }
            },
            "required": ["name"]
        });
        let none = json!({ "type": "object", "properties": {} });
        let update = json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer" },
                "name": { "type": "string" },
                "born": { "type": "string", "format": "date", "description": "Their birthday." },
                "score": { "type": "integer", "minimum": 0, "maximum": 10, "multipleOf": 1 },
                "rate": { "type": "number" }
            },
            "required": ["id"]
        });
        let tagged = json!({
            "type": "object",
            "properties": { "tags": { "type": "array" } },
            "required": ["tags"]
        });
        Folder {
            id: "clients".to_owned(),
            name: "Clients".to_owned(),
            about: "Clients.".to_owned(),
            version: "0.1.0".to_owned(),
            api: 1,
            events: Vec::new(),
            entry: Some("worker.mjs".to_owned()),
            web: None,
            mcp: None,
            methods: vec![
                method("add", Kind::Command, true, add),
                method("update", Kind::Command, true, update),
                method("purge", Kind::Command, false, none.clone()),
                method("tag", Kind::Command, true, tagged),
                method("find", Kind::Call, false, none.clone()),
                method(
                    "card",
                    Kind::View,
                    false,
                    json!({ "type": "object", "required": ["id"],
                        "properties": { "id": { "type": "integer" } } }),
                ),
                method("home", Kind::View, false, none),
            ],
            migrations: Vec::new(),
            settings: Vec::new(),
        }
    }

    fn tree(children: Value) -> Result<Tree, String> {
        resolved(
            json!({ "title": "Clients", "children": children }),
            &clients(),
            7,
        )
    }

    #[test]
    fn a_form_takes_its_fields_from_its_commands_params_as_they_are_written() {
        let read = tree(json!([{ "node": "Form", "command": "add" }])).unwrap();
        let Node::Form(form) = &read.children[0] else {
            panic!("a Form");
        };
        assert_eq!(form.submit, "Add");
        let fields: Vec<_> = (form.fields.iter())
            .map(|field| (&*field.name, &*field.label, field.kind, field.required))
            .collect();
        // A list has no field, and is left out while the command does
        // not require it.
        assert_eq!(
            fields,
            [
                ("name", "Name", FieldKind::Text, true),
                ("city", "Town", FieldKind::Text, false),
                ("vip", "Vip", FieldKind::Checkbox, false),
                ("tier", "Tier", FieldKind::Select, false),
                ("first_seen", "First seen", FieldKind::Number, false),
            ]
        );
        let offered: Vec<_> = (form.fields[3].options.iter())
            .map(|choice| (&*choice.value, &*choice.label))
            .collect();
        assert_eq!(offered, [("a", "a"), ("b", "b")]);
    }

    #[test]
    fn a_form_shows_the_fields_an_app_chose_as_it_wrote_them() {
        let chosen = json!([{ "node": "Form", "command": "add", "submit": "Save", "fields": [
            { "name": "city", "kind": "textarea", "placeholder": "Where" },
            { "name": "name", "label": "Who" }
        ] }]);
        let read = tree(chosen).unwrap();
        let Node::Form(form) = &read.children[0] else {
            panic!("a Form");
        };
        assert_eq!(form.submit, "Save");
        assert_eq!(form.fields.len(), 2);
        assert_eq!(form.fields[0].kind, FieldKind::Textarea);
        assert_eq!(form.fields[0].placeholder.as_deref(), Some("Where"));
        assert_eq!(
            (&*form.fields[1].label, form.fields[1].required),
            ("Who", true)
        );
    }

    #[test]
    fn a_field_is_shown_by_its_params_format_and_as_another_of_its_family() {
        let written = json!([{ "node": "Form", "command": "update",
            "values": { "name": "Anna", "score": 7 },
            "fields": [{ "name": "name", "kind": "password" },
                       { "name": "born", "about": "Their birthday." },
                       { "name": "score", "kind": "slider" }] }]);
        let read = tree(written).unwrap();
        let Node::Form(form) = &read.children[0] else {
            panic!("a Form");
        };
        let kinds: Vec<_> = form.fields.iter().map(|field| field.kind).collect();
        assert_eq!(
            kinds,
            [FieldKind::Password, FieldKind::Date, FieldKind::Slider]
        );
        assert_eq!(form.fields[0].value, Some(json!("Anna")));
        assert_eq!(form.fields[1].about.as_deref(), Some("Their birthday."));
        let score = &form.fields[2];
        assert_eq!(
            (score.min, score.max, score.step, &score.value),
            (Some(0.0), Some(10.0), Some(1.0), &Some(json!(7)))
        );

        let refused = |children: Value| tree(children).unwrap_err();
        let said = refused(json!([{ "node": "Form", "command": "update",
            "fields": [{ "name": "rate", "kind": "slider" }] }]));
        assert!(said.contains("a slider goes from"), "{said}");
        // What it sends as written is no field of a form of every param.
        let read =
            tree(json!([{ "node": "Form", "command": "update", "params": { "id": 4 } }])).unwrap();
        let Node::Form(form) = &read.children[0] else {
            panic!("a Form");
        };
        assert_eq!(form.params["id"], 4);
        assert!(form.fields.iter().all(|field| field.name != "id"));
        let said = refused(json!([{ "node": "Form", "command": "update",
            "params": { "id": 4, "name": "Anna" }, "fields": [{ "name": "name" }] }]));
        assert!(
            said.contains("params.name: it is one of the form's fields too"),
            "{said}"
        );
        let said =
            refused(json!([{ "node": "Form", "command": "update", "params": { "who": 4 } }]));
        assert!(
            said.contains("(Form).params.who: the command update takes no param"),
            "{said}"
        );
        let said = refused(json!([{ "node": "Form", "command": "update",
            "fields": [{ "name": "name" }], "values": { "born": "2000-01-01" } }]));
        assert!(
            said.starts_with("children[0] (Form).values.born: the form has no field"),
            "{said}"
        );
    }

    #[test]
    fn a_rows_action_is_one_of_the_apps_commands_and_its_form_fills_the_rest() {
        let written = json!([{ "node": "Table", "search": true,
            "columns": [{ "key": "name", "title": "Name" },
                        { "key": "stage", "title": "Stage", "as": "badge", "tones": { "won": "good" } }],
            "rows": [{ "id": 1, "name": "Anna", "stage": "won" }],
            "actions": [
                { "label": "Edit", "command": "update", "take": { "id": "id", "name": "name" },
                  "fields": [{ "name": "name" }, { "name": "born" }] },
                { "label": "Reset", "command": "update", "take": { "id": "id" },
                  "params": { "score": 0 }, "confirm": "Reset Anna's score?", "tone": "bad" },
                { "label": "More", "command": "update", "params": { "id": 1 }, "form": true, "submit": "Save" } ] }]);
        let read = tree(written).unwrap();
        let Node::Table(table) = &read.children[0] else {
            panic!("a Table");
        };
        assert!(table.search);
        assert_eq!(table.columns[1].tones["won"], Tone::Good);
        let fields = |action: &Action| -> Vec<String> {
            let form = action.form.as_ref().unwrap();
            form.fields.iter().map(|field| field.name.clone()).collect()
        };
        assert_eq!(fields(&table.actions[0]), ["name", "born"]);
        assert_eq!(table.actions[0].form.as_ref().unwrap().submit, "Edit");
        assert_eq!(table.actions[2].form.as_ref().unwrap().submit, "Save");
        let reset = &table.actions[1];
        assert_eq!(
            (reset.form.is_none(), reset.confirm.as_deref(), reset.tone),
            (true, Some("Reset Anna's score?"), Tone::Bad)
        );
        // A form of every param leaves out what the action writes itself.
        assert_eq!(fields(&table.actions[2]), ["name", "born", "score", "rate"]);

        let refused = |children: Value| tree(children).unwrap_err();
        let said = refused(
            json!([{ "node": "Table", "columns": [{ "key": "n", "title": "N" }],
            "rows": [], "actions": [{ "label": "Go", "command": "update", "take": { "who": "id" } }] }]),
        );
        assert!(
            said.starts_with(
                "children[0] (Table).actions[0].take.who: the command update takes no param"
            ),
            "{said}"
        );
        let said = refused(json!([{ "node": "List", "items": [{ "title": "Anna",
            "actions": [{ "label": "Go", "command": "update", "take": { "id": "id" } }] }] }]));
        assert!(said.contains("an item has no row to take from"), "{said}");
        let said = refused(json!([{ "node": "List", "items": [{ "title": "Anna",
            "actions": [{ "label": "Edit", "command": "update", "params": { "id": 1 },
                          "form": true, "confirm": "Sure?" }] }] }]));
        assert!(
            said.contains("a question or opens a form, not both"),
            "{said}"
        );
        let said = refused(json!([{ "node": "List", "items": [{ "title": "Anna",
            "actions": [{ "label": "Purge", "command": "purge" }] }] }]));
        assert!(said.contains("\"ui\": true"), "{said}");
    }

    #[test]
    fn a_row_an_item_and_a_link_open_another_of_the_apps_views() {
        let written = json!([
            { "node": "Table", "columns": [{ "key": "name", "title": "Name" }],
              "rows": [{ "id": 1, "name": "Anna" }],
              "open": { "view": "card", "take": { "id": "id" } } },
            { "node": "List", "items": [
                { "title": "Anna", "open": { "view": "card", "params": { "id": 1 } } }] },
            { "node": "Link", "label": "All clients", "view": "home" }
        ]);
        let read = tree(written).unwrap();
        let Node::Table(table) = &read.children[0] else {
            panic!("a Table");
        };
        assert_eq!(table.open.as_ref().unwrap().take["id"], "id");
        let Node::Link(link) = &read.children[2] else {
            panic!("a Link");
        };
        assert_eq!((&*link.label, &*link.open.view), ("All clients", "home"));
        assert_eq!(
            serde_json::to_value(link).unwrap(),
            json!({ "label": "All clients", "view": "home", "params": {}, "take": {} })
        );

        let refused = |children: Value| tree(children).unwrap_err();
        let said = refused(json!([{ "node": "Link", "label": "Add", "view": "add" }]));
        assert!(said.contains("add is not a view"), "{said}");
        let said = refused(json!([{ "node": "Link", "label": "Gone", "view": "gone" }]));
        assert!(said.contains("clients has no view gone"), "{said}");
        let said = refused(
            json!([{ "node": "Link", "label": "Anna", "view": "card", "params": { "who": 1 } }]),
        );
        assert!(said.contains("the view card takes no param who"), "{said}");
        let said = refused(
            json!([{ "node": "Link", "label": "Anna", "view": "card", "take": { "id": "id" } }]),
        );
        assert!(said.contains("only a Table's row has keys"), "{said}");
        let said = refused(json!([{ "node": "Link", "label": "Anna", "view": "card" }]));
        assert!(
            said.contains("the view card requires the param id"),
            "{said}"
        );
        let said = refused(
            json!([{ "node": "Table", "columns": [{ "key": "name", "title": "Name" }],
            "rows": [{ "id": 1, "name": "Anna" }],
            "open": { "view": "card", "take": { "id": "ID" } } }]),
        );
        assert!(
            said.contains("(Table).open.take: no row has the key ID"),
            "{said}"
        );
    }

    #[test]
    fn nodes_hold_nodes_and_each_is_read_where_it_is() {
        let written = json!([
            { "node": "Grid", "columns": 3, "children": [
                { "node": "Stat", "label": "Clients", "value": 12, "about": "+2 this week", "tone": "good" },
                { "node": "Progress", "value": 3, "max": 5, "label": "Onboarding" } ] },
            { "node": "Tabs", "tabs": [
                { "title": "All", "children": [{ "node": "Separator" }] },
                { "title": "Chart", "children": [
                    { "node": "Chart", "kind": "bar", "x": "month",
                      "series": [{ "key": "won", "title": "Won" }],
                      "rows": [{ "month": "Jan", "won": 3 }] } ] } ] },
            { "node": "Accordion", "items": [{ "title": "More", "children": [
                { "node": "Alert", "title": "Two invoices are late", "tone": "warn" } ] }] },
            { "node": "Dialog", "label": "Add", "title": "Add a client", "children": [
                { "node": "Form", "command": "add" } ] }
        ]);
        let read = tree(written).unwrap();
        let names: Vec<String> = (read.children.iter())
            .map(|node| {
                serde_json::to_value(node).unwrap()["node"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(names, ["Grid", "Tabs", "Accordion", "Dialog"]);
        let Node::Tabs(tabs) = &read.children[1] else {
            panic!("Tabs");
        };
        assert!(matches!(tabs.tabs[1].children[0], Node::Chart(_)));

        let refused = |children: Value| tree(children).unwrap_err();
        let said = refused(json!([{ "node": "Tabs", "tabs": [] }]));
        assert!(
            said.starts_with("children[0] (Tabs).tabs: it is a list of"),
            "{said}"
        );
        let said = refused(json!([{ "node": "Tabs", "tabs": [
            { "title": "All", "children": [{ "node": "Tabel" }] }] }]));
        assert!(
            said.starts_with(
                "children[0] (Tabs).tabs[0].children[0] (Tabel): there is no such node"
            ),
            "{said}"
        );
        let said = refused(json!([{ "node": "Grid", "columns": 9, "children": [] }]));
        assert!(said.contains("it has 1 to 6 columns"), "{said}");
        let said = refused(json!([{ "node": "Stat", "label": "Clients", "value": [1] }]));
        assert!(said.contains("it is text or a number"), "{said}");
        let said = refused(
            json!([{ "node": "Chart", "kind": "bar", "x": "m", "series": [], "rows": [] }]),
        );
        assert!(said.contains("it draws 1 to 6 series"), "{said}");
        let said = refused(json!([{ "node": "Separator", "thick": true }]));
        assert!(
            said.starts_with("children[0] (Separator): unknown field `thick`"),
            "{said}"
        );
    }

    #[test]
    fn what_a_tree_gets_wrong_is_refused_by_where_it_is() {
        let refused = |children: Value| tree(children).unwrap_err();
        let said = refused(json!([{ "node": "Card", "children": [{ "node": "Tabel" }] }]));
        assert!(
            said.starts_with("children[0] (Card).children[0] (Tabel): there is no such node"),
            "{said}"
        );
        let said = refused(json!([{ "node": "Badge", "text": "3", "colour": "red" }]));
        assert!(
            said.starts_with("children[0] (Badge): unknown field `colour`"),
            "{said}"
        );
        let said = refused(
            json!([{ "node": "Table", "columns": [{ "key": "tags", "title": "Tags" }],
            "rows": [{ "tags": "a" }, { "tags": ["a"] }] }]),
        );
        assert!(
            said.starts_with("children[0] (Table).rows[1].tags: a cell is"),
            "{said}"
        );
        // A control sends only the App's own command, marked for a
        // screen.
        let said = refused(json!([{ "node": "Button", "label": "Purge", "command": "purge" }]));
        assert!(said.contains("\"ui\": true"), "{said}");
        let said = refused(json!([{ "node": "Button", "label": "Find", "command": "find" }]));
        assert!(said.contains("find is not a command"), "{said}");
        let said = refused(json!([{ "node": "Form", "command": "send" }]));
        assert!(said.contains("clients has no command send"), "{said}");
        let said = refused(json!([{ "node": "Form", "command": "tag" }]));
        assert!(
            said.starts_with("children[0] (Form).fields (tags): a form has no field for"),
            "{said}"
        );
        let said = refused(
            json!([{ "node": "Form", "command": "add", "fields": [{ "name": "vip", "kind": "text" }] }]),
        );
        assert!(said.contains("its kind follows the param's type"), "{said}");
        // And no Tree at all.
        assert!(
            resolved(json!([]), &clients(), 7)
                .unwrap_err()
                .contains("a view answers a Tree")
        );
        let said = resolved(json!({ "children": [] }), &clients(), 7).unwrap_err();
        assert!(
            said.starts_with("the Tree: missing field `title`"),
            "{said}"
        );
    }

    #[test]
    fn a_tree_is_held_to_its_limits() {
        let rows: Vec<Value> = (0..=ROWS).map(|n| json!({ "n": n })).collect();
        let long =
            json!([{ "node": "Table", "columns": [{ "key": "n", "title": "N" }], "rows": rows }]);
        assert!(tree(long).unwrap_err().contains("shows at most 1000"));
        let many: Vec<Value> = (0..=NODES)
            .map(|_| json!({ "node": "Badge", "text": "1" }))
            .collect();
        assert!(tree(json!(many)).unwrap_err().contains("at most 500 nodes"));
    }
}
