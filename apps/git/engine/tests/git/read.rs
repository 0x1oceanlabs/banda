//! Reading repository status, diffs, commits, refs, contents, viewer boundaries and origin keys.

use super::*;

#[tokio::test]
async fn projects_share_only_an_opaque_key_for_the_same_network_origin() {
    let world = World::bare().await;
    let mut keys = Vec::new();
    for remote in [
        "git@example.org:org/r.git",
        "https://example.org/org/r",
        "https://example.org/other/r",
        "",
    ] {
        let folder = tempfile::tempdir().unwrap();
        repository(folder.path());
        if !remote.is_empty() {
            run_git(folder.path(), &["remote", "add", "origin", remote]);
        }
        let added = world
            .kernel
            .call(
                Participant::Person(world.owner),
                "projects.add",
                None,
                Some(CommandId::new()),
                json!({"folder":folder.path()}),
            )
            .await
            .unwrap();
        assert!(!added.to_string().contains("example.org"));
        keys.push(added["source"].clone());
    }
    assert!(keys[0].is_string());
    assert_eq!(keys[0], keys[1]);
    assert_ne!(keys[1], keys[2]);
    assert!(keys[3].is_null());
}

/// A sidebar subscribed to Projects must hear a change even if no git
/// pane is open. The repository itself appears after its Project.
#[tokio::test]
async fn origin_changes_refresh_the_open_project_and_its_linked_worktree() {
    let world = World::committed().await;
    let linked = tempfile::tempdir().unwrap();
    let path = linked.path().join("checkout");
    world.git(&["worktree", "add", "--detach", path.to_str().unwrap()]);
    let person = Participant::Person(world.owner);
    world
        .kernel
        .call(
            person,
            "projects.add",
            None,
            Some(CommandId::new()),
            json!({"folder": path}),
        )
        .await
        .unwrap();
    let list = async || {
        world
            .kernel
            .call(person, "projects.listed", None, None, Value::Null)
            .await
            .unwrap()
    };
    let before = list().await;
    assert_eq!(before["projects"].as_array().unwrap().len(), 2);
    let mut at = before["at"].as_i64().unwrap();
    let mut last = Value::Null;
    let changed = async |at: i64, last: Value| {
        tokio::time::timeout(std::time::Duration::from_secs(15), async {
            loop {
                let listed = list().await;
                let now = listed["at"].as_i64().unwrap();
                let projects = &listed["projects"];
                let key = &projects[0]["source"];
                if now >= at + 2 && key != &last && key == &projects[1]["source"] {
                    return (now, key.clone());
                }
                tokio::time::sleep(std::time::Duration::from_millis(40)).await;
            }
        })
        .await
        .expect("both source changes were published")
    };
    world.git(&["remote", "add", "origin", "git@github.com:org/banda.git"]);
    (at, last) = changed(at, last).await;
    assert!(last.is_string());
    world.git(&[
        "remote",
        "set-url",
        "origin",
        "git@github.com:org/other.git",
    ]);
    (at, last) = changed(at, last).await;
    let other = last.clone();
    assert!(other.is_string());
    // Both watches must survive a broken config until it is repaired.
    let config = world.folder.join(".git/config");
    let valid = std::fs::read(&config).unwrap();
    std::fs::write(&config, "[unfinished\n").unwrap();
    (at, last) = changed(at, last).await;
    assert!(last.is_null());
    std::fs::write(config, valid).unwrap();
    (at, last) = changed(at, last).await;
    assert_eq!(last, other);
    world.git(&["remote", "remove", "origin"]);
    assert!(changed(at, last).await.1.is_null());
}

#[tokio::test]
async fn a_clean_repository_has_its_branch_and_head_and_no_changes() {
    let world = World::committed().await;
    let status = world.status().await;
    assert!(status.repo);
    assert_eq!(status.branch.as_deref(), Some("main"));
    assert_eq!(status.head, Some(world.git(&["rev-parse", "HEAD"])));
    assert_eq!(status.default_branch.as_deref(), Some("main"));
    assert_eq!(
        (status.upstream, status.ahead, status.behind),
        (None, None, None)
    );
    assert!(status.files.is_empty());
    assert_eq!((status.added, status.removed), (0, 0));
}

