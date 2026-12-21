//! Which Panes show each terminal, and the terminal that none shows any
//! more stops (P1-8 of the refactoring plan; ADR 0106, decision 4). The
//! workspaces say where each Pane stands in each device's arrangement on
//! this machine (`pane.shown`, `pane.left`); a terminal's Pane names its
//! terminal in its args. So the terminal keeps, by the arrangement's
//! device and the Pane, the terminal each Pane shows, and stops one as
//! the last Pane that showed it leaves or shows another. Two Panes on
//! one shell, on two devices, keep it while either stands (#2447).
//!
//! A terminal no Pane ever showed, as one opened from the CLI, is never
//! stopped here. A Pane that stood before this was kept, and so is no
//! row, stops its terminal as it leaves, when no row names that terminal:
//! as the window stopped it before.
//!
//! What it heard is written with its reaction, once (`Listener::once`):
//! a fact the engine did not get to before a restart is heard after it,
//! and one it did is not heard twice. A terminal to stop is written in
//! the same change, and its row goes only once it was stopped: a shell
//! the holder hands the next engine (ADR 0175) is stopped there, when
//! the engine restarted between the two.

use banda_kernel::{DeviceId, Error, Listener, ProjectId};
use serde::Deserialize;
use serde_json::Value;

use crate::TerminalId;

/// The listener's name, as `app.toml` declares what it hears.
pub(crate) const HEARD: &str = "panes";

/// The kind of a terminal's Pane.
const PANE: &str = "terminal.terminal";

/// The table, one row for each Pane that shows a terminal.
pub(crate) const MIGRATION: &str = "CREATE TABLE terminal_shown (
    device TEXT NOT NULL,
    pane TEXT NOT NULL,
    terminal TEXT NOT NULL,
    PRIMARY KEY (device, pane)
)";

/// The terminals no Pane shows any more, each until it was stopped.
pub(crate) const STOPPING: &str = "CREATE TABLE terminal_stopping (
    terminal TEXT PRIMARY KEY
)";

/// What the workspaces say of a Pane: whose arrangement, which Pane, and
/// what it shows. `machine` is another machine's, whose arrangement it
/// is, as its key proved it (ADR 0182).
#[derive(Deserialize)]
struct Stood {
    #[serde(default)]
    machine: Option<DeviceId>,
    device: Option<DeviceId>,
    pane: String,
    project: ProjectId,
    kind: String,
    #[serde(default)]
    args: Value,
}

impl Stood {
    /// The row's key: `here` for this machine's own window, as the
    /// workspaces keep it; another machine's devices under that machine,
    /// so a machine lets go only of its own holders (ADR 0182, decision 4).
    fn device(&self) -> String {
        let device = (self.device).map_or_else(|| "here".to_owned(), |device| device.to_string());
        match self.machine {
            Some(machine) => format!("{machine}/{device}"),
            None => device,
        }
    }

    /// The terminal its args name.
    fn terminal(&self) -> Option<TerminalId> {
        TerminalId::deserialize(self.args.get("terminal")?).ok()
    }
}

/// Follows where the Panes stand for the Project of `heard`, and hands
/// `stop` each terminal no Pane shows any more, until the Project closes.
pub(crate) async fn follow(mut heard: Listener, stop: impl Fn(ProjectId, TerminalId)) {
    if let Some(project) = heard.project() {
        stopped(&project, &stop).await;
    }
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "the terminals stopped hearing where the Panes stand");
                return;
            }
        };
        let Some(here) = heard.project().map(|project| project.id()) else {
            return;
        };
        let Ok(stood) = serde_json::from_value::<Stood>(event.payload.clone()) else {
            continue;
        };
        // Another Project's Pane, or none of a terminal: nothing here.
        if stood.project != here || stood.kind != PANE {
            continue;
        }
        let named = stood.terminal();
        let now = named.filter(|_| event.kind != "pane.left");
        match heard
            .once(&event, move |tx| moved(tx, &stood, now, named))
            .await
        {
            Ok(Some(true)) => {
                let Some(project) = heard.project() else {
                    return;
                };
                stopped(&project, &stop).await;
            }
            Ok(_) => {}
            Err(error) => {
                tracing::warn!(%error, "a Pane's place was not kept for its terminal");
                return;
            }
        }
    }
}

/// Hands `stop` each terminal of `project` written to stop, then lets go
/// of their rows.
async fn stopped(project: &banda_kernel::ModuleProject, stop: &impl Fn(ProjectId, TerminalId)) {
    let read = project.read(|sql| {
        let mut rows = sql.prepare("SELECT terminal FROM terminal_stopping")?;
        let listed = rows.query_map([], |row| row.get::<_, String>(0))?;
        Ok(listed.collect::<Result<Vec<_>, _>>()?)
    });
    let listed = match read.await {
        Ok(listed) if listed.is_empty() => return,
        Ok(listed) => listed,
        Err(error) => {
            tracing::warn!(%error, "the terminals to stop were not read");
            return;
        }
    };
    for terminal in listed.iter().filter_map(|text| text.parse().ok()) {
        stop(project.id(), terminal);
    }
    let done = project.write(move |tx| {
        let sql = tx.sql();
        for terminal in &listed {
            sql.execute(
                "DELETE FROM terminal_stopping WHERE terminal = ?1",
                [terminal],
            )?;
        }
        Ok(())
    });
    if let Err(error) = done.await {
        tracing::warn!(%error, "the terminals stopped were not let go of");
    }
}

/// Keeps what the Pane of `stood` shows `now`, none once it left,
/// and writes the terminal no Pane shows after it to stop, if one does:
/// whether one does.
fn moved(
    tx: &mut banda_kernel::Tx<'_>,
    stood: &Stood,
    now: Option<TerminalId>,
    named: Option<TerminalId>,
) -> Result<bool, Error> {
    let sql = tx.sql();
    let device = stood.device();
    let before: Option<String> = rusqlite::OptionalExtension::optional(sql.query_row(
        "SELECT terminal FROM terminal_shown WHERE device = ?1 AND pane = ?2",
        [&device, &stood.pane],
        |row| row.get(0),
    ))?;
    let before = before.and_then(|text| text.parse::<TerminalId>().ok());
    match now {
        Some(terminal) => sql.execute(
            "INSERT INTO terminal_shown (device, pane, terminal) VALUES (?1, ?2, ?3)
             ON CONFLICT (device, pane) DO UPDATE SET terminal = ?3",
            [&device, &stood.pane, &terminal.to_string()],
        )?,
        None => sql.execute(
            "DELETE FROM terminal_shown WHERE device = ?1 AND pane = ?2",
            [&device, &stood.pane],
        )?,
    };
    // What it showed: as kept, or, for a Pane that stood before this was
    // kept, as it says it as it leaves.
    let showed = before.or(if now.is_none() { named } else { None });
    let Some(showed) = showed.filter(|showed| Some(*showed) != now) else {
        return Ok(false);
    };
    let still: i64 = sql.query_row(
        "SELECT count(*) FROM terminal_shown WHERE terminal = ?1",
        [showed.to_string()],
        |row| row.get(0),
    )?;
    if still > 0 {
        return Ok(false);
    }
    sql.execute(
        "INSERT OR IGNORE INTO terminal_stopping (terminal) VALUES (?1)",
        [showed.to_string()],
    )?;
    Ok(true)
}
