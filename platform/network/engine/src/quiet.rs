//! The Person's Quiet across the machines of their network (ADR 0181): one
//! entry in the network's log, `quiet`, the last by `at` holding on every
//! machine. This module writes it, as the network is the log's one writer,
//! and says it to whoever reads it, as `notifications` does.

use crate::{Paired, log};
use banda_kernel::{DeviceId, PersonId, Refusal, now_ms};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::sync::watch;
use ts_rs::TS;

pub use crate::log::Quiet;

/// The file, in the engine's state, of a Quiet set here that the log
/// had no room for, so it holds across a restart.
const HERE: &str = "quiet-here.json";

/// The Person's Quiet as this machine holds it: one set here that the
/// log had no room for, which holds on this machine alone (decision 6),
/// and what it says, anew only as it changes.
pub(crate) struct Held {
    owner: PersonId,
    here: std::sync::Mutex<Option<Quiet>>,
    file: PathBuf,
    told: watch::Sender<Quieted>,
}

impl Held {
    pub(crate) fn new(read: &log::Read, owner: PersonId, state: &Path) -> Held {
        let file = state.join(HERE);
        let here: Option<Quiet> = crate::read_or_none(&file);
        let told = watch::channel(quieted_of(read, owner, here)).0;
        let here = std::sync::Mutex::new(here);
        Held {
            owner,
            here,
            file,
            told,
        }
    }

    /// Says the Person's Quiet anew where `read` changed it.
    pub(crate) fn tell(&self, read: &log::Read) {
        let here = *self.here.lock().unwrap();
        crate::tell_changed(&self.told, quieted_of(read, self.owner, here));
    }

    /// Holds `here` on this machine alone, kept for the next start.
    fn keep(&self, here: Option<Quiet>) -> Result<(), Refusal> {
        crate::keep_json(&self.file, &here).map_err(crate::internal)?;
        *self.here.lock().unwrap() = here;
        Ok(())
    }
}

/// The Person's Quiet as `network.quiet` sets it (ADR 0181): until
/// when, in ms since the epoch; none until it is turned off; one at or
/// before now turns it off.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Quieting {
    #[ts(type = "number | null")]
    pub until: Option<i64>,
}

/// The Person's Quiet as this machine has it (ADR 0181): none before
/// anyone set it. `here_only` where the network's log had no room for
/// it, so it holds on this machine alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Quieted {
    pub quiet: Option<Quiet>,
    pub here_only: bool,
}

impl Paired {
    /// Sets the Person's Quiet until `until`, by `by`'s gesture, or until
    /// it is turned off with none; one at or before now turns it off (ADR
    /// 0181). Said in the network's log only where it changes what the log
    /// says, and while the log is under half full; else it holds here
    /// alone. Its `at` is past the one it follows, so it holds over it
    /// whatever this machine's clock says.
    pub(crate) fn say_quiet(
        &self,
        owner: crate::invited::Owner,
        by: Option<DeviceId>,
        until: Option<i64>,
    ) -> Result<Quieted, Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let here = *self.0.quiet.here.lock().unwrap();
        let (person, room, said, held) = {
            let log = self.0.log.lock().unwrap();
            let (person, said) = said_of(log.read(), self.0.owner);
            let held = quieted_of(log.read(), self.0.owner, here).quiet;
            (person, log.has_room(), said, held)
        };
        let at = now_ms().max(held.map_or(0, |held| held.at + 1));
        let quiet = Quiet { until, at };
        if room {
            if here.is_some() {
                self.0.quiet.keep(None)?;
            }
            if !same(said, quiet) {
                self.record(owner, by, log::Does::Quiet { person, quiet })?;
            }
        } else if !same(held, quiet) {
            tracing::warn!("the network's log is half full: the Person's Quiet holds here alone");
            self.0.quiet.keep(Some(quiet))?;
        }
        self.0.quiet.tell(self.0.log.lock().unwrap().read());
        Ok(self.0.quiet.told.borrow().clone())
    }

    /// The Person's Quiet, now and as it changes (ADR 0181). One whose
    /// `until` has passed is said as it was: a reader asks
    /// [`Quiet::holds`] at the moment it needs to know.
    pub fn quieted(&self) -> watch::Receiver<Quieted> {
        self.0.quiet.told.subscribe()
    }

    /// Begins `log` anew, as a machine the network removed does, with the
    /// Person's Quiet it had.
    pub(crate) fn begin_carrying_quiet(&self, log: &mut log::Log, at: i64) {
        let begun = log::Log::begin(&self.0.state, &self.0.host, self.0.owner, at);
        let was = std::mem::replace(log, begun);
        self.carry_quiet(was.read(), log);
    }

    /// Whether the Person's Quiet holds at `now`, so nothing calls them
    /// (ADR 0181): its `until` read by this machine's clock.
    pub fn quiet_holds(&self, now: i64) -> bool {
        (self.0.quiet.told.borrow().quiet).is_some_and(|quiet| quiet.holds(now))
    }

    /// Carries the Person's Quiet, as `from` and this machine have it,
    /// into `to`, a log this machine joins or begins anew, where `to` has
    /// none as late and room for it (ADR 0181).
    pub(crate) fn carry_quiet(&self, from: &log::Read, to: &mut log::Log) {
        let here = *self.0.quiet.here.lock().unwrap();
        let Some(quiet) = quieted_of(from, self.0.owner, here).quiet else {
            return;
        };
        let (person, there) = said_of(to.read(), self.0.owner);
        if there.is_none_or(|there| there.at < quiet.at) && to.has_room() {
            let _ = to.append(
                &self.0.host,
                now_ms(),
                None,
                log::Does::Quiet { person, quiet },
            );
        }
    }
}

