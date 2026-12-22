//! A Thread's move to another Project (ADR 0098, decision 14): which
//! Thread may move, where to, and the line the Thread says of it. Pure:
//! the caller brings what the store holds and the Projects' names and
//! folders.

use banda_kernel::Refusal;
use std::path::Path;

/// Where a Thread's work stands, as a move asks it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stands {
    /// A turn of it runs.
    pub works: bool,
    /// A sub-agent of it has not ended: it works, asks or waits for a
    /// slot (ADR 0103). Its lane goes on in the Project it is in.
    pub lanes: bool,
    /// Its Agent waits for its Person to answer a Question.
    pub asks: bool,
    /// Another Thread works on what its Agent asked, and answers it here
    /// once that turn ends (ADR 0019, decision 4).
    pub awaited: bool,
    /// A Task of another Project waits for the answer of a turn of it
    /// (ADR 0166), which goes back from this Project.
    pub answers_elsewhere: bool,
    /// Its next session forks the one it names, at the reply it was
    /// forked or rewound to (ADR 0027), and has not opened yet. That
    /// session goes on past the reply, as its source's does, and would go
    /// along whole.
    pub forks: bool,
    /// It is closed for everyone (#3425): it takes nothing, the Person's
    /// words for a move neither, until it is reopened.
    pub closed: bool,
}

/// Whether a Thread may move: only one at rest, as all its work is in the
/// Project it is in until its turns end. What it asks is answered first.
/// A message that waits for a turn goes with it, and its turn starts
/// where the Task went.
/// A fork goes once it has run, with a session of its own: until then,
/// the session it names says what came after the fork too, which the
/// other Project's Agents would read.
pub fn may_move(stands: Stands) -> Result<(), Refusal> {
    let why = if stands.closed {
        "This Task is closed for everyone: reopen it before moving it."
    } else if stands.asks {
        "This Task asks its Person: answer it before moving it."
    } else if stands.works {
        "This Task is at work: move it once its turn ends."
    } else if stands.lanes {
        "A sub-agent of this Task is at work: move it once its sub-agents end."
    } else if stands.awaited {
        "Another Task works on what this one asked: move it once that answer comes."
    } else if stands.answers_elsewhere {
        "A Task of another Project waits for this one's answer: move it once it answered."
    } else if stands.forks {
        "This Task has not gone on yet from where it was forked or rewound: send it a \
         message before moving it."
    } else {
        return Ok(());
    };
    Err(Refusal::conflict(why))
}

/// Whether a Task that works in `copy` may move to another Project of
/// its machine: not one in a Copy, as what its Agent changed is in its
/// Copy, which is of this Project's folder, so it goes with the Task to
/// another machine, into a Copy there, and to no other Project of this
/// one (ADR 0150, decisions 2 and 4). `agents.may_move_here` asks it
/// before a move does.
pub fn moves_here(copy: Option<&str>) -> Result<(), Refusal> {
    match copy {
        Some(_) => Err(Refusal::conflict(
            "This Task works in a Copy of this Project's folder, which goes to no other \
             Project of this machine. It moves to another machine with its Copy's work.",
        )),
        None => Ok(()),
    }
}

/// Whether a Thread may move into a Project: not into one of No Project,
/// which is one Thread's own (ADR 0046).
pub fn may_go_to(scratch: bool) -> Result<(), Refusal> {
    if scratch {
        return Err(Refusal::invalid(
            "A Task moves into a Project, not into another Task's in No project.",
        ));
    }
    Ok(())
}

/// The line a moved Thread shows, which its Agent reads before its next
/// message: where it came from, that it works in its new Project's folder
/// from now on, and that what it changed stays in the old one. It names
/// the folders while the line stays within `most` characters.
pub fn notice(from: &str, from_folder: &Path, to_folder: &Path, most: usize) -> String {
    let from = match from {
        "" => "No project".to_owned(),
        name => format!("“{name}”"),
    };
    let named = format!(
        "Moved here from {from}. Its Agent works in {} from now on; what it changed in {} \
         stays there.",
        to_folder.display(),
        from_folder.display()
    );
    let plain = !named.contains(['\n', '\r']);
    if plain && named.chars().count() <= most {
        return named;
    }
    format!("Moved here from {from}. Its Agent works in this Project's folder from now on.")
}

