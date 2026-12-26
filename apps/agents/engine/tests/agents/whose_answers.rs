use super::*;

/// The answer of another Project's Task, and Banda's word of a message that
/// came to nothing, are theirs whose Agent sent it, with no turn at work too,
/// though another member's turn ran there since, and though its Task went to
/// another Project of the machine. Where whose it is was not kept and several
/// had turns there, it opens no turn: the Agent reads it before the next
/// message (#5369).
#[test]
fn what_comes_of_a_message_to_another_project_is_theirs_who_sent_it() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, [project, home, there]) = first.block_on(async {
        let work = World::new(root).await;
        let (home, _) = work.beside("Home").await;
        let (there, _) = work.beside("There").await;
        let hold = json!({ "project": work.project, "says": "hold" });
        (home.call(home.person(), "agents.set_inbound", hold).await).unwrap();
        (work.owner, [work.project, home.project, there.project])
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    let ann = PersonId::new();
    roles::write_role(&root.join(".machine"), owner, ann, json!("member"));

    runtime().block_on(async {
        let work = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let (home, there) = (work.of(home), work.of(there));
        // The owner's Agent asks a Task of Home with no turn at work, which is
        // held there; then Ann's turn runs in its Task.
        let asks = async || {
            let (b, _) = home.finish(None, "hi there").await;
            let (a, view) = work.finish(None, "mine").await;
            let ask = json!({ "thread": b, "project": home.project, "text": "count" });
            let held = work.call(agent_of(&view), "agents.send", ask).await;
            assert_eq!(held.unwrap()["held"], json!(true));
            let hers = work.write(Participant::Person(ann), Some(&a), "hello");
            work.ended(&hers.await.unwrap()).await;
            (a, b)
        };
        let decides = async |b: &Value, choice: &str| {
            let view = home.until(b, asking).await;
            home.answer(open_question(&view).unwrap().id, choice).await;
        };
        // Whose the third turn of `a` is, in `at`.
        let third = async |at: &World, a: &Value| {
            let view = at.until(a, settled(3)).await;
            let person = store_in(root, at.project).0.query_row(
                "SELECT person FROM agents_turns WHERE id = ?1",
                [view.turns[2].id.to_string()],
                |row| row.get::<_, Option<String>>(0),
            );
            person.unwrap()
        };
        let owners = Some(owner.to_string());

        for choice in ["in", "refuse"] {
            let (a, b) = asks().await;
            decides(&b, choice).await;
            assert_eq!(third(&work, &a).await, owners, "{choice}");
        }

        let (a, b) = asks().await;
        let moved = work.move_to(work.person(), &a, there.project).await;
        moved.unwrap();
        decides(&b, "in").await;
        assert_eq!(third(&there, &a).await, owners);

        // As one sent before it was kept.
        for (choice, says) in [
            ("in", "answers what you wrote to it"),
            ("refuse", " was refused by its Person."),
        ] {
            let (a, b) = asks().await;
            let kept = store_in(root, project).0.execute(
                "DELETE FROM agents_asked WHERE thread = ?1",
                [a.as_str().unwrap()],
            );
            assert_eq!(kept.unwrap(), 1);
            work.archive(work.person(), &a, true).await.unwrap();
            decides(&b, choice).await;
            let told = |v: &ThreadView| agent_reads(v).iter().any(|read| read.contains(says));
            let view = work.until(&a, told).await;
            assert_eq!(view.turns.len(), 2, "{choice}");
            // It is seen to have come.
            assert!(!work.listed(&a).await.is_archived(), "{choice}");
            if choice == "in" {
                let line = " of Project \"Home\" tells you: ";
                assert!(notices(&view).iter().any(|said| said.contains(line)));
            }
        }
    });
}
