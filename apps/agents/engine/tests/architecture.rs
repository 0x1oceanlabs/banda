//! ACP is the first Harness adapter, not the module's language: its words
//! stop in `acp.rs` (docs/architecture.md, "Harnesses"). And Agents talk
//! through one door, `talk.rs` (ADR 0166).

#[path = "../../../../kernel/tests/cut/mod.rs"]
mod cut;

use std::path::{Path, PathBuf};

/// Every Rust file of the engine's code, with what it says.
fn code() -> Vec<(PathBuf, String)> {
    rust_in("src")
}

/// Every Rust file in the engine's `folder`, with what it says.
fn rust_in(folder: &str) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            if path.extension().is_none_or(|kind| kind != "rs") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            found.push((path, code));
        }
    }
    found
}

#[test]
fn only_the_acp_adapter_names_the_protocol() {
    for (path, code) in code() {
        if path.file_name().is_some_and(|name| name == "acp.rs")
            || path
                .parent()
                .is_some_and(|folder| folder.ends_with("src/acp"))
        {
            continue;
        }
        assert!(
            !code.contains("agent_client_protocol"),
            "{} names the ACP crate; only acp.rs and acp/ speak ACP",
            path.display()
        );
    }
}

/// The tests through the kernel's interface are a file for each subject,
/// `tests/agents/<subject>.rs`, and what more than one uses is in
/// `main.rs` or a helper's file beside it (#2924). They were one file of
/// over 31,000 lines, where every PR met and no Agent read it whole. One that
/// passes this is cut by what it tests: there is no list of longer ones.
#[test]
fn no_file_of_the_tests_grows_past_what_one_reads() {
    const LONG: usize = 3000;
    for (path, code) in rust_in("tests") {
        let lines = code.lines().count();
        assert!(
            lines <= LONG,
            "{} has {lines} lines, over {LONG}: give a subject of its tests a file of its own in tests/agents/",
            path.display()
        );
    }
}

/// What an Agent's ask, tell and wait, and the answer back, are made of:
/// what sends over the road to another Project, what starts a wait on a
/// Task, and the rules of who may write with what they read. Only
/// `talk.rs` puts them together, so a new way to talk, as to a Task of
/// another machine, is a branch in one place. Neither a call by its
/// module nor an import of the name passes. Only the wait itself may
/// register a watch after keeping the request (ADR 0212).
#[test]
fn agents_talk_through_one_door() {
    const INSIDE: [(&str, &str); 7] = [
        ("elsewhere", "write_to"),
        ("waits", "watch"),
        ("elsewhere", "answer"),
        ("elsewhere", "waiting"),
        ("waits", "on_task"),
        ("to_thread", "may_write"),
        ("to_thread", "may_tell"),
    ];
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let register = ("elsewhere", "register");
    for (path, code) in code() {
        let imports: Vec<&str> = code
            .split(';')
            .filter_map(|statement| statement.rsplit_once("\nuse ").map(|(_, names)| names))
            .collect();
        for (module, name) in INSIDE.into_iter().chain([register]) {
            let door = if (module, name) == register {
                "waits/remote.rs"
            } else {
                "talk.rs"
            };
            if path == src.join(door) {
                continue;
            }
            assert!(
                !code.contains(&format!("{module}::{name}(")),
                "{} calls {module}::{name}; only {door} does",
                path.display()
            );
            let named = |names: &&str| {
                names.contains(module)
                    && names
                        .split(|c: char| !c.is_alphanumeric() && c != '_')
                        .any(|word| word == name)
            };
            assert!(
                !imports.iter().any(named),
                "{} imports {module}::{name}; only {door} does",
                path.display()
            );
        }
    }
}

