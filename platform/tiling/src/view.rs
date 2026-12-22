//! What a device looks at, and what a change to the arrangement does to
//! it (ADR 0135, decisions 7 and 9; laws 1, 2 and 7). The view is each
//! device's own (ADR 0025, decision 1): the workspace on screen, each
//! workspace's focused column and each column's shown Pane. The engine
//! keeps none of it and does not know the device in front; the rule is
//! here, one pure function, and each client runs it on its own view.
//!
//! [`look`] reads the view over an arrangement:
//!
//! - **The Person's eyes** (law 2). The focus and the screen go where the
//!   Person's act aims them (`aim`: a Pane they opened, moved or asked
//!   for again, law 7), and nowhere else. What an Agent or another device
//!   changes moves neither (law 1): what the view names stays in focus
//!   wherever it stands now.
//! - **After a close** (decision 7). When the Pane in focus on a workspace
//!   is there no more, the focus goes back to the Pane that had it before,
//!   while that one still stands on the workspace. Else, in a stack, to
//!   the Pane that takes its place; else to the column on the left.
//! - **The screen** stays on its workspace; one that goes leaves it on
//!   the one that takes its place.
//! - **A side whole** (ADR 0188; #3254). A column the Person gave its
//!   Group's card whole, as they hid the side panel or spread it, stays
//!   so while it stands, its Group has another column, and the focus of
//!   its workspace is not on the Group's other side. The sides are the
//!   Group's first column, its Thread's, and the columns after it, the
//!   side panel's one or two tiles (#2742, row 39). The focus gone
//!   to the other side takes it back, by a gesture or after a close;
//!   the focus gone to another Group keeps it. What an Agent opens moves
//!   no focus (law 1), so a panel hidden stays hidden.
//!
//! - **A Thread beside** (ADR 0188; #3426, row 96). A Thread the Person
//!   put beside another's stays a tab of that one's card while both
//!   stand. One Thread, one place: a Thread is a host or beside, never
//!   both, beside one host at most, and never beside itself; the pair put
//!   last wins, so one put beside while beside another moves, and one put
//!   beside while it hosts lets its own go.
//!
//! It reads the arrangement by its IDs alone, as text ([`Shape`]), so it
//! asks nothing of what a Pane shows, and a client hands it no more.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// The arrangement as the view reads it: each workspace's columns and
/// each column's Panes, by their IDs.
#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(transparent)]
#[ts(export, export_to = "workspaces/")]
pub struct Shape(pub Vec<ShapeWorkspace>);

#[derive(Clone, Debug, Deserialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct ShapeWorkspace {
    pub id: String,
    pub columns: Vec<ShapeColumn>,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct ShapeColumn {
    pub id: String,
    /// Its Group, by its ID: which columns stand in one. Left out, none.
    #[serde(default)]
    #[ts(optional)]
    pub group: Option<String>,
    pub panes: Vec<ShapePane>,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct ShapePane {
    pub id: String,
}

/// An ID and where it stood, so a neighbour takes its place when it goes.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct Held {
    pub id: String,
    pub at: usize,
}

/// What the Person looks at on one device.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct View {
    /// The workspace on screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub current: Option<Held>,
    /// Each workspace's focused column, by the workspace's ID.
    #[serde(default)]
    pub focus: BTreeMap<String, Held>,
    /// Each column's shown Pane, by the column's ID.
    #[serde(default)]
    pub active: BTreeMap<String, Held>,
    /// The Panes that had the focus on each workspace, by its ID, the
    /// last one last and each once: where the focus goes back to after a
    /// close.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(as = "Option<BTreeMap<String, Vec<String>>>", optional)]
    pub trail: BTreeMap<String, Vec<String>>,
    /// The columns that have their Group's card whole, by ID, in the
    /// arrangement's order: a side the Person gave all of the card, the
    /// other one hidden behind it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub whole: Vec<String>,
    /// The Threads shown beside another's in its card, by their Panes'
    /// IDs, the pair put last last. Left out, none: an older page or view
    /// draws as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ThreadBeside>>", optional)]
    pub beside: Vec<ThreadBeside>,
}

/// A Thread shown beside another's: `thread` is a tab of `host`'s card.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct ThreadBeside {
    pub host: String,
    pub thread: String,
}

