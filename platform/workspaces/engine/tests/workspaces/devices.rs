//! Per-device arrangements, joining, cards mode, removal, ID migration and cross-device IDs.

use super::*;

#[tokio::test]
async fn each_device_keeps_its_own_arrangement() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let (mac, tab) = (DeviceId::new(), DeviceId::new());
    let (mac, tab) = (machine.at(mac), machine.at(tab));

    // A device new to this engine starts with one empty workspace of its
    // own, whose ID holds from the first read, and nothing is written.
    let first = tab.list().await;
    assert_eq!(first["device"], json!(tab.device));
    assert_eq!(panes(&first["workspaces"]), [] as [Value; 0]);
    assert_eq!(first["workspaces"].as_array().unwrap().len(), 1);
    assert_eq!(tab.list().await, first);
    assert_ne!(first["workspaces"], mac.list().await["workspaces"]);
    assert_ne!(first["workspaces"], machine.list().await["workspaces"]);
    assert_eq!(machine.events().await, []);

    // A Pane one opens is in its own arrangement alone, and the change
    // names its device.
    let opened = mac.open("a").await;
    let shown = panes(&mac.list().await["workspaces"]);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["id"], opened["pane"]);
    assert_eq!(tab.list().await["workspaces"], first["workspaces"]);
    assert_eq!(panes(&machine.list().await["workspaces"]), [] as [Value; 0]);
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "opened");
    assert_eq!(said["device"], json!(mac.device));
    assert_eq!(said["workspaces"], mac.list().await["workspaces"]);

    // The other's Pane is none of its own: it closes none of them.
    let close = tab.command("workspaces.close", json!({ "pane": opened["pane"] }));
    assert_eq!(close.await.unwrap_err().code, Code::NotFound);

    // The workspace a device's first Pane left stays, empty, until that
    // device tidies: another's tidy is of its own arrangement.
    let theirs = tab.open("b").await;
    let first_id = first["workspaces"][0]["id"].clone();
    assert_eq!(tab.list().await["workspaces"][0]["id"], first_id);
    let close = tab.command("workspaces.close", json!({ "pane": theirs["pane"] }));
    close.await.unwrap();
    let emptied = tab.list().await;
    assert_eq!(emptied["workspaces"].as_array().unwrap().len(), 2);
    mac.command("workspaces.tidy", json!({})).await.unwrap();
    assert_eq!(tab.list().await, emptied);
    tab.command("workspaces.tidy", json!({})).await.unwrap();
    assert_eq!(tab.list().await["workspaces"].as_array().unwrap().len(), 1);

    // Each survives a restart.
    let (mac_kept, tab_kept) = (mac.list().await, tab.list().await);
    let (mac, tab) = (mac.device, tab.device);
    machine.close(root.path()).await;
    let machine = Machine::open(root.path(), owner).await;
    assert_eq!(
        machine.at(mac).list().await["workspaces"],
        mac_kept["workspaces"]
    );
    assert_eq!(
        machine.at(tab).list().await["workspaces"],
        tab_kept["workspaces"]
    );
}

#[tokio::test]
async fn a_call_with_no_device_arranges_this_machines_own_window() {
    let root = tempfile::tempdir().unwrap();
    let own = DeviceId::new();
    let workspaces = Workspaces::new().own_window(move |device| device == own);
    let machine = Machine::with(root.path(), PersonId::new(), workspaces).await;
    let (window, tab) = (machine.at(own), machine.at(DeviceId::new()));

    // The window's own arrangement is the one `opened` made: it names no
    // device, in its answer or in its changes.
    let start = machine.list().await;
    assert_eq!(start.get("device"), None);
    assert_eq!(window.list().await, start);
    let from_window = window.open("a").await;
    let (_, said) = machine.events().await.pop().unwrap();
    assert_eq!(said.get("device"), None);

    // A program on the machine, as the CLI, and an Agent under its pass
    // land there too.
    let work = machine.project("Work").await;
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "b" } });
    let from_cli = machine.command("workspaces.open", page).await.unwrap();
    let diff = json!({ "kind": "git.diff", "args": { "scope": { "kind": "changes" } } });
    let from_agent = machine.agent(AgentId::new(), work, "workspaces.open_pane", diff);
    let from_agent = from_agent.await.unwrap();
    let ids = |list: &Value| -> Vec<Value> {
        let panes = panes(&list["workspaces"]);
        panes.iter().map(|pane| pane["id"].clone()).collect()
    };
    let shown = ids(&window.list().await);
    for opened in [&from_window, &from_cli, &from_agent] {
        assert!(shown.contains(&opened["pane"]));
    }
    assert_eq!(ids(&machine.list().await), shown);
    assert_eq!(ids(&tab.list().await), [] as [Value; 0]);
    let said = machine.events().await;
    assert!(said.iter().all(|(_, said)| said.get("device").is_none()));
}

