//! Project-row arrangement and lifecycle: `arrange`, `follow`, `unarrange`
//! and `tidy` (ADR 0102; ADR 0150, decision 6). Kept apart from `model.rs`
//! for its size; the model's, as the rest.

use super::*;

/// A Group, or a column in none, that `arrange` moves.
struct Moving {
    /// The Project whose workspace it goes to; none, a free one.
    home: Option<ProjectId>,
    columns: Vec<Column>,
    /// It goes to the start of its Project's workspace, as `Place::Start`
    /// puts a Pane.
    first: bool,
    /// It filled the screen.
    filled: bool,
}

/// Puts every Group, and every column in none, where the row would have
/// opened it (ADR 0102, decisions 4, 7 and 9): on its Project's
/// workspace, when it is one of `projects`, which have one; else last on
/// the top free one. What it is of is its lead's Project, a Pane of one of
/// the kinds that `leads` (an Agent's Thread), else its first Pane's, as
/// when it moves (decision 6). On its Project's workspace, the Person's
/// own column in none, with no Pane an Agent opened, goes to its start,
/// right of the columns in no Group there, in the order they stood (ADR
/// 0134, decision 3). Any other goes last. A Group that filled the screen
/// fills it there, when none does. One already there stays, but for the
/// Person's own column in none past the start, which goes to it; with
/// `only`, only that Project's move, and none already there.
pub fn arrange(
    list: &mut Arrangement,
    projects: &[ProjectId],
    only: Option<ProjectId>,
    leads: &[String],
    seed: &Seed,
) {
    let mut moving = Vec::new();
    for workspace in list.iter_mut() {
        let mut c = 0;
        while c < workspace.columns.len() {
            let range = run(&workspace.columns, c);
            let mut panes = (workspace.columns[range.clone()].iter()).flat_map(|c| &c.panes);
            let lead = panes.clone().find(|pane| leads.contains(&pane.shows.kind));
            // An Agent's: led by its Thread, or with a Pane it opened.
            let of_an_agent = lead.is_some() || panes.any(|pane| pane.by.is_some());
            let project = lead.unwrap_or(&workspace.columns[c].panes[0]).shows.project;
            let home = projects.contains(&project).then_some(project);
            let group = workspace.columns[c].group;
            let first = home.is_some() && group.is_none() && !of_an_agent;
            // On its workspace, but for the Person's own column in none
            // past its start when the Person arranges.
            let settled = !first || only.is_some() || c < at_start(workspace);
            let there = workspace.project == home && settled;
            if there || only.is_some_and(|one| one != project) {
                c = range.end;
                continue;
            }
            let filled = group.is_some() && group == workspace.filled;
            if filled {
                workspace.filled = None;
            }
            moving.push(Moving {
                home,
                columns: workspace.columns.drain(range).collect(),
                first,
                filled,
            });
        }
    }
    let mut made = 0;
    for moving in moving {
        land(list, moving, seed, &mut made);
    }
    normalize(list, seed);
}

/// Puts what `arrange` moves where it goes: on its Project's workspace,
/// or a free one. `made` counts the workspaces the command made so far.
fn land(list: &mut Arrangement, moving: Moving, seed: &Seed, made: &mut usize) {
    let Moving {
        home,
        columns,
        first,
        filled,
    } = moving;
    let w = match home {
        Some(project) => project_workspace(list, project),
        None => free_workspace(list),
    };
    let group = columns[0].group;
    let to = &mut list[w];
    let at = if first {
        at_start(to)
    } else {
        to.columns.len()
    };
    to.columns.splice(at..at, columns);
    if filled && to.filled.is_none() {
        to.filled = group;
    }
    // The empty one at the bottom taken: a new one under it.
    if w == list.len() - 1 {
        list.push(blank(seed.nth(*made)));
        *made += 1;
    }
}

/// What a Pane of a Group that follows its Thread shows on the Project
/// the Thread moved to.
pub enum Again {
    /// These args, there.
    Shows(Value),
    /// Nothing: it closes.
    Closes,
}

