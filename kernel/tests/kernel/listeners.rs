use super::*;

#[tokio::test]
async fn an_effect_waits_until_the_modules_reacting_to_the_log_have_reacted() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = hears.projects.lock().unwrap()[0].clone();
    let short = Duration::from_millis(50);
    // Nothing reacts: nothing to wait for.
    assert!(module.reacted(short).await);

    let filter = EventFilter {
        module: Some("notes".into()),
        kinds: Some(vec!["added".into()]),
        ..EventFilter::default()
    };
    let mut heard = module.listen("notes", filter).await.unwrap();
    let person = Participant::Person(owner);
    add(&kernel, person, &project, "one").await.unwrap();
    assert!(!module.reacted(short).await, "it has not heard the note");
    let event = heard.next().await.unwrap().unwrap();
    assert_eq!(event.kind, "added");
    assert!(!module.reacted(short).await, "it has not handled the note");
    // Asking for the next, it has handled the one before.
    let next = tokio::spawn(async move { heard.next().await });
    assert!(module.reacted(Duration::from_secs(5)).await);
    // Gone, it reacts no more.
    next.abort();
    let _ = next.await;
    add(&kernel, person, &project, "two").await.unwrap();
    assert!(module.reacted(short).await);
}

/// What `event` says was written, copied into `hears_copies` in the
/// transaction that acks it: a reaction in the scope of the log it hears.
async fn copy(heard: &mut Listener, event: &Event) -> Result<(), Error> {
    heard
        .react(event.clone(), |tx, event| {
            keep_copy(tx, &copied_text(event))
        })
        .await
        .map(drop)
}

/// Keeps `text` in `hears_copies`, in the transaction it is given.
fn keep_copy(tx: &mut Tx<'_>, text: &str) -> Result<(), Error> {
    tx.sql()
        .execute("INSERT INTO hears_copies (text) VALUES (?1)", [text])?;
    Ok(())
}

/// A note's text, or a pane's kind.
fn copied_text(event: &Event) -> String {
    let text = (event.payload.get("text")).or(event.payload.get("kind"));
    text.and_then(Value::as_str).unwrap_or_default().to_owned()
}

async fn copies(module: &ModuleProject) -> Vec<String> {
    module.read(|sql| Ok(copied(sql)?)).await.unwrap()
}

/// The texts in `hears_copies`, as they were kept.
fn copied(sql: &rusqlite::Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement = sql.prepare("SELECT text FROM hears_copies ORDER BY rowid")?;
    let texts = statement.query_map([], |row| row.get(0))?;
    texts.collect()
}

/// The one Project `hears` was opened in, once the kernel has opened it.
async fn opened_in(hears: &Hears) -> ModuleProject {
    eventually(|| async { !hears.projects.lock().unwrap().is_empty() }).await;
    hears.projects.lock().unwrap()[0].clone()
}

/// An error after a partial change rolls the whole reaction back. A
/// refusal from the module (even a conflict) isn't a duplicate ack.
#[tokio::test]
async fn a_refused_reaction_ends_its_listener_without_passing_the_fact() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let hears = Hears::default();
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(Notes::default())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let listen = || module.listen("copies", module.hears("copies").unwrap());
    let mut heard = listen().await.unwrap();
    for text in ["one", "two"] {
        add(&kernel, Participant::Person(owner), &project, text)
            .await
            .unwrap();
    }
    let one = heard.next().await.unwrap().unwrap();
    let failed = heard
        .react(one.clone(), |tx, _| {
            keep_copy(tx, "rolled back")?;
            Err(Refusal::conflict("the change was refused").into())
        })
        .await;
    assert!(refused(failed, Code::Conflict));
    assert!(heard.next().await.unwrap().is_none());
    assert!(matches!(
        heard.ack_through(one.seq).await,
        Err(Error::Closed)
    ));
    assert!(copies(&module).await.is_empty());

    let mut resumed = listen().await.unwrap();
    for text in ["one", "two"] {
        let event = resumed.next().await.unwrap().unwrap();
        assert_eq!(copied_text(&event), text);
        copy(&mut resumed, &event).await.unwrap();
    }
    assert_eq!(copies(&module).await, ["one", "two"]);
}

