//! `banda <tool>`: a command for each line of the `methods!` tables marked
//! `tool`, by the tool's name, its flags the fields of the tool's schema
//! (ADR 0171, decision 3). `banda send --text hello` asks what an Agent's
//! `send` tool asks, and prints the answer, bare. No line is written here
//! for a tool: a new mark gives a command.
//!
//! A field is a flag by its name, `--task <id>`, with `-` for `_` too. One
//! that is true or false takes no value, a list is given once for each of
//! its items, and what is neither words nor a number is JSON.

use crate::client::{Client, Pass};
use crate::methods::{self, Known};
use crate::{Failure, Places};
use banda_kernel::{Code, CommandId, ProjectId};
use serde_json::{Map, Value, json};
use std::fmt::Write as _;

/// What a flag's value is read as.
#[derive(Clone, Debug, PartialEq)]
enum Reads {
    /// Words, as they are given.
    Words,
    Number,
    /// A number with no part after its point.
    Whole,
    /// True when the flag is there; `--flag=false` says otherwise.
    Flag,
    /// Given once for each item.
    Many(Box<Reads>),
    /// JSON; what is none is taken as words.
    Json,
}

/// How a flag of this schema is read, in the schema `whole`: a type named
/// elsewhere in it is looked up, and one that may be null is its other.
fn reads(field: &Value, whole: &Value) -> Reads {
    let named = field["$ref"].as_str();
    if let Some(named) = named.and_then(|named| named.rsplit('/').next()) {
        return reads(&whole["$defs"][named], whole);
    }
    if field.get("enum").is_some() || field.get("const").is_some() {
        return Reads::Words;
    }
    let several = (["anyOf", "oneOf"].iter()).find_map(|key| field[*key].as_array());
    if let Some(several) = several {
        let mut others = several.iter().filter(|one| one["type"] != "null");
        return match (others.next(), others.next()) {
            (Some(only), None) => reads(only, whole),
            // One of several words, as an enum whose lines each say theirs.
            _ if several.iter().all(|one| one.get("const").is_some()) => Reads::Words,
            _ => Reads::Json,
        };
    }
    let kind = match &field["type"] {
        Value::Array(kinds) => kinds.iter().find(|kind| *kind != "null"),
        kind => Some(kind),
    };
    match kind.and_then(Value::as_str) {
        Some("string") => Reads::Words,
        Some("integer") => Reads::Whole,
        Some("number") => Reads::Number,
        Some("boolean") => Reads::Flag,
        Some("array") => Reads::Many(Box::new(reads(&field["items"], whole))),
        _ => Reads::Json,
    }
}

/// The words a field takes, where it takes one of a few.
fn words<'a>(field: &'a Value, whole: &'a Value) -> Vec<&'a str> {
    let named = field["$ref"].as_str();
    if let Some(named) = named.and_then(|named| named.rsplit('/').next()) {
        return words(&whole["$defs"][named], whole);
    }
    let several = ["anyOf", "oneOf", "enum"].iter();
    let several = several.filter_map(|key| field[*key].as_array()).flatten();
    let own = field.get("const").and_then(Value::as_str);
    let of = several.flat_map(|one| match one.as_str() {
        Some(word) => vec![word],
        None => words(one, whole),
    });
    own.into_iter().chain(of).collect()
}

/// One value of a flag, as its field takes it.
fn value(flag: &str, reads: &Reads, given: &str) -> Result<Value, Failure> {
    let json = || serde_json::from_str::<Value>(given).ok();
    match reads {
        Reads::Words => Ok(json!(given)),
        Reads::Number => json().filter(Value::is_number).ok_or_else(|| {
            Failure::Broken(format!("--{flag} takes a number, and {given:?} is none."))
        }),
        Reads::Whole => (json().filter(|read| read.is_i64() || read.is_u64())).ok_or_else(|| {
            Failure::Broken(format!(
                "--{flag} takes a whole number, and {given:?} is none."
            ))
        }),
        Reads::Flag => json().filter(Value::is_boolean).ok_or_else(|| {
            Failure::Broken(format!(
                "--{flag} is there or not: --{flag}=false says not."
            ))
        }),
        Reads::Many(item) => value(flag, item, given),
        Reads::Json => Ok(json().unwrap_or_else(|| json!(given))),
    }
}

