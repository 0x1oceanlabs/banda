//! Persisting arrangements, pane args, visibility and set-aside workspaces.

use super::*;

#[tokio::test]
async fn the_arrangement_is_kept_said_in_events_and_survives_a_restart() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let project = ProjectId::new();

    // It starts as one empty workspace, whose ID holds from the first read.
    let first = machine.list().await;
    assert_eq!(first["workspaces"].as_array().unwrap().len(), 1);
    assert_eq!(machine.list().await["workspaces"], first["workspaces"]);
    let bottom = first["workspaces"][0]["id"].clone();

    let pane = json!({ "project": project, "kind": "browser.browser", "args": { "url": "a" } });
    let open = |pane| machine.answer(CommandId::new(), "workspaces.open", pane);
    let Answer { value: opened, at } = open(pane.clone()).await.unwrap();
    assert_eq!(opened["new"], true);
    // Shown already: it is named, and nothing changes or is said.
    let same = json!({ "pane": opened["pane"], "new": false });
    assert_eq!(open(pane).await.unwrap(), unplaced(same));

    let arranged = machine.list().await;
    let workspaces = arranged["workspaces"].as_array().unwrap();
    assert_eq!(workspaces.len(), 2);
    assert_eq!(workspaces[0]["id"], bottom);
    let shown = &workspaces[0]["columns"][0]["panes"][0];
    assert_eq!(shown["id"], opened["pane"]);
    assert_eq!(shown["kind"], "browser.browser");

    // New args say only those; a column's width says the whole again.
    let args = json!({ "pane": opened["pane"], "args": { "url": "b" } });
    machine
        .command("workspaces.update", args.clone())
        .await
        .unwrap();
    machine
        .command("workspaces.update", args.clone())
        .await
        .unwrap();
    let column = workspaces[0]["columns"][0]["id"].clone();
    let size = json!({ "column": column, "width": "1/2" });
    machine.command("workspaces.size", size).await.unwrap();
    let events = machine.events().await;
    let kinds: Vec<&str> = events.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(kinds, ["opened", "updated", "sized"]);
    // A change is answered where its event stands, so a window draws it
    // first: the last of its command's, after the Pane's standing (P1-8)
    // and the kernel's own fact of the machine's first member (ADR 0179).
    assert_eq!(at, Some(3));
    assert_eq!(events[0].1["workspaces"], arranged["workspaces"]);
    assert_eq!(events[1].1, args);
    let now = machine.list().await;
    assert_eq!(events[2].1["workspaces"], now["workspaces"]);
    assert_eq!(now["workspaces"][0]["columns"][0]["width"], "1/2");
    // What the Pane said it shows says only that, once. It is the
    // Pane's, beside its kind and args; `panes` says none, as what an
    // Agent sees of a Pane is its kind's to say.
    let said = json!({ "title": "Banda", "detail": "banda.so" });
    let named = json!({ "pane": opened["pane"], "named": said });
    for _ in 0..2 {
        let name = machine.command("workspaces.name_pane", named.clone());
        name.await.unwrap();
    }
    let events = machine.events().await;
    assert_eq!(events.len(), 4);
    assert_eq!(events[3], ("named".to_owned(), named));
    let now = machine.list().await;
    assert_eq!(panes(&now["workspaces"])[0]["named"], said);
    let seen = machine
        .command("workspaces.panes", json!({}))
        .await
        .unwrap();
    assert_eq!(panes(&seen)[0].get("named"), None);

    // A wrong one is refused, and changes nothing.
    let gone = json!({ "pane": PaneId::new() });
    let refused = machine.command("workspaces.close", gone).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);

    machine.close(root.path()).await;
    let machine = Machine::open(root.path(), owner).await;
    assert_eq!(machine.list().await["workspaces"], now["workspaces"]);
}

