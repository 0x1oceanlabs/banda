use super::*;

#[tokio::test]
async fn the_kernel_s_methods_answer_by_their_names_before_adr_0069() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner, &Notes::default()).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);

    let listed = kernel
        .call(person, "spaces.list", None, None, json!({}))
        .await
        .unwrap();
    assert_eq!(listed[0]["id"], json!(project.id));
}

#[tokio::test]
async fn a_command_runs_once_and_its_effect_runs_after_commit() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);

    let command = CommandId::new();
    let call = || {
        kernel.call(
            person,
            "notes.add",
            Some(project.id),
            Some(command),
            json!({ "text": "once" }),
        )
    };
    let first = call().await.unwrap();
    let second = call().await.unwrap();
    assert_eq!(first, second);

    let missing = kernel
        .call(
            person,
            "notes.add",
            Some(project.id),
            None,
            json!({ "text": "x" }),
        )
        .await;
    assert_eq!(
        missing.unwrap_err().code,
        Code::Invalid,
        "a command needs its ID"
    );

    eventually(|| async { notes.published.lock().unwrap().len() == 1 }).await;
    let listed = kernel
        .call(person, "notes.list", Some(project.id), None, Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["once"]));
    assert_eq!(
        listed["at"], first["seq"],
        "the view is current at the log's head"
    );
}

/// Calls `notes.stamp` with `params` under `command`, as the owner.
async fn stamp(
    kernel: &Kernel,
    owner: PersonId,
    project: &ProjectSummary,
    command: CommandId,
    params: Value,
) -> Result<Value, Refusal> {
    let person = Participant::Person(owner);
    let stamped = kernel.call(
        person,
        "notes.stamp",
        Some(project.id),
        Some(command),
        params,
    );
    stamped.await
}

#[tokio::test]
async fn every_command_keeps_a_receipt_whatever_its_handler_does() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let command = CommandId::new();
    let params = json!({ "to": "a.txt", "from": "b.txt" });

    let first = stamp(&kernel, owner, &project, command, params.clone()).await;
    let again = stamp(&kernel, owner, &project, command, params).await;
    assert_eq!(first, again, "the same command gets the same answer");
    assert_eq!(first.unwrap()["stamp"], 1);
    let reordered = json!({ "from": "b.txt", "to": "a.txt" });
    let reordered = stamp(&kernel, owner, &project, command, reordered).await;
    assert_eq!(reordered, again, "the same params, however ordered");
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1, "it acted once");

    let other = json!({ "to": "c.txt", "from": "b.txt" });
    let other = stamp(&kernel, owner, &project, command, other).await;
    assert_eq!(other.unwrap_err().code, Code::Conflict, "other params");
    let person = Participant::Person(owner);
    let added = kernel.call(
        person,
        "notes.add",
        Some(project.id),
        Some(command),
        json!({ "text": "x" }),
    );
    assert_eq!(
        added.await.unwrap_err().code,
        Code::Conflict,
        "another method"
    );
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_call_keeps_no_receipt_whatever_it_changes() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let id = CommandId::new();
    for touch in 1..=2 {
        let touched = kernel.call(
            person,
            "notes.touch",
            Some(project.id),
            Some(id),
            Value::Null,
        );
        assert_eq!(touched.await, Ok(json!(touch)), "a call runs each time");
    }
    let stamped = stamp(&kernel, owner, &project, id, Value::Null).await;
    assert!(stamped.is_ok(), "the ID was never a command's");
}

#[tokio::test]
async fn a_passing_refusal_is_not_kept_and_a_final_one_is() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let refuse = |refusal| notes.stamp_refusals.lock().unwrap().push_back(refusal);

    let command = CommandId::new();
    refuse(Refusal::internal());
    let broke = stamp(&kernel, owner, &project, command, Value::Null).await;
    assert_eq!(broke.unwrap_err().code, Code::Internal);
    let again = stamp(&kernel, owner, &project, command, Value::Null).await;
    assert_eq!(again.unwrap()["stamp"], 2, "a resend goes through");

    // What may have run never runs again under its ID.
    for refusal in [
        Refusal::may_have_run("no answer in time"),
        Refusal::conflict("already there"),
    ] {
        let (command, code) = (CommandId::new(), refusal.code.clone());
        refuse(refusal);
        for _ in 0..2 {
            let refused = stamp(&kernel, owner, &project, command, Value::Null).await;
            assert_eq!(refused.unwrap_err().code, code);
        }
    }
    assert_eq!(
        notes.stamped.load(Ordering::SeqCst),
        4,
        "a final refusal is the command's answer: it does not run again"
    );
}

/// Calls `notes.stamp` under `command` as the owner, to run only until
/// `not_after`.
async fn stamp_until(
    kernel: &Kernel,
    owner: PersonId,
    project: &ProjectSummary,
    command: CommandId,
    not_after: i64,
) -> Result<Value, Refusal> {
    let person = Participant::Person(owner);
    let stamped = kernel.answer_in(
        person,
        "notes.stamp",
        Some(project.id),
        None,
        Some(command),
        Some(not_after),
        Value::Null,
    );
    stamped.await.map(|answer| answer.value)
}

