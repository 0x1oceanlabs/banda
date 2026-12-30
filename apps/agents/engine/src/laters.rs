//! A Thread put away until a time, until the turn that runs ends, or
//! Someday (ADR 0074; ADR 0098, decisions 11 and 12). Each Person keeps
//! their own Later of a Thread (#3425), on its host, so every window,
//! machine and Agent of theirs sees the same one; `marks.rs` writes it.
//! Whether it still sleeps is worked out from it
//! ([`crate::rules::later`]): what calls its Person wakes it early as that
//! fact is written ([`heard`]), and its time wakes it on the host
//! ([`crate::time_comes`]); a reader whose clock is ahead of that fact
//! takes it as awake already. What wakes a Later walks every Person's.
use crate::marks::{Caller, set_later};
use crate::model::{Body, Fact, Later, ThreadId, TurnId, Until, Wake, Woke, WokeSeen};
use crate::rules::later::{asleep, may_end, may_put_off, sees, wake_of, wakes};
use crate::starters::whose;
use crate::wakes::put_off;
use crate::{emit, rules, store, waits};
use banda_kernel::{Error, Participant, PersonId, Refusal, Tx};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

// What `later` is asked: a Task, and until when. No doc: each Agent would
// pay for it.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct LaterAsk {
    /// The Task's ID, as `tasks` lists it; an Agent's own by default.
    #[serde(default, rename = "task", alias = "thread")]
    #[ts(optional, rename = "thread")]
    pub thread: Option<ThreadId>,
    /// How long it sleeps: `30m`, `2h`, `1d`.
    #[serde(default)]
    #[ts(optional)]
    pub after: Option<String>,
    /// Or when it comes back, in milliseconds since the epoch.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub until: Option<i64>,
    /// Someday: no time, and it never wakes by itself; a Person's only
    /// (ADR 0098, decision 12).
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    #[schemars(skip)]
    pub someday: bool,
    /// As `until` comes, its latest turn, failed, goes again, as after a
    /// usage limit resets (ADR 0074, decision 8).
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    #[schemars(skip)]
    pub resume: bool,
    /// Go on as with `resume`, but only with this failed turn. Undo
    /// names the one its Person asked to try again (#5101).
    #[serde(default, deserialize_with = "banda_kernel::present")]
    #[ts(optional)]
    #[schemars(skip)]
    pub resume_turn: Option<TurnId>,
}

/// What `agents.see_woke` is asked: a Thread, and whether its Person
/// dismissed that it woke, or only saw it.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct SeeWokeAsk {
    /// The Thread's ID, as `threads` lists it.
    pub thread: ThreadId,
    /// `seen`, as they look at it, or `dismissed`, as they dismiss its
    /// Pane's line.
    pub seen: WokeSeen,
}

/// What `wake` is asked: a Task.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct WakeAsk {
    /// The Task's ID, as `tasks` lists it; an Agent's own by default.
    #[serde(default, rename = "task", alias = "thread")]
    #[ts(optional, rename = "thread")]
    pub thread: Option<ThreadId>,
}

/// Puts off `thread` for `by`'s Person ([`whose`]), in place of a Later
/// they had, even while it asks (ADR 0098, decision 11), as `author`
/// says. An Agent puts off only its own
/// Thread, never Someday or so that it goes on by itself, nor one
/// its Person put off so.
pub fn later(tx: &mut Tx<'_>, (author, by): Caller, ask: LaterAsk) -> Result<(), Error> {
    let thread = thread_of(tx, author, ask.thread)?;
    let person = whose(tx.sql(), by, thread)?;
    may_touch(tx, author, person, thread)?;
    let at = tx.now();
    let ends = until_of(at, &ask)?;
    let works = store::running(tx.sql(), thread)?.is_some();
    let asks = store::asks(tx.sql(), thread)?;
    let resumes = ask.resume || ask.resume_turn.is_some();
    may_put_off(author, asks, works, resumes, ends, at)?;
    let resume = match resumes {
        false => None,
        true => Some(resumed(tx, thread, ends, ask.resume_turn)?),
    };
    // Put off, an archived Thread leaves Archive, whoever put it off (ADR
    // 0074, decision 4), and its Person's own (#3425); one closed for
    // everyone is reopened first.
    crate::marks::open(tx.sql(), thread)?;
    for whose in [None, Some(person)] {
        crate::marks::unarchived(tx, author, (thread, whose))?;
    }
    let (until, someday) = ends.kept();
    let later = Later {
        at,
        by: author,
        until,
        someday,
        woke: None,
        resume,
        woke_seen: None,
        news: false,
    };
    keep(tx, author, (thread, person), &later)
}