/// Whether `quiet` says what `said` does: off where none holds, or the
/// same end, so nothing new is to be said.
fn same(said: Option<Quiet>, quiet: Quiet) -> bool {
    let end = |one: Quiet| one.holds(quiet.at).then_some(one.until);
    said.and_then(end) == end(quiet)
}

/// Whose network `read` is, and the Quiet it says for them.
fn said_of(read: &log::Read, owner: PersonId) -> (PersonId, Option<Quiet>) {
    let person = read.begun.unwrap_or(owner);
    (person, read.quiet.get(&person).copied())
}

/// The Person's Quiet as `read` says it, or as `here` does where this
/// machine set a later one the log had no room for.
fn quieted_of(read: &log::Read, owner: PersonId, here: Option<Quiet>) -> Quieted {
    let (_, said) = said_of(read, owner);
    match here {
        Some(here) if said.is_none_or(|said| here.at > said.at) => Quieted {
            quiet: Some(here),
            here_only: true,
        },
        _ => Quieted {
            quiet: said,
            here_only: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Admit;

    #[test]
    fn the_person_s_quiet_is_said_once_and_the_last_holds_on_every_machine() {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(at_arc.path(), PersonId::new()).unwrap();
        let mac = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let joining = mac
            .join(
                crate::invited::Owner::machine(),
                arc.admit(crate::invited::Owner::machine(), admit, None)
                    .unwrap(),
                None,
            )
            .unwrap();
        arc.take(crate::invited::Owner::machine(), joining.entries)
            .unwrap();
        // Off where none holds is what the log says already.
        let had = arc.entries().len();
        arc.say_quiet(crate::invited::Owner::machine(), None, Some(0))
            .unwrap();
        assert_eq!(arc.entries().len(), had);
        assert_eq!(arc.quieted().borrow().quiet, None);

        // Until it is turned off, said once.
        let quiet = arc
            .say_quiet(crate::invited::Owner::machine(), None, None)
            .unwrap();
        arc.say_quiet(crate::invited::Owner::machine(), None, None)
            .unwrap();
        assert_eq!(arc.entries().len(), had + 1, "said once");
        assert!(quiet.quiet.unwrap().holds(i64::MAX) && !quiet.here_only);
        assert!(arc.quiet_holds(now_ms()));

        // The Mac learns it as the two meet, and turns it off: the last holds
        // on arc too.
        mac.take(crate::invited::Owner::machine(), arc.entries())
            .unwrap();
        assert_eq!(mac.quieted().borrow().quiet, quiet.quiet);
        std::thread::sleep(std::time::Duration::from_millis(2));
        mac.say_quiet(crate::invited::Owner::machine(), None, Some(0))
            .unwrap();
        arc.take(crate::invited::Owner::machine(), mac.entries())
            .unwrap();
        let off = arc.quieted().borrow().quiet.unwrap();
        assert!(!off.holds(now_ms()), "{off:?}");
    }

    #[test]
    fn a_machine_that_joins_a_network_carries_the_person_s_quiet_into_it() {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(at_arc.path(), PersonId::new()).unwrap();
        let mac = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        let quiet = mac
            .say_quiet(crate::invited::Owner::machine(), None, None)
            .unwrap()
            .quiet;
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let joining = mac
            .join(
                crate::invited::Owner::machine(),
                arc.admit(crate::invited::Owner::machine(), admit, None)
                    .unwrap(),
                None,
            )
            .unwrap();
        arc.take(crate::invited::Owner::machine(), joining.entries)
            .unwrap();
        assert_eq!(arc.quieted().borrow().quiet, quiet);
        assert_eq!(mac.quieted().borrow().quiet, quiet);
    }

    #[test]
    fn a_quiet_held_here_alone_holds_after_a_restart_until_the_log_has_room() {
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let here = Quiet {
            until: None,
            at: now_ms(),
        };
        {
            let arc = Paired::open(state.path(), owner).unwrap();
            arc.0.quiet.keep(Some(here)).unwrap();
        }
        let arc = Paired::open(state.path(), owner).unwrap();
        let held = arc.quieted().borrow().clone();
        assert_eq!((held.quiet, held.here_only), (Some(here), true));
        // With room, the next is said in the log, and it holds here alone
        // no more: off, where the log says none, is said as none.
        let off = arc
            .say_quiet(crate::invited::Owner::machine(), None, Some(0))
            .unwrap();
        assert_eq!((off.quiet, off.here_only), (None, false));
        let kept: Option<Quiet> = crate::read_or_none(&state.path().join(HERE));
        assert_eq!(kept, None);
    }

    #[test]
    fn a_quiet_the_log_had_no_room_for_holds_here_alone_until_a_later_one_is_said() {
        let person = PersonId::new();
        let mut read = log::Read {
            begun: Some(person),
            ..log::Read::default()
        };
        let here = Quiet { until: None, at: 5 };
        let alone = quieted_of(&read, person, Some(here));
        assert_eq!((alone.quiet, alone.here_only), (Some(here), true));
        // A later one said in the log, on another machine, holds over it.
        let said = Quiet {
            until: Some(9),
            at: 7,
        };
        read.quiet.insert(person, said);
        let later = quieted_of(&read, person, Some(here));
        assert_eq!((later.quiet, later.here_only), (Some(said), false));
    }
}