#[tokio::test]
async fn a_windows_arrangement_is_taken_once() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let workspace = WorkspaceId::new();
    let window = json!({ "workspaces": [{
        "id": workspace,
        "columns": [{ "id": ColumnId::new(), "width": "1/2", "panes": [
            { "id": PaneId::new(), "project": ProjectId::new(), "kind": "agents.tasks", "args": {} }
        ] }]
    }] });
    machine
        .command("workspaces.take", window.clone())
        .await
        .unwrap();
    let arranged = machine.list().await;
    assert_eq!(arranged["workspaces"][0]["id"], json!(workspace));
    assert_eq!(arranged["workspaces"][0]["columns"][0]["width"], "1/2");
    assert_eq!(arranged["workspaces"].as_array().unwrap().len(), 2);

    let twice = machine
        .command("workspaces.take", window)
        .await
        .unwrap_err();
    assert_eq!(twice.code, Code::Conflict);
    assert_eq!(machine.list().await, arranged);
}

/// A Files Pane opened or changed with no folder shows its Project's
/// own, as the window opens one: a call from the CLI leaves no Pane with
/// nothing to show (#3203). A folder that is no path is refused.
#[tokio::test]
async fn a_pane_of_a_folder_with_none_named_shows_its_project_s() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    let pane_of = |workspaces: &Value, id: &Value| -> Value {
        let mut all = panes(workspaces).into_iter();
        all.find(|pane| pane["id"] == *id).unwrap()
    };
    let shows = json!({ "project": project, "kind": "files.tree", "args": {} });
    let opened = machine.command("workspaces.open", shows).await.unwrap();
    let shown = pane_of(&machine.list().await["workspaces"], &opened["pane"]);
    assert_eq!(shown["args"], json!({ "dir": "" }));

    let update = json!({ "pane": opened["pane"], "args": { "recent": true } });
    machine.command("workspaces.update", update).await.unwrap();
    let shown = pane_of(&machine.list().await["workspaces"], &opened["pane"]);
    assert_eq!(shown["args"], json!({ "dir": "", "recent": true }));

    let shows = json!({ "project": project, "kind": "files.tree", "args": { "dir": 7 } });
    let refused = machine.command("workspaces.open", shows).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    // A kind that shows no folder keeps its args as they came.
    let shows = json!({ "project": project, "kind": "agents.tasks", "args": {} });
    let opened = machine.command("workspaces.open", shows).await.unwrap();
    let shown = pane_of(&machine.list().await["workspaces"], &opened["pane"]);
    assert_eq!(shown["args"], json!({}));
}

