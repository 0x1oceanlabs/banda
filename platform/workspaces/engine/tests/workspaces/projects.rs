//! Moving panes across projects, command IDs, arrange-by-project undo and remote opens.

use super::*;

#[tokio::test]
async fn of_its_own_projects_the_engine_takes_no_ones_word() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = |project, said: bool| {
        let args = json!({ "thread": Uuid::now_v7().to_string() });
        let params = json!({
            "project": project, "kind": "agents.task", "args": args, "scratch": said,
        });
        machine.command("workspaces.open", params)
    };
    // Its own Project keeps its workspace, whatever the window says.
    thread(work, true).await.unwrap();
    let list = machine.list().await;
    assert_eq!(list["workspaces"][0]["project"], json!(work));
    // One it does not know, another machine's, is as the window says: of
    // no Project, on a free workspace, or a Project's, on its own.
    let (none, theirs) = (ProjectId::new(), ProjectId::new());
    thread(none, true).await.unwrap();
    thread(theirs, false).await.unwrap();
    let list = machine.list().await;
    assert!(list["workspaces"][1].get("project").is_none());
    assert_eq!(list["workspaces"][2]["project"], json!(theirs));
}

#[tokio::test]
async fn a_pane_moved_to_another_project_goes_home_and_the_one_it_was_leaves() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let other = machine.project("Other").await;
    let thread = |project, more| {
        machine.command("workspaces.open", numbered(project, "agents.task", 1, more))
    };
    let draft = thread(work, json!({})).await.unwrap()["pane"].clone();
    let moved = json!({ "instead": draft, "moved": true });
    let now = thread(other, moved).await.unwrap()["pane"].clone();
    // One command, one event: no workspace is drawn empty in between.
    let list = machine.opened().await;
    assert_eq!(machine.events().await.len(), 2);
    assert_eq!(list["workspaces"][0]["project"], json!(work));
    assert_eq!(layout(&list), [vec![], vec![vec![1]], vec![]]);
    assert_eq!(list["workspaces"][1]["project"], json!(other));
    assert_eq!(list["workspaces"][1]["columns"][0]["panes"][0]["id"], now);
    assert!(group_of(&list, &now).is_string());
}

#[tokio::test]
async fn a_moved_threads_group_follows_it_to_its_new_project_once() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    // The Project it moved to is another machine's: this engine knows
    // it by its ID alone, and the window says it has a workspace.
    let there = ProjectId::new();
    let args = json!({ "n": 1, "thread": "one" });
    let task = json!({ "project": work, "kind": "agents.task", "args": args });
    let lead = machine.command("workspaces.open", task).await.unwrap()["pane"].clone();
    let group = json!({ "place": { "to": "group", "pane": lead } });
    let beside =
        |kind, n| machine.command("workspaces.open", numbered(work, kind, n, group.clone()));
    let files = beside("files.tree", 2).await.unwrap()["pane"].clone();
    let busy = beside("terminal.terminal", 3).await.unwrap()["pane"].clone();
    let before = machine.events().await.len();

    let follow = json!({
        "thread": "one", "from": work, "to": there, "projects": [work, there],
        "panes": [{ "pane": files, "args": { "n": 20 } }],
    });
    machine
        .command("workspaces.follow", follow.clone())
        .await
        .unwrap();
    // One command, one event, and no leads said: the kinds that open
    // grouped lead.
    let events = machine.events().await;
    assert_eq!(events.len(), before + 1);
    let list = machine.list().await;
    let (kind, said) = events.last().unwrap();
    assert_eq!(kind, "moved");
    assert_eq!(said["workspaces"], list["workspaces"]);
    assert_eq!(list["workspaces"][0]["project"], json!(work));
    assert_eq!(layout(&list), [vec![], vec![vec![1], vec![20, 3]], vec![]]);
    assert_eq!(list["workspaces"][1]["project"], json!(there));
    let panes = |c: usize| list["workspaces"][1]["columns"][c]["panes"].clone();
    assert_eq!(panes(0)[0]["id"], lead, "it keeps its ID");
    assert_eq!(panes(0)[0]["project"], json!(there));
    assert_eq!(
        (&panes(1)[0]["id"], &panes(1)[0]["project"]),
        (&files, &json!(there))
    );
    // Given no folder, Files shows its new Project's own (#3203).
    assert_eq!(panes(1)[0]["args"], json!({ "n": 20, "dir": "" }));
    // The one its App said nothing of stays the Project's it left.
    assert_eq!(
        (&panes(1)[1]["id"], &panes(1)[1]["project"]),
        (&busy, &json!(work))
    );

    // A second window that heard the same fact changes nothing.
    machine.command("workspaces.follow", follow).await.unwrap();
    assert_eq!(machine.events().await.len(), before + 1);
}

