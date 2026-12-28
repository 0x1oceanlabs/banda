//! Deserialization, limit enforcement and command/view/form resolution for
//! an App's [`Tree`].

use super::*;
use crate::folder::{Declared, Folder};
use banda_kernel::Kind;
use serde::de::DeserializeOwned;

/// The names of the nodes, as a refusal lists them.
const NAMES: &str = "Card, Grid, Tabs, Accordion, Dialog, Table, List, Chart, Stat, Progress, Form, Button, Link, Badge, Alert, Empty, Separator and Markdown";

/// A Tree's own props, beside its children.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Titled {
    title: String,
    about: Option<String>,
}

/// A Card's props, beside its children.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Boxed {
    title: Option<String>,
    about: Option<String>,
}

/// A Grid's props, beside its children.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Across {
    columns: Option<u8>,
}

/// A Section's props, beside its children.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Headed {
    title: String,
}

/// A Dialog's props, beside its children.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opened {
    label: String,
    title: String,
    about: Option<String>,
}

/// A Table as an App writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenTable {
    columns: Vec<Column>,
    rows: Vec<Map<String, Value>>,
    empty: Option<String>,
    #[serde(default)]
    search: bool,
    open: Option<Open>,
    #[serde(default)]
    actions: Vec<WrittenAction>,
}

/// A List as an App writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenList {
    items: Vec<WrittenItem>,
    empty: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenItem {
    title: String,
    about: Option<String>,
    badge: Option<String>,
    #[serde(default)]
    tone: Tone,
    open: Option<Open>,
    #[serde(default)]
    actions: Vec<WrittenAction>,
}

/// An action as an App writes it: `"form": true` for a form of every
/// param it does not write or take, or `fields` to choose them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenAction {
    label: String,
    command: String,
    #[serde(default)]
    params: Map<String, Value>,
    #[serde(default)]
    take: BTreeMap<String, String>,
    confirm: Option<String>,
    #[serde(default)]
    form: bool,
    fields: Option<Vec<WrittenField>>,
    /// The words on its form's button: its label when unsaid.
    submit: Option<String>,
    #[serde(default)]
    tone: Tone,
}

/// A Form as an App writes it: `fields` only to choose among its
/// command's params, to order them or to say more of one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenForm {
    title: Option<String>,
    command: String,
    submit: Option<String>,
    fields: Option<Vec<WrittenField>>,
    /// What its fields hold as it opens, by param.
    #[serde(default)]
    values: Map<String, Value>,
    #[serde(default)]
    params: Map<String, Value>,
}

/// One field as an App writes it: the rest comes from the param.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenField {
    name: String,
    label: Option<String>,
    kind: Option<FieldKind>,
    placeholder: Option<String>,
    about: Option<String>,
}

/// A node with no props of its own, beside what was taken from it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

/// The Tree `answer` is, which a view of `app` answered from what its
/// Project held at `at`: read, held to its limits, its controls checked
/// against the App's commands and its Forms filled from their params.
/// Refused with where in the Tree and why.
pub fn resolved(answer: Value, app: &Folder, at: i64) -> Result<Tree, String> {
    let Value::Object(mut tree) = answer else {
        return Err("a view answers a Tree, an object with \"title\" and \"children\".".to_owned());
    };
    let mut nodes = 0;
    let children = children(tree.remove("children"), "children", app, &mut nodes)?;
    let Titled { title, about } = read(tree, "the Tree")?;
    Ok(Tree {
        at,
        title,
        about,
        children,
    })
}

/// Props read from what is left of a node, an unknown one refused.
fn read<T: DeserializeOwned>(props: Map<String, Value>, at: &str) -> Result<T, String> {
    serde_json::from_value(Value::Object(props)).map_err(|error| format!("{at}: {error}."))
}

fn children(
    written: Option<Value>,
    at: &str,
    app: &Folder,
    nodes: &mut usize,
) -> Result<Vec<Node>, String> {
    let Some(Value::Array(written)) = written else {
        return Err(format!("{at}: it is a list of nodes."));
    };
    (written.into_iter().enumerate())
        .map(|(place, child)| node(child, &format!("{at}[{place}]"), app, nodes))
        .collect()
}

