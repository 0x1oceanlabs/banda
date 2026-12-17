//! Full access and the fence (ADR 0083, decisions 1 and 2): an Agent in
//! Full access acts as the Person, so it does only where the fence keeps
//! Banda's own things out of its reach, or where the Person chose it
//! knowing it does not.
//!
//! - A new Thread nobody chose a mode for starts in Full access where the
//!   fence holds whole ([`Fence::holds_whole`]). Anywhere else, a fence
//!   that holds partly, a user in the `docker` group, no fence, it starts
//!   in Auto on a Harness with modes of its own, which then decides what
//!   to ask about, and Supervised on any other, where Auto never asks
//!   ([`unchosen`]; ADR 0144).
//! - As a Thread's mode becomes Full access, it is marked with how the
//!   fence stood then ([`Chosen`]): one the Person chose where the fence
//!   does not hold, as their own `agents.toml` says too, runs so.
//! - A turn of a Thread in Full access that the fence does not keep now
//!   runs Supervised, and its Thread stays so, unless its Person chose it
//!   so ([`runs_supervised`]). Its `thread.configured` says why
//!   ([`WhySupervised`]), and whether its Full access was from before the
//!   fence.

use crate::model::{Fact, Mode, OwnMode, Settings, ThreadId, WhySupervised};
use crate::{emit, store};
use banda_kernel::{Error, Fence, Participant, Refusal, Tx};
use serde::{Deserialize, Serialize};

/// How a Thread's Full access was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chosen {
    /// Where the fence held whole.
    Fenced,
    /// By its Person, where the fence did not: it runs so.
    Unfenced,
}

/// The mode of a new Thread nobody chose one for, with `fence` as it is,
/// on a Harness that has modes of its own (`own_modes`) or has none.
pub fn unchosen(fence: &Fence, own_modes: bool) -> Mode {
    match (fence.holds_whole(), own_modes) {
        (true, _) => Mode::FullAccess,
        (false, true) => Mode::Auto,
        (false, false) => Mode::Supervised,
    }
}

/// The mark of a Thread whose mode becomes `mode` now, with `fence` as it
/// is: none but for Full access.
pub fn chosen(mode: Mode, fence: &Fence) -> Option<Chosen> {
    (mode == Mode::FullAccess).then(|| match fence.holds_whole() {
        true => Chosen::Fenced,
        false => Chosen::Unfenced,
    })
}

/// Whether a turn of a Thread in `mode`, marked `chosen`, runs Supervised
/// instead, with `fence` as it is now, and why: when it is in Full access
/// that the fence does not keep, and its Person did not choose it so.
pub fn runs_supervised(mode: Mode, chosen: Option<Chosen>, fence: &Fence) -> Option<WhySupervised> {
    if mode != Mode::FullAccess || fence.holds_whole() {
        return None;
    }
    let before = match chosen {
        Some(Chosen::Unfenced) => return None,
        Some(Chosen::Fenced) => false,
        None => true,
    };
    Some(WhySupervised {
        before,
        fence: fence.clone(),
    })
}

/// Changes a Thread's settings, if they differ. Its next turn runs with
/// them. A mode that changes is marked as chosen with `fence` as it is
/// (ADR 0083); `why` says why Banda changed it, when Banda did. An own
/// mode its Agent does not offer is refused.
pub(crate) fn configure(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    settings: Settings,
    fence: &Fence,
    why: Option<WhySupervised>,
) -> Result<(), Error> {
    let before = store::settings(tx.sql(), thread)?;
    // An own mode newly picked is one its Agent offers (ADR 0200,
    // decision 5); Banda's writers keep the one there is.
    let modes = match settings.own_mode.as_deref() {
        Some(own) if settings.own_mode != before.own_mode => {
            let modes = store::offer(tx.sql(), thread)?.modes;
            if !modes.iter().any(|mode| mode.id == own) {
                let refused = format!("The Agent offers no mode {own} here.");
                return Err(Refusal::invalid(refused).into());
            }
            modes
        }
        _ => Vec::new(),
    };
    let settings = own_mode_kept(&before, settings, &modes);
    if before == settings {
        return Ok(());
    }
    if before.mode != settings.mode {
        let chosen = chosen(settings.mode, fence);
        store::set_full_access(tx.sql(), thread, chosen)?;
    }
    store::set_settings(tx.sql(), thread, &settings)?;
    let configured = Fact::ThreadConfigured {
        thread,
        settings,
        supervised: why,
    };
    emit(tx, author, thread, &configured)
}

/// `settings` with its mode and the Agent's own one agreeing (ADR 0200):
/// an own mode newly chosen sets the mode to its shield, as the Agent's
/// `modes` give it, else where Banda knows its id; a mode set by Banda's
/// word alone, as an older window does, lets the own one go.
pub(crate) fn own_mode_kept(
    before: &Settings,
    mut settings: Settings,
    modes: &[OwnMode],
) -> Settings {
    let shield = |own: &str| match modes.iter().find(|mode| mode.id == own) {
        Some(listed) => listed.shield.map(Mode::from),
        None => crate::acp::mode_of(own),
    };
    if settings.own_mode != before.own_mode {
        if let Some(shield) = settings.own_mode.as_deref().and_then(shield) {
            settings.mode = shield;
        }
    } else if settings.mode != before.mode {
        settings.own_mode = None;
    }
    settings
}

