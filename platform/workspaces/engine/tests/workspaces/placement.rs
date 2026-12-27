//! Thread group opening, agent placement rules, tiling.toml and reopening panes.

use super::*;

#[tokio::test]
async fn a_thread_opens_as_a_group_of_its_own_as_its_kind_says() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    let thread =
        |id: &str| json!({ "project": project, "kind": "agents.task", "args": { "thread": id } });

    // `grouped` left out, as the CLI sends it: the kind says it.
    let command = CommandId::new();
    let opened = machine
        .command_as(command, "workspaces.open", thread("a"))
        .await
        .unwrap();
    let list = machine.list().await;
    assert_eq!(
        group_of(&list, &opened["pane"]),
        json!(seed(command).group())
    );
    // `false` keeps it out.
    let mut out = thread("b");
    out["grouped"] = json!(false);
    let opened = machine.command("workspaces.open", out).await.unwrap();
    assert_eq!(
        group_of(&machine.list().await, &opened["pane"]),
        Value::Null
    );
    // Another kind opens in none.
    let diff = json!({ "project": project, "kind": "git.diff", "args": { "scope": { "kind": "changes" } } });
    let opened = machine.command("workspaces.open", diff).await.unwrap();
    assert_eq!(
        group_of(&machine.list().await, &opened["pane"]),
        Value::Null
    );
}

#[tokio::test]
async fn a_thread_an_agent_opens_is_a_group_of_its_own_from_its_opening_only() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = AgentId::new();
    let thread = json!({ "kind": "agents.task", "args": { "thread": uuid::Uuid::now_v7() } });
    let open_pane = |command, params| {
        machine.agent_answer(command, agent, work, "workspaces.open_pane", params)
    };

    // Its column is a Group of its own at once, and the event says so.
    let asked = CommandId::new();
    let Answer { value: opened, .. } = open_pane(asked, thread.clone()).await.unwrap();
    let list = machine.list().await;
    let column = column_of(&list, &opened["pane"]);
    assert_eq!(column["group"], json!(seed(asked).group()));
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "opened");
    assert_eq!(said["workspaces"], list["workspaces"]);

    // Taken out, it stays out: asked again, the one shown is only named,
    // and nothing is said.
    let out = json!({ "column": column["id"], "toward": "right" });
    machine.command("workspaces.regroup", out).await.unwrap();
    let said = machine.events().await;
    let again = open_pane(CommandId::new(), thread).await.unwrap();
    let same = json!({ "pane": opened["pane"], "new": false });
    assert_eq!(again, unplaced(same));
    assert_eq!(
        group_of(&machine.list().await, &opened["pane"]),
        Value::Null
    );
    assert_eq!(machine.events().await, said);
}

#[tokio::test]
async fn a_thread_an_agent_puts_beside_a_pane_keeps_to_the_group_there() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = AgentId::new();
    let as_agent = |params| machine.agent(agent, work, "workspaces.open_pane", params);
    let thread = |beside: Value| {
        let args = json!({ "thread": uuid::Uuid::now_v7() });
        json!({ "kind": "agents.task", "args": args, "beside": beside })
    };
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "a" } });
    let person = machine.command("workspaces.open", page).await.unwrap();

    // Under the Person's Pane, in its column: that column makes no Group.
    let below = json!({ "pane": person["pane"], "side": "below" });
    let opened = as_agent(thread(below)).await.unwrap();
    let list = machine.list().await;
    assert_eq!(
        column_of(&list, &opened["pane"])["id"],
        column_of(&list, &person["pane"])["id"]
    );
    assert_eq!(group_of(&list, &person["pane"]), Value::Null);

    // Between two columns of a Group, it is a member of that Group, not a
    // Group of its own.
    let first = machine
        .command(
            "workspaces.open",
            json!({ "project": work, "kind": "agents.task", "args": { "thread": "first" } }),
        )
        .await
        .unwrap();
    let deck = json!({
        "project": work,
        "kind": "git.diff",
        "args": { "scope": { "kind": "changes" } },
        "place": { "to": "group", "pane": first["pane"] },
    });
    let diff = machine.command("workspaces.open", deck).await.unwrap();
    let list = machine.list().await;
    let theirs = group_of(&list, &first["pane"]);
    assert!(theirs.is_string());
    assert_eq!(group_of(&list, &diff["pane"]), theirs);
    let right = json!({ "pane": first["pane"], "side": "right" });
    let opened = as_agent(thread(right)).await.unwrap();
    let list = machine.list().await;
    assert_eq!(group_of(&list, &opened["pane"]), theirs);
    let columns = &list["workspaces"][0]["columns"];
    let order: Vec<Value> = (columns.as_array().unwrap().iter())
        .map(|c| c["panes"][0]["id"].clone())
        .collect();
    assert_eq!(
        order[order.len() - 3..],
        [
            first["pane"].clone(),
            opened["pane"].clone(),
            diff["pane"].clone()
        ]
    );
}