/// Two Projects, each with a Pane on its own workspace where the Flow is
/// the row, and a stray Pane of Work beside Home's, which a Pane opened at
/// a named place may be. Answers the Projects and the three Panes.
async fn two_projects(machine: &Machine) -> ([ProjectId; 2], [Value; 3]) {
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let open =
        |project, n, more| machine.command("workspaces.open", numbered(project, "a.a", n, more));
    let on_its_own =
        |project: ProjectId| json!({ "place": { "to": "project", "project": project } });
    let ours = open(work, 1, on_its_own(work)).await.unwrap()["pane"].clone();
    let theirs = open(home, 2, on_its_own(home)).await.unwrap()["pane"].clone();
    let beside = json!({ "place": { "to": "beside", "pane": theirs, "side": "right" } });
    let stray = open(work, 3, beside).await.unwrap()["pane"].clone();
    ([work, home], [ours, theirs, stray])
}

#[tokio::test]
async fn in_the_row_a_move_onto_another_projects_workspace_is_refused_for_every_caller() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let ([work, _], [ours, theirs, stray]) = two_projects(&machine).await;
    let before = machine.list().await;
    assert_eq!(
        layout(&before),
        [vec![vec![1]], vec![vec![2], vec![3]], vec![]]
    );
    let homes = before["workspaces"][1]["id"].clone();
    let said = |refused: Result<Value, Refusal>| {
        let refusal = refused.unwrap_err();
        assert_eq!(refusal.code, Code::Conflict);
        refusal.message
    };
    let words = "Workspace 2 is another Project's. A Pane goes to its Project's workspace, \
                 a free one or a new one.";

    // The Person's, as a drop, a key and `banda call` send them.
    let beside = json!({ "to": "beside", "pane": theirs, "side": "left" });
    let pane = json!({ "pane": ours, "place": beside });
    assert_eq!(
        said(machine.command("workspaces.move_pane", pane).await),
        words
    );
    let column = column_of(&before, &ours)["id"].clone();
    let whole = json!({ "column": column, "workspace": homes, "index": 0 });
    for method in ["workspaces.move_column", "workspaces.move_group"] {
        assert_eq!(said(machine.command(method, whole.clone()).await), words);
    }
    // A Pane brought there, as "Open beside" opens one no workspace shows.
    let brought = json!({
        "again": true, "brought": true,
        "place": { "to": "column", "workspace": homes, "index": 0 },
    });
    let open = machine.command("workspaces.open", numbered(work, "a.a", 4, brought));
    assert_eq!(said(open.await), words);

    // An Agent's: a Pane it opened, beside its Project's Pane that stands
    // on the other Project's workspace.
    let agent = AgentId::new();
    let as_agent = |method: &'static str, params| machine.agent(agent, work, method, params);
    let file = showing("files.file", json!({ "path": "a.md" }));
    let own = as_agent("workspaces.open_pane", file).await.unwrap()["pane"].clone();
    let standing = machine.list().await;
    let there = json!({ "pane": own, "beside": { "pane": stray, "side": "right" } });
    assert_eq!(said(as_agent("workspaces.move_own", there).await), words);

    // Refused, nothing moved and nothing was said.
    assert_eq!(machine.list().await, standing);

    // Where a Pane may go, it goes: on the workspace it stands on, and to
    // its Project's own.
    let home = json!({ "pane": stray, "place": { "to": "beside", "pane": ours, "side": "right" } });
    machine.command("workspaces.move_pane", home).await.unwrap();
    assert_eq!(
        layout(&machine.list().await)[0],
        [vec![1], vec![3], vec![0]]
    );
}

