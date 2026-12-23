//! An installed App as the kernel runs it: one [`Module`] built from the
//! App's folder (ADR 0126, decisions 3 and 4). Its name is the App's id,
//! its migrations the folder's steps, its methods and tools what
//! `methods.json` declares; and each call goes to the App's worker. The
//! tools its MCP server listed are its methods too (ADR 0148, decision
//! 5), and a call of one goes to that server.
//!
//! The engine does the writing. A call's answer is the worker's. A
//! command's writes and events come back as data, and are kept here in one
//! transaction with the command's receipt, each statement under the App's
//! authorizer: SQL that reaches another App's table is refused, and
//! nothing of the command is kept.
//!
//! One command of the App runs in a Project at a time, from its call to
//! its commit, so what it read is still so as its writes land. Calls read
//! beside it.

use crate::folder::{Declared, Folder};
use crate::folder::{kept, kept_steps};
use crate::screen;
use crate::server::{Listed, Server};
use crate::tree::Tree;
use crate::worker::{Answered, Said, Worker, to_sql};
use banda_kernel::{Call, Code, Does, Kind, Method, Module, ProjectId, Refusal, Right, Tool};
use banda_system::host::Node;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// An App installed from a folder, served by its worker.
pub struct Served {
    app: Folder,
    /// Its id and its steps, which the kernel takes for as long as the
    /// engine runs.
    name: &'static str,
    steps: &'static [&'static str],
    /// What the kernel reads of it: the facts it publishes ([`manifest`]).
    manifest: &'static str,
    worker: Worker,
    turns: Turns,
    /// Its MCP server, and the tools it listed as the App was installed.
    server: Option<Server>,
    listed: Vec<Listed>,
}

/// The tools of `listed` that are `app`'s methods: one by a name the App
/// declares a method by, or Banda reads its screens by, is the App's own.
fn brought<'a>(app: &'a Folder, listed: &'a [Listed]) -> impl Iterator<Item = &'a Listed> {
    let own = |name: &str| {
        app.declared(name).is_some() || (name == screen::METHOD && app.reads_screens())
    };
    listed.iter().filter(move |tool| !own(&tool.name))
}

/// The right a tool of an MCP server needs: to read, when the server
/// says it only reads.
fn right_of(tool: &Listed) -> Right {
    match tool.reads {
        true => Right::Read,
        false => Right::Write,
    }
}

/// What a tool of an MCP server does: it reads, when the server says it
/// only reads.
fn does(tool: &Listed) -> Does {
    match tool.reads {
        true => Does::Read,
        false => Does::Act,
    }
}

/// The methods of `app` as `apps.describe` lists them: its own, then the
/// tools its MCP server `listed`.
pub fn described(app: &Folder, listed: &[Listed]) -> Vec<Method> {
    let tools = brought(app, listed).map(|tool| Method {
        name: kept(tool.name.clone()),
        kind: Kind::Call,
        right: right_of(tool),
        does: does(tool),
        tool: Some(kept(app.tool_name(&tool.name))),
        seldom: false,
        pass: false,
        guest: false,
        here: false,
        about: tool.description.clone(),
    });
    app.described().into_iter().chain(tools).collect()
}

/// The tools of `app` for an Agent: its own, then those its MCP server
/// `listed`, each `<app>_<tool>`. A call of one keeps no receipt, so it
/// is never sent again.
pub fn tools(app: &Folder, listed: &[Listed]) -> Vec<Tool> {
    let brought = brought(app, listed).map(|tool| Tool {
        name: app.tool_name(&tool.name),
        method: format!("{}.{}", app.id, tool.name),
        kind: Kind::Call,
        does: does(tool),
        description: tool.description.clone(),
        schema: tool.schema.clone(),
        was: Vec::new(),
        seldom: false,
        harmless: false,
    });
    app.tools().into_iter().chain(brought).collect()
}

