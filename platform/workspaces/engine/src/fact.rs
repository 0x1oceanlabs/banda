//! What the module writes to the machine's log, declared once ([`Fact`]),
//! and what a change of an arrangement says ([`Changed`], [`Aside`]).

use crate::{PaneAsked, Stood};
use banda_kernel::DeviceId;
use banda_tiling::model;
use model::{Arrangement, Named, PaneId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

banda_kernel::facts! {
    /// What the workspaces module writes: each change of an arrangement,
    /// by the command that made it, with what changed ([`Changed`]); where
    /// a Pane stands or no longer does ([`Stood`]); and a Pane an Agent
    /// asked for ([`PaneAsked`]).
    pub enum Fact in "workspaces/", version 1 {
        /// A Pane was opened, brought back by `reopen`, or placed where an
        /// Agent asked.
        #[serde(rename = "opened")]
        Opened(Changed),
        /// A Pane was closed.
        #[serde(rename = "closed")]
        Closed(Changed),
        /// A Pane, a column, a Group or a workspace was moved, or a Thread's
        /// Panes followed it to another Project.
        #[serde(rename = "moved")]
        Moved(Changed),
        /// A Pane's args changed: its payload says them.
        #[serde(rename = "updated")]
        Updated(Changed),
        /// What a Pane shows was named: its payload says it.
        #[serde(rename = "named")]
        Named(Changed),
        /// A column started a Group of its own.
        #[serde(rename = "grouped")]
        Grouped(Changed),
        /// A column left its Group, or joined the one beside it.
        #[serde(rename = "regrouped")]
        Regrouped(Changed),
        /// Every Pane was put where the row would have opened it.
        #[serde(rename = "arranged")]
        Arranged(Changed),
        /// The workspaces were put back as they stood before the last Arrange.
        #[serde(rename = "unarranged")]
        Unarranged(Changed),
        /// A window's arrangement was put over the engine's.
        #[serde(rename = "taken")]
        Taken(Changed),
        /// Every empty workspace went but the one looked at and the last.
        #[serde(rename = "tidied")]
        Tidied(Changed),
        /// The upper tile of a Group's side panel was given its share of the
        /// panel's height.
        #[serde(rename = "tiled")]
        Tiled(Changed),
        /// A column was given its width.
        #[serde(rename = "sized")]
        Sized(Changed),
        /// Every Pane of a column was made as high as the others.
        #[serde(rename = "evened")]
        Evened(Changed),
        /// A column's Group takes the whole screen, or no longer does.
        #[serde(rename = "filled")]
        Filled(Changed),
        /// A Pane was given its share of its column's height.
        #[serde(rename = "heightened")]
        Heightened(Changed),
        /// A column takes the whole screen, or no longer does.
        #[serde(rename = "maximized")]
        Maximized(Changed),
        /// A column's Panes show one above another, or as a Deck.
        #[serde(rename = "displayed")]
        Displayed(Changed),
        /// The workspaces were set aside.
        #[serde(rename = "set_aside")]
        SetAside(Changed),
        /// The workspaces set aside came back.
        #[serde(rename = "brought_back")]
        BroughtBack(Changed),
        /// An arrangement came from a device's ID before to its ID now.
        #[serde(rename = "came")]
        Came(Changed),
        /// A Pane stands in a device's arrangement here, as it is placed or
        /// its kind or args change, shown or set aside.
        #[serde(rename = "pane.shown")]
        PaneShown(Stood),
        /// A Pane no longer stands in a device's arrangement here as its
        /// Project's: it closed, its arrangement was reset, it went with
        /// its device, or it shows another Project's now. Moved within the
        /// arrangement, it stays.
        #[serde(rename = "pane.left")]
        PaneLeft(Stood),
        /// An Agent asked for a Pane, which a window that shows its Task
        /// places (ADR 0120).
        #[serde(rename = "pane.asked")]
        PaneAsked(PaneAsked),
    }
}

/// What a change of an arrangement says: the arrangement after it, or, for
/// `updated`, a Pane's new args, and for `named`, what it said it shows;
/// and the device whose arrangement
/// changed, left out for this machine's own window's.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct Changed {
    #[serde(flatten)]
    pub change: Change,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<DeviceId>,
}

/// What changed in an arrangement, as its event says it.
#[derive(Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export_to = "workspaces/")]
pub enum Change {
    /// The arrangement after the workspaces were set aside or came back,
    /// and what is aside now.
    Aside {
        workspaces: Arrangement,
        // Read only where it is said, even as null: a `Whole` has none.
        #[serde(deserialize_with = "Option::deserialize")]
        aside: Option<Aside>,
    },
    Whole {
        workspaces: Arrangement,
    },
    Args {
        pane: PaneId,
        args: Value,
    },
    Named {
        pane: PaneId,
        named: Option<Named>,
    },
}

/// The workspaces set aside, as the Person is told of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct Aside {
    pub workspaces: u32,
    pub panes: u32,
}

impl Aside {
    pub(crate) fn of(list: &Arrangement) -> Option<Aside> {
        let panes = model::panes(list).count() as u32;
        let workspaces = list.iter().filter(|w| !w.columns.is_empty()).count() as u32;
        (panes > 0).then_some(Aside { workspaces, panes })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each shape a change says is read back as itself: `Change` is
    /// untagged, so its variants are told apart by their fields alone.
    #[test]
    fn each_change_is_read_back_as_the_shape_it_was_said_as() {
        let pane = model::Seed::of("a").pane();
        let said = [
            Change::Aside {
                workspaces: vec![],
                aside: None,
            },
            Change::Aside {
                workspaces: vec![],
                aside: Some(Aside {
                    workspaces: 1,
                    panes: 2,
                }),
            },
            Change::Whole { workspaces: vec![] },
            Change::Args {
                pane,
                args: Value::Null,
            },
            Change::Named { pane, named: None },
        ];
        for change in said {
            let shape = std::mem::discriminant(&change);
            let fact = Fact::SetAside(Changed {
                change,
                device: None,
            });
            let back: Fact = serde_json::from_value(serde_json::to_value(&fact).unwrap()).unwrap();
            let Fact::SetAside(Changed { change, .. }) = back else {
                panic!("read back as another kind");
            };
            assert_eq!(std::mem::discriminant(&change), shape);
        }
    }
}