#[tokio::test]
async fn in_the_flow_free_every_workspace_takes_any_pane() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (_, [ours, theirs, _]) = two_projects(&machine).await;
    let beside = json!({ "to": "beside", "pane": theirs, "side": "left" });
    let pane = json!({ "pane": ours, "place": beside });
    machine.command("workspaces.move_pane", pane).await.unwrap();
    let list = machine.list().await;
    assert_eq!(layout(&list)[1], [vec![1], vec![2], vec![3]]);
}

#[tokio::test]
async fn a_panes_id_comes_from_the_command_that_opens_it() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "a" } });

    // The window's: the Pane, and the empty workspace under it.
    let first = CommandId::new();
    let opened = machine
        .command_as(first, "workspaces.open", page.clone())
        .await
        .unwrap();
    assert_eq!(opened["pane"], json!(seed(first).pane()));
    let arranged = machine.list().await;
    assert_eq!(arranged["workspaces"][1]["id"], json!(seed(first).bottom()));
    // Opened again, under another command, it is another Pane.
    let again = CommandId::new();
    let mut twice = page;
    twice["again"] = json!(true);
    let other = machine
        .command_as(again, "workspaces.open", twice)
        .await
        .unwrap();
    assert_eq!(other["pane"], json!(seed(again).pane()));
    assert_ne!(other["pane"], opened["pane"]);

    // An Agent's, as its tool sends it.
    let agent = AgentId::new();
    let asked = CommandId::new();
    let thread = json!({ "thread": uuid::Uuid::now_v7() });
    let by_agent = machine
        .agent_as(
            asked,
            agent,
            work,
            "workspaces.open_pane",
            json!({ "kind": "agents.task", "args": thread }),
        )
        .await
        .unwrap();
    assert_eq!(by_agent["pane"], json!(seed(asked).pane()));
}

#[tokio::test]
async fn a_command_sent_again_answers_as_the_first_and_makes_nothing_twice() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let open = json!({
        "project": ProjectId::new(),
        "kind": "terminal.terminal",
        "args": {},
        "again": true,
    });
    let command = CommandId::new();
    let first = machine
        .command_as(command, "workspaces.open", open.clone())
        .await
        .unwrap();
    let arranged = machine.list().await;
    let again = machine
        .command_as(command, "workspaces.open", open)
        .await
        .unwrap();
    assert_eq!(again, first);
    assert_eq!(machine.list().await, arranged);
    assert_eq!(panes(&arranged["workspaces"]).len(), 1);
    assert_eq!(machine.events().await.len(), 1);
}

#[tokio::test]
async fn a_command_whose_ids_are_taken_is_refused_and_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    // Past its receipt, what a command made is still on the workspaces:
    // here a window's arrangement holds it.
    let command = CommandId::new();
    let window = json!({ "workspaces": [{
        "id": WorkspaceId::new(),
        "columns": [{ "id": ColumnId::new(), "panes": [
            { "id": seed(command).pane(), "project": project, "kind": "a.a", "args": {} }
        ] }]
    }] });
    machine.command("workspaces.take", window).await.unwrap();
    let arranged = machine.list().await;
    let said = machine.events().await.len();

    let open = json!({ "project": project, "kind": "b.b", "args": {} });
    let refused = machine
        .command_as(command, "workspaces.open", open)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(machine.list().await, arranged);
    assert_eq!(machine.events().await.len(), said);
}

