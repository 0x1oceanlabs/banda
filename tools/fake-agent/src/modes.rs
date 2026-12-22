//! `modes`: the Agent's modes, as Claude Code's are: each its id, its
//! name and its line, the one it plans in among them.

use agent_client_protocol::schema::v1::SessionConfigSelectOption;

/// Each mode's id and name.
pub(crate) const MODES: [(&str, &str); 5] = [
    ("default", "Manual"),
    ("acceptEdits", "Accept edits"),
    ("plan", "Plan"),
    ("auto", "Auto"),
    ("bypassPermissions", "Bypass permissions"),
];

/// Each mode's line, as Claude Code words it.
const LINES: [&str; 5] = [
    "Always ask before making changes",
    "Automatically accept all file edits",
    "Claude can analyze but not modify files or execute commands",
    "Claude handles permission decisions",
    "Accepts all permissions",
];

/// Modes Banda does not know, as Gemini's, with `FAKE_AGENT_OTHER_MODES`
/// set.
const OTHER: [(&str, &str); 3] = [
    ("default", "Default"),
    ("autoEdit", "Auto edit"),
    ("yolo", "YOLO"),
];

/// Its modes' ids and names: Gemini's with `FAKE_AGENT_OTHER_MODES` set.
pub(crate) fn ids() -> &'static [(&'static str, &'static str)] {
    match std::env::var_os("FAKE_AGENT_OTHER_MODES") {
        Some(_) => &OTHER,
        None => &MODES,
    }
}

/// The modes as its mode option offers them, each with its line where it
/// has one.
pub(crate) fn options() -> Vec<SessionConfigSelectOption> {
    let modes = super::select(ids());
    if modes.len() != LINES.len() {
        return modes;
    }
    (modes.into_iter().zip(LINES))
        .map(|(mode, line)| mode.description(line.to_string()))
        .collect()
}

/// Whether it offers its small model: with `FAKE_AGENT_MINI` set, or where
/// the CLI it runs, `FAKE_AGENT_CLI`, had the word `mini` in it at the first
/// look, as an updated one brings a model and a process keeps those it had.
pub(crate) fn mini() -> bool {
    static MINI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MINI.get_or_init(|| {
        let cli = std::env::var_os("FAKE_AGENT_CLI").map(std::fs::read_to_string);
        std::env::var_os("FAKE_AGENT_MINI").is_some()
            || cli.is_some_and(|text| text.is_ok_and(|text| text.contains("mini")))
    })
}
