use super::*;

/// What this machine's log says of its Projects after `after`: each fact
/// `changed` of `projects`, by its Project and what happened to it.
async fn told(kernel: &Kernel, owner: PersonId, after: i64) -> Vec<(ProjectId, ProjectChange)> {
    let person = Participant::Person(owner);
    let log = kernel.follow(person, kernel.machine().unwrap()).await;
    let filter = EventFilter {
        module: Some("projects".into()),
        ..Default::default()
    };
    let events = log.unwrap().events_after(after, filter, 100).await.unwrap();
    (events.into_iter())
        .map(|event| {
            assert_eq!(
                (event.kind.as_str(), event.version, event.author),
                (PROJECT_CHANGED, 1, person)
            );
            let said: ProjectChanged = serde_json::from_value(event.payload).unwrap();
            assert_eq!(event.subject, Some(said.project.to_string()));
            (said.project, said.change)
        })
        .collect()
}

/// The place `projects.listed` says its list is current at, which is the
/// machine's log's head.
async fn listed_at(kernel: &Kernel, owner: PersonId) -> i64 {
    let listed = projects(kernel, owner, "listed", Value::Null)
        .await
        .unwrap();
    let list = projects(kernel, owner, "list", Value::Null).await.unwrap();
    assert_eq!(listed["projects"], list);
    listed["at"].as_i64().unwrap()
}

/// ADR 0127 (WS9): who follows the Projects reads their list at a place in
/// this machine's log, and hears each change after it once.
#[tokio::test]
async fn each_change_of_a_project_is_said_once_in_the_machines_log() {
    let root = tempfile::tempdir().unwrap();
    own_top(root.path());
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let data = root.path().join(".data");
    let machine = root.path().join(".machine");
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(Desk)
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let start = listed_at(&kernel, owner).await;
    // What `act` made the log say, and the list is current after it.
    let said = async |kernel: &Kernel, method: &str, params: Value| {
        let before = listed_at(kernel, owner).await;
        let answer = projects(kernel, owner, method, params).await;
        let facts = told(kernel, owner, before).await;
        let after = listed_at(kernel, owner).await;
        let wrote = i64::try_from(facts.len()).unwrap();
        assert_eq!(after, before + wrote, "{method}");
        (answer, facts)
    };
    use ProjectChange::{Added, Located, Removed, Updated};

    // Made: said once, and the same command sent again says nothing.
    let command = CommandId::new();
    let work = create_project(&kernel, person, command, "Work")
        .await
        .unwrap();
    assert_eq!(told(&kernel, owner, start).await, [(work.id, Added)]);
    let again = create_project(&kernel, person, command, "Work")
        .await
        .unwrap();
    assert_eq!(again.id, work.id);
    assert_eq!(told(&kernel, owner, start).await, [(work.id, Added)]);

    // Renamed, pinned, archived and trusted otherwise: each once, and
    // what changes nothing says nothing.
    for change in [
        json!({ "name": "Play" }),
        json!({ "pinned": true }),
        json!({ "archived": true }),
    ] {
        let mut update = change.clone();
        update["project"] = json!(work.id);
        let (_, facts) = said(&kernel, "update", update.clone()).await;
        assert_eq!(facts, [(work.id, Updated)], "{change}");
        let (_, facts) = said(&kernel, "update", update).await;
        assert_eq!(facts, [], "{change}, again");
    }
    let trust = json!({ "project": work.id, "trusted": false });
    assert_eq!(
        said(&kernel, "trust", trust.clone()).await.1,
        [(work.id, Updated)]
    );
    assert_eq!(said(&kernel, "trust", trust).await.1, []);

    // Its folder added again brings it back from the archive, which is a
    // change; added once more, it is as it was.
    let folder = json!({ "folder": root.path().join("Work") });
    assert_eq!(
        said(&kernel, "add", folder.clone()).await.1,
        [(work.id, Updated)]
    );
    assert_eq!(said(&kernel, "add", folder).await.1, []);

    // A folder added, and a Thread's own Project in No Project.
    let other = root.path().join("elsewhere");
    std::fs::create_dir(&other).unwrap();
    let (added, facts) = said(&kernel, "add", json!({ "folder": other })).await;
    let added: ProjectSummary = serde_json::from_value(added.unwrap()).unwrap();
    assert_eq!(facts, [(added.id, Added)]);
    let (scratch, facts) = said(&kernel, "create", json!({ "scratch": true })).await;
    let scratch: ProjectSummary = serde_json::from_value(scratch.unwrap()).unwrap();
    assert_eq!(facts, [(scratch.id, Added)]);

    // A command refused says nothing, and a call never does.
    let (refused, facts) = said(&kernel, "update", json!({ "project": ProjectId::new() })).await;
    assert_eq!(refused.unwrap_err().code, Code::NotFound);
    assert_eq!(facts, []);

    // Removed: once; one already gone is what was asked for, and says
    // nothing.
    let remove = json!({ "project": added.id });
    assert_eq!(
        said(&kernel, "remove", remove.clone()).await.1,
        [(added.id, Removed)]
    );
    assert_eq!(said(&kernel, "remove", remove).await.1, []);

    // Its folder gone as the engine starts, it waits to be located: found,
    // it is said located, by the engine that found it.
    let_go(kernel, &data, &[&machine]).await;
    std::fs::rename(root.path().join("Work"), root.path().join("Moved")).unwrap();
    let kernel = open().await.unwrap();
    let locate = json!({ "project": work.id, "folder": root.path().join("Moved") });
    assert_eq!(
        said(&kernel, "locate", locate).await.1,
        [(work.id, Located)]
    );

    // An Agent's pass follows no log of the machine's, so hears none of it.
    let agent = Caller::agent(AgentId::new(), work.id);
    let followed = kernel.follow(agent, kernel.machine().unwrap()).await;
    assert_eq!(followed.err().unwrap().code, Code::Forbidden);
}

