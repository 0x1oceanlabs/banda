//! Who works and who waits for their Person on this machine, as the bar
//! counts them (ADR 0035): worked out here for a bar with no window, the
//! macOS menu bar and Omarchy's shell plugin, which read it from `banda
//! status` (ADR 0086, decision 4). Where a Thread stands is `standing.rs`'s
//! to say (ADR 0169), as it is for the window; this counts those that
//! work and those that are their Person's turn, and leaves out what is
//! put away, asleep or archived. `counted.json` beside this file holds the
//! cases its tests read.
//! Pure: the caller brings the lists and the time.

use crate::agent_pane::TASK_PANE;
use crate::model::{Asking, ListedThread, ThreadId, UNTITLED};
pub use crate::model::{Calls, Stand, Stands};
use crate::rules::later::asleep;
use crate::rules::title::{one_line, plain, start};
use crate::standing::{asked_since, calling, woke_at};
use banda_kernel::{EventFilter, ProjectId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;
use uuid::Uuid;

/// Where `thread` stands at `now`, as `standing.rs` says it, where the bar
/// counts it: its Person's turn, at work, or waiting on a fact. None where
/// it is open, or its Person put it away, asleep under a Later or
/// archived, which the bar leaves out. It reads [`calling`], so a Task
/// that calls its reader for nothing (`Stands::quiet`) is never their turn
/// here, and counts by its work or its wait alone (#4574).
pub fn counted(thread: &ListedThread, now: i64, holds: bool) -> Option<Stands> {
    let stands = calling(thread, now, holds);
    matches!(stands.stand, Stand::Turn | Stand::Working | Stand::WaitsOn).then_some(stands)
}

/// Whether a Task that stands so waits for its Person: their turn, as
/// the bar counts it (#3071).
pub fn for_person(stands: Option<Stands>) -> bool {
    stands.is_some_and(|stands| stands.stand == Stand::Turn && !stands.quiet)
}

/// `thread`'s title as the sidebar shows it: "New Task" while it has none.
pub fn shown_title(thread: &ListedThread) -> &str {
    match thread.thread.title.as_str() {
        "" => UNTITLED,
        title => title,
    }
}

/// What the first step of `thread`'s Plan that waits for its Person says
/// they are to do; none while none waits.
fn waits(thread: &ListedThread) -> Option<&str> {
    crate::plans::waits(&thread.thread.plan).map(|step| step.needs.as_deref().unwrap_or_default())
}

/// The most of a Thread's own words a row carries, in characters: a line
/// of a notice, or of a push on a lock screen.
const CALLS: usize = 240;

/// One Thread the bar counts, as its panel lists it: a row opens it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct CountedThread {
    pub thread: ThreadId,
    /// Its title, "New Thread" while it has none, as the sidebar shows it.
    pub title: String,
    pub project: ProjectId,
    /// Its Project's name, as the sidebar shows it: "No Project" for one
    /// Thread's own (ADR 0046).
    pub project_name: String,
    /// Where it stands, and why when it is its Person's turn.
    pub stands: Stands,
    /// What it tells its Person as it calls them: the Question it asks,
    /// or why it failed, on one line and no longer than a notice shows.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls: Option<String>,
    /// What it asks is to let in a message held from another Project's
    /// Agent (ADR 0166, decision 3): it is said as "Held", as its card
    /// says it.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held_message: bool,
    /// What a row of it, or a tap on its call, opens: its Project and its
    /// Pane, as the page's `pane.pick` takes them.
    #[ts(as = "std::collections::BTreeMap<String, Value>")]
    #[serde(default)]
    pub opens: Value,
    /// The Questions that wait behind the one it calls for: each calls its
    /// Person too, as it is asked (#3760). The row stays one.
    #[serde(skip)]
    #[ts(skip)]
    pub behind: Vec<Behind>,
}

/// A Question that waits behind its Task's first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Behind {
    /// Which it is, and when it was asked, as [`Stands`] says them.
    pub by: Uuid,
    pub since: Option<i64>,
    /// What it asks, and the word it is told in, as [`CountedThread`] has
    /// them of the first.
    pub calls: Option<String>,
    pub call: &'static str,
}

/// The word a Question is told in: "Held" for a message `held` for its
/// Person's yes (ADR 0166).
const fn asks_or_held(held: bool) -> &'static str {
    if held { "Held" } else { "Asks" }
}

/// What `asks` says in a notice, without markdown's marks, which a notice
/// does not draw (#5525): the first line with words, as an Agent may ask
/// in more, with a picture under them. One a click answers may ask to run
/// a command, and its title be that command: it stays as it would run.
fn words(asks: &Asking) -> Option<String> {
    if let Some(held) = &asks.held {
        return brief(&plain::text(held));
    }
    let line = asks.title.lines().find(|line| !line.trim().is_empty())?;
    if asks.choices.is_empty() {
        brief(&plain::text(line))
    } else {
        brief(line)
    }
}

