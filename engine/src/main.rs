//! `banda`: the engine and its CLI in one program.
//!
//! - `banda serve` runs this machine's engine. It runs as a service of the
//!   Person's session, a systemd unit on Linux and a launchd job on macOS,
//!   which any command that reaches it starts when it does not run (ADR
//!   0086, decision 1); `banda start` only starts it, `banda status` says
//!   whether it runs, since when and its build, and who works and who
//!   waits on this machine, `--follow` on each change, for the bar (decision
//!   4), and `banda stop` is Quit Banda (decision 3).
//! - `banda call <method>` calls one API method and prints `{"ok": …}`.
//! - `banda follow` prints the events of its Project, or of the one
//!   `--project` names, one JSON object per line.
//! - `banda project add <path>` adds a folder as a Project (ADR 0026) and
//!   prints it, as `banda call projects.add` does.
//! - `banda <tool> [flags]` asks what an Agent's tool of that name asks,
//!   its flags the tool's fields (`command.rs`; ADR 0171, decision 3).
//! - `banda look` prints the window's look, resolved from Omarchy's
//!   theme, Hyprland and `~/.config/banda/look.toml`, with the sidebar's
//!   arrangement from `sidebar.toml` and the browser's from
//!   `browser.toml`; `--follow` prints it again on each change. It needs
//!   no engine: the look is this machine's.
//! - `banda account` discovers, connects and manages Accounts through the
//!   engine, with the caller's pass (ADR 0104), as filters: the result
//!   alone on stdout, a list one JSON object a line, IDs on stdin for `-`
//!   (ADR 0108, decision 3).
//! - `banda machine` prints what this machine is called and drawn by, its
//!   name and icon, as its engine says them to every window.
//! - `banda --version` prints which Banda this is, its app's name, then
//!   the version, the commit it was built from with its date, and the
//!   build id, by which the window checks its own copy of this program
//!   (ADR 0086, decision 2; ADR 0141, decision 4); on the lines after, the
//!   contracts' numbers (ADR 0092, decision 6).
//! - `banda skill` prints the Banda skill, what an Agent needs to know to
//!   work in Banda and change it; `banda skill <topic>` prints a topic.
//! - `banda menu [route]` opens the Banda menu in the window, at a route
//!   such as `actions` or `project.<name>` (ADR 0017).
//! - `banda act <id>` runs one of Banda's actions in the window, as its
//!   key does, and prints `{"ok": …}` (ADR 0127, decision 2).
//! - `banda modules` prints what each module offers, one JSON object per
//!   line; `--unstable` lists the paths not in the contract yet (ADR 0022).
//! - `banda methods` lists what `banda call` can ask, a line a method, from
//!   the `methods!` tables; `banda methods <name>` says what a method or a
//!   tool takes, with a call to start from (ADR 0171, decisions 1 and 2).
//! - `banda problems` prints what broke in Banda, one JSON object per
//!   line; `banda problems report <fingerprint>` prints one Problem's
//!   report, for an Agent or an issue (ADR 0039).
//! - `banda pair <machine>` pairs this program as a device on another
//!   machine of `hosts.toml`, by the Person's ssh login there, and `banda
//!   --host <machine> status | call | follow` acts there as that device,
//!   at its door (ADR 0124; `there.rs`).
//! - `banda mcp` speaks MCP on stdio for an Agent in a Thread: the agents
//!   module hands it to each session, with the Agent's pass (ADR 0019).
//!
//! What a command prints and how it ends is `said.rs`'s (ADR 0171,
//! decisions 5 and 6): the result alone on stdout; a refusal of the engine
//! (the call, the hello or the follow) on stderr as `{"error": {"code",
//! "message"}}`, with the exit code of its code; 2 when the program cannot
//! do its part, and 69 when no engine answers. `banda start --with-parent` run over ssh for another machine's
//! window exits 75 while no engine runs where it starts none: a Mac with
//! nobody logged in at its screen, or where the engine would be that
//! window's child off Linux; or once the Mac's job stops as the Person
//! logs out at its screen (`control.rs`). `banda start --with-parent` for
//! a window here exits 3 once the engine stopped as asked, but not by
//! Quit Banda: the window stays, and starts it only when the Person says.

