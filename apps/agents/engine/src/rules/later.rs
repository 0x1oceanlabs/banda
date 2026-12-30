//! A Later's rules (ADR 0074): when a Thread may be put off, and what
//! wakes one before its time. Pure: the caller brings the time.

use crate::model::{Fact, Failure, Later, Until, Wake, WokeSeen};
use banda_kernel::{Participant, PersonId, Refusal};
use banda_look::later::LONGEST;

/// Whether a Thread may be put off until `until` at `now`. One that asks
/// may (ADR 0098, decision 11): its Agent waits, and it comes back with
/// the same question; a new call still wakes it early. One put off until
/// its turn ends needs a turn that `works`, and none sleeps longer than a
/// year. Only a Person puts one off Someday (decision 12), or so that it
/// goes on by itself (`resumes`, decision 8), or one that asks: its Agent
/// would hide its own question.
pub fn may_put_off(
    by: Participant,
    asks: bool,
    works: bool,
    resumes: bool,
    until: Until,
    now: i64,
) -> Result<(), Refusal> {
    let agent = by.agent().is_some();
    if asks && agent {
        return Err(Refusal::conflict(
            "Your Person has yet to answer: a Task that asks is theirs to put off.",
        ));
    }
    if resumes && agent {
        return Err(Refusal::forbidden(
            "An Agent's Later starts no turn: only its Person's goes on by itself.",
        ));
    }
    match until {
        Until::Someday if agent => {
            Err(Refusal::forbidden("Only a Person puts a Task off Someday."))
        }
        Until::At(at) if at <= now => Err(Refusal::invalid("That time has passed.")),
        Until::At(at) if at.saturating_sub(now) > LONGEST => {
            Err(Refusal::invalid("A Later lasts a year at most."))
        }
        Until::Done if !works => Err(Refusal::conflict(
            "Only a Task at work can be put off until it is done.",
        )),
        _ => Ok(()),
    }
}

/// Whether a Thread sleeps at `now` under `later`: nothing woke it, and
/// its time has not come.
pub fn asleep(later: &Later, now: i64) -> bool {
    // Until done and Someday keep no time, and sleep on.
    later.woke.is_none() && later.until.is_none_or(|until| until > now)
}

/// Whether a Thread under `later` woke by itself at `now`: its time
/// came, or what calls its Person woke it early. One its Person woke, by
/// hand or by writing to it, did not: they know already.
pub fn woke_by_itself(later: &Later, now: i64) -> bool {
    match later.woke {
        Some(woke) => !matches!(woke.by, Wake::Woken | Wake::Message),
        None => !asleep(later, now),
    }
}

/// Whether its Person seeing `seen` of a Thread under `later` at `now`
/// marks anything: it woke by itself, and the mark moves forward.
pub fn sees(later: &Later, seen: WokeSeen, now: i64) -> bool {
    woke_by_itself(later, now) && later.woke_seen.is_none_or(|was| seen > was)
}

/// Whether `later` is its Person's own while nothing woke it: one that
/// goes on by itself (ADR 0074, decision 8) or Someday (ADR 0098,
/// decision 12). While it is, only they change it or wake it.
fn persons_own(later: &Later) -> bool {
    matches!(later.by, Participant::Person(_))
        && later.woke.is_none()
        && (later.resume.is_some() || later.someday)
}

/// Whether `author` may end `later`: an Agent, none that is its Person's
/// own ([`persons_own`]).
pub fn may_end(author: Participant, later: &Later) -> Result<(), Refusal> {
    if author.agent().is_some() && persons_own(later) {
        return Err(Refusal::forbidden(
            "A Person put this Task off to go on by itself, or Someday: only a Person changes \
             that Later, or archives the Task meanwhile.",
        ));
    }
    Ok(())
}

