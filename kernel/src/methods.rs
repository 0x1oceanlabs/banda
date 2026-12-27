//! A module's methods, declared once (ADR 0014, decision 1).
//!
//! [`methods!`](crate::methods) takes one line per method: its kind, its
//! name, its params, its answer and the right it needs. It makes the
//! method's right, the dispatch that decodes the params, runs the handler
//! and encodes its answer, and the module's methods as TypeScript, so the
//! window's client takes only what the engine has.
//!
//! - `call`: a read, or an act that keeps no receipt; `engine.call`.
//! - `command`: runs once per command ID, and is refused without one;
//!   `engine.command`. See [`Kernel::answer`](crate::Kernel::answer) for
//!   its receipt.
//! - `stream`: pieces until it ends (`Module::stream`); its "answer" is
//!   the piece; `engine.stream`.
//!
//! Each method reads or acts ([`Does`], ADR 0106, law 4): a client
//! may send a read late and again, and sends an act now, at most once, or
//! says why not. A command acts. A call or a stream reads when its right
//! is `Read`; one with another right acts, unless its line ends `, read`,
//! as one that only reads or listens says: a right is authority, not
//! effect, and some reads need more than `Read`, as browsing the folders
//! does. A line that leaves the mark out by mistake is refused sooner
//! while its machine is away, and a stream so left ends with
//! `may_have_run` at each reconnect instead of being heard again: a
//! terminal's `watch` would show it gone after each engine restart, and
//! main would stop hearing `window.requests`. One that takes the mark in
//! error would let an act wait and run later by itself.
//!
//! A line that ends `, tool "<name>"` is also a tool an Agent calls
//! through `banda mcp` (ADR 0019, decision 3): its description is the
//! method's `///`, and its input the JSON Schema of its params. Each
//! `, was "<name>"` after it is a name the tool had: no list shows it, and
//! a call by it still runs (ADR 0138, decision 5). `, seldom` after it
//! says an Agent does it seldom: it is a command of `banda` by the tool's
//! name, and `banda mcp` lists it no more (ADR 0173, decision 4). A tool says whether
//! its line reads or acts, with no word of its own for it. `, harmless`
//! after it says so of one that acts ([`Tool::harmless`], ADR 0219). A tool's
//! answer that holds `pictures` shows them to the Agent as images, beside
//! the rest of it as text (ADR 0037, decision 3).

use crate::{CommandId, Refusal};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Serialize;
use serde::de::{Deserialize, Deserializer, IgnoredAny};
use std::borrow::Cow;
use ts_rs::TS;

/// Who asks for a method, as far as the dispatch needs: the command ID a
/// `command` runs under, and whether it is a program on this machine.
pub trait Asks {
    fn command_id(&self) -> Result<CommandId, Refusal>;

    /// Refused unless who asks is a program on this machine, as the
    /// window's main: what a line marked `here` asks first. A table whose
    /// ask is not a module's [`Call`](crate::Call) takes no such line.
    fn asked_here(&self) -> Result<(), Refusal> {
        Err(Refusal::forbidden(
            "Only a module's method is marked `here`.",
        ))
    }
}

/// How who asks has its parameters read.
pub trait Reads {
    /// Whether the caller asked that a parameter the method does not take
    /// be refused (ADR 0171, decision 4): the CLI, an Agent's tools and
    /// the window do (ADR 0183, decision 9).
    fn strict(&self) -> bool {
        false
    }

    /// The method asked for, by its whole name, for the words of a
    /// strict read's refusal; one that never asks strictly says none.
    fn method(&self) -> &str {
        ""
    }
}

/// Reads a method's parameters as `ask` asked: strictly, or passing over
/// what it does not know. A strict read that does not fit says the next
/// step too: what the method takes (ADR 0171, decision 7).
pub fn read<T: serde::de::DeserializeOwned + JsonSchema>(
    ask: &impl Reads,
    params: serde_json::Value,
) -> Result<T, Refusal> {
    if !ask.strict() {
        return crate::decode(params);
    }
    // serde reads a list as a struct's fields in order, and an empty one
    // as every field left out: a hand that wrote one meant no such thing.
    // One that takes no field says so itself, below.
    if !params.is_object() && !params.is_null() {
        let schema = taken(schemars::schema_for!(T));
        if schema["properties"]
            .as_object()
            .is_some_and(|fields| !fields.is_empty())
        {
            let mut refusal = banda_base::unfit("they are one JSON object, as {}");
            refusal.message.push_str(&takes::<T>(ask.method()));
            return Err(refusal);
        }
    }
    crate::decode_strictly(params).map_err(|mut refusal| {
        refusal.message.push_str(&takes::<T>(ask.method()));
        refusal
    })
}

/// What `method` takes, as words after a refusal's: the fields of its
/// parameters `T`, and where the whole is said.
fn takes<T: JsonSchema>(method: &str) -> String {
    let schema = taken(schemars::schema_for!(T));
    let fields = schema["properties"].as_object();
    let fields = fields.map(|fields| fields.keys().map(String::as_str).collect::<Vec<_>>());
    let whole = format!("`banda methods {method}`");
    match fields.as_deref() {
        // The read said it takes none.
        Some([]) => String::new(),
        Some(fields) => format!(
            " It takes `{}`: {whole} says the whole.",
            fields.join("`, `")
        ),
        // One of several shapes, which no list of fields says.
        None => format!(" {whole} says what it takes."),
    }
}