#[tokio::test]
async fn an_agent_arranges_its_own_projects_panes_and_sees_the_others_when_let() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let page = |project, url| json!({ "project": project, "kind": "browser.browser", "args": { "url": url } });
    let theirs = machine
        .command("workspaces.open", page(home, "secret"))
        .await
        .unwrap();
    let person = machine
        .command("workspaces.open", page(work, "mine"))
        .await
        .unwrap();
    let agent = AgentId::new();
    let as_agent = |method: &'static str, params| machine.agent(agent, work, method, params);

    // Behind the wall, it sees its own Project's Panes only, with their args.
    let seen = as_agent("workspaces.panes", json!({})).await.unwrap();
    let only = panes(&seen);
    assert_eq!(only.len(), 1);
    assert_eq!(only[0]["args"]["url"], "mine");
    assert_eq!(only[0]["yours"], false);
    // Nothing beside another Project's Pane while the wall stands.
    let beside = |pane: &Value| json!({ "pane": pane, "side": "right" });
    let thread = json!({ "thread": uuid::Uuid::now_v7() });
    let hidden = as_agent(
        "workspaces.open_pane",
        json!({ "kind": "agents.task", "args": thread, "beside": beside(&theirs["pane"]) }),
    );
    assert_eq!(hidden.await.unwrap_err().code, Code::NotFound);
    // Any other method of the machine stays past the wall.
    let list = as_agent("workspaces.list", json!({})).await;
    assert_eq!(list.unwrap_err().code, Code::Forbidden);
    // A terminal runs as the Person: an Agent opens none.
    let terminal = json!({ "kind": "terminal.terminal", "args": {} });
    let refused = as_agent("workspaces.open_pane", terminal).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    // A browser opens at a web address, never at the Person's files, and
    // its tabs are the Person's to give.
    for (args, code) in [
        (json!({ "url": "file:///etc/passwd" }), Code::Invalid),
        (json!({}), Code::Invalid),
        (json!({ "tabs": [], "shown": 0 }), Code::Forbidden),
        (
            json!({ "url": "https://a.test", "tabs": [] }),
            Code::Forbidden,
        ),
    ] {
        let browser = json!({ "kind": "browser.browser", "args": args });
        let refused = as_agent("workspaces.open_pane", browser).await;
        assert_eq!(refused.unwrap_err().code, code);
    }
    // A Person arranges with their own methods.
    let by_person = machine.command(
        "workspaces.open_pane",
        json!({ "kind": "agents.task", "args": {} }),
    );
    assert_eq!(by_person.await.unwrap_err().code, Code::Invalid);

    // The Person lets the Project see the others: their outline, no args.
    let let_see = json!({ "project": work, "sees_others": true });
    machine.command("projects.update", let_see).await.unwrap();
    let all = panes(&as_agent("workspaces.panes", json!({})).await.unwrap());
    let home_pane = all.iter().find(|p| p["id"] == theirs["pane"]).unwrap();
    assert_eq!(home_pane["kind"], "browser.browser");
    assert!(
        home_pane.get("args").is_none(),
        "no Project is told another's args"
    );

    // It opens its Thread beside the other Project's Pane, in its own Project.
    let opened = as_agent(
        "workspaces.open_pane",
        json!({ "kind": "agents.task", "args": thread, "beside": beside(&theirs["pane"]) }),
    )
    .await
    .unwrap();
    assert_eq!(opened["new"], true);
    let arranged = machine.list().await;
    let kept = arranged.to_string();
    assert!(
        kept.contains(&agent.to_string()),
        "the engine keeps who opened it"
    );
    let mine = panes(&as_agent("workspaces.panes", json!({})).await.unwrap());
    let mine = mine.iter().find(|p| p["id"] == opened["pane"]).unwrap();
    assert_eq!(
        (mine["project"].clone(), mine["yours"].clone()),
        (json!(work), json!(true))
    );

    // It moves and closes what it opened, and nothing else.
    let moving = |pane: &Value| json!({ "pane": pane, "beside": beside(&person["pane"]) });
    as_agent("workspaces.move_own", moving(&opened["pane"]))
        .await
        .unwrap();
    let not_its = as_agent(
        "workspaces.move_own",
        json!({ "pane": person["pane"], "beside": beside(&opened["pane"]) }),
    );
    assert_eq!(not_its.await.unwrap_err().code, Code::Forbidden);
    let other = as_agent("workspaces.close_own", json!({ "pane": theirs["pane"] }));
    assert_eq!(other.await.unwrap_err().code, Code::Forbidden);
    let another = machine.agent(
        AgentId::new(),
        work,
        "workspaces.close_own",
        json!({ "pane": opened["pane"] }),
    );
    assert_eq!(another.await.unwrap_err().code, Code::Forbidden);
    as_agent("workspaces.close_own", json!({ "pane": opened["pane"] }))
        .await
        .unwrap();
    assert_eq!(
        panes(&as_agent("workspaces.panes", json!({})).await.unwrap()).len(),
        2
    );
}