#[tokio::test]
async fn another_kind_an_agent_opens_goes_where_a_pane_with_no_place_goes() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = AgentId::new();
    let as_agent = |params| machine.agent(agent, work, "workspaces.open_pane", params);
    as_agent(on_thread(Uuid::now_v7())).await.unwrap();

    // The Diff, under a pass that names no Thread, as the one a Harness
    // process's shells share: last on the workspace, in no Group.
    let opened = as_agent(changes()).await.unwrap();
    let last = last_column(&machine.list().await);
    assert_eq!(last["panes"][0]["id"], opened["pane"]);
    assert_eq!(last["group"], Value::Null);
}

#[tokio::test]
async fn what_an_agent_opens_with_no_place_goes_into_its_threads_group_as_a_deck() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    // The window shows the Thread, a Group of its own, with what it keeps
    // beside its ID; the Person's page after it.
    let args = json!({ "thread": thread, "harness": "fake", "title": "Fix" });
    let shows = json!({ "project": work, "kind": "agents.task", "args": args });
    let shown = machine.command("workspaces.open", shows).await.unwrap();
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "a" } });
    let person = machine.command("workspaces.open", page).await.unwrap();
    let group = group_of(&machine.list().await, &shown["pane"]);
    assert!(group.is_string());

    // The Diff: a Deck right of the Thread, in its Group.
    let diff = open(changes()).await.unwrap().value;
    assert_eq!(diff["new"], true);
    let list = machine.opened().await;
    let deck = &list["workspaces"][0]["columns"][1];
    assert_eq!(deck["panes"][0]["id"], diff["pane"]);
    assert_eq!((&deck["group"], &deck["display"]), (&group, &json!("deck")));
    assert_eq!(column_of(&list, &person["pane"])["group"], Value::Null);
    // A browser goes into that Deck, last.
    let site = showing("browser.browser", json!({ "url": "https://a.test" }));
    let browser = open(site).await.unwrap().value;
    let list = machine.opened().await;
    let deck = &list["workspaces"][0]["columns"][1];
    let ids: Vec<_> = (deck["panes"].as_array().unwrap().iter())
        .map(|pane| pane["id"].clone())
        .collect();
    assert_eq!(ids, [diff["pane"].clone(), browser["pane"].clone()]);
    assert_eq!(deck["group"], group);

    // One shown already is named, and nothing moves. Only that the Agent
    // asked is said: another machine's window may show it no more, and
    // places it again by that (ADR 0120, decision 6).
    let (before, mut said) = (machine.list().await, machine.events().await);
    let again = open(changes()).await.unwrap();
    assert_eq!(again.value, json!({ "pane": diff["pane"], "new": false }));
    let after = machine.list().await;
    assert_eq!(after["workspaces"], before["workspaces"]);
    let asked = json!({ "thread": thread, "project": work, "kind": "git.diff",
        "args": { "scope": { "kind": "changes" } } });
    said.push(("pane.asked".to_owned(), asked));
    assert_eq!(machine.events().await, said);

    // A place given is followed: right of the Person's page, in no Group.
    let beside = json!({ "pane": person["pane"], "side": "right" });
    let mut file = showing("files.file", json!({ "path": "a.md" }));
    file["beside"] = beside;
    let opened = open(file).await.unwrap().value;
    let last = last_column(&machine.opened().await);
    assert_eq!(last["panes"][0]["id"], opened["pane"]);
    assert_eq!(last["group"], Value::Null);
}