/// The Panes of each Group, by their args' `n`, in the order they stand.
fn by_group(list: &Value) -> Vec<Vec<i64>> {
    let mut groups: Vec<(Value, Vec<i64>)> = Vec::new();
    let workspaces = list["workspaces"].as_array().unwrap();
    for column in (workspaces.iter()).flat_map(|w| w["columns"].as_array().unwrap()) {
        let panes = column["panes"].as_array().unwrap();
        let shown = panes.iter().map(|pane| pane["args"]["n"].as_i64().unwrap());
        match groups
            .last_mut()
            .filter(|(group, _)| *group == column["group"])
        {
            Some((_, last)) => last.extend(shown),
            None => groups.push((column["group"].clone(), shown.collect())),
        }
    }
    groups.into_iter().map(|(_, panes)| panes).collect()
}

/// Two arrangements join as what was set aside comes back, and as a device
/// is known by the ID of another (#5476).
#[tokio::test]
async fn as_arrangements_join_each_task_keeps_what_it_shows_and_stands_once() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let shows = |kind: &str, n: i64| json!({ "project": work, "kind": kind, "args": { "n": n } });
    let task = async |on: &At<'_>, n: i64, beside: &[(&str, i64)]| {
        let opened = on.command("workspaces.open", shows("agents.task", n)).await;
        let lead = opened.unwrap()["pane"].clone();
        for (kind, n) in beside {
            let mut open = shows(kind, *n);
            open["place"] = json!({ "to": "group", "pane": lead });
            open["again"] = json!(true);
            on.command("workspaces.open", open).await.unwrap();
        }
    };
    let (diff, page) = (("git.diff", 9), ("browser.browser", 8));

    let here = machine.at(DeviceId::new());
    // One Diff beside two Tasks, one of them set aside.
    task(&here, 1, &[diff, page]).await;
    let aside = here.command("workspaces.set_aside", json!({}));
    aside.await.unwrap();
    task(&here, 2, &[diff]).await;
    let back = || here.command("workspaces.bring_back", json!({}));
    back().await.unwrap();
    assert_eq!(by_group(&here.list().await), [vec![2, 9], vec![1, 9, 8]]);

    // Both Tasks open again since: each stands once, with what stood
    // beside it.
    let aside = here.command("workspaces.set_aside", json!({}));
    aside.await.unwrap();
    task(&here, 1, &[diff]).await;
    back().await.unwrap();
    assert_eq!(by_group(&here.list().await), [vec![1, 9, 8], vec![2, 9]]);

    let (was, now) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    task(&was, 1, &[diff, page]).await;
    task(&now, 2, &[diff]).await;
    task(&now, 1, &[diff]).await;
    id_changed(&machine, was.device, now.device).await;
    assert_eq!(by_group(&now.list().await), [vec![1, 9, 8], vec![2, 9]]);
}

