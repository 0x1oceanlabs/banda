//! Per-person task marks (read, later, pin, personal archive) and close/reopen.

use super::*;

/// [`a_task`], and Ann come in as a member, with her session.
async fn a_task_and_ann(engine: &Engine) -> (String, Value, Socket, impl Fn(&[&str]) -> Value) {
    let (work, task, as_agent) = a_task(engine);
    let (_, _, session) = a_member_comes_in(engine, &key()).await;
    (work, task, session, as_agent)
}

/// #3425: what one Person saw of a Task, their Later and their pin are
/// theirs, and another in it sees none of them; the archive is the
/// Task's, so it leaves everyone's list and wakes everyone's Later.
#[tokio::test(flavor = "multi_thread")]
async fn each_person_keeps_their_own_read_later_and_pin_and_the_archive_is_the_tasks() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let mut hers =
        async |method: &str, params: Value| commanded(&mut ann, method, Some(&work), params).await;
    let thread = json!({ "thread": task });
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        engine.banda(&["call", method, "--params", &params, "--project", &work])
    };

    // The owner reads it, puts it off and pins it: Ann's list shows none.
    owner("agents.read", thread.clone());
    owner("agents.later", json!({ "thread": task, "after": "1h" }));
    owner("agents.pin", json!({ "thread": task, "pinned": true }));
    let mine = listed(&owner("agents.tasks", json!({})), &task);
    assert!(
        mine["seen"].is_string() && mine["pinned"].is_number(),
        "{mine}"
    );
    assert_eq!(mine["stands"]["stand"], "later", "{mine}");
    let theirs = listed(&hers("agents.tasks", json!({})).await, &task);
    for mark in ["later", "pinned", "archived"] {
        assert!(theirs.get(mark).is_none(), "{theirs}");
    }
    // She never wrote in it, so it shows her no mark: no call, and read
    // (slice 2), whatever the owner saw.
    assert_eq!(theirs["rung"], "nothing", "{theirs}");
    // Ann writes to it: that wakes no Later of the owner's.
    let wrote = hers("agents.send", json!({ "task": task, "text": "and you" })).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let mine = listed(&owner("agents.tasks", json!({})), &task);
    assert!(mine["later"]["woke"].is_null(), "{mine}");
    // While her message is queued, latest still names the previous turn.
    // Wait for her own turn to end before archiving (#3692, #4903).
    let ended = || {
        let latest = &listed(&owner("agents.tasks", json!({})), &task)["latest"];
        (latest["turn"] == wrote["ok"]["turn"] && latest["state"] == "done").then_some(())
    };
    common::wait_for(Duration::from_secs(30), ended).expect("her turn ends");

    // Ann puts it off too, and the owner archives it: it leaves both
    // lists, every pin goes, and her Later wakes.
    hers("agents.later", json!({ "thread": task, "after": "1h" })).await;
    owner("agents.archive", thread.clone());
    let lists = [
        owner("agents.tasks", json!({})),
        hers("agents.tasks", json!({})).await,
    ];
    for list in lists {
        let listed = listed(&list, &task);
        assert!(
            listed["archived"].is_object() && listed["pinned"].is_null(),
            "{listed}"
        );
        assert!(listed["later"]["woke"].is_object(), "{listed}");
    }
    // Ann brings it back, and the owner's window moves the archive it
    // kept: she took that mark off, so it stays out for both.
    hers("agents.unarchive", thread).await;
    let moved = owner("agents.import_marks", json!({ "archived": [task] }));
    assert_eq!(moved["ok"]["count"], 0, "{moved}");
}

