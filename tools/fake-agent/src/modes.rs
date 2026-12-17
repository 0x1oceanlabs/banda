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

/// The modes as its mode option offers them, each with its line.
pub(crate) fn options() -> Vec<SessionConfigSelectOption> {
    (super::select(&MODES).into_iter().zip(LINES))
        .map(|(mode, line)| mode.description(line.to_string()))
        .collect()
}