#[tokio::test]
async fn a_command_past_its_not_after_is_refused_expired_and_never_runs_and_one_that_ran_gets_its_answer_however_late()
 {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    // Within its time it runs.
    let ran = CommandId::new();
    let first = stamp_until(&kernel, owner, &project, ran, now_ms() + 60_000).await;
    assert_eq!(first.clone().unwrap()["stamp"], 1);

    // Unseen, and past its time: refused before its module sees it, and
    // that is its answer, so a resend gets it too.
    let late = CommandId::new();
    for _ in 0..2 {
        let refused = stamp_until(&kernel, owner, &project, late, now_ms() - 1).await;
        assert_eq!(refused.unwrap_err().code, Code::Expired);
    }
    let again = stamp(&kernel, owner, &project, late, Value::Null).await;
    assert_eq!(
        again.unwrap_err().code,
        Code::Expired,
        "expired is final: kept, whatever is sent after"
    );
    assert_eq!(
        notes.stamped.load(Ordering::SeqCst),
        1,
        "only the first ran"
    );

    // One that ran, sent again past its time, as one that went as its
    // machine went away: its receipt answers first, never expired.
    let resent = stamp_until(&kernel, owner, &project, ran, now_ms() - 1).await;
    assert_eq!(resent, first);
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1, "it ran once");
}

#[tokio::test]
async fn a_call_frame_s_not_after_reaches_the_receipt_check() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;
    let stamping = |id: u64, command: CommandId, not_after: i64| {
        json!({
            "type": "call", "id": id, "method": "notes.stamp", "project": project.id,
            "command": command, "not_after": not_after
        })
    };

    let ran = CommandId::new();
    say(&mut socket, stamping(1, ran, now_ms() + 60_000)).await;
    let first = next(&mut socket).await;
    assert_eq!(first["ok"]["stamp"], 1);
    let late = CommandId::new();
    say(&mut socket, stamping(2, late, now_ms() - 1)).await;
    let refused = next(&mut socket).await;
    assert_eq!(refused["id"], 2);
    assert_eq!(refused["error"]["code"], "expired");
    say(&mut socket, stamping(3, ran, now_ms() - 1)).await;
    let resent = next(&mut socket).await;
    assert_eq!(resent["ok"], first["ok"], "a resend of one that ran");
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_command_sent_again_while_it_runs_waits_for_its_answer() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let command = CommandId::new();

    let held = notes.stamp_held.clone().write_owned().await;
    let first = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    let second = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!second.is_finished(), "the second waits for the first");
    drop(held);

    let (first, second) = (first.await.unwrap(), second.await.unwrap());
    assert_eq!(first, second);
    assert_eq!(first.unwrap()["stamp"], 1);
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1, "it acted once");

    // A run that fails as it may pass: the resend that waited hears the
    // same, and runs nothing.
    let command = CommandId::new();
    notes
        .stamp_refusals
        .lock()
        .unwrap()
        .push_back(Refusal::internal());
    let held = notes.stamp_held.clone().write_owned().await;
    let first = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    let second = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    drop(held);
    let (first, second) = (first.await.unwrap(), second.await.unwrap());
    assert_eq!(first.unwrap_err().code, Code::Internal);
    assert_eq!(second.unwrap_err().code, Code::Internal);
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_command_cut_short_may_have_run_and_never_runs_again() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let command = CommandId::new();

    // The run stops where it acts, outside the store, and its caller goes.
    let held = notes.stamp_held.clone().write_owned().await;
    let cut = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    cut.abort();
    assert!(cut.await.unwrap_err().is_cancelled());
    drop(held);

    for _ in 0..2 {
        let unsure = stamp(&kernel, owner, &project, command, Value::Null).await;
        assert_eq!(unsure.unwrap_err().code, Code::MayHaveRun);
    }
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 0, "never run again");
}

#[tokio::test]
async fn a_command_begun_before_a_restart_may_have_run_for_every_resend() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let command = CommandId::new();

    // The engine stops while the command acts: its receipt says it began.
    let held = notes.stamp_held.clone().write_owned().await;
    let cut = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    cut.abort();
    let _ = cut.await;
    drop(held);
    let data = root.path().join(".data");
    let_go(kernel, &data, &[]).await;

    // Two resends at once, as two clients after the restart: neither runs.
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let resend = || stamp(&kernel, owner, &project, command, Value::Null);
    let (one, two) = tokio::join!(resend(), resend());
    for unsure in [one, two, resend().await] {
        assert_eq!(unsure.unwrap_err().code, Code::MayHaveRun);
    }
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_command_whose_change_was_written_never_writes_it_again() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let post = |command| {
        kernel.call(
            person,
            "notes.post",
            Some(project.id),
            Some(command),
            json!({}),
        )
    };
    let count = || async {
        let listed = kernel.call(person, "notes.list", Some(project.id), None, Value::Null);
        listed.await.unwrap()["items"].as_array().unwrap().len()
    };

    let command = CommandId::new();
    let posted = post(command).await;
    assert_eq!(posted, Ok(json!("posted")));
    assert_eq!(
        post(command).await,
        posted,
        "the handler's answer, not its change's"
    );

    // It fails after its change, as a failure that may pass: a resend
    // hears that it ran, and writes nothing.
    let command = CommandId::new();
    notes
        .stamp_refusals
        .lock()
        .unwrap()
        .push_back(Refusal::internal());
    assert_eq!(post(command).await.unwrap_err().code, Code::Internal);
    for _ in 0..2 {
        assert_eq!(post(command).await.unwrap_err().code, Code::MayHaveRun);
    }
    assert_eq!(count().await, 2);
}

