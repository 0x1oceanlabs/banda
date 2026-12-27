//! The agents module's decisions and state machines. Pure: no database,
//! clock, randomness or Harness protocol. IDs come in from the caller.
//!
//! Here are a turn's rules, and [`next`] moves it; a message
//! ([`message`]), what an Agent writes to another Thread ([`to_thread`]),
//! a Thread's move to another Project ([`to_project`]) and a Thread's
//! title ([`title`]) have files of their own. A Question's
//! rules are in `questions.rs`, and what a Thread keeps of what a Harness
//! says in `transcript/output.rs`.

use crate::model::{Can, Failure, Lanes, Now, Opener, TurnId, TurnState, TurnView};
use banda_harnesses::Limit;
use banda_kernel::Refusal;
use std::collections::HashMap;

pub mod archive;
pub mod later;
pub mod message;
mod moves;
pub mod prompt;
pub mod title;
pub mod to_project;
pub mod to_thread;
pub use moves::{Event, Step, Then, TurnFacts, next, now};

/// Whether a Person may still change a message, take it back or send it
/// now: only while its turn waits.
pub fn waits(state: TurnState) -> Result<(), Refusal> {
    next(&TurnFacts::of(state), Event::Withdraw).map(drop)
}

/// Whether a waiting message can be changed: one tried again cannot,
/// since a turn already ran it.
pub fn may_change(first: bool) -> Result<(), Refusal> {
    let waiting = TurnFacts {
        first,
        ..TurnFacts::of(TurnState::Queued)
    };
    next(&waiting, Event::Change).map(drop)
}

/// How a turn ended: its state, in plain words why, and what kind of
/// failure it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ending {
    pub state: TurnState,
    pub reason: Option<String>,
    pub failure: Option<Failure>,
    /// Which limit it was, where `failure` is a usage limit, which says it
    /// of the account itself alone.
    pub limit: Limit,
    /// Its Agent's last word was the one for silence ([`message::silence`]).
    pub silent: bool,
}

impl Ending {
    pub fn new(state: TurnState, reason: Option<&str>) -> Ending {
        Ending {
            state,
            reason: reason.map(str::to_owned),
            failure: None,
            limit: Limit::Window,
            silent: false,
        }
    }

    /// A turn the Agent finished.
    pub fn done() -> Ending {
        Ending::new(TurnState::Done, None)
    }

    /// A turn its Person stopped and its Harness did not end within the
    /// grace (ADR 0109, decision 4): the turn's end says so, in its place.
    pub fn unanswered() -> Ending {
        Ending::new(
            TurnState::Stopped,
            Some(
                "The Agent did not stop in time, so Banda ended this turn. The next message starts it again.",
            ),
        )
    }

    /// A turn that ran as the file its Project was restored from was made
    /// (ADR 0184, decision 6): stopped, so it calls no one.
    pub fn restored() -> Ending {
        Ending::new(
            TurnState::Stopped,
            Some(
                "This Project was restored from a backup made while the Agent was working, so this turn was stopped.",
            ),
        )
    }

    /// A turn a restart cut short.
    pub fn cut_short() -> Ending {
        Ending::new(
            TurnState::Interrupted,
            Some("Banda stopped while the Agent worked."),
        )
    }

    /// A turn a restart cut again after Banda went on with it: it stays
    /// cut, with Retry (ADR 0018, decision 4).
    pub fn cut_twice() -> Ending {
        Ending::new(
            TurnState::Interrupted,
            Some("A restart cut this turn twice in a row."),
        )
    }

    pub fn failed(reason: impl Into<String>, failure: Option<Failure>) -> Ending {
        Ending {
            state: TurnState::Failed,
            reason: Some(reason.into()),
            failure,
            limit: Limit::Window,
            silent: false,
        }
    }

    /// A spent window learns when it resets, `at`, if it does not know. That
    /// is of no other limit: a hold would last till a window's reset, days
    /// after its bill was paid.
    pub fn resets(mut self, at: Option<i64>) -> Ending {
        if let (Limit::Window | Limit::Models(_), Some(Failure::UsageLimit { until, .. })) =
            (&self.limit, &mut self.failure)
        {
            *until = until.or(at);
        }
        self
    }
}

/// Whether a Thread may be forked at the end of `turn`, one of its `turns`
/// (`Event::Fork`), or go back to before its message (`Event::Rewind`),
/// while its `lanes` are as they are (ADR 0027; ADR 0103, Open questions).
pub fn may_go_from(
    event: Event,
    turn: TurnId,
    turns: &[TurnView],
    openers: &HashMap<TurnId, Opener>,
    lanes: Lanes,
) -> Result<(), Refusal> {
    let (_, found) = facts(turns, openers, false, lanes)
        .find(|(one, _)| one.id == turn)
        .ok_or_else(|| Refusal::not_found("There is no such turn."))?;
    next(&found, event).map(drop)
}