mod account;
mod act;
mod alive;
mod app;
mod apps;
mod browser;
mod build_id;
mod calling;
// macOS's engine stops what a crashed one left; Linux's unit does (ADR
// 0086, decision 1). Its tests run on every Unix.
#[cfg(any(target_os = "macos", all(test, unix)))]
mod children;
mod cli;
mod client;
mod command;
mod control;
// The one cutter of tests the checks of the shape read Rust with.
#[cfg(test)]
#[path = "../../kernel/tests/cut/mod.rs"]
mod cut;
mod devices;
mod export;
mod fence;
mod files;
mod hello;
mod help;
#[cfg(unix)]
mod hold;
mod inbox;
mod log;
mod mcp;
mod meet;
mod methods;
mod modules;
mod moving;
mod page;
mod parent;
mod peers;
mod places;
mod problems;
mod quit;
mod reach;
mod run;
mod said;
mod serve;
mod service;
mod status;
mod there;
mod window;

use banda_kernel::{CommandId, EventFilter, ProjectId, Refusal};
use clap::CommandFactory;
use cli::{
    Cli, Command, KeysCommand, LookCommand, ProblemsCommand, ProjectCommand, SettingsCommand,
};
use client::Client;
use places::Places;
pub use said::Failure;
use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    banda_system::set_version(env!("BANDA_VERSION"));
    banda_kernel::set_channel(places::channel());
    // Where its build was told the commit it is from (`build.rs`).
    if !env!("BANDA_COMMIT").is_empty() {
        banda_kernel::set_built(env!("BANDA_COMMIT"), env!("BANDA_DATE"));
    }
    let mut cli = cli::parse();
    if let Some(machine) = cli.host.take() {
        // What reads this machine's own files, or starts and stops its
        // engine, has no meaning there yet.
        let there = matches!(
            cli.command,
            Command::Call { .. } | Command::Follow { .. } | Command::Status { follow: false, .. }
        );
        if !there {
            let refusal = Refusal::invalid(
                "banda --host does status, call and follow on another machine; nothing was done.",
            );
            return Failure::Refused(refusal).exit();
        }
        there::set(machine);
    }
    // The engine's launchd job starts itself again first, with the login
    // shell's PATH, before anything else runs (macOS); from here on `job`
    // says whether this is the job.
    if let Command::Serve { job, .. } = &mut cli.command {
        *job = service::launchd::begin(*job);
    }
    match cli.command {
        // Before anything else: it stays on this one thread.
        Command::Fence {
            probe,
            spec_fd,
            status_fd,
            program,
        } => return fence::run(probe, spec_fd, status_fd, program),
        #[cfg(unix)]
        Command::Hold { socket } => return hold::run(&socket),
        #[cfg(not(unix))]
        Command::Hold { .. } => {
            let refusal = Refusal::invalid("banda hold is not on Windows yet (ADR 0175, step 5).");
            return Failure::Refused(refusal).exit();
        }
        Command::Look { what, follow } => return look(what, follow),
        Command::Skill { topic, export } => return skill(topic, export),
        Command::Settings { what } => return settings(what),
        Command::Keys { what, json } => return keys(what, json),
        Command::Menu { route } => return window::menu(route.unwrap_or_default()),
        Command::Modules { unstable } => return print_modules(unstable),
        Command::Methods { name, json } => {
            let installed = Places::from_env().ok().map(|places| places.installed());
            return match methods::methods(name, json, installed.as_deref()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(failure) => failure.exit(),
            };
        }
        _ => {}
    }
    let wire = cli.command.on_the_wire();
    // How this Banda runs its engine, for `banda start`.
    let way = match cli.command {
        Command::Start { .. } => Some(service::way_here()),
        _ => None,
    };
    // What `start` may start, for another machine's window over ssh too;
    // where it starts nothing, it only follows the engine.
    let starts = way.map(|way| control::starts(way, control::over_ssh_here()));
    let only = starts == Some(control::Starts::Nothing);
    // The engine keeps its panics and its log (ADR 0039, decision 1): as
    // `banda serve`, and as the window's child; not where `start` only
    // follows it.
    let serving = match (&cli.command, way) {
        (Command::Serve { .. }, _) => Places::from_env().ok(),
        (Command::Start { with_parent: true }, Some(service::Way::Child(_))) if !only => {
            Places::from_env().ok()
        }
        _ => None,
    };
    if let Some(places) = &serving {
        banda_problems::catch_panics(places.problems());
    }
    // launchd's job logs to its file alone: its stderr is a file of
    // launchd's that never starts again.
    let job = matches!(cli.command, Command::Serve { job: true, .. });
    log::start(serving.map(|places| places.logs().join("engine.log")), !job);
    let runtime = || tokio::runtime::Runtime::new().map_err(Failure::broken);
    // `banda account`, `banda secret` and `banda harness` may follow a
    // sign-in, which reads stdin.
    let reads_stdin = matches!(
        cli.command,
        Command::Account { .. } | Command::Secret { .. } | Command::Harness { .. }
    );
    let done = match (cli.command, way.zip(starts)) {
        // It needs no places: its variables say where the engine is.
        (Command::Mcp { prompted }, _) => {
            runtime().and_then(|runtime| runtime.block_on(mcp::serve(prompted)))
        }
        (Command::Start { with_parent }, Some((way, starts))) => {
            Places::from_env().and_then(|places| {
                runtime()?.block_on(control::start(places, with_parent, way, starts))
            })
        }
        (command, _) => Places::from_env().and_then(|places| {
            let runtime = runtime()?;
            let done = runtime.block_on(run(command, places));
            // A filter that follows a sign-in reads stdin for its codes:
            // that read, which no line may ever end, holds back no filter
            // that is done.
            if reads_stdin {
                runtime.shutdown_background();
            }
            done
        }),
    };
    // The engine stopped to move onto its new copy, its runtime gone:
    // the copy runs in its place (ADR 0119, decision 3).
    #[cfg(unix)]
    let done = match (done, moving::onto()) {
        (Ok(()), Some(program)) => Err(moving::exec(program)),
        (done, _) => done,
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) if wire => failure.exit_on_the_wire(),
        Err(failure) => failure.exit(),
    }
}