#[tokio::test]
async fn a_passing_refusal_kept_before_adr_0082_is_no_answer() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let data = root.path().join(".data");
    let_go(kernel, &data, &[]).await;

    // Receipts as the kernel kept them before, just now: every refusal, no
    // params.
    let database =
        rusqlite::Connection::open(data.join(format!("projects/{}/project.sqlite3", project.id)))
            .unwrap();
    let (broke, refused) = (CommandId::new(), CommandId::new());
    for (command, code) in [(broke, "internal"), (refused, "forbidden")] {
        let refusal = json!({ "code": code, "message": "kept before" }).to_string();
        database
            .execute(
                "INSERT INTO kernel_receipts (command, module, method, author_kind, author_id, refusal, at)
                 VALUES (?1, 'notes', 'notes.stamp', 'person', ?2, ?3, ?4)",
                rusqlite::params![command.to_string(), owner.to_string(), refusal, now_ms()],
            )
            .unwrap();
    }
    drop(database);

    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let ran = stamp(&kernel, owner, &project, broke, json!({ "any": 1 })).await;
    assert_eq!(ran.unwrap()["stamp"], 1);
    let kept = stamp(&kernel, owner, &project, refused, json!({ "any": 2 })).await;
    assert_eq!(kept.unwrap_err().code, Code::Forbidden);
}

#[tokio::test]
async fn a_command_s_answer_carries_its_place_in_the_log() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let (command, text) = (CommandId::new(), json!({ "text": "one" }));

    let add = || {
        kernel.answer(
            person,
            "notes.add",
            Some(project.id),
            Some(command),
            text.clone(),
        )
    };
    let added = add().await.unwrap();
    assert_eq!(added.at, added.value["seq"].as_i64(), "where its event is");
    assert_eq!(add().await.unwrap(), added, "a resend, the same place");

    // One that wrote no fact has no place, though the log has a head: a
    // client that hears only some facts may never hear the head (#880).
    let stamp = CommandId::new();
    let stamped = || {
        kernel.answer(
            person,
            "notes.stamp",
            Some(project.id),
            Some(stamp),
            Value::Null,
        )
    };
    let first = stamped().await.unwrap();
    assert_eq!(first.at, None, "one that wrote nothing");
    assert_eq!(stamped().await.unwrap(), first, "a resend, no place either");
    let purged = kernel.answer(
        person,
        "notes.purge",
        Some(project.id),
        Some(CommandId::new()),
        Value::Null,
    );
    assert_eq!(purged.await.unwrap().at, None, "a change with no fact");
    let listed = kernel.answer(person, "notes.list", Some(project.id), None, Value::Null);
    assert_eq!(listed.await.unwrap().at, None, "a call has no place");
}

#[tokio::test]
async fn effects_with_one_key_run_in_order_even_across_a_retry() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    notes
        .script
        .lock()
        .unwrap()
        .push_back(Outcome::Retry("not yet".into()));
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);

    add(&kernel, person, &project, "a").await.unwrap();
    add(&kernel, person, &project, "b").await.unwrap();
    eventually(|| async { notes.published.lock().unwrap().len() == 2 }).await;
    assert_eq!(*notes.published.lock().unwrap(), vec!["a", "b"]);
}

#[tokio::test]
async fn an_effect_that_fails_is_settled_by_its_module() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    notes
        .script
        .lock()
        .unwrap()
        .push_back(Outcome::Fail("the feed is gone".into()));
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    add(&kernel, Participant::Person(owner), &project, "a")
        .await
        .unwrap();
    eventually(|| async { kinds(&kernel, &project).await == ["added", "lost"] }).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: the feed is gone"
    );
}

/// A disk that failed a write once, as SQLite says it.
fn disk_failed() -> Error {
    Error::Database(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_IOERR),
        Some("disk I/O error".into()),
    ))
}

/// `publish` ends done, writing a `noted` event, after `failures` tries of
/// that write fail.
fn noted_after(failures: usize, author: Participant) -> Outcome {
    let tried = Arc::new(Mutex::new(0));
    Outcome::done_writing(move |tx| {
        let mut tried = tried.lock().unwrap();
        *tried += 1;
        if *tried <= failures {
            return Err(disk_failed());
        }
        tx.say(Raw("noted", &json!({})), Some("feed"), author)?;
        Ok(())
    })
}

#[tokio::test]
async fn an_end_whose_write_fails_once_is_written_and_its_key_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    notes
        .script
        .lock()
        .unwrap()
        .push_back(noted_after(1, person));
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    add(&kernel, person, &project, "a").await.unwrap();
    add(&kernel, person, &project, "b").await.unwrap();
    // The next effect of the feed waited for the first one's end.
    eventually(|| async { *notes.published.lock().unwrap() == ["b"] }).await;
    let mut kinds = kinds(&kernel, &project).await;
    kinds.sort();
    assert_eq!(kinds, ["added", "added", "noted"]);
}

