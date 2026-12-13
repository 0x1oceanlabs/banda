//! What a Group closed last, and how it comes back (#2742, row 56). The
//! arrangement keeps it, one for each Group (`Workspace.closed`), so the
//! engine alone holds it, it lives as long as the workspaces do, and a
//! client that draws ahead keeps the same by the same code.
//!
//! `close` is the close of a hand, a window's or an Agent's: it keeps
//! what the Pane showed, then closes it as `model::close` does. A close
//! the model makes itself, as of a draft moved to another Project, keeps
//! nothing. `reopen` opens what was kept again, as a new Pane: `pane.left`
//! was said of the old one. What is kept is forgotten once it is brought
//! back, once a Pane shows the same again, and with its Group (`settle`).

use crate::model::{self, Arrangement, GroupId, Named, Opening, PaneId, Place, Seed, Shown};
use crate::placing::Facts;
use banda_base::{AgentId, ProjectId, Refusal};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The Pane a Group closed last: what it showed, what it was called and
/// the Agent that opened it. Its ID is not kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Closed {
    /// The Group it was in, which it comes back to.
    pub group: GroupId,
    #[serde(flatten)]
    #[ts(flatten)]
    pub shows: Shown,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub named: Option<Named>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by: Option<AgentId>,
}

/// Whether a closed Pane of `kind` is kept: not one that leads a Group, a
/// Thread's, which its own list brings back, nor one whose close ends
/// what it shows, as a terminal's ends its program (`Facts::gone`).
fn comes_back(facts: &Facts, kind: &str) -> bool {
    !facts.leads.contains(kind) && !facts.gone.contains(kind)
}

/// Closes a Pane as `workspaces.close` says, for the window, an Agent and
/// `banda` alike. What one in a Group showed is kept first, in place of
/// what its Group kept before, where its kind comes back by `facts`; a
/// close that keeps nothing leaves what was kept. So does the close of
/// one of two Panes that show the same: the other still shows it.
pub fn close(
    list: &mut Arrangement,
    pane: PaneId,
    facts: &Facts,
    seed: &Seed,
) -> Result<(), Refusal> {
    let at = model::spot(list, pane)?;
    let column = &list[at.workspace].columns[at.column];
    let closing = &column.panes[at.pane];
    let twins = model::panes(list).filter(|other| other.shows == closing.shows);
    if let Some(group) = column.group
        && comes_back(facts, &closing.shows.kind)
        && twins.count() == 1
    {
        let kept = Closed {
            group,
            shows: closing.shows.clone(),
            named: closing.named.clone(),
            by: closing.by,
        };
        let closed = &mut list[at.workspace].closed;
        closed.retain(|kept| kept.group != group);
        closed.push(kept);
    }
    model::close(list, pane, seed)
}

/// Brings back the Pane `group` closed last, as a new Pane with the name
/// it had: last into the Group's column right of its first, or into a new
/// one there, as `Place::Group` puts one, as wide as `facts` say a new
/// column of its kind is. Answers the Pane, and whether it is new: one
/// that shows the same already is answered as it stands.
pub fn reopen(
    list: &mut Arrangement,
    group: GroupId,
    facts: &Facts,
    seed: &Seed,
) -> Result<(PaneId, bool), Refusal> {
    let kept = list.iter_mut().find_map(|workspace| {
        let closed = &mut workspace.closed;
        let at = closed.iter().position(|kept| kept.group == group)?;
        Some(closed.remove(at))
    });
    let Some(Closed {
        shows, named, by, ..
    }) = kept
    else {
        return Err(Refusal::not_found("Nothing was closed in this Group."));
    };
    if let Some(shown) = model::showing(list, &shows) {
        return Ok((shown.id, false));
    }
    let first = (list.iter().flat_map(|workspace| &workspace.columns))
        .find(|column| column.group == Some(group))
        .and_then(|column| column.panes.first())
        .ok_or_else(|| Refusal::not_found("The Group is gone."))?;
    let opening = Opening {
        place: Some(Place::Group { pane: first.id }),
        width: facts.width(&shows.kind),
        by,
        ..Opening::of(shows)
    };
    let pane = model::open(list, opening, seed)?;
    let at = model::spot(list, pane)?;
    list[at.workspace].columns[at.column].panes[at.pane].named = named;
    Ok((pane, true))
}

/// Keeps the rule of what is kept, as `model`'s `normalize` keeps the
/// arrangement's: it stays with its Group, on the workspace the Group
/// stands on now, and goes with it, and once a Pane shows the same.
pub(crate) fn settle(list: &mut Arrangement) {
    let closed: Vec<Closed> = (list.iter_mut())
        .flat_map(|workspace| std::mem::take(&mut workspace.closed))
        .collect();
    for kept in closed {
        if model::showing(list, &kept.shows).is_some() {
            continue;
        }
        let stands = list.iter_mut().find(|w| model::holds(w, kept.group));
        if let Some(workspace) = stands {
            workspace.closed.push(kept);
        }
    }
}