/// `banda` run by an Agent opens as its Agent's, by its pass, whatever
/// `BANDA_PANE` says (ADR 0134, decisions 1 and 4). `workspaces.open`, which
/// `banda files` asks from the Pane of its terminal for a Person, stays
/// refused under an Agent's pass, so naming the Person's Pane places
/// nothing as the Person's. Under a pass it asks `open_pane`, which shows
/// Files on a folder of the pass's Project, in its Thread's Group.
#[tokio::test]
async fn banda_under_an_agents_pass_opens_nothing_as_the_person_whatever_pane_it_names() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let (ours, theirs) = (machine.folder(work).await, machine.folder(home).await);
    std::fs::create_dir(ours.join("src")).unwrap();
    let terminal = json!({ "project": work, "kind": "terminal.terminal", "args": {} });
    let terminal = machine.command("workspaces.open", terminal).await.unwrap();
    let thread = Uuid::now_v7();
    let shown = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let shown = machine.command("workspaces.open", shown).await.unwrap();
    let before = machine.list().await;
    let agent = AgentId::new();
    let ask = |method: &'static str, params| {
        let caller = agent_in(agent, work, thread);
        let answer = machine.answer_from(CommandId::new(), caller, method, params);
        async { answer.await.map(|answer| answer.value) }
    };

    // The Person's door, from the Person's Pane: refused, as it was.
    let files = json!({
        "project": work, "kind": "files.tree", "args": { "dir": ours },
        "from": terminal["pane"], "via": "key",
    });
    let refused = ask("workspaces.open", files).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert_eq!(machine.list().await, before);

    // The Agent's door: no folder outside its Project, by its whole path,
    // by `..` or through a link, and no arg but the folder and its row.
    let outside = [
        json!({ "dir": theirs }),
        json!({ "dir": ".." }),
        json!({ "dir": "/" }),
    ];
    #[cfg(unix)]
    let outside = {
        std::os::unix::fs::symlink(&theirs, ours.join("out")).unwrap();
        let through = json!({ "dir": ours, "selected": "out/a.md" });
        outside
            .into_iter()
            .chain([json!({ "dir": "out" }), through])
    };
    for args in outside {
        let tree = showing("files.tree", args.clone());
        let refused = ask("workspaces.open_pane", tree).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{args}");
        assert!(refused.message.contains("outside"), "{}", refused.message);
    }
    for (args, code) in [
        (json!({}), Code::Invalid),
        (json!({ "dir": ours, "selected": "../Home" }), Code::Invalid),
        (json!({ "dir": ours, "selected": "/etc" }), Code::Invalid),
        (json!({ "dir": ours, "trash": true }), Code::Forbidden),
        (json!({ "dir": ours, "recent": true }), Code::Forbidden),
        (json!({ "dir": ours, "thread": thread }), Code::Forbidden),
    ] {
        let refused = ask("workspaces.open_pane", showing("files.tree", args.clone()));
        assert_eq!(refused.await.unwrap_err().code, code, "{args}");
    }
    assert_eq!(machine.list().await, before);

    // A folder of its Project, from the Project's: in its Thread's Group,
    // as its Agent's, named whole.
    let tree = showing("files.tree", json!({ "dir": "src", "selected": "a.md" }));
    let tree = ask("workspaces.open_pane", tree).await.unwrap();
    let list = machine.opened().await;
    assert_eq!(
        group_of(&list, &tree["pane"]),
        group_of(&list, &shown["pane"])
    );
    assert_ne!(
        group_of(&list, &tree["pane"]),
        group_of(&list, &terminal["pane"])
    );
    let pane = (panes(&list["workspaces"]).into_iter())
        .find(|pane| pane["id"] == tree["pane"])
        .unwrap();
    assert_eq!(pane["by"], json!(agent));
    assert_eq!(pane["project"], json!(work));
    let args = json!({ "dir": ours.join("src"), "selected": "a.md" });
    assert_eq!(pane["args"], args);
}