/// A kernel with no module of the machine's has no log to say it in: its
/// Projects change as before, and their list is current at 0.
#[tokio::test]
async fn with_no_log_of_the_machines_a_project_changes_and_nothing_is_said() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    assert_eq!(kernel.machine(), None);
    let work = create(&kernel, owner, "Work").await;
    let listed = projects(&kernel, owner, "listed", Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["at"], 0);
    assert_eq!(listed["projects"][0]["id"], json!(work.id));
}

/// A Project keeps words for its Agents in its manifest (ADR 0165,
/// decision 5), which a module reads: blank ones are none, they hold up to
/// `WORDS_MOST` characters, and a Task in No Project has none.
#[tokio::test]
async fn a_project_keeps_words_for_its_agents() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let hears = Hears::default();
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Web").await;
    let module = hears.projects.lock().unwrap()[0].clone();
    assert_eq!(module.instructions(), None);
    let say = |project: ProjectId, words: String| {
        let params = json!({ "project": project, "instructions": words });
        projects(&kernel, owner, "update", params)
    };
    let words = "Answer in Russian.";
    let said = say(project.id, format!("\n{words}\n\n")).await.unwrap();
    assert_eq!(said.get("instructions"), None, "not in the list's line");
    assert_eq!(module.instructions().unwrap(), words, "with no blank ends");
    let read = projects(
        &kernel,
        owner,
        "instructions",
        json!({ "project": project.id }),
    );
    assert_eq!(read.await.unwrap(), words, "as a window reads them");
    let manifest = root
        .path()
        .join(format!(".data/projects/{}/project.json", project.id));
    let kept: Value = serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
    assert_eq!(kept["instructions"], words);
    say(project.id, " \n".into()).await.unwrap();
    assert_eq!(module.instructions(), None, "blank is none");
    let long = "x".repeat(banda_kernel::WORDS_MOST + 1);
    assert_eq!(say(project.id, long).await.unwrap_err().code, Code::Invalid);
    let scratch = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let refused = say(scratch.id, words.into()).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
}

