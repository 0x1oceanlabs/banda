use super::*;

#[tokio::test]
async fn a_remote_wait_tells_earlier_news_once_and_keeps_the_current_wait() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, view) = on_mac.finish(None, "watcher").await;
    let (b, _) = on_arc.finish(None, "watched").await;
    let agent = agent_of(&view);
    let watch = |to: &str| json!({"task": b, "project": on_arc.project, "to": to});
    let read = || on_mac.call(agent, "agents.wait", json!({}));
    on_mac
        .call(agent, "agents.wait", watch("first intent"))
        .await
        .unwrap();

    // Hold the first turn's news, then lose the receipt as well. The
    // outbox will bring the same news again under a fresh command ID.
    let held = to_mac.hold_watch();
    to_mac.cut.store(true, SeqCst);
    on_arc.finish(Some(&b), "first result").await;
    let HeldWatch { params, resume } = held.await;
    assert!(params["watch"]["number"].is_number());

    let id = CommandId::new();
    let again = || {
        on_mac.kernel.call(
            agent,
            "agents.wait",
            Some(on_mac.project),
            Some(id),
            watch("second intent"),
        )
    };
    let accepted = again().await.unwrap();
    assert_eq!(accepted, json!({"goes_on": false}));
    let edit = json!({"on": b, "to": "edited goal"});
    on_mac.call(agent, "agents.wait", edit).await.unwrap();
    assert_eq!(again().await.unwrap(), accepted);
    let before = read().await.unwrap();
    assert_eq!(before["waits"][0]["to"], "edited goal");
    let sql = rusqlite::Connection::open(project_data(mac.path()).join("project.sqlite3")).unwrap();
    let until = || {
        sql.query_row("SELECT until FROM agents_waits", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap()
    };
    let deadline = until();

    resume.send(Ok(params)).unwrap();
    let told = on_mac.until(&a, settled(2)).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 1);
    assert!(
        news[0].contains("earlier watch") && news[0].contains("first result"),
        "{news:?}"
    );
    assert!(!news[0].contains("You meant to"), "{news:?}");
    assert_eq!(read().await.unwrap(), before);
    assert_eq!(until(), deadline);
    assert!(on_mac.events_of(&a, "wait.ended").await.is_empty());

    on_arc.finish(Some(&b), "second result").await;
    let told = on_mac.until(&a, settled(3)).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 2);
    assert!(
        news[1].contains("second result") && news[1].contains("You meant to: edited goal"),
        "{news:?}"
    );
    assert!(
        person_lines(&told)
            .iter()
            .all(|(text, task)| task.as_ref() == Some(&b) && !text.contains("edited goal"))
    );
    assert_eq!(read().await.unwrap()["waits"], json!([]));
    assert_eq!(on_mac.events_of(&a, "wait.ended").await.len(), 1);
}

#[tokio::test]
async fn a_remote_wait_outlives_an_outbox_retry_that_must_hide_an_arcs_reply() {
    retry_after_becoming_an_arc(banda_kernel::machine_away()).await;
}

#[tokio::test]
async fn a_remote_wait_outlives_an_immediate_retry_that_must_hide_an_arcs_reply() {
    retry_after_becoming_an_arc(banda_kernel::Refusal::may_have_run("connection cut")).await;
}

/// The first reply was queued before the Task became an Arc (#3418).
/// A retry must withhold that reply and still identify the earlier
/// watch, so the new one keeps its own goal (#4875).
async fn retry_after_becoming_an_arc(cut: banda_kernel::Refusal) {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (here, there, to_there) = two_machines(arc.path(), mac.path()).await;
    // The main Arc hears every Project, the reader's Question too: a turn
    // it opened here would end the new watch. So another Task is the main.
    let (main, _) = here.finish(None, "main").await;
    make_arc(&here, &main, None).await;
    here.until(&main, |v| v.thread.main).await;
    let (task, _) = here.finish(None, "watched").await;
    let (reader, view) = there.finish(None, "watcher").await;
    let watch = |goal: &str| {
        let wait = json!({ "task": task, "project": here.project, "to": goal });
        there.call(agent_of(&view), "agents.wait", wait)
    };
    watch("first goal").await.unwrap();
    let held = to_there.hold_watch();
    here.finish(Some(&task), "private reply").await;
    let HeldWatch { params, resume } = held.await;
    assert!(params["news"].as_str().unwrap().contains("private reply"));
    let first = &params["watch"];
    assert!(first["number"].is_number());

    watch("new goal").await.unwrap();
    make_arc(&here, &task, Some(vec![here.project])).await;
    let retry = to_there.hold_watch();
    resume.send(Err(cut)).unwrap();
    let HeldWatch { params, resume } = retry.await;
    assert_eq!(&params["watch"], first);
    let news = params["news"].as_str().unwrap();
    assert!(news.contains("Banda leaves out what it replied"), "{news}");
    assert!(!news.contains("private reply"), "{news}");
    resume.send(Ok(params)).unwrap();

    // The fake agent can open a Question on the words "ask it" in
    // the notice. The notices and the waits are the delivery record.
    let told = there.until(&reader, |v| !agent_reads(v).is_empty()).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 1);
    assert!(news[0].contains("earlier watch"), "{news:?}");
    assert!(!news[0].contains("goal"), "{news:?}");
    assert!(there.events_of(&reader, "wait.ended").await.is_empty());
    assert_eq!(there.listed(&reader).await.waits.len(), 1);

    here.finish(Some(&task), "next private reply").await;
    let told = there.until(&reader, |v| agent_reads(v).len() == 2).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 2);
    assert!(news[1].contains("You meant to: new goal"), "{news:?}");
    assert!(!news[1].contains("private reply"), "{news:?}");
    assert_eq!(there.events_of(&reader, "wait.ended").await.len(), 1);
}

