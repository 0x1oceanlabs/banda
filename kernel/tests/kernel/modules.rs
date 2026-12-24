use super::*;

#[tokio::test]
async fn a_module_whose_tables_do_not_come_up_to_date_is_turned_off_in_that_project_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (root, data) = (dir.path().join("root"), dir.path().join("root/.data"));
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let open = |tally: &Tally| {
        Kernel::builder(&root, &data, owner)
            .module(Notes::default())
            .module(tally.clone())
            .open()
    };
    let ask = |kernel: Arc<Kernel>, method: &'static str, project: ProjectId, id: CommandId| async move {
        let command = method.ends_with("mark").then_some(id);
        kernel
            .call(person, method, Some(project), command, Value::Null)
            .await
    };
    let any = CommandId::new;

    let first = Tally::with(&[Tally::MARKS]);
    let kernel = open(&first).await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    ask(kernel.clone(), "tally.mark", work.id, any())
        .await
        .unwrap();
    eventually(|| async { first.rang.load(Ordering::SeqCst) == 1 }).await;
    let_go(kernel, &data, &[]).await;

    // A step that fails turns the module off where it failed: the Project
    // opens, its other modules go on, and each of its methods says why.
    let broken = Tally::with(&[
        Tally::MARKS,
        "ALTER TABLE tally_markz ADD COLUMN at INTEGER",
    ]);
    let kernel = open(&broken).await.unwrap();
    assert_eq!(kernel.projects().await.len(), 1, "the Project opened");
    add(&kernel, person, &work, "kept").await.unwrap();
    assert!(broken.opened.lock().unwrap().is_empty(), "told of nothing");
    let read = ask(kernel.clone(), "tally.count", work.id, any()).await;
    let refusal = read.unwrap_err();
    assert_eq!(refusal.code, Code::AppUnavailable);
    assert!(
        refusal
            .message
            .starts_with("tally is turned off in this Project. Step 2 of its tables failed:"),
        "{}",
        refusal.message
    );
    let again = any();
    let marked = ask(kernel.clone(), "tally.mark", work.id, again).await;
    assert_eq!(marked.unwrap_err().code, Code::AppUnavailable);
    let watched = kernel.stream(person, "tally.watch", Some(work.id), Value::Null);
    assert_eq!(watched.await.unwrap_err().code, Code::AppUnavailable);
    // A Project made meanwhile has it off too: its steps fail there alike.
    let other = create(&kernel, owner, "Other").await;
    let there = ask(kernel.clone(), "tally.count", other.id, any()).await;
    assert_eq!(there.unwrap_err().code, Code::AppUnavailable);
    let_go(kernel, &data, &[]).await;

    // The step that failed left nothing, so it may be put right: the
    // module runs again with what it kept, and a command refused while it
    // was off runs under the same ID.
    let fixed: &[&str] = &[
        Tally::MARKS,
        "ALTER TABLE tally_marks ADD COLUMN at INTEGER",
    ];
    let mended = Tally::with(fixed);
    let kernel = open(&mended).await.unwrap();
    assert_eq!(mended.opened.lock().unwrap().len(), 2);
    ask(kernel.clone(), "tally.mark", work.id, again)
        .await
        .unwrap();
    let count = ask(kernel.clone(), "tally.count", work.id, any()).await;
    assert_eq!(count.unwrap(), json!(2));
    let_go(kernel, &data, &[]).await;

    // Data a newer one wrote turns an older one off, and is not touched.
    let kernel = open(&first).await.unwrap();
    let older = ask(kernel.clone(), "tally.count", work.id, any()).await;
    let refusal = older.unwrap_err();
    assert_eq!(refusal.code, Code::AppUnavailable);
    assert!(
        refusal.message.contains("newer tally"),
        "{}",
        refusal.message
    );
    add(&kernel, person, &work, "still").await.unwrap();
    let_go(kernel, &data, &[]).await;
    let kernel = open(&mended).await.unwrap();
    let count = ask(kernel.clone(), "tally.count", work.id, any()).await;
    assert_eq!(count.unwrap(), json!(2));
}