#[tokio::test]
async fn an_end_whose_write_keeps_failing_is_settled_as_failed() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    notes
        .script
        .lock()
        .unwrap()
        .push_back(noted_after(usize::MAX, person));
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    add(&kernel, person, &project, "a").await.unwrap();
    eventually(|| async { kinds(&kernel, &project).await == ["added", "lost"] }).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: Banda could not write how it ended."
    );
}

#[tokio::test]
async fn an_effect_that_panics_is_settled_as_failed() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    notes.panics.store(true, Ordering::SeqCst);
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    add(&kernel, person, &project, "a").await.unwrap();
    add(&kernel, person, &project, "b").await.unwrap();
    eventually(|| async { *notes.published.lock().unwrap() == ["b"] }).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: The engine broke off while it ran this."
    );
}

#[tokio::test]
async fn a_restart_replays_or_abandons_what_it_cut_short() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    drop(kernel);
    tokio::time::sleep(Duration::from_millis(50)).await;

    // An earlier run claimed two effects and then the engine stopped.
    let author = serde_json::to_string(&Participant::Person(owner)).unwrap();
    let database = rusqlite::Connection::open(
        root.path()
            .join(format!(".data/projects/{}/project.sqlite3", project.id)),
    )
    .unwrap();
    for (kind, key, text, attempts) in [
        ("publish", "a", "replayed", "0"),
        ("notify", "b", "abandoned", "0"),
        ("publish", "c", "worn out", "4"),
    ] {
        database
            .execute(
                "INSERT INTO kernel_outbox (module, kind, key, payload, state, boot, attempts, next_at, created_at)
                 VALUES ('notes', ?1, ?2, ?3, 'running', 'an-earlier-boot', ?4, 0, 0)",
                [
                    kind,
                    key,
                    &format!(r#"{{"text":"{text}","author":{author}}}"#),
                    attempts,
                ],
            )
            .unwrap();
    }
    drop(database);

    let kernel = open(root.path(), owner, &notes).await;
    eventually(|| async { *notes.published.lock().unwrap() == ["replayed"] }).await;
    let project = kernel.project(project.id).await.unwrap();
    let lost: Vec<Value> = project
        .events_after(0, Default::default(), 10)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.payload["how"].clone())
        .collect();
    assert_eq!(
        lost,
        [
            json!("abandoned"),
            json!("failed: Restarts cut it short too many times.")
        ]
    );
}

#[tokio::test]
async fn a_worker_outside_the_engine_runs_an_effect_under_a_lease_and_settles_it_once() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    post(&kernel, owner, &project, "post", "a").await;
    post(&kernel, owner, &project, "post", "b").await;
    let worker = worker_of(&posts);
    let minute = Duration::from_secs(60);

    let lease = worker.lease("w1", &["post"], minute).await.unwrap();
    let lease = lease.expect("the engine left it for a worker");
    assert_eq!(
        (lease.effect.payload["text"].clone(), lease.effect.attempts),
        (json!("a"), 0)
    );
    // One effect of a key runs at a time, in order.
    assert!(
        worker
            .lease("w2", &["post"], minute)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        worker
            .lease("w2", &["ping"], minute)
            .await
            .unwrap()
            .is_none()
    );

    worker.renew(lease.claim, minute).await.unwrap();
    // What its module writes for the worker checks the claim, which holds.
    let claim = lease.claim;
    let noted = worker.write(move |tx| tx.holds(claim)).await;
    assert!(noted.is_ok(), "{noted:?}");
    worker.finish(claim, posted("w1", person)).await.unwrap();
    // It settled once: the same claim again is refused, and writes nothing.
    let again = worker.finish(claim, posted("w1 again", person)).await;
    assert_eq!(again.unwrap_err().code, Code::Conflict);
    assert_eq!(
        worker.renew(claim, minute).await.unwrap_err().code,
        Code::Conflict
    );
    assert_eq!(posted_by(&kernel, &project).await, [json!("w1")]);

    let next = worker.lease("w2", &["post"], minute).await.unwrap();
    assert_eq!(next.expect("b is next").effect.payload["text"], "b");
    assert!(posts.ran.lock().unwrap().is_empty(), "the engine ran none");
}

#[tokio::test]
async fn a_lease_that_runs_out_is_taken_again_and_its_late_worker_writes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let worker = worker_of(&posts);
    let (minute, short) = (Duration::from_secs(60), Duration::from_millis(50));

    post(&kernel, owner, &project, "post", "a").await;
    let late = worker.lease("w1", &["post"], short).await.unwrap().unwrap();
    // w1 stops renewing: its run is cut short, as a restart cuts the
    // engine's, and the effect is taken again under a newer claim.
    let taken = leased(&worker, "w2", &["post"]).await;
    assert_eq!(taken.effect.id, late.effect.id);
    assert!(taken.claim.token > late.claim.token);
    assert_eq!(taken.effect.attempts, 1, "a run cut short counts as a try");

    // However late it comes, w1 is refused at every step.
    let (renewed, wrote, finished) = (
        worker.renew(late.claim, minute).await,
        worker.write(move |tx| tx.holds(late.claim)).await,
        worker.finish(late.claim, posted("w1", person)).await,
    );
    assert_eq!(renewed.unwrap_err().code, Code::Conflict);
    assert!(matches!(wrote, Err(Error::Refused(r)) if r.code == Code::Conflict));
    assert_eq!(finished.unwrap_err().code, Code::Conflict);
    worker
        .finish(taken.claim, posted("w2", person))
        .await
        .unwrap();
    assert_eq!(posted_by(&kernel, &project).await, [json!("w2")]);

    // A kind that dies with its worker is abandoned instead, and its module
    // says so.
    post(&kernel, owner, &project, "notify", "b").await;
    let gone = worker
        .lease("w1", &["notify"], short)
        .await
        .unwrap()
        .unwrap();
    eventually(|| async { kinds(&kernel, &project).await.contains(&"lost".to_owned()) }).await;
    assert_eq!(lost_how(&kernel, &project).await, "abandoned");
    let finished = worker.finish(gone.claim, Outcome::Done).await;
    assert_eq!(finished.unwrap_err().code, Code::Conflict);
}

