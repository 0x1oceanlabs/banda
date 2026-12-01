//! The usage summary `day` (ADR 0039, decision 6): once a day, the day
//! before, counted from the events Banda already keeps, from a list. The
//! Threads started by Harness and the Turns come from every Project's log,
//! as numbers only, through the kernel's tally; the Panes opened by kind
//! and the workspaces from this machine's own log; how many Projects there
//! are from the kernel. Nothing else is read, and no code to count
//! anything is spread through Banda.
//!
//! A day is in UTC, so what goes says no time of day: it is stamped with
//! its day's midnight, not with when it went. Only a day that usage was
//! on for the whole of is counted, and one in which nothing was counted
//! makes no event.

use crate::exception::{Banda, TOKEN};
use banda_kernel::{DeviceId, Error, Event, EventFilter, ModuleProject, Refusal, Tally};
use banda_workspaces::model::{Arrangement, PaneId, panes};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The name the module's `app.toml` declares the facts it counts by
/// (`[needs.listens.day]`): the Threads started and the Turns, of the part
/// that keeps them. It hears none of them: the kernel tallies them.
const COUNTED: &str = "day";

/// The most changes of the workspaces the day's count reads back through
/// for what a device had before the day. A device whose last change is
/// further back is counted from an empty arrangement, as one new that day
/// is: what it showed already counts as opened at its first `opened`.
const BACK: usize = 2_000;

/// A day, in ms.
pub(crate) const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// What one day counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// The Threads started, by Harness: `unknown` for one that names none.
    pub threads: BTreeMap<String, u64>,
    pub turns: u64,
    /// The Panes opened, by kind, `<part>.<pane>`.
    pub panes: BTreeMap<String, u64>,
    /// How many Projects and workspaces there are.
    pub projects: u64,
    pub workspaces: u64,
}

impl Counts {
    /// Whether the day saw anything done.
    pub fn any(&self) -> bool {
        !self.threads.is_empty() || self.turns > 0 || !self.panes.is_empty()
    }
}

/// The UTC day `ms` falls in, in days since the epoch.
pub(crate) fn day_of(ms: i64) -> i64 {
    ms.div_euclid(DAY_MS)
}

/// The day `day`, in days since the epoch, as `2026-11-03`.
pub fn date(day: i64) -> String {
    banda_kernel::utc_date(day * DAY_MS)
}

/// The system's language and the country in it, as `ru_UA`, from the
/// Person's own settings; none when the system says only `C`.
pub fn locale() -> Option<String> {
    locale_of(&sys_locale::get_locale()?)
}

fn locale_of(said: &str) -> Option<String> {
    // `ru-UA`, `ru_UA.UTF-8` or `sr-Latn-RS`: the language and the country.
    let said = said.split(['.', '@']).next()?;
    let parts: Vec<&str> = said.split(['-', '_']).collect();
    let language = parts
        .first()
        .filter(|l| l.len() >= 2 && l.chars().all(|c| c.is_ascii_alphabetic()))?;
    let country = parts[1..]
        .iter()
        .find(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic()));
    Some(match country {
        Some(country) => format!("{}_{}", language.to_lowercase(), country.to_uppercase()),
        None => language.to_lowercase(),
    })
}

/// Counts the day `day`, in days since the epoch.
pub(crate) async fn count(project: &ModuleProject, day: i64) -> Result<Counts, Error> {
    let (from, to) = (day * DAY_MS, (day + 1) * DAY_MS);
    // Whose facts they are, the module's manifest says: the kernel counts
    // those it declares and no others.
    let counted = (project.hears(COUNTED)?.module)
        .ok_or_else(|| Refusal::invalid("The day's count names the part it counts."))?;
    let tally = |kind: &str, by: Option<&str>| Tally {
        module: counted.clone(),
        kind: kind.to_owned(),
        by: by.map(str::to_owned),
        from,
        to,
    };
    let mut threads = project
        .tally(tally("thread.started", Some("harness")))
        .await?
        .unwrap_or_default();
    if let Some(none) = threads.remove("") {
        *threads.entry("unknown".to_owned()).or_default() += none;
    }
    let turns = project
        .tally(tally("turn.started", None))
        .await?
        .unwrap_or_default();
    let projects = project.projects().await.unwrap_or_default() as u64;
    let (panes, workspaces) = arranged(project, from, to).await?;
    Ok(Counts {
        threads,
        turns: turns.values().sum(),
        panes,
        projects,
        workspaces,
    })
}

