//! Archive's rules (ADR 0096, decision 4): which Thread a
//! Person may archive, whether one still is, and which they may delete
//! from there (ADR 0098, decision 14). Pure: the caller brings the
//! Thread's times and state, all the engine's.

use crate::model::{Archived, ListedThread, TaskCan};
use crate::rules::kept;
use banda_kernel::Refusal;

/// Whether a Thread may be archived: not one at work, and not one that
/// asks, as what calls its Person is never put away; nor their main Arc
/// (ADR 0187), as an archived Task goes by itself in time.
pub fn may_archive(main: bool, works: bool, asks: bool) -> Result<(), Refusal> {
    kept(main, "archived")?;
    idle(works, asks, ("archiving", "archive"))
}

/// What a message into a closed Task is told (#3425).
pub const CLOSED: &str = "This Task is closed for everyone: it takes nothing until a Person who writes in it reopens it.";

/// Whether a Task is closed for everyone (#3425): archived by a Person
/// who closed it, which nothing new undoes, only Reopen.
pub fn closed(archived: Option<Archived>) -> bool {
    archived.is_some_and(|archived| archived.by.is_some())
}

/// Whether a Task takes a message or is put off: not one closed for
/// everyone, which only Reopen brings back (#3425).
pub fn open(archived: Option<Archived>) -> Result<(), Refusal> {
    if closed(archived) {
        return Err(Refusal::conflict(CLOSED));
    }
    Ok(())
}

/// Whether a Task may be closed for everyone (#3425): as it may be
/// archived, and only one another Person wrote in too (`shared`).
pub fn may_close(main: bool, works: bool, asks: bool, shared: bool) -> Result<(), Refusal> {
    may_archive(main, works, asks)?;
    if !shared {
        let alone = "Only a Task another Person wrote in too is closed for everyone: archive it.";
        return Err(Refusal::conflict(alone));
    }
    Ok(())
}

/// Whether a Thread may be deleted: only one in Archive, the only place
/// to delete, so one that left it since its Person chose Delete, as a
/// Later woke it or a message came, keeps what came. And, as for archive,
/// not one at work, nor one that asks, so no turn goes on writing into a
/// Thread that is gone. Nor their main Arc, ever.
pub fn may_delete(
    main: bool,
    archived: Option<Archived>,
    changed: i64,
    works: bool,
    asks: bool,
) -> Result<(), Refusal> {
    kept(main, "deleted")?;
    idle(works, asks, ("deleting", "delete"))?;
    if !holds(archived, changed, works, asks) {
        return Err(Refusal::conflict(
            "This Task is not in Archive: archive it before deleting it.",
        ));
    }
    Ok(())
}

/// The later of a Thread's own archive and its reader's (#3425): as an
/// archive holds only of what came before it, either holds when the later
/// one does. A Task closed for everyone is so for each reader too.
pub fn latest(archived: Option<Archived>, hidden: Option<Archived>) -> Option<Archived> {
    if closed(archived) {
        return archived;
    }
    archived.into_iter().chain(hidden).max_by_key(|one| one.at)
}

/// Whether a Thread may be pinned (#3205): not one in Archive, as an
/// archive takes its pin off, and Pinned is what is kept at hand.
pub fn may_pin(
    archived: Option<Archived>,
    changed: i64,
    works: bool,
    asks: bool,
) -> Result<(), Refusal> {
    if holds(archived, changed, works, asks) {
        return Err(Refusal::conflict(
            "This Task is in Archive: bring it back before pinning it.",
        ));
    }
    Ok(())
}

/// Whether a Thread is idle, so it may be put away: not at work, and not
/// one that asks, which comes first. `doing` and `act` name what is
/// asked, in the refusal's words.
pub(crate) fn idle(works: bool, asks: bool, (doing, act): (&str, &str)) -> Result<(), Refusal> {
    if asks {
        return Err(Refusal::conflict(format!(
            "This Task asks its Person: answer it before {doing} it."
        )));
    }
    if works {
        return Err(Refusal::conflict(format!(
            "This Task is at work: {act} it once its turn ends."
        )));
    }
    Ok(())
}

impl ListedThread {
    /// Whether the Thread is archived now for its reader, for everyone or
    /// for them alone (#3425), by the rule a window applies to the list it
    /// follows too: written beside the rule, as the model calls none
    /// (P5-1).
    pub fn is_archived(&self) -> bool {
        let (works, asks) = (self.works(), !self.asking.is_empty());
        let archived = latest(self.archived, self.hidden);
        holds(archived, self.thread.updated_at, works, asks)
    }