#[tokio::test]
async fn a_dirty_repository_says_each_change_with_its_lines() {
    let world = World::committed().await;
    world.write("a.txt", "one\n2\nthree\nfour\n");
    world.git(&["mv", "b.txt", "c.txt"]);
    std::fs::remove_file(world.folder.join("d.txt")).unwrap();
    world.write("new.txt", "fresh\n");
    world.write("staged.txt", "in\nthe\nindex\n");
    world.git(&["add", "staged.txt"]);

    let status = world.status().await;
    let a = file(&status.files, "a.txt");
    assert_eq!(
        (a.status, a.staged, a.added, a.removed),
        (Change::Modified, Some(false), 2, 1)
    );
    let c = file(&status.files, "c.txt");
    assert_eq!(
        (c.status, c.old_path.as_deref()),
        (Change::Renamed, Some("b.txt"))
    );
    assert_eq!((c.staged, c.added, c.removed), (Some(true), 0, 0));
    let d = file(&status.files, "d.txt");
    assert_eq!(
        (d.status, d.staged, d.removed),
        (Change::Deleted, Some(false), 1)
    );
    let new = file(&status.files, "new.txt");
    assert_eq!((new.status, new.added), (Change::Untracked, 1));
    let staged = file(&status.files, "staged.txt");
    assert_eq!(
        (staged.status, staged.staged, staged.added),
        (Change::Added, Some(true), 3)
    );
    assert_eq!(status.files.len(), 5);
    assert_eq!((status.added, status.removed), (6, 2));
}

#[tokio::test]
async fn untracked_files_count_with_their_lines_as_uncommitted_shows_them() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    world.write("new/one.txt", "1\n2\n");
    world.write("new/deep/two.txt", "no newline at its end");
    std::fs::write(world.folder.join("logo.png"), b"\x89PNG\0\0\0").unwrap();

    let status = world.status().await;
    // Each file of a new folder is one of its own.
    let one = file(&status.files, "new/one.txt");
    assert_eq!((one.status, one.added), (Change::Untracked, 2));
    assert_eq!(file(&status.files, "new/deep/two.txt").added, 1);
    assert_eq!(file(&status.files, "logo.png").added, 0);
    assert_eq!(status.files.len(), 4);
    assert_eq!((status.added, status.removed), (4, 1));
    // As many as the Diff of what is not committed has.
    let diff = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(diff.files.len(), 4);
    let lines: u32 = diff.files.iter().map(|f| f.added).sum();
    assert_eq!(lines, status.added);
}

#[tokio::test]
async fn a_branch_with_an_upstream_is_ahead_and_behind_it() {
    let world = World::committed().await;
    let first = world.git(&["rev-parse", "HEAD"]);
    world.write("a.txt", "theirs\n");
    world.commit("theirs");
    world.git(&["remote", "add", "origin", "../nowhere"]);
    world.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    world.git(&["reset", "--quiet", "--hard", &first]);
    world.git(&["config", "branch.main.remote", "origin"]);
    world.git(&["config", "branch.main.merge", "refs/heads/main"]);
    world.write("e.txt", "ours\n");
    world.commit("ours");
    world.write("f.txt", "ours too\n");
    world.commit("ours too");

    let status = world.status().await;
    assert_eq!(status.upstream.as_deref(), Some("origin/main"));
    assert_eq!((status.ahead, status.behind), (Some(2), Some(1)));
}

#[tokio::test]
async fn the_default_checked_out_with_no_upstream_is_compared_with_the_remote_copy() {
    let world = World::committed().await;
    world.git(&["branch", "master"]);
    world.git(&["remote", "add", "origin", "../nowhere"]);
    world.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    world.write("e.txt", "ours\n");
    world.commit("ours");

    let changes = world.diff(json!({ "scope": { "kind": "changes" } })).await;
    // As the status counts it: not `master`, the next name tried.
    let base = changes.base.as_ref().map(|base| base.name.as_str());
    assert_eq!(base, Some("origin/main"));
    assert_eq!(paths(&changes), ["e.txt"]);
    assert_eq!(world.status().await.ahead_of_default, Some(1));
}