/// Failed local reads stay outside the writer and retry, even once the
/// delay has reached its cap. No wall-clock waits are needed here.
#[tokio::test]
async fn a_listener_retries_preparation_with_a_bounded_delay() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let hears = Hears::default();
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(Notes::default())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let mut heard = module
        .listen("copies", module.hears("copies").unwrap())
        .await
        .unwrap();
    add(&kernel, Participant::Person(owner), &project, "one")
        .await
        .unwrap();
    let one = heard.next().await.unwrap().unwrap();

    tokio::time::pause();
    let delays = [1, 2, 4, 8, 16, 30, 30];
    let calls = std::cell::Cell::new(0);
    let mut read = Box::pin(heard.prepare(|_| {
        calls.set(calls.get() + 1);
        std::future::ready(if calls.get() <= delays.len() {
            Err(std::io::Error::other("cannot read the ID").into())
        } else {
            Ok("id")
        })
    }));
    for (n, seconds) in delays.into_iter().enumerate() {
        assert!(futures::poll!(&mut read).is_pending());
        assert_eq!(calls.get(), n + 1);
        tokio::time::advance(Duration::from_secs(seconds) - Duration::from_millis(10)).await;
        assert!(futures::poll!(&mut read).is_pending());
        assert_eq!(calls.get(), n + 1);
        tokio::time::advance(Duration::from_millis(20)).await;
    }
    assert!(matches!(
        futures::poll!(&mut read),
        std::task::Poll::Ready(Ok("id"))
    ));
    drop(read);
    tokio::time::resume();
    copy(&mut heard, &one).await.unwrap();
    assert_eq!(copies(&module).await, ["one"]);
}

/// Retrying keeps the log's gate without keeping the Project open.
/// Cancelling a retry also cannot make the next event cover this one.
#[tokio::test]
async fn a_listener_waits_for_its_failed_write_but_lets_the_project_close() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let owner = PersonId::new();
    let hears = Hears::default();
    let kernel = Kernel::builder(root.path(), data.clone(), owner)
        .module(Notes::default())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let listen = || module.listen("copies", module.hears("copies").unwrap());
    let mut heard = listen().await.unwrap();
    add(&kernel, Participant::Person(owner), &project, "one")
        .await
        .unwrap();
    let one = heard.next().await.unwrap().unwrap();
    let failed = Arc::new(tokio::sync::Notify::new());
    let fail = {
        let failed = failed.clone();
        move |tx: &mut Tx<'_>, _: &Event| {
            keep_copy(tx, "rolled back")?;
            failed.notify_one();
            Err(std::io::Error::other("no space").into())
        }
    };
    let mut write = Box::pin(heard.react(one.clone(), fail.clone()));
    tokio::select! {
        _ = &mut write => panic!("a failed write must retry"),
        _ = failed.notified() => {}
    }
    assert!(!module.reacted(Duration::from_millis(50)).await);
    add(&kernel, Participant::Person(owner), &project, "two")
        .await
        .unwrap();
    drop(write);
    assert!(heard.next().await.unwrap().is_none());
    assert!(module.reacted(Duration::from_secs(5)).await);

    let mut resumed = listen().await.unwrap();
    let event = resumed.next().await.unwrap().unwrap();
    assert_eq!(event.id, one.id);
    let work = tokio::spawn(async move { resumed.react(event, fail).await });
    failed.notified().await;
    hears.projects.lock().unwrap().clear();
    drop(module);
    let_go(kernel, &data, &[]).await;
    assert!(matches!(work.await.unwrap(), Err(Error::Closed)));
    assert!(copied(&sqlite(&data, &project)).unwrap().is_empty());
}

/// A listener resumes from its cursor, not the log's head: a fact
/// committed before a crash, or while it was gone, it reacts to once
/// after the restart, and a fact acked already is refused with the
/// change it came with (ADR 0082, A5).
#[tokio::test]
async fn a_listener_resumes_from_its_cursor_and_reacts_once_across_a_crash() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    let start = |hears: &Hears| {
        Kernel::builder(root.path(), data.clone(), owner)
            .module(notes.clone())
            .module(hears.clone())
            .open()
    };
    let filter = EventFilter {
        module: Some("notes".into()),
        kinds: Some(vec!["added".into()]),
        ..EventFilter::default()
    };
    let hears = Hears::default();
    let kernel = start(&hears).await.unwrap();
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, person, &project, "history").await.unwrap();

    // New, it hears from the head on.
    let module = opened_in(&hears).await;
    let mut heard = module.listen("copies", filter.clone()).await.unwrap();
    add(&kernel, person, &project, "one").await.unwrap();
    let one = heard.next().await.unwrap().unwrap();
    copy(&mut heard, &one).await.unwrap();
    let again = copy(&mut heard, &one).await;
    assert!(matches!(again, Err(Error::Refused(refused)) if refused.code == Code::Conflict));
    assert_eq!(copies(&module).await, ["one"]);

    // Heard, and the engine gone before its reaction was kept.
    add(&kernel, person, &project, "two").await.unwrap();
    let two = heard.next().await.unwrap().unwrap();
    assert_eq!(copied_text(&two), "two");
    drop((heard, module));
    hears.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[]).await;
    // Written while nothing listened.
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    add(&kernel, person, &project, "three").await.unwrap();
    let_go(kernel, &data, &[]).await;

    // Back, it reacts to each once, then hears only what is new.
    for text in ["four", "five"] {
        let hears = Hears::default();
        let kernel = start(&hears).await.unwrap();
        let module = opened_in(&hears).await;
        let mut heard = module.listen("copies", filter.clone()).await.unwrap();
        // Recovery can inspect old facts before draining the queue.
        // Only a fact past the saved cursor can still be waiting.
        assert!(!heard.late(&one));
        assert_eq!(heard.late(&two), text == "four");
        add(&kernel, person, &project, text).await.unwrap();
        loop {
            let event = heard.next().await.unwrap().unwrap();
            assert_eq!(heard.late(&event), copied_text(&event) != text);
            copy(&mut heard, &event).await.unwrap();
            if copied_text(&event) == text {
                break;
            }
        }
        drop((heard, module));
        hears.projects.lock().unwrap().clear();
        let_go(kernel, &data, &[]).await;
    }
    let texts = copied(&sqlite(&data, &project)).unwrap();
    assert_eq!(texts, ["one", "two", "three", "four", "five"]);
}