/// How many Panes a workspace's trail remembers.
const TRAIL: usize = 16;

/// `view` over the arrangement `shape` as it stands now, with the
/// Person's act aimed at the Pane `aim`, if they did one that aims: the
/// view to draw, each ID with the place it has now, and to look by next.
/// What it names nothing for is the first: a workspace's first column, a
/// column's first Pane.
pub fn look(shape: &Shape, view: &View, aim: Option<&str>) -> View {
    let aimed = aim.and_then(|pane| {
        let found = |(w, workspace)| place_in(workspace, pane).map(|(c, p)| (w, c, p));
        shape.0.iter().enumerate().find_map(found)
    });
    let current = match aimed {
        Some((w, ..)) => w,
        None => stays(view.current.as_ref(), shape.0.len(), |w| &shape.0[w].id),
    };
    let mut next = View::default();
    let mut looking = None;
    for (w, workspace) in shape.0.iter().enumerate() {
        let columns = &workspace.columns;
        let mut active: Vec<usize> = columns
            .iter()
            .map(|column| {
                let shown = view.active.get(&column.id);
                stays(shown, column.panes.len(), |p| &column.panes[p].id)
            })
            .collect();
        let focus = match aimed {
            Some((at, c, p)) if at == w => {
                active[c] = p;
                c
            }
            _ => focus_of(workspace, view, &mut active),
        };
        let held = |id: &String, at| Held { id: id.clone(), at };
        if let Some(column) = columns.get(focus) {
            next.focus
                .insert(workspace.id.clone(), held(&column.id, focus));
        }
        for (column, &at) in columns.iter().zip(&active) {
            if let Some(pane) = column.panes.get(at) {
                next.active.insert(column.id.clone(), held(&pane.id, at));
            }
        }
        let focused = (columns.get(focus))
            .filter(|_| w == current)
            .and_then(|column| column.panes.get(active[focus]))
            .map(|pane| pane.id.as_str());
        looking = focused.or(looking);
        let trail = trail_of(workspace, view, focused);
        if !trail.is_empty() {
            next.trail.insert(workspace.id.clone(), trail);
        }
    }
    next.beside = beside_of(shape, view);
    if !view.whole.is_empty() {
        // Only the focus on screen can give a side back. A Thread as
        // a tab is on its host's panel, even across workspaces. Neither
        // its own Group nor a workspace's last focus decides (#4919).
        let focus = looking.map(
            |id| match next.beside.iter().find(|pair| pair.thread == id) {
                Some(pair) => (pair.host.as_str(), true),
                None => (id, false),
            },
        );
        for workspace in &shape.0 {
            next.whole.extend(whole_in(workspace, view, focus));
        }
    }
    next.current = (shape.0.get(current)).map(|workspace| Held {
        id: workspace.id.clone(),
        at: current,
    });
    next
}

/// The workspace's focused column where no act aims: where the Pane in
/// focus stands on the workspace now; else as after a close (decision 7).
/// `active` takes the Pane the focus is on.
fn focus_of(workspace: &ShapeWorkspace, view: &View, active: &mut [usize]) -> usize {
    let columns = &workspace.columns;
    let Some(was) = view.focus.get(&workspace.id) else {
        return 0;
    };
    let column = columns.iter().position(|column| column.id == was.id);
    // With its column gone, the column on the left.
    let left = || {
        was.at
            .saturating_sub(1)
            .min(columns.len().saturating_sub(1))
    };
    let Some(pane) = view.active.get(&was.id).map(|pane| pane.id.as_str()) else {
        // The view names no Pane there: the column, or what took its place.
        return column.unwrap_or_else(left);
    };
    // The Pane in focus still stands here, in its column or another; else
    // the focus goes back to the last Pane that had it before and stands.
    let trail = view.trail.get(&workspace.id).into_iter().flatten().rev();
    let before = trail.filter(|one| one.as_str() != pane);
    let stands = (place_in(workspace, pane)).or_else(|| {
        before
            .map(String::as_str)
            .find_map(|one| place_in(workspace, one))
    });
    if let Some((c, p)) = stands {
        active[c] = p;
        return c;
    }
    // In a stack, the Pane that takes its place, as `active` has it.
    column.unwrap_or_else(left)
}

