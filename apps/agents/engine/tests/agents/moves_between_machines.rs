use super::*;

/// Two engines, neither keeping the other's sessions. The older tab has
/// entries of its own. The latest one has yet to ask its first question.
#[tokio::test]
async fn a_machine_takes_the_side_chats_with_their_own_history_and_images() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let old = here.side_chat(&task).await.unwrap();
    let image = here
        .attach(here.person(), "image/png", PNG, None)
        .await
        .unwrap();
    let ask = json!({ "thread": old, "text": "remember pears", "images": [image["id"]] });
    let sent = here.call(here.person(), "agents.send", ask).await.unwrap();
    here.ended(&sent).await;
    here.finish(Some(&task), "remember grapes").await;
    let latest = here.side_chat(&task).await.unwrap();
    assert_ne!(old, latest);
    let alone = json!({ "thread": old });
    let alone = here.call(here.person(), "agents.pack_task", alone).await;
    assert_eq!(alone.unwrap_err().code, Code::Conflict);

    move_across(&here, &there, &task).await.unwrap();
    assert!(here.all_listed().await.is_empty());
    assert_eq!(there.all_listed().await, std::slice::from_ref(&task));
    assert_eq!(there.side_chat(&task).await.unwrap(), latest);
    for tab in [&old, &latest] {
        assert_eq!(json!(there.thread(tab).await.side_of), task);
        let gone = here
            .call(here.person(), "agents.task", json!({ "thread": tab }))
            .await;
        assert_eq!(gone.unwrap_err().code, Code::NotFound);
    }
    let id = json!({ "image": image["id"] });
    let bytes = there
        .call(there.person(), "agents.image", id)
        .await
        .unwrap();
    assert_eq!(BASE64.decode(bytes["data"].as_str().unwrap()).unwrap(), PNG);

    let (_, first) = ask_read(&there, &old).await;
    assert!(first.contains("[Person] remember apples"), "{first}");
    assert!(
        first.contains("[Side chat] [Person] remember pears"),
        "{first}"
    );
    assert!(!first.contains("grapes"), "{first}");
    let (_, second) = ask_read(&there, &latest).await;
    assert!(second.contains("[Person] remember grapes"), "{second}");
    assert!(!second.contains("pears"), "{second}");
    let (_, main) = ask_read(&there, &task).await;
    assert!(main.contains("[Person] remember grapes"), "{main}");
    assert!(!main.contains("pears"), "{main}");
}

/// Opening a tab after packing must leave the Task in place. A tab that
/// went on at the destination also prevents giving that copy back.
#[tokio::test]
async fn a_side_chat_changed_at_either_machine_keeps_the_whole_group_there() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let side = here.side_chat(&task).await.unwrap();
    here.finish(Some(&side), "remember pears").await;
    here.finish(Some(&task), "remember grapes").await;
    let packed = carry(&here, &there, &task).await;
    let unpack = unpacking(&packed, Some("m1pro"));
    there
        .call(there.person(), "agents.unpack_task", unpack)
        .await
        .unwrap();

    let latest = here.side_chat(&task).await.unwrap();
    assert_ne!(latest, side);
    let leave = json!({ "move": packed["move"], "project": there.project, "machine": "studio" });
    let refused = here.call(here.person(), "agents.leave_task", leave).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    assert_eq!(here.side_chat(&task).await.unwrap(), latest);
    assert_eq!(json!(here.thread(&side).await.side_of), task);

    there.finish(Some(&side), "one more").await;
    let back = json!({ "move": packed["move"] });
    let refused = there.call(there.person(), "agents.give_back", back).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    assert!(there.lists(&task).await);
    assert!(texts(&there.thread(&side).await).contains(&"message: one more".to_owned()));
}

/// With no change on the receiving machine, the move may be undone. An
/// edit to the source tab alone is enough to cancel its departure.
#[tokio::test]
async fn a_machine_gives_the_side_chats_back_when_a_tab_went_on_at_home() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let side = here.side_chat(&task).await.unwrap();
    let packed = carry(&here, &there, &task).await;
    let unpack = unpacking(&packed, Some("m1pro"));
    there
        .call(there.person(), "agents.unpack_task", unpack)
        .await
        .unwrap();
    assert_eq!(json!(there.thread(&side).await.side_of), task);
    here.finish(Some(&side), "remember pears").await;
    let leave = json!({ "move": packed["move"], "project": there.project, "machine": "studio" });
    let refused = here.call(here.person(), "agents.leave_task", leave).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    let back = json!({ "move": packed["move"] });
    there
        .call(there.person(), "agents.give_back", back)
        .await
        .unwrap();
    assert!(!there.lists(&task).await);
    let gone = there
        .call(there.person(), "agents.task", json!({ "thread": side }))
        .await;
    assert_eq!(gone.unwrap_err().code, Code::NotFound);
    assert_eq!(here.side_chat(&task).await.unwrap(), side);
    // It never came to stay, so whoever brought it wrote in no Task there.
    let kept =
        store_of(b.path()).query_row("SELECT COUNT(*) FROM agents_wrote", [], |row| row.get(0));
    assert_eq!(kept, Ok(0));
    let (_, view) = here.finish(Some(&side), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: apples, pears.");
}

/// Who wrote the message "remember apples" in `task`, as `world` has it.
async fn who_asked(world: &World, task: &Value) -> Participant {
    let items = world.thread(task).await.items;
    let asked = items
        .iter()
        .find(|item| matches!(&item.body, Body::Message { text, .. } if text == "remember apples"));
    asked.unwrap().author
}

/// Move `packed` with its bytes, as they came to `to`, saying `to_be` where
/// they said `from`, as long as it was.
fn forged(root: &Path, to: &World, packed: &Value, from: PersonId, to_be: PersonId) -> Value {
    use sha2::Digest;
    let moves = store_in(root, to.project).1.join("moves");
    let part = moves.join(format!("{}.tar.part", packed["move"].as_str().unwrap()));
    let mut bytes = std::fs::read(&part).unwrap();
    let (from, to_be) = (from.to_string(), to_be.to_string());
    for at in 0..bytes.len() - from.len() {
        if bytes[at..].starts_with(from.as_bytes()) {
            bytes[at..at + from.len()].copy_from_slice(to_be.as_bytes());
        }
    }
    std::fs::write(&part, &bytes).unwrap();
    json!({ "move": packed["move"], "sha256": format!("{:x}", sha2::Sha256::digest(&bytes)) })
}