/// A listener new to the kernel begins where its module's own cursor
/// stood before the kernel kept one, never past the log's head; once the
/// kernel keeps it, that cursor no longer counts (ADR 0082, A5).
#[tokio::test]
async fn a_listener_begins_once_where_its_modules_own_cursor_stood() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let filter = EventFilter {
        module: Some("notes".into()),
        kinds: Some(vec!["added".into()]),
        ..EventFilter::default()
    };
    let one = add(&kernel, person, &project, "one").await.unwrap();
    add(&kernel, person, &project, "two").await.unwrap();
    let carried = one["seq"].as_i64();
    let mut heard = (module.listen_from("carried", filter.clone(), carried).await).unwrap();
    let two = heard.next().await.unwrap().unwrap();
    assert_eq!(copied_text(&two), "two");
    heard.ack_through(two.seq).await.unwrap();
    drop(heard);
    // Its own cursor counts no more; one past the head begins there.
    add(&kernel, person, &project, "three").await.unwrap();
    let mut heard = module.listen_from("carried", filter.clone(), carried).await;
    let three = heard.as_mut().unwrap().next().await.unwrap().unwrap();
    assert_eq!(copied_text(&three), "three");
    let mut heard = module.listen_from("ahead", filter, Some(i64::MAX)).await;
    add(&kernel, person, &project, "four").await.unwrap();
    let four = heard.as_mut().unwrap().next().await.unwrap().unwrap();
    assert_eq!(copied_text(&four), "four");
}

/// A module hears another's facts only through a listener its manifest
/// declares, and no more of them than it declares; its own it hears as it
/// likes (ADR 0082, decision 2).
#[tokio::test]
async fn a_module_hears_another_only_as_its_manifest_declares() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let of = |module: &str, kinds: Option<&[&str]>| EventFilter {
        module: Some(module.into()),
        subject: None,
        kinds: kinds.map(|kinds| kinds.iter().map(|&kind| kind.to_owned()).collect()),
    };

    // What its manifest declares for a listener is its filter.
    let declared = module.hears("added").unwrap();
    assert_eq!(declared, of("notes", Some(&["added"])));
    assert!(module.listen("added", declared).await.is_ok());
    assert_eq!(
        module.hears("undeclared").unwrap_err().code,
        Code::Forbidden
    );

    // A listener it does not declare, another part than it declares, more
    // kinds than it declares, and no part at all are refused.
    let undeclared = module.listen("undeclared", of("notes", None)).await;
    assert!(refused(undeclared, Code::Forbidden));
    let another = module.listen("panes", of("notes", None)).await;
    assert!(refused(another, Code::Forbidden));
    let more = module
        .listen("added", of("notes", Some(&["added", "lost"])))
        .await;
    assert!(refused(more, Code::Forbidden));
    let every = module.listen("added", of("notes", None)).await;
    assert!(refused(every, Code::Forbidden));
    let unnamed = module.listen("added", EventFilter::default()).await;
    assert!(refused(unnamed, Code::Invalid));

    // The machine's log is heard by the same rule, with a machine or none.
    let machine = module.listen_to_machine("undeclared", of("desk", Some(&["opened"])));
    assert!(refused(machine.await, Code::Forbidden));

    // Its own facts it hears with no word in its manifest.
    assert!(module.listen("own", of("hears", None)).await.is_ok());
}