/// News an Arc follows (#4673) may already be on the way when it asks
/// to wait. It hears the turn once, whether it also waited for it or
/// only pointed at the Question. Neither ends the new wait (#4875).
#[tokio::test]
async fn a_remote_wait_outlives_the_answer_an_arc_follows() {
    for waited in [false, true] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (here, there, _, to_arc) = two_machines_with(arc.path(), mac.path(), named).await;
        let (task, _) = there.finish(None, "hi there").await;
        let question = there.asks(&task, "Ship it?").await;
        let reader = here.arc_at_work().await;
        here.points_at(&there, &reader, &task, question).await;
        there.keeps_pointers(mac.path(), 1).await;
        let agent = agent_of(&here.thread(&reader).await);
        let watch = |to: &str| {
            let wait = json!({ "task": task, "project": there.project, "to": to });
            here.call(agent, "agents.wait", wait)
        };
        if waited {
            watch("first goal").await.unwrap();
        }
        let held = to_arc.hold_watch();
        there.answers(question).await;
        let HeldWatch { params, resume } = held.await;
        assert!(params["follows"].is_string());
        assert_eq!(params["watch"]["number"].is_number(), waited);
        watch("new goal").await.unwrap();
        resume.send(Ok(params)).unwrap();

        let news = here.followed(&reader, 1).await;
        assert!(news[0].contains("Your current watch stays on"), "{news:?}");
        assert!(!news[0].contains("You meant to"), "{news:?}");
        assert!(here.events_of(&reader, "wait.ended").await.is_empty());
        assert_eq!(waits_on(&here.listed(&reader).await), 1);

        there.finish(Some(&task), "next result").await;
        let news = here.followed(&reader, 2).await;
        assert_eq!(news.len(), 2, "{news:?}");
        assert!(news[1].contains("next result"), "{news:?}");
        assert!(news[1].ends_with("You meant to: new goal."), "{news:?}");
        assert_eq!(waits_on(&here.listed(&reader).await), 0);
        assert_eq!(here.events_of(&reader, "wait.ended").await.len(), 1);
    }
}

#[tokio::test]
async fn a_remote_wait_outlives_a_late_registration_or_refusal() {
    for refused in [true, false] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (on_arc, on_mac, _, to_arc) = both_ways(arc.path(), mac.path()).await;
        let (a, view) = on_mac.finish(None, "watcher").await;
        let (b, _) = on_arc.finish(None, "watched").await;
        let agent = agent_of(&view);
        let watch = |to: &str| {
            on_mac.call(
                agent,
                "agents.wait",
                json!({"task": b, "project": on_arc.project, "to": to}),
            )
        };
        let held = to_arc.hold_watch();
        let (first, ()) = tokio::join!(watch("first"), async {
            let HeldWatch { params, resume } = held.await;
            watch("second").await.unwrap();
            let result = if refused {
                Err(banda_kernel::Refusal::forbidden(
                    "The first watch was refused.",
                ))
            } else {
                Ok(params)
            };
            resume.send(result).unwrap();
        });
        assert_eq!(first.is_err(), refused, "{first:?}");
        let waiting = on_mac.call(agent, "agents.wait", json!({})).await.unwrap();
        assert_eq!(waiting["waits"][0]["to"], "second");
        assert!(on_mac.events_of(&a, "wait.ended").await.is_empty());
        on_arc.finish(Some(&b), "a result").await;
        let told = on_mac.until(&a, settled(2)).await;
        assert!(agent_reads(&told)[0].contains("You meant to: second"));
        assert_eq!(on_mac.events_of(&a, "wait.ended").await.len(), 1);
    }
}