/// The line a Thread shows that came from another machine (ADR 0116,
/// decision 6), which its Agent reads before its next message: where it
/// came from, where it works now, and whether the folder's work that was
/// not committed came with it. It names the folders while the line stays
/// within `most` characters.
pub fn notice_across(
    (from, from_machine, from_folder): (&str, &str, &Path),
    (to_machine, to_folder): (&str, &Path),
    copy: bool,
    folder: bool,
    listening: &[(u16, String)],
    most: usize,
) -> String {
    let from = match from {
        "" => "No project".to_owned(),
        name => format!("“{name}”"),
    };
    let came = format!("Moved here from {from} on {from_machine}.");
    let work = match folder {
        true => format!(
            "what was not committed there came with it, but for ignored files, which stay \
             on {from_machine}"
        ),
        false => format!("what it changed there stays on {from_machine}"),
    };
    // The same path on both machines says it once.
    let not_in = match from_folder == to_folder {
        true => String::new(),
        false => format!(", not in {}", from_folder.display()),
    };
    // In a Copy, the Project's own folder is not where it works.
    let a_copy = match copy {
        true => ", a Copy of this Project's folder,",
        false => "",
    };
    let left = left_listening(from_machine, listening);
    let named = format!(
        "{came} Its Agent works in {}{a_copy} on {to_machine} from now on{not_in}; {work}.{left}",
        to_folder.display()
    );
    let plain = !named.contains(['\n', '\r']);
    if plain && named.chars().count() <= most {
        return named;
    }
    let short = match copy {
        true => "a Copy of this Project's folder",
        false => "this Project's folder",
    };
    // What was left listening is said while the line stays within the
    // most too: the Agent starts what it needs from it.
    let short = format!("{came} Its Agent works in {short} on {to_machine} from now on; {work}.");
    match short.chars().count() + left.chars().count() <= most {
        true => short + &left,
        false => short,
    }
}

/// The most servers a line names, and the most letters of a program.
const SERVERS: usize = 4;
const PROGRAM: usize = 40;