/// One name is one listener of a log while it listens, and it acks only
/// what it has heard, in its reaction's transaction (ADR 0082, A5).
#[tokio::test]
async fn one_name_is_one_listener_and_it_acks_only_what_it_heard() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let filter = EventFilter {
        module: Some("notes".into()),
        kinds: Some(vec!["added".into()]),
        ..EventFilter::default()
    };
    let mut heard = module.listen("copies", filter.clone()).await.unwrap();
    let twice = module.listen("copies", filter.clone()).await;
    assert!(refused(twice, Code::Conflict), "one name, one listener");

    add(&kernel, person, &project, "one").await.unwrap();
    add(&kernel, person, &project, "two").await.unwrap();
    let one = heard.next().await.unwrap().unwrap();
    let two = Event {
        seq: one.seq + 1,
        ..one.clone()
    };
    assert!(refused(heard.ack_through(two.seq).await, Code::Invalid));
    let unheard = copy(&mut heard, &two).await;
    assert!(refused(unheard, Code::Invalid), "it has not heard two");
    let own = heard.once(&one, |tx| keep_copy(tx, "one")).await;
    assert!(
        refused(own, Code::Invalid),
        "it acks in its own transaction"
    );
    copy(&mut heard, &one).await.unwrap();

    // Gone, its name is free again, and it hears on from its cursor.
    drop(heard);
    let mut heard = module.listen("copies", filter).await.unwrap();
    assert_eq!(copied_text(&heard.next().await.unwrap().unwrap()), "two");
    assert_eq!(copies(&module).await, ["one"]);
}

/// A listener begun behind the log's head, where nothing is for it, has
/// handled the log once it reads it: an effect does not wait on it until
/// the next event (ADR 0082, A5).
#[tokio::test]
async fn a_listener_begun_behind_the_head_has_handled_what_it_does_not_hear() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let one = add(&kernel, person, &project, "one").await.unwrap();
    add(&kernel, person, &project, "two").await.unwrap();
    let nothing = EventFilter {
        module: Some("notes".into()),
        subject: Some("nothing".into()),
        kinds: Some(vec!["added".into()]),
    };
    let carried = one["seq"].as_i64();
    let mut heard = module.listen_from("nothing", nothing, carried).await;
    let short = Duration::from_millis(50);
    assert!(!module.reacted(short).await, "it has not read the log");
    let next = tokio::spawn(async move { heard.as_mut().unwrap().next().await.map(drop) });
    assert!(module.reacted(Duration::from_secs(5)).await);
    next.abort();
}

