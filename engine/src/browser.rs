//! `banda browser`: makes this machine ready for a browser's sandbox, with
//! sudo on the Person's terminal: its Agents' Chromium (ADR 0132), or, with
//! `--window`, Banda's own window. What each needs is the browser module's
//! to say; this only asks it, and refuses an Agent's pass.

use crate::places::Places;
use crate::{Failure, client};
use banda_browser::{chromium, window};
use banda_kernel::Refusal;
use clap::Subcommand;
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum BrowserCommand {
    /// Makes this machine ready for its Agents to browse: fetches Banda's
    /// browser for them, a Chromium with no window, and, where the system
    /// keeps Chromium's sandbox from it (Ubuntu), allows it with sudo. Run
    /// it once, in a terminal; without it the browser is fetched on an
    /// Agent's first call.
    Setup {
        /// Instead, lets Banda's own window have Chromium's sandbox where
        /// the system keeps it from it (Ubuntu), with sudo: the window's
        /// AppImage. Then quit Banda and open it again.
        #[arg(long, value_name = "APPIMAGE")]
        window: Option<PathBuf>,
        /// Changes nothing: prints as JSON whether that is `needed`, with
        /// its line, or `taken`, or `none` where there is nothing to run
        /// here.
        #[arg(long, requires = "window")]
        check: bool,
    },
}

/// Runs `banda browser <what>`.
pub async fn browser(places: &Places, what: BrowserCommand) -> Result<(), Failure> {
    match what {
        BrowserCommand::Setup {
            window: Some(image),
            check,
        } => window_setup(&image, check),
        BrowserCommand::Setup { window: None, .. } => browser_setup(places).await,
    }
}

/// Refuses a `banda browser setup`, `command`, under an Agent's pass: it
/// asks for sudo, and is the Person's to run, as it `does` what is theirs.
fn persons_setup(does: &str, command: &str) -> Result<(), Failure> {
    if client::Pass::from_env()?.is_some() {
        return Err(Failure::Refused(Refusal::forbidden(format!(
            "Only your Person {does}: give them `{command}` to run in a terminal.",
        ))));
    }
    Ok(())
}

/// `banda browser setup --window`, for the window of the AppImage `image`.
fn window_setup(image: &Path, check: bool) -> Result<(), Failure> {
    let apparmor = chromium::AppArmor::default();
    if check {
        let step = window::step(&apparmor, image);
        let step =
            serde_json::to_string(&step).map_err(|error| Failure::Broken(error.to_string()))?;
        crate::say!("{step}");
        return Ok(());
    }
    persons_setup(
        "lets Banda's window have its sandbox",
        &window::command(image),
    )?;
    window::setup(&apparmor, image, |line| eprintln!("{line}")).map_err(Failure::Broken)?;
    crate::say!("Banda's window may use Chromium's sandbox: quit Banda and open it again.");
    Ok(())
}

/// `banda browser setup`.
async fn browser_setup(places: &Places) -> Result<(), Failure> {
    persons_setup(
        "makes this machine ready for its Agents to browse",
        "banda browser setup",
    )?;
    let chromium = chromium::Chromium::of(&places.data);
    let program = (chromium.setup(|line| eprintln!("{line}")).await).map_err(Failure::Broken)?;
    crate::say!("Banda's browser for Agents is ready: {}", program.display());
    Ok(())
}
