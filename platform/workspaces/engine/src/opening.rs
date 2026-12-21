//! Where a Pane an Agent opens goes on each device (ADR 0065 §7, ADR
//! 0188). A card shows only the Task's Group, a Strip any column beside it.

use super::{ForAgent, Whose, Workspaces};
use banda_kernel::{Call, Nothing, Refusal, Stream};
use banda_tiling::{
    model::{self, Arrangement, Opening, PaneId, Place, Seed, Side},
    placing::{self, Asked, By},
};
use serde_json::Value;
use std::sync::Mutex;
use tokio::sync::mpsc;

/// One hold per page. Closing a tab, switching to the Strip or losing
/// the session drops its receiver. Another page may still hold its own.
#[derive(Default)]
pub(super) struct Cards(Mutex<Vec<(Whose, mpsc::Sender<Value>)>>);

impl Cards {
    pub(super) fn devices(&self) -> Vec<Whose> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, page)| !page.is_closed())
            .map(|(device, _)| *device)
            .collect()
    }
}

impl Workspaces {
    pub(super) async fn cards(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        let (page, stream) = mpsc::channel(1);
        let mut pages = self.cards.0.lock().unwrap();
        pages.retain(|(_, page)| !page.is_closed());
        let _ = page.try_send(Value::Bool(true));
        pages.push((self.whose(&call), page));
        Ok(stream)
    }
}

impl ForAgent {
    /// The Group of the caller's Task here, if this device shows it.
    pub(super) fn group(&self, list: &Arrangement) -> Option<Place> {
        placing::agents_place(list, &self.facts.leads, self.shows.project, self.thread?)
    }

    /// Only the caller's own Task, by Pane ID in this arrangement. A
    /// Task opened beside it still starts a Group of its own.
    pub(super) fn beside(&self, list: &Arrangement, place: Place, cards: bool) -> Place {
        match place {
            Place::Beside {
                pane,
                side: Side::Left | Side::Right,
            } if cards && !self.grouped && self.group(list) == Some(Place::Group { pane }) => {
                Place::Group { pane }
            }
            _ => place,
        }
    }

    /// The Pane of `list` that shows it already, if one does.
    pub(super) fn shown(&self, list: &Arrangement) -> Option<PaneId> {
        model::showing_asked(list, &self.facts.leads, &self.shows).map(|shown| shown.id)
    }

    /// Opens it at `place`, or where the Flow says with none: one shown
    /// already stays where it is. A new one takes the ID `id`, the one
    /// another arrangement shows it under, so a Pane has one ID on every
    /// device; with none, or where `list` holds that ID for another
    /// Pane, the seed's. The Pane, and whether it is a new one.
    pub(super) fn open(
        &self,
        list: &mut Arrangement,
        place: Option<Place>,
        id: Option<PaneId>,
        seed: &Seed,
    ) -> Result<(PaneId, bool), Refusal> {
        let ForAgent {
            shows,
            facts,
            grouped,
            scratch,
            thread,
            by,
        } = self;
        let (grouped, scratch, thread) = (*grouped, *scratch, *thread);
        if let Some(shown) = self.shown(list) {
            return Ok((shown, false));
        }
        // A kind that opens as a Group of its own does so here too, unless
        // it goes into another Pane's column, which stays as it is.
        let stacks = matches!(
            place,
            Some(Place::Beside {
                side: Side::Above | Side::Below,
                ..
            })
        );
        // What its Agent opens with no place goes where the Flow says: into
        // the Group of the Thread its pass was made for (ADR 0065, decisions
        // 6 and 7), else on its Project's workspace (ADR 0102, decision 4).
        let asked = Asked {
            flow: facts.flow,
            project: shows.project,
            grouped,
            home: facts.at_home(&shows.kind),
            opens: facts.opens(&shows.kind),
            when: facts.when(&shows.kind),
            scratch,
            from: None,
            on: None,
            by: By::Agent { thread },
        };
        let place = place.or_else(|| placing::place(list, &facts.leads, asked));
        let opening = Opening {
            place,
            // Its new column is as wide as its kind's rule says.
            width: facts.width(&shows.kind),
            by: Some(*by),
            id: id.filter(|id| model::panes(list).all(|pane| pane.id != *id)),
            ..Opening::of(shows.clone())
        };
        let pane = model::open(list, opening, seed)?;
        if grouped && !stacks {
            model::group_pane(list, pane, seed)?;
        }
        Ok((pane, true))
    }
}
