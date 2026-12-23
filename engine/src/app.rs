//! `banda app`: the Apps installed on this machine from a folder, which a
//! Person's Agent writes (ADR 0126, decision 5), or from a git repository
//! (ADR 0148, decision 1). `new` writes a folder to
//! start from and `check` reads one, with no engine; `install --mcp`
//! writes the folder of an MCP server's App, then installs it (decision 6). The rest are each
//! one call to the engine's apps module, under whoever calls: an Agent's
//! pass installs from its own Project's folder. stdout holds only the
//! result, as JSON.

use crate::Failure;
use crate::client::Client;
use crate::places::Places;
use banda_kernel::{CommandId, Refusal};
use clap::Subcommand;
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum AppCommand {
    /// Writes a new App named ID in the folder ID here: one table, one
    /// command and one call, whole as it is, to change into your own.
    New {
        /// Its id: lowercase letters, as `clients`.
        id: String,
    },
    /// Reads the App in FOLDER and says what is wrong in it, by file: its
    /// app.toml, methods.json and migrations, each step tried as a
    /// Project would run it. It installs nothing and runs none of its
    /// code.
    Check {
        /// The App's folder; where this runs when left out.
        #[arg(default_value = ".")]
        folder: PathBuf,
    },
    /// Installs the App in FROM on this machine, or installs it again
    /// after a change: checks its app.toml, methods.json, migrations and
    /// entry, says what is wrong in them, copies the folder into Banda's
    /// data and adds it to the running engine. It runs at once, in every
    /// Project; `off` names those where its tables did not come up to
    /// date, with why. FROM is a folder here, or a git repository's
    /// address, which the machine's git fetches at one commit.
    Install {
        /// The App's folder, where this runs when left out; or a git
        /// repository's address: a URL, as
        /// `https://github.com/owner/name`, or `user@host:path`.
        #[arg(default_value = ".")]
        from: String,
        /// Of a repository, the branch, tag or commit to take; what it
        /// calls HEAD when left out. With it, FROM is a repository, one
        /// in a folder here too.
        #[arg(long, value_name = "REV")]
        rev: Option<String>,
        /// Of a repository, the App's folder in it, from its root; the
        /// root when left out.
        #[arg(long, value_name = "FOLDER")]
        folder: Option<String>,
        /// What the App asks its Person for, as `server=https://…`; once
        /// for each. An App installed again keeps what it was given.
        #[arg(long = "set", value_name = "NAME=VALUE")]
        settings: Vec<String>,
        /// Installs an MCP server as the App ID, its tools every Agent's
        /// on this machine as `ID_<tool>`: writes the folder ID here, an
        /// app.toml alone, and installs it. The server's command follows
        /// `--`, as `--mcp notes -- npx -y some-notes-server`; it starts
        /// in the App's own folder, so a file it names here is written
        /// whole. Its command is kept as written, in the folder's
        /// app.toml: give it no key there.
        #[arg(long, value_name = "ID", conflicts_with_all = ["rev", "folder", "settings"])]
        mcp: Option<String>,
        /// With `--mcp`, the program that is the server, and its args.
        #[arg(last = true, value_name = "COMMAND", requires = "mcp")]
        server: Vec<String>,
    },
    /// Gives the installed App ID another value for its setting NAME.
    /// VALUE left out, it is read from stdin, so a key stays out of the
    /// shell's history.
    Set {
        /// Its id, as `clients`.
        id: String,
        /// The setting's name in its app.toml, as `server`.
        name: String,
        #[arg(allow_hyphen_values = true)]
        value: Option<String>,
    },
    /// Fetches again the git repository the App ID was installed from,
    /// and installs what is there now. Nothing updates by itself.
    Update {
        /// Its id, as `clients`.
        id: String,
        /// A setting the newer App asks for, as `token=…`; once for each.
        #[arg(long = "set", value_name = "NAME=VALUE")]
        settings: Vec<String>,
    },
    /// Lists the Apps installed from a folder, one JSON object per line:
    /// each with its version, where it came from, and whether the engine
    /// serves that version.
    List,
    /// Removes an installed App. What it kept in each Project stays.
    Remove {
        /// Its id, as `clients`.
        id: String,
    },
}

