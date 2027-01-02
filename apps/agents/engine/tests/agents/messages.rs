use super::*;

/// Two accounts can keep one folder of journals: Usage counts a session on
/// the account and for the Task its turn ran for, and so it does where the
/// machine was told nothing, as by an engine before it could be.
#[test]
fn usage_is_the_accounts_and_the_tasks_whose_turns_ran_the_session() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let home = root.join("claude");
    let journals = home.join("projects/p");
    std::fs::create_dir_all(&journals).unwrap();
    let account = |id: &str| Harness {
        id: id.into(),
        of: Some("claude".into()),
        ..fake_with(&[("CLAUDE_CONFIG_DIR", home.to_str().unwrap())])
    };
    let agents = || Agents::new(Harnesses::new(vec![account("one"), account("two")]));
    let counted = async |world: &World, task: &Value| {
        let asked = json!({ "by_task": true, "read": true });
        let whose = json!({ "project": world.project, "id": task });
        let right = async || loop {
            let ask = world.call_in(None, world.person(), "harnesses.usage", asked.clone());
            let usage = ask.await.unwrap();
            let rows = usage["rows"].as_array().unwrap();
            assert_eq!(rows.len(), 1, "{usage}");
            if rows[0]["harness"] == "two" && rows[0]["task"] == whose {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        let told = tokio::time::timeout(Duration::from_secs(20), right()).await;
        told.expect("Usage was not told whose the session is");
    };
    across_a_restart_with(
        root,
        agents,
        async |world| {
            let on_two = json!({ "harness": "two", "text": "which session" });
            let sent = world.call(world.person(), "agents.send", on_two).await;
            let sent = sent.unwrap();
            let done = |v: &ThreadView| state(v, &sent["turn"]) == Some(TurnState::Done);
            let view = world.until(&sent["task"], done).await;
            let (session, _) = session_of(&view, &sent["turn"]);
            let line = json!({
                "type": "assistant", "sessionId": session, "requestId": "r",
                "timestamp": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
                "message": { "id": "m", "model": "gpt-5",
                    "usage": { "input_tokens": 7, "output_tokens": 1 } },
            });
            std::fs::write(journals.join("s.jsonl"), format!("{line}\n")).unwrap();
            counted(world, &sent["task"]).await;
            // One not prompted yet has the turns, and no session of its own.
            let (_, view) = world.finish(Some(&sent["task"]), "remember apples").await;
            let turn = json!(view.turns.last().unwrap().id);
            world.on_turn("agents.fork", &turn).await.unwrap();
            sent["task"].clone()
        },
        |_, _, _| {
            let store = rusqlite::Connection::open(root.join(".machine/project.sqlite3"));
            let forgot = store
                .unwrap()
                .execute("DELETE FROM harnesses_usage_runs", []);
            assert_eq!(forgot.unwrap(), 1);
        },
        async |world, task| {
            // A Project's turns are told once it opened.
            world.threads().await;
            counted(world, &task).await;
        },
    );
}

/// A session may read the files Banda keeps for the Project's messages,
/// which are in the Project's data, not its folder (ADR 0026).
#[tokio::test]
async fn a_session_may_read_the_files_kept_for_its_messages() {
    let root = tempfile::tempdir().unwrap();
    let roots = root.path().join("roots.json");
    let agents = Agents::new(harnesses_with(&[(
        "FAKE_AGENT_ROOTS",
        roots.to_str().unwrap(),
    )]));
    let world = World::new_with(root.path(), agents).await;
    ask_session(&world, None).await;
    let given: Vec<PathBuf> = serde_json::from_slice(&std::fs::read(&roots).unwrap()).unwrap();
    assert_eq!(given, [project_data(root.path()).join("files")]);
}

/// A Harness that does not advertise `sessionCapabilities.additionalDirectories`,
/// as Grok Build does not, opens and resumes its session without extra roots so
/// it does not reject the request.
#[test]
fn a_harness_without_additional_directories_gets_no_extra_roots() {
    let root = tempfile::tempdir().unwrap();
    let roots = root.path().join("roots.json");
    let make = || {
        Agents::new(harnesses_with(&[
            ("FAKE_AGENT_NO_ROOTS", "1"),
            ("FAKE_AGENT_ROOTS", roots.to_str().unwrap()),
        ]))
    };
    across_a_restart(
        root.path(),
        make,
        async |world| {
            let opened = ask_session(world, None).await;
            let given: Vec<PathBuf> =
                serde_json::from_slice(&std::fs::read(&roots).unwrap()).unwrap();
            assert!(given.is_empty(), "{given:?}");
            opened
        },
        async |world, (thread, (session, _))| {
            let (_, (again, _)) = ask_session(world, Some(&thread)).await;
            assert_eq!(session, again, "resumes the Task's session without roots");
        },
    );
}

#[tokio::test]
async fn a_message_gets_the_agents_reply() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "hello there").await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(view.thread.title, "hello there");
    assert_eq!(
        texts(&view),
        [
            "message: hello there",
            "thought: Reading the request.",
            "message: You said: hello there",
        ]
    );
    assert!(matches!(view.items[2].author, Participant::Agent(_)));
    // The turn keeps the account it ran on, its Thread's (ADR 0078).
    assert_eq!(view.turns[0].harness.as_deref(), Some("fake"));

    let project = world.kernel.project(world.project).await.unwrap();
    let events = (project.events_after(0, Default::default(), 100).await).unwrap();
    let started = events.iter().find(|e| e.kind == "turn.started").unwrap();
    assert_eq!(started.payload["harness"], "fake", "the fact says it too");
    let mut kinds: Vec<String> = events.into_iter().map(|e| e.kind).collect();
    // The Harness says its slash commands as its session opens: in the
    // turn's first offer, or in another later, as it is quick.
    let mut offered = false;
    kinds.retain(|kind| kind != "thread.offered" || !std::mem::replace(&mut offered, true));
    // Where it stands, and its row, are said after each change, when the
    // engine comes to it (ADR 0169, P4-5):
    // `where_a_task_stands_is_said_after_each_change` and
    // `a_task_s_row_is_said_whole_with_no_reader_s_own_part` have them.
    kinds.retain(|kind| kind != "thread.stands" && kind != "thread.listed");
    assert_eq!(
        kinds,
        [
            "thread.started",
            "message.posted",
            // What a Person may do in it, said as each turn moves (ADR
            // 0170, decision 2).
            "thread.can",
            "turn.started",
            "thread.can",
            "thread.offered",
            "thought.grew",
            "reply.grew",
            "turn.ended",
            "thread.can",
        ]
    );
}