#[tokio::test]
async fn a_lease_outlives_a_restart_of_the_engine_until_its_term_runs_out() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let minute = Duration::from_secs(60);
    post(&kernel, owner, &project, "post", "a").await;
    let held = worker_of(&posts).lease("w1", &["post"], minute).await;
    let held = held.unwrap().unwrap();

    // The engine stops and starts again while its worker runs on.
    posts.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[]).await;
    let kernel = open_posts(root.path(), owner, &posts).await;
    let worker = worker_of(&posts);
    // A restart cut nothing short: the worker's claim holds on the new boot.
    assert!(
        worker
            .lease("w2", &["post"], minute)
            .await
            .unwrap()
            .is_none()
    );
    worker.renew(held.claim, minute).await.unwrap();
    worker
        .finish(held.claim, posted("w1", person))
        .await
        .unwrap();
    assert_eq!(posted_by(&kernel, &project).await, [json!("w1")]);

    // A worker that went with the engine lets its fresh term run out.
    post(&kernel, owner, &project, "post", "b").await;
    let short = Duration::from_millis(100);
    let gone = worker.lease("w1", &["post"], short).await.unwrap().unwrap();
    drop(worker);
    posts.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[]).await;
    let kernel = open_posts(root.path(), owner, &posts).await;
    let taken = leased(&worker_of(&posts), "w2", &["post"]).await;
    assert_eq!(
        (taken.effect.id, taken.effect.attempts),
        (gone.effect.id, 1)
    );
    drop(kernel);
}

#[tokio::test]
async fn an_effect_retries_as_its_kind_says() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let worker = worker_of(&posts);

    // Work on this host gives up after its tries.
    post(&kernel, owner, &project, "ping", "p").await;
    for tried in 0..3 {
        let lease = leased(&worker, "w", &["ping"]).await;
        assert_eq!(lease.effect.attempts, tried);
        let offline = Outcome::Retry("offline".into());
        worker.finish(lease.claim, offline).await.unwrap();
    }
    assert_eq!(lost_how(&kernel, &project).await, "failed: offline");

    // Work over the network goes on past five tries, until its deadline.
    post(&kernel, owner, &project, "post", "q").await;
    for tried in 0..8 {
        let lease = leased(&worker, "w", &["post"]).await;
        assert_eq!(lease.effect.attempts, tried);
        let offline = Outcome::Retry("offline".into());
        worker.finish(lease.claim, offline).await.unwrap();
    }
    let lease = leased(&worker, "w", &["post"]).await;
    worker
        .finish(lease.claim, posted("w", person))
        .await
        .unwrap();
    assert_eq!(posted_by(&kernel, &project).await, [json!("w")]);
}

/// What a machine of the network at `version`, older than this one,
/// says of a command it does not take (ADR 0183, decision 5).
fn older(host_key: &str, version: &str) -> banda_kernel::Older {
    banda_kernel::Older {
        host_key: host_key.to_owned(),
        version: version.to_owned(),
        machine: "devbox".to_owned(),
        refused: Refusal::invalid("Banda on devbox is older: update Banda on devbox."),
    }
}

/// That `worker` finds none of `kinds` ready, a while after it asks.
async fn none_ready(worker: &ModuleProject, kinds: &[&str]) {
    tokio::time::sleep(Duration::from_millis(50)).await;
    let lease = worker.lease("w", kinds, Duration::from_secs(60)).await;
    assert!(lease.unwrap().is_none(), "nothing is ready");
}

#[tokio::test]
async fn an_effect_held_for_an_older_machine_goes_once_it_says_another_version() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let worker = worker_of(&posts);
    post(&kernel, owner, &project, "post", "a").await;
    let lease = leased(&worker, "w", &["post"]).await;
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(lease.claim, held).await.unwrap();

    // Held, it is due never: not as the same version is said again, nor
    // as another machine says another.
    none_ready(&worker, &["post"]).await;
    kernel.machine_said("devbox-key", "0.2690.0").await;
    kernel.machine_said("mac-key", "0.2700.0").await;
    none_ready(&worker, &["post"]).await;

    // Updated, it goes, counting no try; refused so again, it is held
    // again under the new version, with no count of the times.
    kernel.machine_said("devbox-key", "0.2695.0").await;
    let lease = leased(&worker, "w", &["post"]).await;
    assert_eq!(lease.effect.attempts, 0);
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2695.0")));
    worker.finish(lease.claim, held).await.unwrap();
    kernel.machine_said("devbox-key", "0.2695.0").await;
    none_ready(&worker, &["post"]).await;
    kernel.machine_said("devbox-key", "0.2700.0").await;
    let lease = leased(&worker, "w", &["post"]).await;
    assert_eq!(lease.effect.attempts, 0);
    let person = Participant::Person(owner);
    worker
        .finish(lease.claim, posted("w", person))
        .await
        .unwrap();
    assert_eq!(posted_by(&kernel, &project).await, [json!("w")]);
}