#[tokio::test]
async fn a_remote_wait_ends_on_the_move_even_if_a_local_turn_finishes_first() {
    for renew in [false, true] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (there, here, to_here) = two_machines(arc.path(), mac.path()).await;
        let (reader, view) = here.finish(None, "watcher").await;
        let (task, _) = there.finish(None, "watched").await;
        let agent = agent_of(&view);
        let wait = json!({"task": task, "project": there.project, "to": "finish after move"});
        here.call(agent, "agents.wait", wait).await.unwrap();

        let held = to_here.hold_watch();
        move_across(&there, &here, &task).await.unwrap();
        let HeldWatch { params, resume } = held.await;
        if renew {
            let local = json!({"task": task, "to": "finish locally"});
            here.call(agent, "agents.wait", local).await.unwrap();
        }
        here.finish(Some(&task), "new local reply").await;
        assert_eq!(
            here.events_of(&reader, "wait.ended").await.len(),
            usize::from(renew)
        );
        assert_eq!(here.listed(&reader).await.waits.len(), usize::from(!renew));
        resume.send(Ok(params)).unwrap();
        let told = here.until(&reader, settled(2)).await;
        let news = agent_reads(&told);
        assert_eq!(news.len(), 1);
        let (reply, goal) = if renew {
            ("ended its turn", "finish locally")
        } else {
            ("moved to another machine", "finish after move")
        };
        assert!(news[0].contains(reply), "{news:?}");
        assert!(
            news[0].contains(&format!("You meant to: {goal}")),
            "{news:?}"
        );
        assert!(here.listed(&reader).await.waits.is_empty());
        assert_eq!(here.events_of(&reader, "wait.ended").await.len(), 1);
    }
}

#[tokio::test]
async fn a_remote_wait_ends_once_when_only_the_side_chat_is_watched_as_both_move() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    watch_side_while_moving(&work, &home, false).await;
}

#[tokio::test]
async fn a_wait_on_the_side_chat_alone_ends_once_when_both_move_to_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (work, home, _) = two_machines(arc.path(), mac.path()).await;
    watch_side_while_moving(&work, &home, true).await;
}

async fn watch_side_while_moving(work: &World, home: &World, across: bool) {
    let (reader, view) = home.finish(None, "watcher").await;
    let (task, _) = work.finish(None, "main task").await;
    let side = work.side_chat(&task).await.unwrap();
    work.finish(Some(&side), "side chat").await;
    for goal in ["old goal", "new goal"] {
        let wait = json!({ "task": side, "project": work.project, "to": goal });
        home.call(agent_of(&view), "agents.wait", wait)
            .await
            .unwrap();
    }

    // The Task goes first and has no watchers. Its side chat still
    // owes the waiting Project news of the move (#5015, #5026, #4875).
    let moved = if across {
        move_across(work, home, &task).await.unwrap();
        "moved to another machine"
    } else {
        work.move_to(work.person(), &task, home.project)
            .await
            .unwrap();
        "moved to the Project"
    };
    assert_eq!(json!(home.thread(&side).await.side_of), task);
    let told = home.until(&reader, settled(2)).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 1);
    assert!(news[0].contains(moved), "{news:?}");
    assert!(news[0].contains("You meant to: new goal"), "{news:?}");
    assert!(!news[0].contains("old goal"), "{news:?}");
    assert!(home.listed(&reader).await.waits.is_empty());
    assert_eq!(home.events_of(&reader, "wait.ended").await.len(), 1);
}

#[tokio::test]
async fn a_remote_wait_refused_at_a_tasks_old_address_leaves_a_new_local_wait_alone() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _, to_arc) = both_ways(arc.path(), mac.path()).await;
    let (a, view) = on_mac.finish(None, "watcher").await;
    let (b, _) = on_mac.finish(None, "now here").await;
    let agent = agent_of(&view);
    let held = to_arc.hold_watch();
    let old = json!({"task": b, "project": on_arc.project});
    let (first, ()) = tokio::join!(on_mac.call(agent, "agents.wait", old), async {
        let HeldWatch { params, resume } = held.await;
        let here = json!({"task": b, "to": "finish here"});
        on_mac.call(agent, "agents.wait", here).await.unwrap();
        resume.send(Ok(params)).unwrap();
    });
    assert_eq!(first.unwrap_err().code, Code::NotFound);
    assert_eq!(on_mac.listed(&a).await.waits.len(), 1);
    on_mac.finish(Some(&b), "local result").await;
    let told = on_mac.until(&a, settled(2)).await;
    assert!(agent_reads(&told)[0].contains("You meant to: finish here"));
}

#[tokio::test]
async fn a_remote_wait_keeps_a_direct_answer_apart_from_news_of_the_next_turn() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, view) = on_mac.finish(None, "watcher").await;
    let (b, _) = on_arc.finish(None, "watched").await;
    let agent = agent_of(&view);
    let watch = |to: &str| {
        on_mac.call(
            agent,
            "agents.wait",
            json!({"task": b, "project": on_arc.project, "to": to}),
        )
    };
    watch("first").await.unwrap();
    let held = to_mac.hold_watch();
    let ask = json!({"thread": b, "project": on_arc.project, "text": "count"});
    on_mac.call(agent, "agents.send", ask).await.unwrap();
    let HeldWatch { params, resume } = held.await;
    assert!(params["news"].is_null(), "{params}");
    watch("second").await.unwrap();
    resume.send(Ok(params)).unwrap();

    // The answer comes by itself. The earlier watch's end opens no
    // extra turn and the next watch keeps its words.
    let answered = on_mac.until(&a, settled(2)).await;
    assert!(agent_reads(&answered).is_empty());
    assert_eq!(on_mac.posted_answers(&a).await.last(), Some(&json!(true)));
    on_arc.finish(Some(&b), "next turn").await;
    let told = on_mac.until(&a, settled(3)).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 1);
    assert!(
        news[0].contains("next turn") && news[0].contains("You meant to: second"),
        "{news:?}"
    );
}