/// `words` on one line and no longer than a notice shows, if they say
/// anything.
fn brief(words: &str) -> Option<String> {
    Some(start(&one_line(words), CALLS)).filter(|words| !words.is_empty())
}

impl CountedThread {
    /// What it calls its Person for, in the word a notice or a push says
    /// it in: "Asks", "Held" for a message held for their yes (ADR 0166),
    /// "Done" or "Failed". None while it calls no one: it works, waits on
    /// a fact, only woke, or a step of its Plan waits (ADR 0163, decision
    /// 6). Read from where it stands for its reader, never from a fold of
    /// its own (#2745).
    pub fn call(&self) -> Option<&'static str> {
        Some(match self.stands.calls? {
            Calls::Asking => asks_or_held(self.held_message),
            Calls::Done => "Done",
            Calls::Failed => "Failed",
            Calls::Woke | Calls::Held => return None,
        })
    }
}

/// Where Task `thread` of `project`, titled `title`, opens, as
/// [`CountedThread::opens`] says it.
fn opens(project: ProjectId, thread: ThreadId, title: &str) -> Value {
    json!({
        "project": project,
        "pane": {
            "kind": TASK_PANE,
            "args": { "thread": thread, "harness": "", "title": title },
        },
    })
}

/// Who works and who waits on this machine: how many of each, and each
/// one. `working`, `waiting`, `asking` and `done` mean what the bar's
/// counts of those names do (ADR 0035; `Count` in the sidebar's
/// settings), so a reader takes the one `[bar] counts` names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct AgentCounts {
    /// Threads at work.
    pub working: u32,
    /// Every Thread that waits for its Person: `asking`, `done`, what
    /// woke from Later by itself, unseen, and what a step of its Plan
    /// holds there.
    pub waiting: u32,
    /// Threads that ask their Person, or failed: they need an answer.
    pub asking: u32,
    /// Of `asking`, those that failed: the bar's count of them is red.
    pub failed: u32,
    /// Threads that finished, and their Person has not seen.
    pub done: u32,
    /// Threads whose Agents wait on a fact, and not on their Person (ADR
    /// 0168): in no other count.
    #[serde(default)]
    pub waits_on: u32,
    /// What waits, the one that waited longest first, as the Inbox's
    /// Your turn goes; then what works, by when it began, so rows do not
    /// move while Agents write (ADR 0098, decision 3); then what waits
    /// on a fact, by when it began to wait.
    pub threads: Vec<CountedThread>,
}

/// One Project's Threads as `agents.tasks` lists them, and the name its
/// rows show.
pub struct ProjectThreads<'a> {
    pub project: ProjectId,
    pub name: &'a str,
    pub threads: &'a [ListedThread],
}

impl AgentCounts {
    /// What `projects`' Threads count as at `now`.
    pub fn of<'a>(
        projects: impl IntoIterator<Item = ProjectThreads<'a>>,
        now: i64,
        holds: bool,
    ) -> AgentCounts {
        let mut rows = Vec::new();
        for ProjectThreads {
            project,
            name,
            threads,
        } in projects
        {
            for thread in threads {
                let Some(stands) = counted(thread, now, holds) else {
                    continue;
                };
                // One that woke changed as it woke, as the sidebar has it.
                let changed = thread.thread.updated_at;
                let since = match (stands.stand, &thread.latest) {
                    (Stand::Working, Some(latest)) => latest.began,
                    (Stand::WaitsOn, _) => thread.waits.first().map_or(changed, |on| on.since),
                    _ => woke_at(thread, now).map_or(changed, |woke| woke.max(changed)),
                };
                let asking = match stands.calls {
                    Some(Calls::Asking) => &thread.asking[..],
                    _ => &[],
                };
                let first = asking.first();
                let row = CountedThread {
                    thread: thread.thread.id,
                    title: shown_title(thread).to_owned(),
                    project,
                    project_name: name.to_owned(),
                    stands,
                    calls: match (stands.stand, stands.calls) {
                        (_, Some(Calls::Asking)) => first.and_then(words),
                        (_, Some(Calls::Failed)) => (thread.latest.as_ref())
                            .and_then(|latest| latest.reason.as_deref())
                            .and_then(brief),
                        (_, Some(Calls::Held)) => waits(thread).and_then(brief),
                        // What it waits on, as its row says it.
                        (Stand::WaitsOn, _) => {
                            (thread.waits.first()).and_then(|on| brief(&on.label))
                        }
                        _ => None,
                    },
                    held_message: first.is_some_and(|asks| asks.held.is_some()),
                    opens: opens(project, thread.thread.id, shown_title(thread)),
                    behind: (asking.iter().skip(1))
                        .map(|asks| Behind {
                            by: asks.item.into(),
                            since: asked_since(thread, asks, now),
                            calls: words(asks),
                            call: asks_or_held(asks.held.is_some()),
                        })
                        .collect(),
                };
                let place = match stands.stand {
                    Stand::Working => 1,
                    Stand::WaitsOn => 2,
                    _ => 0,
                };
                rows.push((place, since, row));
            }
        }
        // Waiting, then working, then what waits on a fact; each the
        // earliest first.
        rows.sort_by(|a, b| {
            (a.0.cmp(&b.0))
                .then(a.1.cmp(&b.1))
                .then(a.2.thread.cmp(&b.2.thread))
        });
        let mut counts = AgentCounts::default();
        for (_, _, row) in rows {
            let Stands { stand, calls, .. } = row.stands;
            let at = |place| u32::from(stand == place);
            let one = |why| u32::from(calls == Some(why));
            counts.working += at(Stand::Working);
            counts.waiting += at(Stand::Turn);
            counts.asking += one(Calls::Asking) + one(Calls::Failed);
            counts.failed += one(Calls::Failed);
            counts.done += one(Calls::Done);
            counts.waits_on += at(Stand::WaitsOn);
            counts.threads.push(row);
        }
        counts
    }
}