#[tokio::test]
async fn a_held_effect_outlives_a_restart_and_wakes_at_the_first_welcome_of_another_version() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    post(&kernel, owner, &project, "post", "a").await;
    let worker = worker_of(&posts);
    let lease = leased(&worker, "w", &["post"]).await;
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(lease.claim, held).await.unwrap();

    // devbox was updated while this engine was down: the version it
    // said before wakes nothing, the one it says now does.
    drop(worker);
    let kernel = restart_posts(kernel, root.path(), owner, &posts).await;
    let worker = worker_of(&posts);
    kernel.machine_said("devbox-key", "0.2690.0").await;
    none_ready(&worker, &["post"]).await;
    kernel.machine_said("devbox-key", "0.2700.0").await;
    leased(&worker, "w", &["post"]).await;
}

#[tokio::test]
async fn a_held_effect_ends_as_not_delivered_once_its_machine_leaves_the_network() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    post(&kernel, owner, &project, "post", "a").await;
    let worker = worker_of(&posts);
    let lease = leased(&worker, "w", &["post"]).await;
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(lease.claim, held).await.unwrap();

    kernel.others_are(&["devbox-key".to_owned()]).await;
    none_ready(&worker, &["post"]).await;
    assert!(!kinds(&kernel, &project).await.contains(&"lost".to_owned()));
    kernel.others_are(&["mac-key".to_owned()]).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: the machine it was held for is in your network no more"
    );
    none_ready(&worker, &["post"]).await;
}

/// Queues three effects of one key, of the kinds `first`, `second` and
/// `third`: the first is held for devbox at 0.2690.0, the second asks to
/// wait behind it, and the third behind that one.
async fn three_behind(kernel: &Kernel, owner: PersonId, project: &ProjectSummary, posts: &Posts) {
    let worker = worker_of(posts);
    for kind in THREE {
        post(kernel, owner, project, kind, "a").await;
    }
    let lease = leased(&worker, "w", &THREE).await;
    assert_eq!(lease.effect.kind, "first");
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(lease.claim, held).await.unwrap();
    for kind in &THREE[1..] {
        let lease = leased(&worker, "w", &THREE).await;
        assert_eq!(lease.effect.kind, *kind);
        worker.finish(lease.claim, Outcome::Behind).await.unwrap();
    }
    none_ready(&worker, &THREE).await;
}

const THREE: [&str; 3] = ["first", "second", "third"];

#[tokio::test]
async fn effects_behind_a_held_one_wake_with_it_and_run_after_it_in_their_order() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let worker = worker_of(&posts);
    three_behind(&kernel, owner, &project, &posts).await;

    // The version it said before wakes none of them; another wakes all
    // three, and each runs once the one before it ended, counting no try.
    kernel.machine_said("devbox-key", "0.2690.0").await;
    none_ready(&worker, &THREE).await;
    kernel.machine_said("devbox-key", "0.2700.0").await;
    for kind in THREE {
        let lease = leased(&worker, "w", &THREE).await;
        assert_eq!(
            (lease.effect.kind.as_str(), lease.effect.attempts),
            (kind, 0)
        );
        none_ready(&worker, &THREE).await;
        let person = Participant::Person(owner);
        worker
            .finish(lease.claim, posted(kind, person))
            .await
            .unwrap();
    }
    assert_eq!(posted_by(&kernel, &project).await, THREE.map(Value::from));
}

#[tokio::test]
async fn effects_behind_a_held_one_end_as_not_delivered_with_it_in_their_order() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    three_behind(&kernel, owner, &project, &posts).await;

    kernel.others_are(&["devbox-key".to_owned()]).await;
    assert!(!kinds(&kernel, &project).await.contains(&"lost".to_owned()));
    kernel.others_are(&["mac-key".to_owned()]).await;
    let left = "failed: the machine it was held for is in your network no more";
    assert_eq!(
        lost(&kernel, &project).await,
        THREE.map(|kind| json!({ "kind": kind, "how": left }))
    );
    none_ready(&worker_of(&posts), &THREE).await;
}

#[tokio::test]
async fn an_effect_that_asks_to_wait_behind_with_none_held_before_it_tries_again() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let worker = worker_of(&posts);
    let person = Participant::Person(owner);

    // The held one woke while the one behind it ran: that one is not
    // held for a version said already. It counts a try and runs again,
    // after the one it waited behind.
    post(&kernel, owner, &project, "first", "a").await;
    post(&kernel, owner, &project, "second", "a").await;
    let first = leased(&worker, "w", &THREE).await;
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(first.claim, held).await.unwrap();
    let second = leased(&worker, "w", &THREE).await;
    assert_eq!(second.effect.kind, "second");
    kernel.machine_said("devbox-key", "0.2700.0").await;
    worker.finish(second.claim, Outcome::Behind).await.unwrap();
    for (kind, tries) in [("first", 0), ("second", 1)] {
        let lease = leased(&worker, "w", &THREE).await;
        assert_eq!(
            (lease.effect.kind.as_str(), lease.effect.attempts),
            (kind, tries)
        );
        worker
            .finish(lease.claim, posted(kind, person))
            .await
            .unwrap();
    }
    assert_eq!(posted_by(&kernel, &project).await, ["first", "second"]);

    // One that asks with nothing before it gives up as its kind's tries
    // say: a ping's three.
    post(&kernel, owner, &project, "ping", "a").await;
    for tries in 0..3 {
        let lease = leased(&worker, "w", &["ping"]).await;
        assert_eq!(lease.effect.attempts, tries);
        worker.finish(lease.claim, Outcome::Behind).await.unwrap();
    }
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: what it waited behind waits no more"
    );
    none_ready(&worker, &["ping"]).await;
}

