//! `banda methods`: what Banda can be asked, from the `methods!` tables
//! (ADR 0171, decisions 1 and 2). With no name, a line a method; with a
//! module's name, that module's; with a method's or a tool's, what it is
//! about, what it takes and a call of it to start from. No engine: the
//! tables are built into the program, and an installed App's are read
//! from its folder.

use crate::Failure;
use crate::modules;
use banda_kernel::methods::{Takes, Tool};
use banda_kernel::{Does, Kind, Method, Refusal};
use serde_json::{Map, Value, json};
use std::path::Path;

/// One method, as `banda methods` knows it.
pub struct Known {
    /// `<module>.<method>`, as `banda call` takes it.
    pub method: String,
    pub line: Method,
    /// Its tool, which an installed App's method takes its schema from.
    pub tool: Option<Tool>,
    /// What each line of its table takes, made when asked: Banda's own
    /// tables keep it.
    takes: Option<fn() -> Takes>,
}

impl Known {
    /// The schema of what it takes: every line of Banda's own tables has
    /// one, and of an installed App's, a tool's.
    pub fn takes(&self) -> Option<Value> {
        let Some(takes) = self.takes else {
            return self.tool.as_ref().map(|tool| tool.schema.clone());
        };
        let mut takes = takes().into_iter();
        takes.find_map(|(name, takes)| (name == self.line.name).then_some(takes))
    }
}

/// Every method of the kernel's own, of Banda's parts, then of the Apps
/// installed in `installed`.
pub fn known(installed: Option<&Path>) -> Vec<Known> {
    // The kernel's own tables have no tool.
    let own = (banda_kernel::methods::own().into_iter())
        .map(|(module, _, _, lines, takes)| (module.to_owned(), lines, Vec::new(), Some(takes)));
    let parts = modules::tables();
    let apps = installed.map(modules::installed_tables).unwrap_or_default();
    let all = own.chain(parts).chain(apps);
    all.flat_map(|(module, lines, tools, takes)| {
        lines.into_iter().map(move |line| {
            let method = format!("{module}.{}", line.name);
            let tool = tools.iter().find(|tool| tool.method == method).cloned();
            Known {
                method,
                line,
                tool,
                takes,
            }
        })
    })
    .collect()
}

/// Whether `method` keeps a receipt, so a call of it that broke off can
/// be repeated under its ID: a command, of Banda's own tables or of an
/// App installed in `installed`. One the CLI does not know, as another
/// machine's App, counts as keeping none, as MCP counts a tool with no
/// kind.
pub fn keeps_receipt(method: &str, installed: Option<&Path>) -> bool {
    (known(installed).iter())
        .any(|known| known.method == method && known.line.kind == Kind::Command)
}

/// What `refusal` says where it ended a stream of `method` the engine had
/// opened: one that acts may have run, as the window's client says it too
/// (`sdk/contract/src/engine.ts`).
pub fn cut_off(method: &str, refusal: Refusal, installed: Option<&Path>) -> Refusal {
    let acts = |known: &Known| known.method == method && known.line.does == Does::Act;
    match known(installed).iter().any(acts) {
        true => Refusal::may_have_run(format!(
            "{} What was asked may have been done.",
            refusal.message
        )),
        false => refusal,
    }
}

/// A word of the contract as it is written in JSON: `command`, `read`.
fn word(of: impl serde::Serialize) -> String {
    let said = serde_json::to_value(of).unwrap_or_default();
    match said.as_str() {
        Some(word) => word.to_owned(),
        None => said.to_string(),
    }
}

/// The first sentence of what a method is about, on one line with no tab:
/// an App's may be written in many.
fn in_short(about: &str) -> String {
    let line = about.trim().lines().next().unwrap_or_default();
    let first = line.split_once(". ").map_or(line, |(first, _)| first);
    first.trim_end_matches('.').replace('\t', " ")
}

/// The schema of a field, in the schema `whole`: one named elsewhere in
/// it is looked up.
pub fn resolved<'a>(mut field: &'a Value, whole: &'a Value) -> &'a Value {
    let named = |field: &'a Value| field["$ref"].as_str()?.rsplit('/').next();
    while let Some(named) = named(field) {
        field = &whole["$defs"][named];
    }
    field
}