#[tokio::test]
async fn what_a_row_keeps_beside_its_arrangement_is_its_devices() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (mac, tab) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));

    // Each device's window is taken once.
    let window = || {
        json!({ "workspaces": [{ "id": WorkspaceId::new(), "columns": [{
            "id": ColumnId::new(),
            "panes": [{ "id": PaneId::new(), "project": ProjectId::new(),
                "kind": "agents.tasks", "args": {} }],
        }] }] })
    };
    mac.command("workspaces.take", window()).await.unwrap();
    tab.command("workspaces.take", window()).await.unwrap();
    let twice = tab.command("workspaces.take", window()).await;
    assert_eq!(twice.unwrap_err().code, Code::Conflict);

    // What one sets aside is not another's to bring back.
    mac.command("workspaces.set_aside", json!({}))
        .await
        .unwrap();
    assert_eq!(mac.list().await["aside"]["panes"], 1);
    assert_eq!(tab.list().await["aside"], Value::Null);
    tab.command("workspaces.bring_back", json!({}))
        .await
        .unwrap();
    assert_eq!(panes(&tab.list().await["workspaces"]).len(), 1);
    assert_eq!(panes(&mac.list().await["workspaces"]).len(), 0);

    // Nor is its Arrange another's to undo.
    let project = panes(&tab.list().await["workspaces"])[0]["project"].clone();
    let arrange = json!({ "projects": [project] });
    tab.command("workspaces.arrange", arrange).await.unwrap();
    let undo = mac.command("workspaces.unarrange", json!({})).await;
    assert_eq!(undo.unwrap_err().code, Code::Conflict);

    // Another machine's Agent's Pane is placed in each arrangement that
    // shows its Thread, once in each.
    let (arc, there, thread) = (ProjectId::new(), ProjectId::new(), Uuid::now_v7());
    let shows = json!({ "project": there, "kind": "agents.task", "args": { "thread": thread } });
    let asked = json!({ "from": arc, "at": 5, "by": AgentId::new(), "thread": thread,
        "project": there, "kind": "git.diff", "args": { "scope": { "kind": "changes" } } });
    for device in [&mac, &tab] {
        device
            .command("workspaces.open", shows.clone())
            .await
            .unwrap();
        let place = |asked: Value| device.command("workspaces.place_asked", asked);
        assert_eq!(place(asked.clone()).await.unwrap()["new"], true);
        assert_eq!(place(asked.clone()).await.unwrap(), json!({ "new": false }));
    }
}

#[tokio::test]
async fn beside_its_own_task_is_a_tab_only_on_devices_showing_cards() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let opened = machine.command("workspaces.open", task).await.unwrap();
    let own = &opened["pane"];
    // The same IDs in both arrangements. Only the tab draws cards.
    let tab = machine.at(DeviceId::new());
    let kept = json!({ "workspaces": machine.list().await["workspaces"] });
    tab.command("workspaces.take", kept).await.unwrap();
    let cards = || {
        machine
            .kernel
            .stream(tab.caller(), "workspaces.cards", None, json!({}))
    };
    let first = cards().await.unwrap();
    let second = cards().await.unwrap();
    drop(first);
    let open = |path: &str, at: &Value, side: &str| {
        let file = json!({ "kind": "files.file", "args": { "path": path },
            "beside": { "pane": at, "side": side } });
        let caller = agent_in(agent, work, thread);
        machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", file)
    };
    for side in ["left", "right"] {
        let file = open(&format!("{side}.md"), own, side).await.unwrap().value;
        let pane = &file["pane"];
        let here = machine.list().await;
        assert!(ids(&here).contains(pane));
        assert_eq!(group_of(&here, pane), Value::Null);
        let card = tab.list().await;
        assert!(group_of(&card, own).is_string());
        assert_eq!(group_of(&card, pane), group_of(&card, own));
        assert_ne!(column_of(&card, pane), column_of(&card, own));
    }
    let stacked = open("below.md", own, "below").await.unwrap().value;
    let card = tab.list().await;
    assert_eq!(column_of(&card, &stacked["pane"]), column_of(&card, own));
    // A different Task is still an explicit column placement.
    let other =
        json!({ "project": work, "kind": "agents.task", "args": { "thread": Uuid::now_v7() } });
    let other = tab.command("workspaces.open", other).await.unwrap();
    let separate = open("other.md", &other["pane"], "left")
        .await
        .unwrap()
        .value;
    assert_eq!(group_of(&tab.list().await, &separate["pane"]), Value::Null);

    drop(second);
    let loose = open("loose.md", own, "left").await.unwrap().value;
    assert_eq!(group_of(&tab.list().await, &loose["pane"]), Value::Null);
}