fn node(written: Value, at: &str, app: &Folder, nodes: &mut usize) -> Result<Node, String> {
    *nodes += 1;
    if *nodes > NODES {
        return Err(format!(
            "a Tree holds at most {NODES} nodes: show less, and the rest by the view's params."
        ));
    }
    let Value::Object(mut props) = written else {
        return Err(format!("{at}: a node is an object with \"node\"."));
    };
    let Some(Value::String(name)) = props.remove("node") else {
        return Err(format!("{at}: it has no \"node\": the nodes are {NAMES}."));
    };
    let at = &format!("{at} ({name})");
    Ok(match name.as_str() {
        "Card" => {
            let children = within(&mut props, at, app, nodes)?;
            let Boxed { title, about } = read(props, at)?;
            Node::Card(Card {
                title,
                about,
                children,
            })
        }
        "Grid" => {
            let children = within(&mut props, at, app, nodes)?;
            let Across { columns } = read(props, at)?;
            if columns.is_some_and(|columns| !(1..=ACROSS).contains(&usize::from(columns))) {
                return Err(format!("{at}: it has 1 to {ACROSS} columns."));
            }
            Node::Grid(Grid { columns, children })
        }
        "Tabs" => {
            let tabs = sections(props.remove("tabs"), &format!("{at}.tabs"), app, nodes)?;
            read::<Nothing>(props, at)?;
            Node::Tabs(Tabs { tabs })
        }
        "Accordion" => {
            let items = sections(props.remove("items"), &format!("{at}.items"), app, nodes)?;
            read::<Nothing>(props, at)?;
            Node::Accordion(Accordion { items })
        }
        "Dialog" => {
            let children = within(&mut props, at, app, nodes)?;
            let Opened {
                label,
                title,
                about,
            } = read(props, at)?;
            Node::Dialog(Dialog {
                label,
                title,
                about,
                children,
            })
        }
        "Table" => Node::Table(table(read(props, at)?, app, at)?),
        "List" => {
            let WrittenList { items, empty } = read(props, at)?;
            most(items.len(), "items", at)?;
            let items = (items.into_iter().enumerate())
                .map(|(place, item)| {
                    let at = &format!("{at}.items[{place}]");
                    Ok(Item {
                        actions: actions(item.actions, false, app, at)?,
                        open: (item.open)
                            .map(|open| opened(open, None, app, &format!("{at}.open")))
                            .transpose()?,
                        title: item.title,
                        about: item.about,
                        badge: item.badge,
                        tone: item.tone,
                    })
                })
                .collect::<Result<_, String>>()?;
            Node::List(List { items, empty })
        }
        "Chart" => Node::Chart(chart(read(props, at)?, at)?),
        "Stat" => {
            let stat: Stat = read(props, at)?;
            if !(stat.value.is_string() || stat.value.is_number()) {
                return Err(format!("{at}.value: it is text or a number."));
            }
            Node::Stat(stat)
        }
        "Progress" => {
            let progress: Progress = read(props, at)?;
            if progress.max <= 0.0 {
                return Err(format!("{at}.max: it is more than 0."));
            }
            Node::Progress(progress)
        }
        "Form" => Node::Form(form(read(props, at)?, &Map::new(), app, at)?),
        "Button" => {
            let button: Button = read(props, at)?;
            command(app, &button.command, at)?;
            Node::Button(button)
        }
        "Link" => {
            let link: Link = read(props, at)?;
            Node::Link(Link {
                open: opened(link.open, None, app, at)?,
                label: link.label,
            })
        }
        "Badge" => Node::Badge(read(props, at)?),
        "Alert" => Node::Alert(read(props, at)?),
        "Empty" => Node::Empty(read(props, at)?),
        "Separator" => Node::Separator(read(props, at)?),
        "Markdown" => Node::Markdown(read(props, at)?),
        _ => {
            return Err(format!(
                "{at}: there is no such node: the nodes are {NAMES}."
            ));
        }
    })
}

/// The children of the node at `at`, taken out of its props.
fn within(
    props: &mut Map<String, Value>,
    at: &str,
    app: &Folder,
    nodes: &mut usize,
) -> Result<Vec<Node>, String> {
    children(
        props.remove("children"),
        &format!("{at}.children"),
        app,
        nodes,
    )
}