/// The names of `others` near `name`, the closest first, five at most: a
/// letter or two mistyped, and in a short name one.
pub fn nearest<'a>(name: &str, others: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let most = if name.len() > 6 { NEAR } else { 1 };
    let mut near: Vec<(usize, &str)> = others
        .map(|other| (strsim::damerau_levenshtein(name, other), other))
        .filter(|(far, _)| name.len() > 2 && *far <= most)
        .collect();
    near.sort();
    near.dedup();
    near.into_iter().map(|(_, other)| other).take(5).collect()
}

/// A value to start from for a field of this schema, in the schema
/// `whole`: a type named elsewhere in it is looked up, and of several
/// the first is taken.
fn placeholder(name: &str, field: &Value, whole: &Value) -> Value {
    let field = resolved(field, whole);
    if let Some(said) = field.get("const") {
        return said.clone();
    }
    if let Some(first) = field["enum"].as_array().and_then(|said| said.first()) {
        return first.clone();
    }
    let several = (["anyOf", "oneOf"].iter()).find_map(|key| field[*key].as_array());
    let first = several.and_then(|of| of.iter().find(|one| one["type"] != "null"));
    if let Some(first) = first {
        return placeholder(name, first, whole);
    }
    let kind = match &field["type"] {
        Value::Array(kinds) => kinds.iter().find(|kind| *kind != "null").cloned(),
        kind => Some(kind.clone()),
    };
    match kind.as_ref().and_then(Value::as_str) {
        Some("integer" | "number") => json!(0),
        Some("boolean") => json!(false),
        Some("array") => json!([]),
        Some("object") => Value::Object(fields(field, whole)),
        _ => json!(format!("<{name}>")),
    }
}

/// The fields `schema` must have, each with a value to start from; where
/// it must have none, those it takes that are never null.
fn fields(schema: &Value, whole: &Value) -> Map<String, Value> {
    let properties = schema["properties"].as_object();
    let required: Vec<&str> = (schema["required"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    let names: Vec<&str> = match required.is_empty() {
        false => required,
        true => (properties.into_iter().flatten())
            .filter(|(_, field)| field["type"].is_string())
            .map(|(name, _)| name.as_str())
            .collect(),
    };
    (names.into_iter())
        .map(|name| {
            let start = placeholder(name, &schema["properties"][name], whole);
            (name.to_owned(), start)
        })
        .collect()
}

/// A call of `method` to start from, with a value in each field to put
/// its own in place of.
fn example(method: &str, schema: &Value) -> String {
    let fields = fields(schema, schema);
    match fields.is_empty() {
        true => format!("banda call {method}"),
        false => format!("banda call {method} '{}'", Value::Object(fields)),
    }
}

/// One method whole, as a JSON object.
fn whole(known: &Known) -> Value {
    let mut said = json!({
        "method": known.method,
        "kind": word(known.line.kind),
        "does": word(known.line.does),
        "right": word(known.line.right),
        "about": known.line.about,
    });
    if let Some(tool) = &known.tool {
        said["tool"] = json!(tool.name);
    }
    if let Some(takes) = known.takes() {
        said["example"] = json!(example(&known.method, &takes));
        said["takes"] = takes;
    }
    said
}

/// Whether `name` is the method's tool, by its name now or one it had.
pub fn answers_to(known: &Known, name: &str) -> bool {
    let tool = known.tool.as_ref();
    tool.is_some_and(|tool| tool.name == name || tool.was.iter().any(|was| was == name))
}

/// What `name` names: one method by its whole name, else a module's
/// methods, else one method by its tool's name. A tool may be named as a
/// module is, as `problems`: the module comes first.
fn named<'a>(known: &'a [Known], name: &str) -> Vec<&'a Known> {
    if let Some(one) = known.iter().find(|known| known.method == name) {
        return vec![one];
    }
    let module = format!("{name}.");
    let of: Vec<&Known> = (known.iter())
        .filter(|known| known.method.starts_with(&module))
        .collect();
    match of.is_empty() {
        false => of,
        true => (known.iter().find(|known| answers_to(known, name)))
            .into_iter()
            .collect(),
    }
}