#[tokio::test]
async fn a_branch_that_only_started_from_the_remotes_default_is_not_pushed_yet() {
    // As a Copy's branch is made (ADR 0145): it follows `origin/main`,
    // which then moves on.
    let world = World::committed().await;
    world.git(&["remote", "add", "origin", "../nowhere"]);
    world.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    world.git(&["switch", "--quiet", "-c", "banda/c"]);
    world.git(&["branch", "--quiet", "--set-upstream-to=origin/main"]);
    world.write("e.txt", "ours\n");
    world.commit("ours");
    world.git(&["switch", "--quiet", "main"]);
    world.write("g.txt", "theirs\n");
    world.commit("theirs");
    world.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    world.git(&["switch", "--quiet", "banda/c"]);

    let status = world.status().await;
    assert_eq!(status.upstream, None, "not its own name: not pushed");
    assert_eq!((status.ahead, status.behind), (None, None));
    assert_eq!(status.ahead_of_default, Some(1));
}

#[tokio::test]
async fn a_branch_never_pushed_counts_its_commits_past_the_default() {
    let world = World::committed().await;
    world.remote();
    assert_eq!(world.status().await.ahead_of_default, None);
    world.git(&["switch", "--quiet", "-c", "fresh"]);
    assert_eq!(world.status().await.ahead_of_default, Some(0));
    world.write("e.txt", "ours\n");
    world.commit("ours");
    assert_eq!(world.status().await.ahead_of_default, Some(1));
}

#[tokio::test]
async fn a_repository_with_no_commits_has_a_branch_but_no_head() {
    let world = World::new().await;
    world.write("first.txt", "hello\nworld\n");
    world.write("later.txt", "later\n");
    world.git(&["add", "first.txt"]);

    let status = world.status().await;
    assert!(status.repo);
    assert_eq!(
        (status.branch.as_deref(), status.head),
        (Some("main"), None)
    );
    assert_eq!(status.default_branch, None);
    let first = file(&status.files, "first.txt");
    assert_eq!((first.status, first.added), (Change::Added, 2));
    assert_eq!(file(&status.files, "later.txt").status, Change::Untracked);

    let uncommitted = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(paths(&uncommitted), ["first.txt", "later.txt"]);
    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    assert_eq!(paths(&staged), ["first.txt"]);
    assert!(staged.patch.contains("+hello"), "{}", staged.patch);
    let changes = world.diff(json!({ "scope": { "kind": "changes" } })).await;
    assert_eq!(paths(&changes), ["first.txt", "later.txt"]);
    assert_eq!(changes.base, None);
    let commits: Vec<Commit> = world.ask("git.commits", json!({})).await;
    assert!(commits.is_empty());
    let refs: Vec<Ref> = world.ask("git.refs", json!({})).await;
    assert!(refs.is_empty());
}

#[tokio::test]
async fn changes_compare_a_feature_branch_and_its_work_with_where_it_left_main() {
    let world = World::committed().await;
    world.git(&["switch", "--quiet", "-c", "feature"]);
    world.write("feature.txt", "a feature\n");
    world.commit("a feature");
    world.git(&["switch", "--quiet", "main"]);
    world.write("main.txt", "main moves on\n");
    let left = world.git(&["merge-base", "main", "feature"]);
    world.commit("main moves on");
    world.git(&["switch", "--quiet", "feature"]);
    world.write("a.txt", "one\ntwo\nthree\nand more\n");
    world.write("untracked.txt", "not yet added\n");
    let before = world.git(&["status", "--porcelain"]);

    let changes = world.diff(json!({ "scope": { "kind": "changes" } })).await;
    let base = changes.base.as_ref().unwrap();
    assert_eq!(
        (base.name.as_str(), base.sha.as_str()),
        ("main", left.as_str())
    );
    assert_eq!(paths(&changes), ["a.txt", "feature.txt", "untracked.txt"]);
    assert!(!changes.truncated);
    assert!(
        changes
            .patch
            .contains("diff --git a/untracked.txt b/untracked.txt")
    );
    assert!(changes.patch.contains("+and more"));
    assert!(
        !changes.patch.contains("main.txt"),
        "main's own commit is not the branch's"
    );

    let uncommitted = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(paths(&uncommitted), ["a.txt", "untracked.txt"]);
    assert_eq!(uncommitted.base, None);

    let named = world
        .diff(json!({ "scope": { "kind": "changes", "base": "main" } }))
        .await;
    assert_eq!(paths(&named), paths(&changes));
    assert_eq!(
        world.git(&["status", "--porcelain"]),
        before,
        "the index is as it was"
    );

    let commits: Vec<Commit> = world.ask("git.commits", json!({})).await;
    let subjects: Vec<&str> = commits.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["a feature"]);
    let commit = &commits[0];
    assert_eq!(commit.sha, world.git(&["rev-parse", "HEAD"]));
    assert!(commit.sha.starts_with(&commit.short));
    assert_eq!(commit.author, "Ann");
    assert!(commit.time > 1_700_000_000);

    let unknown = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "changes", "base": "nowhere" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(unknown.code, Code::NotFound);
}