#[tokio::test]
async fn a_remote_wait_does_not_inherit_news_after_stop_or_an_upgrade() {
    for cancelled in [true, false] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (on_arc, on_mac, to_mac, to_arc) = both_ways(arc.path(), mac.path()).await;
        let (a, view) = on_mac.finish(None, "watcher").await;
        let (b, _) = on_arc.finish(None, "watched").await;
        let watch = || {
            on_mac.call(
                agent_of(&view),
                "agents.wait",
                json!({"task": b, "project": on_arc.project}),
            )
        };
        let turns = if cancelled {
            watch().await.unwrap();
            1
        } else {
            // An older engine accepts a watch without echoing its number.
            let unnumbered = || async {
                let held = to_arc.hold_watch();
                let (answer, ()) = tokio::join!(watch(), async {
                    let HeldWatch { mut params, resume } = held.await;
                    params.as_object_mut().unwrap().remove("watch").unwrap();
                    resume.send(Ok(params)).unwrap();
                });
                answer.unwrap();
            };
            unnumbered().await;
            on_arc.finish(Some(&b), "before the upgrade").await;
            let told = on_mac.until(&a, settled(2)).await;
            assert!(agent_reads(&told)[0].contains("before the upgrade"));
            assert!(on_mac.listed(&a).await.waits.is_empty());
            unnumbered().await;
            2
        };
        let held = to_mac.hold_watch();
        on_arc.finish(Some(&b), "old result").await;
        let HeldWatch { params, resume } = held.await;
        assert_eq!(params["watch"]["number"].is_number(), cancelled);
        if cancelled {
            on_mac
                .call(on_mac.person(), "agents.stop_waiting", json!({"thread": a}))
                .await
                .unwrap();
        }
        watch().await.unwrap();
        resume.send(Ok(params)).unwrap();
        on_arc.finish(Some(&b), "new result").await;
        let told = on_mac.until(&a, settled(turns + 1)).await;
        let news = agent_reads(&told);
        assert!(
            news.iter().all(|line| !line.contains("old result")),
            "{news:?}"
        );
        assert!(news.last().unwrap().contains("new result"), "{news:?}");
        assert!(on_mac.listed(&a).await.waits.is_empty());
    }
}

/// Rewinding a Project's store under its own ID (ADR 0184, decision
/// 6) leaves another Project's watched Tasks and queued answers intact.
#[tokio::test]
async fn a_remote_wait_after_a_restore_gets_its_own_reply() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (there, here, to_here) = two_machines(arc.path(), mac.path()).await;
    let (reader, view) = here.finish(None, "watcher").await;
    let (saved, _) = there.finish(None, "also watched").await;
    let (task, _) = there.finish(None, "watched").await;
    let watch = |task: &Value, to: &str| {
        let wait = json!({"task": task, "project": there.project, "to": to});
        here.call(agent_of(&view), "agents.wait", wait)
    };
    watch(&saved, "saved intent").await.unwrap();
    let file = here.backup(mac.path()).await;
    watch(&task, "lost intent").await.unwrap();
    let held = to_here.hold_watch();
    there.finish(Some(&task), "lost answer").await;
    let HeldWatch { params, resume } = held.await;

    let remove = json!({"project": here.project});
    here.call_in(None, here.person(), "projects.remove", remove)
        .await
        .unwrap();
    here.restore(file, mac.path().join("Restored"), false).await;
    here.resumes(&reader).await;
    watch(&task, "new intent").await.unwrap();
    resume.send(Ok(params)).unwrap();
    there.finish(Some(&task), "after restore").await;
    let told = here.until(&reader, settled(2)).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 1, "{news:?}");
    assert!(news[0].contains("after restore"), "{news:?}");
    assert!(news[0].contains("You meant to: new intent"), "{news:?}");

    // The wait that was in the backup still accepts its original number.
    there.finish(Some(&saved), "saved answer").await;
    let told = here.until(&reader, settled(3)).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 2, "{news:?}");
    assert!(news[1].contains("saved answer"), "{news:?}");
    assert!(news[1].contains("You meant to: saved intent"), "{news:?}");
    assert!(here.listed(&reader).await.waits.is_empty());
}