/// The refusal for a name that is no method.
pub fn none(method: &str) -> Refusal {
    Refusal::invalid(format!("There is no method \"{method}\".")).unknown(method)
}

/// Parameters a caller sends only to an engine that has another method:
/// an engine from before that method drops them unread at its door, where
/// it reads no session strictly (ADR 0183, decision 9). The module whose
/// method it is keeps its rows; a row goes once the previous Stable has
/// the method.
#[derive(Debug, serde::Serialize)]
pub struct Needs {
    /// The method called, by its whole name.
    pub method: &'static str,
    /// Its parameters that need `needs`.
    pub params: &'static [&'static str],
    /// The method the engine has once it reads them: a read that takes
    /// nothing, so only an engine without it refuses it `invalid`.
    pub needs: &'static str,
    /// What the caller says when the engine has not `needs`, with
    /// `{machine}` and `{version}` for the engine's.
    pub words: &'static str,
}

/// The row of `table` a call of `method` with `params` falls under, if
/// one does.
pub fn needs<'a>(
    table: &'a [Needs],
    method: &str,
    params: &serde_json::Value,
) -> Option<&'a Needs> {
    table.iter().find(|row| {
        row.method == method
            && row
                .params
                .iter()
                .any(|name| params.get(name).is_some_and(|value| !value.is_null()))
    })
}

/// The refusal of a call that `needs` a method the engine of `machine`,
/// at `version`, does not have.
pub fn wanting(needs: &Needs, machine: &str, version: &str) -> Refusal {
    let words = needs
        .words
        .replace("{machine}", machine)
        .replace("{version}", version);
    Refusal::invalid(words)
}

/// What a client says of a call an engine older than it refused as one it
/// does not take (ADR 0183, decision 4): the words of decision 3, with
/// `{machine}`, `{theirs}` and `{mine}`, this client and its version.
pub(crate) const OLDER: &str =
    "Banda on {machine} is {theirs}, older than {mine}: update Banda on {machine}.";

/// `refusal` as a client says it whose engine, on `machine` at `theirs`,
/// is older than it, at `mine` ("this banda's 0.2700.0"), where the engine
/// refused the call as one it does not take, by `unknown`, which every
/// Stable since 0.2705 says. Any other refusal is as it came.
pub fn older(refusal: Refusal, machine: &str, theirs: &str, mine: &str) -> Refusal {
    if refusal.unknown.is_none() {
        return refusal;
    }
    let words = OLDER
        .replace("{machine}", machine)
        .replace("{theirs}", theirs)
        .replace("{mine}", mine);
    Refusal {
        code: crate::Code::Invalid,
        message: words,
        ..refusal
    }
}

/// The refusal of a call of the stream `name`.
pub fn stream(name: &'static str) -> Refusal {
    Refusal {
        wants: Some(banda_base::Wants::Stream),
        ..Refusal::invalid(format!("{} is a stream.", bare(name)))
    }
}

/// The params of a method that takes none. Any JSON reads as it, so a
/// window may send `{}` or more; a caller that asks strictly, as the CLI,
/// sends `null` or `{}`, and anything else is refused ([`read`]).
#[derive(Debug, Clone, Copy, Default, TS)]
#[ts(export)]
pub struct Nothing {}

impl<'de> Deserialize<'de> for Nothing {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        IgnoredAny::deserialize(deserializer).map(|_| Nothing {})
    }
}

/// An Agent sends an object with nothing in it.
impl JsonSchema for Nothing {
    fn schema_name() -> Cow<'static, str> {
        "Nothing".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "object", "properties": {} })
    }
}

/// A picture a tool's answer shows its Agent, in a field `pictures`:
/// `banda mcp` passes each on as an MCP image. A window or `banda call`
/// reads it as it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize, TS)]
#[ts(export)]
pub struct Picture {
    /// Its kind, as `image/png`.
    pub mime: String,
    /// Its bytes in base64.
    pub data: String,
}

/// A method an Agent may call as a tool, as `banda mcp` lists it.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize, TS)]
#[ts(export)]
pub struct Tool {
    /// Its name for the Agent: `read`.
    pub name: String,
    /// The method it calls: `<module>.<method>`.
    pub method: String,
    /// Its method's kind. After a broken connection, `banda mcp` sends a
    /// tool call again only when it is a command, whose receipt keeps it
    /// from running twice (ADR 0082, decision 4). An older engine lists no
    /// kind: its tools count as `call`s.
    #[serde(default = "unsaid")]
    pub kind: Kind,
    /// Whether its method reads or acts, as its line says ([`Does`]):
    /// what a client may plan by, and no right hangs on (ADR 0173,
    /// decision 2). An older engine says neither: its tools count as
    /// acting.
    #[serde(default = "acts")]
    pub does: Does,
    /// What it does, from the method's `///`.
    pub description: String,
    /// The JSON Schema of its params.
    pub schema: serde_json::Value,
    /// The names it had, which an Agent's call still reaches and no list
    /// shows (ADR 0138, decision 5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional = nullable)]
    pub was: Vec<String>,
    /// Whether an Agent does it seldom, its line's `seldom`: a command of
    /// `banda` by its name, which `banda mcp` does not list (ADR 0173,
    /// decision 4).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub seldom: bool,
    /// Whether it does no harm though it acts, its line's `harmless`: it
    /// destroys nothing that was kept and reaches no one outside Banda,
    /// which a client may plan by and no right hangs on (ADR 0219). An
    /// older engine does not say.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub harmless: bool,
}