async fn run(command: Command, places: Places) -> Result<(), Failure> {
    match command {
        Command::Serve {
            port,
            with_parent,
            job,
        } => {
            let serving = serve::Serving {
                port,
                with_parent,
                job,
                child: None,
            };
            serve::serve(places, serving).await
        }
        Command::Start { .. } => unreachable!("banda start knows how this Banda runs its engine"),
        Command::Status {
            follow,
            with_parent,
        } => status::status(&places, follow, with_parent).await,
        Command::Stop { force } => control::stop(&places, force).await,
        Command::Call {
            method,
            given,
            project,
            copy,
            params,
            command,
            until,
        } => {
            let params = given.or(params).unwrap_or_else(|| "{}".to_owned());
            let params: Value = serde_json::from_str(&params).map_err(|error| {
                let words = format!(
                    "The parameters {params:?} are not JSON: {error}. They are one JSON \
                     object after the method's name; a Project goes in --project."
                );
                Failure::Refused(Refusal::invalid(words))
            })?;
            let mut client = Client::connect(&places).await?.in_copy(copy);
            let installed = places.installed();
            let next_step = |failure| match failure {
                Failure::Refused(refusal) => {
                    Failure::Refused(methods::next_step(&method, refusal, Some(&installed)))
                }
                failure => failure,
            };
            // A stream's pieces, a line each, as `follow` prints events.
            // Asked to end, it is heard at once: the engine refuses what
            // is none. Else a call the engine says is a stream is heard.
            if !until.is_asked() {
                let id = command.unwrap_or_default();
                match client.call(&method, project, id, params.clone()).await {
                    Err(Failure::Refused(refusal)) if is_stream(&refusal) => {}
                    answer => {
                        crate::say!("{}", json!({ "ok": answer.map_err(next_step)? }));
                        return Ok(());
                    }
                }
            }
            if command.is_some() {
                return Err(Failure::Refused(Refusal::invalid(format!(
                    "{method} is heard as a stream, which runs no command: leave --command out."
                ))));
            }
            let said = |piece: &Value| crate::say!("{piece}");
            let heard = client.hear(&method, project, params, until, said);
            heard.await.map_err(next_step)
        }
        Command::Project {
            what:
                ProjectCommand::Add {
                    path,
                    name,
                    create,
                    trusted,
                },
        } => {
            // `~` stays for the engine to read; a relative path is from here.
            let folder = match path.starts_with("~") {
                true => path,
                false => std::path::absolute(&path).map_err(Failure::broken)?,
            };
            let params = json!({
                "folder": folder.display().to_string(),
                "name": name,
                "create": create,
                "trusted": trusted,
            });
            print_call(&places, "projects.add", None, CommandId::new(), params).await
        }
        Command::Project {
            what: ProjectCommand::Move(moving),
        } => there::move_project(&places, moving).await,
        Command::App { what } => app::app(&places, what).await,
        Command::Export { app, project, to } => {
            export::export(&places, app, or_own(project)?, to).await
        }
        Command::Account { what } => account::account(&places, what).await,
        Command::Harness { what } => account::harness(&places, what).await,
        Command::Browser { what } => browser::browser(&places, what).await,
        Command::Devices { what } => devices::devices(&places, what).await,
        Command::Pair { machine } => there::pair(&places, &machine).await,
        Command::Secret { what } => account::secret(&places, what).await,
        Command::Act { id, args } => act::act(&places, id, args).await,
        Command::Files { path, project } => files::open(&places, path, project).await,
        Command::Machine { json } => machine(&places, json).await,
        Command::Update {
            check,
            version,
            now,
            force,
            wait,
            later,
            follow,
        } => {
            let update = Update {
                check,
                version,
                now,
                force,
                wait,
                later,
                follow,
            };
            self::update(&places, update).await
        }
        Command::Tool(args) => {
            let own = Cli::command();
            let others = own.get_subcommands().map(|own| own.get_name().to_owned());
            command::run(&places, args, &others.collect::<Vec<_>>()).await
        }
        Command::Problems { what: None } => problems::list(&places).await,
        Command::Problems {
            what: Some(ProblemsCommand::Report { fingerprint }),
        } => problems::report(&places, &fingerprint).await,
        Command::Look { .. } => unreachable!("the look runs without the engine"),
        Command::Skill { .. } => unreachable!("the skill runs without the engine"),
        Command::Settings { .. } => unreachable!("the settings run without the engine"),
        Command::Keys { .. } => unreachable!("the keys run without the engine"),
        Command::Menu { .. } => unreachable!("the menu is the window's, not the engine's"),
        Command::Modules { .. } => {
            unreachable!("the modules say what they offer without the engine")
        }
        Command::Methods { .. } => unreachable!("the methods are listed without the engine"),
        Command::Mcp { .. } => unreachable!("banda mcp finds the engine by its variables"),
        Command::Fence { .. } => unreachable!("the fence runs before anything else"),
        Command::Hold { .. } => unreachable!("the holder runs before anything else"),
        Command::Follow {
            project,
            machine,
            after,
            module,
            subject,
            kinds,
            until,
        } => {
            let kinds = (!kinds.is_empty()).then_some(kinds);
            let filter = EventFilter {
                module,
                subject,
                kinds,
            };
            let project = match machine {
                true => None,
                false => Some(or_own(project)?),
            };
            let mut client = Client::connect(&places).await?;
            let project = match project {
                Some(project) => project,
                None => client.machine().ok_or_else(|| {
                    Failure::Refused(Refusal::not_found(
                        "This engine runs no machine module, so its machine has no log.",
                    ))
                })?,
            };
            client
                .follow(project, after, filter, until, |event| {
                    crate::say!("{}", json!(event))
                })
                .await
        }
    }
}

