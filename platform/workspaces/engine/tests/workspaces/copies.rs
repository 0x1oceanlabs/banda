//! Opening files relative to a Task's Copy and matching open panes beside the Task.

use super::*;

/// A file an Agent opens by a relative path from a session in a Copy is
/// that Copy's, and from one in the Project's folder that folder's,
/// written whole, and not held there, as no Project holds a file's path;
/// a whole path stays as given (ADR 0145, decision 10).
#[tokio::test]
async fn a_file_an_agent_opens_by_a_relative_path_is_of_the_folder_it_works_in() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let made = json!({ "project": work, "name": "quiet-3f2a" });
    let copy: ProjectCopy =
        serde_json::from_value(machine.command("projects.copy", made).await.unwrap()).unwrap();
    std::fs::write(copy.folder.join("notes.md"), "copy\n").unwrap();
    let agent = AgentId::new();
    let open = |caller: Caller, path: &str| {
        let ask = json!({ "kind": "files.file", "args": { "path": path } });
        machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", ask)
    };
    let shown = async |pane: &Value| {
        let seen = (machine.agent(agent, work, "workspaces.panes", json!({}))).await;
        let seen = panes(&seen.unwrap());
        let found = seen.iter().find(|one| one["id"] == *pane);
        found.expect("the Pane is shown")["args"]["path"].clone()
    };
    let in_copy = || Caller::agent(agent, work).in_copy("quiet-3f2a");
    let real = dunce::canonicalize(copy.folder.join("notes.md")).unwrap();
    let opened = open(in_copy(), "notes.md").await.unwrap().value;
    assert_eq!(shown(&opened["pane"]).await, json!(real));
    let up = open(in_copy(), "./../b.md").await.unwrap().value;
    let copies = real.parent().unwrap().parent().unwrap();
    assert_eq!(shown(&up["pane"]).await, json!(copies.join("b.md")));
    let whole = root.path().join("a.txt").display().to_string();
    let opened = open(in_copy(), &whole).await.unwrap().value;
    assert_eq!(shown(&opened["pane"]).await, json!(whole));
    // A `..` past a name may be past a link: it stays as its words are.
    let folder = machine.folder(work).await;
    let past = folder.join("a").join("..").join("b.md");
    for (asked, whole) in [("./b.md", folder.join("b.md")), ("a/../b.md", past)] {
        let plain = open(Caller::agent(agent, work), asked).await.unwrap();
        assert_eq!(shown(&plain.value["pane"]).await, json!(whole));
    }
    // Of no Project it stays as given: that folder moves as the Person
    // makes the Task a Project.
    let made = machine.command("projects.create", json!({ "scratch": true }));
    let none: ProjectId = serde_json::from_value(made.await.unwrap()["id"].clone()).unwrap();
    let thread = Uuid::now_v7();
    let task = json!({ "project": none, "kind": "agents.task", "args": { "thread": thread } });
    machine.command("workspaces.open", task).await.unwrap();
    let ask = || open(agent_in(agent, none, thread), "b.md");
    let loose = ask().await.unwrap();
    let list = panes(&machine.list().await["workspaces"]);
    let loose = list.iter().find(|pane| pane["id"] == loose.value["pane"]);
    assert_eq!(loose.unwrap()["args"]["path"], "b.md");
    // Made one, the file asked for again is that Pane still.
    let named = json!({ "project": none, "name": "Loose", "scratch": false });
    machine.command("projects.update", named).await.unwrap();
    let again = ask().await.unwrap().value;
    assert_eq!(again, json!({ "pane": loose.unwrap()["id"], "new": false }));
}