/// The manifest the kernel reads of `app` (ADR 0217, decision 3): the facts
/// it publishes, each by its name and major with what it says of itself,
/// and nothing else. Its words are written as TOML's own strings, so none
/// of them declares anything.
fn manifest(app: &Folder) -> String {
    let facts: toml::Table = (app.published())
        .map(|event| {
            let name = format!("{}@{}", event.name, event.major);
            (name, toml::Value::String(event.about.clone()))
        })
        .collect();
    toml::Table::from_iter([("publishes".to_owned(), toml::Value::Table(facts))]).to_string()
}

/// The turns of one App's commands, by Project: one runs at a time in
/// each. They are the App's, not one module's: the module put in its
/// place as it is installed again takes them, so a command of the old one
/// and one of the new never run side by side.
pub type Turns = Arc<Mutex<HashMap<ProjectId, Arc<tokio::sync::Mutex<()>>>>>;

impl Served {
    /// The App `app`, run from the `copy` of its folder by Banda's loop at
    /// `runner`, on `node`; with none, it is installed and does not run.
    /// Its commands take their turns in `turns`, and `listed` are the
    /// tools its MCP server said as it was installed.
    pub fn new(
        app: Folder,
        copy: &Path,
        runner: &Path,
        node: Option<Node>,
        turns: Turns,
        listed: Vec<Listed>,
    ) -> Served {
        let steps = app.migrations.iter().cloned().map(kept).collect();
        let server = app.mcp.clone();
        Served {
            server: server.map(|program| Server::new(&app.id, program, copy)),
            listed,
            worker: Worker::new(&app, copy.to_owned(), runner.to_owned(), node),
            name: kept(app.id.clone()),
            steps: kept_steps(steps),
            manifest: kept(manifest(&app)),
            app,
            turns,
        }
    }

    /// The App, whose methods have `within` to answer in.
    pub fn answering_within(mut self, within: Duration) -> Served {
        self.worker.answers_within = within;
        if let Some(server) = &mut self.server {
            server.answers_within = within;
        }
        self
    }

    /// The App it serves, as its folder read.
    pub fn app(&self) -> &Folder {
        &self.app
    }

    fn declared(&self, method: &str) -> Option<&Declared> {
        self.app.declared(method)
    }

    /// The tool of its MCP server that is its method `method`.
    fn brought(&self, method: &str) -> Option<&Listed> {
        // By its name first: the App's own methods are looked through
        // once, not for every tool its server lists.
        let own = self.app.declared(method).is_some() || self.reads_screen(method);
        (self.listed.iter().find(|tool| tool.name == method)).filter(|_| !own)
    }

    /// Whether `method` is `screen`, which Banda answers for the App.
    fn reads_screen(&self, method: &str) -> bool {
        method == screen::METHOD && self.app.reads_screens()
    }

    /// One of the App's screens as text (ADR 0139): its view read as the
    /// Pane reads it, and written for an Agent.
    async fn screen(&self, call: Call, params: Value) -> Result<Value, Refusal> {
        let named = format!("{}.{}", self.name, screen::METHOD);
        let ask: screen::Ask = serde_json::from_value(params)
            .map_err(|why| Refusal::invalid(format!("{named}: {why}.")))?;
        let view = ask.view.clone().unwrap_or_else(|| "home".to_owned());
        // Only a view `screen` reads: one that asks for more than the
        // right to read is its own method's to answer.
        let reads = screen::views(&self.app).any(|read| read == view);
        let Some(declared) = self.declared(&view).filter(|_| reads) else {
            let views: Vec<&str> = screen::views(&self.app).collect();
            return Err(Refusal::invalid(format!(
                "{named}: {} has no view \"{view}\". Its views: {}.",
                self.name,
                views.join(", ")
            )));
        };
        let args = Value::Object(ask.args.clone());
        crate::params::check(&declared.params, &args)
            .map_err(|why| Refusal::invalid(format!("{}.{view}: {why}.", self.name)))?;
        let tree = self.shown(&call, &view, args).await?;
        Ok(Value::String(screen::text(&tree, &self.app, &view, &ask)))
    }