/// ADR 0179, decisions 1, 3 and 19: the members are the kernel's facts in
/// this machine's log, the log of its scope and of no network; a machine
/// whose log says none has its owner as its one admin, said once; and the
/// owner stays an admin (decision 22).
#[tokio::test]
async fn the_members_are_facts_of_this_machines_log_and_keep_an_admin() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(Desk)
            .machine(&machine)
            .open()
    };
    let members = async |kernel: &Kernel, by: Participant, method: &str, params: Value| {
        let method = format!("members.{method}");
        let command = Some(CommandId::new());
        kernel.call(by, &method, None, command, params).await
    };
    let said = async |kernel: &Kernel, by: Participant| -> Vec<(Value, Participant)> {
        let log = kernel.follow(by, kernel.machine().unwrap()).await;
        let filter = EventFilter {
            module: Some("members".into()),
            ..Default::default()
        };
        let events = log.unwrap().events_after(0, filter, 100).await.unwrap();
        (events.into_iter())
            .map(|event| {
                assert_eq!((event.kind.as_str(), event.version), ("changed", 1));
                (event.payload, event.author)
            })
            .collect()
    };
    // The `at` the log gave the first fact of `who`: what their `since`
    // is, before a restart as after it (#2904).
    let first_at = async |kernel: &Kernel, by: Participant, who: PersonId| -> i64 {
        let log = kernel.follow(by, kernel.machine().unwrap()).await;
        let filter = EventFilter {
            module: Some("members".into()),
            ..Default::default()
        };
        let events = log.unwrap().events_after(0, filter, 100).await.unwrap();
        (events.into_iter())
            .find(|event| event.payload["person"] == json!(who))
            .expect("their first fact")
            .at
    };

    let roles = |list: &Value| -> Vec<(Value, Value)> {
        (list.as_array().unwrap().iter())
            .map(|one| (one["person"].clone(), one["role"].clone()))
            .collect()
    };

    // The owner is the one member, an admin, listed as the owner and said
    // once in the machine's log: as it first opened, and not again.
    let kernel = open().await.unwrap();
    let list = members(&kernel, person, "list", Value::Null).await.unwrap();
    let since = list[0]["since"].as_i64().expect("since when");
    assert_eq!(
        list,
        json!([{
            "person": owner, "role": "admin", "owner": true, "you": true, "since": since,
            "may": ["read", "write", "manage", "decide", "run", "trust", "administer"],
        }])
    );
    assert_eq!(since, first_at(&kernel, person, owner).await);
    let first = (json!({ "person": owner, "role": "admin" }), person);
    assert_eq!(said(&kernel, person).await, std::slice::from_ref(&first));
    let_go(kernel, &data, &[&machine]).await;
    let kernel = open().await.unwrap();
    assert_eq!(said(&kernel, person).await, std::slice::from_ref(&first));

    // The Person who set the machine up stays its admin (decision 22),
    // and a Person is no member by a role.
    for (method, params) in [
        ("role", json!({ "person": owner, "role": "member" })),
        ("remove", json!({ "person": owner })),
    ] {
        let refused = members(&kernel, person, method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{method}");
        assert_eq!(
            refused.message,
            "The Person who set this machine up stays its admin: no one changes their role or \
             takes them out."
        );
    }
    let stranger = PersonId::new();
    let params = json!({ "person": stranger, "role": "viewer" });
    let refused = members(&kernel, person, "role", params).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    // An Agent reads them; a Person who is none, nothing.
    let agent = Participant::Agent(AgentId::new());
    members(&kernel, agent, "list", Value::Null).await.unwrap();
    let params = json!({ "person": owner, "role": "admin" });
    let refused = members(&kernel, agent, "role", params).await.unwrap_err();
    assert_eq!(
        refused.message,
        "Only a Person changes who is a member of this machine."
    );
    let refused = (members(&kernel, Participant::Person(stranger), "list", Value::Null))
        .await
        .unwrap_err();
    assert_eq!(
        refused.message,
        "Only a member of this machine may do this."
    );
    let_go(kernel, &data, &[&machine]).await;

    // A second member, as an invitation will write them (S3): written by
    // hand in the machine's log, read as the kernel opens.
    write_role(&machine, owner, stranger, json!("viewer"));
    let kernel = open().await.unwrap();
    let viewer = Participant::Person(stranger);
    members(&kernel, viewer, "list", Value::Null).await.unwrap();
    let open_a_pane = (kernel.call(viewer, "desk.open", None, Some(CommandId::new()), json!({})))
        .await
        .unwrap_err();
    assert_eq!(
        open_a_pane.message,
        "A viewer of this machine reads, and changes nothing."
    );
    let params = json!({ "person": owner, "role": "viewer" });
    let refused = members(&kernel, viewer, "role", params).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);

    // An admin changes them: said in the log, by them, and so read again.
    let params = json!({ "person": stranger, "role": "admin" });
    members(&kernel, person, "role", params).await.unwrap();
    // The owner stays an admin (decision 22): another admin neither makes
    // them less nor takes them out.
    let admin = viewer;
    for (method, params) in [
        ("role", json!({ "person": owner, "role": "member" })),
        ("remove", json!({ "person": owner })),
    ] {
        let refused = members(&kernel, admin, method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{method}");
    }
    let list = members(&kernel, admin, "list", Value::Null).await.unwrap();
    let both = [
        (json!(owner), json!("admin")),
        (json!(stranger), json!("admin")),
    ];
    assert_eq!(roles(&list), both);
    // Who brought them, and since when, is their first fact's: the
    // owner's, who wrote it, whom the table of names still names.
    assert_eq!(list[1]["invited_by"], json!(owner), "{list}");
    assert_eq!(list[1]["you"], true, "{list}");
    let theirs = first_at(&kernel, admin, stranger).await;
    assert_eq!(list[1]["since"], json!(theirs), "{list}");
    let_go(kernel, &data, &[&machine]).await;

    // Facts an engine before decision 22 wrote that made the owner less:
    // they are read as an admin all the same.
    write_role(&machine, stranger, owner, json!(null));
    let kernel = open().await.unwrap();
    let list = members(&kernel, admin, "list", Value::Null).await.unwrap();
    assert_eq!(roles(&list), both);
    members(&kernel, person, "list", Value::Null).await.unwrap();
    let changes: Vec<Value> = said(&kernel, admin)
        .await
        .into_iter()
        .map(|(said, _)| said)
        .collect();
    // The engine wrote nothing of its own about the owner: the facts stay
    // as they were.
    assert_eq!(
        changes[2..],
        [
            json!({ "person": stranger, "role": "admin" }),
            json!({ "person": owner, "role": null }),
        ]
    );
    // Brought by no one, since their first fact.
    assert_eq!(list[0]["invited_by"], Value::Null, "{list}");
    assert_eq!(list[0]["since"], json!(since), "{list}");

    // Another member taken out loses the machine at once.
    let removed = json!({ "person": stranger });
    members(&kernel, person, "remove", removed).await.unwrap();
    let refused = members(&kernel, admin, "list", Value::Null)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);

    // The owner names themselves (#2771), kept as their own fact and read
    // again as the kernel opens: not blank, and not by an Agent.
    let blank = members(&kernel, person, "name", json!({ "name": "  " })).await;
    assert_eq!(blank.unwrap_err().code, Code::Invalid);
    let by_agent = members(&kernel, agent, "name", json!({ "name": "Bot" })).await;
    assert_eq!(by_agent.unwrap_err().code, Code::Forbidden);
    let named = members(&kernel, person, "name", json!({ "name": " Roma " })).await;
    assert_eq!(named.unwrap()["name"], "Roma");
    let_go(kernel, &data, &[&machine]).await;
    let kernel = open().await.unwrap();
    let list = members(&kernel, person, "list", Value::Null).await.unwrap();
    assert_eq!(list[0]["name"], "Roma", "{list}");
    assert_eq!(list[0]["role"], "admin", "{list}");
}