/// A Task that a Project of this machine packed keeps its Persons as it lands
/// in another. All else is its bringer's, whatever Project it says it is from.
/// One this engine does not know it packed is packed again.
#[test]
fn a_task_keeps_its_persons_only_as_a_project_of_this_machine_packed_it() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let ann = PersonId::new();
    let by = Participant::Person(ann);
    let asks = async |world: &World| {
        let task = world.write(by, None, "remember apples").await.unwrap();
        world.ended(&task).await;
        task["task"].clone()
    };
    let lands = async |at: &World, by, ask| at.call(by, "agents.unpack_task", ask).await;
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    roles::write_role(&root.join(".machine"), owner, ann, json!("member"));

    let second = tokio::runtime::Runtime::new().unwrap();
    let (home, before) = second.block_on(async {
        let world = opened_as(root, owner, project).await;
        let (home, _) = world.beside("Home").await;
        let task = asks(&world).await;
        let packed = carry(&world, &home, &task).await;
        let ask = unpacking(&packed, None);
        let walled = home.by_pass(world.person(), "agents.unpack_task", ask.clone());
        assert_eq!(walled.await.unwrap_err().code, Code::Forbidden);
        lands(&home, world.person(), ask).await.unwrap();
        assert_eq!(who_asked(&home, &task).await, by, "as it was packed");

        // Her bytes say that the owner wrote it.
        let task = asks(&world).await;
        let packed = carry(&world, &home, &task).await;
        let hers = forged(root, &home, &packed, ann, owner);
        let refused = lands(&home, by, unpacking(&hers, None));
        assert_eq!(refused.await.unwrap_err().code, Code::NotFound);
        let came = lands(&home, by, unpacking(&hers, Some("m1pro")));
        came.await.unwrap();
        assert_eq!(who_asked(&home, &task).await, by, "as she brought it");

        // Into the Project that packed it, once it is gone there.
        let task = asks(&world).await;
        let packed = carry(&world, &world, &task).await;
        world.archive(by, &task, true).await.unwrap();
        world.delete(by, &task).await.unwrap();
        let came = lands(&world, world.person(), unpacking(&packed, None));
        came.await.unwrap();
        assert_eq!(who_asked(&world, &task).await, by, "back where it was");

        let task = asks(&world).await;
        (home.project, (carry(&world, &home, &task).await, task))
    });
    second.shutdown_timeout(Duration::from_secs(5));
    let_go(root);

    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let world = opened_as(root, owner, project).await;
        let (home, (packed, task)) = (world.of(home), before);
        let came = lands(&home, world.person(), unpacking(&packed, None));
        assert_eq!(came.await.unwrap_err().code, Code::NotFound);
        assert!(!home.lists(&task).await);
        let packed = carry(&world, &home, &task).await;
        let came = lands(&home, world.person(), unpacking(&packed, None));
        came.await.unwrap();
        assert_eq!(who_asked(&home, &task).await, by, "packed again");
    });
}

/// Nor is one packed on another machine from here, though a Project here has
/// the ID of its own, as on a machine restored from a backup: that machine's
/// Persons are not this one's, nor is a Task it wrote to there.
#[tokio::test]
async fn a_task_of_another_machine_is_its_bringers_though_a_project_here_has_that_id() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (home, _) = here.beside("Home").await;
    for (named, folder) in [(&home, "Home again"), (&here, "Work again")] {
        let file = named.backup(a.path()).await;
        let restored = there.of(named.project);
        let restored = restored.restore(file, b.path().join(folder), false).await;
        let (beside, _) = restored.finish(None, "remember apples").await;
        let (task, agent) = restored.at_work().await;
        let tell = json!({ "thread": beside, "project": restored.project, "text": "noted" });
        restored.call(agent, "agents.tell", tell).await.unwrap();
        restored.rests(&task).await;
        let before = restored.thread(&task).await;
        assert_eq!(before.items[0].author, there.person());
        assert_eq!(sent_named(&before), [(None, None)]);
        move_across(&restored, &here, &task).await.unwrap();
        let came = here.thread(&task).await;
        assert_eq!(came.items[0].author, here.person());
        let to = sent_to(&came);
        let left = (Some(named.project), Some("m1pro"));
        assert_eq!((to.project, to.machine.as_deref()), left);

        // So by one kept to the Project it lands in, as a machine that
        // carries a Task here is.
        let packed = carry(&restored, &here, &beside).await;
        let came = here.by_pass(
            here.person(),
            "agents.unpack_task",
            unpacking(&packed, Some("m1pro")),
        );
        came.await.unwrap();
        assert_eq!(who_asked(&here, &beside).await, here.person());
    }
}

/// A Task of another machine that an Agent began, for nobody it says, is its
/// bringer's here, though it names a Task and an Agent of the owner's here as
/// its own.
#[test]
fn a_task_that_an_agent_began_elsewhere_stands_as_its_bringer() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (root, ann) = (a.path(), PersonId::new());
    let before = async |world: &World| world.finish(None, "remember apples").await.0;
    let between = |owner, _, _: &Value| {
        roles::write_role(&root.join(".machine"), owner, ann, json!("member"));
    };
    let agents = || Agents::new(harnesses());
    across_a_restart_with(root, agents, before, between, async |here, owners| {
        let there = World::new(b.path()).await;
        let (task, _) = there.finish(None, "hello").await;
        let author = json!(agent_of(&here.thread(&owners).await)).to_string();
        let claims = "UPDATE agents_threads SET author = ?2, parent = ?3, person = NULL
             WHERE id = ?1";
        let sql = store_in(b.path(), there.project).0;
        let claims = sql.execute(claims, [task.as_str(), Some(&author), owners.as_str()]);
        assert_eq!(claims.unwrap(), 1);

        let packed = carry(&there, here, &task).await;
        let by = Participant::Person(ann);
        let came = here.call(by, "agents.unpack_task", unpacking(&packed, Some("m1pro")));
        came.await.unwrap();
        let whose = "SELECT person FROM agents_threads WHERE id = ?1";
        let sql = store_in(root, here.project).0;
        let whose = sql.query_row(whose, [task.as_str()], |row| {
            row.get::<_, Option<String>>(0)
        });
        assert_eq!(whose.unwrap(), Some(ann.to_string()));
    });
}

