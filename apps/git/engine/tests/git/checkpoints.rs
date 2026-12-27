//! Turn checkpoints, clean filters, folder snapshots and Copy rewinds.

use super::*;

#[tokio::test]
async fn a_turn_is_the_work_tree_from_its_checkpoint_as_it_began_to_as_it_ended() {
    let world = World::committed().await;
    let (thread, first, second) = (ProjectId::new(), ProjectId::new(), ProjectId::new());
    let (thread, first, second) = (thread.to_string(), first.to_string(), second.to_string());
    let turn = |turn: &str| json!({ "scope": { "kind": "turn", "thread": thread, "turn": turn } });
    // Before it began: no checkpoint, so no Turn from git.
    let refused = world.call("git.diff", turn(&first)).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);

    world.write("staged.txt", "staged\n");
    world.git(&["add", "staged.txt"]);
    let index = world.index();
    world.say("turn.started", &thread, &first).await;
    world.checkpoints(1).await;
    // The turn edits, makes and removes files, by its tools or its shell.
    world.write("a.txt", "one\n2\nthree\n");
    world.write("c.txt", "sea\n");
    std::fs::remove_file(world.folder.join("d.txt")).unwrap();
    // While it runs, it is the work tree now.
    assert_eq!(
        paths(&world.diff(turn(&first)).await),
        ["a.txt", "c.txt", "d.txt"]
    );
    world.say("turn.ended", &thread, &first).await;
    world.checkpoints(2).await;
    // What the Person changes after it is no part of it.
    world.write("b.txt", "bee\n");
    let diff = world.diff(turn(&first)).await;
    assert_eq!(paths(&diff), ["a.txt", "c.txt", "d.txt"]);
    let a = diff.files.iter().find(|f| f.path == "a.txt").unwrap();
    assert_eq!((a.added, a.removed), (1, 1));
    let contents: Contents = world
        .ask(
            "git.contents",
            json!({ "scope": turn(&first)["scope"], "path": "a.txt" }),
        )
        .await;
    assert_eq!(contents.old.as_deref(), Some("one\ntwo\nthree\n"));
    assert_eq!(contents.new.as_deref(), Some("one\n2\nthree\n"));

    // The Person's index, branch and status stay as they were.
    assert!(index == world.index(), "the index was written");
    let status = world.status().await;
    assert_eq!(status.branch.as_deref(), Some("main"));
    assert_eq!(world.git(&["log", "--format=%s"]), "first");

    // Going back to the first turn lets go of its checkpoints and of every
    // later turn's.
    world.say("turn.started", &thread, &second).await;
    world.say("turn.ended", &thread, &second).await;
    world.checkpoints(4).await;
    world.say("thread.rewound", &thread, &first).await;
    world.checkpoints(0).await;
    let refused = world.call("git.diff", turn(&first)).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
}

#[tokio::test]
async fn a_turn_keeps_each_file_a_filter_cleans_as_the_index_has_it() {
    let world = World::committed().await;
    world.write(".gitattributes", "*.lfs filter=lfs\n*.raw -filter\n");
    world.write("kept.lfs", "pointer\n");
    world.commit("lfs");
    let (thread, turn) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;
    // The turn changes a filtered file, and makes files in a new folder.
    world.write("kept.lfs", "the file itself\n");
    for made in ["made.lfs", "made.raw", "made.txt"] {
        world.write(&format!("new/deep/{made}"), "made\n");
    }
    world.say("turn.ended", &thread, &turn).await;
    world.checkpoints(2).await;
    let turn = json!({ "scope": { "kind": "turn", "thread": thread, "turn": turn } });
    assert_eq!(
        paths(&world.diff(turn).await),
        ["new/deep/made.raw", "new/deep/made.txt"]
    );
}

/// git hears the log from where it stopped, not from its head: a turn
/// that ended while it was gone gets its "after" once it is back, and one
/// that began then, the tree perhaps changed since, has none (ADR 0082,
/// A5).
#[tokio::test]
async fn a_turn_that_ended_while_git_was_gone_gets_its_checkpoint_after() {
    let world = World::committed().await;
    let ids = || (ProjectId::new().to_string(), ProjectId::new().to_string());
    let ((thread, turn), (other, missed)) = (ids(), ids());
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;
    let world = world.restart(false).await;
    world.write("a.txt", "one\n2\nthree\n");
    world.say("turn.ended", &thread, &turn).await;
    world.say("turn.started", &other, &missed).await;
    let world = world.restart(true).await;
    // A turn heard live after them: git has heard them all.
    let (later, now) = ids();
    world.say("turn.started", &later, &now).await;
    let kept = world.checkpoints(3).await;
    assert!(!kept.iter().any(|kept| kept.contains(&missed)), "{kept:?}");
    let turn = json!({ "scope": { "kind": "turn", "thread": thread, "turn": turn } });
    assert_eq!(paths(&world.diff(turn).await), ["a.txt"]);
}