#[tokio::test]
async fn an_effect_of_a_module_turned_off_waits_until_it_runs_again() {
    let dir = tempfile::tempdir().unwrap();
    let (root, data) = (dir.path().join("root"), dir.path().join("root/.data"));
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let open = |tally: &Tally| {
        Kernel::builder(&root, &data, owner)
            .module(tally.clone())
            .open()
    };
    // Its effect is queued as the engine stops: the writer keeps it, and
    // no run began.
    let first = Tally::with(&[Tally::MARKS]);
    let kernel = open(&first).await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[]).await;
    let sql = sqlite(&data, &work);
    sql.execute(
        "INSERT INTO kernel_outbox (module, kind, key, payload, state, next_at, created_at, runner)
         VALUES ('tally', 'ring', 'bell', 'null', 'pending', 0, 0, 'engine')",
        [],
    )
    .unwrap();
    drop(sql);

    let broken = Tally::with(&[Tally::MARKS, "CREATE TABLE other_marks (id INTEGER)"]);
    let kernel = open(&broken).await.unwrap();
    let refused = kernel.call(person, "tally.count", Some(work.id), None, Value::Null);
    assert_eq!(refused.await.unwrap_err().code, Code::AppUnavailable);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(broken.rang.load(Ordering::SeqCst), 0);
    let_go(kernel, &data, &[]).await;

    let kernel = open(&first).await.unwrap();
    eventually(|| async { first.rang.load(Ordering::SeqCst) == 1 }).await;
    drop(kernel);
}

#[tokio::test]
async fn the_engine_does_not_start_with_a_module_of_the_machine_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let tally = Tally {
        scope: Scope::Machine,
        ..Tally::with(&["CREATE TABLE tally_marks (id INTEGER PRIMARY KEY"])
    };
    let opened = Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
        .module(tally)
        .machine(dir.path().join("state").join("machine"))
        .open()
        .await;
    let Err(Error::Refused(refusal)) = opened else {
        panic!("it opened");
    };
    assert_eq!(refusal.code, Code::Conflict);
    assert!(
        refusal
            .message
            .starts_with("tally did not start. Step 1 of its tables failed:"),
        "{}",
        refusal.message
    );
}

/// A module is added to the running engine, put in the place of itself
/// and taken away, as an App installed from a folder is (ADR 0126,
/// decision 5).
#[tokio::test]
async fn a_module_is_added_to_the_running_engine_replaced_and_taken_away() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let registry = Registry::new();
    let kernel = Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
        .module(Notes::default())
        .module(Desk)
        .machine(dir.path().join("state").join("machine"))
        .registry(registry.clone())
        .open()
        .await
        .unwrap();
    let work = create(&kernel, owner, "Work").await;
    let app = |version: &str| App {
        id: "tally".to_owned(),
        version: version.to_owned(),
        api: 1,
    };
    let call = |method: &'static str, project: &ProjectSummary| {
        let command = method.ends_with("mark").then(CommandId::new);
        kernel.call(person, method, Some(project.id), command, Value::Null)
    };
    let no_method = call("tally.count", &work).await.unwrap_err();
    assert_eq!(no_method.code, Code::Invalid);

    // Added, every open Project takes it at once, and a Project made after.
    let first = Tally::with(&[Tally::MARKS]);
    let off = registry.add(first.clone(), app("0.1.0")).await.unwrap();
    assert_eq!(off, []);
    assert_eq!(first.opened.lock().unwrap().as_slice(), [work.id]);
    call("tally.mark", &work).await.unwrap();
    assert_eq!(call("tally.count", &work).await.unwrap(), json!(1));
    eventually(|| async { first.rang.load(Ordering::SeqCst) == 1 }).await;
    assert_eq!(kernel.apps(), [app("0.1.0")]);
    assert!(kernel.modules().contains(&"tally"));
    let home = create(&kernel, owner, "Home").await;
    assert_eq!(call("tally.count", &home).await.unwrap(), json!(0));

    // Put in its own place with a step that fails, it is turned off where
    // the step failed, and the rest go on.
    let broken = Tally::with(&[
        Tally::MARKS,
        "ALTER TABLE tally_markz ADD COLUMN at INTEGER",
    ]);
    let off = registry.add(broken, app("0.2.0")).await.unwrap();
    let projects: Vec<_> = off.iter().map(|off| off.project).collect();
    assert_eq!(projects.len(), 2);
    assert!(projects.contains(&work.id) && projects.contains(&home.id));
    assert!(
        off[0].why.starts_with("Step 2 of its tables failed"),
        "{off:?}"
    );
    let refused = call("tally.count", &work).await.unwrap_err();
    assert_eq!(refused.code, Code::AppUnavailable);
    add(&kernel, person, &work, "kept").await.unwrap();
    // Put right, it runs again with what it kept, and the list says its
    // version.
    let mended = Tally::with(&[
        Tally::MARKS,
        "ALTER TABLE tally_marks ADD COLUMN at INTEGER",
    ]);
    let off = registry.add(mended.clone(), app("0.3.0")).await.unwrap();
    assert_eq!(off, Vec::<TurnedOff>::new());
    assert_eq!(call("tally.count", &work).await.unwrap(), json!(1));
    assert_eq!(kernel.apps(), [app("0.3.0")]);

    // A module the engine was built with keeps its name, and the machine's
    // scope takes none while it runs.
    let taken = registry.add(
        Notes::default(),
        App {
            id: "notes".to_owned(),
            ..app("1")
        },
    );
    assert_eq!(taken.await.unwrap_err().code, Code::Conflict);
    let of_machine = Tally {
        scope: Scope::Machine,
        ..Tally::with(&[])
    };
    let refused = registry.add(of_machine, app("1")).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid);

    // Taken away, it has no method; what it kept stays, for the next one.
    registry.remove("tally").await.unwrap();
    assert_eq!(
        call("tally.count", &work).await.unwrap_err().code,
        Code::Invalid
    );
    assert_eq!(kernel.apps(), []);
    assert_eq!(
        registry.remove("tally").await.unwrap_err().code,
        Code::NotFound
    );
    assert_eq!(
        registry.remove("notes").await.unwrap_err().code,
        Code::NotFound
    );
    registry.add(mended, app("0.3.0")).await.unwrap();
    assert_eq!(call("tally.count", &work).await.unwrap(), json!(1));
}