/// Every record says where it came from (ADR 0190): what an Agent's call
/// wrote, its fact and its receipt, says the call, the member it acts for,
/// its session, its subject and its command; what the engine wrote of its
/// own, as it settled an effect, says the engine.
#[tokio::test]
async fn a_record_says_where_it_came_from() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let data = root.path().join(".data");
    let notes = Notes::default();
    (notes.script.lock().unwrap()).push_back(Outcome::Fail("the feed is gone".into()));
    let kernel = Kernel::builder(root.path(), &data, owner)
        .module(notes.clone())
        .module(Desk)
        .starters(notes.clone())
        .machine(root.path().join(".machine"))
        .open()
        .await
        .unwrap();
    let work = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let task = Uuid::now_v7();
    (notes.started.lock().unwrap()).insert(task, owner);
    let ask = json!({ "agent": AgentId::new(), "thread": task });
    let pass = (kernel.call(person, "notes.pass", Some(work.id), None, ask))
        .await
        .unwrap();
    let hello = json!({ "type": "hello", "protocol": 1, "token": pass });
    let mut socket = connect(address, hello).await.0;
    let command = CommandId::new();
    let frame = json!({
        "type": "call", "id": 1, "method": "notes.add", "project": work.id,
        "command": command, "params": { "text": "by a call" }
    });
    socket.send(Message::text(frame.to_string())).await.unwrap();
    let answered = next(&mut socket).await;
    assert!(answered["error"].is_null(), "{answered}");
    eventually(|| async { kinds(&kernel, &work).await.contains(&"lost".to_owned()) }).await;

    let project = kernel.project(work.id).await.unwrap();
    let events = project
        .events_after(0, Default::default(), 100)
        .await
        .unwrap();
    let source_of = |kind: &str| {
        let event = events.iter().find(|event| event.kind == kind).unwrap();
        serde_json::to_value(&event.source).unwrap()
    };
    let called = source_of("added");
    assert_eq!(called["by"], "call", "{called}");
    assert_eq!(called["member"], json!(owner), "{called}");
    assert_eq!(called["subject"], json!(task), "{called}");
    assert_eq!(called["command"], json!(command), "{called}");
    assert!(called["session"].is_string(), "{called}");
    assert!(
        called.get("device").is_none(),
        "no door opened it: {called}"
    );
    assert_eq!(source_of("lost"), json!({ "by": "engine" }));

    // Its receipt says the same, but for the command it is.
    let path = data.join(format!("projects/{}/project.sqlite3", work.id));
    let sql = rusqlite::Connection::open(path).unwrap();
    let kept: String = sql
        .query_row(
            "SELECT source FROM kernel_receipts WHERE command = ?1",
            [command.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    let mut said = called.clone();
    said.as_object_mut().unwrap().remove("command");
    assert_eq!(serde_json::from_str::<Value>(&kept).unwrap(), said);
}

#[tokio::test]
async fn an_agent_stands_as_the_person_who_started_its_task_and_one_of_no_task_only_reads() {
    let root = tempfile::tempdir().unwrap();
    own_top(root.path());
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let notes = Notes::default();
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(notes.clone())
            .module(Desk)
            .starters(notes.clone())
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[&machine]).await;
    // A second member, as an invitation will write them (S3b).
    let max = PersonId::new();
    write_role(&machine, owner, max, json!("member"));
    let kernel = open().await.unwrap();
    let address = serve(&kernel, owner).await;
    let (owners_task, maxs_task) = (Uuid::now_v7(), Uuid::now_v7());
    (notes.started.lock().unwrap()).extend([(owners_task, owner), (maxs_task, max)]);
    let session = async |thread: Option<Uuid>| {
        let ask = json!({ "agent": AgentId::new(), "thread": thread });
        let command = None;
        let pass = (kernel.call(person, "notes.pass", Some(work.id), command, ask))
            .await
            .unwrap();
        let hello = json!({ "type": "hello", "protocol": 1, "token": pass });
        connect(address, hello).await.0
    };
    let ask = async |socket: &mut Socket, method: &str| -> Value {
        let frame = json!({
            "type": "call", "id": 1, "method": method, "project": work.id,
            "command": CommandId::new(), "params": { "text": "x" }
        });
        socket.send(Message::text(frame.to_string())).await.unwrap();
        next(socket).await
    };
    let read = async |socket: &mut Socket| -> Value {
        let list = json!({ "type": "call", "id": 1, "method": "notes.list", "project": work.id });
        say(socket, list).await;
        next(socket).await["ok"]["items"].take()
    };

    // The owner's Task administers, as its Person does in a Project they
    // trust.
    let mut owners = session(Some(owners_task)).await;
    assert!(ask(&mut owners, "notes.admin").await["error"].is_null());
    // Who wrote to it cannot be read, as a member just did: access fails
    // closed, and the call runs nothing, to be tried again (#3374).
    notes.unread.store(true, Ordering::SeqCst);
    (notes.wrote.lock().unwrap()).insert(owners_task, vec![max]);
    let busy = ask(&mut owners, "notes.admin").await;
    assert_eq!(busy["error"]["code"], "busy", "{busy}");
    // Read again, it stands as the member who wrote.
    notes.unread.store(false, Ordering::SeqCst);
    let refused = ask(&mut owners, "notes.admin").await;
    assert_eq!(
        refused["error"]["message"],
        "Only the owner or an admin of this machine changes this."
    );
    assert!(ask(&mut owners, "notes.add").await["error"].is_null());
    // A Harness process's shell names no Task, so no one it acts for is
    // known: with two members it reads, and changes neither the work nor
    // the Project (#2813).
    let mut shared = session(None).await;
    assert_eq!(read(&mut shared).await, json!(["x"]));
    for change in ["notes.add", "notes.admin", "projects.update"] {
        let refused = ask(&mut shared, change).await;
        let said = refused["error"]["message"].as_str().unwrap();
        assert!(
            said.contains("in this shell is read-only"),
            "{change}: {said}"
        );
    }
    assert!(ask(&mut owners, "notes.add").await["error"].is_null());
    // A module asks who a Person its rows name is: the owner, a member now,
    // one no more from the moment they are removed, or none it ever had.
    let known = async |of: PersonId| {
        let ask = json!({ "person": of });
        let known = kernel.call(person, "notes.known", Some(work.id), None, ask);
        known.await.unwrap()
    };
    assert_eq!(known(owner).await, json!([true, true]));
    assert_eq!(known(max).await, json!([false, true]));
    assert_eq!(known(PersonId::new()).await, Value::Null);
    // A member's Task works, and does not administer.
    let mut maxs = session(Some(maxs_task)).await;
    assert!(ask(&mut maxs, "notes.add").await["error"].is_null());
    let refused = ask(&mut maxs, "notes.admin").await;
    assert_eq!(
        refused["error"]["message"],
        "Only the owner or an admin of this machine changes this."
    );
    // Removed, the member's Agent has nothing at once: on its very next
    // call, with the pass it holds.
    let params = json!({ "person": max });
    let command = Some(CommandId::new());
    (kernel.call(person, "members.remove", None, command, params))
        .await
        .unwrap();
    let refused = ask(&mut maxs, "notes.add").await;
    assert_eq!(
        refused["error"]["message"],
        "Only a member of this machine may do this."
    );
    assert_eq!(known(max).await, json!([false, false]));
    // The owner alone again: the shared shell reads still.
    assert!(read(&mut shared).await.is_array());
}