/// Whether `turn`, one of its Thread's `turns` that `opener` opened, goes
/// again: a Person asked for it, or a usage limit stopped it, it failed or
/// was cut short, its Harness did not refuse it, and nothing came after it.
/// One whose message went again already leaves nothing to do: `false`, as
/// `mkdir -p` answers.
pub fn retry(turns: &[TurnView], turn: TurnId, opener: Opener) -> Result<bool, Refusal> {
    let found = (turns.iter().find(|one| one.id == turn))
        .ok_or_else(|| Refusal::not_found("There is no such turn."))?;
    let at = position(turns, turn);
    if at.again {
        return Ok(false);
    }
    let facts = TurnFacts {
        latest: at.latest,
        by_notice: opener.by_notice(),
        by_itself: opener.by_itself(),
        ..own(Some(found))
    };
    next(&facts, Event::Retry).map(|_| true)
}

/// What a turn says of itself to the rules: its state, whether its Harness
/// refused it, and whether its Thread's session holds it. One not among its Thread's turns yet is new: it
/// waits.
fn own(turn: Option<&TurnView>) -> TurnFacts {
    turn.map_or(TurnFacts::of(TurnState::Queued), |turn| TurnFacts {
        refused: turn.failure == Some(Failure::REFUSED),
        limited: matches!(turn.failure, Some(Failure::UsageLimit { .. })),
        forgotten: turn.forgotten,
        ..TurnFacts::of(turn.state)
    })
}

/// Where a turn stands among its Thread's turns, as its rules need it.
pub struct Position {
    /// No turn ran its message before it: one tried again has a turn
    /// before it.
    pub first: bool,
    /// None that ran came after it, and its message waits for no other.
    pub latest: bool,
    /// A turn after it runs its message, or waits to: it went again.
    pub again: bool,
    /// It is its Thread's first: going back to before it needs nothing of
    /// a session.
    pub opens: bool,
}

/// Where `turn` stands among `turns`, in the order they were made. A turn
/// taken back counts for nothing.
pub fn position(turns: &[TurnView], turn: TurnId) -> Position {
    let counted = || turns.iter().filter(|t| t.state != TurnState::Withdrawn);
    let Some(found) = counted().find(|t| t.id == turn) else {
        return Position {
            first: false,
            latest: false,
            again: false,
            opens: false,
        };
    };
    let first = counted().find(|t| t.message == found.message);
    // One stopped as it waited never ran: the turn before it is still the
    // latest, and its message did not go again.
    let mut after = counted()
        .skip_while(|t| t.id != turn)
        .skip(1)
        .filter(|t| t.state != TurnState::Stopped || t.started.is_some());
    let again = after.clone().any(|t| t.message == found.message);
    let ran = after.any(|t| t.state != TurnState::Queued);
    Position {
        first: first.map(|t| t.id) == Some(turn),
        latest: found.state != TurnState::Queued && !again && !ran,
        again,
        opens: counted().next().map(|t| t.id) == Some(turn),
    }
}

/// What the rules know of each of a Thread's `turns`, in the order they
/// were made, who opened each in `openers`, its `lanes` as they are.
fn facts<'a>(
    turns: &'a [TurnView],
    openers: &'a HashMap<TurnId, Opener>,
    held: bool,
    lanes: Lanes,
) -> impl Iterator<Item = (&'a TurnView, TurnFacts)> {
    let works = Works::of(turns, openers, held, lanes);
    turns.iter().map(move |turn| {
        let opener = opener_of(openers, turn.id);
        (
            turn,
            works.facts(own(Some(turn)), opener, position(turns, turn.id)),
        )
    })
}

/// What the rules know of `turn`, opened by `opener` and asked to stop if
/// `stopping`, among its Thread's `turns`, who opened each in `openers`,
/// its `lanes` as they are. A turn not among them yet is new: it waits.
pub fn known(
    turns: &[TurnView],
    openers: &HashMap<TurnId, Opener>,
    held: bool,
    lanes: Lanes,
    turn: TurnId,
    opener: Opener,
    stopping: bool,
) -> TurnFacts {
    let found = own(turns.iter().find(|one| one.id == turn));
    TurnFacts {
        stopping,
        ..Works::of(turns, openers, held, lanes).facts(found, opener, position(turns, turn))
    }
}

fn opener_of(openers: &HashMap<TurnId, Opener>, turn: TurnId) -> Opener {
    openers.get(&turn).copied().unwrap_or(Opener::Person)
}