#[tokio::test]
async fn what_an_agent_opens_shows_on_every_device_that_shows_its_task() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let (tab, away) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    let tool = |command: CommandId, method: &'static str, params: Value| {
        let caller = agent_in(agent, work, thread);
        let answer = machine.answer_from(command, caller, method, params);
        async { answer.await.map(|answer| answer.value) }
    };
    // The window and the tab show the Agent's Task; the third device has
    // an arrangement of its own that does not.
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let in_window = machine.command("workspaces.open", task.clone()).await;
    let in_tab = tab.command("workspaces.open", task).await.unwrap();
    away.open("a").await;
    let (in_window, unshown) = (in_window.unwrap(), away.list().await["workspaces"].clone());

    // One Pane, under one ID, in the Task's Group of each arrangement
    // that shows the Task, and in no other.
    let said = machine.events().await.len();
    let command = CommandId::new();
    let diff = tool(command, "workspaces.open_pane", changes())
        .await
        .unwrap();
    assert_eq!(diff, json!({ "pane": seed(command).pane(), "new": true }));
    let (window, shown) = (machine.list().await, tab.list().await);
    assert_eq!(
        group_of(&window, &diff["pane"]),
        group_of(&window, &in_window["pane"])
    );
    assert_eq!(
        group_of(&shown, &diff["pane"]),
        group_of(&shown, &in_tab["pane"])
    );
    assert_eq!(away.list().await["workspaces"], unshown);
    // Said once that the Agent asked, then one change for each
    // arrangement, the window's first, each naming its device.
    let events = machine.events().await;
    let kinds: Vec<_> = events[said..].iter().map(|(kind, _)| &kind[..]).collect();
    assert_eq!(kinds, ["pane.asked", "opened", "opened"]);
    let (of_window, of_tab) = (&events[said + 1].1, &events[said + 2].1);
    assert_eq!(of_window.get("device"), None);
    assert_eq!(of_window["workspaces"], window["workspaces"]);
    assert_eq!(of_tab["device"], json!(tab.device));
    assert_eq!(of_tab["workspaces"], shown["workspaces"]);

    // Sent again, the command answers as before and places nothing twice.
    let again = tool(command, "workspaces.open_pane", changes()).await;
    assert_eq!(again.unwrap(), diff);
    assert_eq!(machine.events().await.len(), events.len());
    // Asked again, it is shown already: named, with nothing said but that
    // the Agent asked.
    let asked = tool(CommandId::new(), "workspaces.open_pane", changes()).await;
    assert_eq!(
        asked.unwrap(),
        json!({ "pane": diff["pane"], "new": false })
    );
    assert_eq!(machine.events().await.len(), events.len() + 1);
    assert_eq!(machine.list().await["workspaces"], window["workspaces"]);
    assert_eq!(tab.list().await["workspaces"], shown["workspaces"]);

    // `panes` names it once, as the Agent's own.
    let listed = |seen: &Value, pane: &Value| -> Vec<Value> {
        let panes = panes(seen).into_iter();
        panes.filter(|listed| listed["id"] == *pane).collect()
    };
    let seen = tool(CommandId::new(), "workspaces.panes", json!({})).await;
    let seen = seen.unwrap();
    let named = listed(&seen, &diff["pane"]);
    assert_eq!(named.len(), 1);
    assert_eq!(named[0]["yours"], true);
    // And the tab's own Pane of the Task, which the window has not.
    assert_eq!(listed(&seen, &in_tab["pane"]).len(), 1);

    // Beside a Pane only the tab has, it opens there beside it, and in
    // the window where the Flow says.
    let file = showing("files.file", json!({ "path": "notes.md" }));
    let mut beside = file.clone();
    beside["beside"] = json!({ "pane": in_tab["pane"], "side": "left" });
    let file = tool(CommandId::new(), "workspaces.open_pane", beside).await;
    let file = file.unwrap();
    for list in [machine.list().await, tab.list().await] {
        assert!(ids(&list).contains(&file["pane"]));
    }
    let shown = tab.list().await;
    let columns = shown["workspaces"][0]["columns"].as_array().unwrap();
    let at = |pane: &Value| columns.iter().position(|c| c["panes"][0]["id"] == *pane);
    assert_eq!(at(&file["pane"]).unwrap() + 1, at(&in_tab["pane"]).unwrap());

    // A move reaches both, each with its own event.
    let said = machine.events().await.len();
    let moving = json!({ "pane": diff["pane"],
        "beside": { "pane": file["pane"], "side": "below" } });
    let moved = tool(CommandId::new(), "workspaces.move_own", moving).await;
    moved.unwrap();
    for list in [machine.list().await, tab.list().await] {
        assert_eq!(
            column_of(&list, &diff["pane"]),
            column_of(&list, &file["pane"])
        );
    }
    let events = machine.events().await;
    let devices: Vec<_> = (events[said..].iter())
        .map(|(kind, said)| (&kind[..], said.get("device").cloned()))
        .collect();
    assert_eq!(
        devices,
        [("moved", None), ("moved", Some(json!(tab.device)))]
    );

    // The Person closes it in the window: the tab's is the Agent's still,
    // listed once, and its close reaches it there.
    let closed = machine.command("workspaces.close", json!({ "pane": diff["pane"] }));
    closed.await.unwrap();
    let seen = tool(CommandId::new(), "workspaces.panes", json!({})).await;
    assert_eq!(listed(&seen.unwrap(), &diff["pane"]).len(), 1);
    let said = machine.events().await.len();
    let close = |pane: &Value| {
        let pane = json!({ "pane": pane });
        tool(CommandId::new(), "workspaces.close_own", pane)
    };
    close(&diff["pane"]).await.unwrap();
    assert!(!ids(&tab.list().await).contains(&diff["pane"]));
    let events = machine.events().await;
    assert_eq!(events.len(), said + 1);
    assert_eq!(events[said].1["device"], json!(tab.device));
    // A close reaches both too.
    close(&file["pane"]).await.unwrap();
    for list in [machine.list().await, tab.list().await] {
        assert!(!ids(&list).contains(&file["pane"]));
    }
    assert_eq!(machine.events().await.len(), said + 3);

    // Gone from each, it is no Pane; and one the Person opened, on any
    // device, is not the Agent's to close.
    assert_eq!(close(&file["pane"]).await.unwrap_err().code, Code::NotFound);
    assert_eq!(
        close(&in_tab["pane"]).await.unwrap_err().code,
        Code::Forbidden
    );
    assert_eq!(away.list().await["workspaces"], unshown);
}