/// A window is its Person's: an Agent's ask goes to the window of the
/// Person who started its Task, as `Members::own` says, and never to
/// another member's (#3375). That one, not the member who wrote to it
/// last, whom it stands as for its rights (#3374).
#[tokio::test]
async fn an_agents_ask_goes_only_to_the_window_of_the_person_who_started_its_task() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let notes = Notes::default();
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(notes.clone())
            .module(Desk)
            .starters(notes.clone())
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[&machine]).await;
    let max = PersonId::new();
    write_role(&machine, owner, max, json!("member"));
    let kernel = open().await.unwrap();
    let address = serve(&kernel, owner).await;
    let (owners_task, maxs_task) = (Uuid::now_v7(), Uuid::now_v7());
    (notes.started.lock().unwrap()).extend([(owners_task, owner), (maxs_task, max)]);
    // The member wrote to the owner's Task: it stands as a member now.
    (notes.wrote.lock().unwrap()).insert(owners_task, vec![max]);
    let session = async |thread: Option<Uuid>| {
        let ask = json!({ "agent": AgentId::new(), "thread": thread });
        let pass = (kernel.call(person, "notes.pass", Some(work.id), None, ask))
            .await
            .unwrap();
        let hello = json!({ "type": "hello", "protocol": 1, "token": pass });
        connect(address, hello).await.0
    };
    async fn say(socket: &mut Socket, frame: Value) {
        socket.send(Message::text(frame.to_string())).await.unwrap();
    }
    let show = |id: u64| json!({ "type": "call", "id": id, "method": "notes.show", "project": work.id, "params": {} });
    // Only the owner's window is open.
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut window, _) = connect(address, hello).await;
    let requests = json!({ "type": "stream", "id": 1, "method": "window.requests" });
    say(&mut window, requests).await;
    assert_eq!(next(&mut window).await["ok"]["stream"], 1);

    // The member's Agent finds no window of theirs, though the owner's is
    // open, and the owner's window hears nothing of it.
    let mut maxs = session(Some(maxs_task)).await;
    say(&mut maxs, show(1)).await;
    let refused = next(&mut maxs).await;
    assert_eq!(refused["error"]["message"], "Banda's window is not open.");
    // A shell of no Task is no one's: refused, saying what to do.
    let mut shared = session(None).await;
    say(&mut shared, show(1)).await;
    let refused = next(&mut shared).await;
    let said = refused["error"]["message"].as_str().unwrap();
    assert!(
        said.starts_with("This Agent's Person is not known"),
        "{said}"
    );
    assert!(said.contains("call from the Agent's own session"), "{said}");
    // The owner's Task asks the owner's window, the member's writing
    // notwithstanding; the first request it hears is this one.
    let mut owners = session(Some(owners_task)).await;
    say(&mut owners, show(2)).await;
    let piece = next(&mut window).await;
    assert_eq!(piece["data"]["method"], "notes.show");
    let answer = json!({
        "type": "call", "id": 2, "method": "window.answer",
        "params": { "request": piece["data"]["id"], "ok": "shown" }
    });
    say(&mut window, answer).await;
    assert_eq!(next(&mut window).await["ok"], Value::Null);
    assert_eq!(next(&mut owners).await["ok"], "shown");
}

/// The pass every shell of a Harness process shares names no Task: whoever
/// has it changes the work while its machine never had another member, and
/// only reads beside one, and for good: on a session open since before they
/// left, and on one begun after.
#[tokio::test]
async fn a_pass_of_no_task_changes_nothing_once_its_machine_had_another_member() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let changes = async |kernel: &Arc<Kernel>, socket: &mut Socket, work: &ProjectSummary| {
        say(socket, adding(1, work, CommandId::new(), "x", 0)).await;
        let added = next(socket).await["error"].is_null();
        let listed = notes_of(kernel, person, work.id).await;
        (added, listed.as_array().unwrap().len())
    };
    let session = async |kernel: &Arc<Kernel>, work: &ProjectSummary| {
        session_of(kernel, owner, work.id, json!({ "agent": AgentId::new() })).await
    };
    let alone = tempfile::tempdir().unwrap();
    let kernel = open(alone.path(), owner, &notes).await;
    let work = create(&kernel, owner, "Work").await;
    let mut shell = session(&kernel, &work).await;
    assert_eq!(changes(&kernel, &mut shell, &work).await, (true, 1));

    let (kernel, work, max) = beside_max(root.path(), owner, &notes).await;
    let mut shell = session(&kernel, &work).await;
    let was = changes(&kernel, &mut shell, &work).await;
    assert!(!was.0, "with another member");
    let (command, out) = (Some(CommandId::new()), json!({ "person": max }));
    let removed = kernel.call(person, "members.remove", None, command, out);
    removed.await.unwrap();
    assert_eq!(changes(&kernel, &mut shell, &work).await, was);
    let mut anew = session(&kernel, &work).await;
    assert_eq!(
        changes(&kernel, &mut anew, &work).await,
        was,
        "one begun after"
    );
}