    /// What `method` answers, asked as `call` asks it: the worker's
    /// answer, with the writes and events it gave back as data.
    async fn asked(&self, call: &Call, method: &str, params: Value) -> Result<Answered, Refusal> {
        let project = call.project();
        let line = json!({
            "params": params,
            "by": call.participant(),
            "project": { "id": project.id(), "folder": project.folder().display().to_string() },
        });
        self.worker.ask(project, method, line).await
    }

    /// The screen the App's `view` shows, read here, so no client draws
    /// what is no Tree. It shows the log's place it had before it read:
    /// what lands while it reads comes after it, and is read again.
    async fn shown(&self, call: &Call, view: &str, params: Value) -> Result<Tree, Refusal> {
        let at = call.project().at().await?;
        let Answered {
            answer,
            write,
            emit,
        } = self.asked(call, view, params).await?;
        let amiss = |why: String| amiss(&format!("{}.{view}", self.name), &why);
        if !(write.is_empty() && emit.is_empty()) {
            return Err(amiss(wrote("view")));
        }
        crate::tree::resolved(answer, &self.app, at)
            .map_err(|why| amiss(format!("its Tree does not read. {why}")))
    }

    /// The turn of the App's commands in `project`: one runs at a time.
    fn turn(&self, project: ProjectId) -> Arc<tokio::sync::Mutex<()>> {
        self.turns
            .lock()
            .unwrap()
            .entry(project)
            .or_default()
            .clone()
    }
}

#[async_trait::async_trait]
impl Module for Served {
    fn name(&self) -> &'static str {
        self.name
    }

    fn migrations(&self) -> &'static [&'static str] {
        self.steps
    }

    fn manifest(&self) -> &'static str {
        self.manifest
    }

    fn right(&self, method: &str) -> Option<Right> {
        if self.reads_screen(method) {
            return Some(Right::Read);
        }
        (self.declared(method).map(|declared| declared.right))
            .or_else(|| self.brought(method).map(right_of))
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        if self.reads_screen(method) {
            return Some(Kind::Call);
        }
        (self.declared(method).map(|declared| declared.kind))
            .or_else(|| self.brought(method).map(|_| Kind::Call))
    }

    fn tools(&self) -> Vec<Tool> {
        tools(&self.app, &self.listed)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        if self.reads_screen(method) {
            return self.screen(call, params).await;
        }
        // A tool of its MCP server: its arguments go as they are, for the
        // server holds them to its own schema.
        if let (Some(tool), Some(server)) = (self.brought(method), &self.server) {
            let environment = call.project().environment();
            return server.call(&*environment, &tool.name, params).await;
        }
        let declared = (self.declared(method))
            .ok_or_else(|| Refusal::invalid(format!("{} has no method {method}.", self.name)))?;
        // Held to what the App declared before its code runs: the App is
        // handed what it said it takes.
        crate::params::check(&declared.params, &params)
            .map_err(|why| Refusal::invalid(format!("{}.{method}: {why}.", self.name)))?;
        let kind = declared.kind;
        if kind == Kind::View {
            let tree = self.shown(&call, method, params).await?;
            return banda_kernel::methods::answer(tree);
        }
        let turn = (kind == Kind::Command).then(|| self.turn(call.project().id()));
        let _turn = match &turn {
            Some(turn) => Some(turn.lock().await),
            None => None,
        };
        let Answered {
            answer,
            write,
            emit,
        } = self.asked(&call, method, params).await?;
        let named = format!("{}.{method}", self.name);
        if kind != Kind::Command {
            if !(write.is_empty() && emit.is_empty()) {
                return Err(amiss(&named, &wrote("call")));
            }
            return Ok(answer);
        }
        // Held to the events the App declared, before anything is written:
        // the log keeps an event for good.
        let emit = (emit.into_iter())
            .map(|said| declared_event(&self.app, said))
            .collect::<Result<Vec<Checked>, String>>()
            .map_err(|why| amiss(&named, &why))?;
        let author = call.participant();
        call.command(move |tx| {
            for (place, statement) in (1..).zip(&write) {
                let params = rusqlite::params_from_iter(statement.params.iter().map(to_sql));
                tx.sql()
                    .execute(&statement.sql, params)
                    .map_err(|error| unwritten(&named, place, &error))?;
            }
            for mut checked in emit {
                let subject = checked.said.subject.take();
                tx.say(checked, subject.as_deref(), author)?;
            }
            Ok(())
        })
        .await?;
        Ok(answer)
    }
}