/// Keeps `later` as `person`'s of `thread`, and says so.
pub(crate) fn keep(
    tx: &mut Tx<'_>,
    author: Participant,
    (thread, person): (ThreadId, PersonId),
    later: &Later,
) -> Result<(), Error> {
    write(tx, (thread, person), later)?;
    let fact = Fact::ThreadLater {
        thread,
        until: later.until,
        someday: later.someday,
        resume: later.resume,
        person: Some(person),
    };
    emit(tx, author, thread, &fact)
}

/// Writes `later` as `person`'s of `thread`; an Arc it stops no more is told
/// what waited (`wakes::put_off`). That news waits stays kept until it is
/// told, or a turn takes it ([`takes_news`]), over another Later too.
fn write(
    tx: &mut Tx<'_>,
    (thread, person): (ThreadId, PersonId),
    later: &Later,
) -> Result<(), Error> {
    let ends = put_off::ends(tx, (thread, person), later)?;
    let was = store::later(tx.sql(), thread, person)?;
    let later = Later {
        news: was.is_some_and(|was| was.news),
        ..later.clone()
    };
    set_later(tx.sql(), thread, person, &later)?;
    match ends {
        true => put_off::awake(tx, thread),
        false => Ok(()),
    }
}

/// Whether a message takes the lines that wait in `thread` with it: one that
/// waits its turn, or whose turn starts and was sent after them. No command
/// does, nor an answer. One steered into a turn takes them as it goes in, if
/// it does, and what is told then finds none (`waits::takes_waiting`).
pub(crate) fn takes_lines(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let mut turns = store::queued(sql, thread)?;
    if let Some(runs) = store::running(sql, thread)?
        && store::notices_before(sql, thread, runs.message)?
    {
        turns.push(runs);
    }
    for turn in turns {
        let item = store::item(sql, turn.message)?;
        let body = item.map(|(_, item)| item.body);
        if matches!(body, Some(Body::Message { text, .. }) if !text.starts_with('/')) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether news waits in `thread` that no Later holds: it is told. Asked as
/// what was to take it may not have: a message taken back, or a turn that
/// ended. Not as it leaves the Archive, as Undo puts it off again after that:
/// its lines wait there for its next message.
pub(crate) fn left_waiting(tx: &mut Tx<'_>, thread: ThreadId) -> Result<(), Error> {
    let laters = store::laters(tx.sql(), thread)?;
    if laters.iter().any(|(_, later)| later.news)
        && !put_off::stopped(tx.sql(), thread)?
        && !takes_lines(tx.sql(), thread)?
    {
        waits::tell_left(tx, thread)?;
    }
    Ok(())
}

/// Whether news waits in `thread` since its Person put it off, which is told
/// now, or taken by a turn: it waits no more.
pub(crate) fn takes_news(tx: &mut Tx<'_>, thread: ThreadId) -> Result<bool, Error> {
    set_news(tx, thread, false, |_| true)
}

/// Keeps that news waits in `thread`, an Arc its Person put off, for it to
/// wake.
pub(crate) fn news_waits(tx: &mut Tx<'_>, thread: ThreadId) -> Result<(), Error> {
    set_news(tx, thread, true, Later::stops).map(drop)
}

/// Writes in each Later `of` `thread` whether `news` waits for it. Whether
/// that changed any.
fn set_news(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    news: bool,
    of: impl Fn(&Later) -> bool,
) -> Result<bool, Error> {
    let mut changed = false;
    for (person, later) in store::laters(tx.sql(), thread)? {
        if of(&later) && later.news != news {
            set_later(tx.sql(), thread, person, &Later { news, ..later })?;
            changed = true;
        }
    }
    Ok(changed)
}

/// `thread` is at rest: a failed turn a Later of it was to go on with goes
/// on by itself no more, though the Task still wakes for its Person at its
/// time, and one put off until its turn ends is put off no more, as if
/// they woke it.
pub(crate) fn rests(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<(), Error> {
    let now = tx.now();
    for (person, mut later) in store::laters(tx.sql(), thread)? {
        if later.woke.is_some() {
            continue;
        }
        if later.ends() == Until::Done {
            let by = Wake::Woken;
            woke(tx, author, (thread, person), later, Woke { at: now, by })?;
        } else if later.resume.take().is_some() {
            keep(tx, author, (thread, person), &later)?;
        }
    }
    Ok(())
}

/// When a Later asked at `now` ends: `after` a while, at `until`,
/// Someday, or with none of them, when the turn that runs ends.
fn until_of(now: i64, ask: &LaterAsk) -> Result<Until, Refusal> {
    match (ask.after.as_deref(), ask.until, ask.someday) {
        (Some(after), None, false) => now
            .checked_add(while_of("after", after)?)
            .map(Until::At)
            .ok_or_else(|| Refusal::invalid("That while ends past any time Banda can keep.")),
        (None, Some(at), false) => Ok(Until::At(at)),
        (None, None, true) => Ok(Until::Someday),
        (None, None, false) => Ok(Until::Done),
        _ => Err(Refusal::invalid(
            "Give one of `after`, `until` and `someday`.",
        )),
    }
}

/// The turn of `thread` that goes on by itself as `until` comes: the one
/// that failed last, now. A Later goes on at a time alone (decisions 8 and
/// 10).
fn resumed(
    tx: &Tx<'_>,
    thread: ThreadId,
    until: Until,
    requested: Option<TurnId>,
) -> Result<TurnId, Error> {
    if !matches!(until, Until::At(_)) {
        return Err(Refusal::invalid("A turn goes on by itself at a time: give `until`.").into());
    }
    let failed = store::last_failed(tx.sql(), thread)?;
    let failed =
        failed.ok_or_else(|| Refusal::conflict("No turn of this Task failed to go on with."))?;
    if requested.is_some_and(|id| id != failed.id) {
        return Err(Refusal::conflict("Another turn has failed since then.").into());
    }
    // One its Harness refused would be refused the same (#4733).
    let turns = store::turns(tx.sql(), thread)?;
    let retry = rules::retry(&turns, failed.id, failed.opener)?;
    if requested.is_some() && !retry {
        return Err(Refusal::conflict("That turn was already tried again.").into());
    }
    Ok(failed.id)
}

/// The Thread a Later or a wake names, or for an Agent that names none,
/// its own.
fn thread_of(
    tx: &Tx<'_>,
    author: Participant,
    thread: Option<ThreadId>,
) -> Result<ThreadId, Error> {
    match (thread, author) {
        (Some(thread), _) => Ok(thread),
        // A pass of no Thread, as a Harness's process's, has none to put off.
        (None, Participant::Agent(agent)) => store::thread_of(tx.sql(), agent)?.ok_or_else(|| {
            Refusal::forbidden(
                "An Agent puts off or wakes only its own Task, and this pass names none.",
            )
            .into()
        }),
        (None, Participant::Person(_) | Participant::Machine(_)) => {
            Err(Refusal::invalid("Name the Task.").into())
        }
    }
}

/// `30m`, `2h`, `1d`, `90 minutes`: how long, in milliseconds, as the
/// Later's field reads it (`banda_look::later`), a year at most; `field`
/// says which was not. A wait on a time reads its while so too (`times`).
pub(crate) fn while_of(field: &str, text: &str) -> Result<i64, Refusal> {
    banda_look::later::while_of(text).ok_or_else(|| {
        Refusal::invalid(format!(
            "`{field}` is how long, up to a year, as 30m, 2h or 1d, not \"{text}\"."
        ))
    })
}

/// Wakes `thread` now for `by`'s Person, if it sleeps under their
/// Later; one awake stays so, and nothing is written, as `mkdir -p`
/// answers. An Agent wakes only its own Thread, its default, and not
/// while its Person's Later is Someday or goes on by itself.
pub fn wake(tx: &mut Tx<'_>, (author, by): Caller, thread: Option<ThreadId>) -> Result<(), Error> {
    let thread = thread_of(tx, author, thread)?;
    let person = whose(tx.sql(), by, thread)?;
    may_touch(tx, author, person, thread)?;
    let now = tx.now();
    match store::later(tx.sql(), thread, person)? {
        Some(later) if asleep(&later, now) => woke(
            tx,
            author,
            (thread, person),
            later,
            Woke {
                at: now,
                by: Wake::Woken,
            },
        ),
        _ => Ok(()),
    }
}

/// Marks what `by`'s Person has seen of `thread` waking by itself
/// (ADR 0074, decisions 3 and 7), on its host, so every window and
/// machine of theirs reads the same (ADR 0096). It moves forward only,
/// and only on a Thread that woke by itself: anything else writes
/// nothing, as `agents.read` does.
pub fn see_woke(
    tx: &mut Tx<'_>,
    (author, by): Caller,
    SeeWokeAsk { thread, seen }: SeeWokeAsk,
) -> Result<(), Error> {
    store::thread(tx.sql(), thread)?.ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    let person = whose(tx.sql(), by, thread)?;
    let Some(later) = store::later(tx.sql(), thread, person)? else {
        return Ok(());
    };
    if !sees(&later, seen, tx.now()) {
        return Ok(());
    }
    let woke_seen = Some(seen);
    set_later(tx.sql(), thread, person, &Later { woke_seen, ..later })?;
    let fact = Fact::ThreadWokeSeen {
        thread,
        seen,
        person: Some(person),
    };
    emit(tx, author, thread, &fact)
}

/// Wakes `thread` for each Person whose Later `fact`, which `author` just
/// wrote, wakes: every fact of the module passes here.
pub fn heard(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    fact: &Fact,
) -> Result<(), Error> {
    let Some(by) = wake_of(fact, author) else {
        return Ok(());
    };
    // A silent end leaves its Person nothing (#5390): a Later till then is
    // over, and calls no one.
    let silent = matches!(fact, Fact::TurnEnded { silent: true, .. });
    let says = if silent { Wake::Woken } else { by };
    wake_as(tx, author, (thread, None), (by, says))
}

/// Wakes each Person's Later of `thread` that `by` wakes now, or `only`
/// that Person's.
pub(crate) fn wake_each(
    tx: &mut Tx<'_>,
    author: Participant,
    whose: (ThreadId, Option<PersonId>),
    by: Wake,
) -> Result<(), Error> {
    wake_as(tx, author, whose, (by, by))
}

/// [`wake_each`], where the Later says that `says` woke it.
fn wake_as(
    tx: &mut Tx<'_>,
    author: Participant,
    (thread, only): (ThreadId, Option<PersonId>),
    (by, says): (Wake, Wake),
) -> Result<(), Error> {
    let now = tx.now();
    for (person, later) in store::laters(tx.sql(), thread)? {
        if only.is_none_or(|only| only == person) && wakes(&later, (by, author), person, now) {
            let woken = Woke { at: now, by: says };
            woke(tx, author, (thread, person), later, woken)?;
        }
    }
    Ok(())
}

/// `thread`, under `person`'s `later`, woke at `at` by `by`, as `author`
/// says.
pub(crate) fn woke(
    tx: &mut Tx<'_>,
    author: Participant,
    (thread, person): (ThreadId, PersonId),
    later: Later,
    Woke { at, by }: Woke,
) -> Result<(), Error> {
    let woke = Some(Woke { at, by });
    write(tx, (thread, person), &Later { woke, ..later })?;
    let fact = Fact::ThreadWoke {
        thread,
        by,
        at: Some(at),
        person: Some(person),
    };
    emit(tx, author, thread, &fact)
}

/// Whether `author` may put off or wake `thread` for `person`: a Thread
/// there is, and, for an Agent, its own, with no Later of its Person's
/// that only they end, Someday or one that goes on by itself
/// ([`may_end`]).
fn may_touch(
    tx: &Tx<'_>,
    author: Participant,
    person: PersonId,
    thread: ThreadId,
) -> Result<(), Error> {
    let (_, its) = store::title_and_agent(tx.sql(), thread)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    let Some(agent) = author.agent() else {
        return Ok(());
    };
    if agent != its {
        return Err(Refusal::forbidden("An Agent puts off or wakes only its own Task.").into());
    }
    if let Some(later) = store::later(tx.sql(), thread, person)? {
        may_end(author, &later)?;
    }
    if put_off::stopped(tx.sql(), thread)? {
        return Err(Refusal::forbidden(
            "Your Person put this Arc off, and it is stopped until then: only they change that \
             Later.",
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{LaterAsk, until_of};
    use crate::model::Until;

    fn ask(after: Option<&str>, until: Option<i64>, someday: bool) -> LaterAsk {
        LaterAsk {
            thread: None,
            after: after.map(Into::into),
            until,
            someday,
            resume: false,
            resume_turn: None,
        }
    }

    #[test]
    fn a_null_turn_does_not_make_a_specific_retry_an_open_one() {
        let ask = r#"{"resume": true, "resume_turn": null, "until": 7000}"#;
        assert!(serde_json::from_str::<LaterAsk>(ask).is_err());
    }

    #[test]
    fn a_later_ends_after_a_while_at_a_moment_with_its_turn_or_someday() {
        let ends = |after, until, someday| until_of(1_000, &ask(after, until, someday));
        assert_eq!(ends(Some("1m"), None, false), Ok(Until::At(61_000)));
        assert_eq!(ends(None, Some(5_000), false), Ok(Until::At(5_000)));
        assert_eq!(ends(None, None, false), Ok(Until::Done));
        assert_eq!(ends(None, None, true), Ok(Until::Someday));
        assert!(ends(Some("1m"), Some(5_000), false).is_err(), "one only");
        assert!(ends(None, Some(5_000), true).is_err(), "one only");
        assert!(ends(Some("1m"), None, true).is_err(), "one only");
        assert!(ends(Some("soon"), None, false).is_err());
        assert!(
            until_of(i64::MAX, &ask(Some("1m"), None, false)).is_err(),
            "past any time"
        );
    }
}