/// The Sections of Tabs or an Accordion: at least one.
fn sections(
    written: Option<Value>,
    at: &str,
    app: &Folder,
    nodes: &mut usize,
) -> Result<Vec<Section>, String> {
    let wrong = || format!("{at}: it is a list of {{ \"title\", \"children\" }}, at least one.");
    let Some(Value::Array(written)) = written else {
        return Err(wrong());
    };
    if written.is_empty() {
        return Err(wrong());
    }
    (written.into_iter().enumerate())
        .map(|(place, section)| {
            let at = &format!("{at}[{place}]");
            let Value::Object(mut props) = section else {
                return Err(wrong());
            };
            let children = within(&mut props, at, app, nodes)?;
            let Headed { title } = read(props, at)?;
            Ok(Section { title, children })
        })
        .collect()
}

/// Whether `value` is text, a number, true, false or null.
fn plain(value: &Value) -> bool {
    !(value.is_array() || value.is_object())
}

/// Whether every cell of `rows` is text, a number, true, false or null.
fn cells(rows: &[Map<String, Value>], at: &str) -> Result<(), String> {
    for (place, row) in rows.iter().enumerate() {
        if let Some((key, _)) = row.iter().find(|(_, cell)| !plain(cell)) {
            return Err(format!(
                "{at}.rows[{place}].{key}: a cell is text, a number, true, false or null."
            ));
        }
    }
    Ok(())
}

fn chart(chart: Chart, at: &str) -> Result<Chart, String> {
    if chart.series.is_empty() || chart.series.len() > ACROSS {
        return Err(format!("{at}: it draws 1 to {ACROSS} series."));
    }
    most(chart.rows.len(), "rows", at)?;
    cells(&chart.rows, at)?;
    Ok(chart)
}

/// What `open` opens, checked: one of the App's own views, with params
/// the view takes and every one it requires. `rows` are the rows it
/// takes from, a Table's: nothing else has keys to take.
fn opened(
    open: Open,
    rows: Option<&[Map<String, Value>]>,
    app: &Folder,
    at: &str,
) -> Result<Open, String> {
    let declared = match app.declared(&open.view) {
        Some(declared) if declared.kind == Kind::View => declared,
        Some(_) => {
            return Err(format!(
                "{at}: {} is not a view: only a view is opened, and a command is sent by a Button.",
                open.view
            ));
        }
        None => {
            return Err(format!(
                "{at}: {} has no view {}: declare it in methods.json with \"kind\": \"view\".",
                app.id, open.view
            ));
        }
    };
    match rows {
        None if !open.take.is_empty() => {
            return Err(format!(
                "{at}.take: only a Table's row has keys to take from: write its params."
            ));
        }
        // A key no row has is a slip of the pen: a row leaves out only
        // what it has nothing for.
        Some(rows) if !rows.is_empty() => {
            let missing = |key: &&String| !rows.iter().any(|row| row.contains_key(*key));
            if let Some(key) = open.take.values().find(missing) {
                return Err(format!("{at}.take: no row has the key {key}."));
            }
        }
        _ => {}
    }
    let takes = declared.params.get("properties").and_then(Value::as_object);
    let given = |name: &str| open.params.contains_key(name) || open.take.contains_key(name);
    let named = open.params.keys().chain(open.take.keys());
    if let Some(name) = { named }.find(|name| !takes.is_some_and(|takes| takes.contains_key(*name)))
    {
        return Err(format!(
            "{at}: the view {} takes no param {name}: declare it in the view's params.",
            declared.name
        ));
    }
    let required = declared.params.get("required").and_then(Value::as_array);
    let required = required.into_iter().flatten().filter_map(Value::as_str);
    if let Some(name) = { required }.find(|name| !given(name)) {
        return Err(format!(
            "{at}: the view {} requires the param {name}: write it in \"params\", or take it from the row.",
            declared.name
        ));
    }
    Ok(open)
}