/// A word of a reply finds its Thread, through the walls the kernel puts
/// around the module's tables, with the line it is in (ADR 0098,
/// decision 17).
#[tokio::test]
async fn the_words_of_a_reply_find_its_thread_with_their_line() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let done = |sent: &Value| {
        let turn = sent["turn"].clone();
        move |v: &ThreadView| state(v, &turn) == Some(TurnState::Done)
    };
    let sent = world.send(None, "Посади ёлку у дома").await;
    world.until(&sent["task"], done(&sent)).await;
    let other = world.send(None, "something else").await;
    world.until(&other["task"], done(&other)).await;
    let search = |words: &str| {
        let words = json!({ "words": words });
        world.call(world.person(), "agents.search", words)
    };
    let found = search("said елку").await.unwrap();
    let found = found.as_array().unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["thread"], sent["task"]);
    assert_eq!(found[0]["snippet"], "You said: Посади ёлку у дома");
    assert_eq!(
        found[0]["hits"],
        json!([{ "from": 4, "to": 8 }, { "from": 17, "to": 21 }])
    );
    let view = world.thread(&sent["task"]).await;
    let reply = view.items.last().unwrap();
    assert_eq!(found[0]["item"], json!(reply.id));
    assert_eq!(found[0]["at"], json!(reply.at));
    // The start of a word finds it, in the other Thread only.
    let other_found = search("some").await.unwrap();
    assert_eq!(other_found[0]["thread"], other["task"]);
    assert_eq!(other_found.as_array().unwrap().len(), 1);
    assert_eq!(search("zed").await.unwrap(), json!([]));
}

/// An Agent searches its Project's messages with its tool `search`, and
/// reads the message a hit names whole with `read` (#4898).
#[tokio::test]
async fn an_agent_finds_a_message_and_reads_it_whole() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "the heron nests by the mill").await;
    let words = json!({ "words": "heron mill" });
    let found = world.call(world.agent(), "agents.search", words).await;
    let found = found.unwrap();
    assert_eq!(found.as_array().unwrap().len(), 1, "{found:?}");
    assert_eq!(found[0]["thread"], json!(task));
    let ask = json!({ "task": task, "entry": found[0]["item"] });
    let whole = world.call(world.agent(), "agents.entries", ask).await;
    let whole = whole.unwrap();
    let said = view
        .items
        .iter()
        .find(|item| json!(item.id) == found[0]["item"]);
    assert!(said.is_some(), "the hit is an entry of that Task");
    assert!(
        (whole["whole"]["body"]["text"].as_str().unwrap()).contains("heron nests by the mill"),
        "{whole}"
    );
}