/// A tab at work holds the whole move. On arrival a message sent along
/// with the Task is never posted in its side chat. Only the queues the
/// move itself held are released by its final acknowledgement.
#[tokio::test]
async fn a_machine_takes_the_side_queues_and_releases_only_what_the_move_held() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let slow = here.side_chat(&task).await.unwrap();
    let turn = here.send(Some(&slow), "wait").await;
    here.until(&slow, |v| {
        state(v, &turn["turn"]) == Some(TurnState::Running)
    })
    .await;
    let packing = here
        .call(here.person(), "agents.pack_task", json!({"thread": task}))
        .await;
    assert_eq!(packing.unwrap_err().code, Code::Conflict);
    let stopped = here.send(Some(&slow), "I stopped this").await;
    let stop = json!({"turn": turn["turn"]});
    here.call(here.person(), "agents.stop", stop).await.unwrap();
    assert!(here.ended(&turn).await.held);

    here.finish(Some(&task), "remember grapes").await;
    let open = here.side_chat(&task).await.unwrap();
    here.finish(Some(&open), "remember pears").await;
    let waits = waiting_turn(a.path(), &here, &open);
    let packed = carry(&here, &there, &task).await;
    let id = &packed["move"];
    let unpack =
        json!({"move":id,"sha256":packed["sha256"],"from":"m1pro","message":"for the Task alone"});
    let landed = there
        .call(there.person(), "agents.unpack_task", unpack)
        .await
        .unwrap();
    assert_eq!(landed["words"], true);
    let main = there.thread(&task).await;
    let note = json!({"task":task,"turn":main.turns.last().unwrap().id});
    assert!(main.held && there.thread(&open).await.held);
    for tab in [&slow, &open] {
        assert!(
            !texts(&there.thread(tab).await)
                .join(" ")
                .contains("for the Task alone")
        );
    }
    // Another machine, with a name too long to be kept too.
    let studio = "the studio's big machine under the desk";
    let leave = json!({"move":id,"project":there.project,"machine":studio,"words":true});
    here.call(here.person(), "agents.leave_task", leave)
        .await
        .unwrap();
    let on = json!({"move": id});
    there
        .call(there.person(), "agents.moved_on", on)
        .await
        .unwrap();
    assert!(!there.ended(&note).await.held);
    let after = there.thread(&slow).await;
    assert!(after.held);
    assert_eq!(state(&after, &stopped["turn"]), Some(TurnState::Queued));
    let after = there
        .until(&open, |v| state(v, &waits) == Some(TurnState::Done))
        .await;
    assert!(!after.held);
}

/// If the first acknowledgement went missing, a retry of the same
/// group on a different engine must not duplicate a notice or a tab.
/// A late give-back of the first landing does not remove the second.
#[tokio::test]
async fn a_machine_takes_the_side_chats_again_when_the_first_landing_was_not_heard() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let side = here.side_chat(&task).await.unwrap();
    here.finish(Some(&side), "remember pears").await;
    let first = carry(&here, &there, &task).await;
    let unpack =
        json!({"move":first["move"],"sha256":first["sha256"],"from":"m1pro","on":"devbox"});
    there
        .call(there.person(), "agents.unpack_task", unpack)
        .await
        .unwrap();
    let before = texts(&there.thread(&side).await);
    move_across(&here, &there, &task).await.unwrap();
    let late = json!({"move":first["move"]});
    there
        .call(there.person(), "agents.give_back", late)
        .await
        .unwrap();
    assert_eq!(there.side_chat(&task).await.unwrap(), side);
    assert_eq!(texts(&there.thread(&side).await), before);
    assert!(here.all_listed().await.is_empty());
}

/// A copy that the version before let land, whose answer was lost, says of
/// some it names that they are nobody's, or another machine's Person's. The
/// same move come again goes on with it, and it is wholly its bringer's from
/// then on; one another brought, or that went on here, stays as it is.
#[tokio::test]
async fn a_machine_goes_on_with_a_move_that_the_version_before_let_land() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let side = here.side_chat(&task).await.unwrap();
    here.finish(Some(&side), "remember pears").await;
    let someday = json!({ "thread": task, "someday": true });
    let asked = here.call(here.person(), "agents.later", someday).await;
    asked.unwrap();
    let land = async |ask: &dyn Fn(&mut Value)| {
        let packed = carry(&here, &there, &task).await;
        let mut unpack = unpacking(&packed, Some("m1pro"));
        ask(&mut unpack);
        there
            .call(there.person(), "agents.unpack_task", unpack)
            .await
    };
    land(&|_| ()).await.unwrap();

    let sql = store_in(b.path(), there.project).0;
    let as_before = || {
        for (table, whose) in [("agents_turns", "thread"), ("agents_threads", "id")] {
            let nobodys = format!("UPDATE {table} SET person = NULL WHERE {whose} IN (?1, ?2)",);
            sql.execute(&nobodys, [task.as_str(), side.as_str()])
                .unwrap();
        }
        let put_off = "UPDATE agents_views SET later = json_set(later, '$.by.id', ?2)
             WHERE thread = ?1 AND later IS NOT NULL";
        let named = [task.as_str().unwrap(), &here.owner.to_string()];
        assert_eq!(sql.execute(put_off, named).unwrap(), 1);
    };
    let whose = || {
        let all = "SELECT person FROM agents_turns WHERE thread IN (?1, ?2)
             UNION ALL SELECT person FROM agents_threads WHERE id IN (?1, ?2)
             UNION ALL SELECT later ->> '$.by.id' FROM agents_views
             WHERE thread = ?1 AND later IS NOT NULL";
        let mut all = sql.prepare(all).unwrap();
        let named = [task.as_str(), side.as_str()];
        let rows = all.query_map(named, |row| row.get::<_, Option<String>>(0));
        rows.unwrap().collect::<Result<Vec<_>, _>>().unwrap()
    };
    let theirs = vec![Some(there.owner.to_string()); whose().len()];
    assert_eq!(whose(), theirs, "as it lands now");

    as_before();
    let left = whose();
    assert_ne!(left, theirs);
    // With other words it is another move.
    let refused = land(&|ask| ask["message"] = json!("start here")).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    assert_eq!(whose(), left, "refused, it stays as it was");
    // One that another brought is theirs.
    let ann = Participant::Person(PersonId::new());
    let brought = |by: Participant| {
        let line = "UPDATE agents_items SET author = ?2
             WHERE rowid = (SELECT max(rowid) FROM agents_items WHERE thread = ?1)";
        let by = json!(by).to_string();
        let one = sql.execute(line, [task.as_str(), Some(&by)]).unwrap();
        assert_eq!(one, 1);
    };
    brought(ann);
    assert_eq!(land(&|_| ()).await.unwrap_err().code, Code::Conflict);
    assert_eq!(whose(), left, "another's");
    brought(there.person());

    move_across(&here, &there, &task).await.unwrap();
    assert_eq!(whose(), theirs);
    assert!(!here.lists(&task).await);
    there.finish(Some(&side), "what do you remember?").await;
}