/// A Project's module hears the machine's log, its cursor in the
/// machine's store and its reaction in its own Project's: written under
/// the receipt of a derived command, then acked. A crash between the two,
/// and the fact is heard again, but its reaction is not written again
/// (ADR 0082, decision 4; A5).
#[tokio::test]
async fn a_reaction_across_scopes_is_written_once_though_its_ack_was_lost() {
    let dir = tempfile::tempdir().unwrap();
    let (data, machine) = (dir.path().join("data"), dir.path().join("machine"));
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let start = |hears: &Hears| {
        Kernel::builder(dir.path().join("root"), data.clone(), owner)
            .module(Desk)
            .module(hears.clone())
            .machine(machine.clone())
            .open()
    };
    let filter = EventFilter {
        module: Some("desk".into()),
        kinds: Some(vec!["opened".into()]),
        ..EventFilter::default()
    };
    let hears = Hears::default();
    let kernel = start(&hears).await.unwrap();
    create(&kernel, owner, "Work").await;
    let open_pane = |kernel: &Arc<Kernel>, kind: &str| {
        let params = json!({ "kind": kind });
        let command = Some(CommandId::new());
        let kernel = kernel.clone();
        async move {
            kernel
                .call(person, "desk.open", None, command, params)
                .await
        }
    };

    let module = opened_in(&hears).await;
    let heard = module.listen_to_machine("panes", filter.clone()).await;
    let mut heard = heard.unwrap().unwrap();
    open_pane(&kernel, "terminal").await.unwrap();
    let terminal = heard.next().await.unwrap().unwrap();
    // Its cursor is in another store: an ack in its own transaction is refused.
    let own = copy(&mut heard, &terminal).await;
    assert!(matches!(own, Err(Error::Refused(refused)) if refused.code == Code::Invalid));
    // The local change commits, but the first acknowledgements cannot.
    // Once the machine can write again the original value must reach the
    // caller. Replaying the receipt here would give None.
    let sql = rusqlite::Connection::open(machine.join("project.sqlite3")).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER fail_cursor BEFORE UPDATE OF seq ON kernel_cursors
         WHEN NEW.listener LIKE 'hears.panes@%'
         BEGIN SELECT RAISE(ABORT, 'no space'); END;",
    )
    .unwrap();
    let text = copied_text(&terminal);
    let copy = move |tx: &mut Tx<'_>| keep_copy(tx, &text);
    let mut write = Box::pin(heard.once(&terminal, copy));
    tokio::select! {
        _ = &mut write => panic!("the cursor cannot yet move"),
        () = eventually(|| async { copies(&module).await == ["terminal"] }) => {}
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut write)
            .await
            .is_err()
    );
    sql.execute_batch("DROP TRIGGER fail_cursor").unwrap();
    drop(sql);
    assert_eq!(write.await.unwrap(), Some(()));
    assert_eq!(copies(&module).await, ["terminal"]);
    drop((heard, module));
    hears.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[&machine]).await;

    // The engine died after the Project's write, before the machine's ack.
    let rewound = rusqlite::Connection::open(machine.join("project.sqlite3"))
        .unwrap()
        .execute(
            "UPDATE kernel_cursors SET seq = seq - 1 WHERE listener LIKE 'hears.panes@%'",
            [],
        )
        .unwrap();
    assert_eq!(rewound, 1);

    let hears = Hears::default();
    let kernel = start(&hears).await.unwrap();
    let module = opened_in(&hears).await;
    let heard = module.listen_to_machine("panes", filter).await;
    let mut heard = heard.unwrap().unwrap();
    open_pane(&kernel, "editor").await.unwrap();
    for (kind, written) in [("terminal", None), ("editor", Some(()))] {
        let event = heard.next().await.unwrap().unwrap();
        assert_eq!(copied_text(&event), kind);
        let copy = move |tx: &mut Tx<'_>| keep_copy(tx, kind);
        assert_eq!(heard.once(&event, copy).await.unwrap(), written, "{kind}");
    }
    assert_eq!(copies(&module).await, ["terminal", "editor"]);
}

#[tokio::test]
async fn promotion_moves_files_and_keeps_the_open_project_and_log() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let made = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let held = kernel.project(made.id).await.unwrap();
    std::fs::write(held.folder().join("work.txt"), "keep me").unwrap();
    // As the system names it, as the kernel keeps a folder: on Windows
    // the temporary folder's name may be a short one.
    let destination = dunce::canonicalize(root.path()).unwrap().join("Promoted");
    let params =
        json!({"project": made.id, "scratch": false, "name": "Promoted", "folder": destination});
    let promoted: ProjectSummary = serde_json::from_value(
        projects(&kernel, owner, "update", params.clone())
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(promoted.id, made.id);
    assert!(!promoted.scratch);
    assert_eq!(held.folder(), destination);
    assert!(!Path::new(&made.folder).exists());
    assert_eq!(
        std::fs::read_to_string(destination.join("work.txt")).unwrap(),
        "keep me"
    );
    let again: ProjectSummary =
        serde_json::from_value(projects(&kernel, owner, "update", params).await.unwrap()).unwrap();
    assert_eq!(again, promoted);
    drop(held);
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    assert_eq!(kernel.projects().await[0], promoted);
}

#[tokio::test]
async fn promotion_never_overwrites_a_destination_or_promotes_after_a_failed_move() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let made = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let destination = root.path().join("Taken");
    std::fs::create_dir(&destination).unwrap();
    let refused = projects(
        &kernel,
        owner,
        "update",
        json!({"project": made.id, "scratch": false, "name": "Taken", "folder": destination}),
    )
    .await
    .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(kernel.projects().await[0], made);
    assert!(Path::new(&made.folder).is_dir());
    assert!(destination.is_dir());
}

#[tokio::test]
async fn a_restart_finishes_a_journaled_folder_move() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let made = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let project = kernel.project(made.id).await.unwrap();
    let destination = root.path().join("Recovered");
    let mut next: Value =
        serde_json::from_slice(&std::fs::read(project.data().join("project.json")).unwrap())
            .unwrap();
    next["folder"] = json!(destination);
    next["name"] = json!("Recovered");
    next["scratch"] = json!(false);
    std::fs::write(
        project.data().join("move.json"),
        serde_json::to_vec(&next).unwrap(),
    )
    .unwrap();
    std::fs::rename(&made.folder, &destination).unwrap();
    drop(project);
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let recovered = &kernel.projects().await[0];
    assert_eq!(recovered.name, "Recovered");
    assert!(!recovered.scratch && !recovered.missing);
    assert_eq!(recovered.folder, destination.to_str().unwrap());
}