/// `banda app`: what is written or read here, with no engine, or one call
/// to the apps module, and its answer.
pub async fn app(places: &Places, what: AppCommand) -> Result<(), Failure> {
    match what {
        AppCommand::New { id } => {
            let folder = std::path::absolute(&id).map_err(Failure::broken)?;
            banda_apps::new::write(&folder, &id).map_err(Failure::Refused)?;
            crate::say!("{}", json!({ "folder": folder }));
        }
        AppCommand::Check { folder } => {
            let app = banda_apps::folder::Folder::check(&folder).map_err(Failure::Refused)?;
            let tools: Vec<_> = app.tools().into_iter().map(|tool| tool.name).collect();
            let read = json!({
                "id": app.id,
                "version": app.version,
                "tools": tools,
                "events": app.events,
                "steps": app.migrations.len(),
            });
            crate::say!("{read}");
        }
        AppCommand::Install {
            from,
            rev,
            folder,
            settings,
            mcp,
            server,
        } => {
            let given = given(settings)?;
            let written = mcp.map(|id| wrote(&from, &id, &server)).transpose()?;
            let mut install = if let Some(written) = &written {
                json!({ "folder": written })
            } else if banda_apps::is_address(&from) || rev.is_some() || folder.is_some() {
                json!({ "git": from, "rev": rev, "folder": folder })
            } else {
                json!({ "folder": std::path::absolute(&from).map_err(Failure::broken)? })
            };
            install["settings"] = given;
            let installed = call(places, "apps.install", install).await;
            if let (Err(_), Some(written)) = (&installed, &written) {
                // What was written for this install goes with it, so the
                // next try starts as this one did; but it stays where the
                // engine may have installed it all the same.
                let listed = call(places, "apps.installed", json!({})).await;
                let kept = |apps: &Value| {
                    let mut apps = apps.as_array().into_iter().flatten();
                    apps.any(|app| {
                        app["from"].as_str().map(PathBuf::from).as_ref() == Some(written)
                    })
                };
                if listed.is_ok_and(|apps| !kept(&apps)) {
                    let _ = std::fs::remove_dir_all(written);
                }
            }
            crate::say!("{}", installed?);
        }
        AppCommand::Set { id, name, value } => {
            let value = match value {
                Some(value) => value,
                None => std::io::read_to_string(std::io::stdin()).map_err(Failure::broken)?,
            };
            let set = json!({ "id": id, "name": name, "value": value });
            crate::say!("{}", call(places, "apps.set", set).await?);
        }
        AppCommand::Update { id, settings } => {
            // The same repository, branch and folder, installed again.
            let listed = call(places, "apps.installed", json!({})).await?;
            let mut apps = listed.as_array().into_iter().flatten();
            let Some(app) = apps.find(|app| app["id"] == id.as_str()) else {
                return Err(Failure::Refused(Refusal::not_found(format!(
                    "No App named {id} is installed on this machine."
                ))));
            };
            if app["git"].is_null() {
                return Err(Failure::Refused(Refusal::invalid(format!(
                    "{id} was installed from the folder {}: install it again from there.",
                    app["from"].as_str().unwrap_or_default()
                ))));
            }
            let again = json!({
                "git": app["git"]["address"],
                "rev": app["git"]["rev"],
                "folder": app["from"],
                "settings": given(settings)?,
            });
            let installed = call(places, "apps.install", again).await?;
            crate::say!("{installed}");
        }
        AppCommand::List => {
            let listed = call(places, "apps.installed", json!({})).await?;
            for app in listed.as_array().into_iter().flatten() {
                crate::say!("{app}");
            }
        }
        AppCommand::Remove { id } => {
            call(places, "apps.remove", json!({ "id": id })).await?;
        }
    }
    Ok(())
}

/// Writes the App `id` that is the MCP server `server` starts, in the
/// folder `id` here, and says where. FROM is no part of it.
fn wrote(from: &str, id: &str, server: &[String]) -> Result<PathBuf, Failure> {
    let invalid = |message: String| Failure::Refused(Refusal::invalid(message));
    let Some((command, args)) = server.split_first() else {
        return Err(invalid(format!(
            "Name the server's command after --, as --mcp {id} -- npx -y some-server."
        )));
    };
    if from != "." {
        return Err(invalid(format!(
            "--mcp {id} writes the App's folder itself, {id} here: leave {from} out."
        )));
    }
    let here = std::env::current_dir().map_err(Failure::broken)?;
    let folder = here.join(id);
    if banda_apps::folder::is_id(id) && folder.exists() {
        return Err(Failure::Refused(Refusal::conflict(format!(
            "{} is there already: change its app.toml and install it with `banda app install {id}`, or remove it first.",
            folder.display()
        ))));
    }
    // The server starts in the App's own folder, not here: what names a
    // file here is said whole.
    let whole = |word: &String| match std::path::absolute(word) {
        Ok(path) if word.contains(std::path::is_separator) && path.exists() => {
            path.to_string_lossy().into_owned()
        }
        _ => word.clone(),
    };
    let args: Vec<_> = args.iter().map(whole).collect();
    banda_apps::new::server(&folder, id, &whole(command), &args).map_err(Failure::Refused)?;
    Ok(folder)
}

/// What `--set name=value` gave, once for each, by name.
fn given(settings: Vec<String>) -> Result<Value, Failure> {
    let mut given = serde_json::Map::new();
    for setting in settings {
        let Some((name, value)) = setting.split_once('=') else {
            return Err(Failure::Refused(Refusal::invalid(format!(
                "--set {setting}: a setting is given as name=value."
            ))));
        };
        given.insert(name.to_owned(), value.into());
    }
    Ok(given.into())
}

/// One call to the engine's apps module, under whoever calls.
async fn call(places: &Places, method: &str, params: Value) -> Result<Value, Failure> {
    let mut client = Client::connect(places).await?;
    client.call(method, None, CommandId::new(), params).await
}