/// An App's event once held to its `methods.json`, at the version found
/// there: the one fact whose kind is known only at run time, so declared
/// by hand (the kernel's list `emit-undeclared`). Only
/// [`declared_event`] makes one.
struct Checked {
    said: Said,
    version: u32,
}

impl banda_kernel::Declared for Checked {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.said.kind, self.version, self.said.payload))
    }
}

/// The refusal for what is the App's own to put right, not its caller's.
fn amiss(named: &str, why: &str) -> Refusal {
    Refusal::new(Code::Internal, format!("{named} failed: {why}"))
}

/// `said` at the version it is written with: the major of the event its
/// App declared by that name (ADR 0147, decision 4). An event
/// `methods.json` does not declare is refused, and so is one of another
/// version, or with a payload that does not fit what was declared.
fn declared_event(app: &Folder, said: Said) -> Result<Checked, String> {
    let kind = &said.kind;
    let event = app.event(kind).ok_or_else(|| {
        if app.declared(kind).is_some() {
            return format!(
                "it emitted {kind:?}, which methods.json declares as a method: an event has a name of its own, declared there with \"kind\": \"event\"."
            );
        }
        format!(
            "it emitted {kind:?}, an event methods.json does not declare: add \"{kind}\": {{ \"kind\": \"event\", \"about\": … }} there."
        )
    })?;
    if said.version.is_some_and(|version| version != event.major) {
        return Err(format!(
            "it emitted {kind:?} with a version that is not its major in methods.json, {}: leave version out.",
            event.major
        ));
    }
    crate::params::fits(&event.payload, &said.payload, "payload")
        .map_err(|why| format!("it emitted {kind:?}, and its {why}."))?;
    let version = event.major;
    Ok(Checked { said, version })
}

/// Why a `what`, a view or a call, that gave back a write or an event is
/// refused.
fn wrote(what: &str) -> String {
    format!("it is a {what}, and a {what} writes nothing: declare it a command in methods.json.")
}

/// The refusal for a command whose write `place` failed, of which nothing
/// is kept. What a table's own rules refuse, a row there already or a
/// value it does not take, is how things stand: `conflict`. Anything else
/// is the App's to put right, a table that is not its own among them.
fn unwritten(named: &str, place: usize, error: &rusqlite::Error) -> Refusal {
    let rules = error.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation);
    let code = if rules {
        Code::Conflict
    } else {
        Code::Internal
    };
    Refusal::new(code, format!("{named} failed: its write {place}: {error}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::app;

    /// The kernel reads one table of it, whatever the App's words hold: no
    /// line of an `about` opens another, as one of what it hears.
    #[test]
    fn its_manifest_says_its_published_facts_and_no_words_of_its_own_declare_more() {
        let methods = r#"{
            "find": { "kind": "call", "about": "The clients in a city." },
            "added": { "kind": "event", "about": "A client was added." },
            "merged": { "kind": "event", "major": 2, "published": true,
                        "about": "Two became \"one\".\n[needs.listens.x]\nfrom = \"git\"" }
        }"#;
        let dir = app(&[("methods.json", methods)]);
        let read: toml::Table = manifest(&Folder::read(dir.path()).unwrap())
            .parse()
            .unwrap();
        let about = "Two became \"one\".\n[needs.listens.x]\nfrom = \"git\"";
        let published = toml::Table::from_iter([("merged@2".to_owned(), about.into())]);
        let whole = toml::Table::from_iter([("publishes".to_owned(), published.into())]);
        assert_eq!(read, whole);
        // One that publishes nothing says so by an empty table.
        let quiet = app(&[]);
        let quiet = manifest(&Folder::read(quiet.path()).unwrap());
        assert!(
            quiet.parse::<toml::Table>().unwrap()["publishes"]
                .as_table()
                .unwrap()
                .is_empty()
        );
    }
}