/// A turn heard begun or ended again, as after a crash before git said it
/// handled it, keeps its checkpoints as they were first kept.
#[tokio::test]
async fn a_turn_heard_again_keeps_its_checkpoints_as_first_kept() {
    let world = World::committed().await;
    let (thread, turn) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    let sha = |when: &str| {
        let name = format!("refs/banda/checkpoints/{thread}/{turn}/{when}");
        world.git(&["rev-parse", &name])
    };
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;
    let before = sha("before");
    world.write("a.txt", "one\n2\nthree\n");
    world.say("turn.started", &thread, &turn).await;
    world.say("turn.ended", &thread, &turn).await;
    world.checkpoints(2).await;
    assert_eq!(sha("before"), before);
    let after = sha("after");
    world.write("a.txt", "one\n2\n3\n");
    world.say("turn.ended", &thread, &turn).await;
    // A turn heard after it: git has heard it.
    let next = ProjectId::new().to_string();
    world.say("turn.started", &thread, &next).await;
    world.checkpoints(3).await;
    assert_eq!((sha("before"), sha("after")), (before, after));
}

#[tokio::test]
async fn a_turn_heard_begun_twice_is_let_go_once() {
    let world = World::committed().await;
    let (thread, turn) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;
    // As after a restart: the turn begins again.
    world.say("turn.started", &thread, &turn).await;
    world.say("turn.ended", &thread, &turn).await;
    world.checkpoints(2).await;
    world.say("thread.rewound", &thread, &turn).await;
    world.checkpoints(0).await;
}