/// `banda methods [NAME]`.
pub fn methods(name: Option<String>, json: bool, installed: Option<&Path>) -> Result<(), Failure> {
    let known = known(installed);
    let listed: Vec<&Known> = match &name {
        None => known.iter().collect(),
        Some(name) => named(&known, name),
    };
    match (listed.as_slice(), &name) {
        ([], Some(name)) => return Err(Failure::Refused(none(name, &known))),
        // One method, named by itself or by its tool: whole.
        ([only], Some(name)) if only.method == *name || answers_to(only, name) => {
            crate::say!("{}", whole(only));
            return Ok(());
        }
        _ => {}
    }
    for known in listed {
        let (line, about) = (&known.line, in_short(&known.line.about));
        match json {
            true => crate::say!(
                "{}",
                json!({
                    "method": known.method, "kind": word(line.kind), "does": word(line.does),
                    "tool": line.tool, "about": about,
                })
            ),
            false => crate::say!(
                "{}\t{}\t{}\t{}\t{about}",
                known.method,
                word(line.kind),
                word(line.does),
                line.tool.unwrap_or("-"),
            ),
        }
    }
    Ok(())
}

/// Whether `refusal` says its engine has no method `method`: it names it
/// as `unknown` (ADR 0183, decision 4; every Stable since 0.2705).
pub fn lacks(refusal: &Refusal, method: &str) -> bool {
    refusal.code == banda_kernel::Code::Invalid && refusal.unknown.as_deref() == Some(method)
}

/// What `banda call` says after the engine says a name is no
/// method (ADR 0171, decision 7): the methods near it. Any other refusal
/// is left as it is, and so is one for a name these tables hold, which
/// that engine or Project does not serve.
pub fn next_step(method: &str, mut refusal: Refusal, installed: Option<&Path>) -> Refusal {
    if !lacks(&refusal, method) {
        return refusal;
    }
    let known = known(installed);
    let held = known.iter().any(|known| known.method == method);
    if !held {
        refusal.message.push_str(&near(method, &known));
    }
    refusal
}

/// The refusal for a name that is no method, tool or module, with the
/// methods near it.
fn none(name: &str, known: &[Known]) -> Refusal {
    let near = near(name, known);
    Refusal::not_found(format!(
        "There is no method, tool or module \"{name}\".{near}"
    ))
}

/// How many letters mistyped still leave a name near another.
const NEAR: usize = 2;

