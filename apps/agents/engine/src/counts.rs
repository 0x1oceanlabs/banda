//! Who works and who waits for their Person on this machine, as the bar
//! counts them (ADR 0035): worked out here for a bar with no window, the
//! macOS menu bar and Omarchy's shell plugin, which read it from `banda
//! status` (ADR 0086, decision 4). It takes the window's rule as it is, a
//! Thread's mark (`markOf` in the agents Pane), where it stands (`standOf`
//! in the window's `status.ts`, which counts one that woke from Later by
//! itself) and the bar's tally, which leaves out what is put away, asleep
//! or archived (`tally` in the sidebar). `apps/agents/counted.json` holds
//! the cases both are to give: this module's tests read it, and so does
//! the window's (`counted.test.ts` in the agents Pane).
//! Pure: the caller brings the lists and the time.

use crate::model::{ListedThread, ThreadId};
use crate::rules::later::asleep;
use crate::rules::title::{one_line, start};
use crate::standing::{Calls, Stand, Stands, stands, woke_at};
use banda_kernel::ProjectId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a Thread counts as: at work, or waiting for its Person, and for
/// what. The words are the Mark's, but `working`, as the bar counts its
/// `running`, and `woke`, which has no Mark of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum CountedAs {
    /// A turn runs.
    Working,
    /// A Question waits for its answer.
    Asking,
    /// Its latest turn failed, or Banda stopped while it ran, and its
    /// Person has not seen it.
    Failed,
    /// Its latest turn ended well, and its Person has not seen it.
    Done,
    /// It woke from Later by itself, its Person has not seen it wake, and
    /// nothing else calls them: it only waits.
    Woke,
    /// A step of its Plan waits for its Person, who saw it, and
    /// `agents.toml` keeps such a Task theirs (ADR 0163, decision 6): it
    /// stays in Your turn, and calls no one.
    Held,
    /// Its Agent waits on a fact Banda watches for it, a pull request or
    /// another Task's turn, and nothing calls its Person (ADR 0168): it
    /// is in no count, and calls no one.
    WaitsOn,
}

impl CountedAs {
    /// Whether it waits for its Person: all but work, and what waits on
    /// a fact and not on them.
    pub fn waits(self) -> bool {
        !matches!(self, CountedAs::Working | CountedAs::WaitsOn)
    }
}

/// What `thread` counts as at `now`, or nothing: it rests, or its Person
/// put it away, asleep under a Later or archived, which the bar leaves out.
/// What it asks, its work and its latest turn come before a wake, as the
/// window's `standOf` has them: where it stands is said in `standing.rs`.
pub fn counted(thread: &ListedThread, now: i64, holds: bool) -> Option<CountedAs> {
    match stands(thread, now, holds) {
        Stands {
            stand: Stand::Working,
            ..
        } => Some(CountedAs::Working),
        Stands {
            stand: Stand::WaitsOn,
            ..
        } => Some(CountedAs::WaitsOn),
        Stands { calls, .. } => calls.map(|calls| match calls {
            Calls::Asking => CountedAs::Asking,
            Calls::Failed => CountedAs::Failed,
            Calls::Done => CountedAs::Done,
            Calls::Woke => CountedAs::Woke,
            Calls::Held => CountedAs::Held,
        }),
    }
}