/// #3425: a Person archives a Task for themselves alone: it leaves their
/// list, with their pin and their sleeping Later, and stays in the other's
/// as it was; something new brings it back, and so does their own Bring
/// back, which leaves the Task's archive as it is.
#[tokio::test(flavor = "multi_thread")]
async fn a_person_archives_a_task_for_themselves_alone() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let mut hers =
        async |method: &str, params: Value| commanded(&mut ann, method, Some(&work), params).await;
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        engine.banda(&["call", method, "--params", &params, "--project", &work])
    };
    let mine = json!({ "thread": task, "mine": true });

    // Both pin it and put it off; the owner archives it for themselves.
    for (method, params) in [
        ("agents.pin", json!({ "thread": task, "pinned": true })),
        ("agents.later", json!({ "thread": task, "after": "1h" })),
    ] {
        owner(method, params.clone());
        hers(method, params).await;
    }
    let archived = owner("agents.archive", mine.clone());
    assert!(archived["error"].is_null(), "{archived}");
    let theirs = listed(&owner("agents.tasks", json!({})), &task);
    assert!(
        theirs["hidden"].is_object() && theirs["archived"].is_null(),
        "{theirs}"
    );
    assert_eq!(theirs["stands"]["stand"], "archived", "{theirs}");
    assert!(
        theirs["pinned"].is_null() && theirs["later"]["woke"].is_object(),
        "{theirs}"
    );
    let hers_now = listed(&hers("agents.tasks", json!({})).await, &task);
    assert!(
        hers_now.get("hidden").is_none() && hers_now.get("archived").is_none(),
        "{hers_now}"
    );
    assert!(
        hers_now["pinned"].is_number() && hers_now["later"]["woke"].is_null(),
        "{hers_now}"
    );
    assert_eq!(hers_now["stands"]["stand"], "later", "{hers_now}");
    // In their own Archive, it is refused their pin, as in everyone's.
    let pin = json!({ "thread": task, "pinned": true }).to_string();
    let pinned = engine.refused(&["call", "agents.pin", "--params", &pin, "--project", &work]);
    assert_eq!(pinned["error"]["code"], "conflict", "{pinned}");
    assert_eq!(theirs["can"]["pin"], false, "{theirs}");

    // Ann writes to it: it is back in the owner's list, their archive
    // gone with it, unread as its turn ends, with no call: she wrote last
    // (#4574).
    let wrote = hers("agents.send", json!({ "task": task, "text": "and you" })).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let done = || {
        let theirs = listed(&owner("agents.tasks", json!({})), &task);
        // The previous turn can already be quiet while hers is queued (#4903).
        let latest = &theirs["latest"];
        (latest["turn"] == wrote["ok"]["turn"] && latest["state"] == "done").then_some(theirs)
    };
    let theirs = common::wait_for(Duration::from_secs(30), done).expect("her turn ends");
    assert_eq!(theirs["stands"]["stand"], "turn", "{theirs}");
    assert_eq!(theirs["stands"]["quiet"], true, "{theirs}");
    assert!(theirs.get("hidden").is_none(), "{theirs}");

    // Archived for everyone, then brought back by the owner for themselves
    // alone: the Task's archive stays, and so it stays out for both.
    owner("agents.archive", json!({ "thread": task }));
    owner("agents.unarchive", mine.clone());
    for list in [
        owner("agents.tasks", json!({})),
        hers("agents.tasks", json!({})).await,
    ] {
        let listed = listed(&list, &task);
        assert!(
            listed["archived"].is_object() && listed.get("hidden").is_none(),
            "{listed}"
        );
    }
    // Hidden too, Unarchive for everyone brings it back from both.
    owner("agents.archive", mine);
    owner("agents.unarchive", json!({ "thread": task }));
    let theirs = listed(&owner("agents.tasks", json!({})), &task);
    assert!(
        theirs.get("archived").is_none() && theirs.get("hidden").is_none(),
        "{theirs}"
    );
}