/// Forgets what the Group of `pane` closed of the Project `from`, as its
/// Thread moved to another: that stays the Project's it left.
pub(crate) fn left(list: &mut Arrangement, pane: PaneId, from: ProjectId) -> Result<(), Refusal> {
    let at = model::spot(list, pane)?;
    let workspace = &mut list[at.workspace];
    let group = workspace.columns[at.column].group;
    (workspace.closed).retain(|kept| Some(kept.group) != group || kept.shows.project != from);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::columns::Display;
    use crate::model::tests::{opened, seed, shown, start};
    use crate::model::{follow, move_group, name, named_of};
    use serde_json::json;

    const THREAD: &str = "agents.task";

    /// The facts as the window parts say them: a Thread leads its Group,
    /// and a terminal's close ends its program.
    fn facts() -> Facts {
        Facts {
            leads: [THREAD.to_owned()].into(),
            gone: ["terminal.terminal".to_owned()].into(),
            ..Facts::default()
        }
    }

    /// A Thread with a Deck of `kinds` right of it, in one Group: the
    /// Group, the Thread's Pane and the Deck's, numbered from 2.
    fn task(list: &mut Arrangement, work: ProjectId, kinds: &[&str]) -> (GroupId, Vec<PaneId>) {
        let thread = opened(list, shown(work, THREAD, 1), None);
        let group = Place::Group { pane: thread };
        let mut panes = vec![thread];
        for (n, kind) in (2..).zip(kinds) {
            panes.push(opened(list, shown(work, kind, n), Some(group.clone())));
        }
        (group_of(list, thread).unwrap(), panes)
    }

    /// The Group a Pane's column is in.
    fn group_of(list: &Arrangement, pane: PaneId) -> Option<GroupId> {
        let at = model::spot(list, pane).unwrap();
        list[at.workspace].columns[at.column].group
    }

    /// The top workspace's columns, each column's Panes by their args' `n`.
    fn layout(list: &Arrangement) -> Vec<Vec<u64>> {
        let n = |pane: &model::Pane| pane.shows.args["n"].as_u64().unwrap();
        let columns = list[0].columns.iter();
        columns.map(|c| c.panes.iter().map(n).collect()).collect()
    }

    /// What the workspaces keep, each by the workspace that keeps it and
    /// its args' `n`.
    fn kept(list: &Arrangement) -> Vec<(usize, u64)> {
        let n = |kept: &Closed| kept.shows.args["n"].as_u64().unwrap();
        let all = list.iter().enumerate();
        all.flat_map(|(w, workspace)| workspace.closed.iter().map(move |kept| (w, n(kept))))
            .collect()
    }

    #[test]
    fn a_group_keeps_the_pane_it_closed_last_and_brings_it_back_by_its_name() {
        let mut list = start();
        let work = ProjectId::new();
        let (group, panes) = task(&mut list, work, &["git.diff", "browser.browser"]);
        let fix = Some(Named {
            title: "Fix".into(),
            detail: None,
        });
        name(&mut list, panes[1], fix.clone()).unwrap();
        close(&mut list, panes[2], &facts(), &seed()).unwrap();
        assert_eq!(kept(&list), [(0, 3)]);
        // One deep: the next close in the Group takes its place.
        close(&mut list, panes[1], &facts(), &seed()).unwrap();
        let diff = Closed {
            group,
            shows: shown(work, "git.diff", 2),
            named: fix.clone(),
            by: None,
        };
        assert_eq!(list[0].closed, [diff]);
        assert_eq!(layout(&list), [vec![1]]);
        // It comes back as a new Pane, in a Deck right of the Thread, in
        // its Group, called as it was; and what was kept is forgotten.
        let again = seed();
        assert_eq!(
            reopen(&mut list, group, &facts(), &again),
            Ok((again.pane(), true))
        );
        assert_ne!(again.pane(), panes[1]);
        assert_eq!(layout(&list), [vec![1], vec![2]]);
        assert_eq!(group_of(&list, again.pane()), Some(group));
        assert_eq!(list[0].columns[1].display, Some(Display::Deck));
        assert_eq!(named_of(&list, again.pane()), fix.as_ref());
        assert!(kept(&list).is_empty());
        let none = reopen(&mut list, group, &facts(), &seed()).unwrap_err();
        assert_eq!(none.code, banda_base::Code::NotFound);
        assert_eq!(none.message, "Nothing was closed in this Group.");
    }

    #[test]
    fn a_terminal_a_task_and_a_pane_in_no_group_are_not_kept() {
        let mut list = start();
        let work = ProjectId::new();
        let (group, panes) = task(&mut list, work, &["files.tree", "terminal.terminal"]);
        let lone = opened(&mut list, shown(work, "git.diff", 9), None);
        assert_eq!(group_of(&list, lone), None);
        close(&mut list, lone, &facts(), &seed()).unwrap();
        assert!(kept(&list).is_empty());
        // A terminal's close, and a close the model makes itself, leave
        // what the Group kept: the last Pane that comes back.
        close(&mut list, panes[1], &facts(), &seed()).unwrap();
        close(&mut list, panes[2], &facts(), &seed()).unwrap();
        let into = Some(Place::Group { pane: panes[0] });
        let other = opened(&mut list, shown(work, "git.diff", 4), into);
        model::close(&mut list, other, &seed()).unwrap();
        assert_eq!(kept(&list), [(0, 2)]);
        // The Task's own Pane is not kept, and the Group goes with it:
        // what it kept is forgotten.
        close(&mut list, panes[0], &facts(), &seed()).unwrap();
        assert!(kept(&list).is_empty());
        let gone = reopen(&mut list, group, &facts(), &seed()).unwrap_err();
        assert_eq!(gone.code, banda_base::Code::NotFound);
    }

    #[test]
    fn it_comes_back_as_wide_as_its_kind_opens_and_a_twin_keeps_nothing() {
        let mut list = start();
        let work = ProjectId::new();
        let (group, panes) = task(&mut list, work, &["files.tree"]);
        let lists = Facts {
            narrow: ["files.tree".to_owned()].into(),
            narrowest: Some("1/4".to_owned()),
            ..facts()
        };
        close(&mut list, panes[1], &lists, &seed()).unwrap();
        reopen(&mut list, group, &lists, &seed()).unwrap();
        assert_eq!(list[0].columns[1].width.as_deref(), Some("1/4"));
        // One of two Panes that show the same: the other still shows it,
        // so nothing is kept, and what was kept stays.
        let files = list[0].columns[1].panes[0].id;
        let into = Some(Place::Group { pane: panes[0] });
        let diff = opened(&mut list, shown(work, "git.diff", 5), into.clone());
        let twin = Opening {
            place: into,
            again: true,
            ..Opening::of(shown(work, "files.tree", 2))
        };
        let twin = model::open(&mut list, twin, &seed()).unwrap();
        close(&mut list, diff, &lists, &seed()).unwrap();
        close(&mut list, twin, &lists, &seed()).unwrap();
        assert_eq!(kept(&list), [(0, 5)]);
        assert_eq!(layout(&list), [vec![1], vec![2]]);
        assert_eq!(list[0].columns[1].panes[0].id, files);
    }

    #[test]
    fn a_group_that_goes_as_its_column_leaves_it_takes_what_it_kept() {
        let mut list = start();
        let work = ProjectId::new();
        let (_, panes) = task(&mut list, work, &["git.diff"]);
        close(&mut list, panes[1], &facts(), &seed()).unwrap();
        assert_eq!(kept(&list), [(0, 2)]);
        let column = list[0].columns[0].id;
        model::regroup(&mut list, column, model::Toward::Left).unwrap();
        assert_eq!(group_of(&list, panes[0]), None);
        assert!(kept(&list).is_empty());
    }

    #[test]
    fn what_a_group_kept_moves_with_it_and_is_forgotten_once_shown_again() {
        let mut list = start();
        let work = ProjectId::new();
        let (group, panes) = task(&mut list, work, &["git.diff", "files.tree"]);
        close(&mut list, panes[1], &facts(), &seed()).unwrap();
        // The Group moved to another workspace: what it kept goes there.
        let bottom = list.last().unwrap().id;
        let first = list[0].columns[0].id;
        move_group(&mut list, first, bottom, 0, &seed()).unwrap();
        let at = model::spot(&list, panes[0]).unwrap().workspace;
        assert_ne!(at, 0);
        assert_eq!(kept(&list), [(at, 2)]);
        assert_eq!(group_of(&list, panes[0]), Some(group));
        // Shown again by any open, it is no longer one to bring back.
        let into = Some(Place::Group { pane: panes[0] });
        opened(&mut list, shown(work, "git.diff", 2), into);
        assert!(kept(&list).is_empty());
        assert!(reopen(&mut list, group, &facts(), &seed()).is_err());
    }

    #[test]
    fn a_group_that_follows_its_thread_forgets_what_it_closed_where_it_was() {
        let mut list = start();
        let (work, other) = (ProjectId::new(), ProjectId::new());
        let (_, panes) = task(&mut list, work, &["git.diff", "files.tree"]);
        close(&mut list, panes[1], &facts(), &seed()).unwrap();
        let thread = json!(1);
        list[0].columns[0].panes[0].shows.args = json!({ "thread": thread });
        let leads = [THREAD.to_owned()];
        let to = (work, other);
        let moved = follow(
            &mut list,
            &leads,
            &thread,
            to,
            None,
            Vec::new(),
            None,
            &seed(),
        );
        assert_eq!(moved, Ok(true));
        assert!(kept(&list).is_empty());
    }
}
