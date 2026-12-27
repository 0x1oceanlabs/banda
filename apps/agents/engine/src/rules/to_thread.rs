//! What an Agent writes to another Thread (ADR 0019): where it may
//! write, what the other Agent reads, and the answer that goes back.

use crate::model::{Opener, ThreadId, TurnState};
use banda_kernel::{ProjectId, Refusal};

/// Whether the Agent of Thread `from` may write to Thread `to`, titled
/// `title` (ADR 0019, decision 4). `asks`: its Agent waits for its Person
/// to answer a Question. `waiting`: the Threads that wait for `from`'s
/// answer, up the chain of those that asked.
pub fn may_write(
    from: ThreadId,
    to: ThreadId,
    title: &str,
    asks: bool,
    waiting: &[ThreadId],
) -> Result<(), Refusal> {
    if to == from {
        return Err(Refusal::invalid(
            "This is your own Task: say it in your reply instead.",
        ));
    }
    if waiting.contains(&to) {
        return Err(Refusal::conflict(format!(
            "Task \"{title}\" waits for your answer; finish your turn to answer it."
        )));
    }
    if asks {
        return Err(Refusal::conflict(format!(
            "Task \"{title}\" waits for its Person to answer a Question; \
             write to it once they have."
        )));
    }
    Ok(())
}

/// How many turns of one kind in a row a Task takes with nothing else
/// between: a fuse against a loop no one meant, far above what a Task's
/// work comes to, and not a limit on that work. Banda counts the turns
/// it opened itself by telling the Agent news, those of the last day
/// alone (`waits.rs`, ADR 0159, decision 8); a tell counts the turns
/// tells opened ([`may_tell`], ADR 0166, decision 7).
pub const IN_A_ROW: usize = 100;

/// Whether the Agent of Thread `from` may tell Thread `to`, titled
/// `title`, something with no reply asked (ADR 0166, decision 5):
/// whoever waits and whatever it asks its Person, since this waits for
/// nothing and joins the queue. `latest`: the openers of `to`'s latest
/// turns, the newest first, [`IN_A_ROW`] of them at least if it has them.
pub fn may_tell(
    from: ThreadId,
    to: ThreadId,
    title: &str,
    latest: &[Opener],
) -> Result<(), Refusal> {
    may_write(from, to, title, false, &[])?;
    // Only a run of tells counts, and any other turn starts it anew: a
    // Task at work hears from its pull requests and from the Task that
    // leads it. Asks are not counted (ADR 0166, decision 7).
    let told = latest.iter().take_while(|&&opener| opener == Opener::Tell);
    if told.count() >= IN_A_ROW {
        return Err(Refusal::conflict(format!(
            "Task \"{title}\" was told {IN_A_ROW} times in a row with nothing else between, \
             which looks like a loop: tell it nothing more. To get its answer, `send`."
        )));
    }
    Ok(())
}

/// Whether the Agent of Thread `from` may tell Thread `to`, titled
/// `title`, one line that opens no turn (#3447): as [`may_tell`], but its
/// row is the `unread` lines of `to` that no message took yet, since a
/// line is no turn. [`IN_A_ROW`] of them is a loop too.
pub fn may_note(from: ThreadId, to: ThreadId, title: &str, unread: usize) -> Result<(), Refusal> {
    may_write(from, to, title, false, &[])?;
    if unread >= IN_A_ROW {
        return Err(Refusal::conflict(format!(
            "Task \"{title}\" has {IN_A_ROW} lines its Agent has not read yet, which looks like \
             a loop: tell it nothing more quietly."
        )));
    }
    Ok(())
}

/// How another Task's Agent wrote a message: what its turn's opener says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrote {
    /// It asks, and the turn's last reply goes back to it.
    Asks,
    Answers,
    /// It tells, and waits for no reply.
    Tells,
}

impl Wrote {
    pub fn of(opener: Opener) -> Wrote {
        match opener {
            Opener::Answered => Wrote::Answers,
            Opener::Tell => Wrote::Tells,
            _ => Wrote::Asks,
        }
    }
}

/// What the Harness reads before a message the Agent of Thread `from`
/// `wrote`, so it knows the words are not its Person's: of this Project,
/// or of the Project named `elsewhere` (ADR 0166).
pub fn from_agent(
    wrote: Wrote,
    from: ThreadId,
    title: &str,
    elsewhere: Option<(&str, ProjectId)>,
    text: &str,
) -> String {
    let (does, then) = match wrote {
        Wrote::Answers => ("answers what you wrote to it", ""),
        Wrote::Asks => (
            "writes to you",
            " Your last reply goes back to it when your turn ends.",
        ),
        Wrote::Tells => (
            "tells you this",
            " It asks for no reply: none goes back to it.",
        ),
    };
    let whose = match elsewhere {
        Some((name, project)) => {
            format!("an Agent of your Person's Project \"{name}\" ({project}), not this one")
        }
        None => "another Agent of this Project".to_owned(),
    };
    format!(
        "The Agent of Task \"{title}\" ({from}), {whose}, {does}; \
         this is not your Person's word.{then}\n\n{text}"
    )
}