#[tokio::test]
async fn an_arrangement_that_cannot_be_read_keeps_no_agents_pane_from_the_rest() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let (tab, broken) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    for device in [&tab, &broken] {
        let shown = device.command("workspaces.open", task.clone());
        shown.await.unwrap();
    }
    let (tab, broken) = (tab.device, broken.device);
    machine.close(root.path()).await;
    let state = root.path().join("state/machine");
    let kept = std::fs::read_dir(&state).unwrap().flatten();
    let db = kept.map(|file| file.path()).find(|path| {
        let sql = rusqlite::Connection::open(path);
        sql.is_ok_and(|sql| {
            sql.execute(
                "UPDATE workspaces_arrangements SET workspaces = 'no json' WHERE device = ?1",
                [broken.to_string()],
            )
            .is_ok_and(|rows| rows == 1)
        })
    });
    assert!(db.is_some(), "the machine's database holds the row");

    let machine = Machine::open(root.path(), owner).await;
    let caller = agent_in(agent, work, thread);
    let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", changes());
    let opened = opened.await.unwrap().value;
    for list in [machine.list().await, machine.at(tab).list().await] {
        assert!(ids(&list).contains(&opened["pane"]));
    }
    let seen = machine.agent(agent, work, "workspaces.panes", json!({}));
    assert!(!panes(&seen.await.unwrap()).is_empty());
}

/// Removes `device`, as the devices say it, and waits until the
/// workspaces heard.
async fn removed(machine: &Machine, device: &Value) {
    let remove = machine.command("network.remove", json!({ "device": device }));
    remove.await.unwrap();
    heard(machine).await;
}

/// Says that `was` is known by the ID `now`, as the devices say it, and
/// waits until the workspaces heard.
async fn id_changed(machine: &Machine, was: DeviceId, now: DeviceId) {
    let change = json!({ "device": was, "now": now });
    let change = machine.command("network.id_changed", change);
    change.await.unwrap();
    heard(machine).await;
}

