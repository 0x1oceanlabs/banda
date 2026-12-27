//! Committing, pushing, pulling, branches, hooks, watch/fetch, prompts and repository locking.

use super::*;

#[tokio::test]
async fn the_button_commits_every_change_and_pushes_it() {
    let world = World::committed().await;
    let remote = world.remote();
    world.write("a.txt", "one\nTWO\nthree\n");
    world.write("new.txt", "new\n");
    let said = world
        .act(json!({ "action": "commit_push", "message": "Add new\n\nWith a body.", "thread": "t1" }))
        .await;

    let steps: Vec<&Progress> = said
        .iter()
        .filter(|p| matches!(p, Progress::Step { .. }))
        .collect();
    assert_eq!(
        steps,
        [
            &Progress::Step {
                step: Step::Committing
            },
            &Progress::Step {
                step: Step::Pushing
            }
        ]
    );
    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(
        done(&said),
        &Done {
            title: format!("Committed and pushed {short} to origin/main"),
            detail: Some("Add new".to_owned()),
        }
    );
    // The card's Thread hears each step as it is done.
    assert_eq!(
        world.acted("t1").await,
        [
            format!("Committed 2 files on main: “Add new” ({short})."),
            format!("Pushed main to origin/main, up to {short} “Add new”."),
        ]
    );
    assert_eq!(
        world.git(&["log", "-1", "--format=%B"]),
        "Add new\n\nWith a body."
    );
    let pushed = run_git(&remote, &["rev-parse", "main"]);
    assert_eq!(pushed, world.git(&["rev-parse", "HEAD"]));
    let status = world.status().await;
    assert!(status.files.is_empty());
    assert_eq!(status.remote.as_deref(), Some("origin"));
    assert_eq!((status.ahead, status.behind), (Some(0), Some(0)));
}

/// An act the Person asks for runs in the Project's environment, hooks
/// and all, while what Banda reads by itself runs on the host and asks it
/// nothing (ADR 0084, decisions 4 and 8).
#[tokio::test]
async fn an_act_runs_in_the_projects_environment_and_a_read_on_the_host() {
    let world = World::committed().await;
    world.write("a.txt", "changed\n");
    world.status().await;
    world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(world.asks.all(), [], "bookkeeping starts nothing there");

    world
        .act(json!({ "action": "commit", "message": "Change a" }))
        .await;
    let asked = world.asks.all();
    assert!(!asked.is_empty());
    let folder = dunce::canonicalize(&world.folder).unwrap();
    for asked in &asked {
        assert_eq!(asked.how, How::Spawn);
        assert_eq!(asked.program.program, "git");
        let whose = (asked.program.whose(), asked.program.holes());
        assert_eq!(whose, (Whose::Act, None), "the Person's, outside the fence");
        let cwd = asked
            .program
            .cwd
            .as_ref()
            .map(|cwd| dunce::canonicalize(cwd).unwrap());
        assert_eq!(cwd, Some(folder.clone()));
        assert_eq!(asked.program.env["LC_ALL"], "C");
        assert!(asked.program.unset.iter().any(|name| name == "GIT_DIR"));
    }
    let commit = asked
        .iter()
        .find(|a| a.program.args.first().is_some_and(|a| a == "commit"));
    assert!(commit.is_some(), "{asked:?}");
    assert_eq!(world.git(&["log", "-1", "--format=%s"]), "Change a");
}

#[tokio::test]
async fn a_new_branch_is_pushed_under_its_own_name_and_followed() {
    let world = World::committed().await;
    world.remote();
    world.write("a.txt", "changed\n");
    let said = world
        .act(json!({ "action": "commit_push", "message": "Change a", "branch": "feature/a", "thread": "t1" }))
        .await;

    assert_eq!(
        said[0],
        Progress::Step {
            step: Step::Branching
        }
    );
    assert!(done(&said).title.ends_with(" to origin/feature/a"));
    let acted = world.acted("t1").await;
    assert!(
        acted[0].starts_with("Made the branch feature/a, and committed 1 file on it: “Change a”"),
        "{acted:?}"
    );
    let status = world.status().await;
    assert_eq!(status.branch.as_deref(), Some("feature/a"));
    assert_eq!(status.upstream.as_deref(), Some("origin/feature/a"));
    assert_eq!(
        world.git(&["rev-parse", "main"]),
        world.git(&["rev-parse", "HEAD~1"])
    );
}