    /// What the Person who reads it may do with it now (P1-11): the rules
    /// its commands ask, by its state as listed, where they hold the
    /// right those commands' methods ask (`Manage`), as `manages` says.
    /// It is closed for everyone only where another Person wrote in it
    /// too (`shared`, #3425).
    pub fn can(&self, manages: bool, shared: bool) -> TaskCan {
        let (main, changed) = (self.thread.main, self.thread.updated_at);
        let (works, asks) = (self.works(), self.asks());
        let may = |rule: Result<(), Refusal>| manages && rule.is_ok();
        TaskCan {
            archive: may(may_archive(main, works, asks)),
            delete: may(may_delete(main, self.archived, changed, works, asks)),
            pin: may(may_pin(
                latest(self.archived, self.hidden),
                changed,
                works,
                asks,
            )),
            close: manages && self.closable() && shared,
            reopen: manages && closed(self.archived),
        }
    }

    /// Whether it may be closed for everyone, were it `shared`: so only
    /// such a Task is asked who wrote in it (`rings::shared`).
    pub fn closable(&self) -> bool {
        let (main, works, asks) = (self.thread.main, self.works(), self.asks());
        may_close(main, works, asks, true).is_ok() && !closed(self.archived)
    }

    /// Whether it asks its Person, as its commands ask it (`store::asks`):
    /// a Question of its Agent's, not a message Banda holds for their yes
    /// (ADR 0166).
    fn asks(&self) -> bool {
        self.asking.iter().any(|asking| asking.held.is_none())
    }
}

/// Whether a Thread is archived: its Person archived it, nothing happened
/// in it after (`changed`, its `updated_at`), and it may be archived still.
/// A message or a turn that ends brings it back, as a reply brings a
/// letter back in Gmail; but not to one closed for everyone (#3425).
pub fn holds(archived: Option<Archived>, changed: i64, works: bool, asks: bool) -> bool {
    let kept = |archived: Archived| closed(Some(archived)) || changed <= archived.at;
    archived.is_some_and(kept) && !works && !asks
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: i64 = 1_000;

    #[test]
    fn a_thread_in_archive_is_never_pinned() {
        let archived = Some(Archived { at: AT, by: None });
        assert!(may_pin(None, AT, false, false).is_ok());
        assert!(
            may_pin(archived, AT + 1, false, false).is_ok(),
            "it came back"
        );
        assert_eq!(
            may_pin(archived, AT, false, false).unwrap_err().message,
            "This Task is in Archive: bring it back before pinning it."
        );
    }

    #[test]
    fn a_thread_at_work_or_that_asks_is_never_archived() {
        assert!(may_archive(false, false, false).is_ok());
        let words = |refused: Result<(), Refusal>| refused.unwrap_err().message;
        assert_eq!(
            words(may_archive(false, true, false)),
            "This Task is at work: archive it once its turn ends."
        );
        assert_eq!(
            words(may_archive(false, false, true)),
            "This Task asks its Person: answer it before archiving it."
        );
        assert!(
            words(may_archive(false, true, true)).contains("answer it"),
            "it asks first"
        );
        let archived = Some(Archived { at: AT, by: None });
        assert!(holds(archived, AT, false, false));
        assert!(!holds(archived, AT, true, false), "at work");
        assert!(!holds(archived, AT, false, true), "it asks");
    }

    #[test]
    fn only_an_idle_thread_in_archive_is_deleted() {
        let archived = Some(Archived { at: AT, by: None });
        assert!(may_delete(false, archived, AT, false, false).is_ok());
        let words = |refused: Result<(), Refusal>| refused.unwrap_err().message;
        assert_eq!(
            words(may_delete(false, archived, AT, true, false)),
            "This Task is at work: delete it once its turn ends."
        );
        assert_eq!(
            words(may_delete(false, archived, AT, false, true)),
            "This Task asks its Person: answer it before deleting it."
        );
        let elsewhere = "This Task is not in Archive: archive it before deleting it.";
        assert_eq!(
            words(may_delete(false, archived, AT + 1, false, false)),
            elsewhere
        );
        assert_eq!(words(may_delete(false, None, 0, false, false)), elsewhere);
    }

    #[test]
    fn anything_new_after_the_archive_brings_it_back() {
        let archived = Some(Archived { at: AT, by: None });
        assert!(holds(archived, AT - 1, false, false));
        assert!(holds(archived, AT, false, false), "in the same moment");
        assert!(!holds(archived, AT + 1, false, false));
        assert!(!holds(None, 0, false, false), "never archived");
    }

    #[test]
    fn a_task_closed_for_everyone_stays_so_and_takes_no_message() {
        let closed_by = Some(Archived {
            at: AT,
            by: Some(banda_kernel::PersonId::new()),
        });
        assert!(
            holds(closed_by, AT + 1, false, false),
            "nothing new opens it"
        );
        assert!(!holds(closed_by, AT + 1, true, false), "what works shows");
        assert_eq!(open(closed_by).unwrap_err().message, CLOSED);
        assert!(open(Some(Archived { at: AT, by: None })).is_ok());
        assert!(open(None).is_ok());
        assert!(closed(closed_by) && !closed(None));
    }
}