/// What a tool's command line asks.
#[derive(Debug, Default, PartialEq)]
struct Asked {
    params: Map<String, Value>,
    /// `--project`, where the tool has no such field: the call's Project.
    project: Option<String>,
    /// `--command`: the ID an earlier command is repeated under.
    command: Option<String>,
    help: bool,
}

/// The flags of every tool's command, where the tool has no field of the
/// name: the call's Project, the ID a command is repeated under, and
/// fields as one JSON object, for one no flag gives.
const OWN: [&str; 3] = ["project", "command", "params"];

/// Reads `args`, a tool's command line after its name, by the tool's
/// `schema`.
fn asked(tool: &str, schema: &Value, args: &[String]) -> Result<Asked, Failure> {
    let fields = schema["properties"].as_object();
    let field = |name: &str| fields.and_then(|fields| fields.get_key_value(name));
    let mut asked = Asked::default();
    let mut given_as_one = Map::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            asked.help = true;
            continue;
        }
        let Some(flag) = arg.strip_prefix("--").filter(|flag| !flag.is_empty()) else {
            return Err(Failure::Broken(format!(
                "banda {tool} takes flags alone, and {arg:?} is none: `banda {tool} --help` \
                 lists them."
            )));
        };
        let (flag, given) = match flag.split_once('=') {
            Some((flag, given)) => (flag, Some(given)),
            None => (flag, None),
        };
        let name = flag.replace('-', "_");
        let (name, reads) = match field(&name).or_else(|| field(flag)) {
            Some((name, field)) => (name.as_str(), reads(field, schema)),
            None => match OWN.iter().find(|own| **own == name) {
                Some(own) => (*own, Reads::Words),
                None => {
                    return Err(Failure::Broken(format!(
                        "banda {tool} takes no --{flag}: `banda {tool} --help` lists its flags."
                    )));
                }
            },
        };
        let given = match (given, &reads) {
            (Some(given), _) => given,
            (None, Reads::Flag) => "true",
            (None, _) => (args.next().map(String::as_str))
                .ok_or_else(|| Failure::Broken(format!("--{flag} takes a value after it.")))?,
        };
        let twice = || Failure::Broken(format!("--{flag} is given twice, and takes one value."));
        if field(name).is_none() {
            let own = match name {
                "project" => &mut asked.project,
                "command" => &mut asked.command,
                _ => {
                    let read = serde_json::from_str::<Map<String, Value>>(given);
                    given_as_one = read.map_err(|error| {
                        Failure::Broken(format!("--params takes one JSON object: {error}."))
                    })?;
                    continue;
                }
            };
            if own.replace(given.to_owned()).is_some() {
                return Err(twice());
            }
            continue;
        }
        if let Reads::Many(item) = &reads {
            let many = asked.params.entry(name).or_insert_with(|| json!([]));
            let Some(many) = many.as_array_mut() else {
                continue;
            };
            // A JSON list is the whole of it, an empty one too.
            match serde_json::from_str::<Vec<Value>>(given) {
                Ok(whole) => many.extend(whole),
                Err(_) => many.push(value(flag, item, given)?),
            }
        } else if (asked.params)
            .insert(name.to_owned(), value(flag, &reads, given)?)
            .is_some()
        {
            return Err(twice());
        }
    }
    // What a flag says wins over the same field given as one.
    for (name, said) in given_as_one {
        asked.params.entry(name).or_insert(said);
    }
    Ok(asked)
}