/// Each Person's own marks of a Task have one writer (#3205, #3425):
/// `marks.rs`, the only file whose code writes `agents_views`, pins and
/// all, and which `laters.rs` writes a Later through; but that a deleted
/// Task's go with it, in the store's one delete of a Task. And the columns of
/// `agents_threads` that kept them for one Person before are named no
/// more: only the migration that left them and `marks.rs`, which moves
/// what they kept as the engine opens (#3425).
#[test]
fn only_marks_writes_a_persons_marks() {
    const WRITES: [&str; 3] = [
        "INSERT INTO agents_views",
        "UPDATE agents_views",
        "DELETE FROM agents_views",
    ];
    let migrations = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/store/migrations.rs");
    for (path, code) in code() {
        let name = path.file_name().unwrap().to_string_lossy();
        if path == migrations || name == "marks.rs" {
            continue;
        }
        let strings = strings(&code);
        for sql in &strings {
            let one_line = sql.split_whitespace().collect::<Vec<_>>().join(" ");
            // `store::delete_thread`'s: a deleted Task's marks go with it.
            if name == "store.rs"
                && one_line.trim_end_matches('"') == "DELETE FROM agents_views WHERE thread = ?1"
            {
                continue;
            }
            for write in WRITES.iter().chain(&["SET pinned"]) {
                assert!(
                    !one_line.contains(write),
                    "{} writes a Person's marks; only marks.rs does",
                    path.display()
                );
            }
        }
        // Where a query names the Task's row, a mark's column is only
        // ever the Person's row's, by its alias `v`.
        for sql in strings.iter().filter(|sql| sql.contains("agents_threads")) {
            let words: Vec<&str> = sql
                .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.')
                .collect();
            for old in ["seen", "later", "cleared_at", "pinned"] {
                let theirs = format!("v.{old}");
                let bare = |word: &&str| word.rsplit('.').next() == Some(old) && **word != theirs;
                assert!(
                    !words.iter().any(bare),
                    "{} names agents_threads.{old}, which keeps no mark now: a Person's \
                     marks are in agents_views, `v` in a query beside the Task's row",
                    path.display()
                );
            }
        }
    }
}

/// `path`'s name in the engine's `src`, its folders split by `/`.
fn in_src(path: &Path) -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    (path.strip_prefix(&src).unwrap().to_string_lossy()).replace('\\', "/")
}

/// Whether `file`, as [`in_src`] names it, is the store's: `store.rs`, or
/// a file it is split into by its tables' owners.
fn in_store(file: &str) -> bool {
    file == "store.rs" || file.starts_with("store/")
}

/// The file of the store that keeps a Task's own row, as [`in_src`] names
/// it. `store.rs` only hands on what it writes with.
const TASK_ROW: &str = "store/threads.rs";