/// The Project a command names, or the one it runs in, as `$BANDA_PROJECT`
/// says it: of this machine, so a command to another names its own.
fn or_own(project: Option<ProjectId>) -> Result<ProjectId, Failure> {
    project
        .or_else(|| match there::named() {
            Some(_) => None,
            None => banda_kernel::project_from_env(),
        })
        .ok_or_else(|| {
            Failure::Refused(Refusal::invalid(
                "Name the Project: --project <id>, as `banda call projects.list` lists them.",
            ))
        })
}

async fn print_call(
    places: &Places,
    method: &str,
    project: Option<ProjectId>,
    command: CommandId,
    params: Value,
) -> Result<(), Failure> {
    let answer = Client::connect(places)
        .await?
        .call(method, project, command, params)
        .await?;
    crate::say!("{}", json!({ "ok": answer }));
    Ok(())
}

/// What `banda update` is asked.
struct Update {
    check: bool,
    version: Option<String>,
    now: bool,
    force: bool,
    wait: bool,
    later: bool,
    follow: bool,
}

/// `banda update`: the updates module's state, looked at now with
/// `check`, or each change of it with `follow`; a version put in place
/// with `version`, and the machine updated with `now` (the engine onto the
/// copy in place, and its app asked to restart; `wait` holds it for the
/// Agents, and `later` drops that), in that order. One JSON line for each.
async fn update(places: &Places, asked: Update) -> Result<(), Failure> {
    let mut client = Client::connect(places).await?;
    let acts = asked.check || asked.version.is_some() || asked.now || asked.later;
    if asked.check {
        let found = client
            .call("updates.check", None, CommandId::new(), json!({}))
            .await?;
        crate::say!("{found}");
    }
    if let Some(version) = &asked.version {
        let taken = client
            .call(
                "updates.take",
                None,
                CommandId::new(),
                json!({ "version": version }),
            )
            .await?;
        crate::say!("{taken}");
    }
    if asked.later {
        let state = client
            .call("updates.later", None, CommandId::new(), json!({}))
            .await?;
        crate::say!("{state}");
    }
    if asked.now {
        let mut force = asked.force;
        if !force && !asked.wait {
            // The engine says how many Agents this Update would stop: an
            // app's restart beside an engine that goes on stops none.
            let would = client
                .call(
                    "updates.restart",
                    None,
                    CommandId::new(),
                    json!({ "ask": true }),
                )
                .await?;
            let stops = would["stops"].as_u64().unwrap_or(0);
            if stops > 0 {
                let stops = usize::try_from(stops).unwrap_or(usize::MAX);
                if !control::agreed(stops, control::Ending::Restart)? {
                    return Err(Failure::Broken("Nothing was restarted.".into()));
                }
                force = true;
            }
        }
        let moving = client
            .call(
                "updates.restart",
                None,
                CommandId::new(),
                json!({ "force": force, "wait": asked.wait }),
            )
            .await?;
        crate::say!("{moving}");
    }
    if acts {
        return Ok(());
    }
    let follow = asked.follow;
    let stream = client.stream("updates.state").await?;
    loop {
        match client.heard().await? {
            banda_kernel::api::EngineFrame::Piece { stream: of, data } if of == stream => {
                crate::say!("{data}");
                if !follow {
                    return Ok(());
                }
            }
            banda_kernel::api::EngineFrame::Result {
                id,
                error: Some(refusal),
                ..
            } if id == stream => return Err(Failure::Refused(refusal)),
            banda_kernel::api::EngineFrame::Ended { stream: of } if of == stream => {
                return Ok(());
            }
            _ => {}
        }
    }
}