#[tokio::test]
async fn an_agent_opens_a_threads_pane_by_its_id_alone_and_the_person_with_every_arg() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let agent = AgentId::new();
    let thread = uuid::Uuid::now_v7().to_string();
    let as_agent = |method: &'static str, params| machine.agent(agent, work, method, params);
    let open = |args: Value| {
        let open = json!({ "kind": "agents.task", "args": args });
        as_agent("workspaces.open_pane", open)
    };
    // As `open`, with where the kernel says it stands in the log.
    let named_again = |args: Value| {
        let open = json!({ "kind": "agents.task", "args": args });
        let method = "workspaces.open_pane";
        machine.agent_answer(CommandId::new(), agent, work, method, open)
    };
    let pane_of = |workspaces: &Value, id: &Value| -> Value {
        let mut all = panes(workspaces).into_iter();
        all.find(|pane| pane["id"] == *id).unwrap()
    };

    // The words a new Thread's Pane sends first, and every other arg the
    // window keeps beside the ID, are the Person's: refused, in words that
    // point the Agent to `send`.
    for args in [
        json!({ "thread": null, "ask": "Commit and push" }),
        json!({ "thread": thread, "ask": "Commit and push" }),
        json!({ "thread": null, "harness": "fake" }),
        json!({ "thread": thread, "scratch": home }),
        json!({ "thread": thread, "harness": "fake", "title": "Fix the build" }),
    ] {
        let refused = open(args.clone()).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{args}");
        assert!(refused.message.contains("`send`"), "{}", refused.message);
    }
    // It names one Thread, by its ID as `threads` lists it, so one Thread
    // is one Pane.
    for args in [
        json!({}),
        json!({ "thread": null }),
        json!({ "thread": "t" }),
        json!({ "thread": thread.to_uppercase() }),
        json!({ "thread": thread.replace('-', "") }),
        json!({ "thread": format!("urn:uuid:{thread}") }),
        json!("t"),
    ] {
        let refused = open(args.clone()).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{args}");
    }
    let none = machine.list().await;
    assert_eq!(
        none["workspaces"][0]["columns"],
        json!([]),
        "nothing opened"
    );

    // One Thread, by its ID alone, it opens in its own Project.
    let opened = open(json!({ "thread": thread })).await.unwrap();
    assert_eq!(opened["new"], true);
    let shown = pane_of(&machine.list().await["workspaces"], &opened["pane"]);
    assert_eq!(shown["project"], json!(work));
    assert_eq!(shown["args"], json!({ "thread": thread }));
    // The window keeps the Thread's title and Harness beside its ID; the
    // same ID names that Pane, which stays where it is.
    let named = json!({ "thread": thread, "harness": "fake", "title": "Fix the build" });
    let update = json!({ "pane": opened["pane"], "args": named });
    machine.command("workspaces.update", update).await.unwrap();
    let again = named_again(json!({ "thread": thread })).await.unwrap();
    let same = json!({ "pane": opened["pane"], "new": false });
    assert_eq!(again, unplaced(same));

    // The Person's Pane on a Thread is the one its ID names, and stays the
    // Person's to move and close.
    let other = uuid::Uuid::now_v7().to_string();
    let theirs =
        json!({ "thread": other, "harness": "fake", "title": "Release", "details": false });
    let shows = json!({ "project": work, "kind": "agents.task", "args": theirs });
    let person = machine.command("workspaces.open", shows).await.unwrap();
    let named = named_again(json!({ "thread": other })).await.unwrap();
    let same = json!({ "pane": person["pane"], "new": false });
    assert_eq!(named, unplaced(same));
    let seen = as_agent("workspaces.panes", json!({})).await.unwrap();
    assert_eq!(pane_of(&seen, &person["pane"])["yours"], false);
    let close = as_agent("workspaces.close_own", json!({ "pane": person["pane"] }));
    assert_eq!(close.await.unwrap_err().code, Code::Forbidden);

    // The Person keeps every arg: a new Thread with the words it starts
    // with, in any Project.
    let asked = json!({ "thread": null, "harness": "fake", "title": "", "ask": "Commit and push" });
    let shows = json!({ "project": home, "kind": "agents.task", "args": asked });
    let person = machine.command("workspaces.open", shows).await.unwrap();
    assert_eq!(person["new"], true);
    let kept = pane_of(&machine.list().await["workspaces"], &person["pane"]);
    assert_eq!(
        (kept["project"].clone(), kept["args"].clone()),
        (json!(home), asked)
    );
}

#[tokio::test]
async fn a_threads_pane_an_agent_opened_keeps_no_words_to_send() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    let thread = |by: Option<AgentId>, title: &str| {
        let args =
            json!({ "thread": null, "harness": "fake", "title": title, "ask": "Commit and push" });
        json!({ "id": PaneId::new(), "project": project, "kind": "agents.task", "args": args, "by": by })
    };
    let kept = json!({ "workspaces": [{ "id": WorkspaceId::new(), "columns": [{
        "id": ColumnId::new(),
        "panes": [thread(Some(AgentId::new()), "Its"), thread(None, "Mine")],
    }] }] });
    machine.command("workspaces.take", kept).await.unwrap();
    let asks = |list: &Value| -> Vec<(Value, Value)> {
        let all = panes(&list["workspaces"]).into_iter();
        all.map(|pane| (pane["args"]["title"].clone(), pane["args"]["ask"].clone()))
            .collect()
    };

    // Its words are the Person's alone to give, whenever the Pane was
    // kept; the Person's own stay.
    let only = [
        (json!("Its"), Value::Null),
        (json!("Mine"), json!("Commit and push")),
    ];
    assert_eq!(asks(&machine.list().await), only);
}