/// #3425: a Task another Person wrote in is closed for everyone: it leaves
/// both lists, says who closed it, takes no message, and nothing new
/// brings it back; only Reopen does, by whoever may write in it. Alone in
/// it, a Person is offered no Close, and a viewer is refused one.
#[tokio::test(flavor = "multi_thread")]
async fn a_task_closed_for_everyone_stays_closed_until_reopened() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let mut hers =
        async |method: &str, params: Value| commanded(&mut ann, method, Some(&work), params).await;
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        engine.banda(&["call", method, "--params", &params, "--project", &work])
    };
    let refuses = |method: &str, params: Value| {
        let params = params.to_string();
        engine.refused(&["call", method, "--params", &params, "--project", &work])
    };
    let closes = json!({ "thread": task, "close": true });

    // Alone in it, the owner is offered Archive and no Close, and is
    // refused one.
    let theirs = listed(&owner("agents.tasks", json!({})), &task);
    assert_eq!(theirs["can"]["close"], false, "{theirs}");
    assert_eq!(theirs["can"]["archive"], true, "{theirs}");
    let alone = refuses("agents.archive", closes.clone());
    assert_eq!(alone["error"]["code"], "conflict", "{alone}");

    // Ann writes in it: now it closes, for everyone.
    let wrote = hers("agents.send", json!({ "task": task, "text": "and you" })).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let ended = || {
        let theirs = listed(&owner("agents.tasks", json!({})), &task);
        let latest = &theirs["latest"];
        (latest["turn"] == wrote["ok"]["turn"] && latest["state"] == "done").then_some(theirs)
    };
    let theirs = common::wait_for(Duration::from_secs(30), ended).expect("her turn ends");
    assert_eq!(theirs["can"]["close"], true, "{theirs}");
    let both = json!({ "thread": task, "close": true, "mine": true });
    let both = refuses("agents.archive", both);
    assert_eq!(both["error"]["code"], "invalid", "{both}");
    let closed = owner("agents.archive", closes.clone());
    assert!(closed["error"].is_null(), "{closed}");
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    let owns = (members.as_array().unwrap().iter()).find(|one| one["owner"] == true);
    let me = owns.expect("the owner")["person"].clone();
    for list in [
        owner("agents.tasks", json!({})),
        hers("agents.tasks", json!({})).await,
    ] {
        let listed = listed(&list, &task);
        assert_eq!(listed["archived"]["by"], me, "{listed}");
        assert_eq!(listed["stands"]["stand"], "archived", "{listed}");
        assert_eq!(listed["can"]["reopen"], true, "{listed}");
        assert_eq!(listed["can"]["close"], false, "{listed}");
    }

    // It takes no message, hers nor the owner's, in words that say it is
    // reopened first; a Later, an Edit and a side chat are refused it too.
    let refused = hers("agents.send", json!({ "task": task, "text": "still?" })).await;
    assert_eq!(
        refused["error"]["message"],
        "This Task is closed for everyone: it takes nothing until it is reopened.",
        "{refused}"
    );
    let later = hers("agents.later", json!({ "thread": task, "after": "1h" })).await;
    assert_eq!(later["error"]["code"], "conflict", "{later}");
    let first = &owner("agents.task", json!({ "thread": task }))["ok"]["turns"][0];
    // Nor are Retry and Edit offered, which it would refuse.
    assert_eq!(first["can"]["rewind"], false, "{first}");
    let first = &first["id"];
    let edit = refuses("agents.may_rewind", json!({ "turn": first }));
    assert_eq!(edit["error"]["code"], "conflict", "{edit}");
    // Nor does its session, by a side chat.
    let side = refuses("agents.side_chat", json!({ "thread": task }));
    assert_eq!(side["error"]["code"], "conflict", "{side}");
    // Closed again, nothing is written; a viewer is refused a Close.
    assert!(owner("agents.archive", closes.clone())["error"].is_null());
    let mut viewer = comes_in_as(&engine, "viewer", "Vic").await;
    let viewed = commanded(&mut viewer, "agents.archive", Some(&work), closes).await;
    assert!(viewed["error"].is_object(), "{viewed}");

    // Ann reopens it: it is back in both lists, and takes her message.
    let reopened = hers("agents.unarchive", json!({ "thread": task })).await;
    assert!(reopened["error"].is_null(), "{reopened}");
    let theirs = listed(&owner("agents.tasks", json!({})), &task);
    assert!(theirs.get("archived").is_none(), "{theirs}");
    let first = &owner("agents.task", json!({ "thread": task }))["ok"]["turns"][0];
    assert_eq!(first["can"]["rewind"], true, "{first}");
    let wrote = hers("agents.send", json!({ "task": task, "text": "again" })).await;
    assert!(wrote["error"].is_null(), "{wrote}");
}