/// A new tab has no row in the first receipt. It must still protect the
/// whole Task, even before anyone writes in it.
#[tokio::test]
async fn a_machine_checks_the_tabs_opened_after_the_first_landing() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let side = here.side_chat(&task).await.unwrap();
    here.finish(Some(&side), "remember pears").await;
    here.finish(Some(&task), "remember grapes").await;
    let land = async || {
        let packed = carry(&here, &there, &task).await;
        let ask = unpacking(&packed, Some("m1pro"));
        let came = there.call(there.person(), "agents.unpack_task", ask).await;
        (packed["move"].clone(), came)
    };
    let (id, first) = land().await;
    first.unwrap();
    let added = there.side_chat(&task).await.unwrap();
    assert_ne!(added, side);
    let (_, retry) = land().await;
    assert_eq!(retry.unwrap_err().code, Code::Conflict);
    let back = there
        .call(there.person(), "agents.give_back", json!({"move":id}))
        .await;
    assert_eq!(back.unwrap_err().code, Code::Conflict);
    assert_eq!(there.side_chat(&task).await.unwrap(), added);
    assert!(texts(&there.thread(&side).await).contains(&"message: remember pears".to_owned()));
    assert!(here.lists(&task).await);
}

/// Only the complete group in the current move format can land. The
/// public calls refuse an older package, a duplicate tab or a side chat
/// presented as the Task. In each case nothing was written.
#[tokio::test]
async fn a_machine_refuses_another_version_or_a_side_chat_with_the_wrong_owner() {
    use sha2::{Digest, Sha256};
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, parent) = here.finish(None, "remember apples").await;
    let side = here.side_chat(&task).await.unwrap();
    let packed = here
        .call(here.person(), "agents.pack_task", json!({"thread":task}))
        .await
        .unwrap();
    let ask = json!({"move":packed["move"],"at":0});
    let piece = here
        .call(here.person(), "agents.packed", ask)
        .await
        .unwrap();
    assert_eq!(piece["more"], false);
    let bytes = BASE64.decode(piece["data"].as_str().unwrap()).unwrap();
    let mut tar = tar::Archive::new(bytes.as_slice());
    let first = tar.entries().unwrap().next().unwrap().unwrap();
    assert_eq!(first.path().unwrap(), Path::new("thread.json"));
    let whole: Value = serde_json::from_reader(first).unwrap();
    // A row of who asked belongs to its own tab's turn, not even
    // another member's. Only the tab's times go with it.
    let with_row = |table: &str, row: Value| {
        let mut carried = whole.clone();
        let data = carried["tabs"][1]["rows"].as_array_mut().unwrap();
        let found = data.iter_mut().find(|t| t["table"] == table).unwrap();
        assert_eq!(
            found["columns"].as_array().unwrap().len(),
            row.as_array().unwrap().len()
        );
        found["rows"] = json!([row]);
        carried
    };
    let other_turn = with_row(
        "agents_askers",
        json!([{"text":parent.turns[0].id}, {"text":"{}"}, "null"]),
    );
    let other_wait = with_row(
        "agents_waits",
        json!([{"text":side}, {"text":"agents"}, {"text":task}, {"integer":0},
               "null", "null", "null", "null", "null", "null", {"integer":0},
               "null", "null", "null", {"integer":0}, "null"]),
    );
    let mut old = whole.clone();
    old["version"] = json!(3);
    let mut duplicate = whole.clone();
    duplicate["tabs"]
        .as_array_mut()
        .unwrap()
        .push(whole["tabs"][1].clone());
    let mut wrong = whole;
    wrong["tabs"].as_array_mut().unwrap().swap(0, 1);
    for one in [old, duplicate, wrong, other_turn, other_wait] {
        let said = serde_json::to_vec(&one).unwrap();
        let mut tar = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(said.len() as u64);
        header.set_mode(0o600);
        header.set_cksum();
        tar.append_data(&mut header, "thread.json", said.as_slice())
            .unwrap();
        let bytes = tar.into_inner().unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let piece = json!({"move":id,"at":0,"data":BASE64.encode(&bytes)});
        there
            .call(there.person(), "agents.take_piece", piece)
            .await
            .unwrap();
        let unpack =
            json!({"move":id,"sha256":format!("{:x}",Sha256::digest(&bytes)),"from":"m1pro"});
        let refused = there
            .call(there.person(), "agents.unpack_task", unpack)
            .await;
        assert_eq!(refused.unwrap_err().code, Code::Conflict);
        for id in [&task, &side] {
            let there = there
                .call(there.person(), "agents.task", json!({"thread":id}))
                .await;
            assert_eq!(there.unwrap_err().code, Code::NotFound);
        }
    }
}

/// An ordinary fork can start using the new Copy before the transfer
/// finishes. Giving this move back must leave the fork and its work alone.
#[tokio::test]
async fn a_machine_gives_the_side_group_back_but_keeps_a_forks_copy() {
    let a = tempfile::tempdir().unwrap();
    let here = World::new(a.path()).await;
    let (there, _) = here.beside("Depot").await;
    let (task, main) = here.finish(None, "remember apples").await;
    let side = here.side_chat(&task).await.unwrap();
    let (_, tab) = here.finish(Some(&side), "remember pears").await;
    let packed = carry(&here, &there, &task).await;
    assert_eq!(packed["agent"], json!(agent_of(&main).agent().unwrap()));
    assert_eq!(
        packed["side_agents"],
        json!([agent_of(&tab).agent().unwrap()])
    );

    let project = there.kernel.project(there.project).await.unwrap();
    let copy = project.copy("travelling").await.unwrap();
    let ask =
        json!({"move":packed["move"],"sha256":packed["sha256"],"from":"m1pro","copy":copy.name});
    there
        .call(there.person(), "agents.unpack_task", ask)
        .await
        .unwrap();
    let fork = there
        .on_turn("agents.fork", &json!(tab.turns[0].id))
        .await
        .unwrap();
    let file = copy.folder.join("made.txt");
    std::fs::write(&file, "work on the fork").unwrap();
    let back = json!({"move":packed["move"]});
    there
        .call(there.person(), "agents.give_back", back)
        .await
        .unwrap();
    assert!(!there.lists(&task).await);
    assert_eq!(
        there.thread(&fork["thread"]).await.thread.copy,
        Some(copy.name)
    );
    assert_eq!(std::fs::read_to_string(file).unwrap(), "work on the fork");
}