/// Waits until the workspaces heard all the devices said.
async fn heard(machine: &Machine) {
    let remove = |device: &Value| machine.command("network.remove", json!({ "device": device }));
    // The workspaces hear in the log's order, so once a device with an
    // arrangement, removed after it, has none, they heard this one too.
    let last = machine.at(DeviceId::new());
    last.open("last").await;
    remove(&json!(last.device)).await.unwrap();
    for _ in 0..500 {
        if ids(&last.list().await).is_empty() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the workspaces did not hear that a device was removed");
}

/// How many rows the machine's database keeps for `device` in `table`,
/// read with the machine closed.
fn rows_of(root: &Path, table: &str, device: &str) -> i64 {
    let kept = std::fs::read_dir(root.join("state/machine")).unwrap();
    let rows = kept.flatten().find_map(|file| {
        let sql = rusqlite::Connection::open(file.path()).ok()?;
        let count = format!("SELECT count(*) FROM {table} WHERE device = ?1");
        sql.query_row(&count, [device], |row| row.get(0)).ok()
    });
    rows.expect("the machine's database holds the table")
}

#[tokio::test]
async fn a_removed_device_takes_its_arrangement_with_it() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let (tab, other) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    let first = tab.list().await;

    // The tab has an arrangement, some of it set aside, and a position of
    // another machine's log it placed through; the window and another
    // device have theirs.
    tab.open("a").await;
    tab.command("workspaces.set_aside", json!({}))
        .await
        .unwrap();
    tab.open("b").await;
    let asked = json!({ "from": ProjectId::new(), "at": 5, "by": AgentId::new(),
        "thread": Uuid::now_v7(), "project": ProjectId::new(), "kind": "git.diff",
        "args": { "scope": { "kind": "changes" } } });
    tab.command("workspaces.place_asked", asked).await.unwrap();
    let pane = json!({ "project": ProjectId::new(), "kind": "browser.browser",
        "args": { "url": "w" } });
    machine.command("workspaces.open", pane).await.unwrap();
    other.open("o").await;
    let (window, others) = (machine.list().await, other.list().await);
    let said = machine.events().await;

    removed(&machine, &json!(tab.device)).await;

    // Paired anew under that ID it would start empty, as a device new
    // here, with nothing set aside; and no event says so.
    let (tab, other) = (tab.device, other.device);
    let anew = machine.at(tab).list().await;
    assert_eq!(anew["workspaces"], first["workspaces"]);
    assert_eq!(anew["aside"], Value::Null);
    // The window's own and another device's are as they were, also after
    // a removal that names no device: this machine's own window's row is
    // kept under no device's ID.
    removed(&machine, &json!("here")).await;
    removed(&machine, &json!(DeviceId::new())).await;
    assert_eq!(machine.list().await["workspaces"], window["workspaces"]);
    assert_eq!(
        machine.at(other).list().await["workspaces"],
        others["workspaces"]
    );
    let after = machine.events().await;
    // But for the three devices `removed` opens a Pane on, to wait by.
    assert_eq!(after.len(), said.len() + 3);
    assert!(after[said.len()..].iter().all(|(kind, _)| kind == "opened"));

    machine.close(root.path()).await;
    for table in ["workspaces_arrangements", "workspaces_placed"] {
        assert_eq!(rows_of(root.path(), table, &tab.to_string()), 0);
    }
    assert_eq!(rows_of(root.path(), "workspaces_arrangements", "here"), 1);
    let kept = rows_of(root.path(), "workspaces_arrangements", &other.to_string());
    assert_eq!(kept, 1);
    // Heard once: after a restart nothing goes again.
    let machine = Machine::open(root.path(), owner).await;
    machine.at(tab).open("c").await;
    removed(&machine, &json!(DeviceId::new())).await;
    assert_eq!(ids(&machine.at(tab).list().await).len(), 1);
}