/// The actions of a row or an item, each checked as a control is. Only a
/// row has keys to take from.
fn actions(
    written: Vec<WrittenAction>,
    row: bool,
    app: &Folder,
    at: &str,
) -> Result<Vec<Action>, String> {
    (written.into_iter().enumerate())
        .map(|(place, action)| {
            let at = &format!("{at}.actions[{place}]");
            if !row && !action.take.is_empty() {
                return Err(format!(
                    "{at}.take: an item has no row to take from: write its params."
                ));
            }
            let declared = command(app, &action.command, at)?;
            let none = Map::new();
            let params =
                (declared.params.get("properties").and_then(Value::as_object)).unwrap_or(&none);
            if let Some(name) = (action.take.keys()).find(|name| !params.contains_key(*name)) {
                return Err(format!(
                    "{at}.take.{name}: the command {} takes no param of that name.",
                    declared.name
                ));
            }
            if action.confirm.is_some() && (action.form || action.fields.is_some()) {
                return Err(format!(
                    "{at}: it asks a question or opens a form, not both: a form is sent by its own button."
                ));
            }
            // The form fills what the action does not write: what it
            // takes from the row is what the form holds as it opens.
            let form = (action.form || action.fields.is_some())
                .then(|| {
                    let written = WrittenForm {
                        title: None,
                        command: action.command.clone(),
                        submit: Some(action.submit.unwrap_or_else(|| action.label.clone())),
                        fields: action.fields,
                        values: Map::new(),
                        params: Map::new(),
                    };
                    form(written, &action.params, app, at)
                })
                .transpose()?;
            Ok(Action {
                label: action.label,
                command: action.command,
                params: action.params,
                take: action.take,
                confirm: action.confirm,
                form,
                tone: action.tone,
            })
        })
        .collect()
}

fn most(count: usize, what: &str, at: &str) -> Result<(), String> {
    if count > ROWS {
        return Err(format!(
            "{at}: it has {count} {what}, and shows at most {ROWS}: answer fewer, and the rest by the view's params."
        ));
    }
    Ok(())
}

fn table(written: WrittenTable, app: &Folder, at: &str) -> Result<Table, String> {
    if written.columns.is_empty() || written.columns.len() > COLUMNS {
        return Err(format!("{at}: it has 1 to {COLUMNS} columns."));
    }
    most(written.rows.len(), "rows", at)?;
    cells(&written.rows, at)?;
    Ok(Table {
        actions: actions(written.actions, true, app, at)?,
        open: (written.open)
            .map(|open| opened(open, Some(&written.rows), app, &format!("{at}.open")))
            .transpose()?,
        columns: written.columns,
        rows: written.rows,
        empty: written.empty,
        search: written.search,
    })
}

/// The command of `app` a control at `at` names: its own, and marked
/// `ui`.
fn command<'a>(app: &'a Folder, name: &str, at: &str) -> Result<&'a Declared, String> {
    match app.declared(name) {
        Some(declared) if declared.kind == Kind::Command && declared.ui => Ok(declared),
        Some(declared) if declared.kind == Kind::Command => Err(format!(
            "{at}: the command {name} is not marked for a screen: write \"ui\": true on it in methods.json."
        )),
        Some(_) => Err(format!(
            "{at}: {name} is not a command: a control sends one of the App's commands."
        )),
        None => Err(format!(
            "{at}: {} has no command {name}: a control sends one of the App's own.",
            app.id
        )),
    }
}