/// What `fact`, by `author`, would wake a put-off Thread for: what
/// calls its Person, or the end of a turn. Most facts, as a reply that
/// grows, wake nothing, and need no look at a Later.
pub fn wake_of(fact: &Fact, author: Participant) -> Option<Wake> {
    match fact {
        Fact::QuestionAsked { .. } => Some(Wake::Question),
        // One its Harness refused declined its Person's command: no failure.
        Fact::TurnEnded { state, failure, .. }
            if state.failed() && *failure != Some(Failure::REFUSED) =>
        {
            Some(Wake::Failure)
        }
        // A message taken back never began a turn.
        Fact::TurnEnded { state, .. } if !state.withdrawn() => Some(Wake::Done),
        // Its Person writes to it, or answers what it asked.
        Fact::MessagePosted { .. }
        | Fact::MessageSteered { .. }
        | Fact::QuestionAnswered { .. }
            if matches!(author, Participant::Person(_)) =>
        {
            Some(Wake::Message)
        }
        _ => None,
    }
}

/// Whether `by`, as `author` says, wakes `person`'s `later` of a Thread
/// at `now`: it sleeps; the end of a turn wakes only one put off until it
/// is done, the end of what it waited on only one its Agent put off (ADR
/// 0159) and none that goes on by itself (#5609), and a message only its
/// writer's own and one an Agent put off, which whoever writes to it wakes
/// (#3425).
pub fn wakes(later: &Later, (by, author): (Wake, Participant), person: PersonId, now: i64) -> bool {
    let agents = later.by.agent().is_some();
    asleep(later, now)
        && match by {
            Wake::Done => later.ends() == Until::Done,
            Wake::Waited => agents && later.resume.is_none(),
            Wake::Message => author == Participant::Person(person) || agents,
            _ => true,
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ItemId, TurnId, TurnState, Woke};
    use banda_kernel::{AgentId, PersonId};

    const NOW: i64 = 1_000;

    fn until(until: Option<i64>) -> Later {
        Later {
            at: NOW - 10,
            by: Participant::Person(PersonId::new()),
            until,
            someday: false,
            woke: None,
            resume: None,
            woke_seen: None,
            news: false,
        }
    }

    fn someday() -> Later {
        Later {
            someday: true,
            ..until(None)
        }
    }

    fn ended(state: TurnState) -> Fact {
        Fact::TurnEnded {
            turn: TurnId::new(),
            state,
            reason: None,
            failure: None,
            note: None,
            changed_lines: None,
            into_wait: false,
            silent: false,
        }
    }

    fn posted() -> Fact {
        Fact::MessagePosted {
            item: ItemId::new(),
            turn: TurnId::new(),
            text: "hi".into(),
            images: Vec::new(),
            answers: false,
            tells: false,
            from: None,
            question: None,
            replies: None,
            draft: None,
            by_person: true,
        }
    }

    #[test]
    fn a_time_gone_or_past_a_year_cannot_be_put_off_to_nor_by_an_agent_someday_or_asking() {
        let person = Participant::Person(PersonId::new());
        let agent = Participant::Agent(AgentId::new());
        assert!(may_put_off(person, false, false, false, Until::At(NOW + 1), NOW).is_ok());
        assert!(may_put_off(person, false, false, false, Until::At(NOW), NOW).is_err());
        assert!(may_put_off(person, false, true, false, Until::Done, NOW).is_ok());
        assert!(
            may_put_off(person, false, false, false, Until::Done, NOW).is_err(),
            "until done needs work"
        );
        assert!(may_put_off(person, false, false, false, Until::Someday, NOW).is_ok());
        assert!(may_put_off(agent, false, false, false, Until::Someday, NOW).is_err());
        assert!(may_put_off(agent, false, false, false, Until::At(NOW + 1), NOW).is_ok());
        let goes_on = |by| may_put_off(by, false, false, true, Until::At(NOW + 1), NOW);
        assert!(goes_on(person).is_ok() && goes_on(agent).is_err());
        assert!(
            may_put_off(person, true, true, false, Until::Done, NOW).is_ok(),
            "decision 11"
        );
        assert!(may_put_off(agent, true, true, false, Until::Done, NOW).is_err());
        assert!(may_put_off(person, false, false, false, Until::At(NOW + LONGEST), NOW).is_ok());
        for later in [NOW + LONGEST + 1, i64::MAX] {
            assert!(
                may_put_off(person, false, false, false, Until::At(later), NOW).is_err(),
                "a year at most"
            );
        }
    }

    #[test]
    fn someday_sleeps_through_any_time_and_the_end_of_a_turn() {
        let later = someday();
        assert_eq!(later.ends(), Until::Someday);
        assert!(asleep(&later, i64::MAX));
        let (person, agent) = (PersonId::new(), Participant::Agent(AgentId::new()));
        assert!(!wakes(&later, (Wake::Done, agent), person, NOW));
        assert!(wakes(&later, (Wake::Question, agent), person, NOW));
        assert!(wakes(&later, (Wake::Woken, agent), person, NOW));
    }

    #[test]
    fn only_the_persons_later_that_goes_on_or_someday_is_their_own() {
        let turn = Some(TurnId::new());
        let going = Later {
            resume: turn,
            ..until(Some(NOW + 60))
        };
        assert!(persons_own(&going));
        assert!(persons_own(&someday()));
        assert!(!persons_own(&until(Some(NOW + 60))), "it only sleeps");
        let woken = Woke {
            at: NOW,
            by: Wake::Message,
        };
        let woke = Later {
            woke: Some(woken),
            ..going.clone()
        };
        assert!(!persons_own(&woke), "woken, it goes on no more");
        let agents = Later {
            by: Participant::Agent(AgentId::new()),
            ..going
        };
        assert!(!persons_own(&agents), "an Agent's starts no turn");
        let (person, agent) = (
            Participant::Person(PersonId::new()),
            Participant::Agent(AgentId::new()),
        );
        assert!(may_end(person, &someday()).is_ok() && may_end(agent, &someday()).is_err());
        assert!(may_end(agent, &agents).is_ok());
    }

    #[test]
    fn it_sleeps_until_its_time_or_what_woke_it() {
        assert!(asleep(&until(Some(NOW + 1)), NOW));
        assert!(!asleep(&until(Some(NOW)), NOW), "its time came");
        assert!(asleep(&until(None), NOW + 1_000_000));
        let woken = Later {
            woke: Some(Woke {
                at: NOW,
                by: Wake::Woken,
            }),
            ..until(None)
        };
        assert!(!asleep(&woken, NOW));
    }

    #[test]
    fn what_woke_by_itself_is_seen_once_then_dismissed() {
        let timed = until(Some(NOW + 60));
        assert!(!woke_by_itself(&timed, NOW), "it sleeps");
        assert!(woke_by_itself(&timed, NOW + 60), "its time came");
        assert!(!sees(&timed, WokeSeen::Seen, NOW), "nothing to see yet");
        assert!(sees(&timed, WokeSeen::Seen, NOW + 60));
        let seen = Later {
            woke_seen: Some(WokeSeen::Seen),
            ..timed.clone()
        };
        assert!(!sees(&seen, WokeSeen::Seen, NOW + 60), "seen once");
        assert!(sees(&seen, WokeSeen::Dismissed, NOW + 60), "then dismissed");
        let dismissed = Later {
            woke_seen: Some(WokeSeen::Dismissed),
            ..timed.clone()
        };
        assert!(!sees(&dismissed, WokeSeen::Seen, NOW + 60), "never back");
        for (by, itself) in [
            (Wake::Question, true),
            (Wake::Failure, true),
            (Wake::Done, true),
            (Wake::Waited, true),
            (Wake::Message, false),
            (Wake::Woken, false),
        ] {
            let woke = Later {
                woke: Some(Woke { at: NOW, by }),
                ..timed.clone()
            };
            assert_eq!(woke_by_itself(&woke, NOW), itself, "{by:?}");
        }
    }

    /// What `fact` by `author` wakes a Thread under its Person's `later`
    /// for: the Person who writes, as here, its one.
    fn woken(later: &Later, fact: &Fact, author: Participant, now: i64) -> Option<Wake> {
        let person = match author {
            Participant::Person(person) => person,
            _ => PersonId::new(),
        };
        wake_of(fact, author).filter(|by| wakes(later, (*by, author), person, now))
    }

    /// A message wakes the Later of the Person who writes it, and one an
    /// Agent put off, which whoever writes to it wakes; not another
    /// Person's own (#3425).
    #[test]
    fn a_message_wakes_its_writers_later_and_one_an_agent_set() {
        let (writer, other) = (PersonId::new(), PersonId::new());
        let by = (Wake::Message, Participant::Person(writer));
        let theirs = until(Some(NOW + 60));
        assert!(wakes(&theirs, by, writer, NOW));
        assert!(!wakes(&theirs, by, other, NOW));
        let agents = Later {
            by: Participant::Agent(AgentId::new()),
            ..theirs
        };
        assert!(wakes(&agents, by, other, NOW));
        // The end of what it waited on wakes one an Agent put off, and none
        // that goes on by itself (#5609).
        let waited = (Wake::Waited, agents.by);
        assert!(wakes(&agents, waited, other, NOW));
        let goes_on = Later {
            resume: Some(TurnId::new()),
            ..agents
        };
        assert!(!wakes(&goes_on, waited, other, NOW));
        // Anything else wakes everyone's.
        let asked = (Wake::Question, Participant::Agent(AgentId::new()));
        assert!(wakes(&until(Some(NOW + 60)), asked, other, NOW));
    }

    #[test]
    fn what_calls_its_person_wakes_it_and_the_rest_lets_it_sleep() {
        let person = Participant::Person(PersonId::new());
        let agent = Participant::Agent(AgentId::new());
        let timed = until(Some(NOW + 60));
        let asked = Fact::QuestionAsked {
            item: ItemId::new(),
            turn: TurnId::new(),
            title: "Run it?".into(),
            choices: Vec::new(),
            form: None,
            plan: None,
            sub: None,
            asker: None,
            held: None,
            crew: None,
            start: None,
            app: None,
            moves_to: None,
            about: None,
            on: None,
            note: None,
        };
        assert_eq!(woken(&timed, &asked, agent, NOW), Some(Wake::Question));
        let failed = ended(TurnState::Failed);
        assert_eq!(woken(&timed, &failed, agent, NOW), Some(Wake::Failure));
        assert_eq!(woken(&timed, &ended(TurnState::Done), agent, NOW), None);
        assert_eq!(woken(&timed, &posted(), person, NOW), Some(Wake::Message));
        assert_eq!(
            woken(&timed, &posted(), agent, NOW),
            None,
            "another Task's Agent writing to it is not its Person"
        );
        assert_eq!(
            woken(&timed, &asked, agent, NOW + 60),
            None,
            "awake once its time came"
        );
        let delta = Fact::ReplyGrew {
            item: ItemId::new(),
            turn: TurnId::new(),
            text: "more".into(),
            sub: None,
            points: None,
        };
        assert_eq!(wake_of(&delta, agent), None, "a reply that grows");
    }

    #[test]
    fn until_done_any_end_of_a_turn_wakes_it() {
        let agent = Participant::Agent(AgentId::new());
        let done = until(None);
        let end = |state| woken(&done, &ended(state), agent, NOW);
        assert_eq!(end(TurnState::Done), Some(Wake::Done));
        assert_eq!(end(TurnState::Stopped), Some(Wake::Done));
        assert_eq!(
            end(TurnState::Failed),
            Some(Wake::Failure),
            "a failure says so"
        );
        assert_eq!(end(TurnState::Withdrawn), None);
    }
}