#[tokio::test]
async fn a_device_known_by_another_id_has_its_arrangement_there_and_none_by_the_one_before() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let (was, now) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    // One Pane set aside, one that stands, and one another machine's Agent
    // asked for, placed beside its Task.
    was.open("a").await;
    was.command("workspaces.set_aside", json!({}))
        .await
        .unwrap();
    let thread = Uuid::now_v7();
    let there = ProjectId::new();
    let task = json!({ "project": there, "kind": "agents.task", "args": { "thread": thread } });
    was.command("workspaces.open", task).await.unwrap();
    let asked = |at: i64| {
        json!({ "from": there, "at": at, "by": AgentId::new(), "thread": thread,
            "project": there, "kind": "git.diff", "args": { "scope": { "kind": "changes" } } })
    };
    let placed = was.command("workspaces.place_asked", asked(5)).await;
    assert_eq!(placed.unwrap()["new"], true);
    let kept = was.list().await;
    assert_eq!(ids(&kept).len(), 2);
    let before = machine.said().await.len();

    id_changed(&machine, was.device, now.device).await;

    // All of it stands by the new ID, and a window there is told so.
    let list = now.list().await;
    assert_eq!(list["workspaces"], kept["workspaces"]);
    assert_eq!(list["aside"], kept["aside"]);
    assert_ne!(list["aside"], Value::Null);
    let said = machine.said().await.split_off(before);
    let said: Vec<_> = (said.iter())
        .filter(|(_, said)| [json!(was.device), json!(now.device)].contains(&said["device"]))
        .collect();
    let kinds: Vec<_> = (said.iter())
        .map(|(kind, said)| (kind.as_str(), &said["device"]))
        .collect();
    let (from, to) = (json!(was.device), json!(now.device));
    // Each Pane stands there before it leaves here, so what it shows has
    // one at each moment.
    let mut each = vec![("pane.shown", &to); 3];
    each.push(("came", &to));
    each.extend([("pane.left", &from); 3]);
    assert_eq!(kinds, each);
    assert_eq!(said[3].1["workspaces"], kept["workspaces"]);
    assert_eq!(said[3].1["aside"], kept["aside"]);

    // A session still in by the ID before makes no arrangement there
    // again, whatever it asks, nor once its device's ID before goes.
    let before = machine.said().await.len();
    let pane = json!({ "project": there, "kind": "browser.browser", "args": { "url": "late" } });
    for (method, params) in [
        ("workspaces.open", pane),
        ("workspaces.place_asked", asked(6)),
        ("workspaces.set_aside", json!({})),
        ("workspaces.tidy", json!({ "projects": [] })),
    ] {
        let refused = was.command(method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{method}");
    }
    assert_eq!(machine.said().await.len(), before);
    assert_eq!(ids(&was.list().await), [] as [Value; 0]);

    // What was placed here already is not placed anew there.
    let again = now.command("workspaces.place_asked", asked(5)).await;
    assert_eq!(again.unwrap()["new"], false);
    assert_eq!(now.list().await["workspaces"], kept["workspaces"]);

    let (was, now) = (was.device, now.device);
    removed(&machine, &json!(was)).await;
    assert_eq!(
        machine.at(now).list().await["workspaces"],
        kept["workspaces"]
    );
    machine.close(root.path()).await;
    for table in [
        "workspaces_arrangements",
        "workspaces_placed",
        "workspaces_was",
    ] {
        assert_eq!(rows_of(root.path(), table, &was.to_string()), 0, "{table}");
    }
}

#[tokio::test]
async fn what_a_device_placed_by_its_new_id_first_stays_under_what_comes_with_it() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (was, now) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    let long = was.open("a").await["pane"].clone();
    was.command("workspaces.take", json!({ "workspaces": [] }))
        .await
        .unwrap();
    // Its page came in again and opened a Pane before the change is heard.
    let late = now.open("b").await["pane"].clone();
    let before = machine.said().await.len();

    id_changed(&machine, was.device, now.device).await;
    assert_eq!(ids(&now.list().await), [long.clone(), late.clone()]);
    assert_eq!(ids(&was.list().await), [] as [Value; 0]);
    let said = machine.said().await.split_off(before);
    let said: Vec<_> = (said.iter())
        .filter(|(kind, _)| STOOD.contains(&kind.as_str()))
        .take(2)
        .map(|(kind, said)| (kind.as_str(), &said["pane"], &said["device"]))
        .collect();
    let (from, to) = (json!(was.device), json!(now.device));
    assert_eq!(
        said,
        [("pane.shown", &long, &to), ("pane.left", &long, &from)]
    );

    // It was given its first Pane once, also where it stands by none now.
    for pane in [&long, &late] {
        let close = json!({ "pane": pane });
        now.command("workspaces.close", close).await.unwrap();
    }
    // Known by the first ID again, it goes on there.
    id_changed(&machine, now.device, was.device).await;
    let taken = was.command("workspaces.take", json!({ "workspaces": [] }));
    assert_eq!(taken.await.unwrap_err().code, Code::Conflict);
    was.open("c").await;
    assert_eq!(ids(&was.list().await).len(), 1);
    let pane = json!({ "project": ProjectId::new(), "kind": "browser.browser",
        "args": { "url": "late" } });
    let refused = now.command("workspaces.open", pane).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
}

