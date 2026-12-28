//! Pane, column and workspace edits: closing, updating, naming, moving,
//! sizing and display mode. Kept apart from `model.rs` for its size; the
//! model's, as the rest.

use super::*;

/// Closes a Pane. Its column goes when it was the last there.
pub fn close(list: &mut Arrangement, pane: PaneId, seed: &Seed) -> Result<(), Refusal> {
    let at = spot(list, pane)?;
    list[at.workspace].columns[at.column].panes.remove(at.pane);
    normalize(list, seed);
    Ok(())
}

/// Keeps new args for a Pane, which stays where it is. Another Pane may
/// show the same then: a Pane opens once, but its args are its kind's.
pub fn update(list: &mut Arrangement, pane: PaneId, args: Value) -> Result<(), Refusal> {
    let at = spot(list, pane)?;
    let shows = &mut list[at.workspace].columns[at.column].panes[at.pane].shows;
    check_shown(&Shown {
        args: args.clone(),
        ..shows.clone()
    })?;
    shows.args = args;
    Ok(())
}

/// The args a Pane shows, if the workspaces show it.
pub fn args_of(list: &Arrangement, pane: PaneId) -> Option<&Value> {
    panes(list).find(|p| p.id == pane).map(|p| &p.shows.args)
}

/// Keeps what a Pane said it shows now, or with none forgets it: its
/// kind names it then (`kept_name`).
pub fn name(list: &mut Arrangement, pane: PaneId, named: Option<Named>) -> Result<(), Refusal> {
    let named = kept_name(named);
    let at = spot(list, pane)?;
    list[at.workspace].columns[at.column].panes[at.pane].named = named;
    Ok(())
}

/// What a Pane said it shows now, if it said so.
pub fn named_of(list: &Arrangement, pane: PaneId) -> Option<&Named> {
    panes(list).find(|p| p.id == pane)?.named.as_ref()
}

/// Moves a Pane to `place`, counted as if it had left its own already.
/// Alone in its column, it takes the column along to a place of a column's
/// own, with its width and display; in its column's stack, it changes
/// places there.
pub fn move_pane(
    list: &mut Arrangement,
    pane: PaneId,
    place: &Place,
    grouped: Option<bool>,
    seed: &Seed,
) -> Result<(), Refusal> {
    if matches!(*place, Place::Beside { pane: other, .. } if other == pane) {
        return Err(Refusal::invalid("A Pane moves beside another, not itself."));
    }
    let at = spot(list, pane)?;
    let here = list[at.workspace].id;
    let from = &mut list[at.workspace].columns;
    let mut moving = from[at.column].panes.remove(at.pane);
    // Its height was of the column it leaves.
    moving.height = None;
    let column = if from[at.column].panes.is_empty() {
        if matches!(*place, Place::Stack { column, .. } if column == from[at.column].id) {
            from[at.column].panes.push(moving);
            return Ok(());
        }
        let mut column = from.remove(at.column);
        column.panes = vec![moving];
        column
    } else {
        // Taken out of its column to one of its own beside it, a Pane
        // stays in the column's Group (ADR 0065, decision 4).
        let own = &from[at.column];
        let beside = match *place {
            Place::Column { workspace, index } => {
                workspace == here && (index == at.column || index == at.column + 1)
            }
            Place::Beside { pane, side } => {
                matches!(side, Side::Left | Side::Right) && own.panes.iter().any(|p| p.id == pane)
            }
            _ => false,
        };
        let group = own.group.filter(|_| beside);
        Column {
            group,
            ..new_column(moving, None, seed.column())
        }
    };
    put(list, column, place, grouped, seed)?;
    normalize(list, seed);
    Ok(())
}

/// Moves a column to a workspace, `index` from the left, counted as if it
/// had left its place already; past the last, the last.
pub fn move_column(
    list: &mut Arrangement,
    column: ColumnId,
    workspace: WorkspaceId,
    index: usize,
    seed: &Seed,
) -> Result<(), Refusal> {
    let (w, c) = column_at(list, column)?;
    let moving = list[w].columns.remove(c);
    put(
        list,
        moving,
        &Place::Column { workspace, index },
        None,
        seed,
    )?;
    normalize(list, seed);
    Ok(())
}

/// Moves a workspace, its columns and all, `index` from the top, counted
/// as if it had left its place already: as niri's `move-workspace-up`, or
/// one dragged in the overview. Past the last, the last above the empty
/// one at the bottom, which stays where it is.
pub fn move_workspace(
    list: &mut Arrangement,
    workspace: WorkspaceId,
    index: usize,
) -> Result<(), Refusal> {
    let w = workspace_at(list, workspace)?;
    if w + 1 == list.len() {
        return Err(Refusal::invalid(
            "The empty workspace at the bottom stays there.",
        ));
    }
    let moving = list.remove(w);
    list.insert(above_empty(list, index), moving);
    Ok(())
}

/// Gives a column its width, left out for the look's; it no longer takes
/// the whole screen, as niri's.
pub fn size(
    list: &mut Arrangement,
    column: ColumnId,
    width: Option<String>,
) -> Result<(), Refusal> {
    check_width(width.as_deref())?;
    let (w, c) = column_at(list, column)?;
    // A Group that filled the screen no longer does: its columns' shares
    // change.
    if list[w].filled.is_some() && list[w].filled == list[w].columns[c].group {
        list[w].filled = None;
    }
    let column = &mut list[w].columns[c];
    column.width = width;
    column.full = false;
    Ok(())
}

/// Gives a column its share of its Group's side panel's height, where it
/// is the panel's upper tile in the new window's card; left out, half.
pub fn tile_height(
    list: &mut Arrangement,
    column: ColumnId,
    height: Option<String>,
) -> Result<(), Refusal> {
    check_share(height.as_deref(), "height", "side panel")?;
    column_mut(list, column)?.height = height;
    Ok(())
}

/// Gives a Pane its share of its column's height, left out for an even
/// one, as niri's window heights.
pub fn height(list: &mut Arrangement, pane: PaneId, height: Option<String>) -> Result<(), Refusal> {
    check_height(height.as_deref())?;
    let at = spot(list, pane)?;
    list[at.workspace].columns[at.column].panes[at.pane].height = height;
    Ok(())
}

/// Makes every Pane of a column as high as the others.
pub fn even(list: &mut Arrangement, column: ColumnId) -> Result<(), Refusal> {
    for pane in &mut column_mut(list, column)?.panes {
        pane.height = None;
    }
    Ok(())
}

/// Whether a column takes the whole screen; its width stays for after.
pub fn maximize(list: &mut Arrangement, column: ColumnId, full: bool) -> Result<(), Refusal> {
    column_mut(list, column)?.full = full;
    Ok(())
}

/// Shows a column's Panes one above another or as a Deck; left out, as the
/// look says.
pub fn display(
    list: &mut Arrangement,
    column: ColumnId,
    display: Option<Display>,
) -> Result<(), Refusal> {
    column_mut(list, column)?.display = display;
    Ok(())
}