/// An Agent that asks for a file the Person has open beside its Task, by
/// whatever path, is told the Person's Pane, which stays as it is (#4197).
#[tokio::test]
async fn a_file_the_person_has_open_beside_the_task_is_the_pane_its_agent_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let whole = machine.folder(work).await.join("a.md");
    let as_was = json!({ "path": whole, "line": null, "wrap": true });
    let (one, two) = (Uuid::now_v7(), Uuid::now_v7());
    let person = async |kind: &str, args: Value, place: Option<Value>| {
        let mut open = json!({ "project": work, "kind": kind, "args": args });
        if let Some(place) = place {
            open["place"] = place;
        }
        machine.command("workspaces.open", open).await.unwrap()["pane"].clone()
    };
    let task = person("agents.task", json!({ "thread": one }), None).await;
    person("agents.task", json!({ "thread": two }), None).await;
    let beside = json!({ "to": "group", "pane": task });
    let mine = person("files.file", as_was.clone(), Some(beside)).await;
    let (first, second) = (AgentId::new(), AgentId::new());
    let agent = |thread: Uuid| if thread == one { first } else { second };
    let ask = async |thread: Uuid, args: Value| {
        let file = showing("files.file", args);
        let caller = agent_in(agent(thread), work, thread);
        let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", file);
        opened.await.unwrap().value
    };

    let shown = json!({ "pane": mine, "new": false });
    assert_eq!(ask(one, json!({ "path": "a.md" })).await, shown);
    assert_eq!(
        ask(one, json!({ "path": whole, "line": null })).await,
        shown
    );
    // At a line it is not at, another opens there, once.
    let at = ask(one, json!({ "path": "a.md", "line": 7 })).await;
    assert_eq!(at["new"], true);
    let again = ask(one, json!({ "path": whole, "line": 7 })).await;
    assert_eq!(again, json!({ "pane": at["pane"], "new": false }));
    assert_eq!(ask(one, json!({ "path": "b.md" })).await["new"], true);
    // Another Task's Person would not see it there: it opens in its own
    // Group, once.
    let theirs = ask(two, json!({ "path": "a.md" })).await;
    assert_eq!(theirs["new"], true);
    let again = ask(two, json!({ "path": "a.md" })).await;
    assert_eq!(again, json!({ "pane": theirs["pane"], "new": false }));
    // With the very args of one there too, but for one this Agent opened
    // there itself, which it is told again.
    let same = ask(two, json!({ "path": "a.md", "line": 7 }));
    assert_eq!(same.await["new"], true);
    let mut there = showing("files.file", json!({ "path": "c.md" }));
    there["beside"] = json!({ "pane": mine, "side": "below" });
    let open_there = async || {
        let caller = agent_in(agent(two), work, two);
        let there = there.clone();
        let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", there);
        opened.await.unwrap().value
    };
    let there = open_there().await;
    let again = json!({ "pane": there["pane"], "new": false });
    assert_eq!(open_there().await, again);
    let list = machine.list().await;
    assert_eq!(group_of(&list, &mine), group_of(&list, &task));
    assert_eq!(group_of(&list, &there["pane"]), group_of(&list, &task));
    assert_ne!(group_of(&list, &theirs["pane"]), group_of(&list, &task));

    let list = panes(&list["workspaces"]);
    let kept = list.iter().find(|pane| pane["id"] == mine).unwrap();
    assert_eq!(kept["args"], as_was);
}