/// The strings `code` holds without its tests, as the shared cutter reads
/// it: each run of what its plain lines blank, a query or a message.
fn strings(code: &str) -> Vec<String> {
    let mut held = Vec::new();
    for (spoken, plain) in cut::spoken(code).into_iter().zip(cut::plain(code)) {
        for (&said, &blank) in spoken.as_bytes().iter().zip(plain.as_bytes()) {
            // Code, but its spaces, ends a string.
            held.push(if said == blank && said != b' ' {
                b'\n'
            } else {
                said
            });
        }
        held.push(b' ');
    }
    (String::from_utf8_lossy(&held).split('\n'))
        .filter(|string| !string.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// A Task's time has one door, `writer::touched`, which takes the Task out
/// of Archive with it, and its archive mark one writer, `marks.rs`, but
/// that a deleted Task's goes first: so a query that asks `archived IS
/// NULL` asks enough (#3197).
#[test]
fn only_the_writer_moves_a_tasks_time_and_only_marks_its_archive() {
    for (path, code) in code() {
        let file = in_src(&path);
        let code = shipped(&code);
        let one_line = code.split_whitespace().collect::<Vec<_>>().join(" ");
        for (word, files) in [
            ("touch_thread", &["writer.rs", "store.rs"][..]),
            ("set_archived", &["marks.rs", "deleting.rs", "store.rs"]),
            ("SET updated_at", &[]),
            ("SET archived", &["store/migrations.rs"]),
        ] {
            assert!(
                file == TASK_ROW || files.contains(&&*file) || !one_line.contains(word),
                "{} says {word}: a Task's time moves by writer::touched, and its archive mark \
                 by marks.rs",
                path.display()
            );
        }
    }
}

/// A Question has two writers (ADR 0191): `questions.rs` writes what a
/// Harness asks, and `asks.rs` what Banda keeps for an App or for an
/// Agent's own `ask`. No other file writes the fact that asks one.
#[test]
fn only_questions_and_asks_write_a_question() {
    for (path, code) in code() {
        let name = path.file_name().unwrap().to_string_lossy();
        if name == "questions.rs" || name == "asks.rs" {
            continue;
        }
        // Reading one, in a pattern that takes none of its fields, writes none.
        let code = shipped(&code).replace("Fact::QuestionAsked { .. }", "");
        assert!(
            !code.contains("Fact::QuestionAsked"),
            "{} writes a Question; only questions.rs and asks.rs do",
            path.display()
        );
    }
}

/// A Task's kind has one writer (ADR 0185): the store writes it in
/// `set_kind` alone, and only `arcs.rs`, behind `agents.make_arc` and a new
/// Arc's `agents.send`, calls it. So with an Arc's place, behind
/// `agents.place_arc`. And no Arc is main (ADR 0227): nothing writes that.
#[test]
fn only_make_arc_writes_a_tasks_kind() {
    for (path, code) in code() {
        let file = in_src(&path);
        let code = shipped(&code);
        if file != TASK_ROW {
            assert!(
                !code.contains("SET kind") && !code.contains("agents_threads SET place"),
                "{} writes a Task's kind or an Arc's place; only the store's `set_kind` \
                 and `set_place` do",
                path.display()
            );
        }
        assert!(
            !code.contains("SET main") && !code.contains("main = ?"),
            "{} says that an Arc is main; none is",
            path.display()
        );
        if file != "arcs.rs" && file != TASK_ROW {
            assert!(
                !code.contains("set_kind(") && !code.contains("set_place("),
                "{} sets a Task's kind or an Arc's place; only arcs.rs does",
                path.display()
            );
        }
    }
}

/// An Arc's Memory, its folder in the Project's data, is `memory.rs`'s
/// alone (#3626): no other file names the folder, so it moves whole into
/// an App `memory` once there is one.
#[test]
fn only_memory_names_the_arcs_memory() {
    for (path, code) in code() {
        if path.file_name().is_some_and(|name| name == "memory.rs") {
            continue;
        }
        let code = shipped(&code);
        assert!(
            !code.contains("\"memory\"") && !code.contains("memory/"),
            "{} names an Arc's Memory folder; only memory.rs does",
            path.display()
        );
    }
}

/// A Task's rows, read and written again for a move, are the context
/// `moving`'s own (P5-2, #3118): no file outside it names them.
#[test]
fn only_moving_names_a_tasks_rows() {
    // list: agents-moving-rows
    const MOVING: [&str; 3] = [
        "moving/rows.rs", // they are written here
        "to_project.rs",  // a move to another Project reads and writes them
        "to_machine.rs",  // a move to another machine carries them
    ];
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (path, code) in code() {
        if MOVING.iter().any(|file| path == src.join(file)) {
            continue;
        }
        let code = shipped(&code);
        let words: Vec<&str> = code
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .collect();
        for name in ["ThreadRows", "ImageRow", "thread_images", "keep_images"] {
            assert!(
                !words.contains(&name),
                "{} names {name}, a Task's rows that only moving reads and writes",
                path.display()
            );
        }
    }
}

/// A turn's state is named by its variants in the turn core alone
/// (#3189): what keeps it, what moves it and how a Harness ends it. Any
/// other file asks it what it is (`done`, `queued`…), so what each state
/// means is said once. Nor does it name the type under another name.
#[test]
fn only_the_turn_core_names_a_turns_states() {
    // list: agents-turn-state-files
    const CORE: &[&str] = &[
        "model/turn_state.rs", // it is defined there, with what it answers
        "rules.rs",            // how a turn ends
        "rules/moves.rs",      // what each event does to a turn
        "writer.rs",           // what writes a turn's moves
        "effects.rs",          // what runs a turn
        "acp/failure.rs",      // how a Harness's stop ends a turn
    ];
    for (path, code) in code() {
        let file = in_src(&path);
        // The store keeps a turn's state as a word in its row.
        if CORE.contains(&file.as_str()) || in_store(&file) {
            continue;
        }
        let code = shipped(&code);
        assert!(
            !code.contains("TurnState::") && !code.contains("TurnState as"),
            "{file} names a turn's state: ask it what it is (TurnState::done, \
             queued…), or the store for the turns in one"
        );
    }
}

/// The code of a file without its tests, as the one cutter cuts them,
/// nor its comments.
fn shipped(code: &str) -> String {
    cut::spoken(code).join("\n")
}

/// The paths a file names in its crate, each as its segments after
/// `crate::`: `crate::rules::later::asleep`, and each of a group's,
/// nested ones too: `use crate::{waits, crews::{brief, asker}}` names
/// `waits`, `crews::brief` and `crews::asker`.
fn named(code: &str) -> Vec<Vec<String>> {
    /// The paths of `text`, which starts after `before`'s `::`: one, or
    /// a group's in braces. What it read ends at the returned length.
    fn paths(text: &str, before: &[String], found: &mut Vec<Vec<String>>) -> usize {
        let mut path = before.to_vec();
        let mut at = 0;
        loop {
            at = text.len() - text[at..].trim_start().len();
            if let Some(group) = text[at..].strip_prefix('{') {
                at += 1;
                let mut read = 0;
                loop {
                    read += paths(&group[read..], &path, found);
                    let rest = group[read..].trim_start();
                    read = group.len() - rest.len();
                    match rest.chars().next() {
                        Some(',') => read += 1,
                        Some('}') => return at + read + 1,
                        _ => return at + read,
                    }
                }
            }
            let word = text[at..]
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(text.len() - at);
            if word > 0 {
                path.push(text[at..at + word].to_owned());
                at += word;
            }
            match text[at..].strip_prefix("::") {
                Some(_) => at += 2,
                None => {
                    if path.len() > before.len() {
                        found.push(path);
                    }
                    return at;
                }
            }
        }
    }
    let mut found = Vec::new();
    for (at, _) in code.match_indices("crate::") {
        paths(&code[at + "crate::".len()..], &[], &mut found);
    }
    found
}

/// The store keeps rows and the model says what they are: neither calls a
/// rule (P5-1, #2565). What the store reads is put together with the rules
/// above it, in `listing.rs`; the store calls no function of another file
/// but the search index it writes with its rows, and the model none. A
/// type or a constant of a context they may name: its table is that
/// context's, which the store's split by owners (P5-2) takes on.
#[test]
fn the_store_and_the_model_call_no_rule() {
    for (path, code) in code() {
        let file = in_src(&path);
        // The store and the model, each with the files it is split into.
        if !in_store(&file) && file != "model.rs" && !file.starts_with("model/") {
            continue;
        }
        let may: &[&str] = match file.as_str() {
            "store.rs" => &["model", "search"],
            _ => &[],
        };
        let code = shipped(&code);
        for path in named(&code) {
            // A module itself, or a function of one: a name in lower case
            // after the first; a type or a constant is no call.
            let calls = path.len() == 1
                || (path.iter().skip(1))
                    .any(|segment| segment.starts_with(|c: char| c.is_lowercase()));
            let module = path[0].as_str();
            assert!(
                !calls || may.contains(&module),
                "{file} reaches {}, a function or module of `{module}`: what it \
                 puts together with a rule goes above it, as listing.rs does",
                path.join("::")
            );
        }
    }
}

/// A turn's row is the store's: what reads or writes `agents_turns` does so
/// through it (#3118), but for the statements each file below still
/// makes, a count that falls with its file.
#[test]
fn only_the_store_keeps_a_turns_rows() {
    // list: agents-turns-sql
    let left: &[(&str, usize)] = &[("marks.rs", 1), ("pages.rs", 1)];
    for (path, code) in code() {
        let file = in_src(&path);
        if in_store(&file) {
            continue;
        }
        // A statement's word, then the table's own name, in a string.
        let made: usize = (strings(&code).iter())
            .map(|string| {
                let words: Vec<&str> = string.split_whitespace().collect();
                (words.windows(2))
                    .filter(|pair| ["FROM", "INTO", "UPDATE", "JOIN"].contains(&pair[0]))
                    .filter(|pair| {
                        (pair[1].strip_prefix("agents_turns")).is_some_and(|rest| {
                            !rest.starts_with(|c: char| c == '_' || c.is_alphanumeric())
                        })
                    })
                    .count()
            })
            .sum();
        let may = left.iter().find(|(f, _)| *f == file).map_or(0, |(_, n)| *n);
        assert_eq!(
            made, may,
            "{file} makes {made} statements on agents_turns, its list {may}: a turn's \
             row is read and written through `store`, and the list falls with its file"
        );
    }
}

/// The module's contexts, as the audit maps them (P5-1; the research
/// "deep refactor plan", §4.3): each file of the engine's code in one. The
/// core, a Task's turns, is the centre every context reaches and is left
/// out of the edges below: a file that comes into it leaves the edges
/// unseen, so its list only falls too.
const CONTEXTS: &[(&str, &[&str])] = &[
    (
        "core",
        // list: agents-core-files
        &[
            "lib",
            "model",
            "store",
            "rules",
            "rules/moves",
            "rules/message",
            "rules/prompt",
            "rules/title",
            "writer",
            "effects",
            "drive",
            "between",
            "live",
            "transcript",
            "sending",
            "offers",
            "chosen_modes",
            "full_access",
            "switching",
            "retirements",
            "handoff",
            "aside",
            "titles",
            "notices",
            "images",
            "kept",
            "entries",
            "changes",
            "deleting",
            "old_agents",
            "agent_pane",
            "skills",
            "queue",
            "starters",
            "listing",
        ],
    ),
    ("acp", &["acp"]),
    (
        "questions",
        &["questions", "asks", "switch_asks", "own_asks", "decisions"],
    ),
    ("lanes", &["lanes", "crews"]),
    ("visuals", &["visuals", "visual_page", "laying"]),
    (
        "moving",
        &[
            "to_project",
            "to_machine",
            "moving",
            "leaving",
            "rules/to_project",
        ],
    ),
    (
        "between",
        &[
            "cards",
            "elsewhere",
            "handing",
            "points",
            "held",
            "queued",
            "rules/to_thread",
            "sent",
            "talk",
            "wakes",
        ],
    ),
    ("plan", &["plans"]),
    ("copies", &["task_copies"]),
    ("arc", &["arcs", "memory"]),
    ("standing", &["standing", "counts", "rings"]),
    ("waits", &["waits", "times"]),
    (
        "later",
        &[
            "laters",
            "rules/later",
            "time_comes",
            "marks",
            "rules/archive",
        ],
    ),
    ("live", &["doing", "touching"]),
    ("search", &["search"]),
    ("issues", &["issues", "notes"]),
    ("upload", &["upload"]),
    ("pages", &["pages"]),
    ("divider", &["divider", "clearing"]),
    ("rewinding", &["rewinding"]),
    ("reactions", &["reactions"]),
];

/// The edges between the module's contexts, the core left out: which
/// context names which in its code. Each is a coupling P5-2 and P5-3 are
/// to cut or keep on purpose; a new one is a new coupling, which asks for
/// Roma's word.
// list: agents-context-edges
const EDGES: &[(&str, &str)] = &[
    ("acp", "live"),          // the adapter says where a call touches (touching::Place)
    ("between", "plan"),      // a Task told elsewhere says how its Plan stands
    ("between", "questions"), // a message held for a Person is a Question withdrawn or written
    ("between", "standing"),  // what another Project reads of a Task is where it stands
    ("between", "waits"),     // an ask waits on the Task it asked: one wait, the waits'
    ("lanes", "acp"),         // sub-agents and Crews are read from what the Harness said
    ("lanes", "live"),        // a sub-agent's calls touch places as the Agent's do
    ("lanes", "questions"),   // a sub-agent's or a Crew's agent's Question is a Question
    ("later", "between"),     // a Task that wakes lets go of, or times out, what it asked elsewhere
    ("later", "waits"),       // a wait's time comes as a Later's does
    ("live", "acp"),          // what a turn does now is read from what the Harness said
    ("moving", "acp"),        // a move carries the Harness's evidence of its session
    ("moving", "arc"),        // a moved Arc takes its Memory
    ("moving", "between"),    // a move waits for what another Project still owes the Task
    ("moving", "search"),     // a moved Task is indexed where it lands
    ("moving", "visuals"),    // a moved Task takes its Visuals
    ("moving", "waits"),      // a moved Task's waits end with it
    ("questions", "lanes"),   // a Crew's Question moves with its Crew
    ("rewinding", "acp"),     // rewind sets the way back by the Harness's evidence of its session
    ("rewinding", "between"), // a held message whose Question went is refused (held::left)
    ("standing", "later"),    // a Task put off sleeps: Later outranks where it stands
    ("standing", "live"),     // a Task at work stands by what it does now
    ("standing", "plan"),     // a Plan's step that waits for its Person holds the Task theirs
    ("waits", "between"),     // a wait on another Task is an ask's, answered over the road
    ("waits", "later"),       // a wait ends as a Later does, by its time or its wake
];

/// The edges between contexts are the list above, each one there and none
/// it does not have: a new one fails, and one gone must leave the list, so
/// it only falls.
#[test]
fn the_contexts_reach_each_other_only_as_listed() {
    let context = |module: &str| {
        (CONTEXTS.iter())
            .find(|(_, modules)| modules.contains(&module))
            .map(|(context, _)| *context)
    };
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = std::collections::BTreeSet::new();
    for (path, code) in code() {
        let file = path.strip_prefix(&src).unwrap().with_extension("");
        let file = file.to_string_lossy().replace('\\', "/");
        let module = match file.split_once('/') {
            Some(("rules", rest)) => format!("rules/{}", rest.split('/').next().unwrap()),
            Some((top, _)) => top.to_owned(),
            None => file.clone(),
        };
        let Some(from) = context(&module) else {
            panic!("{file} is in no context of CONTEXTS: put it in one");
        };
        for named in named(&shipped(&code)) {
            let to = match (named[0].as_str(), named.get(1)) {
                ("rules", Some(next)) if context(&format!("rules/{next}")).is_some() => {
                    format!("rules/{next}")
                }
                (top, _) => top.to_owned(),
            };
            let Some(to) = context(&to) else { continue };
            if from != to && from != "core" && to != "core" {
                found.insert((from, to));
            }
        }
    }
    let listed: std::collections::BTreeSet<_> = EDGES.iter().copied().collect();
    let new: Vec<_> = found.difference(&listed).collect();
    assert!(
        new.is_empty(),
        "contexts reach each other anew: {new:?}; take the road through the core, or ask Roma"
    );
    let gone: Vec<_> = listed.difference(&found).collect();
    assert!(
        gone.is_empty(),
        "these edges are gone: take them out of EDGES, which only falls: {gone:?}"
    );
}

/// Each word a method carried from another Project takes: a string that
/// is no ID and of no closed set, by its method and path, with the door it
/// goes through before an Agent or the Person reads it (#3035). A new one
/// fails by its name: it gets a door first. A list that only falls.
/// It reads what a method takes, as its schema says it: what one answers
/// with is its own Project's to say, and a field the schema leaves out
/// (`schemars(skip)`) it cannot see, so the files of what is carried have
/// none; a type they take from another file is not looked at for one.
// list: agents-carried-words
const CARRIED_WORDS: &[(&str, &str)] = &[
    (
        "answered.answerer.machine",
        "a name beside what came in: cleaned as a window cleans one",
    ),
    (
        "answered.answerer.project_name",
        "a name beside what came in",
    ),
    ("answered.answerer.title", "a name beside what came in"),
    ("answered.text", "come_in: the Person's rule, by `door`"),
    (
        "asked.asker.machine",
        "a name beside what came in: cleaned as a window cleans one",
    ),
    ("asked.asker.project_name", "a name beside what came in"),
    ("asked.asker.title", "a name beside what came in"),
    (
        "asked.start.harness",
        "a Harness of this machine by its ID, or refused: `Agents::harness`, then whether it may start there",
    ),
    ("asked.text", "come_in: the Person's rule, by `door`"),
    ("ended.news", "ended: the Person's rule, by `door`"),
    (
        "said.stands.went.named.machine",
        "a name on an entry, for the Person",
    ),
    (
        "said.stands.went.named.project_name",
        "a name on an entry, for the Person",
    ),
    (
        "said.stands.went.named.title",
        "a name on an entry, for the Person",
    ),
    (
        "said.stands.went.why",
        "an entry's line, for the Person: worded here where a reason came, else cut short",
    ),
    (
        "search_for.words",
        "searched only: quoted by `search::query`, never syntax; kept nowhere, shown to no one",
    ),
    (
        "wake_arc.told",
        "an App's label of a wait, for an Arc: only between trusted Projects, none from one held or refused by name, cut as a label",
    ),
];

/// The words `schema`, a part of `root` at `path`, takes.
fn words(
    root: &serde_json::Value,
    schema: &serde_json::Value,
    path: &str,
    found: &mut Vec<String>,
) {
    use serde_json::Value;
    if let Some(named) = schema["$ref"].as_str() {
        let name = named.rsplit('/').next().unwrap();
        return words(root, &root["$defs"][name], path, found);
    }
    for some in ["anyOf", "oneOf", "allOf"] {
        for one in schema[some].as_array().into_iter().flatten() {
            words(root, one, path, found);
        }
    }
    let has = |key: &str| schema.get(key).is_some();
    let string = match &schema["type"] {
        Value::String(one) => one == "string",
        Value::Array(many) => many.iter().any(|one| one == "string"),
        // A schema that says no type takes anything, words too.
        _ => !["anyOf", "oneOf", "allOf", "properties"]
            .into_iter()
            .any(has),
    };
    let closed = has("enum") || has("const") || schema["format"] == "uuid";
    if string && !closed {
        found.push(path.to_owned());
    }
    for (name, field) in schema["properties"].as_object().into_iter().flatten() {
        words(root, field, &format!("{path}.{name}"), found);
    }
    for inner in ["items", "additionalProperties"] {
        if schema[inner].is_object() || schema[inner] == true {
            words(root, &schema[inner], &format!("{path}[]"), found);
        }
    }
    for one in schema["prefixItems"].as_array().into_iter().flatten() {
        words(root, one, &format!("{path}[]"), found);
    }
}

#[test]
fn each_word_another_project_carries_here_has_its_door() {
    use banda_kernel::methods::MethodTable;
    let takes = banda_agents::Agents::takes_list();
    let mut found = Vec::new();
    for (method, _) in banda_agents::FROM_PROJECTS {
        let (_, schema) = (takes.iter())
            .find(|(name, _)| *name == method)
            .unwrap_or_else(|| panic!("`{method}` is no method of agents"));
        words(schema, schema, method, &mut found);
    }
    found.sort();
    found.dedup();
    let listed: Vec<&str> = CARRIED_WORDS.iter().map(|(word, _)| *word).collect();
    assert_eq!(
        found, listed,
        "a method another Project's engine carries here takes a word the list \
         `agents-carried-words` does not hold, or holds one no method takes: give a new word its \
         door in the code, then its line; take a line out as its word goes"
    );
    for (path, code) in code() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if [
            "elsewhere.rs",
            "answers.rs",
            "sent.rs",
            "wakes.rs",
            "limits.rs",
            "cards.rs",
            "queued.rs",
        ]
        .contains(&&*name)
            || in_src(&path).starts_with("elsewhere/")
        {
            assert!(
                !code.contains("schemars(skip)"),
                "{name} hides a field of what is carried from its schema, and so from this check"
            );
        }
    }
}

#[test]
fn the_words_of_a_schema_are_its_strings_of_no_closed_set() {
    let schema = serde_json::json!({
        "type": "object",
        "properties": {
            "thread": { "type": "string", "format": "uuid" },
            "text": { "type": "string" },
            "state": { "$ref": "#/$defs/State" },
            "asker": { "anyOf": [{ "$ref": "#/$defs/Asker" }, { "type": "null" }] },
            "names": { "type": "array", "items": { "type": ["string", "null"] } },
            "pair": { "type": "array", "prefixItems": [{ "type": "string" }, { "type": "boolean" }] },
            "any": {},
            "at": { "type": "string", "format": "date-time" },
        },
        "$defs": {
            "State": { "oneOf": [{ "type": "string", "const": "held" }] },
            "Asker": { "type": "object", "properties": { "title": { "type": "string" } } },
        },
    });
    let mut found = Vec::new();
    words(&schema, &schema, "asked", &mut found);
    found.sort();
    let words = [
        "asked.any",
        "asked.asker.title",
        "asked.at",
        "asked.names[]",
        "asked.pair[]",
        "asked.text",
    ];
    assert_eq!(found, words);
}
