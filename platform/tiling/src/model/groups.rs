//! Group operations on an arrangement: starting, joining, leaving, moving
//! and filling a Group (ADR 0065). Kept apart from `model.rs` for its
//! size; the model's, as the rest.

use super::*;

/// Whether the column at `c` stands with one Group's columns on both
/// sides of it. (`inside` asks it of the gap before a column.)
fn flanked(columns: &[Column], c: usize) -> bool {
    let left = c.checked_sub(1).and_then(|i| columns[i].group);
    left.is_some() && columns.get(c + 1).and_then(|o| o.group) == left
}

/// The columns of the Group the one at `c` is in, as a range of
/// `columns`: it alone when it is in none.
pub(crate) fn run(columns: &[Column], c: usize) -> std::ops::Range<usize> {
    let Some(group) = columns[c].group else {
        return c..c + 1;
    };
    let start = (columns[..c].iter())
        .rposition(|other| other.group != Some(group))
        .map_or(0, |i| i + 1);
    let end = (columns[c..].iter())
        .position(|other| other.group != Some(group))
        .map_or(columns.len(), |i| c + i);
    start..end
}

/// A column just put at `at` of workspace `w` joins the Group whose
/// columns stand on both sides of it, as one put inside a Group does;
/// else it goes `into` the Group the mouse said, or none; else it leaves
/// its own when that Group's other columns stand elsewhere.
pub(super) fn settle(list: &mut Arrangement, w: usize, at: usize, into: Option<Option<GroupId>>) {
    let columns = &list[w].columns;
    let left = at.checked_sub(1).and_then(|i| columns[i].group);
    let right = columns.get(at + 1).and_then(|other| other.group);
    if flanked(columns, at) {
        list[w].columns[at].group = left;
        return;
    }
    if let Some(group) = into {
        list[w].columns[at].group = group;
        return;
    }
    let Some(own) = columns[at].group else {
        return;
    };
    let beside = left == Some(own) || right == Some(own);
    let elsewhere = list.iter().enumerate().any(|(v, workspace)| {
        (workspace.columns.iter().enumerate())
            .any(|(i, other)| other.group == Some(own) && (v, i) != (w, at))
    });
    if !beside && elsewhere {
        list[w].columns[at].group = None;
    }
}

/// Whether `at`, a place between two columns, stands inside a Group:
/// between two of its columns.
fn inside(columns: &[Column], at: usize) -> bool {
    let left = at
        .checked_sub(1)
        .and_then(|i| columns.get(i))
        .and_then(|c| c.group);
    left.is_some() && columns.get(at).and_then(|c| c.group) == left
}

/// Starts a Group of a column alone, as `Alt+G`, for others to join; one
/// in a Group stays in it.
pub fn group(list: &mut Arrangement, column: ColumnId, seed: &Seed) -> Result<(), Refusal> {
    column_mut(list, column)?
        .group
        .get_or_insert_with(|| seed.group());
    Ok(())
}

/// Takes `pane` out of its Group when that Group holds nothing else: a
/// Pane no Group is of, as a terminal, that took the place of a Group's
/// one Pane, as a new Task's not yet started (ADR 0143, decision 2). A
/// Group with another Pane or column keeps it, as what its Thread opens
/// in its place.
pub fn loosen_alone(list: &mut Arrangement, pane: PaneId) -> Result<(), Refusal> {
    let at = spot(list, pane)?;
    let columns = &mut list[at.workspace].columns;
    let Some(group) = columns[at.column].group else {
        return Ok(());
    };
    let alone = columns[at.column].panes.len() == 1
        && columns
            .iter()
            .filter(|one| one.group == Some(group))
            .count()
            == 1;
    if alone {
        columns[at.column].group = None;
        settled(list);
    }
    Ok(())
}

/// Starts a Group of the column that shows `pane`, as `group` does: as a
/// Thread opens (ADR 0065, decision 7).
pub fn group_pane(list: &mut Arrangement, pane: PaneId, seed: &Seed) -> Result<(), Refusal> {
    let at = spot(list, pane)?;
    group(list, list[at.workspace].columns[at.column].id, seed)
}

/// A column in a Group leaves it `toward` that side, past its Group's
/// columns there; one in none joins the Group beside it that way, as
/// `Alt+Shift+[` and `]` (ADR 0065).
pub fn regroup(list: &mut Arrangement, column: ColumnId, toward: Toward) -> Result<(), Refusal> {
    let (w, c) = column_at(list, column)?;
    let columns = &mut list[w].columns;
    if columns[c].group.is_some() {
        let group = run(columns, c);
        let mut leaving = columns.remove(c);
        leaving.group = None;
        let at = match toward {
            Toward::Left => group.start,
            Toward::Right => group.end - 1,
        };
        columns.insert(at, leaving);
        settled(list);
        return Ok(());
    }
    let beside = match toward {
        Toward::Left => c.checked_sub(1),
        Toward::Right => Some(c + 1),
    };
    let Some(group) = beside.and_then(|b| columns.get(b)).and_then(|o| o.group) else {
        return Err(Refusal::invalid(
            "No Group stands beside the column that way.",
        ));
    };
    columns[c].group = Some(group);
    Ok(())
}

/// Moves the Group a column is in, its columns all and in their order, to
/// a workspace, `index` from the left, counted as if it had left its
/// place; a place inside another Group is past it, as Groups don't nest.
/// A column in none moves as `move_column` moves it.
pub fn move_group(
    list: &mut Arrangement,
    column: ColumnId,
    workspace: WorkspaceId,
    index: usize,
    seed: &Seed,
) -> Result<(), Refusal> {
    let (w, c) = column_at(list, column)?;
    let Some(group) = list[w].columns[c].group else {
        return move_column(list, column, workspace, index, seed);
    };
    let to = workspace_at(list, workspace)?;
    let group_run = run(&list[w].columns, c);
    let moving: Vec<Column> = list[w].columns.drain(group_run).collect();
    if list[w].filled == Some(group) {
        list[w].filled = None;
        list[to].filled = Some(group);
    }
    let columns = &mut list[to].columns;
    let mut at = index.min(columns.len());
    if inside(columns, at) {
        at = run(columns, at).end;
    }
    columns.splice(at..at, moving);
    normalize(list, seed);
    Ok(())
}

/// Whether the Group a column is in takes the whole screen, its columns
/// keeping their shares of it, as `Alt+M`; their widths stay for after.
pub fn fill(list: &mut Arrangement, column: ColumnId, fill: bool) -> Result<(), Refusal> {
    let (w, c) = column_at(list, column)?;
    let Some(group) = list[w].columns[c].group else {
        return Err(Refusal::invalid("The column is in no Group."));
    };
    list[w].filled = fill.then_some(group);
    Ok(())
}