/// A retry may only acknowledge the same move message. An edit at the
/// destination also keeps the group from being given back.
#[tokio::test]
async fn a_machine_checks_the_whole_move_message_on_retry_and_give_back() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let side = here.side_chat(&task).await.unwrap();
    let try_it = async |words: &str| {
        let packed = carry(&here, &there, &task).await;
        let ask =
            json!({"move":packed["move"],"sha256":packed["sha256"],"from":"m1pro","message":words});
        let came = there.call(there.person(), "agents.unpack_task", ask).await;
        (packed["move"].clone(), came)
    };
    let long = "please ".repeat(100);
    let same = format!("{long}use blue");
    let other = format!("{long}use green");
    let (_, first) = try_it(&same).await;
    assert_eq!(first.unwrap()["words"], true);
    let (id, again) = try_it(&same).await;
    assert_eq!(again.unwrap()["words"], true);
    let (_, changed) = try_it(&other).await;
    assert_eq!(changed.unwrap_err().code, Code::Conflict);
    let view = there.thread(&task).await;
    assert_eq!(view.turns.len(), 2);
    assert_eq!(view.turns[1].state, TurnState::Queued);
    assert!(texts(&view).contains(&format!("message: {same}")));
    let edit = json!({"turn":view.turns[1].id,"text":other});
    there
        .call(there.person(), "agents.edit", edit)
        .await
        .unwrap();
    let back = there
        .call(there.person(), "agents.give_back", json!({"move":id}))
        .await;
    assert_eq!(back.unwrap_err().code, Code::Conflict);
    assert_eq!(there.side_chat(&task).await.unwrap(), side);
    assert!(texts(&there.thread(&task).await).contains(&format!("message: {other}")));

    // The handoff goes before the turn that waits. Only the Person's
    // final edit may reach the Agent, exactly once.
    let turn = view.turns[1].id;
    let edit = json!({"turn":turn,"text":"what did you read"});
    there
        .call(there.person(), "agents.edit", edit)
        .await
        .unwrap();
    let on = json!({"move":id});
    there
        .call(there.person(), "agents.moved_on", on)
        .await
        .unwrap();
    let done = there.ended(&json!({"task":task,"turn":turn})).await;
    let read = last_reply(&done);
    assert!(read.contains("[Person] remember apples"), "{read}");
    assert!(
        !read.contains("use blue") && !read.contains("use green"),
        "{read}"
    );
    assert_eq!(read.matches("what did you read").count(), 1, "{read}");
}

#[tokio::test]
async fn a_machine_checks_the_message_appended_after_a_queue_from_a_faster_clock() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let queued = waiting_turn(a.path(), &here, &task);
    let (sql, _) = store_in(a.path(), here.project);
    let ahead = "UPDATE agents_turns SET created_at = created_at + 3600000 WHERE id = ?1";
    assert_eq!(sql.execute(ahead, [queued.as_str().unwrap()]).unwrap(), 1);
    let mut on = Value::Null;
    for _ in 0..2 {
        let packed = carry(&here, &there, &task).await;
        on = json!({ "move": packed["move"] });
        let ask = json!({"move":packed["move"],"sha256":packed["sha256"],"from":"m1pro","message":"start here"});
        there
            .call(there.person(), "agents.unpack_task", ask)
            .await
            .unwrap();
    }
    let view = there.thread(&task).await;
    assert_eq!(texts(&view).join(" ").matches("start here").count(), 1);
    let [_, waits, words] = &view.turns[..] else {
        panic!("{:?}", view.turns)
    };
    assert_eq!(json!(waits.id), queued, "nor does that clock put it ahead");

    // They run so too (#5128).
    let moved_on = there.call(there.person(), "agents.moved_on", on);
    moved_on.await.unwrap();
    let view = there.until(&task, settled(3)).await;
    let [_, waited, last] = &view.turns[..] else {
        panic!("{:?}", view.turns)
    };
    assert_eq!((waited.id, last.id), (waits.id, words.id));
    assert!(waited.ended <= last.started, "{:?}", view.turns);
    assert_eq!(latest(&there, &task).await, json!(last.id));
}

// The CLI is the fake agent in a temporary directory.
#[cfg(unix)]
#[tokio::test]
async fn a_codex_side_chat_keeps_its_journal_when_a_repeat_move_is_refused() {
    let (a, b, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    let here = World::new_on(a.path(), two_codex_accounts(a.path(), &cli), "codex").await;
    let there = World::new_on(b.path(), two_codex_accounts(b.path(), &cli), "codex").await;
    let (task, _) = ask_session(&here, None).await;
    let side = here.side_chat(&task).await.unwrap();
    let (_, (session, _)) = ask_session(&here, Some(&side)).await;
    let at = format!("codex/sessions/2026/11/09/rollout-2026-11-09T10-00-00-{session}.jsonl");
    let source = a.path().join(&at);
    let landed = b.path().join(&at);
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    let original = "{\"type\":\"event_msg\",\"message\":\"first\"}\n";
    std::fs::write(&source, original).unwrap();
    let again = async || {
        let packed = carry(&here, &there, &task).await;
        let ask = unpacking(&packed, Some("m1pro"));
        there.call(there.person(), "agents.unpack_task", ask).await
    };
    again().await.unwrap();
    assert_eq!(std::fs::read_to_string(&landed).unwrap(), original);
    again().await.unwrap();
    // The original Task stayed behind. Something private was said in
    // its side chat before the Person tried to move the Task again.
    here.finish(Some(&side), "something else").await;
    let extra = "{\"type\":\"event_msg\",\"message\":\"something else\"}\n";
    std::fs::write(&source, format!("{original}{extra}")).unwrap();
    assert_eq!(again().await.unwrap_err().code, Code::Conflict);
    assert_eq!(std::fs::read_to_string(&landed).unwrap(), original);
}

#[tokio::test]
async fn a_machine_checks_the_harness_of_each_side_chat_before_arrival() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let entries = Agents::new(fake_and_other(&a.path().join("recordings")));
    let here = World::new_with(a.path(), entries).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "remember apples").await;
    let side = here.side_chat(&task).await.unwrap();
    let switch = json!({"thread":side,"harness":"other"});
    here.call(here.person(), "agents.switch", switch)
        .await
        .unwrap();
    here.finish(Some(&side), "remember pears").await;
    let refused = move_across(&here, &there, &task).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert!(refused.message.contains("side chat"), "{refused:?}");
    assert!(here.lists(&task).await && !there.lists(&task).await);
    assert_eq!(here.side_chat(&task).await.unwrap(), side);
}