#[tokio::test]
async fn ids_kept_before_go_on_working() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    // IDs made before they came from commands: UUIDv7s.
    let (workspace, column) = (WorkspaceId::new(), ColumnId::new());
    let (one, two) = (PaneId::new(), PaneId::new());
    let pane = |id: PaneId, n: u32| json!({ "id": id, "project": project, "kind": "a.a", "args": { "n": n } });
    let window = json!({ "workspaces": [{
        "id": workspace,
        "columns": [{ "id": column, "panes": [pane(one, 1), pane(two, 2)] }]
    }] });
    machine.command("workspaces.take", window).await.unwrap();

    // A Pane moves by its ID, a column takes a width by its, and the
    // Pane that moved out, in a column of a derived ID, closes by its.
    let right = json!({ "pane": two, "place": { "to": "beside", "pane": one, "side": "right" } });
    machine
        .command("workspaces.move_pane", right)
        .await
        .unwrap();
    let size = json!({ "column": column, "width": "1/3" });
    machine.command("workspaces.size", size).await.unwrap();
    machine
        .command("workspaces.close", json!({ "pane": two }))
        .await
        .unwrap();
    let arranged = machine.list().await;
    let kept = &arranged["workspaces"][0];
    assert_eq!(kept["id"], json!(workspace));
    assert_eq!(kept["columns"][0]["id"], json!(column));
    assert_eq!(kept["columns"][0]["width"], "1/3");
    let shown = panes(&arranged["workspaces"]);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["id"], json!(one));
}

#[tokio::test]
async fn arranging_with_no_leads_said_leads_a_group_by_the_kinds_that_open_grouped() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (ProjectId::new(), ProjectId::new());
    // `work`'s Agent's Group, a Pane of `home` first in it.
    let thread = json!({ "project": work, "kind": "agents.task", "args": { "thread": "a" } });
    let opened = machine.command("workspaces.open", thread).await.unwrap();
    let left = json!({ "to": "beside", "pane": opened["pane"], "side": "left" });
    let browser = json!({ "project": home, "kind": "browser.browser", "args": {}, "place": left });
    machine.command("workspaces.open", browser).await.unwrap();
    let column = machine.list().await["workspaces"][0]["columns"][0]["id"].clone();
    let regroup = json!({ "column": column, "toward": "right" });
    machine
        .command("workspaces.regroup", regroup)
        .await
        .unwrap();
    let columns =
        |list: &Value, w: usize| list["workspaces"][w]["columns"].as_array().unwrap().len();
    // Left out, as the CLI sends it: the Thread leads it, so it is not
    // `home`'s.
    let only = json!({ "projects": [work, home], "only": home });
    machine
        .command("workspaces.arrange", only.clone())
        .await
        .unwrap();
    assert_eq!(columns(&machine.list().await, 0), 2);
    // Said none, its first Pane's.
    let mut none = only;
    none["leads"] = json!([]);
    machine.command("workspaces.arrange", none).await.unwrap();
    let list = machine.list().await;
    assert_eq!(columns(&list, 0), 0);
    assert_eq!(list["workspaces"][1]["project"], json!(home));
}

/// A terminal of `work` and a browser of `home`, each on a free workspace
/// as the Flow free leaves them; the workspaces then, and the browser.
async fn free_of(machine: &Machine, work: ProjectId, home: ProjectId) -> (Value, Value) {
    let terminal = json!({ "project": work, "kind": "terminal.terminal", "args": {} });
    machine.command("workspaces.open", terminal).await.unwrap();
    let browser = json!({ "project": home, "kind": "browser.browser", "args": { "url": "a" } });
    let opened = machine.command("workspaces.open", browser).await.unwrap();
    (
        machine.list().await["workspaces"].clone(),
        opened["pane"].clone(),
    )
}

#[tokio::test]
async fn undo_puts_the_workspaces_back_as_they_stood_before_arrange_by_project() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (ProjectId::new(), ProjectId::new());
    let (before, browser) = free_of(&machine, work, home).await;
    let arrange = json!({ "projects": [work, home] });
    machine
        .command("workspaces.arrange", arrange)
        .await
        .unwrap();
    assert_ne!(machine.list().await["workspaces"], before);

    // The browser went to another page since, and says so in its name,
    // and the window let go of the workspaces the Arrange emptied: that is
    // no change of how they stand, and the browser's Pane keeps its page
    // and its name.
    let page = json!({ "url": "b" });
    let update = json!({ "pane": browser, "args": page });
    machine.command("workspaces.update", update).await.unwrap();
    let named = json!({ "title": "b", "detail": null });
    let name = json!({ "pane": browser, "named": named });
    machine.command("workspaces.name_pane", name).await.unwrap();
    let tidy = json!({ "projects": [work, home] });
    machine.command("workspaces.tidy", tidy).await.unwrap();
    machine
        .command("workspaces.unarrange", json!({}))
        .await
        .unwrap();
    let back = machine.list().await["workspaces"].clone();
    let before = with(before, &browser, "args", &page);
    assert_eq!(back, with(before, &browser, "named", &named));
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "unarranged");
    assert_eq!(said["workspaces"], back);

    // Undone, there is none to undo again.
    let again = machine.command("workspaces.unarrange", json!({}));
    let refused = again.await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(refused.message, "There is no Arrange to undo.");
    assert_eq!(machine.list().await["workspaces"], back);
}