/// A machine of `owner`, with `notes`, a Project, and Max, a member beside
/// them.
pub(super) async fn beside_max(
    root: &Path,
    owner: PersonId,
    notes: &Notes,
) -> (Arc<Kernel>, ProjectSummary, PersonId) {
    let (data, machine) = (root.join(".data"), root.join(".machine"));
    let open = || {
        Kernel::builder(root, &data, owner)
            .module(notes.clone())
            .module(Desk)
            .starters(notes.clone())
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[&machine]).await;
    let max = PersonId::new();
    write_role(&machine, owner, max, json!("member"));
    (open().await.unwrap(), work, max)
}

/// A session of an Agent whose Task in `project` `person` started.
async fn agent_of(
    kernel: &Arc<Kernel>,
    owner: PersonId,
    project: ProjectId,
    notes: &Notes,
    person: PersonId,
) -> Socket {
    let task = Uuid::now_v7();
    notes.started.lock().unwrap().insert(task, person);
    let ask = json!({ "agent": AgentId::new(), "thread": task });
    session_of(kernel, owner, project, ask).await
}

/// A session in `project` with the pass `ask` asks for.
async fn session_of(
    kernel: &Arc<Kernel>,
    owner: PersonId,
    project: ProjectId,
    ask: Value,
) -> Socket {
    let owns = Participant::Person(owner);
    let pass = kernel.call(owns, "notes.pass", Some(project), None, ask);
    let hello = json!({ "type": "hello", "protocol": 1, "token": pass.await.unwrap() });
    connect(serve(kernel, owner).await, hello).await.0
}

/// A Person's own fact waits for a read of who wrote to an Agent's Task
/// that fails for a moment, also where that Task was never read: the Agent
/// hears it then, and is not passed over. Where the read goes on failing,
/// it is told to read anew.
#[tokio::test]
async fn an_agent_hears_its_persons_own_once_who_wrote_is_read() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let (kernel, work, max) = beside_max(root.path(), owner, &notes).await;
    let mark = async |whose: PersonId| {
        let (command, whose) = (Some(CommandId::new()), json!({ "person": whose }));
        let marked = kernel.call(person, "notes.mark", Some(work.id), command, whose);
        marked.await.unwrap();
    };
    mark(owner).await;
    mark(max).await;

    notes.unread.store(true, Ordering::SeqCst);
    let mut maxs = agent_of(&kernel, owner, work.id, &notes, max).await;
    let follow = json!({
        "type": "subscribe", "id": 1, "project": work.id, "after": 0,
        "filter": { "kinds": ["marked"] }
    });
    say(&mut maxs, follow).await;
    let early = tokio::time::timeout(Duration::from_millis(300), next(&mut maxs)).await;
    assert!(early.is_err(), "{early:?}");
    notes.unread.store(false, Ordering::SeqCst);
    assert_eq!(next(&mut maxs).await["ok"]["subscription"], 1);
    let heard = next(&mut maxs).await;
    assert_eq!(heard["event"]["payload"]["person"], json!(max), "{heard}");

    notes.unread.store(true, Ordering::SeqCst);
    mark(max).await;
    let ended = next(&mut maxs).await;
    assert_eq!(ended["type"], "resync", "{ended}");
}

/// A follower that asks how far it passed the log is told so the same
/// whatever of the log it may not hear: another Person's own fact counts
/// as passed, as one its filter does not match (#4865).
#[tokio::test]
async fn a_follower_passes_what_it_may_not_hear_as_what_it_does_not_match() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let (kernel, work, max) = beside_max(root.path(), owner, &notes).await;
    let mark = async |whose: PersonId| {
        let (command, whose) = (Some(CommandId::new()), json!({ "person": whose }));
        let marked = kernel.call(person, "notes.mark", Some(work.id), command, whose);
        marked.await.unwrap();
    };
    let many = async |count: u64| {
        let (command, many) = (Some(CommandId::new()), json!({ "count": count }));
        let wrote = kernel.call(person, "notes.many", Some(work.id), command, many);
        wrote.await.unwrap();
    };
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut owners, _) = connect(serve(&kernel, owner).await, hello).await;
    let follow = json!({
        "type": "subscribe", "id": 1, "project": work.id, "after": 0,
        "filter": { "kinds": ["marked"] }, "passed": true
    });
    say(&mut owners, follow).await;
    assert_eq!(next(&mut owners).await["ok"]["subscription"], 1);
    let caught_up = next(&mut owners).await;
    assert_eq!(caught_up["type"], "passed", "{caught_up}");
    let start = caught_up["at"].as_i64().unwrap();
    let passed = |at: i64| json!({ "type": "passed", "subscription": 1, "at": at });

    // A thousand events on, one of them Max's own: passed, and not heard.
    mark(max).await;
    many(999).await;
    assert_eq!(next(&mut owners).await, passed(start + 1_000));
    // A thousand none of which it may hear: passed alike.
    many(1_000).await;
    assert_eq!(next(&mut owners).await, passed(start + 2_000));
    // Its Person's own is heard.
    mark(owner).await;
    let heard = next(&mut owners).await;
    assert_eq!(heard["event"]["seq"], start + 2_001, "{heard}");
}