#[tokio::test]
async fn a_short_sha_names_its_commit_on_github_where_the_folder_has_it_and_a_remote_there() {
    let world = World::committed().await;
    let head = world.git(&["rev-parse", "HEAD"]);
    let tree = world.git(&["rev-parse", "HEAD^{tree}"]);
    let asked = json!({ "shas": [&head[..7], "0000000", "not-a-sha", &tree[..12], &head] });

    // No remote on github.com: nothing is a link.
    let none: Vec<Option<String>> = world.ask("git.named", asked.clone()).await;
    assert_eq!(none, [None, None, None, None, None]);

    world.git(&["remote", "add", "origin", "git@github.com:octo/app.git"]);
    let named: Vec<Option<String>> = world.ask("git.named", asked).await;
    let address = Some(format!("https://github.com/octo/app/commit/{head}"));
    // A commit by its start or whole; never a tree, nor a word.
    assert_eq!(named, [address.clone(), None, None, None, address]);
}

#[tokio::test]
async fn staged_is_the_index_against_head() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    world.git(&["add", "a.txt"]);
    world.write("b.txt", "unstaged\n");
    world.write("untracked.txt", "no\n");

    let staged = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    assert_eq!(paths(&staged), ["a.txt"]);
    assert_eq!((staged.files[0].added, staged.files[0].removed), (1, 1));
    assert!(staged.patch.contains("+TWO"));
}

#[tokio::test]
async fn a_repository_of_sha256_objects_is_compared_with_its_own_empty_tree() {
    let world = World::bare().await;
    world.git(&["init", "--quiet", "--object-format=sha256"]);
    world.write("first.txt", "hello\nworld\n");
    world.git(&["add", "first.txt"]);

    let status = world.status().await;
    assert_eq!(file(&status.files, "first.txt").added, 2);
    let first = world.diff(json!({ "scope": { "kind": "staged" } })).await;
    assert_eq!(paths(&first), ["first.txt"]);
    assert!(first.patch.contains("+hello"), "{}", first.patch);
}

#[tokio::test]
async fn a_commit_is_compared_with_its_parent_and_the_first_with_nothing() {
    let world = World::committed().await;
    let root = world.git(&["rev-parse", "HEAD"]);
    world.write("a.txt", "one\ntwo\nthree\nfour\n");
    let second = world.commit("second");
    world.write("a.txt", "later work\n");

    let commit = world
        .diff(json!({ "scope": { "kind": "commit", "sha": second } }))
        .await;
    assert_eq!(paths(&commit), ["a.txt"]);
    assert_eq!((commit.files[0].added, commit.files[0].removed), (1, 0));
    assert!(commit.patch.contains("+four") && !commit.patch.contains("later work"));

    let first = world
        .diff(json!({ "scope": { "kind": "commit", "sha": root[..12] } }))
        .await;
    assert_eq!(paths(&first), ["a.txt", "b.txt", "d.txt"]);
    assert!(first.patch.contains("new file mode"));

    let missing = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "commit", "sha": "deadbeef" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(missing.code, Code::NotFound);
    let option = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "commit", "sha": "--output=x" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(option.code, Code::Invalid);
}