/// What a Task with no title yet is called.
pub const UNTITLED: &str = "New Task";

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
    pub state: CountedAs,
    /// What it tells its Person as it calls them: the Question it asks,
    /// or why it failed, on one line and no longer than a notice shows.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls: Option<String>,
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
                let Some(state) = counted(thread, now, holds) else {
                    continue;
                };
                // One that woke changed as it woke, as the sidebar has it.
                let changed = thread.thread.updated_at;
                let since = match (state, &thread.latest) {
                    (CountedAs::Working, Some(latest)) => latest.began,
                    (CountedAs::WaitsOn, _) => thread.waits.first().map_or(changed, |on| on.since),
                    _ => woke_at(thread, now).map_or(changed, |woke| woke.max(changed)),
                };
                let row = CountedThread {
                    thread: thread.thread.id,
                    title: shown_title(thread).to_owned(),
                    project,
                    project_name: name.to_owned(),
                    state,
                    calls: match state {
                        // Its first line with words: an Agent may ask in
                        // more, with a picture under them. Markdown's
                        // marks stay: the Pane's `headline` takes them out.
                        CountedAs::Asking => thread.asking.first().and_then(|asks| {
                            asks.title.lines().find(|line| !line.trim().is_empty())
                        }),
                        CountedAs::Failed => {
                            (thread.latest.as_ref()).and_then(|latest| latest.reason.as_deref())
                        }
                        CountedAs::Held => waits(thread),
                        // What it waits on, as its row says it.
                        CountedAs::WaitsOn => thread.waits.first().map(|on| on.label.as_str()),
                        _ => None,
                    }
                    .map(|words| start(&one_line(words), CALLS))
                    .filter(|words| !words.is_empty()),
                };
                let place = match state {
                    CountedAs::Working => 1,
                    CountedAs::WaitsOn => 2,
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
            let one = |state| u32::from(row.state == state);
            counts.working += one(CountedAs::Working);
            counts.waiting += u32::from(row.state.waits());
            counts.asking += one(CountedAs::Asking) + one(CountedAs::Failed);
            counts.failed += one(CountedAs::Failed);
            counts.done += one(CountedAs::Done);
            counts.waits_on += one(CountedAs::WaitsOn);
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
pub const KINDS: [&str; 24] = [
    "thread.started",
    "message.posted",
    "turn.started",
    "turn.ended",
    "thread.rewound",
    "thread.deleted",
    "thread.renamed",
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TurnState;
    use crate::model::{
        Archived, Fact, Later, LatestTurn, ThreadSummary, TurnId, Wake, Woke, WokeSeen,
    };
    use banda_kernel::AgentId;
    use serde_json::json;

    /// `apps/agents/counted.json`: what each Thread counts as, which the
    /// window's rule gives too.
    #[derive(Deserialize)]
    struct Cases {
        now: i64,
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    struct Case {
        case: String,
        thread: ListedThread,
        counted: Option<CountedAs>,
    }

    #[test]
    fn each_thread_counts_as_the_shared_cases_say() {
        let Cases { now, cases } =
            serde_json::from_str(include_str!("../../counted.json")).unwrap();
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

    fn thread(title: &str, updated_at: i64) -> ListedThread {
        ListedThread {
            thread: ThreadSummary {
                id: ThreadId::new(),
                harness: "fake".into(),
                title: title.into(),
                updated_at,
                was: None,
                copy: None,
                plan: Vec::new(),
            },
            agent: AgentId::new(),
            parent: None,
            latest: None,
            asking: Vec::new(),
            message: None,
            waits: Vec::new(),
            later: None,
            seen: None,
            archived: None,
            now: Default::default(),
            changed_lines: None,
            subagents: None,
            crew: None,
            crew_ended: None,
            stands: None,
        }
    }

    fn turn(thread: ListedThread, state: TurnState, began: i64) -> ListedThread {
        let latest = LatestTurn {
            turn: TurnId::new(),
            state,
            began,
            reason: None,
            note: None,
            failure: None,
            into_wait: false,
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
                archived: Some(Archived { at: 100 }),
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
            .map(|row| (row.title.as_str(), row.project_name.as_str(), row.state))
            .collect();
        assert_eq!(
            rows,
            [
                ("New Task", "banda", CountedAs::Failed),
                ("Fix the bar", "banda", CountedAs::Done),
                ("Earlier work", "No Project", CountedAs::Working),
                ("Port the menu", "banda", CountedAs::Working),
            ]
        );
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
                state: CountedAs::Asking,
                calls: None,
            }],
        };
        assert_eq!(
            json!(counts),
            json!({
                "working": 0, "waiting": 1, "asking": 1, "failed": 0, "done": 0, "waits_on": 0,
                "threads": [{
                    "thread": thread, "title": "Fix the bar", "project": project,
                    "project_name": "banda", "state": "asking",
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
            .map(|row| (row.title.as_str(), row.state, row.calls.as_deref()))
            .collect();
        assert_eq!(
            rows,
            [
                ("Done", CountedAs::Done, None),
                ("At work", CountedAs::Working, None),
                ("Earlier wait", CountedAs::WaitsOn, Some("#7")),
                ("Later wait", CountedAs::WaitsOn, Some("#7")),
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
        assert_eq!(counted(&planned, 20, true), Some(CountedAs::Done));
        let working = turn(planned.clone(), TurnState::Running, 15);
        assert_eq!(counted(&working, 20, true), Some(CountedAs::Working));
        // Seen, it is held, or rests where the file says not to hold it.
        let seen = ListedThread {
            seen: planned.latest.as_ref().map(|latest| latest.turn),
            ..planned
        };
        assert_eq!(counted(&seen, 20, true), Some(CountedAs::Held));
        assert_eq!(counted(&seen, 20, false), None);
        // Not held, it waits on what it waits on (ADR 0168, decision 1).
        let mut waiting = seen.clone();
        waiting.waits = vec![crate::model::WaitsOn {
            source: "pulls".into(),
            subject: "https://github.com/o/r/pull/7".into(),
            label: "#7".into(),
            since: 15,
        }];
        assert_eq!(counted(&waiting, 20, false), Some(CountedAs::WaitsOn));
        assert_eq!(counted(&waiting, 20, true), Some(CountedAs::Held));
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
        assert_eq!(counted(&moved, 20, true), None);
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
        assert_eq!(counted(&woke, 1_000, true), Some(CountedAs::Woke));
        assert_eq!(counted(&woke, 899, true), None, "asleep still");
        assert_eq!(counted(&seen, 1_000, true), None, "its Person saw it wake");
        assert_eq!(counted(&woken, 1_000, true), None, "its Person woke it");
        assert_eq!(counted(&sleeps, 1_000, true), None);
        assert_eq!(
            counted(&sleeps, 2_000, true),
            Some(CountedAs::Woke),
            "its time came"
        );
        let running = turn(woke.clone(), TurnState::Running, 950);
        assert_eq!(counted(&running, 1_000, true), Some(CountedAs::Working));

        let threads = [woke, seen, woken, sleeps, done];
        let projects = [ProjectThreads {
            project: ProjectId::new(),
            name: "banda",
            threads: &threads,
        }];
        let counts = AgentCounts::of(projects, 1_000, true);
        let rows: Vec<_> = (counts.threads.iter())
            .map(|row| (row.title.as_str(), row.state))
            .collect();
        assert_eq!(
            rows,
            [("Done", CountedAs::Done), ("Woke", CountedAs::Woke)],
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
        assert_eq!(json!(CountedAs::Woke), json!("woke"));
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
}