/// A module the engine names as added as it starts, an App installed
/// before, is replaced and taken away while it runs as one added then.
#[tokio::test]
async fn a_module_the_engine_started_with_as_added_is_replaced_while_it_runs() {
    let dir = tempfile::tempdir().unwrap();
    let (root, data) = (dir.path().join("root"), dir.path().join("data"));
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let app = |version: &str| App {
        id: "tally".to_owned(),
        version: version.to_owned(),
        api: 1,
    };
    let registry = Registry::new();
    let kernel = Kernel::builder(&root, &data, owner)
        .module(Notes::default())
        .added(Tally::with(&[Tally::MARKS]), app("0.1.0"))
        .registry(registry.clone())
        .open()
        .await
        .unwrap();
    assert_eq!(kernel.apps(), [app("0.1.0")]);
    let work = create(&kernel, owner, "Work").await;
    let mark = Some(CommandId::new());
    let marked = kernel.call(person, "tally.mark", Some(work.id), mark, Value::Null);
    marked.await.unwrap();

    let next: &[&str] = &[
        Tally::MARKS,
        "ALTER TABLE tally_marks ADD COLUMN at INTEGER",
    ];
    let off = registry.add(Tally::with(next), app("0.2.0")).await.unwrap();
    assert_eq!(off, []);
    assert_eq!(kernel.apps(), [app("0.2.0")]);
    let count = kernel.call(person, "tally.count", Some(work.id), None, Value::Null);
    assert_eq!(count.await.unwrap(), json!(1));
    registry.remove("tally").await.unwrap();
    assert_eq!(kernel.apps(), []);
    drop(kernel);

    // The machine's scope takes none it could not add while it runs.
    let of_machine = Tally {
        scope: Scope::Machine,
        ..Tally::with(&[])
    };
    let refused = Kernel::builder(
        dir.path().join("other"),
        dir.path().join("other/data"),
        owner,
    )
    .added(of_machine, app("1"))
    .machine(dir.path().join("state").join("machine"))
    .open()
    .await;
    assert!(matches!(refused, Err(Error::Refused(refusal)) if refusal.code == Code::Invalid));
}