/// A Diff in another Task's Group is not the one an Agent is told: its own
/// Task's Person would not see it. It opens in its own Group, once, and
/// one in no Group is told to any (#5465).
#[tokio::test]
async fn a_pane_in_another_tasks_group_is_not_the_one_an_agent_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (one, two) = (Uuid::now_v7(), Uuid::now_v7());
    let person = async |kind: &str, args: Value| {
        let open = json!({ "project": work, "kind": kind, "args": args });
        machine.command("workspaces.open", open).await.unwrap()["pane"].clone()
    };
    let first = person("agents.task", json!({ "thread": one })).await;
    let second = person("agents.task", json!({ "thread": two })).await;
    let (ours, theirs) = (AgentId::new(), AgentId::new());
    let ask = async |thread: Uuid, open: Value| {
        let agent = if thread == one { ours } else { theirs };
        let caller = agent_in(agent, work, thread);
        let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", open);
        opened.await.unwrap().value
    };
    let told = |opened: &Value| json!({ "pane": opened["pane"], "new": false });

    let diff = || showing("git.diff", json!({}));
    let mine = ask(one, diff()).await;
    let its = ask(two, diff()).await;
    assert_eq!((&mine["new"], &its["new"]), (&json!(true), &json!(true)));
    assert_eq!(ask(one, diff()).await, told(&mine));
    assert_eq!(ask(two, diff()).await, told(&its));
    let list = machine.list().await;
    assert_eq!(group_of(&list, &mine["pane"]), group_of(&list, &first));
    assert_eq!(group_of(&list, &its["pane"]), group_of(&list, &second));

    // One it put beside a Pane of the other's Group is its own still.
    let mut there = showing("git.diff", json!({ "turn": 1 }));
    there["beside"] = json!({ "pane": mine["pane"], "side": "below" });
    let put = ask(two, there.clone()).await;
    assert_eq!(put["new"], true);
    assert_eq!(ask(two, there).await, told(&put));

    // One the other's Group has is told where it asks to open beside it.
    let theirs = ask(one, showing("git.diff", json!({ "turn": 3 }))).await;
    let mut near = showing("git.diff", json!({ "turn": 3 }));
    near["beside"] = json!({ "pane": mine["pane"], "side": "below" });
    assert_eq!(ask(two, near).await, told(&theirs));

    // One its Person left in no Group is in every Task's sight.
    let loose = person("git.diff", json!({ "turn": 2 })).await;
    let list = machine.list().await;
    assert_eq!(group_of(&list, &loose), Value::Null);
    for thread in [one, two] {
        let asked = ask(thread, showing("git.diff", json!({ "turn": 2 }))).await;
        assert_eq!(asked, json!({ "pane": loose, "new": false }));
    }

    // So is one another Agent opened, moved out of its Group.
    let moved = ask(one, showing("git.diff", json!({ "turn": 4 }))).await["pane"].clone();
    let out = json!({ "pane": moved, "place": { "to": "workspace", "index": 0 } });
    machine.command("workspaces.move_pane", out).await.unwrap();
    assert_eq!(group_of(&machine.list().await, &moved), Value::Null);
    let asked = ask(two, showing("git.diff", json!({ "turn": 4 }))).await;
    assert_eq!(asked, json!({ "pane": moved, "new": false }));

    // A Task is the one there is, wherever it stands.
    assert_eq!(
        ask(two, on_thread(one)).await,
        json!({ "pane": first, "new": false })
    );

    // A Task taken out of its Group is told no other's either.
    let three = Uuid::now_v7();
    let third = person("agents.task", json!({ "thread": three })).await;
    let column = column_of(&machine.list().await, &third)["id"].clone();
    let out = json!({ "column": column, "toward": "right" });
    machine.command("workspaces.regroup", out).await.unwrap();
    assert_eq!(group_of(&machine.list().await, &third), Value::Null);
    let opened = ask(three, showing("git.diff", json!({ "turn": 3 }))).await;
    assert_eq!(opened["new"], true);

    // An Agent whose Task was put away is told its own still, and the
    // other's only where it has none.
    let away = json!({ "pane": second });
    machine.command("workspaces.close", away).await.unwrap();
    assert_eq!(ask(two, diff()).await, told(&its));
    let theirs = ask(one, showing("git.diff", json!({ "turn": 5 }))).await;
    let asked = ask(two, showing("git.diff", json!({ "turn": 5 }))).await;
    assert_eq!(asked, told(&theirs));
}

/// Two Tasks a tab shows both, and this machine's window neither or the
/// first alone: each Agent is told the Pane in its own card, and what
/// stands where its Task does not is not taken for it (#5465).
#[tokio::test]
async fn an_agent_is_told_the_pane_where_its_task_stands_on_any_device() {
    for here in [None, Some(0)] {
        let dir = tempfile::tempdir().unwrap();
        let machine = Machine::open(dir.path(), PersonId::new()).await;
        let work = machine.project("Work").await;
        let tab = machine.at(DeviceId::new());
        let threads = [(); 2].map(|()| Uuid::now_v7());
        let task = |at: usize| json!({ "project": work, "kind": "agents.task", "args": { "thread": threads[at] } });
        if let Some(at) = here {
            machine.command("workspaces.open", task(at)).await.unwrap();
        }
        let agents = [(); 2].map(|()| AgentId::new());
        let ask = async |at: usize| {
            let caller = agent_in(agents[at], work, threads[at]);
            let opened =
                machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", changes());
            opened.await.unwrap().value
        };
        let mut leads = Vec::new();
        for at in [0, 1] {
            let lead = tab.command("workspaces.open", task(at)).await.unwrap();
            leads.push(lead["pane"].clone());
        }
        for at in [0, 1] {
            let told = ask(at).await;
            assert_eq!(told["new"], true, "{here:?} {at}");
            let list = tab.list().await;
            assert_eq!(group_of(&list, &told["pane"]), group_of(&list, &leads[at]));
            assert_eq!(ask(at).await, json!({ "pane": told["pane"], "new": false }));
        }
        // None is put beside another's where the Task has no card.
        let list = machine.list().await;
        let held = panes(&list["workspaces"]);
        let held = held.iter().filter(|pane| pane["kind"] == "git.diff");
        assert_eq!(held.count(), 1, "{here:?}");
    }
}

