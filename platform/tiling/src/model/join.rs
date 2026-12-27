//! How two arrangements become one: as the workspaces set aside come
//! back, as a window's own goes over the engine's (ADR 0025, decision 2),
//! and as a device is known by another ID now. Kept apart from `model.rs`
//! for its size; the model's, as the rest.

use super::*;
use crate::placing::Facts;
use std::collections::{HashMap, HashSet};

impl Facts {
    /// Whether two Panes are one by the args their kind calls its own, an
    /// arg left out being as `null`.
    fn same_own(&self, one: &Shown, other: &Shown) -> bool {
        let Some(own) = self.own.get(&one.kind) else {
            return one == other;
        };
        one.project == other.project
            && one.kind == other.kind
            && own.iter().all(|name| one.args[name] == other.args[name])
    }
}

/// Puts an arrangement over the one there is, as a window's over the
/// engine's (ADR 0025, decision 2), with the IDs it holds. What a Task
/// sees twice is kept the first time (`once`).
pub fn take(
    list: &mut Arrangement,
    taken: Arrangement,
    facts: &Facts,
    seed: &Seed,
) -> Result<(), Refusal> {
    let mut all: Arrangement = taken;
    let came = all.len();
    all.append(list);
    once(&mut all, came, facts, seed)?;
    for pane in panes_mut(&mut all) {
        pane.named = kept_name(pane.named.take());
    }
    let mut ids = HashSet::new();
    for workspace in &all {
        let mut fresh = ids.insert(workspace.id.to_string());
        for column in &workspace.columns {
            check_width(column.width.as_deref())?;
            fresh &= ids.insert(column.id.to_string());
            for pane in &column.panes {
                check_shown(&pane.shows)?;
                check_height(pane.height.as_deref())?;
                fresh &= ids.insert(pane.id.to_string());
            }
        }
        if !fresh {
            return Err(Refusal::invalid(
                "Each workspace, column and Pane needs an ID of its own.",
            ));
        }
    }
    normalize(&mut all, seed);
    // Of the empty workspaces, only the last stays.
    // A Project's workspace, emptied, keeps its place (ADR 0102, decision 2).
    let projects: Vec<ProjectId> = all.iter().filter_map(|w| w.project).collect();
    tidy(&mut all, None, &projects);
    *list = all;
    Ok(())
}

/// Keeps the first of each two Panes that are one: a Pane that leads a
/// Group over all the workspaces, any other where one Task sees both
/// (`closed::sees`, `Seen::repeats`). A Group whose own lead is kept
/// elsewhere joins that one: what it shows goes beside it, as what a Task
/// opens does (`Place::Group`), and what it closed last comes back there,
/// unless that Group closed one itself. Where the one kept is in no Group,
/// what the other showed stays where it is, in none. The first `came`
/// workspaces are the one arrangement, the rest the other.
fn once(list: &mut Arrangement, came: usize, facts: &Facts, seed: &Seed) -> Result<(), Refusal> {
    let joins = joins(list, came, &facts.leads);
    let sole = sole(list, came, facts);
    let mut seen: Vec<Seen> = Vec::new();
    let mut joining: Vec<(PaneId, Column)> = Vec::new();
    for (w, workspace) in list.iter_mut().enumerate() {
        for mut column in std::mem::take(&mut workspace.columns) {
            let of = column.group.map(|group| (w < came, group));
            let join = of.and_then(|of| joins.get(&of));
            let group = join.map_or(column.group, |lead| lead.group);
            // What comes to stand in none is no other Task's repeat, but
            // of another that does.
            let (loose, from) = (group.is_none(), group.or(column.group));
            column.panes.retain(|pane| {
                let only = !loose && sole.contains(&(w < came, pane.id));
                let now = Seen {
                    id: pane.id,
                    shows: pane.shows.clone(),
                    loose,
                    from,
                    sole: of.filter(|_| only),
                };
                let twice = seen.iter().any(|kept| now.repeats(kept, facts));
                if !twice {
                    seen.push(now);
                }
                !twice
            });
            match join.filter(|lead| lead.group.is_some()) {
                Some(lead) => joining.push((lead.pane, column)),
                None => workspace.columns.push(Column { group, ..column }),
            }
        }
    }
    for (pane, column) in joining {
        if !column.panes.is_empty() {
            put(list, column, &Place::Group { pane }, None, seed)?;
        }
    }
    // What a Group closed itself goes before what comes to it, but for one
    // a Pane shows again, which is forgotten (`closed::settle`).
    let mut has = HashSet::new();
    for (w, workspace) in list.iter().enumerate() {
        for kept in &workspace.closed {
            let shown = closed::in_sight(list, kept.group, &kept.shows).next();
            if shown.is_none() && !joins.contains_key(&(w < came, kept.group)) {
                has.insert(kept.group);
            }
        }
    }
    for (w, workspace) in list.iter_mut().enumerate() {
        workspace.closed.retain_mut(|closed| {
            let Some(lead) = joins.get(&(w < came, closed.group)) else {
                return true;
            };
            closed.group = lead.group.unwrap_or(closed.group);
            has.insert(closed.group)
        });
    }
    Ok(())
}