/// When the first of `threads` asleep at `now` wakes by its time: the
/// counts may change then with no fact to say so.
pub fn wakes_next<'a>(
    threads: impl IntoIterator<Item = &'a ListedThread>,
    now: i64,
) -> Option<i64> {
    (threads.into_iter())
        .filter_map(|thread| thread.later.as_ref())
        .filter(|later| asleep(later, now))
        .filter_map(|later| later.until)
        .min()
}

/// The facts after which a Thread may count as something else, or its row
/// say something else: a follower reads its Project's list again on them.
pub const KINDS: [&str; 26] = [
    "thread.started",
    "message.posted",
    "turn.started",
    "turn.ended",
    "thread.rewound",
    "thread.deleted",
    "thread.renamed",
    "thread.kind",
    "thread.led",
    "thread.planned",
    // Where it stands, said after what moved it (ADR 0169): a sub-agent
    // that ends moves a Task with no other fact here.
    "thread.stands",
    "question.asked",
    "question.answered",
    "question.closed",
    "thread.later",
    "thread.woke",
    "thread.woke_seen",
    "thread.seen",
    "thread.unseen",
    "thread.archived",
    "thread.unarchived",
    "marks.moved",
    "thread.left",
    "thread.arrived",
    "wait.set",
    "wait.ended",
];

/// The facts of [`KINDS`], as a follower of a Project's log asks for them.
pub fn heard() -> EventFilter {
    EventFilter {
        module: Some("agents".to_owned()),
        subject: None,
        kinds: Some(KINDS.map(str::to_owned).to_vec()),
    }
}

/// The facts after which a list a Person reads may say something else
/// (`calls.inbox`, P4-5b): those of [`KINDS`], and those that change a row
/// the bar does not count by. The window's own list follows them too
/// (`LIST_KINDS`, written from these).
const LISTED: [&str; 13] = [
    "message.steered",
    "message.edited",
    "turn.queued",
    "thread.configured",
    "thread.switched",
    "thread.pinned",
    "subagent.started",
    "subagent.changed",
    "subagent.ended",
    "crew.started",
    "crew.progressed",
    "crew.ended",
    // A row said whole as it changed (P4-5).
    "thread.listed",
];