/// `banda <tool> --help`: what the tool does, and its flags.
fn help(tool: &str, known: &Known, schema: &Value) -> String {
    let mut help = format!("{}\n\nUsage: banda {tool} [flags]\n", known.line.about);
    let must: Vec<&str> = (schema["required"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    for (name, field) in schema["properties"].as_object().into_iter().flatten() {
        let takes = match reads(field, schema) {
            Reads::Flag => String::new(),
            Reads::Many(_) => format!(" <{name}>, once for each"),
            Reads::Number | Reads::Whole => " <number>".to_owned(),
            Reads::Words => match words(field, schema) {
                words if words.is_empty() => format!(" <{name}>"),
                words => format!(" <{}>", words.join("|")),
            },
            Reads::Json => " <json>".to_owned(),
        };
        let must = if must.contains(&name.as_str()) {
            " (must be given)"
        } else {
            ""
        };
        let about = field["description"].as_str().unwrap_or_default();
        let about = about.split_whitespace().collect::<Vec<_>>().join(" ");
        write!(help, "\n  --{}{takes}{must}\n", name.replace('_', "-")).ok();
        if !about.is_empty() {
            writeln!(help, "      {about}").ok();
        }
    }
    let own = [
        (
            "project",
            "<project>",
            "The Project it is asked in: an Agent's own when left out, and a Person names it.",
        ),
        (
            "command",
            "<id>",
            "Repeats an earlier command safely: it runs once per ID.",
        ),
        (
            "params",
            "<json>",
            "Fields as one JSON object, for one no flag gives.",
        ),
    ];
    for (name, takes, about) in own {
        if schema["properties"].get(name).is_none() {
            write!(help, "\n  --{name} {takes}\n      {about}\n").ok();
        }
    }
    write!(
        help,
        "\nIt asks `{}`, as an Agent's tool `{tool}` does.",
        known.method
    )
    .ok();
    help
}

/// The commands near `name`, which is none: a tool's, or one of `others`,
/// this program's own.
fn near(name: &str, known: &[Known], others: &[String]) -> String {
    let tools = known.iter().filter_map(|known| known.line.tool);
    let mut near: Vec<(usize, &str)> = (tools.chain(others.iter().map(String::as_str)))
        .map(|other| (strsim::damerau_levenshtein(name, other), other))
        .filter(|(far, other)| *far <= methods::NEAR.min(other.len() / 3))
        .collect();
    near.sort();
    near.dedup();
    let near: Vec<&str> = near.into_iter().map(|(_, other)| other).take(5).collect();
    match near.is_empty() {
        true => String::new(),
        false => format!(" Near it: {}.", near.join(", ")),
    }
}

/// `banda <tool> [flags]`: `args` is the tool's name, then its command
/// line; `others` are this program's own commands, for a name that is
/// neither.
pub async fn run(places: &Places, args: Vec<String>, others: &[String]) -> Result<(), Failure> {
    let (tool, args) = args
        .split_first()
        .ok_or_else(|| Failure::broken("No command."))?;
    let known = methods::known(Some(&places.installed()));
    // A tool's name is written with `_`, and read with `-` too.
    let name = tool.replace('-', "_");
    let of = |name: &str| known.iter().find(|known| methods::answers_to(known, name));
    let Some(known) = of(tool).or_else(|| of(&name)) else {
        let near = match WAS.iter().find(|(was, _)| was == tool) {
            Some((_, now)) => format!(" It is {now} now."),
            None => near(tool, &known, others),
        };
        return Err(Failure::Broken(format!(
            "There is no command {tool:?}.{near} `banda --help` lists the commands, and \
             `banda methods` an Agent's tools, each a command by its name."
        )));
    };
    let schema = known.takes().unwrap_or_default();
    let asked = asked(tool, &schema, args)?;
    if asked.help {
        crate::say!("{}", help(tool, known, &schema));
        return Ok(());
    }
    // The Project it is asked in is the one `--project` names. Where
    // the tool has a field of that name, it is the tool's to read: a
    // Person's call is asked there too, and an Agent's in its own, which
    // its pass names, as its tools are.
    let person = Pass::from_env()?.is_none();
    let project = match &asked.project {
        Some(named) => Some(named.parse::<ProjectId>().map_err(|_| {
            Failure::Broken(format!(
                "--project takes a Project's ID, and {named:?} is none."
            ))
        })?),
        // A field of another meaning, as an App's may be, names none.
        None => (asked.params.get("project").and_then(Value::as_str))
            .filter(|_| person)
            .and_then(|named| named.parse().ok()),
    };
    let command = match &asked.command {
        Some(id) => id.parse::<CommandId>().map_err(|_| {
            Failure::Broken(format!(
                "--command takes a command's ID, and {id:?} is none."
            ))
        })?,
        None => CommandId::new(),
    };
    let mut client = Client::connect(places).await?;
    let params = Value::Object(asked.params);
    let answer = client.call(&known.method, project, command, params).await;
    let answer = answer.map_err(|failure| match failure {
        // A Person's terminal names no Project for them: a machine's tool
        // takes none.
        Failure::Refused(mut refusal)
            if person && project.is_none() && refusal.code == Code::Invalid =>
        {
            (refusal.message).push_str(" If it needs a Project, name it: --project <id>.");
            Failure::Refused(refusal)
        }
        failure => failure,
    })?;
    crate::say!("{answer}");
    Ok(())
}

/// The commands a hand wrote before a tool was one by itself, and what
/// each is now.
const WAS: [(&str, &str); 2] = [
    ("ask", "`banda send`"),
    ("thread", "`banda later` and `banda wake`"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    /// What `line` asks of a tool with [`schema`].
    fn read(tool: &str, schema: &Value, line: &str) -> Asked {
        asked(tool, schema, &args(line)).unwrap_or_else(|failure| panic!("{}", failure.words()))
    }

    fn schema() -> Value {
        json!({
            "properties": {
                "task": { "type": ["string", "null"] },
                "limit": { "type": "integer" },
                "all": { "type": "boolean" },
                "scope": { "$ref": "#/$defs/Scope" },
                "files": { "type": "array", "items": { "type": "string" } },
                "args": { "type": "object" },
                "after_turn": { "anyOf": [{ "$ref": "#/$defs/Scope" }, { "type": "null" }] },
            },
            "$defs": { "Scope": { "enum": ["project", "person"] } },
        })
    }

    #[test]
    fn a_flag_is_read_as_its_field_takes_it() {
        let line = "--task 12 --limit 3 --all --scope person --files a --files=b \
                    --args {\"n\":1} --after-turn project";
        let asked = read("tasks", &schema(), line);
        let params = Value::Object(asked.params);
        assert_eq!(
            params,
            json!({
                // Words stay words, though they read as a number.
                "task": "12", "limit": 3, "all": true, "scope": "person",
                "files": ["a", "b"], "args": { "n": 1 }, "after_turn": "project",
            })
        );
        let off = read("tasks", &schema(), "--all=false");
        assert_eq!(off.params["all"], json!(false));
        // A JSON list is the whole list, an empty one too; and a field no
        // flag gives goes in as one object, under what a flag says.
        let none = read("tasks", &schema(), "--files []");
        assert_eq!(none.params["files"], json!([]));
        let one = read(
            "tasks",
            &schema(),
            r#"--params {"someday":true,"limit":1} --limit 2"#,
        );
        assert_eq!(
            Value::Object(one.params),
            json!({ "someday": true, "limit": 2 })
        );
    }

    #[test]
    fn a_wrong_command_line_is_said_before_the_engine_is_asked() {
        let wrong = |line: &str| match asked("tasks", &schema(), &args(line)) {
            Err(Failure::Broken(words)) => words,
            _ => panic!("{line} was read"),
        };
        assert!(wrong("--nope 1").contains("takes no --nope"));
        assert!(wrong("word").contains("takes flags alone"));
        assert!(wrong("--limit many").contains("takes a whole number"));
        assert!(wrong("--task").contains("takes a value"));
        assert!(wrong("--all=maybe").contains("is there or not"));
        assert!(wrong("--limit 1.5").contains("takes a whole number"));
        assert!(wrong("--task a --task b").contains("given twice"));
        assert!(wrong("--params [1]").contains("one JSON object"));
    }

    #[test]
    fn project_is_the_tool_s_field_where_it_has_one_and_the_call_s_where_not() {
        let asked = read("tasks", &schema(), "--project p --help --command c");
        assert_eq!(asked.project.as_deref(), Some("p"));
        assert_eq!(asked.command.as_deref(), Some("c"));
        assert!(asked.params.is_empty() && asked.help);
        let with = json!({ "properties": { "project": { "type": "string" } } });
        let asked = read("send", &with, "--project p");
        assert_eq!(asked.project, None);
        assert_eq!(asked.params["project"], "p");
    }

    /// How many of Banda's methods each file of the CLI names by hand,
    /// from before a tool was a command by itself (ADR 0171, decision 3):
    /// what starts, stops and reaches the engine, and what moves a Task,
    /// are written so; a method an Agent or a Person asks for is a tool.
    /// The counts only fall.
    const BY_HAND: &[(&str, usize)] = &[
        ("account.rs", 21),
        ("act.rs", 1),
        ("app.rs", 4),
        ("control.rs", 2),
        ("devices.rs", 6),
        ("export.rs", 1),
        ("files.rs", 3),
        ("main.rs", 13),
        ("mcp.rs", 1),
        ("problems.rs", 3),
        ("reach.rs", 16),
        ("status.rs", 2),
        ("tell.rs", 1),
    ];

    #[test]
    fn no_new_command_names_a_method_by_hand() {
        let known = methods::known(None);
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        fn sources(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                match path.is_dir() {
                    true => sources(&path, found),
                    false => found.push(path),
                }
            }
        }
        let mut found = Vec::new();
        sources(&src, &mut found);
        let mut by_hand = Vec::new();
        for path in found {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            // Its tests may name what they like.
            let text = text.split("#[cfg(test)]").next().unwrap_or_default();
            // Every other piece between quotes is a string's: a method
            // named whole, as a call names it.
            let mut named: Vec<&str> = (text.split('"').skip(1).step_by(2))
                .filter(|said| known.iter().any(|known| known.method == *said))
                .collect();
            named.sort();
            named.dedup();
            if !named.is_empty() {
                let file = path.strip_prefix(&src).unwrap().display().to_string();
                by_hand.push((file, named.len()));
            }
        }
        by_hand.sort();
        let listed: Vec<(String, usize)> = (BY_HAND.iter())
            .map(|(file, methods)| ((*file).to_owned(), *methods))
            .collect();
        assert_eq!(
            by_hand, listed,
            "mark the method `tool` and it is a command; a count that fell is lowered"
        );
    }

    #[test]
    fn every_tool_of_bandas_is_a_command_with_help() {
        let known = methods::known(None);
        let tools: Vec<&Known> = known.iter().filter(|known| known.tool.is_some()).collect();
        assert!(tools.len() > 40, "{}", tools.len());
        for known in tools {
            let tool = known.line.tool.unwrap();
            let schema = known.takes().unwrap();
            let help = help(tool, known, &schema);
            assert!(help.contains(&format!("Usage: banda {tool}")), "{help}");
            if tool == "tasks" {
                assert!(help.contains("--scope <project|person>"), "{help}");
            }
            // Each flag it lists is one it reads.
            for name in schema["properties"].as_object().into_iter().flatten() {
                let flag = format!("--{}", name.0.replace('_', "-"));
                assert!(help.contains(&flag), "{tool}: {flag}");
            }
        }
        let others = ["status".to_owned(), "start".to_owned()];
        assert!(near("staus", &known, &others).contains("status"));
        assert!(near("taks", &known, &others).contains("tasks"));
        assert_eq!(near("zzzzzz", &known, &others), "");
    }
}