#[tokio::test]
async fn the_staged_prompt_and_commit_take_only_the_chosen_hunk() {
    let world = World::new().await;
    world.write("ten.txt", TEN);
    world.commit("ten");
    world.write(
        "ten.txt",
        &TEN.replace("1\n", "one\n").replace("10\n", "ten\n"),
    );
    let unstaged = world.diff(json!({ "scope": { "kind": "unstaged" } })).await;
    world
        .call("git.stage", hunk_of(&unstaged, "ten.txt", 1))
        .await
        .unwrap();
    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    let files = json!({ "staged": staged.staged.unwrap() });
    let filtered = world
        .diff(json!({ "scope": { "kind": "staged" }, "files": ["ten.txt"] }))
        .await;
    assert!(filtered.staged.is_none());
    let index = world.index();
    world.write("other.txt", "unrelated\n");
    let said = world
        .call("git.prompt", json!({ "files": files }))
        .await
        .unwrap();
    let prompt = said["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("+ten") && !prompt.contains("+one") && !prompt.contains("other.txt"),
        "{prompt}"
    );
    assert_eq!(world.index(), index);

    let said = world
        .act(json!({ "action": "commit", "files": files, "message": "Spell ten" }))
        .await;
    done(&said);
    assert_eq!(
        world.git(&["show", "HEAD:ten.txt"]),
        TEN.replace("10\n", "ten\n").trim_end()
    );
    assert!(world.git(&["diff"]).contains("+one"));
    assert_eq!(
        world.git(&["status", "--porcelain"]),
        " M ten.txt\n?? other.txt"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_file_staged_in_the_real_index_during_the_commit_stays_for_next_time() {
    let world = World::committed().await;
    world.write("a.txt", "chosen\n");
    world.write("b.txt", "for later\n");
    world.git(&["add", "a.txt"]);
    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    // Simulate another git adding a file after our selection was checked.
    world.hook(
        "pre-commit",
        "#!/bin/sh\nunset GIT_INDEX_FILE\ngit add b.txt\n",
    );
    let said = world
        .act(json!({
            "action": "commit", "files": { "staged": staged.staged.unwrap() }, "message": "Change a"
        }))
        .await;
    done(&said);
    assert_eq!(
        world.git(&["show", "--name-only", "--format=", "HEAD"]),
        "a.txt"
    );
    assert_eq!(world.git(&["diff", "--cached", "--name-only"]), "b.txt");
}

#[tokio::test]
async fn a_changed_or_cleared_selection_never_falls_back_to_all_changes() {
    let world = World::committed().await;
    let head = world.git(&["rev-parse", "HEAD"]);
    let ask = json!({ "scope": { "kind": "staged" } });
    world.write("a.txt", "first version\n");
    world.git(&["add", "a.txt"]);
    let files = json!({ "staged": world.diff(ask.clone()).await.staged.unwrap() });
    world.write("a.txt", "other version\n");
    world.git(&["add", "a.txt"]);
    for clear in [false, true] {
        if clear {
            world.git(&["reset", "--quiet"]);
            assert!(world.diff(ask.clone()).await.staged.is_none());
        }
        let index = world.index();
        let refused = world
            .call("git.prompt", json!({ "files": files }))
            .await
            .unwrap_err();
        let said = world
            .act(json!({
                "action": "commit", "message": "First", "files": files, "branch": "topic"
            }))
            .await;
        assert_eq!(failed(&said), refused.message);
        assert!(failed(&said).contains("selection changed"));
        assert_eq!(world.git(&["branch", "--show-current"]), "main");
        assert_eq!(world.git(&["rev-parse", "HEAD"]), head);
        assert_eq!(world.index(), index);
    }
}

#[tokio::test]
async fn a_commit_of_chosen_files_takes_them_alone() {
    let world = World::committed().await;
    world.write("a.txt", "changed\n");
    world.write("b.txt", "changed\n");
    world.git(&["add", "b.txt"]);
    let said = world
        .act(json!({ "action": "commit", "message": "Change a", "files": ["a.txt"], "thread": "t1" }))
        .await;

    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(done(&said).title, format!("Committed {short}"));
    assert_eq!(
        world.acted("t1").await,
        [format!("Committed 1 file on main: “Change a” ({short}).")]
    );
    assert_eq!(
        world.git(&["show", "--name-only", "--format=", "HEAD"]),
        "a.txt"
    );
    assert_eq!(world.git(&["status", "--porcelain"]), " M b.txt");
}

#[tokio::test]
async fn a_commit_needs_a_message_changes_and_a_branch_to_push() {
    let world = World::committed().await;
    let refused = world
        .stream(
            "git.act",
            json!({ "action": "commit", "message": "Nothing" }),
            10,
        )
        .await;
    assert_eq!(
        refused[0]["message"],
        "Nothing to commit: the work tree is clean."
    );
    world.write("a.txt", "changed\n");
    let said = world
        .act(json!({ "action": "commit", "message": "  " }))
        .await;
    assert_eq!(failed(&said), "A commit needs a message.");
    let said = world
        .act(json!({ "action": "push", "message": "No" }))
        .await;
    assert_eq!(
        failed(&said),
        "Only a commit takes a message, files or a new branch."
    );

    world.git(&["checkout", "--quiet", "--detach"]);
    let said = world.act(json!({ "action": "push" })).await;
    assert_eq!(said.len(), 1);
    assert_eq!(failed(&said), "HEAD is detached: check out a branch first.");
}

#[cfg(unix)]
#[tokio::test]
async fn a_hook_says_its_name_and_lines_and_one_that_fails_stops_the_commit() {
    let world = World::committed().await;
    world.hook(
        "pre-commit",
        "#!/bin/sh\necho checking things >&2\nexit 1\n",
    );
    let head = world.git(&["rev-parse", "HEAD"]);
    world.write("a.txt", "changed\n");
    let said = world
        .act(json!({ "action": "commit", "message": "Change a" }))
        .await;

    assert!(
        said.contains(&Progress::Hook {
            name: "pre-commit".to_owned()
        }),
        "{said:?}"
    );
    assert!(
        said.contains(&Progress::Line {
            line: "checking things".to_owned()
        }),
        "{said:?}"
    );
    assert_eq!(
        failed(&said),
        "The pre-commit hook stopped it: checking things"
    );
    assert_eq!(world.git(&["rev-parse", "HEAD"]), head);
}

#[tokio::test]
async fn a_branch_behind_pulls_and_one_that_diverged_cannot_push() {
    let world = World::committed().await;
    world.remote();
    world.theirs("main", "theirs.txt");
    world.git(&["fetch", "--quiet"]);
    assert_eq!(world.status().await.behind, Some(1));

    let said = world.act(json!({ "action": "pull", "thread": "t1" })).await;
    assert_eq!(done(&said).title, "Pulled");
    assert_eq!(
        world.git(&["rev-parse", "HEAD"]),
        world.git(&["rev-parse", "origin/main"])
    );
    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    let pulled = format!("Pulled origin/main into main, which is now at {short} “theirs”.");
    assert_eq!(world.acted("t1").await, std::slice::from_ref(&pulled));
    let said = world.act(json!({ "action": "pull", "thread": "t1" })).await;
    assert_eq!(done(&said).title, "Already up to date");
    assert_eq!(
        world.acted("t1").await.len(),
        1,
        "nothing changed to tell of"
    );

    world.theirs("main", "more.txt");
    world.write("a.txt", "ours\n");
    let said = world
        .act(json!({ "action": "commit_push", "message": "Ours", "thread": "t1" }))
        .await;
    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(
        failed(&said),
        format!(
            "Committed {short}, but the push failed. The remote has commits this branch lacks: pull them first."
        )
    );
    // The commit stays made, and its Thread heard of it.
    assert_eq!(
        world.acted("t1").await,
        [
            pulled,
            format!("Committed 1 file on main: “Ours” ({short}).")
        ]
    );
    world.git(&["fetch", "--quiet"]);
    let said = world.act(json!({ "action": "pull" })).await;
    assert_eq!(
        failed(&said),
        "This branch and its upstream both have commits the other lacks: rebase or merge first."
    );
}

#[tokio::test]
async fn branches_are_made_and_switched_to_a_remote_one_through_its_own() {
    let world = World::committed().await;
    world.remote();
    world.theirs("topic", "topic.txt");
    world.git(&["fetch", "--quiet"]);

    world.write("a.txt", "mine\n");
    world
        .call("git.branch", json!({ "name": "feature", "thread": "t1" }))
        .await
        .unwrap();
    assert_eq!(world.status().await.branch.as_deref(), Some("feature"));
    world.git(&["checkout", "--quiet", "--", "a.txt"]);
    let refused = world
        .call("git.branch", json!({ "name": "main" }))
        .await
        .unwrap_err();
    assert_eq!(refused.message, "A branch of that name is there already.");
    let refused = world
        .call("git.branch", json!({ "name": "a..b" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);

    let switch = |name: &str| world.call("git.switch", json!({ "name": name, "thread": "t1" }));
    switch("origin/topic").await.unwrap();
    let status = world.status().await;
    assert_eq!(status.branch.as_deref(), Some("topic"));
    assert_eq!(status.upstream.as_deref(), Some("origin/topic"));
    switch("main").await.unwrap();
    switch("origin/topic").await.unwrap();
    assert_eq!(world.status().await.branch.as_deref(), Some("topic"));
    // The card's Thread hears where the work is now.
    assert_eq!(
        world.acted("t1").await,
        [
            "Made the branch feature and switched to it; the changes not committed went along.",
            "Made the branch topic, which follows origin/topic, and switched to it.",
            "Switched to the branch main.",
            "Switched to the branch topic, which follows origin/topic.",
        ]
    );

    world.write("topic.txt", "mine\n");
    let refused = world
        .call("git.switch", json!({ "name": "main" }))
        .await
        .unwrap_err();
    assert_eq!(
        refused.message,
        "This would lose changes in some files: commit or stash them first."
    );
    let refused = world
        .call("git.switch", json!({ "name": "nope" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
}

#[tokio::test]
async fn a_folder_becomes_a_repository_once() {
    let world = World::bare().await;
    world.call("git.init", json!({})).await.unwrap();
    assert!(world.status().await.repo);
    let refused = world.call("git.init", json!({})).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    // It ran in the Project's environment, once.
    let inits = world.asks.of("git");
    let args: Vec<_> = inits.iter().map(|asked| &asked.program.args[..]).collect();
    assert_eq!(args, [["init", "--quiet"]]);
}

#[tokio::test]
async fn the_watch_says_the_status_and_then_what_changed() {
    let world = World::committed().await;
    let person = Participant::Person(world.owner);
    let mut heard = world
        .kernel
        .stream(person, "git.watch", Some(world.project), json!({}))
        .await
        .unwrap();
    let first: Status = serde_json::from_value(heard.recv().await.unwrap()).unwrap();
    assert!(first.files.is_empty());

    world.write("new.txt", "new\n");
    let within = std::time::Duration::from_secs(10);
    let next = tokio::time::timeout(within, heard.recv())
        .await
        .unwrap()
        .unwrap();
    let next: Status = serde_json::from_value(next).unwrap();
    assert_eq!(next.files.len(), 1);
}

/// A Copy's branch follows `origin/main`, which its status hides as not
/// its own: the watch fetches it all the same, so the base its work is
/// diffed from moves on with the remote (#2292).
#[tokio::test]
async fn the_watch_fetches_the_base_a_copys_branch_follows() {
    let world = World::committed().await;
    world.remote();
    world.git(&["switch", "--quiet", "-c", "banda/c"]);
    world.git(&["branch", "--quiet", "--set-upstream-to=origin/main"]);
    world.theirs("main", "theirs.txt");
    world.theirs("other", "other.txt");
    let tip = |at: &str| world.git(&["rev-parse", at]);
    let theirs = run_git(
        &world._root.path().join("remote.git"),
        &["rev-parse", "main"],
    );
    assert_ne!(tip("origin/main"), theirs, "not fetched yet");

    let person = Participant::Person(world.owner);
    let mut heard = world
        .kernel
        .stream(person, "git.watch", Some(world.project), json!({}))
        .await
        .unwrap();
    let first: Status = serde_json::from_value(heard.recv().await.unwrap()).unwrap();
    assert_eq!(first.upstream, None, "not its own name");
    let until = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    while tip("origin/main") != theirs {
        assert!(tokio::time::Instant::now() < until, "fetched in time");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    // That branch alone: the Copies of a Project share the others.
    let others = world.git(&[
        "for-each-ref",
        "--format=%(refname)",
        "refs/remotes/origin/other",
    ]);
    assert_eq!(others, "", "only the base is fetched");
}

#[tokio::test]
async fn the_status_is_read_again_at_once_when_a_command_of_banda_wrote() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    let person = Participant::Person(world.owner);
    let mut heard = world
        .kernel
        .stream(person, "git.watch", Some(world.project), json!({}))
        .await
        .unwrap();
    let first: Status = serde_json::from_value(heard.recv().await.unwrap()).unwrap();
    assert_eq!(first.files[0].staged, Some(false));

    world
        .call("git.stage", json!({ "files": ["a.txt"] }))
        .await
        .unwrap();
    // Well before the next read, three seconds on.
    let within = std::time::Duration::from_secs(1);
    let next = tokio::time::timeout(within, heard.recv())
        .await
        .expect("read again at once")
        .unwrap();
    let next: Status = serde_json::from_value(next).unwrap();
    assert_eq!(next.files[0].staged, Some(true));
}

#[tokio::test]
async fn a_prompt_says_what_the_commit_would_take_and_leaves_the_index() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    world.write("new.txt", "new\n");
    let index = world.index();
    let said = world.call("git.prompt", json!({})).await.unwrap();
    let prompt = said["prompt"].as_str().unwrap();

    assert!(
        prompt.contains("Files:\na.txt (+1 −1)\nnew.txt (+1 −0)\n"),
        "{prompt}"
    );
    assert!(prompt.contains("+TWO"), "{prompt}");
    assert!(prompt.contains("Branch: main"), "{prompt}");
    assert!(prompt.contains("Last subjects:\nfirst\n"), "{prompt}");
    assert!(!prompt.contains("branch must be"), "{prompt}");
    assert_eq!(world.index(), index);

    let said = world
        .call(
            "git.prompt",
            json!({ "files": ["new.txt"], "branch": true }),
        )
        .await
        .unwrap();
    let prompt = said["prompt"].as_str().unwrap();
    assert!(prompt.contains("Files:\nnew.txt (+1 −0)\n\n"), "{prompt}");
    assert!(prompt.contains("branch must be"), "{prompt}");

    world.git(&["checkout", "--quiet", "--", "a.txt"]);
    world.git(&["clean", "--quiet", "--force"]);
    let refused = world.call("git.prompt", json!({})).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
}

#[tokio::test]
async fn a_reply_is_a_message_and_a_branch_no_branch_has() {
    let world = World::committed().await;
    world.git(&["branch", "feature/search-box"]);
    let reply = "```json\n{\"subject\": \"Add a search box.\", \"body\": \"- in the header\", \"branch\": \"Search box\"}\n```";
    let said = world
        .call("git.written", json!({ "reply": reply, "branch": true }))
        .await
        .unwrap();
    assert_eq!(
        said,
        json!({ "message": "Add a search box\n\n- in the header", "branch": "feature/search-box-2" })
    );
    let said = world
        .call("git.written", json!({ "reply": "Fix the bar" }))
        .await
        .unwrap();
    assert_eq!(said, json!({ "message": "Fix the bar" }));
}

#[tokio::test]
async fn a_commit_during_a_conflict_waits_for_it_to_be_resolved() {
    let world = World::committed().await;
    world.git(&["checkout", "--quiet", "-b", "other"]);
    world.write("a.txt", "theirs\n");
    world.commit("theirs");
    world.git(&["checkout", "--quiet", "main"]);
    world.write("a.txt", "ours\n");
    world.commit("ours");
    let merged = Command::new("git")
        .args(["merge", "--quiet", "other"])
        .current_dir(&world.folder)
        .output()
        .unwrap();
    assert!(!merged.status.success());
    world.write("b.txt", "changed\n");
    let head = world.git(&["rev-parse", "HEAD"]);

    for ask in [
        json!({ "action": "commit", "message": "Merge" }),
        json!({ "action": "commit", "message": "Merge", "files": ["b.txt"] }),
    ] {
        let said = world.act(ask).await;
        assert_eq!(failed(&said), "Resolve the conflicts first: a.txt.");
    }
    assert_eq!(world.git(&["rev-parse", "HEAD"]), head);
    assert!(world.git(&["status", "--porcelain"]).contains("UU a.txt"));
}

#[tokio::test]
async fn a_commit_of_a_chosen_rename_takes_its_old_path_away() {
    let world = World::committed().await;
    world.git(&["mv", "d.txt", "kept.txt"]);
    world.write("a.txt", "changed\n");
    let said = world
        .call("git.prompt", json!({ "files": ["kept.txt"] }))
        .await
        .unwrap();
    let prompt = said["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("Files:\nd.txt → kept.txt (+0 −0)\n"),
        "{prompt}"
    );

    let said = world
        .act(json!({ "action": "commit", "message": "Keep d", "files": ["kept.txt"] }))
        .await;
    done(&said);
    assert_eq!(
        world.git(&["show", "-M", "--name-status", "--format=", "HEAD"]),
        "R100\td.txt\tkept.txt"
    );
    assert_eq!(world.git(&["status", "--porcelain"]), " M a.txt");
}

#[tokio::test]
async fn a_pull_that_would_lose_changes_says_so() {
    let world = World::committed().await;
    world.remote();
    world.theirs("main", "a.txt");
    world.git(&["fetch", "--quiet"]);
    world.write("a.txt", "mine\n");
    let said = world.act(json!({ "action": "pull" })).await;
    assert_eq!(
        failed(&said),
        "This would lose changes in some files: commit or stash them first."
    );
}

#[tokio::test]
async fn a_pull_whose_upstream_is_gone_says_so() {
    let world = World::committed().await;
    world.remote();
    world.git(&["checkout", "--quiet", "-b", "feature"]);
    world.git(&["push", "--quiet", "-u", "origin", "feature"]);
    world.git(&["push", "--quiet", "origin", "--delete", "feature"]);
    let said = world.act(json!({ "action": "pull" })).await;
    assert_eq!(
        failed(&said),
        "Its upstream origin/feature is gone from the remote."
    );
}

#[tokio::test]
async fn a_branch_that_only_started_from_another_pulls_nothing_as_its_status_says() {
    // As a Copy's branch follows `origin/main` (ADR 0145): the git Pane
    // shows no upstream, and a pull by the same door says the same.
    let world = World::committed().await;
    world.remote();
    world.git(&[
        "switch",
        "--quiet",
        "-c",
        "banda/c",
        "--track",
        "origin/main",
    ]);
    assert_eq!(world.status().await.upstream, None);
    let said = world.act(json!({ "action": "pull" })).await;
    assert_eq!(
        failed(&said),
        "This branch started from origin/main and is pushed nowhere yet: push it first."
    );
    // Its own name under a longer path is still another branch.
    world.git(&["push", "--quiet", "origin", "HEAD:release/banda/c"]);
    world.git(&[
        "branch",
        "--quiet",
        "--set-upstream-to=origin/release/banda/c",
    ]);
    assert_eq!(world.status().await.upstream, None);
}

#[cfg(unix)]
#[tokio::test]
async fn a_push_the_remote_refuses_says_what_it_said() {
    // A remote in a folder runs its hook as a child of this git, so the
    // hook is heard by name too.
    let world = World::committed().await;
    let remote = world.remote();
    let refusing = "#!/bin/sh\necho 'Protected branch' >&2\nexit 1\n";
    executable(&remote.join("hooks/pre-receive"), refusing);
    world.write("a.txt", "changed\n");
    let said = world
        .act(json!({ "action": "commit_push", "message": "Change a" }))
        .await;
    let short = world.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(
        failed(&said),
        format!(
            "Committed {short}, but the push failed. The pre-receive hook stopped it: Protected branch (pre-receive hook declined)"
        )
    );
}

#[tokio::test]
async fn a_branch_in_the_way_of_a_name_takes_it() {
    let world = World::committed().await;
    world.git(&["branch", "fix"]);
    let refused = world
        .call("git.branch", json!({ "name": "fix/login" }))
        .await
        .unwrap_err();
    assert_eq!(
        refused.message,
        "The branch fix is there, so git can make no branch fix/login: name it otherwise."
    );
    world.git(&["branch", "feature/search/box"]);
    let reply = "{\"subject\": \"Add it\", \"branch\": \"feature/search\"}";
    let said = world
        .call("git.written", json!({ "reply": reply, "branch": true }))
        .await
        .unwrap();
    assert_eq!(said["branch"], "feature/search-2");
}

#[tokio::test]
async fn a_switch_says_where_a_branch_is_checked_out_and_prefers_its_own() {
    let world = World::committed().await;
    world.remote();
    world.theirs("topic", "topic.txt");
    world.git(&["fetch", "--quiet"]);
    // A `topic` of its own, which follows nothing.
    world.git(&["branch", "--no-track", "topic", "main"]);
    world
        .call("git.switch", json!({ "name": "origin/topic" }))
        .await
        .unwrap();
    assert_eq!(world.status().await.branch.as_deref(), Some("topic"));
    assert_eq!(
        world.git(&["rev-parse", "HEAD"]),
        world.git(&["rev-parse", "main"])
    );

    world.git(&["checkout", "--quiet", "main"]);
    let elsewhere = world._root.path().join("elsewhere");
    let path = elsewhere.to_str().unwrap();
    world.git(&["worktree", "add", "--quiet", path, "topic"]);
    let refused = world
        .call("git.switch", json!({ "name": "topic" }))
        .await
        .unwrap_err();
    let at = world.git(&["-C", path, "rev-parse", "--show-toplevel"]);
    assert_eq!(
        refused.message,
        format!("topic is checked out in another worktree at {at}.")
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_command_in_one_repository_keeps_none_in_another_waiting() {
    let world = World::committed().await;
    let (second, other) = world.project("Other").await;
    std::fs::write(other.join("a.txt"), "one\n").unwrap();
    run_git(&other, &["add", "--all"]);
    run_git(&other, &["commit", "--quiet", "-m", "first"]);
    world.hook("pre-commit", "#!/bin/sh\nsleep 5\n");
    world.write("a.txt", "changed\n");
    let person = Participant::Person(world.owner);
    let mut slow = (world.kernel)
        .stream(
            person,
            "git.act",
            Some(world.project),
            json!({ "action": "commit", "message": "Slow" }),
        )
        .await
        .unwrap();
    // The commit has begun, and its hook runs.
    while let Some(piece) = slow.recv().await {
        if piece["kind"] == "hook" {
            break;
        }
    }

    std::fs::write(other.join("a.txt"), "changed\n").unwrap();
    let staged = (world.kernel).call(
        person,
        "git.stage",
        Some(second),
        None,
        json!({ "files": ["a.txt"] }),
    );
    tokio::time::timeout(std::time::Duration::from_secs(2), staged)
        .await
        .expect("not kept waiting by the other repository's hook")
        .unwrap();
    assert_eq!(
        run_git(&other, &["diff", "--cached", "--name-only"]),
        "a.txt"
    );
}