/// Puts the Group of `thread`'s Pane of `from` again on `to`, the
/// Project the Thread moved to (ADR 0150, decision 6). Its lead shows
/// the Thread there, with `lead`'s args when given; each Pane of `from`
/// in the Group that `beside` names shows what it says there, or closes,
/// and any other stays as it is. Each keeps its ID and its place. With
/// `home`, in the row, the Group then goes where the row would have
/// opened it, as `arrange` puts one: on `to`'s workspace when it is one
/// of `projects`, else on a free one. Whether a Pane showed the Thread:
/// with none, as once it followed, nothing changes.
#[allow(clippy::too_many_arguments)]
pub fn follow(
    list: &mut Arrangement,
    leads: &[String],
    thread: &Value,
    (from, to): (ProjectId, ProjectId),
    lead: Option<Value>,
    beside: Vec<(PaneId, Again)>,
    home: Option<&[ProjectId]>,
    seed: &Seed,
) -> Result<bool, Refusal> {
    let led = panes(list).find(|pane| {
        pane.shows.project == from
            && leads.contains(&pane.shows.kind)
            && pane.shows.args.get("thread") == Some(thread)
    });
    let Some(led) = led.map(|pane| pane.id) else {
        return Ok(false);
    };
    let at = spot(list, led)?;
    let group = run(&list[at.workspace].columns, at.column);
    let mut closes = Vec::new();
    for column in &mut list[at.workspace].columns[group] {
        for pane in &mut column.panes {
            if pane.shows.project != from {
                continue;
            }
            if pane.id == led {
                pane.shows.project = to;
                if let Some(args) = &lead {
                    pane.shows.args = args.clone();
                }
                continue;
            }
            match beside.iter().find(|(named, _)| *named == pane.id) {
                Some((_, Again::Shows(args))) => {
                    pane.shows.project = to;
                    pane.shows.args = args.clone();
                }
                Some((_, Again::Closes)) => closes.push(pane.id),
                None => {}
            }
        }
    }
    for pane in closes {
        close(list, pane, seed)?;
    }
    closed::left(list, led, from)?;
    // Any other Pane that shows the Thread shows it there too, where it
    // stands: the Group is its first Pane's.
    for pane in panes_mut(list) {
        let shows = &mut pane.shows;
        if shows.project == from
            && leads.contains(&shows.kind)
            && shows.args.get("thread") == Some(thread)
        {
            shows.project = to;
            if let Some(args) = &lead {
                shows.args = args.clone();
            }
        }
    }
    let Some(projects) = home else {
        return Ok(true);
    };
    let at = spot(list, led)?;
    let workspace = &mut list[at.workspace];
    let home = projects.contains(&to).then_some(to);
    if workspace.project == home {
        return Ok(true);
    }
    let group = run(&workspace.columns, at.column);
    let id = workspace.columns[at.column].group;
    let filled = id.is_some() && id == workspace.filled;
    if filled {
        workspace.filled = None;
    }
    let moving = Moving {
        home,
        columns: workspace.columns.drain(group).collect(),
        first: false,
        filled,
    };
    land(list, moving, seed, &mut 0);
    normalize(list, seed);
    Ok(true)
}

/// Puts back `before`, the workspaces as they stood before the last
/// Arrange by Project, while `list` stands as it left them, `after` (ADR
/// 0102, decision 9). Each Pane keeps the args and the name it has now.
pub fn unarrange(
    list: &mut Arrangement,
    mut before: Arrangement,
    after: &Arrangement,
) -> Result<(), Refusal> {
    if standing(list) != standing(after) {
        return Err(Refusal::conflict("Can't undo: the workspaces changed."));
    }
    for pane in panes_mut(&mut before) {
        if let Some(now) = panes(list).find(|now| now.id == pane.id) {
            pane.shows.args = now.shows.args.clone();
            pane.named = now.named.clone();
        }
    }
    *list = before;
    Ok(())
}

/// How `list` stands, each Pane's args and name left out, as they change
/// while the Pane works, a terminal's folder and program, a browser's
/// page, a Thread's title; and the empty workspaces, which the window lets
/// go as the Person leaves them.
fn standing(list: &Arrangement) -> Arrangement {
    let mut list = list.clone();
    list.retain(|workspace| !workspace.columns.is_empty());
    for pane in panes_mut(&mut list) {
        pane.shows.args = Value::Null;
        pane.named = None;
    }
    list
}

/// Lets every empty workspace go but `keep`, the one the Person looks at,
/// the last, and those of the `projects` that keep their place while they
/// have Threads (ADR 0102, decision 2), each its first.
pub fn tidy(list: &mut Arrangement, keep: Option<WorkspaceId>, projects: &[ProjectId]) {
    let last = list.last().map(|w| w.id);
    let mut owned = BTreeSet::new();
    list.retain(|w| {
        let first = w.project.filter(|project| owned.insert(*project));
        !w.columns.is_empty()
            || Some(w.id) == keep
            || Some(w.id) == last
            || first.is_some_and(|p| projects.contains(&p))
    });
}