#[test]
fn a_remote_wait_survives_a_restart_with_or_without_a_number() {
    for old in [false, true] {
        let root = tempfile::tempdir().unwrap();
        across_a_restart_with(
            root.path(),
            || Agents::new(harnesses()),
            async |work| {
                let (home, _) = work.beside("Home").await;
                let (a, view) = work.finish(None, "watcher").await;
                let (b, _) = home.finish(None, "watched").await;
                let wait = json!({"task": b, "project": home.project, "to": "finish the job"});
                work.call(agent_of(&view), "agents.wait", wait)
                    .await
                    .unwrap();
                (a, b, home.project)
            },
            |_, work, (_, _, home)| {
                if old {
                    // The rows as an engine kept them before numbering watches.
                    let open = |project: ProjectId| {
                        let data = root.path().join(".data/projects").join(project.to_string());
                        rusqlite::Connection::open(data.join("project.sqlite3")).unwrap()
                    };
                    assert_eq!(
                        open(work)
                            .execute("DELETE FROM agents_remote_waits", [])
                            .unwrap(),
                        1
                    );
                    assert_eq!(
                        open(*home)
                            .execute("UPDATE agents_watchers SET watch = NULL, numbered = 0", [])
                            .unwrap(),
                        1
                    );
                }
            },
            async |work, (a, b, home)| {
                work.of(home).finish(Some(&b), "after a restart").await;
                let told = work.until(&a, settled(2)).await;
                let news = agent_reads(&told);
                assert!(
                    news[0].contains("after a restart")
                        && news[0].contains("You meant to: finish the job"),
                    "{news:?}"
                );
                assert!(work.listed(&a).await.waits.is_empty());
            },
        );
    }
}

/// How an engine that stopped while it registered a wait left it, before
/// the other Project had the request or after.
#[derive(Clone, Copy, PartialEq)]
enum CutShort {
    Before,
    After,
}

/// `a` of `work` waits on `b` of `home`, its registration cut short.
async fn wait_cut_short(
    root: &Path,
    (work, a): (&World, Value),
    (home, b): (&World, &Value),
    at: CutShort,
) {
    let wait = json!({"task": b, "project": home.project, "to": "finish the job"});
    let agent = agent_of(&work.thread(&a).await);
    work.call(agent, "agents.wait", wait).await.unwrap();
    let unsaid = "UPDATE agents_remote_waits SET numbered = NULL
                  WHERE number = (SELECT MAX(number) FROM agents_remote_waits)";
    assert_eq!(
        store_in(root, work.project).0.execute(unsaid, []).unwrap(),
        1
    );
    if at == CutShort::Before {
        for gone in ["agents_watchers", "agents_watch_series"] {
            let gone = format!("DELETE FROM {gone} WHERE thread IS NOT NULL");
            assert_eq!(
                store_in(root, home.project).0.execute(&gone, []).unwrap(),
                1
            );
        }
    }
}