/// What the rules know of a Thread, whichever of its turns they look at:
/// whether its queue is held, whether a turn runs, whose, whether one
/// waits, and whether its sub-agents work.
#[derive(Clone, Copy)]
struct Works {
    held: bool,
    works: bool,
    own_works: bool,
    waits: bool,
    lanes: Lanes,
}

impl Works {
    fn of(
        turns: &[TurnView],
        openers: &HashMap<TurnId, Opener>,
        held: bool,
        lanes: Lanes,
    ) -> Works {
        let running = turns.iter().find(|turn| turn.state == TurnState::Running);
        Works {
            held,
            works: running.is_some(),
            own_works: running.is_some_and(|turn| opener_of(openers, turn.id).by_itself()),
            waits: turns.iter().any(|turn| turn.state == TurnState::Queued),
            lanes,
        }
    }

    /// What the rules know of one of its turns, which says `own` of
    /// itself, opened by `opener`, standing at `position`.
    fn facts(self, own: TurnFacts, opener: Opener, position: Position) -> TurnFacts {
        TurnFacts {
            by_itself: opener.by_itself(),
            by_notice: opener.by_notice(),
            by_person: opener.by_person(),
            first: position.first,
            latest: position.latest,
            opens: position.opens,
            held: self.held,
            works: self.works,
            own_works: self.own_works,
            waits: self.waits,
            lanes: self.lanes.work,
            lanes_direct: self.lanes.direct,
            ..own
        }
    }
}

/// What a Person may do with each of a Thread's turns now (ADR 0014,
/// decision 2), its `lanes` as they are: what [`next`] accepts of a
/// Person, and whether a message sent `now` reaches the Agent as the turn
/// that runs works ([`now`]). A `closed` Task, as [`crate::marks::shut`]
/// says, is not run again, reached nor cut back (#3425).
pub fn can(
    turns: &mut [TurnView],
    openers: &HashMap<TurnId, Opener>,
    (held, closed): (bool, bool),
    lanes: Lanes,
    now: Now,
) {
    let reaches = !closed && matches!(now, Now::Joins | Now::TakesOver);
    let can: Vec<Can> = facts(turns, openers, held, lanes)
        .map(|(_, facts)| {
            let facts = TurnFacts { closed, ..facts };
            let takes = |event| next(&facts, event).is_ok();
            Can {
                stop: takes(Event::Stop),
                retry: takes(Event::Retry),
                edit: takes(Event::Change),
                withdraw: takes(Event::Withdraw),
                steer: reaches && facts.state == TurnState::Running,
                fork: takes(Event::Fork),
                rewind: takes(Event::Rewind),
            }
        })
        .collect();
    for (turn, can) in turns.iter_mut().zip(can) {
        turn.can = can;
    }
}