#[tokio::test]
async fn what_an_agent_opens_goes_beside_its_thread_on_its_workspace_and_only_its_own() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "a" } });
    let person = machine.command("workspaces.open", page).await.unwrap();

    // Its Thread on no workspace: where a Pane with no place goes.
    let diff = open(changes()).await.unwrap().value;
    let list = machine.opened().await;
    assert_eq!(last_column(&list)["panes"][0]["id"], diff["pane"]);
    assert_eq!(group_of(&list, &diff["pane"]), Value::Null);
    // Nor is another Project's Pane on the same ID its Thread.
    let args = json!({ "thread": thread });
    let theirs = json!({ "project": home, "kind": "agents.task", "args": args });
    let other = machine.command("workspaces.open", theirs).await.unwrap();
    let file = open(showing("files.file", json!({ "path": "a.md" })));
    let file = file.await.unwrap().value;
    let list = machine.opened().await;
    assert_eq!(last_column(&list)["panes"][0]["id"], file["pane"]);
    assert_eq!(group_of(&list, &file["pane"]), Value::Null);
    let theirs = list["workspaces"][1]["columns"].as_array().unwrap();
    assert_eq!(theirs.len(), 1);
    assert_eq!(theirs[0]["panes"][0]["id"], other["pane"]);

    // Its Thread on a workspace under the one the Project's Panes are on:
    // what it opens goes there, into its Group.
    let mine = json!({
        "project": work,
        "kind": "agents.task",
        "args": args,
        "place": { "to": "workspace", "index": 1 },
    });
    let shown = machine.command("workspaces.open", mine).await.unwrap();
    let site = showing("browser.browser", json!({ "url": "https://a.test" }));
    let browser = open(site).await.unwrap().value;
    let list = machine.opened().await;
    let below = &list["workspaces"][1]["columns"];
    assert_eq!(below[0]["panes"][0]["id"], shown["pane"]);
    assert_eq!(below[1]["panes"][0]["id"], browser["pane"]);
    let group = group_of(&list, &shown["pane"]);
    assert!(group.is_string());
    assert_eq!(group_of(&list, &browser["pane"]), group);
    assert_eq!(group_of(&list, &person["pane"]), Value::Null);
}

#[tokio::test]
async fn a_thread_an_agent_opens_starts_a_group_of_its_own_never_in_its_threads() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    let its = open(on_thread(thread)).await.unwrap().value;
    let diff = open(changes()).await.unwrap().value;
    let list = machine.list().await;
    let group = group_of(&list, &its["pane"]);
    assert_eq!(group_of(&list, &diff["pane"]), group);

    // Another Thread goes where a Pane with no place goes, a Group of its
    // own: the Group's first column, never in the Deck.
    let another = open(on_thread(Uuid::now_v7())).await.unwrap().value;
    let list = machine.opened().await;
    let columns = list["workspaces"][0]["columns"].as_array().unwrap();
    let order: Vec<_> = (columns.iter())
        .map(|column| column["panes"][0]["id"].clone())
        .collect();
    assert_eq!(
        order,
        [
            its["pane"].clone(),
            diff["pane"].clone(),
            another["pane"].clone()
        ]
    );
    let theirs = group_of(&list, &another["pane"]);
    assert!(theirs.is_string());
    assert_ne!(theirs, group);
}

#[tokio::test]
async fn what_an_agent_opens_with_its_thread_not_shown_goes_last_on_its_projects_workspace() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    closed_on_its_workspace(&machine, work, thread).await;

    // The Diff goes there, and no workspace is made for it.
    let diff = open(changes()).await.unwrap().value;
    let list = machine.opened().await;
    let workspaces = list["workspaces"].as_array().unwrap();
    assert_eq!(workspaces.len(), 2);
    assert_eq!(workspaces[0]["project"], json!(work));
    assert_eq!(last_column(&list)["panes"][0]["id"], diff["pane"]);
    // A Thread it opens too: last there, a Group of its own.
    let another = open(on_thread(Uuid::now_v7())).await.unwrap().value;
    let list = machine.opened().await;
    assert_eq!(list["workspaces"].as_array().unwrap().len(), 2);
    assert_eq!(last_column(&list)["panes"][0]["id"], another["pane"]);
    let group = group_of(&list, &another["pane"]);
    assert!(group.is_string());
    assert_ne!(group, group_of(&list, &diff["pane"]));
}