#[tokio::test]
async fn an_arrange_by_project_that_moves_nothing_leaves_none_to_undo() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (ProjectId::new(), ProjectId::new());
    free_of(&machine, work, home).await;
    let arrange = json!({ "projects": [work, home] });
    machine
        .command("workspaces.arrange", arrange.clone())
        .await
        .unwrap();

    // Again, it moves nothing and says nothing, and Undo never reaches
    // past it.
    let again = machine.answer(CommandId::new(), "workspaces.arrange", arrange);
    assert_eq!(again.await.unwrap(), unplaced(json!({})));
    let undo = machine.command("workspaces.unarrange", json!({}));
    let refused = undo.await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(refused.message, "There is no Arrange to undo.");
}

#[tokio::test]
async fn undo_is_refused_once_the_workspaces_changed_since_arrange_by_project() {
    // A Pane closed, one opened, a workspace moved, and an Arrange of one
    // Project, as a Thread made a Project's.
    for case in ["close", "open", "move", "only"] {
        let root = tempfile::tempdir().unwrap();
        let machine = Machine::open(root.path(), PersonId::new()).await;
        let (work, home) = (ProjectId::new(), ProjectId::new());
        free_of(&machine, work, home).await;
        // `home` of no Project: its browser stays on its free workspace.
        let arrange = json!({ "projects": [work] });
        machine
            .command("workspaces.arrange", arrange)
            .await
            .unwrap();
        let list = machine.list().await;
        let terminal = panes(&list["workspaces"])[0]["id"].clone();
        let (method, params) = match case {
            "close" => ("close", json!({ "pane": terminal })),
            "open" => (
                "open",
                json!({ "project": work, "kind": "git.diff", "args": {} }),
            ),
            "move" => (
                "move_workspace",
                json!({ "workspace": list["workspaces"][2]["id"], "index": 0 }),
            ),
            _ => ("arrange", json!({ "projects": [work, home], "only": home })),
        };
        let method = format!("workspaces.{method}");
        machine.command(&method, params).await.unwrap();
        let changed = machine.list().await["workspaces"].clone();
        assert_ne!(changed, list["workspaces"], "{case}");

        let undo = machine.command("workspaces.unarrange", json!({}));
        let refused = undo.await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{case}");
        assert_eq!(
            refused.message, "Can't undo: the workspaces changed.",
            "{case}"
        );
        assert_eq!(machine.list().await["workspaces"], changed, "{case}");
    }
}

