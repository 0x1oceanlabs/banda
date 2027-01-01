//! The CLIs that speak ACP themselves. Each has one launch and one
//! display name, shared by setup and the list of Accounts.

use super::{Cli, Harness};
use crate::kinds::{ANTIGRAVITY, GOOSE, GROK, OPENCODE, Row};

pub(super) struct Native {
    pub row: &'static Row,
    pub name: &'static str,
    short: &'static str,
    minimum: Option<&'static str>,
    args: &'static [&'static str],
}

pub(super) const NATIVE: [Native; 4] = [
    Native {
        row: &ANTIGRAVITY,
        name: "Antigravity CLI (Gemini)",
        short: "Antigravity",
        minimum: Some("1.5.0"),
        args: &["acp"],
    },
    Native {
        row: &GROK,
        name: "Grok Build",
        short: "Grok",
        minimum: None,
        args: &["--no-auto-update", "agent", "stdio"],
    },
    Native {
        row: &OPENCODE,
        name: "OpenCode",
        short: "OpenCode",
        minimum: None,
        args: &["acp"],
    },
    Native {
        row: &GOOSE,
        name: "Goose",
        short: "Goose",
        minimum: None,
        args: &["acp"],
    },
];

impl Native {
    pub(super) fn entry(&self) -> Harness {
        let program = self.row.program;
        Harness {
            cli: Some(Cli {
                program: program.to_owned(),
                variable: String::new(),
                minimum: self.minimum.map(str::to_owned),
            }),
            ..super::file::built_in(
                self.row.id,
                self.name,
                self.short,
                program,
                self.args.iter().map(|s| s.to_string()).collect(),
            )
        }
    }
}