#[tokio::test]
async fn an_agent_hears_its_project_no_more_once_its_person_is_taken_out() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let (kernel, work, max) = beside_max(root.path(), owner, &notes).await;
    let mut maxs = agent_of(&kernel, owner, work.id, &notes, max).await;
    let follow = json!({ "type": "subscribe", "id": 1, "project": work.id, "after": 0 });
    say(&mut maxs, follow).await;
    assert_eq!(next(&mut maxs).await["ok"]["subscription"], 1);

    let out = json!({ "person": max });
    let command = Some(CommandId::new());
    let removed = kernel.call(person, "members.remove", None, command, out);
    removed.await.unwrap();
    let ended = loop {
        let frame = next(&mut maxs).await;
        if frame["type"] != "event" {
            break frame;
        }
    };
    assert_eq!(ended["id"], 1, "{ended}");
    assert_eq!(ended["error"]["code"], "forbidden", "{ended}");
}

/// One who wrote in a Task lowers its Agent as much once they are removed
/// as before, also as the machine starts again: its log keeps the role they
/// last had. So no removal raises an Agent, nor takes from it the rights of
/// its own Person (#5369).
#[tokio::test]
async fn one_who_was_removed_lowers_an_agent_as_they_did_before() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let (kernel, work, max) = beside_max(root.path(), owner, &notes).await;
    let command = Some(CommandId::new());
    let out = json!({ "person": max });
    let removed = kernel.call(
        Participant::Person(owner),
        "members.remove",
        None,
        command,
        out,
    );
    removed.await.unwrap();
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let_go(kernel, &data, &[&machine]).await;
    let kernel = Kernel::builder(root.path(), &data, owner)
        .module(notes.clone())
        .module(Desk)
        .starters(notes.clone())
        .machine(&machine)
        .open();
    let kernel = kernel.await.unwrap();

    let mut agent = agent_of(&kernel, owner, work.id, &notes, owner).await;
    let task = *notes.started.lock().unwrap().keys().next().unwrap();
    notes.wrote.lock().unwrap().insert(task, vec![max]);
    for (method, refused) in [
        ("notes.add", Value::Null),
        ("notes.admin", json!("forbidden")),
    ] {
        let call = json!({
            "type": "call", "id": 1, "method": method, "project": work.id,
            "command": CommandId::new(), "params": { "text": "x" }
        });
        say(&mut agent, call).await;
        assert_eq!(next(&mut agent).await["error"]["code"], refused, "{method}");
    }
}

#[async_trait::async_trait]
impl banda_kernel::Starters for Notes {
    fn module(&self) -> &'static str {
        "notes"
    }

    async fn acts_for(
        &self,
        _project: &ModuleProject,
        _agent: AgentId,
        thread: Option<Uuid>,
    ) -> Result<Option<(Uuid, Vec<Option<PersonId>>, bool)>, Error> {
        if self.unread.load(Ordering::SeqCst) {
            return Err(Error::Closed);
        }
        let Some(thread) = thread else {
            return Ok(None);
        };
        let started = self.started.lock().unwrap().get(&thread).copied();
        let wrote = self.wrote.lock().unwrap().get(&thread).cloned();
        let wrote = wrote.into_iter().flatten().map(Some);
        Ok(Some((
            thread,
            [started; 2].into_iter().chain(wrote).collect(),
            false,
        )))
    }
}

/// Answers where a path its caller names is, as the kernel's guard reads
/// it: `reach` as the files module asks before it reads, `machine` as a
/// module of the machine asks.
struct Paths;

#[async_trait::async_trait]
impl Module for Paths {
    fn name(&self) -> &'static str {
        "paths"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        matches!(method, "reach" | "machine").then_some(Right::Read)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        matches!(method, "reach" | "machine").then_some(Kind::Call)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        let asked = params["path"].as_str().unwrap_or_default();
        let reach = match method {
            "machine" => banda_kernel::Reach::of_machine(&call, asked).await?,
            _ => banda_kernel::Reach::of(&call, asked)?,
        };
        Ok(json!(reach.path()))
    }
}

/// P3-6 (#3112): a path outside a Project's folder is the machine's own,
/// named by its admin alone; a member, a viewer and an Agent reach only
/// inside the folder of the Project they call in.
#[tokio::test]
async fn only_an_admin_names_a_path_outside_a_project_s_folder() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(Paths)
            .module(Desk)
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let project = create(&kernel, owner, "Work").await;
    std::fs::write(Path::new(&project.folder).join("notes.md"), "mine").unwrap();
    let_go(kernel, &data, &[&machine]).await;
    // A member and a viewer, as an invitation writes them.
    let (member, viewer) = (PersonId::new(), PersonId::new());
    write_role(&machine, owner, member, json!("member"));
    write_role(&machine, owner, viewer, json!("viewer"));
    let kernel = open().await.unwrap();
    let outside = root.path().join("secret.txt");
    std::fs::write(&outside, "the machine's").unwrap();
    let asks = async |by: PersonId, method: &str, path: &Path| {
        let params = json!({ "path": path });
        (kernel.call(
            Participant::Person(by),
            method,
            Some(project.id),
            None,
            params,
        ))
        .await
    };
    let reach = async |by: PersonId, path: &Path| asks(by, "paths.reach", path).await;

    for path in [outside.as_path(), Path::new("../secret.txt")] {
        reach(owner, path)
            .await
            .expect("its admin names the machine's own");
    }
    asks(owner, "paths.machine", &outside)
        .await
        .expect("its admin names a path to a module of the machine");
    for person in [member, viewer] {
        let refused = asks(person, "paths.machine", &outside).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
        assert!(refused.message.contains("Only an admin of this machine"));
        for path in [outside.as_path(), Path::new("../secret.txt")] {
            let refused = reach(person, path).await.unwrap_err();
            assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
            assert!(
                refused
                    .message
                    .contains("Only an admin of this machine names a path outside"),
                "{refused:?}"
            );
        }
        let inside = reach(person, Path::new("notes.md")).await.unwrap();
        let file = dunce::canonicalize(Path::new(&project.folder).join("notes.md")).unwrap();
        assert_eq!(inside, json!(file), "inside the Project's folder");
    }
}