/// Once a Person takes a message back before it runs, its Thread shows it
/// nowhere, and the search finds it nowhere either.
#[tokio::test]
async fn a_message_taken_back_is_found_no_more() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let taken = world.send(Some(&wait["task"]), "a walrus after all").await;
    let search = || {
        let words = json!({ "words": "walrus" });
        world.call(world.person(), "agents.search", words)
    };
    let found = search().await.unwrap();
    assert_eq!(found.as_array().unwrap().len(), 1, "while it waits");
    world
        .on_turn("agents.withdraw", &taken["turn"])
        .await
        .unwrap();
    assert_eq!(search().await.unwrap(), json!([]));
}

/// A Thread its Person deleted is found no more, and the others are
/// (ADR 0098, decisions 14 and 17).
#[tokio::test]
async fn a_deleted_thread_is_found_no_more() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (gone, _) = world.finish(None, "remember the heron").await;
    let (kept, _) = world.finish(None, "the heron again").await;
    let search = || {
        let words = json!({ "words": "heron" });
        world.call(world.person(), "agents.search", words)
    };
    assert_eq!(search().await.unwrap().as_array().unwrap().len(), 2);
    let person = world.person();
    world.archive(person, &gone, true).await.unwrap();
    world.delete(person, &gone).await.unwrap();
    let found = search().await.unwrap();
    let threads: Vec<&Value> = found
        .as_array()
        .unwrap()
        .iter()
        .map(|f| &f["thread"])
        .collect();
    assert_eq!(threads, [&kept]);
}