/// The facts of [`LISTED`] and [`KINDS`], as a follower of a Project's log
/// asks for them.
pub fn listed() -> EventFilter {
    let kinds = KINDS.iter().chain(&LISTED);
    EventFilter {
        module: Some("agents".to_owned()),
        subject: None,
        kinds: Some(kinds.map(|kind| (*kind).to_owned()).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TurnState;
    use crate::model::{
        Archived, Asking, Fact, ItemId, Later, LatestTurn, ThreadSummary, TurnId, Wake, Woke,
        WokeSeen,
    };
    use crate::standing::stands;
    use banda_kernel::AgentId;

    /// `counted.json`: where each Thread stands as the bar counts it.
    #[derive(Deserialize)]
    struct Cases {
        now: i64,
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    struct Case {
        case: String,
        thread: ListedThread,
        counted: Option<Stands>,
    }

    #[test]
    fn each_thread_counts_as_the_shared_cases_say() {
        let Cases { now, cases } = serde_json::from_str(include_str!("counted.json")).unwrap();
        assert!(cases.len() >= 10, "the cases are there");
        for Case {
            case,
            thread,
            counted: expected,
        } in cases
        {
            assert_eq!(counted(&thread, now, true), expected, "{case}");
        }
    }

    const WORKING: Stands = Stands::at(Stand::Working);
    const WAITS_ON: Stands = Stands::at(Stand::WaitsOn);

    /// Its Person's turn, for `why`, since `at`.
    const fn calls(why: Calls, at: i64) -> Stands {
        Stands::turn(why).from(None, Some(at))
    }

    /// `stands` but for what calls, which is each test's own.
    fn plain(stands: Stands) -> Stands {
        Stands { by: None, ..stands }
    }

    /// [`counted`], as [`plain`] has it.
    fn stood(thread: &ListedThread, now: i64, holds: bool) -> Option<Stands> {
        counted(thread, now, holds).map(plain)
    }

    fn thread(title: &str, updated_at: i64) -> ListedThread {
        ListedThread {
            thread: ThreadSummary {
                kind: Default::default(),
                main: false,
                id: ThreadId::new(),
                harness: "fake".into(),
                title: title.into(),
                updated_at,
                was: None,
                copy: None,
                plan: Vec::new(),
            },
            agent: AgentId::new(),
            plan_mode: false,
            parent: None,
            latest: None,
            starting: false,
            asking: Vec::new(),
            message: None,
            waits: Vec::new(),
            later: None,
            seen: None,
            rung: Default::default(),
            unread: 0,
            hears: None,
            place: None,
            of: None,
            archived: None,
            hidden: None,
            pinned: None,
            now: Default::default(),
            changed_lines: None,
            subagents: None,
            crew: None,
            crew_ended: None,
            stands: None,
            can: None,
            manages: None,
        }
    }

    fn turn(thread: ListedThread, state: TurnState, began: i64) -> ListedThread {
        let latest = LatestTurn {
            turn: TurnId::new(),
            state,
            began,
            rested: (state != TurnState::Running).then_some(began + 1),
            reason: None,
            note: None,
            failure: None,
            into_wait: false,
            quiet: false,
        };
        ListedThread {
            latest: Some(latest),
            ..thread
        }
    }

    #[test]
    fn what_waits_comes_first_the_longest_waiting_first_then_what_works_by_when_it_began() {
        let project = ProjectId::new();
        let scratch = ProjectId::new();
        let threads = [
            turn(thread("Port the menu", 50), TurnState::Running, 40),
            turn(thread("Fix the bar", 30), TurnState::Done, 10),
            turn(thread("", 20), TurnState::Failed, 10),
            turn(thread("Stopped", 10), TurnState::Stopped, 5),
            thread("Never ran", 5),
            turn(thread("Earlier work", 60), TurnState::Running, 5),
            // Archived, with nothing new since.
            ListedThread {
                archived: Some(Archived::plain(100)),
                ..turn(thread("Archived", 90), TurnState::Done, 80)
            },
        ];
        let (here, alone) = threads.split_at(5);
        let counts = AgentCounts::of(
            [
                ProjectThreads {
                    project,
                    name: "banda",
                    threads: here,
                },
                ProjectThreads {
                    project: scratch,
                    name: "No Project",
                    threads: alone,
                },
            ],
            1_000,
            true,
        );
        let rows: Vec<_> = (counts.threads.iter())
            .map(|row| {
                (
                    row.title.as_str(),
                    row.project_name.as_str(),
                    plain(row.stands),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("New Task", "banda", calls(Calls::Failed, 11)),
                ("Fix the bar", "banda", calls(Calls::Done, 11)),
                ("Earlier work", "No Project", WORKING),
                ("Port the menu", "banda", WORKING),
            ]
        );
        // Each opens its own Task, in its own Project, by the title it shows.
        for row in &counts.threads {
            assert_eq!(row.opens, opens(row.project, row.thread, &row.title));
        }
        assert_eq!(
            (counts.working, counts.waiting),
            (2, 2),
            "who works, who waits"
        );
        assert_eq!(
            (counts.asking, counts.failed, counts.done),
            (1, 1, 1),
            "a failed one asks its Person too, as the bar's count of that name"
        );
        assert_eq!(counts.threads[0].project, project);
        assert_eq!(counts.threads[2].project, scratch);
        assert_eq!(AgentCounts::of([], 0, true), AgentCounts::default());
    }

    #[test]
    fn a_task_that_asks_to_let_in_a_held_message_says_so() {
        let project = ProjectId::new();
        let asks = |held: Option<&str>| Asking {
            item: ItemId::new(),
            asked: Some(8),
            title: "Let in a message?".to_owned(),
            choices: Vec::new(),
            asker: None,
            side: None,
            held: held.map(str::to_owned),
            ask: false,
        };
        let asking = |held| ListedThread {
            asking: vec![asks(held)],
            ..turn(thread("Site copy", 10), TurnState::Running, 5)
        };
        let threads = [asking(Some("Docs: count the files")), asking(None)];
        let here = ProjectThreads {
            project,
            name: "banda",
            threads: &threads,
        };
        let counts = AgentCounts::of([here], 100, true);
        let [held, own] = &counts.threads[..] else {
            panic!("{counts:?}");
        };
        assert_eq!(held.stands.calls, Some(Calls::Asking));
        assert!(held.held_message);
        assert_eq!(held.calls.as_deref(), Some("Docs: count the files"));
        // A Question of its own is no held message, and says no such word.
        assert!(!own.held_message);
        assert!(json!(own).get("held_message").is_none());
    }

    /// #3760: the row is one, for the Question asked first; those behind it
    /// are told of beside it, all without markdown's marks (#5525).
    #[test]
    fn a_task_says_each_question_that_waits() {
        let asks = |title: &str, at, held: Option<&str>| Asking {
            item: ItemId::new(),
            asked: Some(at),
            title: title.to_owned(),
            choices: Vec::new(),
            asker: None,
            side: None,
            held: held.map(str::to_owned),
            ask: false,
        };
        let asking = vec![
            asks("Which **branch**?", 8, None),
            asks("\n**Where?**\nHere or `there`.", 9, None),
            asks("Let in a message?", 10, Some("Docs: count the `files`")),
        ];
        let behind = |asks: &Asking, calls: &str, call| Behind {
            by: asks.item.into(),
            since: asks.asked,
            calls: Some(calls.to_owned()),
            call,
        };
        let meant = [
            behind(&asking[1], "Where?", "Asks"),
            behind(&asking[2], "Docs: count the files", "Held"),
        ];
        let threads = [ListedThread {
            asking,
            ..turn(thread("Site copy", 10), TurnState::Running, 5)
        }];
        let here = ProjectThreads {
            project: ProjectId::new(),
            name: "banda",
            threads: &threads,
        };
        let counts = AgentCounts::of([here], 100, true);
        assert_eq!((counts.asking, counts.threads.len()), (1, 1));
        assert_eq!(counts.threads[0].calls.as_deref(), Some("Which branch?"));
        assert_eq!(counts.threads[0].behind, meant);
        // A command to allow is said as it would run.
        let command = Asking {
            choices: vec![crate::asks::answer("allow", "Allow", true, false)],
            ..asks("echo `whoami` > out.txt", 8, None)
        };
        assert_eq!(words(&command).as_deref(), Some("echo `whoami` > out.txt"));
        // One that comes back from Later asks each anew.
        let woke = [ListedThread {
            later: Some(Later {
                at: 20,
                by: banda_kernel::Participant::Agent(AgentId::new()),
                until: Some(50),
                someday: false,
                woke: None,
                woke_seen: None,
                news: false,
                resume: None,
            }),
            ..threads[0].clone()
        }];
        let project = ProjectThreads {
            project: ProjectId::new(),
            name: "banda",
            threads: &woke,
        };
        let counts = AgentCounts::of([project], 100, true);
        let since = counts.threads[0].behind.iter().map(|asks| asks.since);
        assert_eq!(counts.threads[0].stands.since, Some(50));
        assert!(since.eq([Some(50); 2]));
        // It is the machine's own, for who tells: a bar draws the row.
        assert!(json!(counts.threads[0]).get("behind").is_none());
    }

    /// A Task that does not ring its reader (`rings.rs`, #3425) calls
    /// them for nothing: what it asks, its turn's end and a step that
    /// waits are not their turn. Its work and its wake still count.
    #[test]
    fn a_task_that_does_not_ring_its_reader_calls_them_for_nothing() {
        let unrung = |thread: ListedThread| ListedThread {
            rung: crate::model::Ring::Unread,
            ..thread
        };
        let done = turn(thread("Done", 10), TurnState::Done, 5);
        assert_eq!(stood(&done, 20, true), Some(calls(Calls::Done, 6)));
        assert_eq!(stood(&unrung(done.clone()), 20, true), None);
        // Their list has it unread all the same, as it ended (#4574).
        let quiet = |stands: Stands| (stands.stand, stands.calls, stands.quiet);
        let listed = stands(&unrung(done.clone()), 20, true);
        assert_eq!(quiet(listed), (Stand::Turn, Some(Calls::Done), true));
        assert!(!for_person(Some(listed)));
        let failed = turn(thread("Failed", 10), TurnState::Failed, 5);
        assert_eq!(stood(&unrung(failed.clone()), 20, true), None);
        let listed = stands(&unrung(failed.clone()), 20, true);
        assert_eq!(quiet(listed), (Stand::Turn, Some(Calls::Failed), true));
        // A wake of theirs by itself calls them before it.
        let woke = Later {
            at: 0,
            by: banda_kernel::Participant::Agent(AgentId::new()),
            until: Some(15),
            someday: false,
            woke: None,
            resume: None,
            woke_seen: None,
            news: false,
        };
        let woke = ListedThread {
            later: Some(woke),
            ..unrung(failed)
        };
        let listed = stands(&woke, 20, true);
        assert_eq!(quiet(listed), (Stand::Turn, Some(Calls::Woke), false));
        let asks = ListedThread {
            asking: vec![Asking {
                item: ItemId::new(),
                asked: Some(8),
                title: "Go on?".to_owned(),
                choices: Vec::new(),
                asker: None,
                side: None,
                held: None,
                ask: true,
            }],
            ..turn(thread("Asks", 10), TurnState::Running, 5)
        };
        assert_eq!(stood(&asks, 20, true), Some(calls(Calls::Asking, 8)));
        assert_eq!(stood(&unrung(asks), 20, true), Some(WORKING));
        let mut planned = done;
        planned.thread.plan = vec![crate::model::TaskStep {
            text: "Amend the ADR".into(),
            state: crate::model::TaskStepState::Waits,
            needs: None,
            at: None,
        }];
        assert_eq!(stood(&unrung(planned), 20, true), None);
        let threads = [unrung(turn(thread("Done", 10), TurnState::Done, 5))];
        let projects = [ProjectThreads {
            project: ProjectId::new(),
            name: "banda",
            threads: &threads,
        }];
        assert_eq!(AgentCounts::of(projects, 20, true), AgentCounts::default());
    }

    #[test]
    fn the_counts_name_their_fields_in_plain_words() {
        let thread = ThreadId::new();
        let project = ProjectId::new();
        let counts = AgentCounts {
            working: 0,
            waiting: 1,
            asking: 1,
            failed: 0,
            done: 0,
            waits_on: 0,
            threads: vec![CountedThread {
                thread,
                title: "Fix the bar".into(),
                project,
                project_name: "banda".into(),
                stands: Stands::turn(Calls::Asking),
                calls: None,
                held_message: false,
                opens: opens(project, thread, "Fix the bar"),
                behind: Vec::new(),
            }],
        };
        assert_eq!(
            json!(counts),
            json!({
                "working": 0, "waiting": 1, "asking": 1, "failed": 0, "done": 0, "waits_on": 0,
                "threads": [{
                    "thread": thread, "title": "Fix the bar", "project": project,
                    "project_name": "banda", "stands": { "stand": "turn", "calls": "asking" },
                    "opens": { "project": project, "pane": {
                        "kind": crate::AGENT_PANES[0].kind,
                        "args": { "thread": thread, "harness": "", "title": "Fix the bar" },
                    } },
                }],
            })
        );
    }

    /// What waits on a fact is in no count, and goes last, by when it
    /// began to wait (ADR 0168).
    #[test]
    fn what_waits_on_a_fact_is_counted_apart_and_listed_last() {
        let waits_on = |title: &str, since| {
            let mut thread = turn(thread(title, 10), TurnState::Done, 5);
            thread.latest.as_mut().unwrap().into_wait = true;
            thread.waits = vec![crate::model::WaitsOn {
                source: "pulls".into(),
                subject: "https://github.com/o/r/pull/7".into(),
                label: "#7".into(),
                since,
                ..Default::default()
            }];
            thread
        };
        let threads = [
            waits_on("Later wait", 40),
            turn(thread("At work", 30), TurnState::Running, 20),
            waits_on("Earlier wait", 15),
            turn(thread("Done", 50), TurnState::Done, 45),
        ];
        let project = ProjectThreads {
            project: ProjectId::new(),
            name: "banda",
            threads: &threads,
        };
        let counts = AgentCounts::of([project], 100, true);
        assert_eq!(
            (counts.working, counts.waiting, counts.done, counts.waits_on),
            (1, 1, 1, 2)
        );
        let rows: Vec<_> = (counts.threads.iter())
            .map(|row| (row.title.as_str(), plain(row.stands), row.calls.as_deref()))
            .collect();
        assert_eq!(
            rows,
            [
                ("Done", calls(Calls::Done, 46), None),
                ("At work", WORKING, None),
                ("Earlier wait", WAITS_ON, Some("#7")),
                ("Later wait", WAITS_ON, Some("#7")),
            ]
        );
    }

    /// A step of its Plan that waits keeps a Task its Person's once they
    /// saw it, where `agents.toml` says so, and calls no one before.
    #[test]
    fn a_seen_thread_whose_plan_waits_stays_its_persons() {
        let waits = crate::model::TaskStep {
            text: "Amend the ADR".into(),
            state: crate::model::TaskStepState::Waits,
            needs: Some("Read #1 and say ok".into()),
            at: None,
        };
        let mut planned = turn(thread("Planned", 10), TurnState::Done, 5);
        planned.thread.plan = vec![waits];
        // Unseen, its turn's end says it; at work, its work.
        assert_eq!(stood(&planned, 20, true), Some(calls(Calls::Done, 6)));
        let working = turn(planned.clone(), TurnState::Running, 15);
        assert_eq!(stood(&working, 20, true), Some(WORKING));
        // Seen, it is held, or rests where the file says not to hold it.
        let seen = ListedThread {
            seen: planned.latest.as_ref().map(|latest| latest.turn),
            ..planned
        };
        assert_eq!(stood(&seen, 20, true), Some(calls(Calls::Held, 6)));
        assert_eq!(stood(&seen, 20, false), None);
        // The turn that takes its Person's answer is on its way (#5322), in
        // a row as the bar reads it, which works its stand out again.
        let row = ListedThread {
            starting: true,
            ..seen.clone()
        };
        let row = serde_json::to_string(&row).unwrap();
        let row: ListedThread = serde_json::from_str(&row).unwrap();
        assert_eq!(stood(&row, 20, true), None);
        // An end they have not seen calls them, whatever they sent on.
        let unseen = ListedThread { seen: None, ..row };
        assert_eq!(stood(&unseen, 20, true), Some(calls(Calls::Done, 6)));
        // Not held, it waits on what it waits on (ADR 0168, decision 1).
        let mut waiting = seen.clone();
        waiting.waits = vec![crate::model::WaitsOn {
            source: "pulls".into(),
            subject: "https://github.com/o/r/pull/7".into(),
            label: "#7".into(),
            since: 15,
            ..Default::default()
        }];
        assert_eq!(stood(&waiting, 20, false), Some(WAITS_ON));
        assert_eq!(stood(&waiting, 20, true), Some(calls(Calls::Held, 6)));
        let project = ProjectId::new();
        let projects = [ProjectThreads {
            project,
            name: "banda",
            threads: std::slice::from_ref(&seen),
        }];
        let counts = AgentCounts::of(projects, 20, true);
        assert_eq!((counts.waiting, counts.asking, counts.done), (1, 0, 0));
        assert_eq!(
            counts.threads[0].calls.as_deref(),
            Some("Read #1 and say ok")
        );
        // A step that waits no more lets it rest.
        let mut moved = seen;
        moved.thread.plan[0].state = crate::model::TaskStepState::Done;
        assert_eq!(stood(&moved, 20, true), None);
    }

    #[test]
    fn a_thread_that_woke_by_itself_unseen_only_waits_from_when_it_woke() {
        let later = |until, woke, woke_seen| Later {
            at: 0,
            by: banda_kernel::Participant::Agent(AgentId::new()),
            until: Some(until),
            someday: false,
            woke,
            resume: None,
            woke_seen,
            news: false,
        };
        let put_off = |thread, later| ListedThread {
            later: Some(later),
            ..thread
        };
        let stopped = turn(thread("Woke", 100), TurnState::Stopped, 50);
        let woke = put_off(stopped, later(900, None, None));
        let seen = put_off(thread("Seen", 100), later(900, None, Some(WokeSeen::Seen)));
        let by_hand = Woke {
            at: 300,
            by: Wake::Woken,
        };
        let woken = put_off(thread("Woken", 100), later(2_000, Some(by_hand), None));
        let sleeps = put_off(thread("Sleeps", 100), later(2_000, None, None));
        let done = turn(thread("Done", 500), TurnState::Done, 400);
        // Put off while it works, it sleeps and works all the same.
        let runs = turn(thread("Runs", 100), TurnState::Running, 50);
        let runs = put_off(runs, later(2_000, None, None));
        let asleep = Stands {
            does: Some(crate::model::Does::Working),
            ..Stands::at(Stand::Later)
        };
        assert_eq!(stands(&runs, 1_000, true), asleep);
        assert_eq!(stands(&sleeps, 1_000, true), Stands::at(Stand::Later));
        assert_eq!(stood(&woke, 1_000, true), Some(calls(Calls::Woke, 900)));
        assert_eq!(stood(&woke, 899, true), None, "asleep still");
        assert_eq!(stood(&seen, 1_000, true), None, "its Person saw it wake");
        assert_eq!(stood(&woken, 1_000, true), None, "its Person woke it");
        assert_eq!(stood(&sleeps, 1_000, true), None);
        assert_eq!(
            stood(&sleeps, 2_000, true),
            Some(calls(Calls::Woke, 2_000)),
            "its time came"
        );
        let running = turn(woke.clone(), TurnState::Running, 950);
        assert_eq!(stood(&running, 1_000, true), Some(WORKING));

        let threads = [woke, seen, woken, sleeps, done];
        let projects = [ProjectThreads {
            project: ProjectId::new(),
            name: "banda",
            threads: &threads,
        }];
        let counts = AgentCounts::of(projects, 1_000, true);
        let rows: Vec<_> = (counts.threads.iter())
            .map(|row| (row.title.as_str(), plain(row.stands)))
            .collect();
        assert_eq!(
            rows,
            [
                ("Done", calls(Calls::Done, 401)),
                ("Woke", calls(Calls::Woke, 900))
            ],
            "it waited from 900, when it woke, not from 100"
        );
        let AgentCounts {
            working,
            waiting,
            asking,
            failed,
            done,
            ..
        } = counts;
        assert_eq!(
            [working, waiting, asking, failed, done],
            [0, 2, 0, 0, 1],
            "in waiting alone"
        );
        assert_eq!(
            json!(calls(Calls::Woke, 900)),
            json!({ "stand": "turn", "calls": "woke", "since": 900 })
        );
    }

    #[test]
    fn a_later_wakes_the_counts_by_its_time_alone() {
        let later = |until: Option<i64>| Later {
            at: 0,
            by: banda_kernel::Participant::Agent(AgentId::new()),
            until,
            someday: until.is_none(),
            woke: None,
            resume: None,
            woke_seen: None,
            news: false,
        };
        let put_off = |until| ListedThread {
            later: Some(later(until)),
            ..thread("Later", 0)
        };
        let threads = [put_off(Some(2_000)), put_off(Some(1_500)), put_off(None)];
        assert_eq!(wakes_next(&threads, 1_000), Some(1_500));
        assert_eq!(wakes_next(&threads, 1_600), Some(2_000));
        assert_eq!(wakes_next(&threads, 2_000), None, "all awake by then");
    }

    #[test]
    fn the_facts_a_follower_reads_again_on_are_the_modules_own() {
        for kind in KINDS {
            let said = serde_json::from_value::<Fact>(json!({ "kind": kind, "payload": {} }));
            let words = said
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default();
            assert!(!words.contains("unknown variant"), "{kind}: {words}");
        }
        let unknown = serde_json::from_value::<Fact>(json!({ "kind": "no.such", "payload": {} }));
        assert!(unknown.unwrap_err().to_string().contains("unknown variant"));
        // A reply that grows changes no count, and is read again on none.
        assert!(!KINDS.contains(&"reply.grew"));
    }

    /// Where a Task stands when the bar counts nothing of it.
    #[test]
    fn a_task_the_bar_leaves_out_still_stands_somewhere() {
        let open = thread("Open", 100);
        assert_eq!(stands(&open, 1_000, true).stand, Stand::Open);
        let done = turn(thread("Seen", 100), TurnState::Done, 50);
        assert_eq!(stands(&done, 1_000, true).calls, Some(Calls::Done));
        let seen = ListedThread {
            seen: done.latest.as_ref().map(|latest| latest.turn),
            ..done
        };
        assert_eq!(stands(&seen, 1_000, true).stand, Stand::Open);
        let stopped = turn(thread("Stopped", 100), TurnState::Stopped, 50);
        assert_eq!(stands(&stopped, 1_000, true).stand, Stand::Open);
    }

    /// What a Task's call is, said here and not in the engine's pusher
    /// (#2745).
    #[test]
    fn a_call_says_what_it_is_from_where_the_task_stands() {
        let row = |stands, held_message| CountedThread {
            thread: ThreadId::new(),
            title: "Deploy docs".to_owned(),
            project: ProjectId::new(),
            project_name: "banda".to_owned(),
            stands,
            calls: None,
            held_message,
            opens: Value::Null,
            behind: Vec::new(),
        };
        let said = |stands, held| row(stands, held).call();
        assert_eq!(said(Stands::turn(Calls::Asking), false), Some("Asks"));
        assert_eq!(said(Stands::turn(Calls::Asking), true), Some("Held"));
        assert_eq!(said(Stands::turn(Calls::Done), false), Some("Done"));
        assert_eq!(said(Stands::turn(Calls::Failed), false), Some("Failed"));
        // Only woke, or a step of its Plan waits: it calls no one.
        assert_eq!(said(Stands::turn(Calls::Woke), false), None);
        assert_eq!(said(Stands::turn(Calls::Held), false), None);
        assert_eq!(said(Stands::at(Stand::Working), false), None);
    }

    /// Writes the facts a list follows beside the generated types, as
    /// ts-rs writes them: the window's own list and the phone's follow
    /// what wakes a Person's inbox, so a row the inbox says never lags
    /// one the Watch read (P4-5b).
    #[test]
    fn export_the_list_kinds() {
        let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") else {
            return;
        };
        let file = std::path::Path::new(&dir).join("agents/LIST_KINDS.ts");
        let kinds = serde_json::to_string(&listed().kinds).unwrap();
        let text = format!(
            "// Written by apps/agents/engine/src/counts.rs. Do not edit this file manually.\n\n\
             /** The facts a list of Threads follows (P4-5b). */\n\
             export const LIST_KINDS = {kinds} as const\n"
        );
        if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
        }
    }
}