/// Undo names a particular Close. Two windows may close a Task at
/// once, or reopen it and close it again before the toast goes (#5081).
#[tokio::test(flavor = "multi_thread")]
async fn undo_takes_back_only_the_close_that_wrote_the_mark() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let owner = |method: &str, params: Value| {
        engine.banda(&[
            "call",
            method,
            "--params",
            &params.to_string(),
            "--project",
            &work,
        ])
    };
    let row = || listed(&owner("agents.tasks", json!({})), &task);
    // Alone in the Task, the owner can undo an ordinary Archive.
    // The next one is still on their screen when Ann starts writing.
    let plain = json!({ "thread": task, "only_plain": true });
    assert_eq!(row()["can"]["close"], false);
    owner("agents.archive", json!({ "thread": task }));
    owner("agents.unarchive", plain.clone());
    assert!(row().get("archived").is_none());
    let missing = commanded(&mut ann, "agents.unarchive", Some(&work), plain.clone()).await;
    assert_eq!(missing["error"]["code"], "conflict", "{missing}");
    owner("agents.archive", json!({ "thread": task }));
    let wrote = commanded(
        &mut ann,
        "agents.send",
        Some(&work),
        json!({ "task": task, "text": "also here" }),
    )
    .await;
    assert!(wrote["error"].is_null(), "{wrote}");
    // Close may already be offered while Ann's message is queued (#4903).
    let now = common::wait_for(Duration::from_secs(30), || {
        let now = row();
        let latest = &now["latest"];
        (latest["turn"] == wrote["ok"]["turn"] && latest["state"] == "done").then_some(now)
    })
    .expect("her turn ends");
    assert_eq!(now["can"]["close"], true, "{now}");

    let close = |command: banda_kernel::CommandId| {
        json!({
            "type": "call", "id": 1, "project": work, "method": "agents.archive",
            "params": { "thread": task, "close": true }, "command": command,
        })
    };
    let first = banda_kernel::CommandId::new();
    let second = banda_kernel::CommandId::new();
    for command in [first, second] {
        let reply = called(&mut ann, close(command)).await;
        assert!(reply["error"].is_null(), "{reply}");
    }
    let undo = |command: banda_kernel::CommandId| json!({ "thread": task, "undo_close": command });
    for (method, params) in [
        ("agents.archive", undo(first)),
        ("agents.archive", plain.clone()),
        (
            "agents.unarchive",
            json!({ "thread": task, "mine": true, "only_plain": true }),
        ),
        (
            "agents.unarchive",
            json!({ "thread": task, "close": true, "only_plain": true }),
        ),
        (
            "agents.unarchive",
            json!({ "thread": task, "undo_close": first, "only_plain": true }),
        ),
        (
            "agents.unarchive",
            json!({ "thread": task, "mine": true, "undo_close": first }),
        ),
        (
            "agents.unarchive",
            json!({ "thread": task, "close": true, "undo_close": first }),
        ),
    ] {
        let reply = commanded(&mut ann, method, Some(&work), params).await;
        assert_eq!(reply["error"]["code"], "invalid", "{reply}");
    }
    // The owner's Undo of that ordinary Archive cannot reopen Ann's Close.
    let stale = engine.refused(&[
        "call",
        "agents.unarchive",
        "--params",
        &plain.to_string(),
        "--project",
        &work,
    ]);
    assert_eq!(stale["error"]["code"], "conflict", "{stale}");
    assert_eq!(row()["archived"]["close_id"], json!(first));

    // The second command wrote nothing. Its Undo leaves the first in place.
    let refused = commanded(&mut ann, "agents.unarchive", Some(&work), undo(second)).await;
    assert_eq!(refused["error"]["code"], "conflict", "{refused}");
    assert_eq!(row()["archived"]["close_id"], json!(first));

    // The owner reopens it and closes it again while Ann can still click Undo.
    owner("agents.unarchive", json!({ "thread": task }));
    let mine = json!({ "thread": task, "mine": true });
    let hid = commanded(&mut ann, "agents.archive", Some(&work), mine).await;
    assert!(hid["error"].is_null(), "{hid}");
    owner("agents.archive", json!({ "thread": task, "close": true }));
    let latest = row()["archived"]["close_id"].clone();
    assert!(latest.is_string() && latest != json!(first));
    // A caller copying an absent close_id must never turn a conditional
    // Undo into an unconditional Reopen by sending null.
    let missing = json!({ "thread": task, "undo_close": null });
    let bad = commanded(&mut ann, "agents.unarchive", Some(&work), missing).await;
    assert_eq!(bad["error"]["code"], "invalid", "{bad}");
    let refused = commanded(&mut ann, "agents.unarchive", Some(&work), undo(first)).await;
    assert_eq!(refused["error"]["code"], "conflict", "{refused}");
    assert_eq!(row()["archived"]["close_id"], latest);
    let hers = commanded(&mut ann, "agents.tasks", Some(&work), json!({})).await;
    assert!(listed(&hers, &task)["hidden"].is_object(), "{hers}");

    let back = owner(
        "agents.unarchive",
        json!({ "thread": task, "undo_close": latest }),
    );
    assert!(back["error"].is_null(), "{back}");
    assert!(row().get("archived").is_none());
}