#[tokio::test]
async fn a_project_s_sign_is_found_picked_and_found_again() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let folder = root.path().join("site");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("logo.svg"),
        "<svg xmlns='http://www.w3.org/2000/svg'/>",
    )
    .unwrap();

    // Found in the folder, as the Project is added.
    let added = add_folder(&kernel, owner, json!({ "folder": folder }))
        .await
        .unwrap();
    assert_eq!(added.sign.kind, SignKind::Picture);
    assert_eq!(added.sign.found.as_deref(), Some("logo.svg"));
    assert!(!added.sign.picked);
    let one = json!({ "project": added.id });
    let url = projects(&kernel, owner, "sign", one.clone()).await.unwrap();
    assert!(
        url.as_str()
            .unwrap()
            .starts_with("data:image/svg+xml;base64,")
    );

    // Picked by hand, then back to what Banda finds.
    let pick = |sign: Value| json!({ "project": added.id, "sign": sign });
    let emoji = projects(&kernel, owner, "update", pick(json!({ "emoji": "⌨️" })))
        .await
        .unwrap();
    assert_eq!(emoji["sign"]["kind"], "emoji");
    assert_eq!(emoji["sign"]["picked"], true);
    let back = projects(&kernel, owner, "update", pick(Value::Null))
        .await
        .unwrap();
    assert_eq!(back["sign"]["kind"], "picture");
    assert_eq!(back["sign"]["found"], "logo.svg");

    // A picture picked by hand stays as the folder changes.
    let png = [
        &b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..],
        &32u32.to_be_bytes(),
        &32u32.to_be_bytes(),
        &[8, 6, 0, 0, 0],
    ]
    .concat();
    use base64::Engine as _;
    let picture = base64::engine::general_purpose::STANDARD.encode(&png);
    let picked = projects(
        &kernel,
        owner,
        "update",
        pick(json!({ "picture": picture, "kind": "png" })),
    )
    .await
    .unwrap();
    assert_eq!(picked["sign"]["kind"], "picture");
    assert_eq!(picked["sign"]["picked"], true);
    std::fs::remove_file(folder.join("logo.svg")).unwrap();
    let again = projects(&kernel, owner, "find_sign", one.clone())
        .await
        .unwrap();
    assert_eq!(again["sign"]["picked"], true);
    let url = projects(&kernel, owner, "sign", one).await.unwrap();
    assert!(url.as_str().unwrap().starts_with("data:image/png;base64,"));

    // A picture that is no picture is refused.
    let wrong = projects(
        &kernel,
        owner,
        "update",
        pick(json!({ "picture": "aGVsbG8=", "kind": "png" })),
    )
    .await;
    assert_eq!(wrong.unwrap_err().code, Code::Invalid);
}

#[tokio::test]
async fn letters_that_start_alike_are_told_apart() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    create(&kernel, owner, "banda").await;
    create(&kernel, owner, "bandad").await;
    create(&kernel, owner, "work").await;
    let mut letters: Vec<(String, String)> = (kernel.projects().await.into_iter())
        .map(|p| (p.name, p.sign.text))
        .collect();
    letters.sort();
    assert_eq!(
        letters,
        [
            ("banda".to_owned(), "BD".to_owned()),
            ("bandad".to_owned(), "BN".to_owned()),
            ("work".to_owned(), "W".to_owned()),
        ]
    );
}