#[tokio::test]
async fn an_agent_opens_the_diff_and_a_file_with_the_args_that_choose_what_they_show() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let as_agent = |kind: &str, args: Value| {
        let open = json!({ "kind": kind, "args": args });
        machine.agent(AgentId::new(), work, "workspaces.open_pane", open)
    };

    // Staging, reverting and saving wait for the Person's click and typing.
    let staged = json!({ "scope": { "kind": "staged" }, "file": "src/main.rs", "view": {} });
    let at = json!({ "path": "README.md", "line": 3 });
    for (kind, args) in [("git.diff", staged), ("files.file", at)] {
        let opened = as_agent(kind, args).await.unwrap();
        assert_eq!(opened["new"], true, "{kind}");
    }
}

#[tokio::test]
async fn an_agent_sees_of_a_pane_what_its_kind_says_an_agent_of_its_project_sees() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let tab = |id: &str, agents: Option<ProjectId>| {
        let mut tab = json!({ "id": id, "url": format!("https://example.com/{id}"), "title": id });
        if let Some(project) = agents {
            tab["agents"] = json!(project);
        }
        tab
    };
    let browser = |args| json!({ "project": work, "kind": "browser.browser", "args": args });
    let mixed = json!({
        "tabs": [tab("person", None), tab("a", Some(work)), tab("home", Some(home)), tab("b", Some(work))],
        "shown": 3,
    });
    machine
        .command("workspaces.open", browser(mixed.clone()))
        .await
        .unwrap();
    let address = json!({ "url": "https://example.com/opened" });
    machine
        .command("workspaces.open", browser(address.clone()))
        .await
        .unwrap();
    let args = |seen: &Value| -> Vec<Value> {
        let workspaces = seen.as_array().unwrap().iter();
        let columns = workspaces.flat_map(|w| w["columns"].as_array().unwrap().clone());
        let panes = columns.flat_map(|c| c["panes"].as_array().unwrap().clone());
        panes.map(|pane| pane["args"].clone()).collect()
    };

    // Behind the wall, a browser's args are what its kind says an Agent
    // of the Project sees: here its tabs alone, and an address whole.
    let seen = machine.agent(AgentId::new(), work, "workspaces.panes", json!({}));
    let seen = args(&seen.await.unwrap());
    let theirs = json!({ "tabs": [tab("a", Some(work)), tab("b", Some(work))] });
    assert_eq!(seen.len(), 2);
    assert!(seen.contains(&theirs), "{seen:?}");
    assert!(seen.contains(&address), "{seen:?}");
    // The Person sees every tab.
    let person = args(
        &machine
            .command("workspaces.panes", json!({}))
            .await
            .unwrap(),
    );
    assert!(person.contains(&mixed), "{person:?}");
}