#[tokio::test]
async fn an_account_counts_its_threads_now_its_last_turn_and_its_turns_since() {
    let root = tempfile::tempdir().unwrap();
    let second = Harness {
        id: "fake-b".into(),
        ..fake_with(&[])
    };
    let agents = Agents::new(Harnesses::new(vec![fake_with(&[]), second]));
    let world = World::new_with(root.path(), agents).await;
    let done = async |sent: Value| {
        world
            .until(&sent["task"], |v| {
                state(v, &sent["turn"]) == Some(TurnState::Done)
            })
            .await
    };
    let first = world.send(None, "one").await;
    done(first.clone()).await;
    done(world.send(Some(&first["task"]), "two").await).await;
    let on_b = json!({ "harness": "fake-b", "text": "three" });
    let other = world
        .call(world.person(), "agents.send", on_b)
        .await
        .unwrap();
    let view = done(other.clone()).await;
    // An archived Thread is not one of the account's now; its turns count.
    world
        .archive(world.person(), &other["task"], true)
        .await
        .unwrap();

    let accounts = async |since: i64| {
        let asked = json!({ "since": since });
        let uses = world.call(world.person(), "agents.accounts", asked).await;
        let uses = uses.unwrap();
        let uses = uses.as_array().unwrap().clone();
        uses.into_iter()
            .map(|u| {
                let name = u["harness"].as_str().unwrap().to_owned();
                (
                    name,
                    u["threads"].clone(),
                    u["turns"].clone(),
                    u["last"].clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    let all = accounts(0).await;
    let names: Vec<_> = all.iter().map(|(name, ..)| name.as_str()).collect();
    assert_eq!(names, ["fake", "fake-b"]);
    assert_eq!((&all[0].1, &all[0].2), (&json!(1), &json!(2)));
    assert_eq!((&all[1].1, &all[1].2), (&json!(0), &json!(1)));
    let began = view.turns[0].started.unwrap();
    assert_eq!(all[1].3, json!(began), "its latest turn began then");

    let later = accounts(began + 60_000).await;
    assert_eq!(later[0].2, json!(0), "no turn began since");
    assert_eq!(later[0].1, json!(1), "its Tasks stay");
}

/// A Person's message may answer another of its Task (#2742, row 68): it
/// keeps which, its fact says it, and its Harness reads that one's first
/// line before it. One that names a message of another Task, or none, is
/// refused and posts nothing; so is a new Task's first message.
#[tokio::test]
async fn a_reply_names_a_message_of_its_task_and_its_harness_reads_it_first() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let first = |view: &ThreadView| view.items[0].id;
    let (thread, view) = world.finish(None, "the plan\nits second line").await;
    let answered = first(&view);
    let (_, other) = world.finish(None, "another Task").await;
    let posted = world.facts("message.posted").await.len();
    let reply = |to: Value| json!({ "thread": thread, "text": "seats", "replies": to });
    for to in [json!(first(&other)), json!(ItemId::new())] {
        let refused = world.call(person, "agents.send", reply(to)).await;
        let refused = refused.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{refused:?}");
        assert_eq!(
            refused.message,
            "A reply answers a message of the same Task."
        );
    }
    let new = json!({ "harness": world.harness, "text": "seats", "replies": answered });
    let refused = world.call(person, "agents.send", new).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
    assert_eq!(world.facts("message.posted").await.len(), posted);

    let sent = world
        .call(person, "agents.send", reply(json!(answered)))
        .await;
    let sent = sent.unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let item = (view.items.iter())
        .find(|item| json!(item.id) == sent["item"])
        .unwrap();
    let Body::Message { replies, .. } = &item.body else {
        panic!("a message: {item:?}");
    };
    assert_eq!(*replies, Some(answered));
    let facts = world.facts("message.posted").await;
    assert_eq!(facts.last().unwrap().payload["replies"], json!(answered));
    let read = last_reply(&view);
    assert!(read.contains("In reply to:\n> the plan\n\nseats"), "{read}");

    // A fork's copy answers the copy of what it answered: forked at a
    // later turn whose reply the fake Harness names.
    let (_, later) = world.finish(Some(&thread), "remember seats").await;
    let at = later.turns.last().unwrap().id;
    let forked = world.call(person, "agents.fork", json!({ "turn": at }));
    let fork = world.thread(&forked.await.unwrap()["thread"]).await;
    let copy = |said: &str| {
        let found = fork
            .items
            .iter()
            .find(|item| matches!(&item.body, Body::Message { text, .. } if text == said));
        found.unwrap_or_else(|| panic!("{said}: {:?}", fork.items))
    };
    let Body::Message { replies, .. } = &copy("seats").body else {
        unreachable!()
    };
    assert_eq!(*replies, Some(copy("the plan\nits second line").id));
}

/// A word of a newer window that this engine does not know, as `replies`
/// is to an engine from before it, is passed over: the message is sent,
/// and nothing of it is lost but that word (#2742, row 68).
#[tokio::test]
async fn a_send_with_a_word_this_engine_does_not_know_is_sent() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let newer = json!({ "thread": thread, "text": "still here", "a_newer_word": "x" });
    let sent = world
        .call(world.person(), "agents.send", newer)
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert!(
        texts(&view)
            .iter()
            .any(|text| text == "message: still here"),
        "{view:?}"
    );
}

/// A Person's reaction to a message is a field of it, which `item.reacted`
/// says, and it starts no turn: the next turn's Agent reads it once, and
/// one taken back says nothing. Only a Person reacts, with one of the six
/// (#2742, rows 68 and 81).
#[tokio::test]
async fn a_reaction_starts_no_turn_and_the_next_turn_reads_it_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, view) = world.finish(None, "the plan\nits second line").await;
    let reply = (view.items.iter().rev())
        .find(|item| item.author != person && matches!(item.body, Body::Message { .. }))
        .unwrap()
        .id;
    let react = |emoji: &str, on: bool| json!({ "thread": thread, "item": reply, "emoji": emoji, "on": on });
    for (emoji, on) in [("👍", true), ("🎉", true), ("🎉", false)] {
        world
            .call(person, "agents.react", react(emoji, on))
            .await
            .unwrap();
    }
    // An Agent answers in words, and a seventh is no reaction.
    let agent = Participant::Agent(world.listed(&thread).await.agent);
    let refused = world.call(agent, "agents.react", react("👍", true)).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert_eq!(
        refused.message,
        "A reaction is a Person's gesture; an Agent answers in words."
    );
    let refused = world.call(person, "agents.react", react("🦄", true)).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);

    let now = world.thread(&thread).await;
    assert_eq!(
        now.turns.len(),
        view.turns.len(),
        "a reaction starts no turn"
    );
    let item = now.items.iter().find(|item| item.id == reply).unwrap();
    let Body::Message { reactions, .. } = &item.body else {
        panic!("a message: {item:?}");
    };
    let set: Vec<_> = (reactions.iter())
        .map(|one| (one.by, one.emoji.as_str()))
        .collect();
    assert_eq!(set, [(person, "👍")]);
    let facts = world.facts("item.reacted").await;
    assert_eq!(facts.len(), 3);
    assert_eq!(
        facts[0].payload,
        json!({ "item": reply, "emoji": "👍", "on": true })
    );

    // The next turn reads it, and the one after it not again.
    let (_, view) = world.finish(Some(&thread), "go on").await;
    let read = last_reply(&view);
    let said = "since you last read their reactions. It is no request:\n\
                - 👍 to: You said: the plan\n\ngo on";
    assert!(read.contains(said), "{read}");
    let (_, view) = world.finish(Some(&thread), "and then").await;
    let read = last_reply(&view);
    assert!(!read.contains("reacted"), "{read}");
}