/// Keeps a Thread in Full access Supervised from its turn that starts
/// now, as `why` says (ADR 0083): `fence` does not keep its Full access
/// now. Its `thread.configured` says why, for the window to say.
pub(crate) fn supervised(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    fence: &Fence,
    why: WhySupervised,
) -> Result<(), Error> {
    let mut settings = store::settings(tx.sql(), thread)?;
    if settings.mode != Mode::FullAccess {
        return Ok(());
    }
    settings.mode = Mode::Supervised;
    configure(tx, author, thread, settings, fence, Some(why))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::{FenceLayer, FenceWhy};

    fn own_mode_kept_of(before: &Settings, settings: Settings) -> Settings {
        own_mode_kept(before, settings, &[])
    }

    /// ADR 0200: an own mode chosen sets the mode to its shield, where
    /// Banda knows it; a mode set alone, as an older window sets it, lets
    /// the own one go; anything else leaves both.
    #[test]
    fn a_threads_mode_and_its_agents_own_one_agree() {
        let at = |mode, own: Option<&str>| Settings {
            mode,
            own_mode: own.map(str::to_owned),
            ..Settings::default()
        };
        let before = at(Mode::Auto, Some("auto"));
        let picked = own_mode_kept_of(&before, at(Mode::Auto, Some("acceptEdits")));
        assert_eq!(picked, at(Mode::AcceptEdits, Some("acceptEdits")));
        let unknown = own_mode_kept_of(&before, at(Mode::Auto, Some("dontAsk")));
        assert_eq!(unknown, at(Mode::Auto, Some("dontAsk")));
        let older = own_mode_kept_of(&before, at(Mode::Supervised, Some("auto")));
        assert_eq!(older, at(Mode::Supervised, None));
        let planned = Settings {
            plan: true,
            ..before.clone()
        };
        assert_eq!(own_mode_kept_of(&before, planned.clone()), planned);
    }

    fn holds() -> Fence {
        Fence::holds(vec![FenceLayer::Namespaces, FenceLayer::Landlock], false)
    }

    fn partly() -> Fence {
        Fence::holds(vec![FenceLayer::Namespaces], false)
    }

    fn docker() -> Fence {
        Fence::holds(vec![FenceLayer::Namespaces, FenceLayer::Landlock], true)
    }

    fn missing() -> Fence {
        Fence::missing(FenceWhy::NoUserNamespaces, "no")
    }

    /// Whole but for a link in Banda's config an Agent could move.
    fn movable() -> Fence {
        holds().with_movable(vec!["/home/p/.config/banda/agents.toml".to_owned()])
    }

    #[test]
    fn a_new_thread_starts_in_full_access_only_where_the_fence_holds_whole() {
        for own_modes in [true, false] {
            assert_eq!(unchosen(&holds(), own_modes), Mode::FullAccess);
        }
        for fence in [partly(), docker(), movable(), missing(), Fence::not_built()] {
            // Its Harness decides what to ask about, if it has modes.
            assert_eq!(unchosen(&fence, true), Mode::Auto, "{fence:?}");
            // The engine's Auto never asks: as free as Full access.
            assert_eq!(unchosen(&fence, false), Mode::Supervised, "{fence:?}");
        }
    }

    #[test]
    fn full_access_is_marked_with_how_the_fence_stood_as_it_was_chosen() {
        assert_eq!(chosen(Mode::FullAccess, &holds()), Some(Chosen::Fenced));
        for fence in [partly(), docker(), missing()] {
            assert_eq!(chosen(Mode::FullAccess, &fence), Some(Chosen::Unfenced));
        }
        for mode in [Mode::Supervised, Mode::AcceptEdits, Mode::Auto] {
            assert_eq!(chosen(mode, &holds()), None);
            assert_eq!(chosen(mode, &missing()), None);
        }
    }

    #[test]
    fn a_turn_runs_supervised_where_the_fence_does_not_keep_full_access_its_person_did_not_choose()
    {
        // The table: the mode, its mark, the fence now, and how it runs.
        let full = Mode::FullAccess;
        let rows: [(Mode, Option<Chosen>, Fence, Option<bool>); 12] = [
            // The fence holds whole: as it is, however it was chosen.
            (full, None, holds(), None),
            (full, Some(Chosen::Fenced), holds(), None),
            (full, Some(Chosen::Unfenced), holds(), None),
            // From before the fence: Supervised, said so as from before.
            (full, None, missing(), Some(true)),
            (full, None, partly(), Some(true)),
            (full, None, docker(), Some(true)),
            // Chosen where the fence held, which does not now.
            (full, Some(Chosen::Fenced), missing(), Some(false)),
            (full, Some(Chosen::Fenced), partly(), Some(false)),
            // Chosen by its Person where it did not hold: as chosen.
            (full, Some(Chosen::Unfenced), missing(), None),
            (full, Some(Chosen::Unfenced), docker(), None),
            // Any other mode runs as it is.
            (Mode::Supervised, None, missing(), None),
            (Mode::Auto, None, missing(), None),
        ];
        for (mode, mark, fence, said) in rows {
            let ran = runs_supervised(mode, mark, &fence);
            assert_eq!(
                ran.as_ref().map(|supervised| supervised.before),
                said,
                "{mode:?} {mark:?} {fence:?}"
            );
            if let Some(supervised) = ran {
                assert_eq!(supervised.fence, fence);
            }
        }
    }
}