#[tokio::test]
async fn a_persons_command_reaches_another_project_and_an_agents_only_where_it_manages() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(dir.path(), owner, &notes).await;
    let work = create(&kernel, owner, "Work").await;
    let home = create(&kernel, owner, "Home").await;
    let person = Participant::Person(owner);
    let give = |to: ProjectId| json!({ "to": to, "text": "moved" });
    let items = async |project: &ProjectSummary| {
        let list = kernel.call(person, "notes.list", Some(project.id), None, Value::Null);
        list.await.unwrap()["items"].clone()
    };

    let given = kernel.call(
        person,
        "notes.give",
        Some(work.id),
        Some(CommandId::new()),
        give(home.id),
    );
    given.await.unwrap();
    assert_eq!(items(&home).await, json!(["moved"]));
    assert_eq!(items(&work).await, json!([]));

    // An Agent's pass keeps it in its own Project, but in a method that
    // manages it, which it calls where its Person trusts the Project
    // (ADR 0162, decisions 7 and 8).
    let agent = Caller::agent(AgentId::new(), work.id);
    let trust = async |trusted: bool| {
        let trust = json!({ "project": work.id, "trusted": trusted });
        let command = Some(CommandId::new());
        let said = kernel.call(person, "projects.trust", None, command, trust);
        said.await.unwrap();
    };
    let by_agent = |method: &'static str| {
        let command = Some(CommandId::new());
        kernel.call(agent.clone(), method, Some(work.id), command, give(home.id))
    };
    trust(true).await;
    let refused = by_agent("notes.give").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert_eq!(
        refused.message,
        "An Agent reaches another Project only in what manages its own."
    );
    trust(false).await;
    let refused = by_agent("notes.hand").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert_eq!(items(&home).await, json!(["moved"]));
    trust(true).await;
    by_agent("notes.hand").await.unwrap();
    assert_eq!(items(&home).await, json!(["moved", "moved"]));
    // Nor does one with no pass, whose own Project is no wall.
    let unwalled = kernel.call(
        Participant::Agent(AgentId::new()),
        "notes.hand",
        Some(work.id),
        Some(CommandId::new()),
        give(home.id),
    );
    let refused = unwalled.await.unwrap_err();
    assert_eq!(
        refused.message,
        "An Agent changes this only where its Person trusts its Project."
    );
    // Its own Project is no other, and one there is not, is not found.
    let own = kernel.call(
        person,
        "notes.give",
        Some(work.id),
        Some(CommandId::new()),
        give(work.id),
    );
    assert_eq!(own.await.unwrap_err().code, Code::Invalid);
    let nowhere = kernel.call(
        person,
        "notes.give",
        Some(work.id),
        Some(CommandId::new()),
        give(ProjectId::new()),
    );
    assert_eq!(nowhere.await.unwrap_err().code, Code::NotFound);
    assert_eq!(items(&home).await, json!(["moved", "moved"]));
    assert_eq!(items(&work).await, json!([]));
}

#[tokio::test]
async fn a_project_removed_as_a_call_reaches_it_goes_once_what_the_call_brought_landed() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(dir.path(), owner, &notes).await;
    let work = create(&kernel, owner, "Work").await;
    let home = create(&kernel, owner, "Home").await;
    let person = Participant::Person(owner);
    let (from, to) = (work.id, home.id);
    let give = move |kernel: Arc<Kernel>| async move {
        let given = json!({ "to": to, "text": "moved" });
        let id = Some(CommandId::new());
        kernel
            .call(person, "notes.give", Some(from), id, given)
            .await
    };
    let data = dir.path().join(".data/projects").join(to.to_string());
    assert!(data.is_dir());

    let held = notes.stamp_held.clone().write_owned().await;
    let given = tokio::spawn(give(kernel.clone()));
    notes.stamp_began.notified().await;
    let removed = tokio::spawn({
        let kernel = kernel.clone();
        let remove = json!({ "project": to });
        async move {
            let id = Some(CommandId::new());
            kernel
                .call(person, "projects.remove", None, id, remove)
                .await
        }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!removed.is_finished(), "the removal waits for the call");
    assert!(data.is_dir(), "its data is in place while the call writes");
    drop(held);
    given.await.unwrap().unwrap();
    removed.await.unwrap().unwrap();
    // Put away at once where an open Project's data may be renamed; on
    // Windows, where its open files keep it in place, deleted as it
    // closes, a moment after.
    let gone = data.with_file_name(format!("{to}.gone"));
    eventually(|| async { !data.exists() && !gone.exists() }).await;

    // Removed, it is reached no more.
    let after = give(kernel.clone()).await.unwrap_err();
    assert_eq!(after.code, Code::NotFound);
}

/// An App installed from a folder, whose manifest says what it publishes.
/// `say` writes the fact it is given: its kind, its version, its text.
#[derive(Clone)]
struct Shelf(&'static str);

/// A fact at a version said by hand, as an App's is.
struct At(String, u32, Value);

impl banda_kernel::Declared for At {
    fn declared(self) -> Result<(String, u32, Value), Error> {
        Ok((self.0, self.1, self.2))
    }
}

#[async_trait::async_trait]
impl Module for Shelf {
    fn name(&self) -> &'static str {
        "shelf"
    }

    fn manifest(&self) -> &'static str {
        self.0
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<Right> {
        Some(Right::Write)
    }

    fn kind(&self, _: &str) -> Option<Kind> {
        Some(Kind::Command)
    }

    async fn call(&self, call: Call, _: &str, params: Value) -> Result<Value, Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            let kind = params["kind"].as_str().unwrap().to_owned();
            let version = params["version"].as_u64().unwrap() as u32;
            let fact = At(kind, version, json!({ "text": params["text"] }));
            tx.say(fact, None, author)?;
            Ok(Value::Null)
        })
        .await
    }
}