/// What an Agent had left listening on the machine a Thread comes from,
/// each a port and its program, as a sentence after its line, which its
/// Agent here reads: it starts what it needs. Nothing for none. A
/// program is named in plain letters, and shortly, as another machine
/// says it.
fn left_listening(from_machine: &str, listening: &[(u16, String)]) -> String {
    let named: Vec<String> = (listening.iter().take(SERVERS))
        .map(|(port, program)| {
            let program: String = (program.chars())
                .filter(|c| c.is_ascii_alphanumeric() || " ._-/:=@".contains(*c))
                .take(PROGRAM)
                .collect();
            match program.trim() {
                "" => port.to_string(),
                program => format!("{port} ({program})"),
            }
        })
        .collect();
    let more = match listening.len().saturating_sub(SERVERS) {
        0 => String::new(),
        more => format!(", and {more} more"),
    };
    match named.as_slice() {
        [] => String::new(),
        [one] => format!(
            " On {from_machine}, Agents of that Project left a server listening on port {one}: \
             it does not run here."
        ),
        many => format!(
            " On {from_machine}, Agents of that Project left servers listening on ports \
             {}{more}: they do not run here.",
            many.join(", ")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_in_a_copy_moves_to_no_other_project_of_its_machine() {
        assert!(moves_here(None).is_ok());
        let refused = moves_here(Some("quiet-3f2a")).unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Conflict);
    }

    #[test]
    fn only_a_thread_at_rest_moves_and_the_refusal_says_what_to_do_first() {
        assert!(may_move(Stands::default()).is_ok());
        let refused = |stands: Stands| may_move(stands).unwrap_err().message;
        let works = Stands {
            works: true,
            ..Stands::default()
        };
        assert!(refused(works).contains("at work"));
        let lanes = Stands {
            lanes: true,
            ..Stands::default()
        };
        assert!(refused(lanes).contains("its sub-agents end"));
        let asks = Stands {
            asks: true,
            ..works
        };
        assert!(refused(asks).contains("answer it"), "what it asks first");
        let awaited = Stands {
            awaited: true,
            ..Stands::default()
        };
        assert!(refused(awaited).contains("that answer comes"));
        let forks = Stands {
            forks: true,
            ..Stands::default()
        };
        assert!(refused(forks).contains("send it a message"));
        let closed = Stands {
            closed: true,
            ..asks
        };
        assert!(refused(closed).contains("reopen it"), "reopened first");
    }

    #[test]
    fn a_thread_from_another_machine_names_both_and_says_whether_its_folders_work_came() {
        let (mac, server) = (Path::new("/Users/roma/banda"), Path::new("/work/banda"));
        let from = ("banda", "m1pro", mac);
        assert_eq!(
            notice_across(from, ("devbox", server), false, true, &[], 500),
            "Moved here from “banda” on m1pro. Its Agent works in /work/banda on devbox from \
             now on, not in /Users/roma/banda; what was not committed there came with it, but \
             for ignored files, which stay on m1pro."
        );
        // The same path on both says it once; a folder that did not come
        // stays there.
        assert_eq!(
            notice_across(
                ("banda", "m1pro", server),
                ("devbox", server),
                false,
                false,
                &[],
                500
            ),
            "Moved here from “banda” on m1pro. Its Agent works in /work/banda on devbox from \
             now on; what it changed there stays on m1pro."
        );
        // In a Copy there, it says so, with the Copy's folder.
        let copy = Path::new("/home/roma/Banda/copies/banda-1a2b3c4d/feed-3f2a");
        assert_eq!(
            notice_across(from, ("devbox", copy), true, true, &[], 500),
            "Moved here from “banda” on m1pro. Its Agent works in \
             /home/roma/Banda/copies/banda-1a2b3c4d/feed-3f2a, a Copy of this Project's \
             folder, on devbox from now on, not in /Users/roma/banda; what was not committed \
             there came with it, but for ignored files, which stay on m1pro."
        );
        assert_eq!(
            notice_across(from, ("devbox", copy), true, false, &[], 60),
            "Moved here from “banda” on m1pro. Its Agent works in a Copy of this Project's \
             folder on devbox from now on; what it changed there stays on m1pro."
        );
        // What an Agent left listening there is said after, shortly.
        let dev = (5173, "pnpm dev".to_owned());
        let one = notice_across(
            from,
            ("devbox", server),
            false,
            true,
            std::slice::from_ref(&dev),
            500,
        );
        assert!(
            one.ends_with(
                " On m1pro, Agents of that Project left a server listening on port 5173 (pnpm \
                 dev): it does not run here."
            ),
            "{one}"
        );
        let odd = (8787, "wrangler\ndev".to_owned());
        let many = [dev.clone(), odd, dev.clone(), dev.clone(), dev];
        let said = notice_across(from, ("devbox", server), false, true, &many, 500);
        assert!(
            said.ends_with(
                " On m1pro, Agents of that Project left servers listening on ports 5173 (pnpm \
                 dev), 8787 (wranglerdev), 5173 (pnpm dev), 5173 (pnpm dev), and 1 more: they \
                 do not run here."
            ),
            "{said}"
        );
        // Past the most it names no folder.
        assert_eq!(
            notice_across(from, ("devbox", server), false, false, &[], 60),
            "Moved here from “banda” on m1pro. Its Agent works in this Project's folder on \
             devbox from now on; what it changed there stays on m1pro."
        );
    }

    #[test]
    fn a_thread_moves_into_a_project_and_never_into_another_threads_no_project() {
        assert!(may_go_to(false).is_ok());
        assert!(may_go_to(true).is_err());
    }

    #[test]
    fn the_moved_thread_says_where_it_came_from_and_where_its_agent_works_now() {
        let (work, home) = (Path::new("/code/work"), Path::new("/code/home"));
        assert_eq!(
            notice("Work", work, home, 500),
            "Moved here from “Work”. Its Agent works in /code/home from now on; \
             what it changed in /code/work stays there."
        );
        assert!(notice("", work, home, 500).starts_with("Moved here from No project. "));
        let deep = Path::new("/a").join("b".repeat(600));
        assert_eq!(
            notice("Work", &deep, home, 500),
            "Moved here from “Work”. Its Agent works in this Project's folder from now on."
        );
    }
}