/// #3425: an Agent's Later is kept as the Person its Task acts for keeps
/// theirs, and whoever writes to it wakes it, as before.
#[tokio::test(flavor = "multi_thread")]
async fn a_message_from_another_member_wakes_the_later_its_agent_set() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, as_agent) = a_task_and_ann(&engine).await;
    as_agent(&["call", "agents.later", "--params", r#"{"after":"1h"}"#]);
    let hers = json!({ "task": task, "text": "and you" });
    let wrote = commanded(&mut ann, "agents.send", Some(&work), hers).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let list = engine.banda(&["call", "agents.tasks", "--project", &work]);
    let mine = listed(&list, &task);
    assert_eq!(mine["later"]["woke"]["by"], "message", "{mine}");
}

/// #3425: `agents.tasks` says whose marks it read: the calling Person's,
/// and an Agent's own Person's while no member but them wrote in its Task,
/// no one's after. So an Agent never reads what another put off, pinned
/// or has not looked at, and still which Tasks work, ask or wait.
#[tokio::test(flavor = "multi_thread")]
async fn an_agents_list_shows_its_own_persons_marks_and_no_one_elses() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, as_agent) = a_task_and_ann(&engine).await;
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    let person = |member: bool| {
        let mut members = members.as_array().unwrap().iter();
        let found = members.find(|one| (one["role"] == "member") == member);
        found.expect("the owner and Ann")["person"].clone()
    };
    let (me, her) = (person(false), person(true));
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        let answer = engine.banda(&["call", method, "--project", &work, "--params", &params]);
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        answer
    };
    let mut hers =
        async |method: &str, params: Value| commanded(&mut ann, method, Some(&work), params).await;
    let ended = |task: &Value, turn: &Value| {
        let done = || {
            let latest = listed(&owner("agents.tasks", json!({})), task)["latest"].clone();
            (latest["turn"] == *turn && latest["state"] == "done").then_some(())
        };
        common::wait_for(Duration::from_secs(30), done).expect("the turn ends");
    };

    // Ann begins a Task of her own, and marks it and the owner's; the
    // owner marks theirs.
    let sent = hers("agents.send", json!({ "harness": "fake", "text": "hello" })).await;
    let hers_task = sent["ok"]["task"].clone();
    ended(&hers_task, &sent["ok"]["turn"]);
    for one in [&hers_task, &task] {
        hers("agents.pin", json!({ "thread": one, "pinned": true })).await;
        hers("agents.later", json!({ "thread": one, "after": "1h" })).await;
    }
    owner("agents.read", json!({ "thread": task }));
    owner("agents.pin", json!({ "thread": task, "pinned": true }));

    let list = owner("agents.tasks", json!({}));
    assert_eq!(list["ok"]["reader"], me, "{list}");
    let list = hers("agents.tasks", json!({})).await;
    assert_eq!(list["ok"]["reader"], her, "{list}");
    let put_off = listed(&list, &hers_task);
    assert_eq!(put_off["stands"]["stand"], "later", "{put_off}");

    // The owner's Agent: the owner's marks, as their window reads them.
    let marks = ["later", "seen", "pinned", "hidden", "rung", "stands"];
    let its = as_agent(&["call", "agents.tasks"]);
    assert_eq!(its["ok"]["reader"], me, "{its}");
    let mine = owner("agents.tasks", json!({}));
    for one in [&task, &hers_task] {
        let (its, mine) = (listed(&its, one), listed(&mine, one));
        for mark in marks {
            assert_eq!(its.get(mark), mine.get(mark), "{mark} of {its}");
        }
    }
    let its_own = listed(&its, &task);
    assert!(its_own["pinned"].is_number() && its_own["seen"].is_string());
    let of_hers = listed(&its, &hers_task);
    assert_eq!(of_hers["stands"]["stand"], "open", "{of_hers}");
    assert!(of_hers.get("later").is_none() && of_hers.get("pinned").is_none());
    let one = json!({ "task": hers_task }).to_string();
    let alone = as_agent(&["call", "agents.tasks", "--params", &one]);
    assert_eq!(listed(&alone, &hers_task), of_hers, "read alone");
    let short = as_agent(&["call", "agents.tasks", "--params", r#"{"short":true}"#]);
    let cards = short["ok"]["cards"].as_array().unwrap();
    let card = |task: &Value| cards.iter().find(|card| card["task"] == *task).unwrap();
    assert!(card(&task)["pinned"].is_number(), "{short}");
    assert!(card(&hers_task).get("pinned").is_none(), "{short}");

    // Ann writes in its Task: its Agent reads for no one, and still that
    // each Task is there and how its work stands.
    let wrote = hers("agents.send", json!({ "task": task, "text": "and you" })).await;
    ended(&task, &wrote["ok"]["turn"]);
    let its = as_agent(&["call", "agents.tasks"]);
    assert!(its["ok"]["reader"].is_null(), "{its}");
    for one in [&task, &hers_task] {
        let row = listed(&its, one);
        for mark in ["later", "seen", "pinned", "hidden"] {
            assert!(row.get(mark).is_none(), "{mark} of {row}");
        }
        assert_eq!(row["rung"], "nothing", "it calls no one: {row}");
        assert_eq!(row["stands"]["stand"], "open", "{row}");
        assert_eq!(row["latest"]["state"], "done", "{row}");
    }
    // Nor does any Task wait for it, though its turn ended waits for Ann.
    let waits = json!({ "waits": true });
    let its = as_agent(&["call", "agents.tasks", "--params", &waits.to_string()]);
    assert_eq!(its["ok"]["tasks"], json!([]), "{its}");
    let for_her = hers("agents.tasks", waits).await;
    let hers_waits = listed(&for_her, &task);
    assert_eq!(hers_waits["stands"]["calls"], "done", "{for_her}");
}

/// #3425: on a machine of one Person, an Agent that leads others reads
/// their list as they do, in every field but what only a Person may do,
/// also once another Project's Agent wrote in its Task, whose Person the
/// kernel does not know there.
#[tokio::test(flavor = "multi_thread")]
async fn a_leading_agent_reads_its_persons_list_though_another_projects_agent_wrote_to_it() {
    let engine = start_with_an_agent();
    let (work, task, lead) = a_task(&engine);
    let in_work = |args: &[&str]| engine.banda(&[args, &["--project", &work]].concat());
    let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
    let led = lead(&["call", "agents.send", "--params", &hello])["ok"]["task"].clone();
    let one = json!({ "thread": led, "pinned": true }).to_string();
    in_work(&["call", "agents.pin", "--params", &one]);

    // Once all rests, both read the same rows, field by field.
    let as_theirs = || {
        let mut theirs = in_work(&["call", "agents.tasks"])["ok"].clone();
        let its = lead(&["call", "agents.tasks"])["ok"].clone();
        for row in theirs["tasks"].as_array_mut().unwrap() {
            let row = row.as_object_mut().unwrap();
            row.remove("can");
            row.remove("manages");
        }
        let rows = theirs["tasks"].as_array().unwrap();
        let rest = rows.iter().all(|row| row["latest"]["state"] == "done");
        let same = its["tasks"] == theirs["tasks"] && its["reader"] == theirs["reader"];
        (rest && same).then_some(its)
    };
    let before = common::wait_for(Duration::from_secs(30), as_theirs).expect("the same list");
    let row = |list: &Value| listed(&json!({ "ok": list }), &led);
    assert_eq!(row(&before)["stands"]["calls"], "done", "{before}");
    assert!(row(&before)["pinned"].is_number(), "{before}");

    std::fs::remove_file(engine.dir.path().join("shells.json")).unwrap();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Home"}"#]);
    let home = made["ok"]["id"].as_str().unwrap().to_owned();
    engine.banda(&[
        "call",
        "agents.send",
        "--project",
        &home,
        "--params",
        &hello,
    ]);
    let other = its_agent(&engine);
    let asks = json!({ "project": work, "task": task, "text": "from Home" }).to_string();
    let wrote = other(&["call", "agents.send", "--params", &asks]);
    assert!(wrote.status.success(), "{wrote:?}");
    let heard = || {
        let one = json!({ "thread": task }).to_string();
        let view = in_work(&["call", "agents.task", "--params", &one]);
        view.to_string().contains("from Home").then_some(())
    };
    common::wait_for(Duration::from_secs(30), heard).expect("it was written to");
    let after = common::wait_for(Duration::from_secs(30), as_theirs).expect("the same list still");
    assert_eq!(row(&after), row(&before));

    // In a Project the Person does not trust, the kernel cannot say the
    // Agent stands as an admin there: it reads for no one, and shows no
    // one's marks, never another's. Its session ends with the trust, so it
    // reads by the pass of the turn after.
    let untrust = json!({ "project": work, "trusted": false }).to_string();
    engine.banda(&["call", "projects.trust", "--params", &untrust]);
    std::fs::remove_file(engine.dir.path().join("shells.json")).unwrap();
    let again = json!({ "task": task, "text": "and again" }).to_string();
    in_work(&["call", "agents.send", "--params", &again]);
    let lead = its_agent(&engine);
    let its = lead(&["call", "agents.tasks"]);
    assert!(its.status.success(), "{its:?}");
    let its: Value = serde_json::from_slice(&its.stdout).unwrap();
    assert!(its["ok"]["reader"].is_null(), "{its}");
    for row in its["ok"]["tasks"].as_array().unwrap() {
        for mark in ["later", "seen", "pinned", "hidden"] {
            assert!(row.get(mark).is_none(), "{mark} of {row}");
        }
    }
}

/// #3425, slice 2: a Task calls the one who wrote in it last. Ann writes
/// after the owner and its turn ends: it calls her; the owner, who wrote
/// before, sees it unread with no call, Done's mark in their list and
/// nothing in their counts (#4574); Carol, who never wrote, no call and
/// no mark.
#[tokio::test(flavor = "multi_thread")]
async fn a_task_calls_the_one_who_wrote_last_and_the_others_see_it_unread() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let mine = || {
        listed(
            &engine.banda(&["call", "agents.tasks", "--project", &work]),
            &task,
        )
    };
    let first = mine()["latest"]["turn"].clone();
    let hers = json!({ "task": task, "text": "and you" });
    let wrote = commanded(&mut ann, "agents.send", Some(&work), hers).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let ended = || {
        let latest = mine()["latest"].clone();
        (latest["turn"] != first && latest["state"] == "done").then_some(())
    };
    common::wait_for(Duration::from_secs(30), ended).expect("her turn ends");
    let theirs = listed(
        &commanded(&mut ann, "agents.tasks", Some(&work), json!({})).await,
        &task,
    );
    assert_eq!(theirs["stands"]["calls"], "done", "{theirs}");
    assert!(theirs.get("rung").is_none(), "{theirs}");
    let mine = mine();
    assert_eq!(mine["stands"]["stand"], "turn", "{mine}");
    assert_eq!(mine["stands"]["calls"], "done", "{mine}");
    assert_eq!(mine["stands"]["quiet"], true, "{mine}");
    assert!(mine["seen"].is_null() && mine["rung"] == "unread", "{mine}");
    let counted = engine.banda(&["status"])["agents"]["threads"].clone();
    let calls = |row: &Value| row["thread"] == task;
    assert!(!counted.as_array().unwrap().iter().any(calls), "{counted}");
    // Carol comes in, and never wrote in it.
    let made = engine.banda(&[
        "call",
        "network.invite",
        "--params",
        r#"{"role":"member","name":"Carol"}"#,
    ]);
    let carol = key();
    let device = invited_in(&engine, &secret_of(&engine, &made), &carol, "Carol's").await;
    let (mut carol, welcome) = come_in_from(engine.door(), &device, &carol, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let hers = commanded(&mut carol, "agents.tasks", Some(&work), json!({})).await;
    let hers = listed(&hers, &task);
    assert_eq!(hers["stands"]["stand"], "open", "{hers}");
    assert_eq!(hers["rung"], "nothing", "{hers}");
    // No mark either: its latest turn reads as seen, so it is not unread.
    assert_eq!(hers["seen"], hers["latest"]["turn"], "{hers}");
}
