//! Where a Pane an Agent opens goes on each device (ADR 0065 §7, ADR
//! 0188). A card shows only the Task's Group, a Strip any column beside it.

use super::{ForAgent, Whose, Workspaces};
use banda_kernel::{Call, Nothing, Refusal, Stream};
use banda_tiling::{
    model::{self, Arrangement, GroupId, Opening, PaneId, Place, Seed, Side},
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

/// A path as it compares: of a Windows machine, whichever machine shows
/// it, the window writes `/` where the engine there writes `\`.
fn one_way(path: &Value) -> Option<String> {
    let path = path.as_str()?;
    let drive = path.as_bytes().get(1) == Some(&b':');
    Some(if drive {
        path.replace('/', "\\")
    } else {
        path.to_owned()
    })
}

fn columns(list: &Arrangement) -> impl Iterator<Item = &model::Column> {
    list.iter().flat_map(|workspace| &workspace.columns)
}

/// The column of `list` that holds the Pane `which` says.
fn holding(list: &Arrangement, which: impl Fn(&model::Pane) -> bool) -> Option<&model::Column> {
    columns(list).find(|column| column.panes.iter().any(&which))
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

    /// The Pane of `list` that shows it already, if one does: the caller's
    /// (`known`), else one in the Group it asks to open in (`near`). Any
    /// other is another Task's, which its Person would not see from this
    /// one, as the window holds for a click in a card (`openingHere`): it
    /// is told only where the caller's Task does not stand, with no card
    /// to put a second in.
    pub(super) fn shown<'a>(&self, list: &'a Arrangement) -> Option<&'a model::Pane> {
        let near = || {
            let near = holding(list, |pane| Some(pane.id) == self.near)?.group?;
            self.same(list, |group, _| group == Some(near))
        };
        let away = || {
            let anywhere = model::showing(list, &self.shows);
            anywhere.filter(|_| self.group(list).is_none())
        };
        self.known(list).or_else(near).or_else(away)
    }

    /// The one that is the caller's too, whose ID it keeps in each
    /// arrangement it is new in: in the Group of its Task, a file's by its
    /// path (`file_beside`); else one this Agent opened; else one in no
    /// Group. A Task's own Pane is the one there is: it leads a Group and
    /// is never shown twice.
    pub(super) fn known<'a>(&self, list: &'a Arrangement) -> Option<&'a model::Pane> {
        if self.grouped {
            return model::showing_asked(list, &self.facts.leads, &self.shows);
        }
        let beside = self.own(list).and_then(|own| match self.file {
            Some(file) => self.file_beside(list, file, own),
            None => self.same(list, |group, _| group == Some(own)),
        });
        beside
            .or_else(|| self.same(list, |_, pane| pane.by == Some(self.by)))
            .or_else(|| self.same(list, |group, _| group.is_none()))
    }

    /// The first Pane of `list` that shows the same, in the Group and as
    /// `which` says.
    fn same<'a>(
        &self,
        list: &'a Arrangement,
        which: impl Fn(Option<GroupId>, &model::Pane) -> bool,
    ) -> Option<&'a model::Pane> {
        columns(list)
            .flat_map(|column| column.panes.iter().map(move |pane| (column.group, pane)))
            .find(|(group, pane)| pane.shows == self.shows && which(*group, pane))
            .map(|(_, pane)| pane)
    }

    /// The Group of the caller's Task, where it stands in one.
    fn own(&self, list: &Arrangement) -> Option<GroupId> {
        let task = self.group(list)?;
        holding(list, |pane| task == Place::Group { pane: pane.id })?.group
    }

    /// The Pane of a file in `group`: the one with that path and all else
    /// its Agent gave, as a line. What the window keeps beside, as how the
    /// Person has it, is not its to say.
    fn file_beside<'a>(
        &self,
        list: &'a Arrangement,
        file: &str,
        group: GroupId,
    ) -> Option<&'a model::Pane> {
        let asked = self.shows.args.as_object()?;
        (columns(list).filter(|column| column.group == Some(group)))
            .flat_map(|column| &column.panes)
            .find(|pane| {
                pane.shows.project == self.shows.project
                    && pane.shows.kind == self.shows.kind
                    && asked.iter().all(|(arg, given)| {
                        given.is_null()
                            || pane.shows.args.get(arg).is_some_and(|has| {
                                has == given
                                    || arg == file
                                        && (one_way(has) == one_way(given)
                                            || Some(has) == self.given.as_ref())
                            })
                    })
            })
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
            file: _,
            given: _,
            near: _,
        } = self;
        let (grouped, scratch, thread) = (*grouped, *scratch, *thread);
        if let Some(shown) = self.shown(list) {
            return Ok((shown.id, false));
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
            // `shown` has answered.
            again: true,
            ..Opening::of(shows.clone())
        };
        let pane = model::open(list, opening, seed)?;
        if grouped && !stacks {
            model::group_pane(list, pane, seed)?;
        }
        Ok((pane, true))
    }
}