/// The workspace's trail after this look: what the view had, of the Panes
/// that still stand here, with the Pane `focused` now last. The Pane in
/// focus is one the Person looks at, on the workspace on screen: a
/// workspace they never came to has no trail.
fn trail_of(workspace: &ShapeWorkspace, view: &View, focused: Option<&str>) -> Vec<String> {
    let mut trail: Vec<String> = (view.trail.get(&workspace.id).into_iter().flatten())
        .filter(|pane| Some(pane.as_str()) != focused && place_in(workspace, pane).is_some())
        .cloned()
        .collect();
    trail.extend(focused.map(str::to_owned));
    let over = trail.len().saturating_sub(TRAIL);
    trail.split_off(over)
}

/// A side named in the view keeps the whole card while its Group has
/// another side and the focus has not crossed to it. Keep every column
/// of the side so one tile can close. `focus` names the Pane and whether
/// the focus is on a Thread beside it.
fn whole_in<'a>(
    workspace: &'a ShapeWorkspace,
    view: &'a View,
    focus: Option<(&str, bool)>,
) -> impl Iterator<Item = String> + 'a {
    let columns = &workspace.columns;
    // A column's side of its Group: the first column, or those after it.
    let side = |column: &'a ShapeColumn| {
        let group = column.group.as_ref()?;
        let first = (columns.iter()).find(|one| one.group.as_ref() == Some(group))?;
        Some((group, first.id == column.id))
    };
    let focused = focus.and_then(|(pane, beside)| {
        let (at, _) = place_in(workspace, pane)?;
        let (group, first) = side(&columns[at])?;
        Some((group, first && !beside))
    });
    let across = move |one: &'a ShapeColumn, other| {
        (side(one).zip(other))
            .is_some_and(|((group, first), (its, leads))| group == its && first != leads)
    };
    let named = move |column: &'a ShapeColumn| {
        (columns.iter()).any(|one| view.whole.contains(&one.id) && side(one) == side(column))
    };
    (columns.iter())
        .filter(move |column| {
            named(column)
                && columns.iter().any(|other| across(column, side(other)))
                && !across(column, focused)
        })
        .map(|column| column.id.clone())
}

/// The pairs of the view that hold now: both Panes stand, each Pane in
/// one pair at most, the one put last winning, in the order they were put.
fn beside_of(shape: &Shape, view: &View) -> Vec<ThreadBeside> {
    let stands = |pane: &str| shape.0.iter().any(|w| place_in(w, pane).is_some());
    let mut taken: Vec<&str> = Vec::new();
    let mut kept: Vec<ThreadBeside> = Vec::new();
    for pair in view.beside.iter().rev() {
        let (host, thread) = (pair.host.as_str(), pair.thread.as_str());
        let free = !taken.contains(&host) && !taken.contains(&thread);
        if host != thread && free && stands(host) && stands(thread) {
            taken.extend([host, thread]);
            kept.push(pair.clone());
        }
    }
    kept.reverse();
    kept
}

/// Where a held ID stands among `len` things, each named by `id`: where
/// it is now; gone, the place it had, which the one after it took; none
/// held, the first.
fn stays<'a>(held: Option<&Held>, len: usize, id: impl Fn(usize) -> &'a String) -> usize {
    let Some(held) = held else { return 0 };
    (0..len)
        .find(|&at| *id(at) == held.id)
        .unwrap_or_else(|| held.at.min(len.saturating_sub(1)))
}