impl World {
    /// A new Task whose turn ended well before what asks for the next one:
    /// one that ended just before a late request is told as its news. No
    /// view of it is read before the store is changed: no fact says that
    /// change, so a checkpoint across it would not hold.
    async fn finished_long_ago(&self, root: &Path, text: &str) -> Value {
        let sent = self.send(None, text).await;
        let sql = store_in(root, self.project).0;
        let aged = "UPDATE agents_turns SET ended_at = ended_at - 60000
                    WHERE ended_at IS NOT NULL";
        let ended = tokio::time::timeout(Duration::from_secs(60), async {
            while sql.execute(aged, []).unwrap() == 0 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
        ended.await.expect("the turn ended");
        sent["task"].clone()
    }
}

/// Waits until the other Project confirmed `project`'s latest request.
async fn confirmed(root: &Path, project: ProjectId) {
    let sql = store_in(root, project).0;
    let numbered = "SELECT COALESCE(numbered, 0) FROM agents_remote_waits
                    ORDER BY number DESC LIMIT 1";
    for _ in 0..2000 {
        if sql.query_row(numbered, [], |row| row.get(0)).unwrap() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the watch was never confirmed");
}

#[test]
fn a_remote_wait_cut_short_by_a_restart_is_finished_and_told_once() {
    for at in [CutShort::Before, CutShort::After] {
        let root = tempfile::tempdir().unwrap();
        across_a_restart_with(
            root.path(),
            || Agents::new(harnesses()),
            async |work| {
                let (home, _) = work.beside("Home").await;
                let (a, _) = work.finish(None, "watcher").await;
                let (b, _) = home.finish(None, "watched").await;
                wait_cut_short(root.path(), (work, a.clone()), (&home, &b), at).await;
                (a, b, home.project)
            },
            // It is asked as whose the wait is, whoever's turn ran since: here
            // one who was removed.
            |owner, project, _| {
                let gone = PersonId::new();
                for role in [json!("member"), Value::Null] {
                    roles::write_role(&root.path().join(".machine"), owner, gone, role);
                }
                let since = "UPDATE agents_turns SET person = ?1";
                let since = store_in(root.path(), project)
                    .0
                    .execute(since, [gone.to_string()]);
                assert_eq!(since.unwrap(), 1);
            },
            async |work, (a, b, home)| {
                confirmed(root.path(), work.project).await;
                // The turn that ended before it was asked is no news.
                assert_eq!(work.thread(&a).await.turns.len(), 1);
                assert_eq!(work.listed(&a).await.waits.len(), 1);
                let home = work.of(home);
                home.finish(Some(&b), "after a restart").await;
                let told = work.until(&a, settled(2)).await;
                // Beside Banda's line that a member wrote here.
                let mut news = agent_reads(&told);
                news.retain(|read| read.contains("ended its turn"));
                assert_eq!(news.len(), 1, "{news:?}");
                assert!(
                    news[0].contains("after a restart")
                        && news[0].contains("You meant to: finish the job"),
                    "{news:?}"
                );
                assert!(work.listed(&a).await.waits.is_empty());
                home.finish(Some(&b), "and once more").await;
                assert_eq!(work.until(&a, settled(2)).await.turns.len(), 2);
            },
        );
    }
}

#[test]
fn a_remote_wait_cut_short_hears_of_a_turn_that_ended_before_it_was_finished() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |work| {
            let (home, _) = work.beside("Home").await;
            let (a, _) = work.finish(None, "watcher").await;
            let (b, _) = home.finish(None, "watched").await;
            wait_cut_short(
                root.path(),
                (work, a.clone()),
                (&home, &b),
                CutShort::Before,
            )
            .await;
            home.finish(Some(&b), "missed").await;
            // Nothing but a clear ended after it.
            home.finish(Some(&b), "/clear").await;
            assert_eq!(work.thread(&a).await.turns.len(), 1);
            (a, b, home.project)
        },
        async |work, (a, b, home)| {
            let told = work.until(&a, settled(2)).await;
            let news = agent_reads(&told);
            assert_eq!(news.len(), 1, "{news:?}");
            assert!(
                news[0].contains("missed") && news[0].contains("You meant to: finish the job"),
                "{news:?}"
            );
            assert!(work.listed(&a).await.waits.is_empty());
            // The watch ended with it.
            work.of(home).finish(Some(&b), "and once more").await;
            assert_eq!(work.until(&a, settled(2)).await.turns.len(), 2);
        },
    );
}

/// However long the late request is on its way, a turn that ended in the
/// very millisecond the wait was asked ended since (#5389). Several come at
/// once here, so that each next one waits until the last one is written.
#[test]
fn a_remote_wait_cut_short_hears_of_a_turn_that_ended_as_it_was_asked() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart_with(
        root.path(),
        || Agents::new(harnesses()),
        async |work| {
            let (home, _) = work.beside("Home").await;
            let (a, _) = work.finish(None, "watcher").await;
            let mut missed = Vec::new();
            for _ in 0..8 {
                let (b, _) = home.finish(None, "watched").await;
                let waits = (work, a.clone());
                wait_cut_short(root.path(), waits, (&home, &b), CutShort::Before).await;
                let sent = home.send(Some(&b), "missed").await;
                home.ended(&sent).await;
                missed.push(sent);
            }
            (a, missed, home.project)
        },
        |_, work, (_, missed, home)| {
            let (work, home) = (
                store_in(root.path(), work).0,
                store_in(root.path(), *home).0,
            );
            for sent in missed {
                let asked = "SELECT until - lasts FROM agents_waits WHERE subject = ?1";
                let asked: i64 = work
                    .query_row(asked, [sent["task"].as_str()], |row| row.get(0))
                    .unwrap();
                let ended = "UPDATE agents_turns SET ended_at = ?1 WHERE id = ?2";
                let turn = sent["turn"].as_str();
                assert_eq!(
                    home.execute(ended, rusqlite::params![asked, turn]).unwrap(),
                    1
                );
            }
        },
        async |work, (a, missed, _)| {
            let heard = |view: &ThreadView| agent_reads(view).concat().matches("missed").count();
            let told = work.until(&a, |view| heard(view) >= missed.len()).await;
            assert_eq!(heard(&told), missed.len());
            work.until_waits(&a, 0).await;
        },
    );
}