/// An arrangement as a change of the workspaces says it whole, and the
/// device whose it is: none, this machine's own window's.
#[derive(Deserialize)]
pub(crate) struct Whole {
    workspaces: Arrangement,
    #[serde(default)]
    device: Option<DeviceId>,
}

/// From this machine's log, the Panes opened in `from..to`, by kind, and
/// how many workspaces hold a Pane at `to`. Each change of the workspaces
/// says the whole arrangement of its device after it, but a Pane's args,
/// so a Pane opened is one an `opened` arrangement has that the one its
/// device had before did not. One an Agent opened on every device that
/// shows its Task is one Pane, as it has one ID. The workspaces are those
/// of the devices that arranged that day, so a device removed, whose
/// changes stopped, is counted no more.
async fn arranged(
    project: &ModuleProject,
    from: i64,
    to: i64,
) -> Result<(BTreeMap<String, u64>, u64), Error> {
    let filter = EventFilter {
        module: Some("workspaces".to_owned()),
        ..EventFilter::default()
    };
    let whole = |event: &Event| serde_json::from_value::<Whole>(event.payload.clone()).ok();
    let (start, end) = (
        project.position_at(from).await?,
        project.position_at(to).await?,
    );
    let span = usize::try_from(end - start).unwrap_or_default();
    let events = project.events_after(start, filter.clone(), span).await?;
    let changes: Vec<(String, Whole)> = (events.iter())
        .filter_map(|event| Some((event.kind.clone(), whole(event)?)))
        .collect();
    // What each device that arranged that day had before it; on a day
    // none did, the last arrangement there was.
    let mut before: Vec<Whole> = Vec::new();
    let has = |before: &[Whole], device| before.iter().any(|whole| whole.device == device);
    let lacks = |before: &[Whole]| {
        before.is_empty()
            || changes
                .iter()
                .any(|(_, change)| !has(before, change.device))
    };
    let mut at = start + 1;
    for _ in 0..BACK {
        if !lacks(&before) {
            break;
        }
        let Some(event) = project.event_before(at, filter.clone()).await? else {
            break;
        };
        at = event.seq;
        if let Some(found) = whole(&event).filter(|found| !has(&before, found.device)) {
            before.push(found);
        }
    }
    Ok(opened(&before, &changes))
}

/// The Panes opened by kind over `changes`, each `(kind, arrangement)`,
/// after the arrangements `before`, one for each device, and how many
/// workspaces hold a Pane after the last of each device that changed; with
/// no change, in those `before`.
pub(crate) fn opened(
    before: &[Whole],
    changes: &[(String, Whole)],
) -> (BTreeMap<String, u64>, u64) {
    let ids =
        |whole: &Whole| -> BTreeSet<PaneId> { panes(&whole.workspaces).map(|p| p.id).collect() };
    let mut last: BTreeMap<Option<DeviceId>, &Whole> =
        before.iter().map(|whole| (whole.device, whole)).collect();
    let mut counted = BTreeMap::new();
    // The Panes counted: one shown on two devices is opened once.
    let mut once = BTreeSet::new();
    for (kind, whole) in changes {
        let shown = last
            .insert(whole.device, whole)
            .map(ids)
            .unwrap_or_default();
        if kind == "opened" {
            for pane in panes(&whole.workspaces).filter(|p| !shown.contains(&p.id)) {
                if once.insert(pane.id) {
                    *counted.entry(pane.shows.kind.clone()).or_default() += 1;
                }
            }
        }
    }
    // The empty workspace at the bottom is no workspace.
    let held = |whole: &Whole| {
        let held = whole.workspaces.iter().filter(|w| !w.columns.is_empty());
        held.count() as u64
    };
    // What the walk back found of a device that changed nothing that day
    // is no count of it: it may be gone.
    let arranges = |device: &Option<DeviceId>| {
        changes.is_empty() || changes.iter().any(|(_, whole)| whole.device == *device)
    };
    let last = last.iter().filter(|(device, _)| arranges(device));
    (counted, last.map(|(_, whole)| held(whole)).sum())
}