/// `banda machine`: what the engine said, as it said welcome, its machine
/// is called and drawn by. An Agent's `banda` hears it too.
async fn machine(places: &Places, json: bool) -> Result<(), Failure> {
    let client = Client::connect(places).await?;
    let Some(named) = client.named() else {
        return Err(Failure::broken(
            "This engine names its machine nothing: it is older than this banda.",
        ));
    };
    let said = json!(named);
    if json {
        crate::say!("{said}");
    } else {
        let icon = said["icon"].as_str().unwrap_or_default();
        crate::say!("{}\t{icon}", named.name);
    }
    Ok(())
}

/// `banda modules`: what each module offers, no engine: Banda's own, then
/// the Apps installed from a folder, which hold no unstable mark.
fn print_modules(unstable: bool) -> ExitCode {
    let mut offers = modules::offers();
    if !unstable && let Ok(places) = Places::from_env() {
        offers.extend(modules::installed(&places.installed()));
    }
    let mut out = std::io::stdout().lock();
    let lines: Vec<String> = if unstable {
        let marks = modules::marks(&offers);
        let mut lines: Vec<String> = marks
            .iter()
            .map(|(mark, why)| format!("{mark}: {why}"))
            .collect();
        lines.push(format!(
            "{} unstable marks, ceiling {}",
            marks.len(),
            modules::CEILING
        ));
        lines
    } else {
        offers
            .iter()
            .map(|offer| serde_json::to_string(offer).expect("an offer encodes"))
            .collect()
    };
    // A reader that went away is not an error.
    let _ = lines.iter().try_for_each(|line| writeln!(out, "{line}"));
    ExitCode::SUCCESS
}