impl Tool {
    /// A tool from a `methods!` line, its doc lines joined into words.
    pub fn new(
        name: &str,
        method: String,
        kind: Kind,
        does: Does,
        doc: &[&str],
        schema: Schema,
    ) -> Tool {
        // What its params' type says of itself its own words say already,
        // and an Agent pays for both: the fields keep theirs. An App's
        // tool, listed as its author wrote it, keeps its schema whole.
        let mut schema = taken(schema);
        if let Some(root) = schema.as_object_mut() {
            root.remove("description");
        }
        Tool {
            name: name.to_owned(),
            method,
            kind,
            does,
            description: words(doc),
            schema,
            was: Vec::new(),
            seldom: false,
            harmless: false,
        }
    }

    /// The same tool, with the names it had.
    pub fn was(mut self, was: &[&str]) -> Tool {
        self.was = was.iter().map(|name| (*name).to_owned()).collect();
        self
    }
}

/// A method's `///` lines, joined into words.
pub fn words(doc: &[&str]) -> String {
    let lines: Vec<&str> = doc
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    lines.join(" ")
}

/// A method's name as its line writes it, a keyword's as `r#move`: as
/// the window calls it, `move`.
pub fn bare(name: &'static str) -> &'static str {
    name.strip_prefix("r#").unwrap_or(name)
}

/// A method's kind, as its line in `methods!` says: `call`, `command` or
/// `stream`, each as this module's doc says (ADR 0082, decision 3). A
/// `view` is an App's read that answers a Tree, its screen as data (ADR
/// 0062, decision 7): it goes as a call does. An App from a folder
/// declares one in its `methods.json`; `methods!` has no such line yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, rename = "MethodKind")]
pub enum Kind {
    Call,
    Command,
    Stream,
    View,
}

/// The kind of a tool its engine did not say: a `call`, which keeps no
/// receipt, so nothing sends it again.
fn unsaid() -> Kind {
    Kind::Call
}

/// What a tool does when its engine did not say: it acts, so no client
/// takes it for a read.
fn acts() -> Does {
    Does::Act
}

/// The refusal for a command sent with no command ID: what a client of
/// an older build gets of a method that became a command since, and shows
/// as it is (#3093), so it says what to do in the Person's words. A
/// newer client knows it by `wants`.
pub(crate) fn needs_command_id(method: &str) -> Refusal {
    Refusal {
        wants: Some(banda_base::Wants::Command),
        ..Refusal::invalid(format!(
            "This device's Banda is older than this machine's: update Banda on this device. ({method})"
        ))
    }
}

/// What a method does, as a client sends it (ADR 0106, law 4): it
/// only reads, so it may wait for the link and go again; or it acts, so
/// it goes now, at most once, or fails at once while its machine is
/// away. The module's doc says which a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, rename = "MethodDoes")]
pub enum Does {
    Read,
    Act,
}

/// One line of a module's `methods!` table, as `banda modules` prints it
/// (ADR 0022, decision 1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Method {
    /// Without the module's prefix: `send`.
    pub name: &'static str,
    pub kind: Kind,
    /// The right it needs.
    pub right: crate::Right,
    /// Whether it reads or acts.
    pub does: Does,
    /// Its tool's name, when an Agent may call it as one.
    pub tool: Option<&'static str>,
    /// Whether that tool is one an Agent does seldom, a command of
    /// `banda` alone: its line's `seldom`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub seldom: bool,
    /// Whether a pass reaches it on the machine though it is no tool: its
    /// line's `pass`.
    pub pass: bool,
    /// Whether a guest reaches it, a machine that brings a Task (ADR
    /// 0125): its line's `guest`.
    pub guest: bool,
    /// Whether only a program on this machine calls it, as the window's
    /// main: its line's `here`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub here: bool,
    /// What it does, from its `///`.
    pub about: String,
}

/// A type with a `methods!` table, which implements this for it: the
/// list of Apps reads each engine part's lines through it, by the type its
/// builder makes (ADR 0062, decision 11).
pub trait MethodTable {
    /// The TypeScript type its table writes, after `as`.
    const TS: &'static str;
    /// The folder of the contract's `generated/` it writes it in, after
    /// `in`.
    const DIR: &'static str;
    /// The TypeScript type of its part's facts and its folder: the enum
    /// [`facts!`](crate::facts) declares, which its table names after
    /// `facts`. None for a part that writes none so.
    const FACTS: Option<(&'static str, &'static str)> = None;

    /// Every line of its table (ADR 0022, decision 1).
    fn method_list() -> Vec<Method>;

    /// The lines marked `tool`, as `module`'s: each tool's name, the names
    /// it had, and its schema as an Agent's tool has it.
    fn tool_list(module: &str) -> Vec<Tool>;

    /// What each line takes, by its name: the JSON Schema of its
    /// parameters (ADR 0171, decision 2). A line whose parameters have no
    /// schema does not compile.
    fn takes_list() -> Takes;
}