/// A Pane as it comes to stand, to tell what comes after it by.
struct Seen {
    id: PaneId,
    shows: Shown,
    /// It stands in no Group now, whichever it is `from`.
    loose: bool,
    from: Option<GroupId>,
    /// The Group it stood in as the Person's only one (`sole`), where it
    /// stands in one now.
    sole: Option<Of>,
}

impl Seen {
    /// Whether it goes where `kept` stays: the same Pane by its ID, or one
    /// a Task sees that shows the very same. And the Person's one Diff in
    /// a Group that joins another with theirs, whatever scope each shows,
    /// as a click there finds the one there is. An Agent's beside it stays
    /// a second (#5488), and so do two the Person opened apart.
    fn repeats(&self, kept: &Seen, facts: &Facts) -> bool {
        let sees = self.loose && kept.loose || closed::sees(self.from, kept.from);
        let soles = self.sole.is_some() && kept.sole.is_some();
        let joined = soles && self.sole != kept.sole && self.from == kept.from;
        facts.same_own(&self.shows, &kept.shows)
            && (self.id == kept.id || joined || sees && self.shows == kept.shows)
    }
}

/// The Panes the Person opened that are their only one in its Group, by
/// the args their kind calls its own: each with whether it is of the
/// arrangement that came. Two of one folder in one Group they opened so.
fn sole(list: &Arrangement, came: usize, facts: &Facts) -> HashSet<(bool, PaneId)> {
    let mut theirs: Vec<(Of, &Pane)> = Vec::new();
    for (w, workspace) in list.iter().enumerate() {
        for column in &workspace.columns {
            let Some(group) = column.group else { continue };
            let opened = column.panes.iter().filter(|pane| pane.by.is_none());
            theirs.extend(opened.map(|pane| ((w < came, group), pane)));
        }
    }
    let same = |one: &(Of, &Pane), other: &(Of, &Pane)| {
        one.0 == other.0 && facts.same_own(&one.1.shows, &other.1.shows)
    };
    (theirs.iter())
        .filter(|one| theirs.iter().filter(|other| same(one, other)).count() == 1)
        .map(|((now, _), pane)| (*now, pane.id))
        .collect()
}

/// A Pane that leads a Group, as the first of its Task's.
#[derive(Clone, Copy)]
struct Lead {
    pane: PaneId,
    group: Option<GroupId>,
}

/// A Group of one of two arrangements: whether of the one that came, and
/// its ID, which both have where one command opened a Task on two devices.
type Of = (bool, GroupId);