#[tokio::test]
async fn a_compare_shows_what_the_head_changed_since_it_left_the_base() {
    let world = World::committed().await;
    world.git(&["checkout", "--quiet", "-b", "feature"]);
    world.write("a.txt", "one\ntwo\nthree\nfeature\n");
    let head = world.commit("feature");
    world.git(&["checkout", "--quiet", "-"]);
    world.write("b.txt", "the base moved on\n");
    let base = world.commit("base");

    let compare = world
        .diff(json!({ "scope": { "kind": "compare", "base": base, "head": head } }))
        .await;
    assert_eq!(
        paths(&compare),
        ["a.txt"],
        "the base's own commit is not the head's"
    );
    assert!(compare.patch.contains("+feature"));

    // A commit the folder lacks, of a repository not on github.com, is
    // fetched from nowhere.
    let elsewhere = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "commit", "sha": "a".repeat(40), "from": "https://example.com/o/r" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(elsewhere.code, Code::Invalid);

    // Nor from a repository on GitHub that no remote of the folder is.
    world.git(&["remote", "add", "origin", "git@github.com:o/r.git"]);
    let repos: Vec<String> = world.ask("git.repos", json!({})).await;
    assert_eq!(repos, ["https://github.com/o/r"]);
    let theirs = world
        .call(
            "git.diff",
            json!({ "scope": { "kind": "commit", "sha": "a".repeat(40), "from": "https://github.com/x/y" } }),
        )
        .await
        .unwrap_err();
    assert_eq!(theirs.code, Code::NotFound);
    assert_eq!(
        theirs.message,
        "No remote of this folder is github.com/x/y."
    );
}

#[tokio::test]
async fn a_long_patch_is_cut_after_whole_files_and_its_list_stays_whole() {
    let world = World::committed().await;
    let line = "a line of some length, to fill the patch quickly\n";
    for n in 0..40 {
        world.write(&format!("big/{n:02}.txt"), &line.repeat(100));
    }
    let diff = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert!(diff.truncated);
    assert_eq!(diff.files.len(), 40, "every file is listed");
    assert!(diff.files.iter().all(|f| f.added == 100));
    assert!(diff.patch.len() <= 120_000, "{}", diff.patch.len());
    let shown = diff.patch.matches("diff --git ").count();
    assert!((1..40).contains(&shown), "{shown}");
    assert!(
        diff.patch.ends_with(&format!("+{line}")),
        "it ends with a whole file"
    );

    let one = world
        .diff(json!({ "scope": { "kind": "uncommitted" }, "files": ["big/39.txt"] }))
        .await;
    assert_eq!(paths(&one), ["big/39.txt"]);
    assert!(!one.truncated);
    assert_eq!(one.patch.matches("diff --git ").count(), 1);
    assert_eq!(one.patch.matches(&format!("+{line}")).count(), 100);
}

#[tokio::test]
async fn files_asked_by_name_bring_their_rename_along() {
    let world = World::committed().await;
    world.git(&["mv", "b.txt", "moved.txt"]);
    world.write("a.txt", "changed\n");
    let ask = json!({ "scope": { "kind": "uncommitted" }, "files": ["b.txt"] });
    let moved = world.diff(ask).await;
    assert_eq!(paths(&moved), ["moved.txt"]);
    assert_eq!(moved.files[0].old_path.as_deref(), Some("b.txt"));
    assert!(moved.patch.contains("rename from b.txt"), "{}", moved.patch);
    assert!(!moved.patch.contains("a.txt"));
}

#[tokio::test]
async fn whitespace_alone_can_be_no_change() {
    let world = World::committed().await;
    world.write("a.txt", "one\n  two\nthree\n");
    let seen = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(seen.files[0].added, 1);
    let ignored = world
        .diff(json!({ "scope": { "kind": "uncommitted" }, "ignore_whitespace": true }))
        .await;
    assert!(ignored.files.iter().all(|f| (f.added, f.removed) == (0, 0)));
    assert!(!ignored.patch.contains("+  two"));
}

#[tokio::test]
async fn refs_list_the_branch_checked_out_then_the_default_then_the_newest() {
    let world = World::committed().await;
    let first = world.git(&["rev-parse", "HEAD"]);
    world.git(&["branch", "older"]);
    world.git(&["switch", "--quiet", "-c", "feature"]);
    world.git(&["remote", "add", "origin", "../nowhere"]);
    world.git(&["update-ref", "refs/remotes/origin/main", &first]);
    world.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    world.git(&["update-ref", "refs/remotes/origin/elsewhere", &first]);

    let refs: Vec<Ref> = world.ask("git.refs", json!({})).await;
    let named: Vec<(&str, bool, bool, bool)> = refs
        .iter()
        .map(|r| (r.name.as_str(), r.remote, r.current, r.default))
        .collect();
    assert_eq!(named[0], ("feature", false, true, false));
    assert!(named.contains(&("main", false, false, true)));
    assert!(named.contains(&("origin/main", true, false, true)));
    assert!(named.contains(&("origin/elsewhere", true, false, false)));
    assert!(named.contains(&("older", false, false, false)));
    assert!(!named.iter().any(|r| r.0 == "origin/HEAD"));
    assert_eq!(refs.len(), 5);
    assert!(named[1].3 && named[2].3, "the default's next: {named:?}");

    let found: Vec<Ref> = world.ask("git.refs", json!({ "query": "ELSE" })).await;
    let found: Vec<&str> = found.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(found, ["origin/elsewhere"]);

    let status = world.status().await;
    assert_eq!(status.default_branch.as_deref(), Some("main"));
}