/// The Form `written` is, its fields from its command's params. `sent`
/// are the params its control writes itself, which a form of every param
/// leaves out.
fn form(
    written: WrittenForm,
    sent: &Map<String, Value>,
    app: &Folder,
    at: &str,
) -> Result<Form, String> {
    let declared = command(app, &written.command, at)?;
    let none = Map::new();
    let params = (declared.params.get("properties").and_then(Value::as_object)).unwrap_or(&none);
    let required: Vec<&str> = (declared.params.get("required").and_then(Value::as_array))
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    // The params the App chose, in its order; or every param, in the
    // order methods.json writes them.
    let every = written.fields.is_none();
    let chosen = written.fields.unwrap_or_else(|| {
        let field = |name: &String| WrittenField {
            name: name.clone(),
            label: None,
            kind: None,
            placeholder: None,
            about: None,
        };
        (params.keys())
            .filter(|name| !sent.contains_key(*name) && !written.params.contains_key(*name))
            .map(field)
            .collect()
    });
    let mut values = written.values;
    let mut fields = Vec::with_capacity(chosen.len());
    for field in chosen {
        let at = &format!("{at}.fields ({})", field.name);
        let schema = params.get(&field.name).ok_or_else(|| {
            format!(
                "{at}: the command {} takes no param of that name.",
                declared.name
            )
        })?;
        let required = required.contains(&&*field.name);
        let Some((kind, options)) = filled_with(schema) else {
            // A list or an object has no field. A Form of every param
            // leaves it out, unless the command cannot go without it.
            if every && !required {
                continue;
            }
            return Err(format!(
                "{at}: a form has no field for what that param takes, a list or an object: send it with a Button's params, or take it apart into params a form fills."
            ));
        };
        let kind = match field.kind {
            None => kind,
            Some(asked) if asked.family() == kind.family() => asked,
            Some(_) => {
                return Err(format!(
                    "{at}: its kind follows the param's type: text may be a textarea, date, time, datetime, email, url or password; a number a slider; one of an enum a radio; true or false a switch."
                ));
            }
        };
        let number = |key: &str| schema.get(key).and_then(Value::as_f64);
        let (min, max) = (number("minimum"), number("maximum"));
        if kind == FieldKind::Slider && (min.is_none() || max.is_none()) {
            return Err(format!(
                "{at}: a slider goes from the param's \"minimum\" to its \"maximum\": write both in methods.json."
            ));
        }
        let value = values.remove(&field.name);
        if value.as_ref().is_some_and(|value| !plain(value)) {
            return Err(format!(
                "{at}: what it holds is text, a number, true, false or null."
            ));
        }
        fields.push(Field {
            label: field.label.unwrap_or_else(|| label(schema, &field.name)),
            placeholder: field.placeholder,
            about: field.about,
            value,
            min,
            max,
            // Where the param says no step, a whole number goes by ones
            // and a slider by a hundredth of its way.
            step: number("multipleOf").or_else(|| {
                if schema.get("type").and_then(Value::as_str) == Some("integer") {
                    return Some(1.0);
                }
                (kind == FieldKind::Slider).then_some((max? - min?) / 100.0)
            }),
            name: field.name,
            kind,
            required,
            options,
        });
    }
    if let Some(field) = (fields.iter()).find(|field| written.params.contains_key(&field.name)) {
        return Err(format!(
            "{at}.params.{}: it is one of the form's fields too: write it or let the form fill it.",
            field.name
        ));
    }
    if let Some(name) = (written.params.keys()).find(|name| !params.contains_key(*name)) {
        return Err(format!(
            "{at}.params.{name}: the command {} takes no param of that name.",
            declared.name
        ));
    }
    if let Some(name) = values.keys().next() {
        return Err(format!(
            "{at}.values.{name}: the form has no field of that name."
        ));
    }
    Ok(Form {
        title: written.title,
        submit: written.submit.unwrap_or_else(|| words(&declared.name)),
        command: written.command,
        params: written.params,
        fields,
    })
}

/// What a form fills a param of this JSON Schema with, and a select's
/// options; none for what a form has no field for, a list or an object.
fn filled_with(schema: &Value) -> Option<(FieldKind, Vec<Choice>)> {
    let one_of = schema.get("enum").and_then(Value::as_array);
    match schema.get("type").and_then(Value::as_str)? {
        "string" => match one_of {
            Some(options) => {
                let choice = |option: &Value| {
                    let value = option.as_str()?.to_owned();
                    Some(Choice {
                        label: value.clone(),
                        value,
                    })
                };
                let options: Option<Vec<Choice>> = options.iter().map(choice).collect();
                Some((FieldKind::Select, options?))
            }
            None => {
                let kind = match schema.get("format").and_then(Value::as_str) {
                    Some("date") => FieldKind::Date,
                    Some("time") => FieldKind::Time,
                    Some("date-time") => FieldKind::Datetime,
                    Some("email") => FieldKind::Email,
                    Some("uri" | "url") => FieldKind::Url,
                    Some("password") => FieldKind::Password,
                    _ => FieldKind::Text,
                };
                Some((kind, Vec::new()))
            }
        },
        "integer" | "number" if one_of.is_none() => Some((FieldKind::Number, Vec::new())),
        "boolean" => Some((FieldKind::Checkbox, Vec::new())),
        _ => None,
    }
}

/// A field's label: the param's `title`, or its name in words.
fn label(schema: &Value, name: &str) -> String {
    (schema.get("title").and_then(Value::as_str)).map_or_else(|| words(name), str::to_owned)
}

/// A name in words: `first_name` as "First name".
fn words(name: &str) -> String {
    let spaced = name.replace('_', " ");
    let mut letters = spaced.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => spaced,
    }
}