#[tokio::test]
async fn a_deleted_thread_lets_go_of_every_checkpoint_of_its_own() {
    let world = World::committed().await;
    let id = || ProjectId::new().to_string();
    let (thread, other) = (id(), id());
    let (first, second, theirs) = (id(), id(), id());
    for turn in [&first, &second] {
        world.say("turn.started", &thread, turn).await;
        world.say("turn.ended", &thread, turn).await;
    }
    world.say("turn.started", &other, &theirs).await;
    world.checkpoints(5).await;
    // Its Person deleted it: every turn of it goes, and another Thread's
    // stays.
    world.say_of_thread("thread.deleted", &thread).await;
    let kept = world.checkpoints(1).await;
    assert_eq!(
        kept,
        [format!("refs/banda/checkpoints/{other}/{theirs}/before")]
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_folders_work_goes_to_another_folder_as_a_snapshot_and_the_old_one_is_not_touched() {
    let world = World::committed().await;
    let (home, home_folder) = world.project("Home").await;
    // The other folder has the same repository, as far as `main`.
    let from = world.folder.display().to_string();
    run_git(&home_folder, &["pull", "--quiet", &from, "main"]);
    // Here the work went on: a commit never pushed, and changes not
    // committed, a file gone and a new one.
    world.git(&["checkout", "--quiet", "-b", "feat/x"]);
    world.write("a.txt", "one\ntwo\nthree\nfour\n");
    let head = world.commit("unpushed");
    world.write("a.txt", "one\ntwo\nthree\nfour\nfive\n");
    std::fs::remove_file(world.folder.join("d.txt")).unwrap();
    world.write("n.txt", "new\n");
    let before = world.git(&["status", "--porcelain"]);
    let index = world.index();

    let person = Participant::Person(world.owner);
    let there = |method: &'static str, params: Value| {
        (world.kernel).call(person, method, Some(home), None, params)
    };
    // It names its own line, the newest first: the other folder has
    // `main`, and not the commit never pushed.
    let main = world.git(&["rev-parse", "main"]);
    let ours: Value = world.call("git.folder_for", json!({})).await.unwrap();
    assert_eq!(ours["tips"], json!([head, main]));
    let known = there("git.folder_for", json!({ "commits": ours["tips"] }))
        .await
        .unwrap();
    assert_eq!(
        (&known["git"], &known["free"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(known["has"], json!([main]));
    // Into the folder itself, as it is free; into a Copy, as the Task
    // worked in one where it leaves.
    assert_eq!(known.get("into_copy"), None);
    let copied = json!({ "commits": ours["tips"], "copied": true });
    let copied = there("git.folder_for", copied).await.unwrap();
    assert_eq!(copied["into_copy"], json!("had"));

    let id = "01234567-89ab-cdef-0123-456789abcdef";
    let pack = json!({ "move": id, "thread": "t-1", "have": known["has"] });
    let packed = world.call("git.pack_folder", pack).await.unwrap();
    assert_eq!(packed["branch"], json!("feat/x"));
    assert_eq!(packed["head"], json!(head));
    assert_eq!(packed["changed"], json!(3));
    // The folder it was packed in is as it was, its index too.
    assert_eq!(world.index(), index);
    assert_eq!(world.git(&["status", "--porcelain"]), before);
    assert_eq!(world.git(&["rev-parse", "HEAD"]), head);

    // Carried as the window carries it, into the other Project's data.
    let data = async |project| {
        let opened = world.kernel.project(project).await.unwrap();
        opened.data().join("moves")
    };
    let (out, into) = (data(world.project).await, data(home).await);
    std::fs::create_dir_all(&into).unwrap();
    let part = into.join(format!("{id}.bundle.part"));
    std::fs::copy(out.join(format!("{id}.bundle")), &part).unwrap();

    let mut unpack = json!({
        "move": id, "thread": "t-1", "branch": "feat/x", "head": head, "sha256": "00",
    });
    let refused = there("git.unpack_folder", unpack.clone())
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "another hash: {refused:?}");
    unpack["sha256"] = packed["sha256"].clone();
    there("git.unpack_folder", unpack.clone()).await.unwrap();

    // The other folder is as this one: the branch, the commit, the changes.
    assert_eq!(run_git(&home_folder, &["status", "--porcelain"]), before);
    assert_eq!(run_git(&home_folder, &["rev-parse", "HEAD"]), head);
    let branch = run_git(&home_folder, &["symbolic-ref", "--short", "HEAD"]);
    assert_eq!(branch, "feat/x");
    let read = |folder: &std::path::Path, name: &str| std::fs::read(folder.join(name)).ok();
    for name in ["a.txt", "b.txt", "d.txt", "n.txt"] {
        assert_eq!(
            read(&home_folder, name),
            read(&world.folder, name),
            "{name}"
        );
    }
    assert!(!part.exists(), "the bundle is taken away");

    // A folder with changes of its own takes none, and no Agent asks.
    std::fs::copy(out.join(format!("{id}.bundle")), &part).unwrap();
    let refused = there("git.unpack_folder", unpack.clone())
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("not committed"), "{refused:?}");
    let agent = Participant::Agent(AgentId::new());
    let refused = (world.kernel)
        .call(agent, "git.folder_for", Some(home), None, json!({}))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
}

#[cfg(unix)]
#[tokio::test]
async fn a_branch_that_went_another_way_there_takes_no_folders_work() {
    let world = World::committed().await;
    let (home, home_folder) = world.project("Home").await;
    let from = world.folder.display().to_string();
    run_git(&home_folder, &["pull", "--quiet", &from, "main"]);
    // Both went on from `main`, each its own way.
    std::fs::write(home_folder.join("theirs.txt"), "theirs\n").unwrap();
    run_git(&home_folder, &["add", "--all"]);
    run_git(&home_folder, &["commit", "--quiet", "-m", "theirs"]);
    world.write("a.txt", "ours\n");
    let head = world.commit("ours");
    world.write("n.txt", "new\n");

    let id = "01234567-89ab-cdef-0123-456789abcdef";
    let pack = json!({ "move": id, "thread": "t-1" });
    let packed = world.call("git.pack_folder", pack).await.unwrap();
    let data = async |project| {
        let opened = world.kernel.project(project).await.unwrap();
        opened.data().join("moves")
    };
    let (out, into) = (data(world.project).await, data(home).await);
    std::fs::create_dir_all(&into).unwrap();
    let part = into.join(format!("{id}.bundle.part"));
    std::fs::copy(out.join(format!("{id}.bundle")), part).unwrap();
    let unpack = json!({
        "move": id, "thread": "t-1", "branch": "main", "head": head,
        "sha256": packed["sha256"],
    });
    let person = Participant::Person(world.owner);
    let refused = (world.kernel)
        .call(person, "git.unpack_folder", Some(home), None, unpack)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("another way"), "{refused:?}");
    assert_eq!(run_git(&home_folder, &["status", "--porcelain"]), "");
    assert!(home_folder.join("theirs.txt").is_file());
}

#[cfg(unix)]
#[tokio::test]
async fn a_task_that_comes_back_in_a_copy_leaves_the_branch_it_left_behind() {
    let world = World::committed().await;
    let (home, home_folder) = world.project("Home").await;
    let from = world.folder.display().to_string();
    run_git(&home_folder, &["pull", "--quiet", &from, "main"]);
    // What its Copy here left as the Task moved away: its branch, with a
    // commit only there.
    run_git(
        &home_folder,
        &["checkout", "--quiet", "-b", "banda/work-1a2b"],
    );
    std::fs::write(home_folder.join("left.txt"), "left\n").unwrap();
    run_git(&home_folder, &["add", "--all"]);
    run_git(&home_folder, &["commit", "--quiet", "-m", "left"]);
    let left = run_git(&home_folder, &["rev-parse", "HEAD"]);
    run_git(&home_folder, &["checkout", "--quiet", "main"]);
    let head = world.git(&["rev-parse", "HEAD"]);

    let id = "01234567-89ab-cdef-0123-456789abcdef";
    let pack = json!({ "move": id, "thread": "t-1" });
    let packed = world.call("git.pack_folder", pack).await.unwrap();
    let data = async |project| {
        let opened = world.kernel.project(project).await.unwrap();
        opened.data().join("moves")
    };
    let (out, into) = (data(world.project).await, data(home).await);
    std::fs::create_dir_all(&into).unwrap();
    let part = into.join(format!("{id}.bundle.part"));
    std::fs::copy(out.join(format!("{id}.bundle")), part).unwrap();
    let unpack = json!({
        "move": id, "thread": "t-1", "branch": "main", "head": head,
        "sha256": packed["sha256"], "copy": "work-1a2b",
    });
    let person = Participant::Person(world.owner);
    let unpacked = (world.kernel)
        .call(person, "git.unpack_folder", Some(home), None, unpack)
        .await
        .unwrap();
    assert_eq!(unpacked["copy"], json!("work-1a2b-2"), "{unpacked}");
    let kept = run_git(&home_folder, &["rev-parse", "banda/work-1a2b"]);
    assert_eq!(kept, left, "the branch it left keeps its work");
}

/// A Copy of the world's Project named `name`, and its folder.
async fn copy_of(world: &World, name: &str) -> PathBuf {
    let made = (world.kernel)
        .call(
            Participant::Person(world.owner),
            "projects.copy",
            None,
            Some(CommandId::new()),
            json!({ "project": world.project, "name": name }),
        )
        .await
        .unwrap();
    PathBuf::from(made["folder"].as_str().unwrap())
}

/// `method` of git asked in the world's Copy `copy`, or in none.
async fn in_copy(
    world: &World,
    copy: Option<&str>,
    method: &str,
    params: &Value,
) -> Result<Value, Refusal> {
    let person = Participant::Person(world.owner);
    (world.kernel)
        .answer_in(
            person,
            method,
            Some(world.project),
            copy,
            None,
            None,
            params.clone(),
        )
        .await
        .map(|answer| answer.value)
}

/// "Edit from here" with its files (ADR 0153): the Copy's work tree goes
/// back to how it was as the turn began, and nothing else of the
/// repository does.
#[tokio::test]
async fn a_copys_files_go_back_to_how_they_were_as_a_turn_began() {
    let world = World::committed().await;
    // Git for Windows would check the Copy's files out with CRLF.
    world.git(&["config", "core.autocrlf", "false"]);
    let folder = copy_of(&world, "quiet-3f2a").await;
    let write = |path: &str, text: &str| {
        let file = folder.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let read = |path: &str| std::fs::read_to_string(folder.join(path)).ok();
    let (thread, turn) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    let ask = json!({ "thread": thread, "turn": turn });
    let copy = Some("quiet-3f2a");

    world
        .tell(json!({ "kind": "thread.started", "thread": thread, "copy": "quiet-3f2a" }))
        .await;
    // Before the turn: a change of the Person's not committed, which the
    // checkpoint holds, and files git ignores, which it does not.
    write(".gitignore", "ignored/\n.env\n");
    write("a.txt", "one\nmine\nthree\n");
    write("ignored/kept.txt", "before\n");
    write(".env", "KEY=1\n");
    // And a file a filter driver cleans, committed, which a checkpoint
    // holds only as the index has it.
    write(".gitattributes", "*.bin filter=keep\n");
    write("big.bin", "v1\n");
    run_git(&folder, &["add", ".gitattributes", "big.bin"]);
    run_git(&folder, &["commit", "--quiet", "-m", "a filtered file"]);
    world.say("turn.started", &thread, &turn).await;
    world.checkpoints(1).await;

    // No checkpoint of another turn; and while this one runs, no rewind,
    // nor while a fork that works in the same Copy does.
    let other = json!({ "thread": thread, "turn": ProjectId::new().to_string() });
    let none = in_copy(&world, copy, "git.rewindable", &other).await;
    assert_eq!(none.unwrap(), json!({}));
    let working = in_copy(&world, copy, "git.rewind", &ask).await.unwrap_err();
    assert_eq!(working.code, Code::Conflict);

    // The turn changes a file, removes one, makes two, one in a folder of
    // its own, commits a part of it, and writes where git ignores.
    write("a.txt", "one\nits\nthree\n");
    std::fs::remove_file(folder.join("d.txt")).unwrap();
    write("new.txt", "new\n");
    write("big.bin", "v2\n");
    run_git(&folder, &["add", "new.txt", "big.bin"]);
    run_git(&folder, &["commit", "--quiet", "-m", "the turn's"]);
    write("made/deep/new.txt", "new\n");
    write("ignored/kept.txt", "after\n");
    // It stops ignoring a file that was there before it: in no checkpoint,
    // so not one it made.
    write(".gitignore", "ignored/\n");
    world.say("turn.ended", &thread, &turn).await;
    world.checkpoints(2).await;
    let (fork, forks) = (ProjectId::new().to_string(), ProjectId::new().to_string());
    world
        .tell(json!({ "kind": "thread.started", "thread": fork, "copy": "quiet-3f2a" }))
        .await;
    world.say("turn.started", &fork, &forks).await;
    world.checkpoints(3).await;
    let working = in_copy(&world, copy, "git.rewind", &ask).await.unwrap_err();
    assert_eq!(working.code, Code::Conflict, "its fork works there");
    world.say("turn.ended", &fork, &forks).await;
    world.checkpoints(4).await;
    let head = run_git(&folder, &["rev-parse", "HEAD"]);
    let index = std::fs::read(folder.join(run_git(&folder, &["rev-parse", "--git-path", "index"])));

    // Only in the Copy the Thread started in.
    for wrong in [None, Some("other")] {
        if wrong.is_some() {
            copy_of(&world, "other").await;
        }
        let refused = in_copy(&world, wrong, "git.rewind", &ask)
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{wrong:?}");
    }

    let differ = in_copy(&world, copy, "git.rewindable", &ask).await.unwrap();
    // a, d, new and made/deep/new, and .gitignore with the .env it let in.
    assert_eq!(differ, json!({ "files": 6 }));
    in_copy(&world, copy, "git.rewind", &ask).await.unwrap();

    assert_eq!(read("a.txt").as_deref(), Some("one\nmine\nthree\n"));
    assert_eq!(read("d.txt").as_deref(), Some("doomed\n"));
    assert_eq!(read("new.txt"), None);
    assert!(
        !folder.join("made").exists(),
        "the folders it left empty go"
    );
    assert_eq!(read("ignored/kept.txt").as_deref(), Some("after\n"));
    assert_eq!(read(".gitignore").as_deref(), Some("ignored/\n.env\n"));
    assert_eq!(read(".env").as_deref(), Some("KEY=1\n"), "ignored then");
    assert_eq!(read("big.bin").as_deref(), Some("v2\n"), "a filter's");
    // The history and the index stay: the turn's commit is still `HEAD`.
    assert_eq!(run_git(&folder, &["rev-parse", "HEAD"]), head);
    let after = std::fs::read(folder.join(run_git(&folder, &["rev-parse", "--git-path", "index"])));
    assert!(index.unwrap() == after.unwrap(), "the index was written");
    // The Project's own folder is as it was.
    assert_eq!(world.git(&["status", "--porcelain"]), "");
    let again = in_copy(&world, copy, "git.rewindable", &ask).await.unwrap();
    assert_eq!(again, json!({ "files": 0 }));
}