#[tokio::test]
async fn a_pane_one_device_shows_already_has_its_id_on_every_device() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let tab = machine.at(DeviceId::new());
    let tool = |method: &'static str, params: Value| {
        let caller = agent_in(agent, work, thread);
        let answer = machine.answer_from(CommandId::new(), caller, method, params);
        async { answer.await.map(|answer| answer.value) }
    };
    // Both show the Agent's Task, and the tab the Diff, which the Person
    // opened there.
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let in_window = machine.command("workspaces.open", task.clone()).await;
    tab.command("workspaces.open", task).await.unwrap();
    let mut diff = changes();
    diff["project"] = json!(work);
    let theirs = tab.command("workspaces.open", diff).await.unwrap();
    let shown = tab.list().await;

    // The Agent opens the Diff: new in the window, under the ID it has in
    // the tab, which stays as it was.
    let opened = tool("workspaces.open_pane", changes()).await.unwrap();
    assert_eq!(opened, json!({ "pane": theirs["pane"], "new": true }));
    let window = machine.list().await;
    assert_eq!(
        group_of(&window, &opened["pane"]),
        group_of(&window, &in_window.unwrap()["pane"])
    );
    assert_eq!(tab.list().await["workspaces"], shown["workspaces"]);
    // One Pane to the Agent: listed once, its own, the one it opened.
    let seen = tool("workspaces.panes", json!({})).await.unwrap();
    let diffs: Vec<_> = (panes(&seen).into_iter())
        .filter(|pane| pane["kind"] == "git.diff")
        .collect();
    assert_eq!(diffs.len(), 1);
    assert_eq!(
        (&diffs[0]["id"], &diffs[0]["yours"]),
        (&opened["pane"], &json!(true))
    );
    // Its close takes the one it opened, and leaves the Person's.
    let close = json!({ "pane": opened["pane"] });
    tool("workspaces.close_own", close).await.unwrap();
    assert!(!ids(&machine.list().await).contains(&opened["pane"]));
    assert_eq!(tab.list().await["workspaces"], shown["workspaces"]);
}

#[tokio::test]
async fn an_agents_command_sent_again_after_a_close_on_one_device_places_nothing() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let tab = machine.at(DeviceId::new());
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    machine
        .command("workspaces.open", task.clone())
        .await
        .unwrap();
    tab.command("workspaces.open", task).await.unwrap();
    let command = CommandId::new();
    let open = || {
        let caller = agent_in(agent, work, thread);
        machine.answer_from(command, caller, "workspaces.open_pane", changes())
    };
    let first = open().await.unwrap();
    for list in [machine.list().await, tab.list().await] {
        assert!(ids(&list).contains(&first.value["pane"]));
    }

    // The Person closes it in the tab, and the command comes again: its
    // receipt answers before the workspaces see it, as the first time,
    // with the same place in the log, and the tab keeps it closed.
    let close = json!({ "pane": first.value["pane"] });
    tab.command("workspaces.close", close).await.unwrap();
    let (window, shown) = (machine.list().await, tab.list().await);
    let said = machine.events().await;
    assert_eq!(open().await.unwrap(), first);
    assert_eq!(machine.events().await, said);
    assert_eq!(machine.list().await, window);
    assert_eq!(tab.list().await, shown);
    assert!(!ids(&shown).contains(&first.value["pane"]));
}