/// One who only reads reaches a Project's files, `.env` among them, and
/// none inside a `.git` folder of it, the repository's own, however the
/// path leads there (#3418; Roma, 2026-12-17). A member reaches them.
#[tokio::test]
async fn one_who_only_reads_opens_nothing_of_a_repositorys_own_folder() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(Paths)
            .module(Desk)
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let project = create(&kernel, owner, "Work").await;
    let folder = Path::new(&project.folder);
    for file in [".env", ".git/config", "sub/.git/config", "notes.md"] {
        std::fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
        std::fs::write(folder.join(file), "x").unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(".git/config", folder.join("config")).unwrap();
    let_go(kernel, &data, &[&machine]).await;
    let (member, viewer) = (PersonId::new(), PersonId::new());
    write_role(&machine, owner, member, json!("member"));
    write_role(&machine, owner, viewer, json!("viewer"));
    let kernel = open().await.unwrap();
    let reach = async |by: PersonId, path: &str| {
        let params = json!({ "path": path });
        (kernel.call(
            Participant::Person(by),
            "paths.reach",
            Some(project.id),
            None,
            params,
        ))
        .await
    };
    let mut gits = vec![
        ".git",
        ".git/config",
        "sub/.git/config",
        "sub/../.git/config",
    ];
    if cfg!(unix) {
        gits.push("config");
    }
    for path in [".env", "notes.md"] {
        reach(viewer, path)
            .await
            .expect("one who only reads reads the Project's files");
    }
    for path in &gits {
        let refused = reach(viewer, path).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{path}: {refused:?}");
        assert!(refused.message.contains("repository's own"), "{refused:?}");
    }
    for path in &gits {
        reach(member, path)
            .await
            .expect("a member reaches the repository's own files");
    }
}

/// A kernel call's future stays small enough for Windows' test threads: at
/// 6,056 bytes their stack overflowed (#3302). The kernel's own methods,
/// `projects.*`, are boxed where `Kernel::call` sends them, so their growth
/// stays out of it; a branch that grows it past this is boxed the same way.
#[tokio::test]
async fn a_kernel_calls_future_fits_the_stack_of_windows() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let call = kernel.call(
        Participant::Person(owner),
        "projects.list",
        None,
        None,
        Value::Null,
    );
    let size = std::mem::size_of_val(&call);
    assert!(size <= 6_000, "a call's future holds {size} bytes");
}

/// What [`ModuleProject::known`] says of a Person, and whether it names what
/// removed them.
type Known = Option<(bool, bool, bool)>;

/// Asks who each of `of` is as its scope opens: a Project, or the machine.
#[derive(Clone)]
struct Knows {
    scope: Scope,
    of: Vec<PersonId>,
    said: Arc<Mutex<Vec<Known>>>,
}

#[async_trait::async_trait]
impl Module for Knows {
    fn name(&self) -> &'static str {
        match self.scope {
            Scope::Machine => "greets",
            Scope::Project => "knows",
        }
    }

    fn scope(&self) -> Scope {
        self.scope
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<Right> {
        None
    }

    fn kind(&self, _: &str) -> Option<Kind> {
        None
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        let known = |person: &PersonId| {
            let (owner, member, anew) = project.known(*person)?;
            Some((owner, member, anew.is_some()))
        };
        *self.said.lock().unwrap() = self.of.iter().map(known).collect();
        Ok(())
    }

    async fn call(&self, _: Call, method: &str, _: Value) -> Result<Value, Refusal> {
        unreachable!("{method}")
    }
}

/// The names the engine hands over as it starts are the owner's as each
/// module opens, the machine's too, with no door yet (#5272): the network's
/// own, whoever had it here before, and theirs on another machine; not one
/// a member had.
#[tokio::test]
async fn a_module_that_opens_knows_the_owner_by_the_names_the_engine_starts_with() {
    let root = tempfile::tempdir().unwrap();
    let (owner, network, there, left) = (
        PersonId::new(),
        PersonId::new(),
        PersonId::new(),
        PersonId::new(),
    );
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let knows = |scope| Knows {
        scope,
        of: vec![owner, network, there, left],
        said: Default::default(),
    };
    let each = [knows(Scope::Machine), knows(Scope::Project)];
    let open = |names: Vec<PersonId>| {
        Kernel::builder(root.path(), &data, owner)
            .module(each[0].clone())
            .module(each[1].clone())
            .machine(&machine)
            .also_named(names)
            .open()
    };
    let kernel = open(Vec::new()).await.unwrap();
    create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[&machine]).await;
    for person in [network, left] {
        write_role(&machine, owner, person, json!("member"));
        write_role(&machine, owner, person, json!(null));
    }
    let said = || [0, 1].map(|at| std::mem::take(&mut *each[at].said.lock().unwrap()));
    let (owners, none_now) = (Some((true, true, false)), Some((false, false, true)));
    let kernel = open(Vec::new()).await.unwrap();
    let alone = [owners, none_now, None, none_now].to_vec();
    assert_eq!(said(), [alone.clone(), alone]);
    let_go(kernel, &data, &[&machine]).await;
    let _kernel = open(vec![network, there, left]).await.unwrap();
    let named = [owners, owners, owners, none_now].to_vec();
    assert_eq!(said(), [named.clone(), named]);
}