/// Takes out each lead that repeats one before it. Answers each Group that
/// is left with none, and the lead it had, where that one is kept.
fn joins(list: &mut Arrangement, came: usize, leads: &BTreeSet<String>) -> HashMap<Of, Lead> {
    let mut first: Vec<(Option<Of>, Lead, Shown)> = Vec::new();
    let mut joins = HashMap::new();
    for (w, workspace) in list.iter_mut().enumerate() {
        for column in &mut workspace.columns {
            let group = column.group;
            let of = group.map(|group| (w < came, group));
            column.panes.retain(|pane| {
                if !leads.contains(&pane.shows.kind) {
                    return true;
                }
                let kept = first
                    .iter()
                    .find(|(.., kept)| same(leads, kept, &pane.shows));
                if let Some(&(_, kept, _)) = kept {
                    if let Some(of) = of {
                        joins.entry(of).or_insert(kept);
                    }
                    return false;
                }
                let lead = Lead {
                    pane: pane.id,
                    group,
                };
                first.push((of, lead, pane.shows.clone()));
                true
            });
        }
    }
    // One with another lead still stays a Group.
    joins.retain(|of, _| !first.iter().any(|(by, ..)| *by == Some(*of)));
    joins
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::{facts, layout, seed, shown, start};
    use serde_json::json;

    /// Workspaces of columns, each with its Group, by a number, and the
    /// Panes in it, by kind and `n`.
    type Standing<'a> = &'a [&'a [(u128, &'a [(&'a str, u32)])]];

    fn standing(project: ProjectId, of: Standing<'_>) -> Arrangement {
        let pane = |&(kind, n): &(&str, u32)| Pane {
            id: PaneId::new(),
            shows: shown(project, kind, n),
            by: None,
            height: None,
            named: None,
        };
        let column = |&(group, panes): &(u128, &[(&str, u32)])| Column {
            group: (group > 0).then(|| GroupId(Uuid::from_u128(group))),
            panes: panes.iter().map(pane).collect(),
            ..new_column(pane(&("a.a", 0)), None, ColumnId::new())
        };
        (of.iter())
            .map(|columns| Workspace {
                columns: columns.iter().map(column).collect(),
                ..blank(WorkspaceId::new())
            })
            .collect()
    }

    /// Each column's Group, as `standing` says it, and its Panes' `n`.
    fn stands(list: &Arrangement) -> Vec<Vec<(u128, Vec<u64>)>> {
        let numbers = layout(list);
        (list.iter().zip(numbers))
            .map(|(w, columns)| {
                let groups = w
                    .columns
                    .iter()
                    .map(|c| c.group.map_or(0, |g| g.0.as_u128()));
                groups.zip(columns).collect()
            })
            .collect()
    }

    const TASK: &str = "agents.task";
    const DIFF: &str = "git.diff";
    const FILES: &str = "files.tree";

    #[test]
    fn what_two_tasks_show_the_same_stays_in_both_as_arrangements_join() {
        let work = ProjectId::new();
        let mut list = standing(work, &[&[(1, &[(TASK, 1)]), (1, &[(DIFF, 9)])]]);
        let now = standing(work, &[&[(2, &[(TASK, 2)]), (2, &[(DIFF, 9), (DIFF, 9)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        // Each Task has the one Diff; twice in one Group it is there once.
        assert_eq!(
            stands(&list),
            [
                vec![(2, vec![2]), (2, vec![9])],
                vec![(1, vec![1]), (1, vec![9])],
                vec![]
            ]
        );

        // One in no Group is seen from each: it is the one, whichever of
        // them comes first.
        let grouped: Standing<'_> = &[&[(1, &[(TASK, 1)]), (1, &[(DIFF, 9)])]];
        let alone: Standing<'_> = &[&[(0, &[(DIFF, 9)])]];
        let mut list = standing(work, grouped);
        take(&mut list, standing(work, alone), &facts(), &seed()).unwrap();
        assert_eq!(
            stands(&list),
            [vec![(0, vec![9])], vec![(1, vec![1])], vec![]]
        );
        let mut list = standing(work, alone);
        take(&mut list, standing(work, grouped), &facts(), &seed()).unwrap();
        assert_eq!(stands(&list), [vec![(1, vec![1]), (1, vec![9])], vec![]]);
    }

    #[test]
    fn a_group_whose_task_stands_elsewhere_joins_it_there() {
        let work = ProjectId::new();
        let aside: Standing<'_> = &[&[
            (1, &[(TASK, 1)]),
            (1, &[(DIFF, 9), (FILES, 8)]),
            (3, &[(TASK, 3)]),
        ]];
        // The Diff it has already goes; the files go beside it.
        let mut list = standing(work, aside);
        let now = standing(work, &[&[(2, &[(TASK, 1)]), (2, &[(DIFF, 9)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(
            stands(&list),
            [
                vec![(2, vec![1]), (2, vec![9, 8])],
                vec![(3, vec![3])],
                vec![]
            ]
        );

        // With nothing beside the Task, both go there.
        let mut list = standing(work, aside);
        let now = standing(work, &[&[(2, &[(TASK, 1)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(stands(&list)[0], [(2, vec![1]), (2, vec![9, 8])]);

        // Right of the Task, wherever it stands in its Group.
        let mut list = standing(work, aside);
        let now = standing(work, &[&[(2, &[(FILES, 7)]), (2, &[(TASK, 1)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(
            stands(&list)[0],
            [(2, vec![7]), (2, vec![1]), (2, vec![9, 8])]
        );

        // One that took the whole screen covers no Task it comes beside.
        let mut list = standing(work, aside);
        list[0].columns[1].full = true;
        let now = standing(work, &[&[(2, &[(TASK, 1)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert!(!list[0].columns[1].full);

        // Taken out of its Group by the Person, it makes none again: they
        // stay where they were, in none.
        let mut list = standing(work, aside);
        let now = standing(work, &[&[(0, &[(TASK, 1)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(
            stands(&list),
            [
                vec![(0, vec![1])],
                vec![(0, vec![9, 8]), (3, vec![3])],
                vec![]
            ]
        );

        // Shown as a tab in another Task's Group, they go right of it.
        let mut list = standing(work, aside);
        let now = standing(
            work,
            &[&[(2, &[(TASK, 2)]), (2, &[(TASK, 1)]), (2, &[(FILES, 7)])]],
        );
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(
            stands(&list)[0],
            [(2, vec![2]), (2, vec![1]), (2, vec![7, 9, 8])]
        );

        // Another Task keeps its own beside them.
        let two: Standing<'_> = &[&[
            (1, &[(TASK, 1)]),
            (1, &[(DIFF, 9)]),
            (3, &[(TASK, 3)]),
            (3, &[(DIFF, 9)]),
        ]];
        let mut list = standing(work, two);
        let now = standing(work, &[&[(0, &[(TASK, 1)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(stands(&list)[1], [(0, vec![9]), (3, vec![3]), (3, vec![9])]);

        // With both Tasks taken out, one Diff stands for both.
        let mut list = standing(work, two);
        let now = standing(work, &[&[(0, &[(TASK, 1)]), (0, &[(TASK, 3)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(stands(&list)[1], [(0, vec![9])]);

        // A Group with another Task in it stays that one's.
        let mut list = standing(work, &[&[(1, &[(TASK, 1), (TASK, 4)]), (1, &[(DIFF, 9)])]]);
        let now = standing(work, &[&[(2, &[(TASK, 1)]), (2, &[(DIFF, 9)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(stands(&list)[1], [(1, vec![4]), (1, vec![9])]);
    }

    #[test]
    fn a_group_one_command_made_on_two_devices_is_one_as_they_join() {
        let work = ProjectId::new();
        let mut list = standing(work, &[&[(1, &[(TASK, 1)]), (1, &[(FILES, 8)])]]);
        let now = standing(work, &[&[(1, &[(TASK, 1)]), (1, &[(DIFF, 9)])]]);
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(stands(&list), [vec![(1, vec![1]), (1, vec![9, 8])], vec![]]);
    }

    #[test]
    fn what_a_group_closed_last_comes_back_in_the_one_it_joins() {
        let work = ProjectId::new();
        let group = |n| GroupId(Uuid::from_u128(n));
        let closed = |of: u128, n: u32| Closed {
            group: group(of),
            shows: shown(work, DIFF, n),
            named: None,
            by: None,
        };
        let aside = || {
            let mut list = standing(work, &[&[(1, &[(TASK, 1)]), (1, &[(FILES, 8)])]]);
            list[0].closed = vec![closed(1, 9)];
            list
        };
        let mut list = aside();
        let now = standing(work, &[&[(2, &[(TASK, 1)])]]);
        take(&mut list, now.clone(), &facts(), &seed()).unwrap();
        assert_eq!(list[0].closed, [closed(2, 9)]);

        // What the one it joins closed itself stays, wherever it is said.
        let mut list = aside();
        let mut now = now;
        now[0].closed = vec![closed(2, 5)];
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(list[0].closed, [closed(2, 5)]);
        // But where a Pane that comes shows the same again.
        let mut list = aside();
        let mut now = standing(work, &[&[(2, &[(TASK, 1)])]]);
        now[0].closed = vec![Closed {
            shows: shown(work, FILES, 8),
            ..closed(2, 8)
        }];
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(list[0].closed, [closed(2, 9)]);
        let mut twice = standing(work, &[&[(2, &[(TASK, 1)]), (1, &[(TASK, 1)])]]);
        twice[0].closed = vec![closed(1, 9), closed(2, 5)];
        take(&mut twice, start(), &facts(), &seed()).unwrap();
        assert_eq!(twice[0].closed, [closed(2, 5)]);
    }

    #[test]
    fn a_project_has_no_second_workspace_left_empty_as_arrangements_join() {
        let work = ProjectId::new();
        let owned = |group| {
            let mut list = standing(work, &[&[(group, &[(TASK, 1)]), (group, &[(FILES, 8)])]]);
            list[0].project = Some(work);
            list
        };
        let (mut list, now) = (owned(1), owned(2));
        take(&mut list, now.clone(), &facts(), &seed()).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0], now[0]);
        // The one it has, emptied, keeps its place.
        let mut empty = owned(1);
        empty[0].columns.clear();
        take(&mut empty, start_at(WorkspaceId::new()), &facts(), &seed()).unwrap();
        assert_eq!(empty[0].project, Some(work));
    }

    #[test]
    fn a_task_is_one_by_its_thread_and_a_pane_by_its_id_as_arrangements_join() {
        let work = ProjectId::new();
        let titled = |title: &str| {
            let mut list = standing(work, &[&[(1, &[(TASK, 1)])]]);
            list[0].columns[0].panes[0].shows.args =
                json!({ "n": 1, "thread": "t", "title": title });
            list
        };
        let mut list = titled("Before");
        take(&mut list, titled("Now"), &facts(), &seed()).unwrap();
        assert_eq!(panes(&list).count(), 1);
        assert_eq!(panes(&list).next().unwrap().shows.args["title"], "Now");

        // Two New Tasks are two: neither has a Thread yet.
        let new = |words: &str| {
            let mut list = titled("");
            list[0].columns[0].panes[0].shows.args = json!({ "thread": null, "ask": words });
            list
        };
        let mut list = new("one");
        take(&mut list, new("two"), &facts(), &seed()).unwrap();
        assert_eq!(panes(&list).count(), 2);

        // Another device's Pane keeps its ID here (ADR 0127), beside
        // another Task too: it is that one Pane.
        let mut list = standing(work, &[&[(1, &[(TASK, 1)]), (1, &[(DIFF, 9)])]]);
        let mut now = standing(work, &[&[(2, &[(TASK, 2)]), (2, &[(DIFF, 9)])]]);
        now[0].columns[1].panes[0].id = list[0].columns[1].panes[0].id;
        take(&mut list, now, &facts(), &seed()).unwrap();
        assert_eq!(
            stands(&list),
            [vec![(2, vec![2]), (2, vec![9])], vec![(1, vec![1])], vec![]]
        );
    }

    #[test]
    fn a_groups_two_diffs_that_join_are_one_but_for_an_agents_or_one_the_person_opened_apart() {
        let facts = Facts {
            own: [(DIFF.to_owned(), vec!["copy".to_owned()])].into(),
            ..facts()
        };
        let work = ProjectId::new();
        let agent = Some(AgentId::new());
        // A Task in `group`, 0 for none, with Diffs beside it: each its
        // scope, the Copy it is of and who opened it.
        type Diff<'a> = (&'a str, Value, Option<AgentId>);
        let beside = |group: u128, diffs: &[Diff<'_>]| {
            let shown = vec![(DIFF, 9); diffs.len()];
            let mut list = standing(work, &[&[(group, &[(TASK, 1)]), (group, &shown)]]);
            for (pane, (scope, copy, by)) in list[0].columns[1].panes.iter_mut().zip(diffs) {
                pane.shows.args = json!({ "scope": scope, "copy": copy });
                pane.by = *by;
            }
            list
        };
        let joined = |now: Arrangement, mut list: Arrangement| {
            take(&mut list, now, &facts, &seed()).unwrap();
            let diffs = panes(&list).filter(|pane| pane.shows.kind == DIFF);
            let scope = |pane: &Pane| pane.shows.args["scope"].as_str().unwrap().to_owned();
            diffs.map(scope).collect::<Vec<_>>()
        };
        let one = |scope: &'static str| (scope, Value::Null, None);
        let agents = |scope: &'static str| (scope, Value::Null, agent);

        // The Person's two become one: the one there now stays.
        let mine = || beside(1, &[one("changes")]);
        assert_eq!(joined(mine(), beside(2, &[one("turn")])), ["changes"]);
        assert_eq!(joined(mine(), beside(1, &[one("turn")])), ["changes"]);
        // One with no `copy` is of the Project's folder as well.
        let mut plain = beside(2, &[one("turn")]);
        plain[0].columns[1].panes[0].shows.args = json!({ "scope": "turn" });
        assert_eq!(joined(mine(), plain), ["changes"]);
        // A Copy's is another.
        let copys = beside(2, &[("turn", json!("one"), None)]);
        assert_eq!(joined(mine(), copys), ["changes", "turn"]);

        // An Agent's stays beside the Person's, whichever comes first,
        // but one that shows the very same is no second.
        let turn = || beside(2, &[agents("turn")]);
        assert_eq!(joined(mine(), turn()), ["changes", "turn"]);
        assert_eq!(joined(turn(), mine()), ["turn", "changes"]);
        assert_eq!(joined(beside(1, &[one("turn")]), turn()), ["turn"]);
        let both = beside(2, &[one("staged"), agents("turn")]);
        assert_eq!(joined(mine(), both), ["changes", "turn"]);
        // Under one ID it is one Pane, whoever opened it: a device showed
        // another scope in it.
        let (now, mut list) = (mine(), turn());
        list[0].columns[1].panes[0].id = now[0].columns[1].panes[0].id;
        assert_eq!(joined(now, list), ["changes"]);

        // Two the Person opened apart in one Group both stay, whatever
        // comes before them.
        let two = || beside(2, &[one("turn"), one("changes")]);
        assert_eq!(joined(vec![], two()), ["turn", "changes"]);
        assert_eq!(joined(mine(), two()), ["changes", "turn"]);
        // One in no Group is no other Task's Diff of another scope.
        assert_eq!(
            joined(beside(0, &[one("commit")]), {
                let mut other = mine();
                other[0].columns[0].panes[0].shows = shown(work, TASK, 2);
                other
            }),
            ["commit", "changes"]
        );
    }
}
