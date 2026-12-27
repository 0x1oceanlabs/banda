//! Backing up a Project on one machine and continuing its Task on another.

use super::*;

/// A Project backed up on one machine comes back on another, of another
/// host key, by the recovery phrase alone, and its Task goes on there
/// (ADR 0184, decision 9).
#[test]
fn a_project_backed_up_on_one_machine_goes_on_in_the_same_task_on_another() {
    let (here, there) = (Places::new(), Places::new());
    let replied = |places: &Places, project: &str, task: &Value, said: &str| {
        let ask = json!({ "thread": task });
        wait_for(Duration::from_secs(30), || {
            let view = places.ok("agents.task", Some(project), ask.clone());
            let items = view["items"].as_array().unwrap().clone();
            let last = &items.last()?["body"]["text"];
            (last == &json!(format!("You said: {said}"))).then_some(items)
        })
        .expect("the fake agent replies")
    };

    let git = |folder: &Path, args: &[&str]| {
        let ran = Command::new("git")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "-C",
            ])
            .arg(folder)
            .args(args)
            .output()
            .unwrap();
        assert!(ran.status.success(), "git {args:?}: {ran:?}");
        String::from_utf8(ran.stdout).unwrap()
    };

    let (_one, _held, one) = here.serve();
    let made = here.ok("projects.create", None, json!({ "name": "Work" }));
    let project = text(&made["id"]).to_owned();
    // Its folder is a repository, with work not committed, a file new,
    // a secret git ignores and a folder a build makes again.
    let work = PathBuf::from(text(&made["folder"]));
    std::fs::write(work.join("README"), "one").unwrap();
    std::fs::write(work.join(".gitignore"), "node_modules/\n.env\n").unwrap();
    git(&work, &["init", "--quiet", "--initial-branch=main"]);
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "first"]);
    git(
        &work,
        &["remote", "add", "origin", "https://example.com/work.git"],
    );
    std::fs::write(work.join("README"), "two").unwrap();
    std::fs::write(work.join("notes.txt"), "new").unwrap();
    std::fs::write(work.join(".env"), "SECRET=1").unwrap();
    std::fs::create_dir_all(work.join("node_modules")).unwrap();
    std::fs::write(work.join("node_modules/x.js"), "built").unwrap();
    // And a repository of its own inside it, which goes as its commit.
    let nested = work.join("vendor/lib");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("lib.rs"), "fn f() {}").unwrap();
    git(&nested, &["init", "--quiet"]);
    git(&nested, &["add", "."]);
    git(&nested, &["commit", "--quiet", "-m", "lib"]);
    let as_it_is = || {
        // `status` first: it writes the index's stat as it reads.
        let said = [
            "status --porcelain",
            "rev-parse HEAD",
            // A turn's checkpoints come as the turn ends, apart from this.
            "for-each-ref refs/heads refs/remotes refs/tags refs/banda/backup",
        ]
        .map(|args| git(&work, &args.split(' ').collect::<Vec<_>>()));
        (said, std::fs::read(work.join(".git/index")).unwrap())
    };
    let send = json!({ "harness": "fake", "text": "hello" });
    let sent = here.ok("agents.send", Some(&project), send);
    replied(&here, &project, &sent["task"], "hello");
    // And a Task in a Copy, with work of its own not committed.
    let copies = |places: &Places| {
        let listed = places.ok("projects.copies", None, json!({ "project": project }));
        let all = listed.as_array().or(listed["copies"].as_array()).cloned();
        all.expect("its Copies")
    };
    let fed = json!({ "harness": "fake", "text": "feed", "copy": true });
    let fed = here.ok("agents.send", Some(&project), fed);
    replied(&here, &project, &fed["task"], "feed");
    let copy = PathBuf::from(text(&copies(&here)[0]["folder"]));
    std::fs::write(copy.join("README"), "fed in the Copy").unwrap();
    // The network says when its recovery phrase was made, never its words.
    let recovery = || here.ok("network.list", None, json!({}))["recovery"].clone();
    assert_eq!(recovery(), Value::Null, "none made yet");
    let phrase = here.ok("network.phrase", None, json!({}));
    assert_eq!(recovery(), Value::Null, "shown, not kept yet");
    let keep = json!({ "recipient": phrase["recipient"] });
    here.ok("network.keep_phrase", None, keep);
    let made = recovery();
    assert!(made.is_i64(), "{made}");
    let words: Vec<&str> = phrase["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(text)
        .collect();
    let file = here.root.with_file_name("work.banda");
    let backup = json!({ "project": project, "to": file });
    // What a fetch of Banda's own signs in from is this machine's alone.
    let fetched = |places: &Places| {
        let data = places._dir.path().join("data/projects").join(&project);
        data.join("git-fetched")
    };
    std::fs::create_dir_all(fetched(&here)).unwrap();
    let before = as_it_is();
    let backed = here.ok("projects.backup", None, backup);
    // What the Copy left of its own is said by its path there.
    let ours: Vec<&Value> = (backed["left_out"].as_array().unwrap().iter())
        .filter(|left| !Path::new(text(&left["path"])).starts_with(&copy))
        .collect();
    assert_eq!(
        json!(ours),
        json!([
            { "path": "node_modules/", "why": "ignored_folder" },
            { "path": "vendor/lib", "why": "submodule" }
        ])
    );
    let after = as_it_is();
    assert_eq!(after.0, before.0, "the folder and its refs as they were");
    assert!(after.1 == before.1, "its index as it was");

    let (_two, _also, two) = there.serve();
    let folder = there.root.join("Work");
    let restore =
        json!({ "from": file, "phrase": words.join(" "), "folder": folder, "trusted": true });
    let back = there.ok("projects.restore", None, restore);
    assert_eq!(text(&back["id"]), project, "under its own id");
    assert_ne!(one["host_key"], two["host_key"], "another machine");
    assert!(!fetched(&there).exists());
    // Its folder is back: the branch at its commit, the work not
    // committed on top, the secret and the remote; not the build's.
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!(git(&folder, &["branch", "--show-current"]).trim(), "main");
    assert_eq!(
        (read("README"), read("notes.txt"), read(".env")),
        ("two".into(), "new".into(), "SECRET=1".into())
    );
    assert!(!folder.join("node_modules").exists());
    let status = git(&folder, &["status", "--porcelain"]);
    assert_eq!(status, " M README\n?? notes.txt\n", "{status}");
    let origin = git(&folder, &["remote", "get-url", "origin"]);
    assert_eq!(origin.trim(), "https://example.com/work.git");
    let again = json!({ "thread": sent["task"], "text": "again" });
    there.ok("agents.send", Some(&project), again);
    let items = replied(&there, &project, &sent["task"], "again");
    let said: Vec<&Value> = items.iter().map(|item| &item["body"]["text"]).collect();
    assert!(said.contains(&&json!("You said: hello")), "{said:?}");

    // Its Copy is back in this machine's Copies' folder, with its work, and
    // the Task in it goes on there (#3052).
    let landed = copies(&there);
    assert_eq!(landed.len(), 1, "{landed:?}");
    let landed = PathBuf::from(text(&landed[0]["folder"]));
    assert!(landed.starts_with(&there.root), "{landed:?}");
    assert_eq!(
        std::fs::read_to_string(landed.join("README")).unwrap(),
        "fed in the Copy"
    );
    let cat = json!({ "thread": fed["task"], "text": "cat README" });
    there.ok("agents.send", Some(&project), cat);
    let read = wait_for(Duration::from_secs(30), || {
        let view = there.ok(
            "agents.task",
            Some(&project),
            json!({ "thread": fed["task"] }),
        );
        let items = view["items"].as_array().unwrap().clone();
        let last = &items.last()?["body"]["text"];
        (last == &json!("README holds fed in the Copy.")).then_some(())
    });
    assert!(read.is_some(), "its turn reads the Copy's work there");
}