#[tokio::test]
async fn what_an_agent_opens_passes_a_free_workspace_with_its_projects_panes() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    // A Work terminal on a free workspace, and under it Work's own.
    let free = json!({ "to": "free" });
    let terminal = placed(work, "terminal.terminal", json!({}), free);
    machine.command("workspaces.open", terminal).await.unwrap();
    closed_on_its_workspace(&machine, work, thread).await;

    // The Diff goes onto Work's, not the free one above.
    let diff = open(changes()).await.unwrap().value;
    let list = machine.opened().await;
    let workspaces = list["workspaces"].as_array().unwrap();
    assert_eq!(workspaces.len(), 3);
    assert_eq!(workspaces[0]["columns"].as_array().unwrap().len(), 1);
    assert_eq!(workspaces[1]["project"], json!(work));
    assert_eq!(workspaces[1]["columns"][0]["panes"][0]["id"], diff["pane"]);
}

#[tokio::test]
async fn in_the_flow_free_what_an_agent_opens_makes_its_project_no_workspace() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", changes())
        .await
        .unwrap();
    let list = machine.opened().await;
    assert!(list["workspaces"][0].get("project").is_none());
}

#[tokio::test]
async fn in_the_row_a_pane_opened_with_no_place_goes_by_the_rule() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    // First on its Project's workspace, in no Group.
    let open = |project, kind: &str, n, more: Value| {
        machine.command("workspaces.open", numbered(project, kind, n, more))
    };
    let pane = open(work, "a.a", 1, json!({})).await.unwrap()["pane"].clone();
    let list = machine.opened().await;
    assert_eq!(list["workspaces"][0]["project"], json!(work));
    assert!(group_of(&list, &pane).is_null());

    // A place that is named still wins: this Pane starts a free workspace.
    let free = json!({ "place": { "to": "free" } });
    let loose = open(work, "a.a", 2, free).await.unwrap()["pane"].clone();
    // From a Pane on a free workspace, right of it.
    let from = json!({ "from": loose });
    let beside = open(work, "a.a", 3, from).await.unwrap()["pane"].clone();
    let list = machine.opened().await;
    let columns = list["workspaces"][1]["columns"].as_array().unwrap();
    assert_eq!(columns.len(), 2);
    assert_eq!(columns[1]["panes"][0]["id"], beside);

    // A Project of no name, a scratch one, makes no workspace its own.
    let made = machine.command("projects.create", json!({ "scratch": true }));
    let scratch: ProjectId = serde_json::from_value(made.await.unwrap()["id"].clone()).unwrap();
    let thread = json!({ "thread": Uuid::now_v7().to_string() });
    let params = json!({ "project": scratch, "kind": "agents.task", "args": thread });
    machine.command("workspaces.open", params).await.unwrap();
    let list = machine.opened().await;
    let owners: Vec<_> = (list["workspaces"].as_array().unwrap().iter())
        .filter(|workspace| workspace.get("project") == Some(&json!(scratch)))
        .collect();
    assert!(owners.is_empty());
}