/// Refused for its Person's main Arc, which is never `what`: archived,
/// deleted nor turned back into a Task (ADR 0187).
pub fn kept(main: bool, what: &str) -> Result<(), Refusal> {
    match main {
        true => Err(Refusal::forbidden(format!(
            "This is your Person's main Arc: it is never {what}."
        ))),
        false => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ItemId;
    use banda_harnesses::model::AccountStop;

    fn turn(message: ItemId, state: TurnState) -> TurnView {
        TurnView {
            id: TurnId::new(),
            message,
            state,
            place: None,
            reason: None,
            failure: None,
            started: None,
            ended: None,
            harness: None,
            plan: false,
            by_person: true,
            requeued: false,
            forgotten: false,
            silent: false,
            can: Can::default(),
        }
    }

    /// The window held this rule too until ADR 0170's last step (#4140).
    #[test]
    fn a_failed_turn_goes_again_past_messages_that_wait_or_were_taken_back() {
        let asked = ItemId::new();
        let mut turns = vec![
            turn(asked, TurnState::Failed),
            turn(ItemId::new(), TurnState::Queued),
            turn(ItemId::new(), TurnState::Withdrawn),
        ];
        let none = HashMap::new();
        can(
            &mut turns,
            &none,
            (true, false),
            Lanes::default(),
            Now::Stopping,
        );
        assert!(turns[0].can.retry, "nothing began after it");
        turns.push(turn(asked, TurnState::Queued));
        can(
            &mut turns,
            &none,
            (true, false),
            Lanes::default(),
            Now::Stopping,
        );
        assert!(!turns[0].can.retry, "its message goes again already");
        // That one stopped as it waited never ran: it goes again still.
        turns[3].state = TurnState::Stopped;
        let failed = turns[0].id;
        assert_eq!(retry(&turns, failed, Opener::Person), Ok(true));
        assert!(position(&turns, failed).latest);
        turns[3].started = Some(1);
        assert_eq!(retry(&turns, failed, Opener::Person), Ok(false), "it ran");
    }

    #[test]
    fn a_person_may_do_with_each_turn_what_its_commands_allow() {
        let (asked, again) = (ItemId::new(), ItemId::new());
        let mut turns = vec![
            turn(asked, TurnState::Failed),
            turn(again, TurnState::Done),
            turn(again, TurnState::Queued),
            turn(ItemId::new(), TurnState::Running),
        ];
        let own = HashMap::from([(turns[3].id, Opener::ByItself)]);
        can(
            &mut turns,
            &own,
            (false, false),
            Lanes::default(),
            Now::TakesOver,
        );
        let [failed, done, retried, by_itself] = [0, 1, 2, 3].map(|i| turns[i].can);
        assert!(!failed.retry, "a turn began after it");
        assert!(!done.stop && !done.retry);
        assert!(
            retried.stop && retried.withdraw && !retried.edit,
            "a turn ran its message"
        );
        assert!(
            by_itself.stop && by_itself.steer && !by_itself.retry,
            "the Agent went on by itself: a message sent now takes it over"
        );
        can(
            &mut turns,
            &own,
            (false, false),
            Lanes::default(),
            Now::Asks,
        );
        assert!(!turns[3].can.steer, "it asks its Person first");
        // Closed for everyone, or a side chat of one (#3425): nothing new.
        let closed = (false, true);
        can(&mut turns, &own, closed, Lanes::default(), Now::TakesOver);
        assert!(
            !turns[3].can.steer && turns[3].can.stop,
            "it takes nothing new"
        );
    }

    #[test]
    fn a_turn_its_session_does_not_hold_is_neither_forked_nor_gone_back_to_but_the_first() {
        let mut turns = [true, true, false].map(|forgotten| TurnView {
            forgotten,
            ..turn(ItemId::new(), TurnState::Done)
        });
        let (openers, lanes) = (HashMap::new(), Lanes::default());
        can(&mut turns, &openers, (false, false), lanes, Now::Starts);
        for (at, turn) in turns.iter().enumerate() {
            let held = !turn.forgotten;
            let back = held || at == 0;
            assert_eq!((turn.can.fork, turn.can.rewind), (held, back));
            for (event, may) in [(Event::Fork, held), (Event::Rewind, back)] {
                let went = may_go_from(event, turn.id, &turns, &openers, lanes);
                assert_eq!(went.is_ok(), may);
            }
        }
    }

    #[test]
    fn can_takes_fork_and_rewind_while_a_lane_works() {
        let mut turns = vec![
            turn(ItemId::new(), TurnState::Done),
            turn(ItemId::new(), TurnState::Stopped),
        ];
        let openers = HashMap::new();
        can(
            &mut turns,
            &openers,
            (false, false),
            Lanes::default(),
            Now::Starts,
        );
        assert!(turns.iter().all(|turn| turn.can.fork && turn.can.rewind));
        let at_work = Lanes {
            work: true,
            direct: false,
        };
        can(&mut turns, &openers, (false, false), at_work, Now::Starts);
        for turn in &turns {
            assert!(!turn.can.fork && !turn.can.rewind, "{:?}", turn.state);
            assert!(!turn.can.stop, "Stop is not this step's");
        }
        let id = turns[0].id;
        for event in [Event::Fork, Event::Rewind] {
            let may = |lanes| may_go_from(event.clone(), id, &turns, &openers, lanes);
            assert!(may(at_work).is_err() && may(Lanes::default()).is_ok());
        }
    }

    #[test]
    fn a_usage_limit_learns_when_it_resets_and_nothing_else_does() {
        let account = None;
        let spent = |until| Failure::UsageLimit { until, account };
        let limit = |until| Ending::failed("Limit.", Some(spent(until)));
        assert_eq!(limit(None).resets(Some(5)).failure, Some(spent(Some(5))));
        assert_eq!(
            limit(Some(3)).resets(Some(5)).failure,
            Some(spent(Some(3))),
            "what the failure itself says wins"
        );
        for limit in [Limit::Brief, Limit::Account(AccountStop::OnHold)] {
            let other = spent(None);
            let ended = Ending {
                limit: limit.clone(),
                ..Ending::failed("On hold.", Some(other))
            };
            assert_eq!(ended.resets(Some(5)).failure, Some(other), "{limit:?}");
        }
        let other = Ending::failed("Down.", Some(Failure::PROVIDER)).resets(Some(5));
        assert_eq!(other.failure, Some(Failure::PROVIDER));
    }
}