#[tokio::test]
async fn a_lease_its_worker_does_not_renew_outlives_one_restart_only() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let minute = Duration::from_secs(60);
    post(&kernel, owner, &project, "post", "a").await;
    let held = leased(&worker_of(&posts), "w1", &["post"]).await;
    let holds = async |posts: &Posts| {
        let claim = held.claim;
        worker_of(posts)
            .write(move |tx| tx.holds(claim))
            .await
            .is_ok()
    };

    // A worker that renews on each run of the engine keeps its lease
    // through every restart.
    let kernel = restart_posts(kernel, root.path(), owner, &posts).await;
    assert!(holds(&posts).await);
    worker_of(&posts).renew(held.claim, minute).await.unwrap();
    let kernel = restart_posts(kernel, root.path(), owner, &posts).await;
    assert!(holds(&posts).await);

    // One that renews no more is cut short as the engine starts again,
    // however short its runs: its effect waits on no gone worker.
    let kernel = restart_posts(kernel, root.path(), owner, &posts).await;
    assert!(!holds(&posts).await);
    let taken = leased(&worker_of(&posts), "w2", &["post"]).await;
    assert_eq!(
        (taken.effect.id, taken.effect.attempts),
        (held.effect.id, 1)
    );
    let renewed = worker_of(&posts).renew(held.claim, minute).await;
    assert_eq!(renewed.unwrap_err().code, Code::Conflict);
    drop(kernel);
}

#[tokio::test]
async fn a_lease_that_cannot_be_cut_short_holds_up_only_its_own_key() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    post(&kernel, owner, &project, "notify", "stuck").await;
    let short = Duration::from_millis(20);
    let stuck = leased_for(&worker_of(&posts), "w1", &["notify"], short).await;
    tokio::time::sleep(Duration::from_millis(60)).await;

    // Its module cannot write that it was abandoned, and the engine still
    // runs the effects of other keys.
    let (person, params) = (
        Participant::Person(owner),
        json!({ "kind": "ping", "text": "p", "engine": true }),
    );
    (kernel.call(
        person,
        "posts.post",
        Some(project.id),
        Some(CommandId::new()),
        params,
    ))
    .await
    .unwrap();
    eventually(|| async { posts.ran.lock().unwrap().contains(&"ping".to_owned()) }).await;
    let claim = stuck.claim;
    let held = worker_of(&posts).write(move |tx| tx.holds(claim)).await;
    assert!(held.is_ok(), "it waits to be cut short: {held:?}");
}

#[tokio::test]
async fn an_effect_whose_worker_keeps_going_fails_before_its_deadline() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let worker = worker_of(&posts);
    let short = Duration::from_millis(20);

    // A post tries for an hour, but a run cut short counts up to five
    // times: a post that takes its worker down with it does not replay
    // all that hour.
    post(&kernel, owner, &project, "post", "a").await;
    for cut in 0..5 {
        let lease = leased_for(&worker, "w", &["post"], short).await;
        assert_eq!(lease.effect.attempts, cut);
    }
    eventually(|| async { kinds(&kernel, &project).await.contains(&"lost".to_owned()) }).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: Its worker stopped renewing its lease too many times."
    );
}

#[tokio::test]
async fn work_over_the_network_tries_five_times_more_past_its_deadline() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    post(&kernel, owner, &project, "post", "a").await;
    posts.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[]).await;

    // It tried ten times in its hour, then the host slept all night.
    let night = now_ms() - 10 * 3_600_000;
    (sqlite(&data, &project).execute(
        "UPDATE kernel_outbox SET attempts = 10, created_at = ?1",
        rusqlite::params![night],
    ))
    .unwrap();
    let kernel = open_posts(root.path(), owner, &posts).await;
    let worker = worker_of(&posts);
    for tried in 10..15 {
        let lease = leased(&worker, "w", &["post"]).await;
        assert_eq!(lease.effect.attempts, tried, "it tries as it wakes");
        let offline = Outcome::Retry("offline".into());
        worker.finish(lease.claim, offline).await.unwrap();
    }
    assert_eq!(lost_how(&kernel, &project).await, "failed: offline");
}