/// The day `day`'s counts as `day`, sent with the random `id`.
pub fn day(day: i64, counts: &Counts, locale: Option<&str>, id: &str, banda: &Banda) -> Value {
    let date = date(day);
    let country = locale
        .and_then(|l| l.split_once('_'))
        .map(|(_, country)| country);
    json!({
        "api_key": TOKEN,
        "event": "day",
        "distinct_id": id,
        // Its day's midnight: when it went says nothing.
        "timestamp": format!("{date}T00:00:00Z"),
        "properties": {
            "$process_person_profile": false,
            "$geoip_disable": true,
            "day": date,
            "version": banda.version,
            "commit": banda.built.map(|(commit, _)| commit),
            "date": banda.built.map(|(_, date)| date),
            "channel": banda.channel,
            "os": banda.os,
            "locale": locale,
            "country": country,
            "threads": counts.threads,
            "turns": counts.turns,
            "panes": counts.panes,
            "projects": counts.projects,
            "workspaces": counts.workspaces,
        },
    })
}

/// What `day` is about, in a few words, for "Sent by Banda".
pub fn about(day: i64, counts: &Counts) -> String {
    let threads: u64 = counts.threads.values().sum();
    let panes: u64 = counts.panes.values().sum();
    format!(
        "{} · {threads} Tasks, {} Turns, {panes} Panes",
        date(day),
        counts.turns
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_its_utc_date() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(day_of(1_793_750_400_000)), "2026-11-04");
        assert_eq!(date(day_of(1_793_750_399_999)), "2026-11-03");
        assert_eq!(date(day_of(951_782_400_000)), "2000-02-29");
    }

    #[test]
    fn the_locale_is_the_language_and_the_country() {
        assert_eq!(locale_of("ru-UA").as_deref(), Some("ru_UA"));
        assert_eq!(locale_of("en_US.UTF-8").as_deref(), Some("en_US"));
        assert_eq!(locale_of("sr-Latn-RS").as_deref(), Some("sr_RS"));
        assert_eq!(locale_of("de").as_deref(), Some("de"));
        assert_eq!(locale_of("C"), None);
    }

    const UUID: &str = "00000000-0000-4000-8000-000000000000";

    fn arrangement(panes: &[(&str, &str)]) -> Whole {
        let panes: Vec<Value> = panes
            .iter()
            .map(|(id, kind)| {
                let id = format!("00000000-0000-4000-8000-00000000000{id}");
                let project = UUID;
                json!({ "id": id, "kind": kind, "project": project, "args": {} })
            })
            .collect();
        let whole = json!({ "workspaces": [
            { "id": UUID.replace('0', "1"), "columns": [{ "id": UUID, "panes": panes }] },
            { "id": UUID.replace('0', "2"), "columns": [] },
        ] });
        serde_json::from_value(whole).unwrap()
    }

    #[test]
    fn a_pane_opened_is_one_the_arrangement_did_not_have() {
        let before = arrangement(&[("1", "agents.task")]);
        let changes = [
            (
                "opened".to_owned(),
                arrangement(&[("1", "agents.task"), ("2", "terminal.terminal")]),
            ),
            // Moved: no Pane opened.
            (
                "moved".to_owned(),
                arrangement(&[("2", "terminal.terminal"), ("1", "agents.task")]),
            ),
            (
                "closed".to_owned(),
                arrangement(&[("2", "terminal.terminal")]),
            ),
            (
                "opened".to_owned(),
                arrangement(&[("2", "terminal.terminal"), ("3", "agents.task")]),
            ),
        ];
        let (panes, workspaces) = opened(&[before], &changes);
        assert_eq!(
            panes,
            [
                ("agents.task".to_owned(), 1),
                ("terminal.terminal".to_owned(), 1)
            ]
            .into()
        );
        // The empty workspace at the bottom is no workspace.
        assert_eq!(workspaces, 1);
        assert_eq!(opened(&[], &[]), (BTreeMap::new(), 0));
    }

    #[test]
    fn a_pane_opened_is_counted_in_its_devices_arrangement() {
        let tab = DeviceId::new();
        let of = |device, panes: &[(&str, &str)]| Whole {
            device,
            ..arrangement(panes)
        };
        let before = [of(None, &[("1", "agents.task")])];
        let opened_ = |whole| ("opened".to_owned(), whole);
        let changes = [
            // A device new here opens its first Pane: one, not the
            // window's too.
            opened_(of(Some(tab), &[("2", "git.diff")])),
            // The window opens one beside the one it had: one, though the
            // change before it was another device's.
            opened_(of(None, &[("1", "agents.task"), ("3", "git.diff")])),
            opened_(of(Some(tab), &[("2", "git.diff"), ("4", "agents.task")])),
            // What an Agent opened shows on both under one ID: one.
            opened_(of(
                None,
                &[("1", "agents.task"), ("3", "git.diff"), ("5", "files.file")],
            )),
            opened_(of(
                Some(tab),
                &[("2", "git.diff"), ("4", "agents.task"), ("5", "files.file")],
            )),
        ];
        let (panes, workspaces) = opened(&before, &changes);
        let counted = [
            ("agents.task".to_owned(), 1),
            ("files.file".to_owned(), 1),
            ("git.diff".to_owned(), 2),
        ];
        assert_eq!(panes, counted.into());
        // One workspace with a Pane on each device.
        assert_eq!(workspaces, 2);
    }

    #[test]
    fn a_device_whose_changes_stopped_is_counted_no_more() {
        let (tab, gone) = (DeviceId::new(), DeviceId::new());
        let of = |device, panes: &[(&str, &str)]| Whole {
            device: Some(device),
            ..arrangement(panes)
        };
        // The walk back for the tab's arrangement passed a removed
        // device's last one.
        let before = [of(gone, &[("1", "agents.task")]), of(tab, &[])];
        let changes = [("opened".to_owned(), of(tab, &[("2", "git.diff")]))];
        let (panes, workspaces) = opened(&before, &changes);
        assert_eq!(panes, [("git.diff".to_owned(), 1)].into());
        assert_eq!(workspaces, 1);
        // A day no device arranged counts the last arrangement there was.
        assert_eq!(opened(&before[..1], &[]).1, 1);
    }

    #[test]
    fn a_day_goes_as_numbers_stamped_with_its_midnight() {
        let banda = Banda {
            version: "0.2.0".to_owned(),
            built: Some(("4f1c2d3e5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d", "2026-11-03")),
            channel: "stable",
            os: "linux",
        };
        let counts = Counts {
            threads: [("claude".to_owned(), 4)].into(),
            turns: 31,
            panes: [("agents.task".to_owned(), 6)].into(),
            projects: 2,
            workspaces: 3,
        };
        let day_ = day_of(1_793_750_400_000) - 1;
        let sent = day(day_, &counts, Some("ru_UA"), "7c2e", &banda);
        assert_eq!(sent["event"], "day");
        assert_eq!(sent["distinct_id"], "7c2e");
        assert_eq!(sent["timestamp"], "2026-11-03T00:00:00Z");
        assert_eq!(
            sent["properties"],
            json!({
                "$process_person_profile": false, "$geoip_disable": true,
                "day": "2026-11-03", "version": "0.2.0", "channel": "stable", "os": "linux",
                "commit": "4f1c2d3e5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d", "date": "2026-11-03",
                "locale": "ru_UA", "country": "UA", "threads": { "claude": 4 }, "turns": 31,
                "panes": { "agents.task": 6 }, "projects": 2, "workspaces": 3,
            })
        );
        assert_eq!(
            about(day_, &counts),
            "2026-11-03 · 4 Tasks, 31 Turns, 6 Panes"
        );
    }
}