#[tokio::test]
async fn contents_are_a_file_before_and_after() {
    let world = World::committed().await;
    world.write("a.txt", "one\nTWO\nthree\n");
    std::fs::remove_file(world.folder.join("d.txt")).unwrap();
    world.write("new.txt", "new\n");
    std::fs::write(world.folder.join("logo.bin"), [0u8, 1, 2, 3]).unwrap();
    let contents = |path: &str| {
        let ask = json!({ "scope": { "kind": "uncommitted" }, "path": path });
        world.ask::<Contents>("git.contents", ask)
    };

    let a = contents("a.txt").await;
    assert_eq!(a.old.as_deref(), Some("one\ntwo\nthree\n"));
    assert_eq!(a.new.as_deref(), Some("one\nTWO\nthree\n"));
    assert!(!a.too_large);
    let d = contents("d.txt").await;
    assert_eq!((d.old.as_deref(), d.new), (Some("doomed\n"), None));
    let new = contents("new.txt").await;
    assert_eq!((new.old, new.new.as_deref()), (None, Some("new\n")));
    let binary = contents("logo.bin").await;
    assert!(binary.too_large && binary.old.is_none() && binary.new.is_none());

    world.git(&["add", "a.txt"]);
    world.write("a.txt", "on disk only\n");
    let ask = json!({ "scope": { "kind": "staged" }, "path": "a.txt" });
    let staged: Contents = world.ask("git.contents", ask).await;
    assert_eq!(staged.new.as_deref(), Some("one\nTWO\nthree\n"));

    world.commit("more");
    world.git(&["mv", "b.txt", "bees.txt"]);
    let second = world.commit("bees");
    let ask = json!({
        "scope": { "kind": "commit", "sha": second },
        "path": "bees.txt",
        "old_path": "b.txt",
    });
    let moved: Contents = world.ask("git.contents", ask).await;
    assert_eq!(moved.old, moved.new);
    assert!(moved.old.is_some());

    // Git's own folder is no file of the repository.
    let gits = contents(".git/config").await;
    assert!(gits.old.is_none() && gits.new.is_none());

    let outside = json!({ "scope": { "kind": "uncommitted" }, "path": "../secret" });
    let refused = world.call("git.contents", outside).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

/// One who only reads is answered what is in the Project's folder, where
/// the repository is larger; whoever works in it, the repository (#3418).
#[tokio::test]
async fn one_who_only_reads_is_answered_the_projects_folder_of_a_larger_repository() {
    let world = World::bare().await;
    let top = world._root.path().to_path_buf();
    repository(&top);
    let write = |path: &str, text: &str| std::fs::write(top.join(path), text).unwrap();
    write(".gitignore", "/.data\n*.log\n");
    write("beside.txt", "one\n");
    write("Work/ours.txt", "one\n");
    run_git(&top, &["add", "--all"]);
    run_git(&top, &["commit", "--quiet", "-m", "both"]);
    write("beside.txt", "two\n");
    write("beside-new.txt", "new\n");
    write("beside.log", "kept by no commit\n");
    write("Work/ours.txt", "two\n");
    write("Work/ours-new.txt", "new\n");

    let named = |files: &[Changed]| {
        let mut named: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
        named.sort();
        named
    };
    let (ours, all) = (
        ["Work/ours-new.txt", "Work/ours.txt"],
        [
            "Work/ours-new.txt",
            "Work/ours.txt",
            "beside-new.txt",
            "beside.txt",
        ],
    );
    let uncommitted = json!({ "scope": { "kind": "uncommitted" } });
    let sha = run_git(&top, &["rev-parse", "HEAD"]);
    let commit = json!({ "scope": { "kind": "commit", "sha": sha } });
    let of = |path: &str| json!({ "scope": { "kind": "uncommitted" }, "path": path });

    assert_eq!(named(&world.status().await.files), all);
    assert_eq!(paths(&world.diff(uncommitted.clone()).await), all);
    let beside: Contents = world.ask("git.contents", of("beside.log")).await;
    assert!(beside.new.is_some(), "whoever works here reads it whole");

    let world = world.read_only().await;
    assert_eq!(named(&world.status().await.files), ours);
    let diff = world.diff(uncommitted).await;
    assert_eq!(paths(&diff), ours);
    assert!(!diff.patch.contains("beside"), "{}", diff.patch);
    assert_eq!(paths(&world.diff(commit).await), ["Work/ours.txt"]);
    let asked = json!({ "scope": { "kind": "uncommitted" }, "files": ["beside.txt"] });
    assert_eq!(paths(&world.diff(asked).await), [""; 0]);
    let own: Contents = world.ask("git.contents", of("Work/ours.txt")).await;
    assert_eq!(own.new.as_deref(), Some("two\n"));
    for path in ["beside.txt", "beside.log"] {
        let refused = world.call("git.contents", of(path)).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{path}");
        let mut moved = of("Work/ours.txt");
        moved["old_path"] = json!(path);
        let refused = world.call("git.contents", moved).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{path}, as where it was");
    }
    let person = Participant::Person(world.owner);
    let heard = (world.kernel).stream(person, "git.watch", Some(world.project), json!({}));
    let first = heard.await.unwrap().recv().await.unwrap();
    let first: Status = serde_json::from_value(first).unwrap();
    assert_eq!(named(&first.files), ours);

    // A link goes neither way over the folder's edge: by its name in a
    // commit, nor by where it leads on the disk.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("Work", top.join("into")).unwrap();
        std::os::unix::fs::symlink("..", top.join("Work/out")).unwrap();
        let into = world.call("git.contents", of("into/ours.txt")).await;
        assert_eq!(into.unwrap_err().code, Code::Forbidden);
        let out: Contents = world.ask("git.contents", of("Work/out/beside.txt")).await;
        assert!(out.old.is_none() && out.new.is_none(), "{out:?}");
    }
}