/// A reply owed to a side chat lives in the other Task's rows. It can
/// appear after arrival without changing a row of the group itself.
#[tokio::test]
async fn a_machine_checks_the_answers_owed_elsewhere_before_giving_back_a_side_chat() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let here = World::new(a.path()).await;
    let there = World::new(b.path()).await;
    let (task, _) = here.finish(None, "hello").await;
    let side = here.side_chat(&task).await.unwrap();
    let (other, _) = there.finish(None, "another Task").await;
    let packed = carry(&here, &there, &task).await;
    let ask = unpacking(&packed, Some("m1pro"));
    there
        .call(there.person(), "agents.unpack_task", ask)
        .await
        .unwrap();

    let turn = waiting_turn(b.path(), &there, &other);
    let asked = turn.as_str().unwrap();
    let (sql, _) = store_in(b.path(), there.project);
    let owing = "UPDATE agents_turns SET opener = 'asked', from_thread = ?1 WHERE id = ?2";
    assert_eq!(
        sql.execute(owing, [side.as_str().unwrap(), asked]).unwrap(),
        1
    );
    let back = json!({"move":packed["move"]});
    let refused = there
        .call(there.person(), "agents.give_back", back.clone())
        .await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    assert_eq!(there.side_chat(&task).await.unwrap(), side);
    sql.execute("DELETE FROM agents_turns WHERE id = ?1", [asked])
        .unwrap();
    there
        .call(there.person(), "agents.give_back", back)
        .await
        .unwrap();
    assert!(!there.lists(&task).await && there.lists(&other).await);
}

/// The selected account can differ from the one that owns the session:
/// no turn has run on the new account yet when the Task moves.
#[cfg(unix)]
#[tokio::test]
async fn a_machine_checks_the_session_owner_after_an_account_switch_before_the_move() {
    for picked in ["claude-b", "other"] {
        let (a, b, bin) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let cli = fake_cli(bin.path());
        let here = World::new_on(a.path(), two_claude_accounts(&cli), "claude-a").await;
        let there = World::new_on(b.path(), claude_accounts(&cli, &["claude-c"]), "claude-c").await;
        let (task, _) = here.finish(None, "remember apples").await;
        let side = here.side_chat(&task).await.unwrap();
        let (_, (session, _)) = ask_session(&here, Some(&side)).await;
        let opened = here.kernel.project(here.project).await.unwrap();
        let sessions = opened.data().join("sessions/claude");
        std::fs::create_dir_all(&sessions).unwrap();
        std::fs::write(sessions.join(format!("{session}.jsonl")), "{}\n").unwrap();
        let switch = json!({"thread":side,"harness":picked});
        here.call(here.person(), "agents.switch", switch)
            .await
            .unwrap();
        move_across(&here, &there, &task).await.unwrap();
        let (continued, read) = ask_read(&there, &side).await;
        if picked == "claude-b" {
            assert_eq!(continued, session);
            assert!(!read.contains("<history>"), "{read}");
        } else {
            assert_ne!(continued, session);
            assert!(read.contains("[Person] remember apples"), "{read}");
            assert!(
                read.contains("[Side chat] [Person] which session"),
                "{read}"
            );
        }
        let (_, main) = ask_read(&there, &task).await;
        assert!(!main.contains("which session"), "{main}");
    }
}