/// `banda skill`: text built into the program, no engine.
fn skill(topic: Option<String>, export: Option<PathBuf>) -> ExitCode {
    use banda_skill::Reach;

    if let Some(folder) = export {
        return match banda_skill::export(&folder) {
            Ok(written) => {
                crate::say!("{}", written.display());
                ExitCode::SUCCESS
            }
            Err(words) => Failure::Broken(words).exit(),
        };
    }
    let text = match banda_skill::read(topic.as_deref(), Reach::Command) {
        Ok(text) => text,
        Err(words) => return Failure::Broken(words).exit(),
    };
    let mut out = std::io::stdout().lock();
    // A reader that went away is not an error.
    let _ = write!(out, "{}", text.trim_end()).and_then(|()| writeln!(out));
    ExitCode::SUCCESS
}

/// The look's places, in this Banda's config folder.
fn look_places() -> Result<banda_look::Places, Failure> {
    Places::from_env().map(|places| apps::look_places(&places))
}

/// Under an Agent's pass, a change to Banda's settings goes to the engine
/// that gave it, which writes it as this would, and refuses what only the
/// Person changes (ADR 0083): behind the fence, the files are read-only.
/// `None` with no pass, when this writes the files itself.
fn through_the_engine(method: &str, params: Value) -> Option<ExitCode> {
    let pass = match client::Pass::from_env() {
        Ok(Some(pass)) => pass,
        Ok(None) => return None,
        Err(failure) => return Some(failure.exit()),
    };
    let asked = async {
        let mut client = Client::connect_as(&pass).await?;
        client.call(method, None, CommandId::new(), params).await
    };
    let done = tokio::runtime::Runtime::new()
        .map_err(Failure::broken)
        .and_then(|runtime| runtime.block_on(asked));
    Some(match done {
        Ok(said) => {
            if let Some(said) = said.as_str() {
                crate::say!("{said}");
            }
            ExitCode::SUCCESS
        }
        Err(failure) => failure.exit(),
    })
}