#[tokio::test]
async fn the_window_a_program_and_an_agent_open_a_pane_by_one_rule() {
    // In the Flow free: right of the Pane in front, else on the workspace
    // on screen, else where a Pane with no place goes.
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let open = |n, more| machine.command("workspaces.open", numbered(work, "a.a", n, more));
    let one = open(1, json!({})).await.unwrap()["pane"].clone();
    open(2, json!({})).await.unwrap();
    // The window, from the Pane in front.
    open(3, json!({ "from": one })).await.unwrap();
    // The window, with none in front, on the workspace on screen.
    let bottom = machine.list().await["workspaces"][1]["id"].clone();
    open(4, json!({ "on": bottom })).await.unwrap();
    // A program, `banda files`, and an Agent whose Thread is not shown.
    open(5, json!({})).await.unwrap();
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    let asked = showing("files.file", json!({ "n": 6 }));
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", asked)
        .await
        .unwrap();
    let list = machine.list().await;
    let top = vec![vec![1], vec![3], vec![2], vec![5], vec![6]];
    assert_eq!(layout(&list), [top, vec![vec![4]], vec![]]);

    // In the row: the Person's go first on the Project's workspace, in no
    // Group, from the window and from a program alike, and an Agent's
    // last on it.
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let open = |n, more| machine.command("workspaces.open", numbered(work, "a.a", n, more));
    let one = open(1, json!({})).await.unwrap()["pane"].clone();
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    let asked = showing("files.file", json!({ "n": 2 }));
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", asked)
        .await
        .unwrap();
    let from = open(3, json!({ "from": one })).await.unwrap()["pane"].clone();
    let program = open(4, json!({})).await.unwrap()["pane"].clone();
    let list = machine.list().await;
    // From the Pane in front, right of it; with none, right of the columns
    // in no Group at the start, the Agent's among them.
    assert_eq!(layout(&list)[0], [vec![1], vec![3], vec![2], vec![4]]);
    assert!(group_of(&list, &from).is_null());
    assert!(group_of(&list, &program).is_null());
}

/// The Tiling's file holds for every caller (ADR 0127, decision 4): the
/// window, a program and an Agent get a kind's width, and the Person's
/// Panes open where its rule says.
#[tokio::test]
async fn a_rule_of_tiling_toml_holds_for_the_window_a_program_and_an_agent() {
    let root = tempfile::tempdir().unwrap();
    let rules = [
        ("files.file", Some("1/3"), None),
        ("a.a", None, Some(Opens::Below)),
    ];
    let machine = Machine::ruled(root.path(), PersonId::new(), Flow::Row, &rules).await;
    let work = machine.project("Work").await;
    let open = |kind, n, more| machine.command("workspaces.open", numbered(work, kind, n, more));
    // The window, from the Pane in front; a program, with none.
    let one = open("files.file", 1, json!({})).await.unwrap()["pane"].clone();
    open("files.file", 2, json!({ "from": one })).await.unwrap();
    // An Agent, whose Thread no workspace shows.
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    let asked = showing("files.file", json!({ "n": 3 }));
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", asked)
        .await
        .unwrap();
    // A width the caller names is the width.
    open("files.file", 4, json!({ "width": "1/2" }))
        .await
        .unwrap();
    // Under the Pane in front, by its kind's rule; a kind with none goes
    // as the row has it, at no width of its own.
    open("a.a", 5, json!({ "from": one })).await.unwrap();
    open("b.b", 6, json!({ "from": one })).await.unwrap();
    let list = machine.list().await;
    assert_eq!(
        layout(&list)[0],
        [vec![1, 5], vec![6], vec![2], vec![3], vec![4]]
    );
    let widths: Vec<_> = (list["workspaces"][0]["columns"].as_array().unwrap().iter())
        .map(|column| column["width"].as_str())
        .collect();
    assert_eq!(
        widths,
        [Some("1/3"), None, Some("1/3"), Some("1/3"), Some("1/2")]
    );
}