/// If a Task travels again before either Agent speaks, the first
/// handoff still belongs to the Task, and the tab has its own history.
#[cfg(unix)]
#[tokio::test]
async fn a_machine_checks_the_pending_history_after_two_moves_before_a_message() {
    // The middle machine can switch to a different account before the
    // first prompt. The last machine may or may not have that account.
    for (switch, last) in [(false, "claude-a"), (true, "claude-a"), (true, "claude-c")] {
        let (a, b, bin) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let cli = fake_cli(bin.path());
        let accounts: &[&str] = if last == "claude-c" {
            &["claude-a", "claude-c"]
        } else {
            &["claude-a"]
        };
        let here = World::new_on(a.path(), claude_accounts(&cli, accounts), "claude-a").await;
        let there = World::new_on(
            b.path(),
            claude_accounts(&cli, &["claude-b", "claude-c"]),
            "claude-b",
        )
        .await;
        let (task, _) = here.finish(None, "remember apples").await;
        let side = here.side_chat(&task).await.unwrap();
        here.finish(Some(&side), "remember pears").await;
        move_across(&here, &there, &task).await.unwrap();
        assert_eq!(there.listed(&task).await.thread.harness, "claude-b");
        if switch {
            let pick = json!({"thread":task,"harness":"claude-c"});
            there
                .call(there.person(), "agents.switch", pick)
                .await
                .unwrap();
        }
        // The first acknowledgement on the way back is lost. A retry
        // must compare the same pending history it installed on arrival.
        let first = carry(&there, &here, &task).await;
        let ask =
            json!({"move":first["move"],"sha256":first["sha256"],"from":"devbox","on":"m1pro"});
        here.call(here.person(), "agents.unpack_task", ask)
            .await
            .unwrap();
        move_across_named(&there, &here, &task, ["devbox", "m1pro"])
            .await
            .unwrap();
        assert_eq!(here.listed(&task).await.thread.harness, last);
        assert_eq!(here.side_chat(&task).await.unwrap(), side);
        let (_, main) = ask_read(&here, &task).await;
        assert!(main.contains("ran on claude-a until now"), "{main}");
        assert_eq!(
            main.matches("[Person] remember apples").count(),
            1,
            "{main}"
        );
        assert!(!main.contains("pears"), "{main}");
        let (_, tab) = ask_read(&here, &side).await;
        assert!(tab.contains("[Person] remember apples"), "{tab}");
        assert!(tab.contains("[Side chat] [Person] remember pears"), "{tab}");
        let (_, next) = ask_read(&here, &task).await;
        assert_eq!(next, "what did you read");
    }
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_thread_from_another_machine_runs_on_that_machines_account_and_is_handed_its_history() {
    let (mac, box_, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    // Two machines: two engines, each its own Person, and the other
    // machine's Claude Code account has another ID.
    let m1pro = World::new_on(mac.path(), two_claude_accounts(&cli), "claude-a").await;
    let devbox = World::new_on(
        box_.path(),
        claude_accounts(&cli, &["claude-b"]),
        "claude-b",
    )
    .await;
    assert_ne!(m1pro.person(), devbox.person());
    let (thread, (there, _)) = ask_session(&m1pro, None).await;

    let packed = move_across(&m1pro, &devbox, &thread).await.unwrap();
    let ran = json!({ "entry": "claude-a", "sessions": "claude", "name": "claude-a" });
    assert_eq!(packed["harness"], ran, "what the window asks devbox for");

    // It left for devbox, and came from m1pro.
    let left = m1pro.facts("thread.left").await;
    assert_eq!(
        left.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "to": devbox.project, "machine": "devbox" })]
    );
    let arrived = devbox.facts("thread.arrived").await;
    assert_eq!(
        arrived.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "from": m1pro.project, "machine": "m1pro" })]
    );
    // What its Person wrote there is this machine's Person's here, it
    // runs on this machine's account, and its line names both machines.
    let view = devbox.thread(&thread).await;
    assert_eq!(view.items[0].author, devbox.person());
    assert_eq!(devbox.listed(&thread).await.thread.harness, "claude-b");
    let said = texts(&view).into_iter().last().unwrap();
    assert!(
        said.starts_with("notice: Moved here from “Work” on m1pro. Its Agent works in "),
        "{said}"
    );
    assert!(said.contains(" on devbox from now on"), "{said}");
    assert!(
        said.ends_with("what it changed there stays on m1pro."),
        "{said}"
    );

    // Its session stayed on m1pro, so its next turn opens one here and
    // reads the Thread's history; the turn after reads nothing more.
    let (here, read) = ask_read(&devbox, &thread).await;
    assert_ne!(here, there, "a session of this machine's");
    assert!(read.contains("ran on claude-a until now"), "{read}");
    assert!(read.contains("[Person] which session\n"), "{read}");
    // After the history, the line of its move, and then the message.
    let (history, rest) = read.split_once("</history>\n\n").unwrap();
    assert!(!history.contains("Moved here"), "{read}");
    assert!(rest.contains("Moved here from “Work” on m1pro."), "{read}");
    assert!(read.ends_with("what did you read"), "{read}");
    let (again, read) = ask_read(&devbox, &thread).await;
    assert_eq!((again, read.as_str()), (here, "what did you read"));
    let view = devbox.thread(&thread).await;
    let moved: Vec<_> = texts(&view)
        .into_iter()
        .filter(|text| text.starts_with("moved: "))
        .collect();
    assert_eq!(moved.len(), 1, "{moved:?}");
}