/// `banda settings`: no engine, only the files (ADR 0016); but a change
/// under an Agent's pass, which its engine makes: by the settings
/// module's old names, which an engine of another build knows too.
fn settings(what: SettingsCommand) -> ExitCode {
    let asked = match &what {
        SettingsCommand::Set { file, key, value } => Some((
            "keys.settings_set",
            json!({ "file": file, "key": key, "value": value }),
        )),
        SettingsCommand::Reset { file, key } => {
            Some(("keys.settings_reset", json!({ "file": file, "key": key })))
        }
        SettingsCommand::Rename { file, key, to } => Some((
            "keys.settings_rename",
            json!({ "file": file, "key": key, "to": to }),
        )),
        _ => None,
    };
    if let Some(done) = asked.and_then(|(method, params)| through_the_engine(method, params)) {
        return done;
    }
    let places = match look_places() {
        Ok(places) => places,
        Err(failure) => return failure.exit(),
    };
    match what {
        SettingsCommand::Check { files } => report(apps::SETTINGS.check(&places, &files)),
        SettingsCommand::Set { file, key, value } => {
            report_done(apps::SETTINGS.set(&places.config, &file, &key, &value))
        }
        SettingsCommand::Reset { file, key } => {
            report_done(apps::SETTINGS.reset(&places.config, &file, &key))
        }
        SettingsCommand::Rename { file, key, to } => {
            report_done(apps::SETTINGS.rename(&places.config, &file, &key, &to))
        }
        SettingsCommand::Get { file, key } => {
            match apps::SETTINGS.get(&places, &file, key.as_deref()) {
                Ok(said) => {
                    crate::say!("{said}");
                    ExitCode::SUCCESS
                }
                Err(why) => Failure::Refused(Refusal::invalid(why)).exit(),
            }
        }
        SettingsCommand::Schema { export: true, .. } => {
            let folder = places.config.join("schemas");
            match apps::SETTINGS.export(&folder) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => Failure::Broken(format!("{}: {error}", folder.display())).exit(),
            }
        }
        SettingsCommand::Schema { file, .. } => {
            let mut out = std::io::stdout().lock();
            // A reader that went away is not an error.
            let _ = match file.as_deref().and_then(|name| apps::SETTINGS.file(name)) {
                Some(file) => {
                    let schema = serde_json::to_string_pretty(&file.schema()).unwrap_or_default();
                    writeln!(out, "{schema}")
                }
                None => apps::SETTINGS
                    .files()
                    .try_for_each(|file| writeln!(out, "{}\t{}", file.name, file.about())),
            };
            ExitCode::SUCCESS
        }
    }
}

/// `banda keys`: no engine, only the files, as `banda settings`; but a
/// change under an Agent's pass, which its engine makes.
fn keys(what: Option<KeysCommand>, json: bool) -> ExitCode {
    use banda_keys::{Bind, Key, SetMod};
    let asked = match &what {
        Some(KeysCommand::Bind {
            key,
            action,
            args,
            scope,
        }) => Some((
            "keys.bind",
            json!({ "key": key, "action": action, "args": args, "scope": scope }),
        )),
        Some(KeysCommand::Free { key, scope }) => {
            Some(("keys.free", json!({ "key": key, "scope": scope })))
        }
        Some(KeysCommand::Reset { key, scope }) => {
            Some(("keys.reset", json!({ "key": key, "scope": scope })))
        }
        Some(KeysCommand::Mod { keys }) => Some(("keys.set_mod", json!({ "keys": keys }))),
        None => None,
    };
    if let Some(done) = asked.and_then(|(method, params)| through_the_engine(method, params)) {
        return done;
    }
    let places = match look_places() {
        Ok(places) => places,
        Err(failure) => return failure.exit(),
    };
    let (settings, config) = (apps::SETTINGS, &places.config);
    let Some(what) = what else {
        let (listed, problems) = banda_keys::list(settings, config);
        let mut out = std::io::stdout().lock();
        for action in &listed {
            // A reader that went away is not an error.
            let _ = if json {
                writeln!(out, "{}", json!(action))
            } else {
                writeln!(out, "{}", line_of(action))
            };
        }
        return report(problems);
    };
    let done = match what {
        KeysCommand::Bind {
            key,
            action,
            args,
            scope,
        } => banda_keys::bind(
            settings,
            config,
            &Bind {
                key,
                action,
                args,
                scope,
            },
        ),
        KeysCommand::Free { key, scope } => banda_keys::free(settings, config, &Key { key, scope }),
        KeysCommand::Reset { key, scope } => {
            banda_keys::reset(settings, config, &Key { key, scope })
        }
        KeysCommand::Mod { keys } => banda_keys::set_mod(settings, config, &SetMod { keys }),
    };
    report_done(done.map(|said| crate::say!("{said}")))
}