#[test]
fn a_remote_wait_cut_short_that_is_refused_ends_and_says_so() {
    for archived in [false, true] {
        let root = tempfile::tempdir().unwrap();
        across_a_restart(
            root.path(),
            || Agents::new(harnesses()),
            async |work| {
                let (home, _) = work.beside("Home").await;
                let (a, _) = work.finish(None, "watcher").await;
                let (b, _) = home.finish(None, "watched").await;
                let (waits, on) = ((work, a.clone()), (&home, &b));
                wait_cut_short(root.path(), waits, on, CutShort::Before).await;
                if archived {
                    work.archive(work.person(), &a, true).await.unwrap();
                }
                home.archive(home.person(), &b, true).await.unwrap();
                home.delete(home.person(), &b).await.unwrap();
                (a, b)
            },
            async |work, (a, b)| {
                if archived {
                    // Its Person put it away: it only waits no longer.
                    work.until_waits(&a, 0).await;
                    assert_eq!(work.thread(&a).await.turns.len(), 1);
                    return;
                }
                let told = work.until(&a, settled(2)).await;
                let news = agent_reads(&told);
                assert_eq!(news.len(), 1, "{news:?}");
                assert!(
                    news[0].contains("could not be set again: There is no such Task.")
                        && news[0].contains("You meant to: finish the job"),
                    "{news:?}"
                );
                let says = "Stopped waiting on a Task of another Project.".to_owned();
                assert_eq!(person_lines(&told), [(says, Some(b))]);
                assert!(work.listed(&a).await.waits.is_empty());
                assert_eq!(work.events_of(&a, "wait.ended").await.len(), 1);
            },
        );
    }
}

/// The Agent asks again for a wait it has, and only its second request is
/// cut short: the turn that ends then is the first one's news.
#[test]
fn a_remote_wait_finished_late_is_not_told_what_its_earlier_watch_was() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |work| {
            let (home, _) = work.beside("Home").await;
            let (a, _) = work.finish(None, "watcher").await;
            let (b, _) = home.finish(None, "watched").await;
            let on = json!({"task": b, "project": home.project});
            let agent = agent_of(&work.thread(&a).await);
            work.call(agent, "agents.wait", on).await.unwrap();
            wait_cut_short(root.path(), (work, a.clone()), (&home, &b), CutShort::After).await;
            let first = "UPDATE agents_watchers SET watch = watch - 1";
            assert_eq!(
                store_in(root.path(), home.project)
                    .0
                    .execute(first, [])
                    .unwrap(),
                1
            );
            home.finish(Some(&b), "one").await;
            let news = agent_reads(&work.until(&a, settled(2)).await);
            assert!(news[0].contains("Your current watch stays on"), "{news:?}");
            (a, b, home.project)
        },
        async |work, (a, b, home)| {
            confirmed(root.path(), work.project).await;
            assert_eq!(work.listed(&a).await.waits.len(), 1);
            work.of(home).finish(Some(&b), "two").await;
            let news = agent_reads(&work.until(&a, settled(3)).await);
            assert_eq!(news.len(), 2, "{news:?}");
            assert!(
                news[1].contains("two") && news[1].contains("You meant to: finish the job"),
                "{news:?}"
            );
            assert!(work.listed(&a).await.waits.is_empty());
        },
    );
}

/// The Agent asks the other Task and waits on it, cut short. A turn that
/// answered it before is not what it waits for; one that answers it after
/// ends the wait, and what it meant to do is said.
#[test]
fn a_remote_wait_finished_late_ends_with_the_answer_that_came_after_it() {
    for after in [false, true] {
        let root = tempfile::tempdir().unwrap();
        across_a_restart(
            root.path(),
            || Agents::new(harnesses()),
            async |work| {
                let (home, _) = work.beside("Home").await;
                let (a, _) = work.finish(None, "watcher").await;
                let (b, _) = home.finish(None, "watched").await;
                let agent = agent_of(&work.thread(&a).await);
                let ask = json!({"thread": b, "project": home.project, "text": "count"});
                work.call(agent, "agents.send", ask).await.unwrap();
                work.until(&a, settled(2)).await;
                let (waits, on) = ((work, a.clone()), (&home, &b));
                wait_cut_short(root.path(), waits, on, CutShort::Before).await;
                if after {
                    let later = "UPDATE agents_turns SET ended_at = ended_at + 60000
                                 WHERE rowid = (SELECT MAX(rowid) FROM agents_turns)";
                    let (sql, _) = store_in(root.path(), home.project);
                    sql.execute(later, []).unwrap();
                }
                (a, b, home.project)
            },
            async |work, (a, b, home)| {
                if after {
                    work.until_waits(&a, 0).await;
                } else {
                    confirmed(root.path(), work.project).await;
                    assert_eq!(work.listed(&a).await.waits.len(), 1);
                    work.of(home).finish(Some(&b), "a result").await;
                }
                let news = agent_reads(&work.until(&a, settled(3)).await);
                let news = news.last().unwrap();
                assert_eq!(news.contains("a result"), !after, "{news:?}");
                assert!(news.contains("You meant to: finish the job"), "{news:?}");
                assert!(work.listed(&a).await.waits.is_empty());
            },
        );
    }
}