/// A read of one who only reads fetches nothing: neither the upstream, as
/// its watch goes on, nor a commit the folder lacks.
#[tokio::test]
async fn one_who_only_reads_starts_no_fetch() {
    let world = World::committed().await;
    world.remote();
    world.theirs("main", "theirs.txt");
    let before = world.git(&["rev-parse", "origin/main"]);
    let lacked = json!({ "scope": {
        "kind": "commit", "sha": "a".repeat(40), "from": "https://example.com/o/r",
    } });
    let refused = world.call("git.diff", lacked.clone()).await.unwrap_err();
    assert!(refused.message.contains("is fetched from"), "{refused:?}");

    let world = world.read_only().await;
    let refused = world.call("git.diff", lacked).await.unwrap_err();
    assert!(!refused.message.contains("is fetched from"), "{refused:?}");
    let heard = world.stream("git.watch", json!({}), 2).await;
    assert!(!heard.is_empty());
    assert_eq!(world.git(&["rev-parse", "origin/main"]), before);
}

#[tokio::test]
async fn a_folder_that_is_no_repository_says_so() {
    let world = World::bare().await;
    let status = world.status().await;
    assert!(!status.repo);
    assert!(status.files.is_empty() && status.branch.is_none());
    for (method, params) in [
        ("git.diff", json!({ "scope": { "kind": "uncommitted" } })),
        ("git.refs", json!({})),
        ("git.commits", json!({})),
        (
            "git.contents",
            json!({ "scope": { "kind": "staged" }, "path": "a" }),
        ),
    ] {
        let refused = world.call(method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{method}");
        assert_eq!(
            refused.message,
            "This Project's folder is not a git repository."
        );
    }
}

#[tokio::test]
async fn reading_never_takes_or_writes_the_index() {
    let world = World::committed().await;
    world.write("untracked.txt", "untracked\n");
    // A file touched but not changed: a git that may write the index
    // refreshes it and writes it.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let a = world.folder.join("a.txt");
    std::fs::write(&a, std::fs::read(&a).unwrap()).unwrap();
    let before = world.index();

    world.status().await;
    world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    world.diff(json!({ "scope": { "kind": "changes" } })).await;
    assert!(before == world.index(), "the index was written");
    assert!(!world.folder.join(".git/index.lock").exists());

    // Another git holds the lock: reading goes on.
    let lock = world.folder.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let status = world.status().await;
    assert_eq!(
        file(&status.files, "untracked.txt").status,
        Change::Untracked
    );
    let diff = world
        .diff(json!({ "scope": { "kind": "uncommitted" } }))
        .await;
    assert_eq!(paths(&diff), ["untracked.txt"]);
    std::fs::remove_file(lock).unwrap();
}

#[tokio::test]
async fn a_patch_of_a_file_asked_by_name_is_cut_at_a_whole_line() {
    let world = World::committed().await;
    let line = "x".repeat(99);
    world.write("big.txt", &format!("{line}\n").repeat(12_000));
    world.write("small.txt", "small\n");
    world.commit("big");
    let changed = format!("{}\n", "y".repeat(99)).repeat(12_000);
    world.write("big.txt", &changed);
    world.write("small.txt", "smaller\n");
    let diff = world
        .diff(json!({ "scope": { "kind": "uncommitted" }, "files": ["big.txt", "small.txt"] }))
        .await;
    assert!(diff.truncated);
    assert!(
        diff.patch
            .contains("\ndiff --git a/small.txt b/small.txt\n"),
        "the next file begins a line of its own"
    );
    for kept in diff.patch.lines() {
        if let Some(said) = kept.strip_prefix('+').filter(|_| !kept.starts_with("+++")) {
            assert!(said == "y".repeat(99) || said == "smaller", "{said}");
        }
    }
    assert!(diff.patch.ends_with('\n'));
}

/// When `OTHER_OWNER` is not set, runs `test` again in a test binary of
/// its own with it set, which must pass, and says it did; when it is set,
/// says the test is to run here. Its git reads neither the machine's
/// config nor the user's, either of which may trust every folder
/// (`safe.directory = *`, as GitHub's runners have it).
fn as_another_owner(test: &str) -> bool {
    if std::env::var_os(OTHER_OWNER).is_some() {
        return false;
    }
    let ran = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(OTHER_OWNER, "1")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", std::path::Path::new("/dev/null"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(
        ran.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    true
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "Git for Windows does not take GIT_TEST_ASSUME_DIFFERENT_OWNER, by which it plays another owner"
)]
async fn a_repository_another_user_owns_says_why_git_will_not_read_it() {
    if as_another_owner("read::a_repository_another_user_owns_says_why_git_will_not_read_it") {
        return;
    }
    let world = World::committed().await;
    let why = "Git does not trust this folder, as another user owns it: add it to git's safe.directory to use it here.";
    let status = world.status().await;
    assert!(!status.repo);
    assert_eq!(status.problem.as_deref(), Some(why));
    let person = Participant::Person(world.owner);
    let mut heard = world
        .kernel
        .stream(person, "git.watch", Some(world.project), json!({}))
        .await
        .unwrap();
    let watched: Status = serde_json::from_value(heard.recv().await.unwrap()).unwrap();
    assert_eq!(watched.problem.as_deref(), Some(why));
    let refused = world
        .call("git.diff", json!({ "scope": { "kind": "uncommitted" } }))
        .await
        .unwrap_err();
    assert_eq!(refused.message, why);
}

#[tokio::test]
async fn an_agent_reads_the_repository_but_asks_for_no_act() {
    let world = World::committed().await;
    world.write("a.txt", "changed\n");
    let agent = Participant::Agent(AgentId::new());
    let call = |method: &'static str, params: Value| {
        (world.kernel).call(agent, method, Some(world.project), None, params)
    };
    call("git.status", json!({})).await.unwrap();
    let file = json!({ "files": ["a.txt"] });
    for (method, params) in [
        ("git.stage", file.clone()),
        ("git.unstage", file.clone()),
        ("git.revert", file),
        ("git.switch", json!({ "name": "main" })),
        ("git.branch", json!({ "name": "next" })),
        ("git.init", json!({})),
    ] {
        let refused = call(method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{method}");
    }
    let act = json!({ "action": "commit", "message": "Mine" });
    let acting = world
        .kernel
        .stream(agent, "git.act", Some(world.project), act);
    let refused = acting.await.err().map(|refusal| refusal.code);
    assert_eq!(refused, Some(Code::Forbidden));
    assert_eq!(world.git(&["status", "--porcelain"]), " M a.txt");
}