/// What to do next about `name`, which is no method, as words after a
/// refusal's: the methods near it, or where its module's are listed, then
/// where all are.
fn near(name: &str, known: &[Known]) -> String {
    const ALL: &str = " `banda methods` lists them all.";
    let (module, bare) = match name.split_once('.') {
        Some((module, bare)) => (module, Some(bare)),
        None => (name, None),
    };
    let of = format!("{module}.");
    let lists = (known.iter().any(|known| known.method.starts_with(&of)))
        .then(|| format!(" `banda methods {module}` lists that module's."));
    let last = bare.unwrap_or(name);
    // A module named alone has its own list; a name of a letter or two is
    // near every other, and in it.
    if (bare.is_none() && lists.is_some()) || last.len() < 3 {
        return lists.unwrap_or_default() + ALL;
    }
    // In a short name two letters are most of it.
    let most = if name.len() > 6 { NEAR } else { 1 };
    // How far a method is, if near at all: by the letters mistyped in its
    // whole name, or, for a name with no module, in its tool's or its
    // own; one that holds the name whole is as far as any still near.
    let far = |known: &Known| -> Option<usize> {
        let tool = known.line.tool;
        let whole = strsim::damerau_levenshtein(name, &known.method);
        let alone = (tool.into_iter().chain([known.line.name]))
            .filter(|_| bare.is_none())
            .map(|other| strsim::damerau_levenshtein(name, other))
            .filter(|far| *far <= most);
        let holds = known.method.contains(last) || tool.is_some_and(|tool| tool.contains(last));
        let far = alone.chain([whole]).chain(holds.then_some(NEAR)).min();
        far.filter(|far| *far <= NEAR)
    };
    let mut near: Vec<(usize, &str)> = (known.iter())
        .filter_map(|known| Some((far(known)?, known.method.as_str())))
        .collect();
    near.sort_by_key(|(far, _)| *far);
    let near: Vec<&str> = near.into_iter().map(|(_, method)| method).take(5).collect();
    match near.is_empty() {
        false => format!(" Near it: {}.{ALL}", near.join(", ")),
        // A module that is there, with a method that is not: its own list.
        true => lists.unwrap_or_default() + ALL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_method_of_bandas_says_what_it_takes_and_a_call_to_start_from() {
        let known = known(None);
        assert!(known.len() > 250, "{}", known.len());
        for known in &known {
            let said = whole(known);
            assert!(said["takes"].is_object(), "{}", known.method);
            let example = said["example"].as_str().unwrap();
            assert!(example.starts_with(&format!("banda call {}", known.method)));
        }
    }

    #[test]
    fn a_stream_cut_off_may_have_run_where_it_acts() {
        let why = || Refusal::forbidden("A viewer reads.");
        assert_eq!(cut_off("terminal.watch", why(), None), why());
        let cut = cut_off("files.move", why(), None);
        assert_eq!(cut.code, banda_kernel::Code::MayHaveRun);
        assert_eq!(
            cut.message,
            "A viewer reads. What was asked may have been done."
        );
    }

    #[test]
    fn a_call_to_start_from_holds_the_fields_a_method_must_have() {
        let schema = json!({
            "type": "object",
            "properties": {
                "task": { "type": "string" },
                "limit": { "type": ["integer", "null"] },
                "text": { "type": "string" },
            },
            "required": ["task", "limit"],
        });
        assert_eq!(
            example("agents.read", &schema),
            r#"banda call agents.read '{"task":"<task>","limit":0}'"#
        );
        assert_eq!(
            example("projects.list", &json!({})),
            "banda call projects.list"
        );
        // A type named elsewhere in the schema is looked up, and a field
        // that is never null stands in where none must be there.
        let named = json!({
            "properties": { "how": { "$ref": "#/$defs/How" }, "text": { "type": "string" } },
            "required": ["how"],
            "$defs": { "How": { "enum": ["now", "later"] } },
        });
        assert_eq!(example("a.b", &named), r#"banda call a.b '{"how":"now"}'"#);
        let free = json!({ "properties": {
            "text": { "type": "string" }, "task": { "type": ["string", "null"] },
        } });
        assert_eq!(
            example("a.b", &free),
            r#"banda call a.b '{"text":"<text>"}'"#
        );
    }

    #[test]
    fn a_name_is_a_method_then_a_module_then_a_tool_by_any_name_it_had() {
        let known = known(None);
        let methods = |name: &str| -> Vec<&str> {
            let named = named(&known, name);
            named.iter().map(|known| known.method.as_str()).collect()
        };
        assert_eq!(methods("agents.send"), ["agents.send"]);
        // `problems` is a module, and the tool of its `list`.
        assert!(methods("problems").len() > 1);
        assert_eq!(methods("send"), ["agents.send"]);
        // `tasks` was `threads`.
        assert_eq!(methods("threads"), ["agents.tasks"]);
        assert!(methods("nothing").is_empty());
    }

    #[test]
    fn a_name_that_is_nothing_is_refused_with_the_methods_near_it() {
        let known = known(None);
        let refused = none("agents.sned", &known);
        assert_eq!(refused.code, banda_kernel::Code::NotFound);
        assert!(refused.message.contains("agents.send"), "{refused}");
        // Nothing near it in a module that is there: that module's list.
        let refused = none("agents.zzzzzz", &known);
        assert!(
            refused.message.contains("`banda methods agents`"),
            "{refused}"
        );
        let refused = none("task", &known);
        assert!(refused.message.contains("agents.task"), "{refused}");
        assert_eq!(in_short("Reads a Task. Then more."), "Reads a Task");
        assert_eq!(in_short("Search\tnotes.\nArgs:\n  query"), "Search notes");
    }

    #[test]
    fn a_name_the_engine_knows_no_method_by_is_told_the_methods_near_it() {
        let said = |method: &str, refusal: Refusal| next_step(method, refusal, None).message;
        let none = banda_kernel::methods::none;
        let unknown = said("agents.sned", none("agents.sned"));
        assert!(unknown.contains("Near it: agents.send"), "{unknown}");
        assert!(
            unknown.ends_with("`banda methods` lists them all."),
            "{unknown}"
        );
        // A short last part, a letter off.
        let short = said("keys.lis", none("keys.lis"));
        assert!(short.contains("Near it: keys.list"), "{short}");
        // A name of a letter, or none, is near nothing; a module's alone
        // is told its list.
        for name in ["x", "", "a.b"] {
            assert!(!said(name, none(name)).contains("Near it"), "{name}");
        }
        let module = said("agents", none("agents"));
        assert!(module.contains("`banda methods agents` lists"), "{module}");
        // One these tables hold, which that engine does not serve; and
        // any other refusal.
        let held = said("agents.send", none("agents.send"));
        assert_eq!(held, none("agents.send").message);
        let rule = said(
            "agents.sned",
            Refusal::invalid("A Later lasts a year at most."),
        );
        assert_eq!(rule, "A Later lasts a year at most.");
    }
}