#[tokio::test]
async fn a_remote_wait_whose_caller_went_away_is_finished_all_the_same() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _, to_arc) = both_ways(arc.path(), mac.path()).await;
    let (a, view) = on_mac.finish(None, "watcher").await;
    let b = on_arc.finished_long_ago(arc.path(), "watched").await;
    let wait = json!({"task": b, "project": on_arc.project, "to": "finish the job"});
    let held = to_arc.hold_watch();
    let asks = on_mac.call(agent_of(&view), "agents.wait", wait);
    let HeldWatch { params, .. } = tokio::select! {
        held = held => held,
        answer = asks => panic!("it was held: {answer:?}"),
    };
    assert!(params.get("asked_ago").is_none(), "{params}");
    // The call is dropped with its caller, and its request never arrived.
    // The next one arrives, and its answer is lost: it is asked once more,
    // later than before, and is the same request there.
    to_arc.cut.store(true, SeqCst);
    confirmed(mac.path(), on_mac.project).await;
    on_arc.finish(Some(&b), "a result").await;
    let told = on_mac.until(&a, settled(2)).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 1, "{news:?}");
    assert!(news[0].contains("a result"), "{news:?}");
    assert!(on_mac.listed(&a).await.waits.is_empty());
}

#[tokio::test]
async fn a_remote_wait_cut_short_stays_with_the_project_that_asked_not_its_copy() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, _) = work.finish(None, "watcher").await;
    let (b, _) = home.finish(None, "watched").await;
    wait_cut_short(root.path(), (&work, a), (&home, &b), CutShort::Before).await;
    let copy = work.restored_beside(root.path()).await;
    let unconfirmed = |project| -> i64 {
        let count = "SELECT COUNT(*) FROM agents_remote_waits WHERE numbered IS NULL";
        let sql = store_in(root.path(), project).0;
        sql.query_row(count, [], |row| row.get(0)).unwrap()
    };
    assert_eq!(
        (unconfirmed(copy.project), unconfirmed(work.project)),
        (0, 1)
    );
}

/// A Project restored under its own ID asks anew what its file held with
/// no answer, under its new series: one of the old series, come late, would
/// have each request of the new one passed over (ADR 0212).
#[tokio::test]
async fn a_remote_wait_cut_short_is_asked_anew_by_its_project_restored() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (there, here, _) = two_machines(arc.path(), mac.path()).await;
    let (reader, _) = here.finish(None, "watcher").await;
    let task = there.finished_long_ago(arc.path(), "watched").await;
    let (waits, on) = ((&here, reader.clone()), (&there, &task));
    wait_cut_short(mac.path(), waits, on, CutShort::After).await;
    let file = here.backup(mac.path()).await;
    let remove = json!({"project": here.project});
    here.call_in(None, here.person(), "projects.remove", remove)
        .await
        .unwrap();
    here.restore(file, mac.path().join("Restored"), false).await;
    here.resumes(&reader).await;
    confirmed(mac.path(), here.project).await;
    let new = "SELECT r.series = s.id FROM agents_remote_waits r, agents_watch_series s
               WHERE s.seen = 0 ORDER BY r.number DESC LIMIT 1";
    let new: bool = store_in(mac.path(), here.project)
        .0
        .query_row(new, [], |row| row.get(0))
        .unwrap();
    assert!(new, "the request kept the series of the backup");
    there.finish(Some(&task), "after restore").await;
    let news = agent_reads(&here.until(&reader, settled(2)).await);
    assert_eq!(news.len(), 1, "{news:?}");
    assert!(
        news[0].contains("after restore") && news[0].contains("You meant to: finish the job"),
        "{news:?}"
    );
    assert!(here.listed(&reader).await.waits.is_empty());
}

/// An Arc that follows a Question's answer hears of its turn by that
/// alone, so a watch of its own that comes late tells it no more (#4673).
#[tokio::test]
async fn a_remote_wait_finished_late_is_not_told_the_answer_its_arc_follows() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (here, there, to_there, _) = two_machines_with(arc.path(), mac.path(), named).await;
    let (task, _) = there.finish(None, "hi there").await;
    let question = there.asks(&task, "Ship it?").await;
    let reader = here.arc_at_work().await;
    here.points_at(&there, &reader, &task, question).await;
    there.keeps_pointers(mac.path(), 1).await;
    let agent = agent_of(&here.thread(&reader).await);
    let wait = json!({ "task": task, "project": there.project, "to": "new goal" });
    let held = to_there.hold_watch();
    let mut asks = Box::pin(here.call(agent, "agents.wait", wait));
    let held = tokio::select! {
        held = held => held,
        answer = &mut asks => panic!("it was held: {answer:?}"),
    };
    let turns = there.thread(&task).await.turns.len();
    there.answers(question).await;
    there.until(&task, settled(turns + 1)).await;
    drop((asks, held));
    confirmed(arc.path(), here.project).await;
    let news = here.followed(&reader, 1).await;
    assert!(news[0].contains("Your current watch stays on"), "{news:?}");
    assert_eq!(waits_on(&here.listed(&reader).await), 1);
    there.finish(Some(&task), "next result").await;
    let news = here.followed(&reader, 2).await;
    assert_eq!(news.len(), 2, "{news:?}");
    assert!(
        news[1].contains("next result") && news[1].ends_with("You meant to: new goal."),
        "{news:?}"
    );
    assert_eq!(waits_on(&here.listed(&reader).await), 0);
}