#[cfg(unix)]
#[tokio::test]
async fn a_machine_with_no_such_harness_takes_no_thread_and_it_stays_where_it_was() {
    let (mac, box_, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    let m1pro = World::new_on(mac.path(), two_claude_accounts(&cli), "claude-a").await;
    let devbox = World::new(box_.path()).await;
    let (thread, _) = m1pro.finish(None, "hello").await;

    let packed = carry(&m1pro, &devbox, &thread).await;
    let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"], "from": "m1pro", "on": "devbox" });
    let refused = devbox
        .call(devbox.person(), "agents.unpack_task", unpack)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(
        refused.message,
        "devbox has no claude-a: add it there, or move the Task to another Agent first."
    );
    assert!(m1pro.lists(&thread).await && !devbox.lists(&thread).await);
}

/// The reply belongs to the account that ran the turn. Its session can
/// arrive under another account before the next turn ends (#4995).
#[cfg(unix)]
#[tokio::test]
async fn a_side_chat_forks_the_session_that_arrived_on_another_account() {
    let (a, b, c, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    let account = |id: &str| {
        let mut entries = claude_entries(&cli, &[id], None);
        // The fake processes share the named replies of the session that moved.
        entries[0].env.insert(
            "FAKE_AGENT_SESSIONS".into(),
            cli.with_extension("sessions").to_str().unwrap().into(),
        );
        Agents::new(Harnesses::new(entries))
    };
    let from = World::new_on(a.path(), account("claude-a"), "claude-a").await;
    let middle = World::new_on(b.path(), account("claude-b"), "claude-b").await;
    let last = World::new_on(c.path(), account("claude-c"), "claude-c").await;
    let opened = from.kernel.project(from.project).await.unwrap();
    let sessions = opened.data().join("sessions/claude");
    std::fs::create_dir_all(&sessions).unwrap();
    for (to, onward, running) in [
        (&middle, None, false),
        (&middle, None, true),
        (&last, Some("arc"), false),
        (&last, Some("arc"), true),
        (&from, Some("m1pro"), true),
    ] {
        let (task, (session, _)) = ask_session(&from, None).await;
        from.finish(Some(&task), "remember apples").await;
        std::fs::write(sessions.join(format!("{session}.jsonl")), "{}\n").unwrap();
        move_across(&from, &middle, &task).await.unwrap();
        if let Some(machine) = onward {
            // No turn ran on the middle account, so the reply still belongs to A.
            move_across_named(&middle, to, &task, ["devbox", machine])
                .await
                .unwrap();
        }
        if running {
            to.send(Some(&task), "please ask first").await;
            to.until(&task, asking).await;
        }
        let side = to.side_chat(&task).await.unwrap();
        let (_, reply) = to.finish(Some(&side), "what do you remember").await;
        assert_eq!(last_reply(&reply), "message: I remember: apples.");
        if running {
            let view = to.thread(&task).await;
            let item = open(&view).unwrap().0;
            let moved: Vec<_> = texts(&view)
                .into_iter()
                .filter(|text| text.starts_with("moved: "))
                .collect();
            if to.project == from.project {
                assert!(moved.is_empty(), "{moved:?}");
            } else {
                assert_eq!(
                    moved,
                    [format!("moved: claude-a → {} Same", view.thread.harness)]
                );
            }
            to.answer(item, "reject").await;
            to.until(&task, settled(3)).await;
        }
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_thread_whose_session_came_along_goes_on_with_it_on_the_other_machines_account() {
    let (mac, box_, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    let m1pro = World::new_on(mac.path(), two_claude_accounts(&cli), "claude-a").await;
    let devbox = World::new_on(
        box_.path(),
        claude_accounts(&cli, &["claude-b"]),
        "claude-b",
    )
    .await;
    let (thread, (there, _)) = ask_session(&m1pro, None).await;
    let tab = m1pro.side_chat(&thread).await.unwrap();
    let (_, (side, _)) = ask_session(&m1pro, Some(&tab)).await;
    assert_ne!(there, side);
    // Its session is kept in the Project's data, as Claude Code's is.
    let opened = m1pro.kernel.project(m1pro.project).await.unwrap();
    let sessions = opened.data().join("sessions/claude");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join(format!("{there}.jsonl")), "{}\n").unwrap();

    std::fs::write(sessions.join(format!("{side}.jsonl")), "{}\n").unwrap();
    move_across(&m1pro, &devbox, &thread).await.unwrap();
    assert_eq!(devbox.thread(&tab).await.thread.harness, "claude-b");
    assert_eq!(ask_read(&devbox, &tab).await.0, side);

    // The same session, on this machine's account, with no history handed.
    assert_eq!(devbox.listed(&thread).await.thread.harness, "claude-b");
    let (here, read) = ask_read(&devbox, &thread).await;
    assert_eq!(here, there, "the same session");
    assert!(!read.contains("<history>"), "{read}");
    assert!(read.contains("Moved here from “Work” on m1pro."), "{read}");
    let view = devbox.thread(&thread).await;
    let moved: Vec<_> = texts(&view)
        .into_iter()
        .filter(|text| text.starts_with("moved: "))
        .collect();
    assert_eq!(moved, ["moved: claude-a → claude-b Same"]);

    // Claude Code wrote its closing lines into the copy it left, once the
    // Thread was packed, and the session went on here: it comes back whole
    // all the same (#5255).
    let left = sessions.join(format!("{there}.jsonl"));
    std::fs::write(&left, "{}\n{\"closed\":1}\n").unwrap();
    let opened = devbox.kernel.project(devbox.project).await.unwrap();
    let on = opened.data().join("sessions/claude");
    let went_on = "{}\n{\"more\":1}\n";
    std::fs::write(on.join(format!("{there}.jsonl")), went_on).unwrap();
    move_across_named(&devbox, &m1pro, &thread, ["devbox", "m1pro"])
        .await
        .unwrap();
    assert_eq!(std::fs::read_to_string(&left).unwrap(), went_on);
    let (back, read) = ask_read(&m1pro, &thread).await;
    assert_eq!(back, there, "the same session");
    assert!(!read.contains("<history>"), "{read}");
}

/// The same between two Projects of one machine (#5255).
#[tokio::test]
async fn a_thread_goes_back_to_a_project_where_its_harness_closed_its_session_after_it_left() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, (session, _)) = ask_session(&work, None).await;
    let transcript = |world: &World| {
        let data = root.path().join(".data/projects");
        let data = data.join(world.project.to_string());
        banda_harnesses::claude_sessions(&data).join(format!("{session}.jsonl"))
    };
    let write = |world: &World, text: &str| {
        let path = transcript(world);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(&work, "{}\n");
    // A fork nobody has written in yet begins from the session, and does
    // not keep it.
    let (_, view) = work.finish(Some(&thread), "remember apples").await;
    let fork = work.on_turn("agents.fork", &json!(view.turns[1].id)).await;
    fork.unwrap();
    work.move_to(person, &thread, home.project).await.unwrap();
    write(&work, "{}\n{\"closed\":1}\n");
    write(&home, "{}\n{\"more\":1}\n");
    home.move_to(person, &thread, work.project).await.unwrap();
    let came = std::fs::read_to_string(transcript(&work)).unwrap();
    assert_eq!(came, "{}\n{\"more\":1}\n");
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_codex_thread_takes_its_sessions_journal_to_the_other_machines_home_and_goes_on_with_it()
{
    let (mac, box_, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    let m1pro = World::new_on(mac.path(), two_codex_accounts(mac.path(), &cli), "codex").await;
    let devbox = World::new_on(box_.path(), two_codex_accounts(box_.path(), &cli), "codex").await;
    let (thread, (there, _)) = ask_session(&m1pro, None).await;
    let tab = m1pro.side_chat(&thread).await.unwrap();
    let (_, (side, _)) = ask_session(&m1pro, Some(&tab)).await;
    assert_ne!(there, side);
    // Codex keeps its session in its own home, by the day and its ID,
    // and both machines are signed in to one account.
    let at = format!("codex/sessions/2026/11/09/rollout-2026-11-09T10-00-00-{there}.jsonl");
    let meta = r#"{"type":"session_meta","payload":{"creator_account_id":"acct-1"}}"#;
    let sealed =
        r#"{"type":"response_item","payload":{"type":"reasoning","encrypted_content":"x"}}"#;
    let journal = format!("{meta}\n{sealed}\n");
    std::fs::create_dir_all(mac.path().join(&at).parent().unwrap()).unwrap();
    std::fs::write(mac.path().join(&at), &journal).unwrap();
    for home in [mac.path(), box_.path()] {
        let auth = r#"{"tokens":{"account_id":"acct-1"}}"#;
        std::fs::create_dir_all(home.join("codex")).unwrap();
        std::fs::write(home.join("codex/auth.json"), auth).unwrap();
    }

    let aside = at.replace(&there, &side);
    std::fs::write(mac.path().join(&aside), &journal).unwrap();
    // A second tab has not yet forked the original session. One
    // journal of the Task and one of the first tab must suffice.
    m1pro.finish(Some(&thread), "remember grapes").await;
    let pending = m1pro.side_chat(&thread).await.unwrap();
    move_across(&m1pro, &devbox, &thread).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(box_.path().join(&aside)).unwrap(),
        journal
    );
    assert_eq!(ask_read(&devbox, &tab).await.0, side);
    let (fresh, text) = ask_read(&devbox, &pending).await;
    assert_ne!(fresh, there);
    assert!(!text.contains("[Person] remember grapes"), "{text}");

    // The journal is in devbox's home at the same place, whole, and the
    // Thread goes on with the same session, with no history handed.
    let landed = std::fs::read_to_string(box_.path().join(&at)).unwrap();
    assert_eq!(landed, journal, "its reasoning too: one account sealed it");
    let (here, read) = ask_read(&devbox, &thread).await;
    assert_eq!(here, there, "the same session");
    assert!(!read.contains("<history>"), "{read}");
    assert!(read.contains("Moved here from “Work” on m1pro."), "{read}");
}