/// A list's narrow width is the engine's to give (ADR 0127, decision 4):
/// the window, a program and an Agent get the narrowest of the widths
/// `tiling.toml` says, where no rule of the kind says one.
#[tokio::test]
async fn a_list_opens_at_the_narrowest_width_for_the_window_a_program_and_an_agent() {
    let root = tempfile::tempdir().unwrap();
    let mut tiling = Tiling {
        flow: Flow::Row,
        ..Tiling::default()
    };
    tiling.columns.presets = vec!["1/4".to_owned(), "1/2".to_owned()];
    let ruled = Rule {
        width: Some("2/5".to_owned()),
        opens: None,
        ..Rule::default()
    };
    (tiling.rules).insert("git.diff".to_owned(), ruled);
    let lists = ["files.tree", "files.file", "git.diff"];
    let workspaces = Workspaces::new()
        .tiling(move || tiling.clone())
        .narrow_kinds(lists);
    let machine = Machine::with(root.path(), PersonId::new(), workspaces).await;
    let work = machine.project("Work").await;
    let open = |kind, n, more| machine.command("workspaces.open", numbered(work, kind, n, more));
    // The window, from the Pane in front; a program, with none.
    let one = open("files.tree", 1, json!({})).await.unwrap()["pane"].clone();
    open("files.tree", 2, json!({ "from": one })).await.unwrap();
    // An Agent, whose Thread no workspace shows.
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    let asked = showing("files.file", json!({ "n": 3 }));
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", asked)
        .await
        .unwrap();
    // A width the caller names is the width, and a rule's is over the
    // narrowest; a kind that is no list takes none.
    open("files.tree", 4, json!({ "width": "1/2" }))
        .await
        .unwrap();
    open("git.diff", 5, json!({})).await.unwrap();
    open("a.a", 6, json!({})).await.unwrap();
    let list = machine.list().await;
    let widths: Vec<_> = (list["workspaces"][0]["columns"].as_array().unwrap().iter())
        .map(|column| {
            (
                column["panes"][0]["args"]["n"].as_u64(),
                column["width"].as_str(),
            )
        })
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect();
    assert_eq!(
        widths,
        [
            Some("1/4"),
            Some("1/4"),
            Some("1/4"),
            Some("1/2"),
            Some("2/5"),
            None
        ]
    );
}

/// What a Task's Group closed last comes back by one call, for the
/// window, `banda` and an Agent's hand alike: the engine keeps it in the
/// arrangement, whoever closed it. A terminal is not kept, as its window
/// part says its close ends what it shows.
#[tokio::test]
async fn a_groups_last_closed_pane_comes_back_by_one_call_and_a_terminal_does_not() {
    let root = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new().gone_kinds(["terminal.terminal"]);
    let machine = Machine::with(root.path(), PersonId::new(), workspaces).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let task = machine.command("workspaces.open", task).await.unwrap();
    let into = json!({ "place": { "to": "group", "pane": task["pane"] } });
    let open = |kind, n| machine.command("workspaces.open", numbered(work, kind, n, into.clone()));
    let close = |pane: &Value| machine.command("workspaces.close", json!({ "pane": pane }));
    let page = open("browser.browser", 2).await.unwrap();
    let shell = open("terminal.terminal", 3).await.unwrap();
    close(&page["pane"]).await.unwrap();
    close(&shell["pane"]).await.unwrap();
    let list = machine.list().await;
    let group = group_of(&list, &task["pane"]);
    let kept =
        json!([{ "group": group, "project": work, "kind": "browser.browser", "args": { "n": 2 } }]);
    assert_eq!(list["workspaces"][0]["closed"], kept);

    let reopen = || machine.command("workspaces.reopen", json!({ "group": group }));
    let back = reopen().await.unwrap();
    assert_eq!(back["new"], true);
    assert_ne!(back["pane"], page["pane"], "a new Pane: the old one left");
    let list = machine.list().await;
    assert_eq!(group_of(&list, &back["pane"]), group);
    assert!(list["workspaces"][0].get("closed").is_none());
    assert_eq!(reopen().await.unwrap_err().code, Code::NotFound);

    // What an Agent opened and closed itself comes back as its own.
    let agent = AgentId::new();
    let as_agent = |method, params| {
        let caller = agent_in(agent, work, thread);
        machine.answer_from(CommandId::new(), caller, method, params)
    };
    let diff = as_agent("workspaces.open_pane", changes()).await.unwrap();
    let diff = json!({ "pane": diff.value["pane"] });
    as_agent("workspaces.close_own", diff).await.unwrap();
    let back = reopen().await.unwrap();
    let list = machine.list().await;
    let pane = panes(&list["workspaces"]);
    let pane = pane.iter().find(|pane| pane["id"] == back["pane"]).unwrap();
    assert_eq!(
        (&pane["kind"], &pane["by"]),
        (&json!("git.diff"), &json!(agent))
    );
}