#[tokio::test]
async fn the_workspaces_set_aside_stay_and_come_back_after_the_ones_there_are() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let project = ProjectId::new();
    let open = |url: &str| json!({ "project": project, "kind": "browser.browser", "args": { "url": url } });

    // Nothing to set aside: nothing changes or is said. The answer is
    // still `{}`, which a window takes as done, never null.
    let nothing = machine.answer(CommandId::new(), "workspaces.set_aside", json!({}));
    assert_eq!(nothing.await.unwrap(), unplaced(json!({})));
    assert_eq!(machine.list().await["aside"], Value::Null);

    machine.command("workspaces.open", open("a")).await.unwrap();
    machine.command("workspaces.open", open("b")).await.unwrap();
    let before = machine.list().await["workspaces"].clone();
    machine
        .command("workspaces.set_aside", json!({}))
        .await
        .unwrap();
    let aside = machine.list().await;
    assert_eq!(aside["aside"], json!({ "workspaces": 1, "panes": 2 }));
    let empty = aside["workspaces"].as_array().unwrap();
    assert_eq!(empty.len(), 1);
    assert!(empty[0]["columns"].as_array().unwrap().is_empty());
    // The event says the arrangement after it and what is aside.
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "set_aside");
    assert_eq!(said["aside"], aside["aside"]);
    assert_eq!(said["workspaces"], aside["workspaces"]);

    // Kept across a restart.
    machine.close(root.path()).await;
    let machine = Machine::open(root.path(), owner).await;
    assert_eq!(machine.list().await["aside"]["panes"], 2);

    // Work goes on; what comes back goes after it, a Pane shown in both
    // once.
    machine.command("workspaces.open", open("c")).await.unwrap();
    machine.command("workspaces.open", open("a")).await.unwrap();
    machine
        .command("workspaces.bring_back", json!({}))
        .await
        .unwrap();
    let back = machine.list().await;
    assert_eq!(back["aside"], Value::Null);
    let urls: Vec<Value> = back["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|w| w["columns"].as_array().unwrap().clone())
        .flat_map(|c| c["panes"].as_array().unwrap().clone())
        .map(|p| p["args"]["url"].clone())
        .collect();
    assert_eq!(urls, [json!("c"), json!("a"), json!("b")]);
    assert_eq!(back["workspaces"][1]["id"], before[0]["id"]);
    let last = back["workspaces"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert!(last["columns"].as_array().unwrap().is_empty());
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "brought_back");
    assert_eq!(said["aside"], Value::Null);
}

#[tokio::test]
async fn a_pane_opened_grouped_is_a_group_from_its_opening_only() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    let open = json!({
        "project": project,
        "kind": "git.diff",
        "args": { "scope": { "kind": "changes" } },
        "grouped": true,
    });
    let column = |list: &Value| list["workspaces"][0]["columns"][0].clone();

    // Opened grouped, its column is a Group of its own at once.
    machine
        .command("workspaces.open", open.clone())
        .await
        .unwrap();
    let shown = column(&machine.list().await);
    assert!(shown["group"].is_string());

    // Taken out, it stays out: opened again, the one shown is only named.
    let out = json!({ "column": shown["id"], "toward": "right" });
    machine.command("workspaces.regroup", out).await.unwrap();
    machine.command("workspaces.open", open).await.unwrap();
    assert_eq!(column(&machine.list().await)["group"], Value::Null);
}

/// The Person's two Diffs of one folder are one as their arrangements
/// join, by what the kind calls its own args; an Agent's is a second tab
/// beside theirs, and stays one.
#[tokio::test]
async fn of_two_diffs_that_join_the_persons_are_one_and_an_agents_stays() {
    let root = tempfile::tempdir().unwrap();
    let own = [("git.diff".to_owned(), vec!["copy".to_owned()])];
    let workspaces = Workspaces::new().own_args(own.into());
    let machine = Machine::with(root.path(), PersonId::new(), workspaces).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let scoped = |scope: &str| json!({ "scope": { "kind": scope } });
    // The Task, with the Person's Diff of `scope` beside it.
    let desk = async |scope: &str| {
        let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
        let task = machine.command("workspaces.open", task).await.unwrap();
        let beside = json!({ "to": "group", "pane": task["pane"] });
        let diff = placed(work, "git.diff", scoped(scope), beside);
        machine.command("workspaces.open", diff).await.unwrap();
    };
    let scopes = async || {
        let list = machine.list().await;
        (panes(&list["workspaces"]).iter())
            .filter(|pane| pane["kind"] == "git.diff")
            .map(|pane| pane["args"]["scope"]["kind"].clone())
            .collect::<Vec<_>>()
    };

    desk("staged").await;
    let agents = agent_in(AgentId::new(), work, thread);
    let opened = machine.answer_from(
        CommandId::new(),
        agents,
        "workspaces.open_pane",
        showing("git.diff", scoped("turn")),
    );
    opened.await.unwrap();
    assert_eq!(scopes().await, ["staged", "turn"]);

    let done = json!({});
    let aside = machine.command("workspaces.set_aside", done.clone());
    aside.await.unwrap();
    desk("changes").await;
    let back = machine.command("workspaces.bring_back", done);
    back.await.unwrap();
    assert_eq!(scopes().await, ["changes", "turn"]);
}
