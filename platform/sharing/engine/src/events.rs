//! Every event Banda sends, and every field of each (ADR 0039, decision
//! 6), declared once: the window's "See exactly what is sent" shows an
//! example of each as the engine makes it, and `docs/sharing.md` is
//! written from here by a test, which fails while a field goes without
//! its meaning. So neither can drift from what goes. What Banda asks of the
//! network besides is on that page too, by hand ([`NETWORK`]).

use crate::exception::{self, Banda};
use crate::issue;
use crate::usage::{self, Counts};
use banda_problems::Issue;
use banda_problems::model::{Frame, Problem, Source};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// The ID an example goes with: the Person's is random, and made only as
/// sharing turns on.
const AN_ID: &str = "<a random ID>";

/// An example of each event, exactly as it goes.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "sharing/")]
pub struct Examples {
    #[ts(type = "unknown")]
    pub exception: Value,
    #[ts(type = "unknown")]
    pub day: Value,
    #[ts(type = "unknown")]
    pub issue: Value,
}

/// The three events as `banda` would send them, `locale` in `day`, and its
/// Panes of the kinds `panes`, which the engine names from its Apps.
pub fn examples(banda: &Banda, locale: Option<&str>, panes: &[String]) -> Examples {
    let problem = Problem {
        fingerprint: "3124d1bf35ad".to_owned(),
        source: Source::Page,
        kind: "TypeError".to_owned(),
        message: "Cannot read properties of undefined (reading 'tabs')".to_owned(),
        frames: vec![Frame {
            file: "client/web/src/browser/Tabs.tsx".to_owned(),
            function: "Tabs".to_owned(),
            line: Some(41),
        }],
        version: banda.version.clone(),
        first: 0,
        last: 0,
        times: 1,
    };
    let counts = Counts {
        threads: [("claude".to_owned(), 4), ("codex".to_owned(), 1)].into(),
        turns: 31,
        panes: panes.iter().cloned().zip([6, 3]).collect(),
        projects: 2,
        workspaces: 3,
    };
    // 2026-11-03.
    let day = 20_760;
    let handed = Issue {
        fingerprint: String::new(),
        title: "banda call takes the params of another method and says nothing".to_owned(),
        body: "What was wanted: … What I met: … What would help: …\n\nDrafted by an Agent in Banda 0.2.0, linux".to_owned(),
        comment_on: None,
    };
    Examples {
        exception: exception::exception(&problem, AN_ID, banda),
        day: usage::day(day, &counts, locale, AN_ID, banda),
        issue: issue::issue(&handed, "<a random ID of its own>", banda),
    }
}

/// What every event carries, beside its own properties.
const ALL: &[(&str, &str)] = &[
    (
        "api_key",
        "Banda's PostHog project's token. It is public: with it anyone can send, no one can read.",
    ),
    ("event", "The event's name."),
    (
        "distinct_id",
        "The random ID, made when sharing turns on and erased when it all turns off. It is not you.",
    ),
    (
        "properties.$process_person_profile",
        "Always `false`: PostHog keeps no profile of a person.",
    ),
    (
        "properties.$geoip_disable",
        "Always `true`: PostHog derives no place from the address.",
    ),
    ("properties.version", "Banda's version."),
    (
        "properties.commit",
        "The commit of Banda's source that version was built from.",
    ),
    ("properties.date", "That commit's date."),
    ("properties.channel", "`stable` or `dev`."),
    ("properties.os", "`linux`, `macos` or `windows`."),
];

/// An event: its name, when it goes, and its own fields, each with its
/// meaning.
struct Declared {
    name: &'static str,
    when: &'static str,
    own: &'static [(&'static str, &'static str)],
}

const EVENTS: &[Declared] = &[
    Declared {
        name: "$exception",
        when: "While **Send problem reports** is on: a Problem, once per fingerprint, version and day.",
        own: &[
            (
                "properties.$exception_fingerprint",
                "What tells this Problem from another, from its kind, message and frames.",
            ),
            (
                "properties.$exception_list",
                "What broke: its type, its message with paths and addresses taken out, and its frames, as Banda's own files and lines.",
            ),
            (
                "properties.source",
                "Which part of Banda broke: `page`, `main`, `engine` or `crash`.",
            ),
        ],
    },
    Declared {
        name: "day",
        when: "While **Send usage counts** is on: once a day, the UTC day before, if it was on all that day and something was counted.",
        own: &[
            (
                "timestamp",
                "That day's midnight, UTC: when it went says no time of day.",
            ),
            ("properties.day", "The day it counts."),
            (
                "properties.locale",
                "The system's language and the country in it, from your settings.",
            ),
            ("properties.country", "The country in the locale."),
            (
                "properties.threads",
                "The Tasks started that day, by Agent.",
            ),
            ("properties.turns", "The Turns started that day."),
            ("properties.panes", "The Panes opened that day, by kind."),
            ("properties.projects", "How many Projects there are."),
            ("properties.workspaces", "How many workspaces hold a Pane."),
        ],
    },
    Declared {
        name: "issue",
        when: "When you press **Send** on an issue your Agent drafted and there is no `gh` signed in to file it on GitHub: it goes to Banda's team instead, whatever is on, with a random ID of its own (ADR 0172).",
        own: &[
            ("properties.title", "The issue's title, as you sent it."),
            ("properties.body", "The issue's text, as you sent it."),
            (
                "properties.fingerprint",
                "The Problem it is about, or empty for an issue about none.",
            ),
            (
                "properties.comment_on",
                "The issue on GitHub it adds to, or `null` for a new one.",
            ),
        ],
    },
];