/// How a turn that ended in `state` ended, in its Person's words, as a
/// wait on its Task tells them (#4731): asked of the state, never by its
/// name.
pub fn ended_how(state: TurnState) -> &'static str {
    if state.done() {
        "ended its turn"
    } else if state.stopped() {
        "ended its turn, which was stopped"
    } else if state.failed() {
        "ended its turn, which failed"
    } else {
        "ended its turn, which was cut off"
    }
}

/// What goes back to the Thread that asked when the turn it opened ends:
/// the turn's last reply, or how it ended and why.
pub fn answer_of(state: TurnState, reason: Option<&str>, reply: Option<String>) -> String {
    if state.done() {
        return reply.unwrap_or_else(|| "It ended its turn without a reply.".to_owned());
    }
    let state = format!("{state:?}").to_lowercase();
    match reason {
        Some(reason) => format!("Its turn ended {state}: {reason}"),
        None => format!("Its turn ended {state}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_writes_neither_in_a_circle_nor_over_a_persons_question() {
        let (a, b, c) = (ThreadId::new(), ThreadId::new(), ThreadId::new());
        assert_eq!(may_write(a, b, "Plan", false, &[]), Ok(()));
        let own = may_write(a, a, "Plan", false, &[]).unwrap_err();
        assert_eq!(
            own.message,
            "This is your own Task: say it in your reply instead."
        );
        // A asked B, and B asked C: C answers both by ending its turn.
        for asked in [a, b] {
            let circle = may_write(c, asked, "Plan", false, &[b, a]).unwrap_err();
            assert_eq!(
                circle.message,
                "Task \"Plan\" waits for your answer; finish your turn to answer it."
            );
        }
        let question = may_write(a, b, "Plan", true, &[]).unwrap_err();
        assert_eq!(
            question.message,
            "Task \"Plan\" waits for its Person to answer a Question; \
             write to it once they have."
        );
    }

    #[test]
    fn the_answer_is_the_last_reply_or_how_the_turn_ended() {
        let reply = || Some("Done: 3 files.".to_owned());
        assert_eq!(answer_of(TurnState::Done, None, reply()), "Done: 3 files.");
        assert_eq!(
            answer_of(TurnState::Done, None, None),
            "It ended its turn without a reply."
        );
        assert_eq!(
            answer_of(TurnState::Failed, Some("It broke."), reply()),
            "Its turn ended failed: It broke."
        );
        assert_eq!(
            answer_of(TurnState::Withdrawn, None, None),
            "Its turn ended withdrawn."
        );
        let from = ThreadId::new();
        assert_eq!(
            from_agent(Wrote::Asks, from, "Plan", None, "Count the files."),
            format!(
                "The Agent of Task \"Plan\" ({from}), another Agent of this Project, writes \
                 to you; this is not your Person's word. Your last reply goes back to it when \
                 your turn ends.\n\nCount the files."
            )
        );
        assert_eq!(
            from_agent(Wrote::Tells, from, "Plan", None, "The build is green."),
            format!(
                "The Agent of Task \"Plan\" ({from}), another Agent of this Project, tells \
                 you this; this is not your Person's word. It asks for no reply: none goes \
                 back to it.\n\nThe build is green."
            )
        );
        // Told whoever waits, but not its own Task, nor over a Question,
        // nor once more after [`IN_A_ROW`] tells in a row.
        let to = ThreadId::new();
        let told = [Opener::Tell; IN_A_ROW];
        assert!(may_tell(from, to, "Plan", &told[1..]).is_ok());
        assert!(may_tell(from, from, "Plan", &[]).is_err());
        let stays = may_tell(from, to, "Plan", &told).unwrap_err();
        assert!(stays.message.contains("told 100 times in a row"), "{stays}");
        // Anything else between tells starts the count anew: its Person's
        // word or a turn they try again, an ask and its answer, Banda's
        // news, a turn the Agent began by itself.
        for other in [
            Opener::Person,
            Opener::Retry,
            Opener::Asked,
            Opener::Answered,
            Opener::Told,
            Opener::ByItself,
        ] {
            let mut mixed = told;
            mixed[3] = other;
            assert!(may_tell(from, to, "Plan", &mixed).is_ok(), "{other:?}");
        }
        assert_eq!(
            from_agent(Wrote::Answers, from, "Plan", None, "3 files."),
            format!(
                "The Agent of Task \"Plan\" ({from}), another Agent of this Project, answers \
                 what you wrote to it; this is not your Person's word.\n\n3 files."
            )
        );
    }
}