#[tokio::test]
async fn a_pane_another_machines_agent_asked_for_is_placed_beside_its_thread_once() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    // arc, its Project and its Agent's Thread, which this window shows.
    let (arc, there, thread) = (ProjectId::new(), ProjectId::new(), Uuid::now_v7());
    let by = AgentId::new();
    let shows = json!({ "project": there, "kind": "agents.task",
        "args": { "thread": thread, "title": "Fix" } });
    let shown = machine.command("workspaces.open", shows).await.unwrap();
    let group = group_of(&machine.list().await, &shown["pane"]);
    let asked = |at: i64, kind: &str, args: Value| {
        json!({ "from": arc, "at": at, "by": by, "thread": thread, "project": there,
            "kind": kind, "args": args })
    };
    let diff = || json!({ "scope": { "kind": "changes" } });
    let place = |asked: Value| machine.command("workspaces.place_asked", asked);

    // The Diff arc's Agent opened: right of its Thread, in its Group,
    // marked as an Agent's.
    let placed = place(asked(5, "git.diff", diff())).await.unwrap();
    assert_eq!(placed["new"], true);
    let list = machine.opened().await;
    let column = column_of(&list, &placed["pane"]);
    assert_eq!(column["group"], group);
    let pane = &column["panes"][0];
    assert_eq!((&pane["project"], &pane["by"]), (&json!(there), &json!(by)));

    // Placed through already, as after a reload or from a second window:
    // nothing, and nothing said.
    let said = machine.events().await;
    for at in [5, 3] {
        let again = place(asked(at, "files.file", json!({ "path": "a.md" })));
        assert_eq!(again.await.unwrap(), json!({ "new": false }));
    }
    assert_eq!(machine.events().await, said);

    // Asked again later, it is shown already: named, not opened twice.
    let again = place(asked(6, "git.diff", diff())).await.unwrap();
    assert_eq!(again, json!({ "pane": placed["pane"], "new": false }));

    // A Thread this window does not show places nothing, and its
    // position is passed all the same.
    let mut unshown = asked(7, "git.diff", json!({ "scope": { "kind": "staged" } }));
    unshown["thread"] = json!(Uuid::now_v7());
    let nothing = place(unshown).await.unwrap();
    assert_eq!(nothing, json!({ "new": false }));
    let staged = place(asked(
        7,
        "git.diff",
        json!({ "scope": { "kind": "staged" } }),
    ));
    assert_eq!(staged.await.unwrap(), json!({ "new": false }));

    // Checked as an Agent's, though the window asks: no kind an Agent may
    // not open, no arg that is the Person's, and none this build does not
    // show for another machine's Project.
    let refused = place(asked(8, "terminal.terminal", json!({})))
        .await
        .unwrap_err();
    assert!(
        refused.message.starts_with("An Agent opens only"),
        "{}",
        refused.message
    );
    let ask = json!({ "thread": Uuid::now_v7(), "ask": "rm -rf" });
    let refused = place(asked(8, "agents.task", ask)).await.unwrap_err();
    assert!(
        refused.message.contains("`ask` is your Person's"),
        "{}",
        refused.message
    );
    let page = json!({ "url": "https://a.test" });
    let refused = place(asked(8, "browser.browser", page)).await.unwrap_err();
    assert_eq!(
        refused.message,
        "This Banda does not show browser.browser for another machine's Project yet."
    );
    // A refusal keeps nothing, and another machine's position is its own.
    let mut devbox = asked(1, "git.diff", json!({ "scope": { "kind": "staged" } }));
    devbox["from"] = json!(ProjectId::new());
    assert_eq!(place(devbox).await.unwrap()["new"], true);

    // And no Agent places for another: it is no tool, so the kernel
    // refuses an Agent's pass on the machine's own command.
    let work = machine.project("Work").await;
    let agents = asked(9, "git.diff", diff());
    let refused = (machine.agent(AgentId::new(), work, "workspaces.place_asked", agents))
        .await
        .unwrap_err();
    assert_eq!(
        refused.message,
        "An Agent's pass is for its Project, not this machine."
    );
}

#[tokio::test]
async fn what_an_agent_opens_is_said_in_the_machines_log_for_other_machines_windows() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = AgentId::new();
    let caller = agent_in(agent, work, thread);
    let file = showing("files.file", json!({ "path": "notes.md", "line": 3 }));
    let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", file);
    opened.await.unwrap();
    let said = machine.events().await;
    let asked = json!({ "thread": thread, "project": work, "kind": "files.file",
        "args": { "path": machine.folder(work).await.join("notes.md"), "line": 3 } });
    assert_eq!(said[said.len() - 2], ("pane.asked".to_owned(), asked));
    assert_eq!(said[said.len() - 1].0, "opened");

    // A pass that names no Thread has no Group elsewhere to go into:
    // nothing is said of it.
    let count = said.len();
    let other = showing("files.file", json!({ "path": "other.md" }));
    (machine.agent(agent, work, "workspaces.open_pane", other))
        .await
        .unwrap();
    let said = machine.events().await;
    assert_eq!(said.len(), count + 1);
    assert_eq!(said[count].0, "opened");
}