/// The Pane that opens where an Agent's Task stands does not take the ID
/// of another Task's, which shows the same on another device (#5465).
#[tokio::test]
async fn an_agents_pane_takes_no_id_of_another_tasks_on_another_device() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let tab = machine.at(DeviceId::new());
    let [(first, one), (second, two)] = [(); 2].map(|()| (AgentId::new(), Uuid::now_v7()));
    let task = |thread: Uuid| json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let ask = async |agent, thread, open: Value| {
        let caller = agent_in(agent, work, thread);
        let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", open);
        opened.await.unwrap().value["pane"].clone()
    };
    let on_tab = async |pane: &Value| ids(&tab.list().await).contains(pane);
    let diff = |turn: u64| showing("git.diff", json!({ "turn": turn }));

    machine.command("workspaces.open", task(one)).await.unwrap();
    tab.command("workspaces.open", task(two)).await.unwrap();
    let its = ask(first, one, diff(1)).await;
    let mine = ask(second, two, diff(1)).await;
    assert_ne!(mine, its);
    assert!(on_tab(&mine).await && !on_tab(&its).await);

    // What is no other Task's keeps its one ID on both: a Task, and what
    // the Person has in no Group.
    let other = json!({ "thread": Uuid::now_v7() });
    for (kind, args) in [("agents.task", other), ("git.diff", json!({ "turn": 2 }))] {
        let open = json!({ "project": work, "kind": kind, "args": args });
        let here = machine.command("workspaces.open", open).await.unwrap();
        assert_eq!(ask(second, two, showing(kind, args)).await, here["pane"]);
        assert!(on_tab(&here["pane"]).await, "{kind}");
    }

    // Nor does it take the ID of one it is told as it asks beside it,
    // where both Tasks stand.
    machine.command("workspaces.open", task(two)).await.unwrap();
    let its = ask(first, one, diff(3)).await;
    let mut near = diff(3);
    near["beside"] = json!({ "pane": its, "side": "below" });
    assert_eq!(ask(second, two, near).await, its);
    assert!(!on_tab(&its).await);
}

/// A Pane an Agent opens from a session in a Copy is in that Copy, when
/// its kind acts in the Project's folder (ADR 0145, decision 10).
#[tokio::test]
async fn a_pane_an_agent_opens_from_a_copy_is_in_that_copy() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = AgentId::new();
    let open = |caller: Caller, kind: &'static str, args: Value| {
        let ask = json!({ "kind": kind, "args": args });
        machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", ask)
    };
    let in_copy = || Caller::agent(agent, work).in_copy("quiet-3f2a");
    // Its args, as an Agent of its Project sees them: whole.
    let shown = async |pane: &Value| {
        let seen = (machine.agent(agent, work, "workspaces.panes", json!({}))).await;
        let seen = panes(&seen.unwrap());
        let found = seen.iter().find(|one| one["id"] == *pane);
        found.expect("the Pane is shown")["args"].clone()
    };
    // The Diff acts in the folder: it takes the session's Copy.
    let diff = open(in_copy(), "git.diff", json!({})).await.unwrap().value;
    assert_eq!(shown(&diff["pane"]).await["copy"], "quiet-3f2a");
    // Its pass names no other Copy, so neither do its Panes, whatever it
    // gave there; args that are no object become one. A kind that takes
    // no Copy, and a session in none, get none.
    for given in [
        json!({ "copy": "other", "file": "b" }),
        json!({ "copy": null, "file": "c" }),
    ] {
        let named = open(in_copy(), "git.diff", given).await.unwrap().value;
        assert_eq!(shown(&named["pane"]).await["copy"], "quiet-3f2a");
    }
    let none = open(in_copy(), "git.diff", Value::Null)
        .await
        .unwrap()
        .value;
    assert_eq!(shown(&none["pane"]).await, json!({ "copy": "quiet-3f2a" }));
    let file = json!({ "path": "/work/a.txt" });
    let plain = open(in_copy(), "files.file", file).await.unwrap().value;
    assert!(shown(&plain["pane"]).await.get("copy").is_none());
    // Placed for another machine's Agent, the Copy that machine's
    // workspaces wrote is not held against its kind's rule, which lets an
    // Agent give Files a folder alone: it gets as far as what this window
    // shows of another machine.
    let asked = json!({ "from": ProjectId::new(), "at": 1, "by": agent,
        "thread": uuid::Uuid::now_v7(), "project": work, "kind": "files.tree",
        "args": { "dir": "/work", "copy": "quiet-3f2a" } });
    let placed = machine.command("workspaces.place_asked", asked).await;
    assert_eq!(placed.unwrap_err().code, Code::Invalid, "not Forbidden");
    let outside = open(
        Caller::agent(agent, work),
        "git.diff",
        json!({ "file": "a" }),
    );
    let outside = outside.await.unwrap().value;
    assert!(shown(&outside["pane"]).await.get("copy").is_none());
}