/// An App's export reads what it keeps as lines (ADR 0085, decision 10):
/// every row of a long table, a page at a time by its key; bytes in
/// base64; a full-text index by its CREATE alone; and `done` last.
#[tokio::test]
async fn an_export_is_every_row_as_a_line_and_says_when_it_is_whole() {
    let dir = tempfile::tempdir().unwrap();
    let (root, data) = (dir.path().join("root"), dir.path().join("root/.data"));
    let owner = PersonId::new();
    let steps: &[&str] = &[
        Tally::MARKS,
        "CREATE TABLE tally_bytes (kept BLOB)",
        "CREATE VIRTUAL TABLE tally_search USING fts5(text)",
    ];
    // A registry is its kernel's: each start has its own.
    let open = |registry: &Registry| {
        Kernel::builder(&root, &data, owner)
            .module(Tally::with(steps))
            .registry(registry.clone())
            .open()
    };
    let kernel = open(&Registry::new()).await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[]).await;
    // Written beside the engine, as its tables would hold them: more marks
    // than a page, with some gone from the middle.
    let sql = sqlite(&data, &work);
    sql.execute_batch(
        "WITH RECURSIVE n(id) AS (SELECT 1 UNION ALL SELECT id + 1 FROM n WHERE id < 1203)
         INSERT INTO tally_marks (id) SELECT id FROM n;
         DELETE FROM tally_marks WHERE id IN (2, 500, 501);
         INSERT INTO tally_bytes (kept) VALUES (x'000102');
         INSERT INTO tally_search (text) VALUES ('a found note');",
    )
    .unwrap();
    drop(sql);

    let registry = Registry::new();
    let kernel = open(&registry).await.unwrap();
    let mut pieces = registry.export(work.id, "tally").await.unwrap();
    let mut files: Vec<(String, Vec<Value>)> = Vec::new();
    let mut done = Value::Null;
    while let Some(piece) = pieces.recv().await {
        if let Some(counts) = piece.get("done") {
            done = counts.clone();
            continue;
        }
        let (file, lines) = (
            piece["file"].as_str().unwrap(),
            piece["lines"].as_array().unwrap(),
        );
        match files.last_mut() {
            Some((last, kept)) if last == file => kept.extend(lines.iter().cloned()),
            _ => files.push((file.to_owned(), lines.clone())),
        }
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| &**file).collect();
    assert_eq!(
        names,
        ["app.json", "tally_bytes.ndjson", "tally_marks.ndjson"]
    );
    let head = &files[0].1[0];
    assert_eq!((&head["id"], &head["ledger"]), (&json!("tally"), &json!(3)));
    let tables: Vec<&str> = (head["tables"].as_array().unwrap().iter())
        .map(|table| table["name"].as_str().unwrap())
        .collect();
    assert_eq!(tables, ["tally_bytes", "tally_marks", "tally_search"]);
    let index = head["tables"][2]["create"].as_str().unwrap();
    assert!(
        index.starts_with("CREATE VIRTUAL TABLE tally_search"),
        "{index}"
    );
    assert_eq!(files[1].1, [json!({ "kept": { "$base64": "AAEC" } })]);
    let marks: Vec<i64> = (files[2].1.iter())
        .map(|mark| mark["id"].as_i64().unwrap())
        .collect();
    let kept: Vec<i64> = (1..=1203)
        .filter(|id| ![2, 500, 501].contains(id))
        .collect();
    assert_eq!(marks, kept);
    let whole = json!({ "app.json": 1, "tally_bytes.ndjson": 1, "tally_marks.ndjson": 1200 });
    assert_eq!(done, whole);

    // A name that is no App's exports nothing.
    for name in ["kernel", "sqlite", "My App"] {
        let refused = registry.export(work.id, name).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{name}");
    }
    // Nor does a slip of one's name, which would read as an empty export
    // that is whole (#5400).
    let refused = registry.export(work.id, "taly").await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound, "{refused:?}");
    let_go(kernel, &data, &[]).await;

    // An App that runs no more still exports what it left.
    let registry = Registry::new();
    let bare = Kernel::builder(&root, &data, owner).registry(registry.clone());
    let kernel = bare.open().await.unwrap();
    let mut pieces = registry.export(work.id, "tally").await.unwrap();
    let head = pieces.recv().await.unwrap();
    assert_eq!(head["lines"][0]["ledger"], json!(3));
    drop(kernel);
}