#[tokio::test]
async fn receipts_and_settled_effects_go_after_thirty_days_and_not_before() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let (old, recent) = (CommandId::new(), CommandId::new());
    let add = async |kernel: &Kernel, command: CommandId, text: &str| {
        let params = json!({ "text": text });
        (kernel.call(person, "notes.add", Some(project.id), Some(command), params)).await
    };
    add(&kernel, old, "old").await.unwrap();
    let first = add(&kernel, recent, "recent").await.unwrap();
    eventually(|| async { notes.published.lock().unwrap().len() == 2 }).await;
    let_go(kernel, &data, &[]).await;

    // Days go by.
    let (now, day) = (now_ms(), 86_400_000_i64);
    let author = serde_json::to_string(&person).unwrap();
    let database = sqlite(&data, &project);
    for (age, command, text) in [(31, old, "old"), (29, recent, "recent")] {
        let at = now - age * day;
        let (command, text) = (command.to_string(), format!("%\"{text}\"%"));
        database
            .execute(
                "UPDATE kernel_receipts SET at = ?1 WHERE command = ?2",
                rusqlite::params![at, command],
            )
            .unwrap();
        database
            .execute(
                "UPDATE kernel_outbox SET settled_at = ?1 WHERE payload LIKE ?2",
                rusqlite::params![at, text],
            )
            .unwrap();
    }
    // An effect not yet run stays, however old: this one is due tomorrow.
    database
        .execute(
            "INSERT INTO kernel_outbox (module, kind, key, payload, state, next_at, created_at)
             VALUES ('notes', 'publish', 'later', ?1, 'pending', ?2, ?3)",
            rusqlite::params![
                format!(r#"{{"text":"later","author":{author}}}"#),
                now + day,
                now - 40 * day
            ],
        )
        .unwrap();
    drop(database);

    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let receipts = || {
        let database = sqlite(&data, &project);
        let mut statement = database
            .prepare("SELECT command FROM kernel_receipts ORDER BY at")
            .unwrap();
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap();
        rows.collect::<rusqlite::Result<Vec<_>>>().unwrap()
    };
    eventually(|| async { !receipts().contains(&old.to_string()) }).await;
    assert!(receipts().contains(&recent.to_string()));
    let effects = || {
        let database = sqlite(&data, &project);
        let mut statement = database
            .prepare("SELECT json_extract(payload, '$.text'), state FROM kernel_outbox ORDER BY id")
            .unwrap();
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .unwrap();
        rows.collect::<rusqlite::Result<Vec<_>>>().unwrap()
    };
    let left = [
        ("recent".to_owned(), "done".to_owned()),
        ("later".to_owned(), "pending".to_owned()),
    ];
    // The settled effects go in batches of their own, after the receipts.
    eventually(|| async { effects() == left }).await;

    // Within thirty days a command sent again gets its first answer and
    // runs nothing; past them, it is a new command.
    assert_eq!(add(&kernel, recent, "recent").await.unwrap(), first);
    add(&kernel, old, "old").await.unwrap();
    let listed = kernel
        .call(person, "notes.list", Some(project.id), None, Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["old", "recent", "old"]));
}

/// Sets `command`'s receipt as last written `days` ago, with the engine
/// stopped.
fn age(data: &Path, project: &ProjectSummary, command: CommandId, days: i64) {
    let at = now_ms() - days * 86_400_000;
    let aged = sqlite(data, project).execute(
        "UPDATE kernel_receipts SET at = ?1 WHERE command = ?2",
        rusqlite::params![at, command.to_string()],
    );
    assert_eq!(aged.unwrap(), 1, "{command} has a receipt");
}

fn has_receipt(data: &Path, project: &ProjectSummary, command: CommandId) -> bool {
    let kept = sqlite(data, project).query_row(
        "SELECT COUNT(*) FROM kernel_receipts WHERE command = ?1",
        [command.to_string()],
        |row| row.get::<_, i64>(0),
    );
    kept.unwrap() == 1
}

#[tokio::test]
async fn a_command_cut_short_may_have_run_for_every_resend_its_window_lets_come() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    let mut kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let cut = CommandId::new();

    // The engine stops while `stamp` acts, outside the store.
    let held = notes.stamp_held.clone().write_owned().await;
    let stamping = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, cut, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    stamping.abort();
    let _ = stamping.await;
    drop(held);

    // Its first resend comes as its window ends, seven days after it was
    // sent; the next as that one's answer is 29 days old. Each comes once
    // the Project's loop has let go of an older receipt: never this one.
    for days in [7, 29] {
        let older = CommandId::new();
        let params = json!({ "text": "older" });
        let added = kernel.call(person, "notes.add", Some(project.id), Some(older), params);
        added.await.unwrap();
        let_go(kernel, &data, &[]).await;
        age(&data, &project, cut, days);
        age(&data, &project, older, 31);

        kernel = reopen(root.path(), owner, &notes, 1).await;
        eventually(|| async { !has_receipt(&data, &project, older) }).await;
        let unsure = stamp(&kernel, owner, &project, cut, Value::Null).await;
        assert_eq!(unsure.unwrap_err().code, Code::MayHaveRun, "{days} days");
        assert_eq!(notes.stamped.load(Ordering::SeqCst), 0, "never run again");
    }

    // Thirty days past its last answer, long past its window, it goes, and
    // the same ID runs as a new command.
    let_go(kernel, &data, &[]).await;
    age(&data, &project, cut, 31);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    eventually(|| async { !has_receipt(&data, &project, cut) }).await;
    let stamped = stamp(&kernel, owner, &project, cut, Value::Null).await;
    assert_eq!(stamped.unwrap()["stamp"], 1);
}