/// What each line of a table takes, by the line's name: the JSON Schema
/// of its parameters.
pub type Takes = Vec<(&'static str, serde_json::Value)>;

/// A schema as a reader needs it, without the generator's notes.
pub fn taken(mut schema: Schema) -> serde_json::Value {
    schema.remove("$schema");
    schema.remove("title");
    schema.to_value()
}

/// One of the kernel's own tables: the prefix a client calls its methods
/// by, the TypeScript type it writes and its folder (`MethodTable`), the
/// facts its part writes, by the module the log names, each with its
/// type and folder, its lines, and what each takes, made when asked.
pub type OwnTable = (
    &'static str,
    (&'static str, &'static str),
    Vec<(&'static str, &'static str, &'static str)>,
    Vec<Method>,
    fn() -> Takes,
);

/// The kernel's own tables, as the contract's list of methods has them
/// first.
pub fn own() -> Vec<OwnTable> {
    /// `T`'s table, with the facts of other modules its part writes.
    fn table<T: MethodTable>(
        prefix: &'static str,
        others: &[(&'static str, &'static str, &'static str)],
    ) -> OwnTable {
        let facts = T::FACTS.map(|(ts, dir)| (prefix, ts, dir));
        let facts = facts.into_iter().chain(others.iter().copied()).collect();
        (
            prefix,
            (T::TS, T::DIR),
            facts,
            T::method_list(),
            T::takes_list,
        )
    }
    // The hand-over's, which the kernel writes in a Project's own log.
    use crate::handed::HandedFact;
    let handed = (crate::store::KERNEL, HandedFact::TS, HandedFact::DIR);
    vec![
        table::<crate::Kernel>("projects", &[handed]),
        table::<crate::window::Window>("window", &[]),
        table::<crate::access::Members>("members", &[]),
    ]
}

/// A fact as its part declared it (ADR 0082, decisions 2 and 8): what
/// [`Tx::say`](crate::Tx::say) writes, and the one road a part writes a
/// fact by. [`facts!`] gives it to each declaration. A part gives it by
/// hand only where a fact's kind is known at run time alone, held to its
/// declaration before the write, as an installed App's events to its
/// `methods.json` (the kernel's list `emit-undeclared`), or in a test, as
/// a fake part writes another part's.
pub trait Declared {
    /// Its kind, the version of its payload, and its payload, as the log
    /// holds them.
    fn declared(self) -> Result<(String, u32, serde_json::Value), crate::Error>;
}

/// Declares a part's facts once (ADR 0082, decision 2; ADR 0002, decision
/// 6), as an enum whose variants are its kinds, each renamed to its kind
/// as the log holds it, with the version every payload has now:
///
/// ```ignore
/// banda_kernel::facts! {
///     /// What the agents module writes.
///     #[derive(Clone, Debug)]
///     pub enum Fact in "agents/", version 1 {
///         #[serde(rename = "thread.started")]
///         ThreadStarted { thread: ThreadId, title: String },
///     }
/// }
/// ```
///
/// Each variant is one fact, its fields the payload: an Event's `kind` and
/// `payload`. It makes, on the enum, `VERSION`; [`Declared`], by which
/// [`Tx::say`](crate::Tx::say), the one write of a fact, writes it with
/// its kind and version, so no part says them twice; `read(event)`, which
/// reads one back by the same declaration; and its TypeScript type,
/// written in the folder after `in`, which the part's `methods!` names
/// after `facts` so the contract lists it. Every fact is its part's own:
/// none is published yet (ADR 0082, decision 5).
#[macro_export]
macro_rules! facts {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident in $dir:literal, version $version:literal {
            $($body:tt)*
        }
    ) => {
        $(#[$meta])*
        #[derive(serde::Serialize, serde::Deserialize, ts_rs::TS)]
        #[serde(tag = "kind", content = "payload")]
        #[ts(export, export_to = $dir)]
        $vis enum $name {
            $($body)*
        }

        impl $name {
            /// The version of each of its payloads today.
            $vis const VERSION: u32 = $version;
            /// Its TypeScript type's name, which the contract's `Facts.ts`
            /// imports.
            $vis const TS: &'static str = stringify!($name);
            /// The folder of the contract's `generated/` its TypeScript
            /// type is written in.
            $vis const DIR: &'static str = $dir;

            /// `event` as one of them, by its kind and payload: none for
            /// another kind, a payload that is not its kind's, or a version
            /// newer than this build knows. A kind is its part's alone, so
            /// the caller hears only this part's facts (its listener's
            /// `from`). A part that hears none of its own has no use
            /// for it, and need not.
            #[allow(dead_code)]
            $vis fn read(event: &$crate::Event) -> Option<Self> {
                if event.version > Self::VERSION {
                    return None;
                }
                let both = serde_json::json!({ "kind": event.kind, "payload": event.payload });
                serde_json::from_value(both).ok()
            }
        }

        impl $crate::Declared for &$name {
            fn declared(
                self,
            ) -> Result<(String, u32, serde_json::Value), $crate::Error> {
                // Serialized once: its kind and its payload come apart.
                let mut both = serde_json::to_value(self)?;
                let serde_json::Value::String(kind) = both["kind"].take() else {
                    let none = "a declared fact serialized with no kind";
                    return Err(<serde_json::Error as serde::ser::Error>::custom(none).into());
                };
                Ok((kind, $name::VERSION, both["payload"].take()))
            }
        }
    };
}

/// How the window types one kind of method: its params, its answer, and
/// the kind it is.
macro_rules! kind {
    ($(#[$doc:meta])* $name:ident as $ts:literal, $kind:literal) => {
        $(#[$doc])*
        #[allow(dead_code, non_camel_case_types)]
        #[derive(TS)]
        #[ts(export, rename = $ts)]
        pub struct $name<P, A> {
            params: P,
            answer: A,
            #[ts(type = $kind)]
            kind: (),
        }
    };
}

kind!(
    /// A `call` as the window types it.
    call as "CallMethod", "\"call\""
);
kind!(
    /// A `command` as the window types it.
    command as "CommandMethod", "\"command\""
);
kind!(
    /// A `stream` as the window types it: `answer` is each piece.
    stream as "StreamMethod", "\"stream\""
);

/// Encodes a handler's answer.
pub fn answer(answer: impl serde::Serialize) -> Result<serde_json::Value, Refusal> {
    Ok(serde_json::to_value(answer).map_err(crate::Error::from)?)
}

/// Declares a module's methods (ADR 0014, decision 1):
///
/// ```ignore
/// banda_kernel::methods! {
///     Terminals(Call) as "TerminalMethods" in "terminal/" {
///         /// Starts a program on a PTY.
///         call open(Open) -> (), Run;
///         command close(One) -> (), Run;
///         stream watch(One) -> Piece, Run, read;
///         /// What the terminal shows now.
///         call screen(One) -> Screen, Read, tool "shown";
///     }
/// }
/// ```
///
/// After its right, a line takes marks: `read`, for a call or a stream
/// that only reads with a right other than `Read`; `tool "<name>"`, for
/// one an Agent calls, and after it `was "<name>"` for each name the tool
/// had, which a call still reaches, and `seldom` for one that is a command
/// of `banda` alone, which `banda mcp` does not list, or `harmless` for
/// one that acts and does no harm (ADR 0219); `pass`, for a machine's method a pass reaches
/// though it is no tool, as a Harness process asks for what is its own
/// (ADR 0078, decision 1); `guest`, for a method a machine that brings a
/// Task calls at the door (ADR 0125, decision 4); `here`, for a method
/// only a program on this machine calls, as the window's main: its
/// dispatch refuses a device at the door, a pass and an Agent
/// ([`Call::asked_here`](crate::Call::asked_here)). A `read` on a command, or on a line whose right
/// is `Read`, does not compile: it would say nothing true.
///
/// Each method needs a handler on the type, `async fn open(&self, ask:
/// Call, params: Open) -> Result<(), Refusal>`, and a stream's returns a
/// [`Stream`](crate::Stream). It makes, on the type:
///
/// - `pub(crate) fn method_right(name) -> Option<Right>`, for [`Module::right`](crate::Module::right);
/// - `pub(crate) fn method_kind(name) -> Option<Kind>`, for [`Module::kind`](crate::Module::kind);
/// - `async fn dispatch(&self, ask, name, params) -> Result<Value, Refusal>`,
///   for [`Module::call`](crate::Module::call);
/// - `async fn dispatch_stream(&self, ask, name, params) -> Result<Stream, Refusal>`,
///   for [`Module::stream`](crate::Module::stream);
/// - `fn method_tools(module) -> Vec<Tool>`, the lines marked `tool`, for
///   [`Module::tools`](crate::Module::tools); every line's params implement
///   `schemars::JsonSchema`, a tool's or not, for [`MethodTable::takes_list`];
/// - `fn method_passes(name) -> bool`, whether the line is marked `pass`,
///   for [`Module::passes_reach`](crate::Module::passes_reach);
/// - `fn method_guests(name) -> bool`, whether the line is marked `guest`,
///   for [`Module::guests_reach`](crate::Module::guests_reach);
/// - [`MethodTable`], every line, and the TypeScript type's name and
///   folder, for `banda modules` and the list of Apps;
///
/// and the TypeScript type named after `as`, written in the folder after
/// `in` when the crate's tests run. A stream's piece is typed for the
/// window only: the handler returns an untyped [`Stream`](crate::Stream).
#[macro_export]
macro_rules! methods {
    (
        $ty:ident($ask:ty) as $ts:literal in $dir:literal $(facts $facts:ident)? {
            $(
                $(#[doc = $doc:literal])*
                $kind:ident $name:ident($params:ty) -> $answer:ty, $right:ident $(, $mark:ident $($tool:literal)?)*;
            )*
        }
    ) => {
        impl $ty {
            pub(crate) fn method_right(name: &str) -> Option<$crate::Right> {
                $( if name == $crate::methods::bare(stringify!($name)) {
                    return Some($crate::Right::$right);
                } )*
                None
            }

            #[allow(dead_code)]
            pub(crate) fn method_kind(name: &str) -> Option<$crate::Kind> {
                $( if name == $crate::methods::bare(stringify!($name)) {
                    return Some($crate::methods!(@kind $kind));
                } )*
                None
            }

            async fn dispatch(
                &self,
                ask: $ask,
                name: &str,
                params: serde_json::Value,
            ) -> Result<serde_json::Value, $crate::Refusal> {
                $( if name == $crate::methods::bare(stringify!($name)) {
                    // A line marked `here` is no tool, and no pass or guest
                    // reaches it: only a program on this machine calls it.
                    const {
                        let tool: Option<&str> = $crate::methods!(@tool_name $($mark $($tool)?)*);
                        let reached = $crate::methods!(@pass $($mark $($tool)?)*)
                            || $crate::methods!(@guest $($mark $($tool)?)*)
                            || tool.is_some();
                        assert!(
                            !($crate::methods!(@here $($mark $($tool)?)*) && reached),
                            concat!(stringify!($name), " is marked `here`: no tool, `pass` or `guest` reaches it."),
                        );
                    }
                    $crate::methods!(@asked_here ask $($mark $($tool)?)*);
                    return $crate::methods!(@call $kind self ask params $name $params, $answer);
                } )*
                Err($crate::methods::none(name))
            }

            #[allow(dead_code, unused_variables)]
            async fn dispatch_stream(
                &self,
                ask: $ask,
                name: &str,
                params: serde_json::Value,
            ) -> Result<$crate::Stream, $crate::Refusal> {
                $( if name == $crate::methods::bare(stringify!($name)) {
                    $crate::methods!(@asked_here ask $($mark $($tool)?)*);
                    return $crate::methods!(@stream $kind self ask params $name $params);
                } )*
                Err($crate::Refusal::invalid(format!("There is no stream \"{name}\".")))
            }

            #[allow(dead_code)]
            fn method_passes(name: &str) -> bool {
                $( if name == $crate::methods::bare(stringify!($name)) {
                    return $crate::methods!(@pass $($mark $($tool)?)*);
                } )*
                false
            }

            #[allow(dead_code)]
            pub(crate) fn method_guests(name: &str) -> bool {
                $( if name == $crate::methods::bare(stringify!($name)) {
                    return $crate::methods!(@guest $($mark $($tool)?)*);
                } )*
                false
            }

            #[allow(dead_code, unused_mut, unused_variables)]
            fn method_tools(module: &str) -> Vec<$crate::methods::Tool> {
                let mut tools = Vec::new();
                $(
                    let does = $crate::methods!(@does $kind $right [$($mark $($tool)?)*]);
                    $crate::methods!(@tool tools module $kind does $name($params) [$($doc)*] $($mark $($tool)?)*);
                )*
                tools
            }
        }

        impl $crate::methods::MethodTable for $ty {
            const TS: &'static str = $ts;
            const DIR: &'static str = $dir;
            const FACTS: Option<(&'static str, &'static str)> = $crate::methods!(@facts $($facts)?);

            fn method_list() -> Vec<$crate::methods::Method> {
                vec![$(
                    $crate::methods::Method {
                        name: $crate::methods::bare(stringify!($name)),
                        kind: $crate::methods!(@kind $kind),
                        right: $crate::Right::$right,
                        does: $crate::methods!(@does $kind $right [$($mark $($tool)?)*]),
                        tool: $crate::methods!(@tool_name $($mark $($tool)?)*),
                        seldom: $crate::methods!(@seldom $($mark $($tool)?)*),
                        pass: $crate::methods!(@pass $($mark $($tool)?)*),
                        guest: $crate::methods!(@guest $($mark $($tool)?)*),
                        here: $crate::methods!(@here $($mark $($tool)?)*),
                        about: $crate::methods::words(&[$($doc),*]),
                    },
                )*]
            }

            fn tool_list(module: &str) -> Vec<$crate::methods::Tool> {
                Self::method_tools(module)
            }

            fn takes_list() -> $crate::methods::Takes {
                vec![$(
                    (
                        $crate::methods::bare(stringify!($name)),
                        $crate::methods::taken($crate::schemars::schema_for!($params)),
                    ),
                )*]
            }
        }

        #[allow(dead_code)]
        #[derive(ts_rs::TS)]
        #[ts(export, export_to = $dir, rename = $ts)]
        struct __Methods {
            $( $(#[doc = $doc])* $name: $crate::methods::$kind<$params, $answer>, )*
        }
    };

    // The facts its part declares, as the contract names them.
    (@facts) => { None };
    (@facts $facts:ident) => { Some(($facts::TS, $facts::DIR)) };
    (@kind call) => { $crate::Kind::Call };
    (@kind command) => { $crate::Kind::Command };
    (@kind stream) => { $crate::Kind::Stream };
    // A line's marks, after its right: `read`, `tool "<name>"`, each
    // `was "<name>"` after it, `pass`, `guest` and `here`.
    (@tool_name) => { None };
    (@tool_name tool $tool:literal $($marks:tt)*) => { Some($tool) };
    (@tool_name read $($marks:tt)*) => { $crate::methods!(@tool_name $($marks)*) };
    (@tool_name pass $($marks:tt)*) => { $crate::methods!(@tool_name $($marks)*) };
    (@tool_name guest $($marks:tt)*) => { $crate::methods!(@tool_name $($marks)*) };
    (@tool_name here $($marks:tt)*) => { $crate::methods!(@tool_name $($marks)*) };
    (@tool_name was $($marks:tt)*) => {
        compile_error!("A line's `was \"<name>\"` follows its `tool \"<name>\"`: it is a name the tool had.")
    };
    (@tool_name seldom $($marks:tt)*) => {
        compile_error!("A line's `seldom` follows its `tool \"<name>\"`: it says how an Agent reaches the tool.")
    };
    (@tool_name harmless $($marks:tt)*) => {
        compile_error!("A line's `harmless` follows its `tool \"<name>\"`: it says what the tool does.")
    };
    (@tool_name $mark:tt $($marks:tt)*) => {
        compile_error!(concat!(
            "A method's marks are `read`, `tool \"<name>\"`, `was \"<name>\"`, `seldom` and `harmless` after it, `pass`, `guest` and `here`, not ",
            stringify!($mark),
            "."
        ))
    };
    // The names a tool had: each `was "<name>"` after its `tool`.
    (@was [$($had:literal),*]) => { &[$($had),*] as &[&str] };
    (@was [$($had:literal),*] was $was:literal $($marks:tt)*) => {
        $crate::methods!(@was [$($had,)* $was] $($marks)*)
    };
    (@was [$($had:literal),*] $mark:tt $($marks:tt)*) => {
        $crate::methods!(@was [$($had),*] $($marks)*)
    };
    // Whether a tool is a command alone: a `seldom` after its `tool`.
    (@seldom) => { false };
    (@seldom seldom $($marks:tt)*) => { true };
    (@seldom $mark:tt $($marks:tt)*) => { $crate::methods!(@seldom $($marks)*) };
    // Whether a tool that acts does no harm: a `harmless` after its `tool`.
    (@harmless) => { false };
    (@harmless harmless $($marks:tt)*) => { true };
    (@harmless $mark:tt $($marks:tt)*) => { $crate::methods!(@harmless $($marks)*) };
    (@pass) => { false };
    (@pass pass $($marks:tt)*) => { true };
    (@pass $mark:tt $($marks:tt)*) => { $crate::methods!(@pass $($marks)*) };
    (@guest) => { false };
    (@guest guest $($marks:tt)*) => { true };
    (@guest $mark:tt $($marks:tt)*) => { $crate::methods!(@guest $($marks)*) };
    // A line marked `here` asks first whether its caller is a program on
    // this machine ([`Asks::asked_here`]); no other line asks it.
    (@asked_here $ask:ident) => {};
    (@asked_here $ask:ident here $($marks:tt)*) => { $crate::methods::Asks::asked_here(&$ask)?; };
    (@asked_here $ask:ident $mark:tt $($marks:tt)*) => { $crate::methods!(@asked_here $ask $($marks)*) };
    (@here) => { false };
    (@here here $($marks:tt)*) => { true };
    (@here $mark:tt $($marks:tt)*) => { $crate::methods!(@here $($marks)*) };
    (@tool $tools:ident $module:ident $kind:ident $does:ident $name:ident($p:ty) [$($doc:literal)*]) => {};
    (@tool $tools:ident $module:ident $kind:ident $does:ident $name:ident($p:ty) [$($doc:literal)*] tool $tool:literal $($marks:tt)*) => {
        $tools.push($crate::methods::Tool {
            seldom: $crate::methods!(@seldom $($marks)*),
            harmless: $crate::methods!(@harmless $($marks)*),
            ..$crate::methods::Tool::new(
                $tool,
                format!("{}.{}", $module, $crate::methods::bare(stringify!($name))),
                $crate::methods!(@kind $kind),
                $does,
                &[$($doc),*],
                $crate::schemars::schema_for!($p),
            ).was($crate::methods!(@was [] $($marks)*))
        });
    };
    (@tool $tools:ident $module:ident $kind:ident $does:ident $name:ident($p:ty) [$($doc:literal)*] $mark:tt $($marks:tt)*) => {
        $crate::methods!(@tool $tools $module $kind $does $name($p) [$($doc)*] $($marks)*)
    };
    // What a line does: a command acts; a call or a stream reads by its
    // right `Read`, or by `read`, and acts otherwise.
    (@does command $right:ident [$($marks:tt)*]) => { $crate::methods!(@acts $($marks)*) };
    (@does $kind:ident Read [$($marks:tt)*]) => { $crate::methods!(@reads $($marks)*) };
    (@does $kind:ident $right:ident [$($marks:tt)*]) => { $crate::methods!(@marked $($marks)*) };
    (@acts) => { $crate::methods::Does::Act };
    (@acts read $($marks:tt)*) => {
        compile_error!("A command acts: its line takes no `read`.")
    };
    (@acts $mark:tt $($marks:tt)*) => { $crate::methods!(@acts $($marks)*) };
    (@reads) => { $crate::methods::Does::Read };
    (@reads read $($marks:tt)*) => {
        compile_error!("A line whose right is `Read` reads already: it takes no `read`.")
    };
    (@reads $mark:tt $($marks:tt)*) => { $crate::methods!(@reads $($marks)*) };
    (@marked) => { $crate::methods::Does::Act };
    (@marked read $($marks:tt)*) => { $crate::methods::Does::Read };
    (@marked $mark:tt $($marks:tt)*) => { $crate::methods!(@marked $($marks)*) };

    (@call stream $self:ident $ask:ident $params:ident $name:ident $p:ty, $a:ty) => {
        Err($crate::methods::stream(stringify!($name)))
    };

    (@call $kind:ident $self:ident $ask:ident $params:ident $name:ident $p:ty, $a:ty) => {{
        // The kernel refuses a module's command with no ID before it runs;
        // this guards its own `projects.*`, which keep no receipt yet.
        $crate::methods!(@check $kind $ask);
        $crate::methods!(@boxed {
            let params: $p = $crate::methods::read(&$ask, $params)?;
            let answer: $a = $self.$name($ask, params).await?;
            $crate::methods::answer(answer)
        })
    }};
    (@check command $ask:ident) => {
        $crate::methods::Asks::command_id(&$ask)?;
    };
    (@check call $ask:ident) => {};
    (@stream stream $self:ident $ask:ident $params:ident $name:ident $p:ty) => {{
        $crate::methods!(@boxed {
            let params: $p = $crate::methods::read(&$ask, $params)?;
            $self.$name($ask, params).await
        })
    }};
    // A line's work, built in a frame of its own and boxed: in a debug
    // build a dispatch's frame keeps a slot for each line's future, its
    // params and its answer, and a module of a hundred lines overflowed a
    // test thread's stack on Windows (#4302). The box stays in a release
    // build too: one allocation a call, beside the JSON it reads and
    // writes.
    (@boxed $work:block) => {{
        fn boxed<F: ::std::future::Future>(
            make: impl FnOnce() -> F,
        ) -> ::std::pin::Pin<::std::boxed::Box<F>> {
            ::std::boxed::Box::pin(make())
        }
        boxed(|| async move $work).await
    }};
    (@stream $kind:ident $self:ident $ask:ident $params:ident $name:ident $p:ty) => {
        Err($crate::Refusal::invalid(format!("{} is not a stream.", $crate::methods::bare(stringify!($name)))))
    };
}

#[cfg(test)]
mod tests {
    use super::{Nothing, Reads, none, older, read};
    use crate::Refusal;
    use serde_json::json;

    /// A method or a parameter an engine does not take is named, and a
    /// client newer than the engine says which Banda to update; any other
    /// refusal is as it came, its words never read (ADR 0183, decision 4;
    /// P4-3, #3387).
    #[test]
    fn a_call_an_older_engine_does_not_take_says_which_banda_to_update() {
        let mine = "this banda's 0.2700.0";
        let words =
            "Banda on arc is 0.2554.0, older than this banda's 0.2700.0: update Banda on arc.";
        let missing = none("members.list");
        assert_eq!(missing.unknown.as_deref(), Some("members.list"));
        let said = older(missing.clone(), "arc", "0.2554.0", mine);
        assert_eq!(
            (said.message.as_str(), said.unknown),
            (words, missing.unknown)
        );
        let unnamed = Refusal::invalid(missing.message);
        assert_eq!(older(unnamed.clone(), "arc", "0.2554.0", mine), unnamed);
        let param =
            Refusal::invalid("The call's parameters do not fit: the method takes no `role`.");
        let said = older(param.clone().unknown("role"), "arc", "0.2554.0", mine);
        assert_eq!(said.message, words);
        assert_eq!(older(param.clone(), "arc", "0.2554.0", mine), param);
        let other = Refusal::not_found("There is no method \"x\".");
        assert_eq!(older(other.clone(), "arc", "0.2554.0", mine), other);
    }

    #[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
    struct Listing {
        #[serde(default)]
        scope: Option<String>,
    }

    struct Asked(bool);

    impl Reads for Asked {
        fn strict(&self) -> bool {
            self.0
        }

        fn method(&self) -> &str {
            "some.list"
        }
    }

    /// A list is no method's parameters to a caller that asks strictly:
    /// serde would read it as the fields in order. An object reads as
    /// before, `null` where the type reads it, and so does a window,
    /// which does not ask so.
    #[test]
    fn a_strict_read_takes_an_object_or_nothing_and_no_list() {
        let strict = Asked(true);
        for list in [json!([]), json!(["person"]), json!("person"), json!(1)] {
            let refused = read::<Listing>(&strict, list).unwrap_err();
            assert!(refused.message.contains("one JSON object"), "{refused}");
            assert!(refused.message.contains("It takes `scope`"), "{refused}");
        }
        for fits in [json!({}), json!({ "scope": "person" })] {
            read::<Listing>(&strict, fits).unwrap();
        }
        let none = read::<Nothing>(&strict, json!([1])).unwrap_err();
        assert!(none.message.contains("the method takes none"), "{none}");
        read::<Nothing>(&strict, json!(null)).unwrap();
        let window: Listing = read(&Asked(false), json!(["person"])).unwrap();
        assert_eq!(window.scope.as_deref(), Some("person"));
    }

    #[test]
    fn a_line_keeps_every_name_its_tool_had() {
        let had: &[&str] = crate::methods!(@was [] tool "work" was "tasks" pass was "threads");
        assert_eq!(had, ["tasks", "threads"]);
        let none: &[&str] = crate::methods!(@was [] read tool "shown");
        assert!(none.is_empty());
        // A tool an Agent does seldom says so after its name, among the
        // names it had or not.
        let seldom = [
            crate::methods!(@seldom was "tasks" seldom pass),
            crate::methods!(@seldom was "tasks" pass),
        ];
        assert_eq!(seldom, [true, false]);
        // One that does no harm says so there too.
        let harmless = [
            crate::methods!(@harmless was "tasks" harmless),
            crate::methods!(@harmless was "tasks" seldom),
        ];
        assert_eq!(harmless, [true, false]);
        let had: &[&str] = crate::methods!(@was [] seldom was "tasks");
        assert_eq!(had, ["tasks"]);
    }
}