const WANTED: &str = r#"
[publishes]
"wanted@1" = "Someone put an item on the list."
"#;

fn shelf(version: &str) -> App {
    App {
        id: "shelf".to_owned(),
        version: version.to_owned(),
        api: 1,
    }
}

/// A listener that says `published` hears what the installed Apps publish,
/// at the version they publish it, while they are on, and nothing else
/// (ADR 0217).
#[tokio::test]
async fn a_listener_of_what_is_published_hears_the_apps_that_are_on_and_no_part_of_the_build() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (hears, registry) = (Hears::default(), Registry::new());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(Notes::default())
        .module(hears.clone())
        .added(Shelf(WANTED), shelf("1"))
        .registry(registry.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let say = |kind: &'static str, version: u32, text: &'static str| {
        let params = json!({ "kind": kind, "version": version, "text": text });
        let id = Some(CommandId::new());
        let said = kernel.call(person, "shelf.say", Some(project.id), id, params);
        async { said.await.unwrap() }
    };
    let named = |about: &str| {
        std::collections::BTreeMap::from([("shelf.wanted@1".to_owned(), about.to_owned())])
    };
    assert_eq!(
        module.published(),
        named("Someone put an item on the list.")
    );

    let filter = module.hears("published").unwrap();
    assert_eq!(filter, EventFilter::default(), "it names no App");
    let mut heard = module.listen("published", filter.clone()).await.unwrap();
    // A part of the build's, one not published, and one of a version that
    // is not published: none is heard, each before one that is.
    add(&kernel, person, &project, "a note").await.unwrap();
    say("kept", 1, "not published").await;
    say("wanted", 2, "of another major").await;
    say("wanted", 1, "milk").await;
    let milk = heard.next().await.unwrap().unwrap();
    assert_eq!(copied_text(&milk), "milk");
    assert_eq!((&*milk.module, &*milk.kind), ("shelf", "wanted"));
    heard.ack_through(milk.seq).await.unwrap();

    // What waits in the log is judged as it is given too: by the App put in
    // its place, which publishes another major.
    say("wanted", 1, "bread").await;
    drop(heard);
    let next = Shelf("[publishes]\n\"wanted@2\" = \"The same, with who.\"");
    assert_eq!(registry.add(next, shelf("2")).await.unwrap(), []);
    say("wanted", 2, "salt").await;
    let mut heard = module.listen("published", filter.clone()).await.unwrap();
    let salt = heard.next().await.unwrap().unwrap();
    assert_eq!(copied_text(&salt), "salt");
    heard.ack_through(salt.seq).await.unwrap();

    // Taken away, it publishes nothing; put back, it is heard again, live.
    say("wanted", 2, "never heard").await;
    registry.remove("shelf").await.unwrap();
    assert!(module.published().is_empty());
    let next = tokio::spawn(async move { heard.next().await });
    add(&kernel, person, &project, "a note").await.unwrap();
    assert!(module.reacted(Duration::from_secs(5)).await);
    registry.add(Shelf(WANTED), shelf("3")).await.unwrap();
    say("wanted", 1, "tea").await;
    let tea = next.await.unwrap().unwrap().unwrap();
    assert_eq!(copied_text(&tea), "tea");
}

/// Who may hear so, and who may say it publishes: a listener that says it
/// and nothing beside, in a Project alone; an App alone.
#[tokio::test]
async fn what_is_published_is_heard_in_a_project_alone_and_said_by_an_app_alone() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let open = |module: Shelf| {
        let data = root.path().join(".data");
        Kernel::builder(root.path(), data, owner)
            .module(module)
            .open()
    };
    let why = |opened: Result<Arc<Kernel>, Error>| match opened {
        Err(Error::Refused(refusal)) => refusal.message,
        Err(error) => panic!("{error}"),
        Ok(_) => panic!("it opened"),
    };
    let said = why(open(Shelf(WANTED)).await);
    assert!(said.starts_with("shelf is a part of Banda's"), "{said}");

    let hears = Hears::default();
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(Notes::default())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let all = EventFilter::default;
    let machine = module.listen_to_machine("published", all()).await;
    assert!(refused(machine.map(drop), Code::Forbidden));
    // One that hears a part of the build asks for no more by asking for all,
    // and one that says `published` names no part.
    let undeclared = module.listen("copies", all()).await;
    assert!(refused(undeclared.map(drop), Code::Invalid));
    let notes = EventFilter {
        module: Some("notes".into()),
        kinds: Some(vec!["added".into()]),
        ..all()
    };
    let named = module.listen("published", notes).await;
    assert!(refused(named.map(drop), Code::Forbidden));
}