/// Where Pane `pane` stands on `workspace`: its column, and its place in
/// the column.
fn place_in(workspace: &ShapeWorkspace, pane: &str) -> Option<(usize, usize)> {
    workspace
        .columns
        .iter()
        .enumerate()
        .find_map(|(c, column)| {
            let p = column.panes.iter().position(|one| one.id == pane)?;
            Some((c, p))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A workspace `id` of columns, each of its Panes' IDs. A column is
    /// named by its first Pane, so it is the same one in the arrangement
    /// before and after.
    fn workspace(id: &str, columns: &[&[&str]]) -> ShapeWorkspace {
        let columns = columns.iter().map(|panes| ShapeColumn {
            id: format!("column of {}", panes[0]),
            group: None,
            panes: (panes.iter())
                .map(|pane| ShapePane {
                    id: (*pane).to_owned(),
                })
                .collect(),
        });
        ShapeWorkspace {
            id: id.to_owned(),
            columns: columns.collect(),
        }
    }

    /// One workspace, `w`.
    fn one(columns: &[&[&str]]) -> Shape {
        Shape(vec![workspace("w", columns)])
    }

    /// One workspace, `w`, of Groups: each a name and its columns, named
    /// as `workspace` names them.
    fn grouped(groups: &[(&str, &[&[&str]])]) -> Shape {
        let columns = groups.iter().flat_map(|(group, columns)| {
            let mut columns = workspace("w", columns).columns;
            for column in &mut columns {
                column.group = Some((*group).to_owned());
            }
            columns
        });
        Shape(vec![ShapeWorkspace {
            id: "w".to_owned(),
            columns: columns.collect(),
        }])
    }

    /// `view` with the column of `pane` given its Group's card whole, as
    /// a client's gesture sets it.
    fn whole(view: &View, pane: &str) -> View {
        let whole = vec![format!("column of {pane}")];
        View {
            whole,
            ..view.clone()
        }
    }

    /// The Pane in focus on the workspace on screen.
    fn focused(view: &View) -> &str {
        let workspace = &view.current.as_ref().unwrap().id;
        &view.active[&view.focus[workspace].id].id
    }

    /// The view after the Person aims at each of `panes` in turn.
    fn after(shape: &Shape, panes: &[&str]) -> View {
        panes
            .iter()
            .fold(View::default(), |view, pane| look(shape, &view, Some(pane)))
    }

    #[test]
    fn with_no_view_the_first_of_each_is_looked_at() {
        let shape = one(&[&["a", "b"], &["c"]]);
        let looked = look(&shape, &View::default(), None);
        assert_eq!(looked.current.as_ref().map(|held| held.at), Some(0));
        assert_eq!(looked.focus["w"].at, 0);
        assert_eq!(focused(&looked), "a");
    }

    #[test]
    fn the_persons_act_aims_the_focus_and_the_screen() {
        let shape = Shape(vec![
            workspace("w", &[&["a"]]),
            workspace("v", &[&["b"], &["c", "d"]]),
        ]);
        let looked = look(&shape, &View::default(), Some("d"));
        assert_eq!(focused(&looked), "d");
        assert_eq!(looked.current.as_ref().map(|held| held.at), Some(1));
        // Law 7: a Pane shown already is only aimed at again.
        let again = look(&shape, &looked, Some("a"));
        assert_eq!(focused(&again), "a");
        // A Pane the arrangement does not show yet aims at nothing.
        let gone = look(&shape, &again, Some("z"));
        assert_eq!(focused(&gone), "a");
    }

    #[test]
    fn what_another_changes_moves_neither_the_focus_nor_the_screen() {
        // Laws 1 and 2: an Agent opens a Pane left of the one in focus,
        // and a workspace above the one on screen.
        let before = Shape(vec![workspace("w", &[&["a"], &["b"]])]);
        let view = after(&before, &["b"]);
        let now = Shape(vec![
            workspace("new", &[&["x"]]),
            workspace("w", &[&["agents"], &["a"], &["b", "more"]]),
        ]);
        let looked = look(&now, &view, None);
        assert_eq!(looked.current.as_ref().map(|held| held.at), Some(1));
        assert_eq!(focused(&looked), "b");
    }

    #[test]
    fn after_a_close_the_focus_goes_back_to_the_pane_that_had_it_before() {
        // Decision 7: the Person looked at a, then c, then b.
        let before = one(&[&["a"], &["b"], &["c"]]);
        let view = after(&before, &["a", "c", "b"]);
        assert_eq!(view.trail["w"], ["a", "c", "b"]);
        // b closes: back to c, on its right, not to the column on the left.
        let closed = one(&[&["a"], &["c"]]);
        let looked = look(&closed, &view, None);
        assert_eq!(focused(&looked), "c");
        // c closes too: back to a.
        let last = one(&[&["a"]]);
        assert_eq!(focused(&look(&last, &looked, None)), "a");
    }

    #[test]
    fn it_goes_back_only_to_a_pane_that_still_stands_on_the_workspace() {
        let before = Shape(vec![
            workspace("w", &[&["a"], &["b"], &["c"]]),
            workspace("v", &[]),
        ]);
        let view = after(&before, &["a", "c"]);
        // a moved to another workspace, and c closed: the column on the
        // left of where c stood.
        let now = Shape(vec![workspace("w", &[&["b"]]), workspace("v", &[&["a"]])]);
        let looked = look(&now, &view, None);
        assert_eq!(looked.current.as_ref().map(|held| held.at), Some(0));
        assert_eq!(focused(&looked), "b");
    }

    #[test]
    fn in_a_stack_with_none_before_the_pane_that_takes_its_place() {
        let before = one(&[&["a", "b", "c"]]);
        let view = after(&before, &["b"]);
        let closed = one(&[&["a", "c"]]);
        assert_eq!(focused(&look(&closed, &view, None)), "c");
        // With one before it, back to that one, in the stack or not.
        let view = after(&before, &["a", "b"]);
        assert_eq!(focused(&look(&closed, &view, None)), "a");
    }

    #[test]
    fn with_none_before_and_its_column_gone_the_column_on_the_left() {
        let before = one(&[&["a"], &["b"], &["c"]]);
        let view = after(&before, &["c"]);
        let closed = one(&[&["a"], &["b"]]);
        assert_eq!(focused(&look(&closed, &view, None)), "b");
        // The first column gone: the one that takes its place.
        let view = after(&before, &["a"]);
        let closed = one(&[&["b"], &["c"]]);
        assert_eq!(focused(&look(&closed, &view, None)), "b");
    }

    #[test]
    fn a_pane_in_focus_whose_column_went_keeps_the_focus_where_it_stands() {
        // Its column joined the one on its left, by another's hand.
        let before = one(&[&["a"], &["b"]]);
        let view = after(&before, &["b"]);
        let joined = one(&[&["a", "b"]]);
        assert_eq!(focused(&look(&joined, &view, None)), "b");
    }

    #[test]
    fn a_workspace_that_goes_leaves_the_screen_on_the_one_that_takes_its_place() {
        let before = Shape(vec![
            workspace("w", &[&["a"]]),
            workspace("v", &[&["b"]]),
            workspace("u", &[&["c"]]),
        ]);
        let view = after(&before, &["b"]);
        let now = Shape(vec![workspace("w", &[&["a"]]), workspace("u", &[&["c"]])]);
        let looked = look(&now, &view, None);
        assert_eq!(focused(&looked), "c");
        // The last one gone: the last that is left.
        let view = after(&before, &["c"]);
        let now = Shape(vec![workspace("w", &[&["a"]]), workspace("v", &[&["b"]])]);
        assert_eq!(focused(&look(&now, &view, None)), "b");
    }

    #[test]
    fn the_trail_keeps_each_pane_once_and_forgets_what_left() {
        let shape = one(&[&["a"], &["b"], &["c"]]);
        let view = after(&shape, &["a", "b", "a", "c", "a"]);
        assert_eq!(view.trail["w"], ["b", "c", "a"]);
        let less = one(&[&["a"], &["c"]]);
        assert_eq!(look(&less, &view, None).trail["w"], ["c", "a"]);
        let many: Vec<String> = (0..TRAIL + 4).map(|n| format!("p{n}")).collect();
        let panes: Vec<&str> = many.iter().map(String::as_str).collect();
        let columns: Vec<&[&str]> = panes.chunks(1).collect();
        let wide = one(&columns);
        assert_eq!(after(&wide, &panes).trail["w"].len(), TRAIL);
    }

    #[test]
    fn the_pane_in_focus_keeps_it_in_whatever_column_it_stands_now() {
        // Another's hand took b out of the stack it shared with a.
        let before = one(&[&["a", "b"]]);
        let view = after(&before, &["b"]);
        let apart = one(&[&["a"], &["b"]]);
        assert_eq!(focused(&look(&apart, &view, None)), "b");
    }

    #[test]
    fn a_side_whole_stays_until_the_focus_goes_to_its_groups_other_side() {
        // A Task's Thread and its side panel; beside it, another Task.
        let shape = grouped(&[("t", &[&["thread"], &["files"]]), ("u", &[&["other"]])]);
        let hidden = whole(&after(&shape, &["thread"]), "thread");
        let looked = look(&shape, &hidden, None);
        assert_eq!(looked.whole, ["column of thread"]);
        // Its Agent opens a Pane: no focus moves (law 1), the panel
        // stays hidden.
        let more = grouped(&[
            ("t", &[&["thread"], &["files", "diff"]]),
            ("u", &[&["other"]]),
        ]);
        assert_eq!(look(&more, &looked, None).whole, ["column of thread"]);
        // The Person goes to another Task and comes back: hidden still.
        let away = look(&shape, &looked, Some("other"));
        assert_eq!(away.whole, ["column of thread"]);
        assert_eq!(look(&shape, &away, Some("thread")).whole, looked.whole);
        // They go to a Pane of the panel: the two stand beside each
        // other, and going back to the Thread hides nothing again.
        let beside = look(&shape, &looked, Some("files"));
        assert!(beside.whole.is_empty());
        assert!(look(&shape, &beside, Some("thread")).whole.is_empty());
    }

    #[test]
    fn the_panel_whole_stays_so_as_the_focus_goes_between_its_two_tiles() {
        // The Thread, and the panel split in two (#2742, row 39).
        let shape = grouped(&[("t", &[&["thread"], &["files"], &["shell"]])]);
        let spread = whole(&after(&shape, &["files"]), "files");
        let lower = look(&shape, &spread, Some("shell"));
        assert_eq!(lower.whole, ["column of files", "column of shell"]);
        assert_eq!(look(&shape, &lower, Some("files")).whole, lower.whole);
        // Its upper tile closed, the lower one has the card still.
        let closed = grouped(&[("t", &[&["thread"], &["shell"]])]);
        let left = look(&closed, &lower, None);
        assert_eq!(left.whole, ["column of shell"]);
        assert_eq!(focused(&left), "shell");
        // The Thread is the other side, from either tile.
        assert!(look(&shape, &lower, Some("thread")).whole.is_empty());
        // And the panel hidden comes back as the focus goes to either.
        let hidden = whole(&after(&shape, &["thread"]), "thread");
        assert!(look(&shape, &hidden, Some("shell")).whole.is_empty());
    }

    #[test]
    fn a_close_that_sends_the_focus_to_the_other_side_takes_the_side_back() {
        // The panel whole, a Pane of it in focus after the Thread. That
        // Pane closes, by anyone, and the focus goes back to the Thread
        // (decision 7) with no gesture: the panel stands, and is whole no
        // more.
        let shape = grouped(&[("t", &[&["thread"], &["files", "diff"]])]);
        let spread = whole(&after(&shape, &["thread", "diff"]), "files");
        assert_eq!(look(&shape, &spread, None).whole, ["column of files"]);
        let closed = grouped(&[("t", &[&["thread"], &["files"]])]);
        let looked = look(&closed, &spread, None);
        assert_eq!(focused(&looked), "thread");
        assert!(looked.whole.is_empty());
    }

    #[test]
    fn a_group_left_with_one_column_has_no_side_whole() {
        let shape = grouped(&[("t", &[&["thread"], &["files"]])]);
        let hidden = whole(&after(&shape, &["thread"]), "thread");
        let alone = grouped(&[("t", &[&["thread"]])]);
        let looked = look(&alone, &hidden, None);
        assert!(looked.whole.is_empty());
        // A Pane that comes beside it later is not hidden by a side
        // nobody saw whole.
        assert!(look(&shape, &looked, None).whole.is_empty());
        // A column in no Group is never a side.
        let loose = one(&[&["thread"], &["files"]]);
        assert!(look(&loose, &hidden, None).whole.is_empty());
    }

    #[test]
    fn two_views_over_one_arrangement_keep_each_its_own_side_whole() {
        // Rule 5 of the window: one device hides the panel, the other
        // looks at the same Task and sees the two sides.
        let shape = grouped(&[("t", &[&["thread"], &["files"]])]);
        let here = whole(&after(&shape, &["thread"]), "thread");
        let there = after(&shape, &["files"]);
        assert_eq!(look(&shape, &here, None).whole, ["column of thread"]);
        assert!(look(&shape, &there, None).whole.is_empty());
    }

    #[test]
    fn a_workspace_the_person_never_came_to_has_no_trail() {
        let shape = Shape(vec![
            workspace("w", &[&["a"]]),
            workspace("v", &[&["p"], &["q"], &["r"]]),
        ]);
        let view = after(&shape, &["a"]);
        assert_eq!(view.trail.get("v"), None);
        // They go there, to r, and close it: the column on its left, not p,
        // which was only first.
        let view = look(&shape, &view, Some("r"));
        assert_eq!(view.trail["v"], ["r"]);
        let closed = Shape(vec![
            workspace("w", &[&["a"]]),
            workspace("v", &[&["p"], &["q"]]),
        ]);
        assert_eq!(focused(&look(&closed, &view, None)), "q");
    }

    /// `view` with `thread` put beside `host`, as a client's gesture puts it.
    fn put(view: &View, host: &str, thread: &str) -> View {
        let mut beside = view.beside.clone();
        beside.push(ThreadBeside {
            host: host.into(),
            thread: thread.into(),
        });
        View {
            beside,
            ..view.clone()
        }
    }

    fn pairs(view: &View) -> Vec<(&str, &str)> {
        (view.beside.iter())
            .map(|one| (one.host.as_str(), one.thread.as_str()))
            .collect()
    }

    #[test]
    fn a_thread_beside_is_on_its_hosts_panel_not_in_its_own_group() {
        let mut shape = grouped(&[
            ("a", &[&["host"], &["files"], &["lower"]]),
            ("b", &[&["tab"], &["other"]]),
        ]);
        for across in [false, true] {
            if across {
                let columns = shape.0[0].columns.split_off(3);
                shape.0.push(ShapeWorkspace {
                    id: "v".to_owned(),
                    columns,
                });
            }
            let view = put(&after(&shape, &["host"]), "host", "tab");
            let mut view = whole(&view, "files");
            view.whole.push("column of other".into());
            let tab = look(&shape, &view, Some("tab"));
            assert_eq!(focused(&tab), "tab");
            assert_eq!(
                tab.whole,
                ["column of files", "column of lower", "column of other"]
            );
            assert_eq!(look(&shape, &tab, None), tab);
            let lower = look(&shape, &tab, Some("lower"));
            assert_eq!(lower.whole, tab.whole);
            let host = look(&shape, &tab, Some("host"));
            assert_eq!(host.whole, ["column of other"]);
            let hidden = whole(&host, "host");
            assert!(look(&shape, &hidden, Some("tab")).whole.is_empty());
        }
    }

    #[test]
    fn a_view_with_no_beside_reads_as_none_and_says_none() {
        // A page or a view older than the pairs: drawn as before.
        let view: View = serde_json::from_str(r#"{"focus":{},"active":{}}"#).unwrap();
        assert!(view.beside.is_empty());
        let said = serde_json::to_string(&View::default()).unwrap();
        assert!(!said.contains("beside"));
    }

    #[test]
    fn a_thread_beside_stays_while_both_stand() {
        let shape = Shape(vec![
            workspace("w", &[&["a"], &["b"]]),
            workspace("v", &[&["c"]]),
        ]);
        let view = put(&after(&shape, &["a"]), "a", "c");
        let looked = look(&shape, &view, None);
        assert_eq!(pairs(&looked), [("a", "c")]);
        // Its Thread closed, the pair goes with it.
        let gone = Shape(vec![workspace("w", &[&["a"], &["b"]])]);
        assert!(look(&gone, &looked, None).beside.is_empty());
    }

    #[test]
    fn one_thread_one_place_the_pair_put_last_winning() {
        let shape = one(&[&["a"], &["b"], &["c"]]);
        let view = after(&shape, &["a"]);
        // Never beside itself.
        assert!(look(&shape, &put(&view, "a", "a"), None).beside.is_empty());
        // Beside another host: it moves.
        let moved = put(&put(&view, "a", "c"), "b", "c");
        assert_eq!(pairs(&look(&shape, &moved, None)), [("b", "c")]);
        // Put beside while it hosts one: its own goes.
        let hosts = put(&put(&view, "a", "b"), "c", "a");
        assert_eq!(pairs(&look(&shape, &hosts, None)), [("c", "a")]);
        // A host put beside: the Thread beside it is let go.
        let host = put(&put(&view, "a", "b"), "b", "c");
        assert_eq!(pairs(&look(&shape, &host, None)), [("b", "c")]);
    }
}