/// An action as `banda keys` prints it: its id, its keys, mine marked
/// `*`, its scope, its title and its owner.
fn line_of(action: &banda_keys::Listed) -> String {
    let keys: Vec<String> = action
        .keys
        .iter()
        .map(|key| format!("{}{}", key.key, if key.mine { "*" } else { "" }))
        .collect();
    let scope = action
        .scope
        .as_deref()
        .map_or_else(String::new, |scope| format!(" [{scope}]"));
    format!(
        "{}\t{}{scope}\t{}\t{}",
        action.id,
        keys.join(", "),
        action.title,
        action.owner
    )
}

/// A change's refusal, said as a check's problems are.
fn report_done(done: Result<(), Vec<banda_look::Problem>>) -> ExitCode {
    report(done.err().unwrap_or_default())
}

/// A check's problems on stderr, as a compiler says them: exit 1 when
/// there are any, and nothing said when all is well.
fn report(problems: Vec<banda_look::Problem>) -> ExitCode {
    for problem in &problems {
        eprintln!("{problem}");
    }
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `banda look`: no engine, no runtime, only files and Hyprland's socket.
fn look(what: Option<LookCommand>, follow: bool) -> ExitCode {
    use banda_look::Hyprland;
    let places = match look_places() {
        Ok(places) => places,
        Err(failure) => return failure.exit(),
    };
    let mut out = std::io::stdout().lock();
    // A reader that went away is not an error: the window closed.
    let mut print =
        |value: serde_json::Value| writeln!(out, "{value}").and_then(|()| out.flush()).is_ok();
    match what {
        None if follow => {
            // Each settings file's schema goes where the files' `#:schema`
            // lines point, as the engine writes them as it starts.
            let schemas = places.config.join("schemas");
            if let Err(error) = apps::SETTINGS.export(&schemas) {
                said::aside(format_args!("{}: {error}", schemas.display()));
            }
            // The modules' files come with the look: the window reads the
            // browser's and the agents', and shows what is wrong in each.
            banda_look::follow(
                &places,
                Hyprland::from_env(),
                &apps::SETTINGS.also(),
                &apps::SETTINGS.manifests(),
                |look| print(json!(look)),
            );
            ExitCode::SUCCESS
        }
        None => {
            let hyprland = Hyprland::from_env();
            let windows = || hyprland.as_ref().and_then(|h| h.windows().ok());
            print(json!(apps::SETTINGS.look_with(&places, &windows).look));
            ExitCode::SUCCESS
        }
        Some(LookCommand::Themes) => {
            for theme in banda_look::themes(&places) {
                if !print(json!(theme)) {
                    break;
                }
            }
            ExitCode::SUCCESS
        }
        Some(LookCommand::Check { files }) => report(apps::SETTINGS.check(&places, &files)),
    }
}

/// Whether `refusal` says the method called is a stream, which `banda
/// call` then hears.
fn is_stream(refusal: &banda_kernel::Refusal) -> bool {
    refusal.code == banda_kernel::Code::Invalid
        && refusal.wants == Some(banda_kernel::Wants::Stream)
}