/// What Banda asks of the network by itself, whatever Sharing says: the
/// page's two tables of it, written by hand from what a published Banda was
/// seen to ask (#5224) and from the code. No check holds them: whoever adds
/// such a request adds its row there.
const NETWORK: &str = include_str!("network.md");

/// `value` with each object's keys in order, as the doc shows it however
/// serde_json was built.
fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let map = keys.into_iter().map(|key| (key.clone(), sorted(&map[key])));
            Value::Object(map.collect())
        }
        Value::Array(list) => Value::Array(list.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

/// `docs/sharing.md`: every event and field, from the declarations above
/// and the examples the engine makes, and [`NETWORK`] between.
pub fn doc(panes: &[String]) -> String {
    let banda = Banda {
        version: "0.2.0".to_owned(),
        built: Some(("4f1c2d3e5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d", "2026-11-03")),
        channel: "stable",
        os: "linux",
    };
    let examples = examples(&banda, Some("de_DE"), panes);
    let mut text = String::from(
        "<!-- Written by `cargo test -p banda-sharing` from platform/sharing/engine/src/events.rs and network.md: do not edit. -->\n\n\
         # What Banda sends\n\n\
         Banda reports nothing about you or your work unless you turn it on, in the first run's question or in \
         Settings → Sharing (ADR 0039), or press Send on an issue with no GitHub to file it (ADR 0172). Then \
         it sends these events to PostHog in the US, and no others. Each is kept on your computer first, and \
         Settings → Sharing → \"Sent by Banda\" shows its exact JSON. A Banda run from a checkout, CI and the tests \
         never send, nor a run with `BANDA_SHARING=0`.\n\n\
         What no event holds: a Task's title or words, prompts, answers, paths, addresses, a Project's name, git, \
         the time of day, your IP; but what an issue says, you read and sent.\n\n\
         ",
    );
    text.push_str(NETWORK);
    text.push_str("\n## Every event\n\n| Field | What it is |\n|---|---|\n");
    for (field, meaning) in ALL {
        text.push_str(&format!("| `{field}` | {meaning} |\n"));
    }
    for Declared { name, when, own } in EVENTS {
        let example = match *name {
            "$exception" => &examples.exception,
            "issue" => &examples.issue,
            _ => &examples.day,
        };
        text.push_str(&format!(
            "\n## `{name}`\n\n{when}\n\n| Field | What it is |\n|---|---|\n"
        ));
        for (field, meaning) in *own {
            text.push_str(&format!("| `{field}` | {meaning} |\n"));
        }
        let pretty = serde_json::to_string_pretty(&sorted(example)).unwrap_or_default();
        text.push_str(&format!("\nAn example:\n\n```json\n{pretty}\n```\n"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Every field of `event`, as `parent.child` down to the properties' own.
    fn fields(event: &Value) -> Vec<String> {
        let mut all = Vec::new();
        for (key, value) in event.as_object().into_iter().flatten() {
            match value.as_object() {
                Some(inner) if key == "properties" => {
                    all.extend(inner.keys().map(|inner| format!("properties.{inner}")));
                }
                _ => all.push(key.clone()),
            }
        }
        all
    }

    /// The kinds of Pane the examples show.
    fn panes() -> Vec<String> {
        ["agents.task", "terminal.terminal"]
            .map(str::to_owned)
            .to_vec()
    }

    #[test]
    fn every_field_of_every_event_is_declared() {
        let examples = examples(
            &Banda {
                version: "0.2.0".to_owned(),
                built: Some(("4f1c2d3e5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d", "2026-11-03")),
                channel: "stable",
                os: "linux",
            },
            Some("de_DE"),
            &panes(),
        );
        for Declared { name, own, .. } in EVENTS {
            let example = match *name {
                "$exception" => &examples.exception,
                "issue" => &examples.issue,
                _ => &examples.day,
            };
            assert_eq!(example["event"], *name);
            let sent: BTreeSet<String> = fields(example).into_iter().collect();
            let declared: BTreeSet<String> = (ALL.iter().chain(own.iter()))
                .map(|(field, _)| (*field).to_owned())
                .collect();
            assert_eq!(sent, declared, "{name}'s fields and their meanings differ");
        }
    }

    #[test]
    fn the_doc_lists_every_event() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/sharing.md");
        let text = doc(&panes());
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&path, &text).unwrap();
            panic!(
                "{} was stale: written; review it and run again",
                path.display()
            );
        }
    }
}
