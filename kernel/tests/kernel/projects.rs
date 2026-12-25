use super::*;

// A link on Windows needs Developer Mode.
#[cfg(unix)]
#[tokio::test]
async fn any_folder_is_added_as_a_project_and_one_folder_is_one_project() {
    let root = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let app = elsewhere.path().join("app");
    std::fs::create_dir(&app).unwrap();
    std::fs::write(app.join("README.md"), "work").unwrap();

    let added = add_folder(&kernel, owner, json!({ "folder": app }))
        .await
        .unwrap();
    let app = dunce::canonicalize(&app).unwrap();
    assert_eq!(added.name, "app", "a Project is named after its folder");
    assert_eq!(added.folder, app.display().to_string());
    assert!((!added.pinned) && (!added.archived));
    assert_eq!(
        std::fs::read_dir(&app).unwrap().count(),
        1,
        "the folder holds the work alone"
    );

    let link = elsewhere.path().join("link");
    std::os::unix::fs::symlink(&app, &link).unwrap();
    let again = add_folder(&kernel, owner, json!({ "folder": link, "name": "Other" })).await;
    assert_eq!(
        again,
        Ok(added.clone()),
        "the same folder is the same Project"
    );

    let gone = elsewhere.path().join("new/deeper");
    let missing = add_folder(&kernel, owner, json!({ "folder": gone })).await;
    assert_eq!(missing.unwrap_err().code, Code::NotFound);
    let made = add_folder(
        &kernel,
        owner,
        json!({ "folder": gone, "create": true, "name": "Deep" }),
    )
    .await
    .unwrap();
    assert_eq!(made.name, "Deep");
    assert!(gone.is_dir());
    let file = add_folder(&kernel, owner, json!({ "folder": app.join("README.md") })).await;
    assert_eq!(file.unwrap_err().code, Code::Invalid);
    let relative = add_folder(&kernel, owner, json!({ "folder": "code/app" })).await;
    assert_eq!(relative.unwrap_err().code, Code::Invalid);
    let unnamed = add_folder(&kernel, owner, json!({ "folder": "/", "name": " " })).await;
    assert_eq!(unnamed.unwrap_err().code, Code::Invalid);

    drop(kernel);
    let again = reopen(root.path(), owner, &notes, 2).await;
    let mut listed = again.projects().await;
    listed.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(
        listed,
        vec![made, added],
        "an added Project opens again from the data"
    );
}

#[tokio::test]
async fn a_project_is_renamed_pinned_and_archived_and_added_back() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    let changed = projects(
        &kernel,
        owner,
        "update",
        json!({ "project": project.id, "name": "Day job", "pinned": true }),
    )
    .await
    .unwrap();
    let changed: ProjectSummary = serde_json::from_value(changed).unwrap();
    assert_eq!(
        (changed.name.as_str(), changed.pinned, changed.archived),
        ("Day job", true, false)
    );
    assert!(
        root.path().join("Work").is_dir(),
        "a new name moves no folder"
    );
    let archived = projects(
        &kernel,
        owner,
        "update",
        json!({ "project": project.id, "archived": true }),
    )
    .await
    .unwrap();
    assert_eq!(archived["archived"], json!(true));
    assert_eq!(
        archived["name"],
        json!("Day job"),
        "what is not named stays"
    );
    for bad in ["", &"x".repeat(65)] {
        let refused = projects(
            &kernel,
            owner,
            "update",
            json!({ "project": project.id, "name": bad }),
        )
        .await;
        assert_eq!(refused.unwrap_err().code, Code::Invalid, "{bad:?}");
    }
    let nowhere = projects(
        &kernel,
        owner,
        "update",
        json!({ "project": ProjectId::new(), "pinned": true }),
    )
    .await;
    assert_eq!(nowhere.unwrap_err().code, Code::NotFound);

    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let kept = &kernel.projects().await[0];
    assert_eq!(
        (kept.name.as_str(), kept.pinned, kept.archived),
        ("Day job", true, true)
    );
    let back = add_folder(
        &kernel,
        owner,
        json!({ "folder": root.path().join("Work") }),
    )
    .await
    .unwrap();
    assert_eq!(
        (back.id, back.archived),
        (project.id, false),
        "adding it again brings it back"
    );
}

#[tokio::test]
async fn a_project_is_trusted_unless_its_folder_looks_foreign_and_only_the_person_changes_it() {
    let root = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    own_top(elsewhere.path());
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let folder = |name: &str, holds: &[&str]| {
        let folder = elsewhere.path().join(name);
        std::fs::create_dir(&folder).unwrap();
        for held in holds {
            std::fs::create_dir(folder.join(held)).unwrap();
        }
        folder
    };
    let added = |params: Value| async { add_folder(&kernel, owner, params).await.unwrap() };

    let made = create(&kernel, owner, "Work").await;
    assert!(made.trusted, "a new folder is the Person's");
    let scratch = create_scratch(&kernel, owner, CommandId::new()).await;
    let scratch = scratch.unwrap();
    assert!(scratch.trusted, "No Project's is Banda's");
    let untrusted_scratch = projects(
        &kernel,
        owner,
        "create",
        json!({ "scratch": true, "trusted": false }),
    )
    .await;
    assert_eq!(untrusted_scratch.unwrap_err().code, Code::Invalid);
    let plain = added(json!({ "folder": folder("plain", &[]) })).await;
    assert!(plain.trusted);
    let new = elsewhere.path().join("new");
    let new = added(json!({ "folder": new, "create": true })).await;
    assert!(new.trusted, "a folder the add made holds nothing");

    let cloned = folder("cloned", &[".claude", ".devcontainer"]);
    let looked = projects(&kernel, owner, "foreign", json!({ "folder": cloned })).await;
    assert_eq!(
        looked.unwrap(),
        json!({ "foreign": true, "why": [
            { "kind": "holds", "name": ".claude" },
            { "kind": "holds", "name": ".devcontainer" },
        ] })
    );
    let cloned = added(json!({ "folder": cloned })).await;
    assert!(!cloned.trusted, "Banda decides when nobody said");
    let said = folder("said", &[".codex"]);
    let said = added(json!({ "folder": said, "trusted": true })).await;
    assert!(said.trusted, "the Person's word wins");
    let again = added(json!({ "folder": cloned.folder })).await;
    assert!(!again.trusted, "a Project keeps its own");
    let looked = projects(
        &kernel,
        owner,
        "foreign",
        json!({ "folder": cloned.folder }),
    )
    .await;
    assert_eq!(
        looked.unwrap()["project"],
        json!(cloned.id),
        "Add Project asks nothing of a folder that already is a Project"
    );

    // A folder not made yet is looked at as it will be: in the repository
    // it is made in, by what the folders above it hold.
    let repository = folder("repository", &[".git", ".claude"]);
    let inside = repository.join("packages").join("new");
    let looked = projects(&kernel, owner, "foreign", json!({ "folder": inside })).await;
    assert_eq!(
        looked.unwrap(),
        json!({ "foreign": true, "why": [{ "kind": "holds", "name": ".claude" }] })
    );
    let inside = added(json!({ "folder": inside, "create": true })).await;
    assert!(!inside.trusted, "a folder made in such a repository is not");

    // An Agent reads its Project's trust, and never changes it or looks
    // past its wall.
    let agent = Caller::agent(AgentId::new(), cloned.id);
    let listed = (kernel.call(agent.clone(), "projects.list", None, None, Value::Null)).await;
    assert_eq!(listed.unwrap()[0]["trusted"], json!(false));
    let trust = json!({ "project": cloned.id, "trusted": true });
    let command = Some(CommandId::new());
    let refused = (kernel.call(
        agent.clone(),
        "projects.trust",
        None,
        command,
        trust.clone(),
    ))
    .await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    let look = json!({ "folder": elsewhere.path() });
    let refused = kernel
        .call(agent, "projects.foreign", None, None, look)
        .await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    assert!(notes.trusts.lock().unwrap().is_empty());

    let trusted = projects(&kernel, owner, "trust", trust.clone())
        .await
        .unwrap();
    assert_eq!(trusted["trusted"], json!(true));
    projects(&kernel, owner, "trust", trust).await.unwrap();
    let untrust = json!({ "project": made.id, "trusted": false });
    projects(&kernel, owner, "trust", untrust).await.unwrap();
    let said = json!({ "folder": said.folder, "trusted": false });
    let said = added(said).await;
    assert!(
        !said.trusted,
        "an add that says changes it, as `trust` does"
    );
    assert_eq!(
        *notes.trusts.lock().unwrap(),
        [(cloned.id, true), (made.id, false), (said.id, false)],
        "its modules hear each change, as it is now, once"
    );
    let nowhere = json!({ "project": ProjectId::new(), "trusted": true });
    let nowhere = projects(&kernel, owner, "trust", nowhere).await;
    assert_eq!(nowhere.unwrap_err().code, Code::NotFound);
    let scratch = json!({ "project": scratch.id, "trusted": false });
    let scratch = projects(&kernel, owner, "trust", scratch).await;
    assert_eq!(
        scratch.unwrap_err().code,
        Code::Invalid,
        "No Project's stays"
    );

    // A manifest says it only of a Project that is not trusted, so one
    // from before the flag reads as trusted.
    let data = root.path().join(".data/projects");
    let manifest = |id: ProjectId| -> Value {
        let text = std::fs::read(data.join(id.to_string()).join("project.json")).unwrap();
        serde_json::from_slice(&text).unwrap()
    };
    assert_eq!(manifest(made.id)["untrusted"], json!(true));
    assert_eq!(manifest(plain.id).get("untrusted"), None);
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 7).await;
    let kept: Vec<_> = (kernel.projects().await.into_iter())
        .map(|project| (project.id, project.trusted))
        .collect();
    let kept_as = [
        (made.id, false),
        (cloned.id, true),
        (plain.id, true),
        (said.id, false),
        (inside.id, false),
    ];
    for (id, trusted) in kept_as {
        assert!(kept.contains(&(id, trusted)), "{id}: {kept:?}");
    }
}

#[tokio::test]
async fn a_missing_project_keeps_the_trust_the_person_gave_it_once_located() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let_go(kernel, &root.path().join(".data"), &[]).await;
    std::fs::rename(root.path().join("Work"), root.path().join("Moved")).unwrap();
    let kernel = reopen(root.path(), owner, &notes, 1).await;

    let untrust = json!({ "project": project.id, "trusted": false });
    let untrusted = projects(&kernel, owner, "trust", untrust).await.unwrap();
    assert_eq!(
        (&untrusted["trusted"], &untrusted["missing"]),
        (&json!(false), &json!(true))
    );
    assert!(
        notes.trusts.lock().unwrap().is_empty(),
        "nothing of it runs"
    );
    let folder = root.path().join("Moved");
    let locate = json!({ "project": project.id, "folder": folder });
    let located = projects(&kernel, owner, "locate", locate).await.unwrap();
    assert_eq!(
        (&located["trusted"], &located["missing"]),
        (&json!(false), &json!(false))
    );
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    assert!(!kernel.projects().await[0].trusted);
}

/// Every Project trusted before the fence counts as one the Person said
/// they trust, once: the upgrade says so, and when, apart from a Person's
/// own word; a scratch one, or one not trusted, stays as it was, and one
/// made since follows the rule (ADR 0083, F0-3; Roma, 2026-11-08).
#[tokio::test]
async fn a_project_trusted_before_the_fence_is_said_trusted_once_by_the_upgrade() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let mine = create(&kernel, owner, "Mine").await;
    let gone = create(&kernel, owner, "Gone").await;
    let foreign = root.path().join("Foreign");
    std::fs::create_dir_all(foreign.join(".claude")).unwrap();
    let foreign = add_folder(&kernel, owner, json!({ "folder": foreign }))
        .await
        .unwrap();
    let said = add_folder(
        &kernel,
        owner,
        json!({ "folder": root.path().join("Said"), "create": true, "trusted": true }),
    )
    .await
    .unwrap();
    let scratch = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    assert!(!mine.trust_said && !foreign.trusted && said.trust_said);
    let data = root.path().join(".data/projects");
    let manifest_of = |id: ProjectId| data.join(id.to_string()).join("project.json");
    let read = |id: ProjectId| -> Value {
        serde_json::from_slice(&std::fs::read(manifest_of(id)).unwrap()).unwrap()
    };
    assert_eq!(read(said.id)["said"]["by"], "person");
    assert_eq!(read(mine.id)["version"], 1);
    let_go(kernel, &root.path().join(".data"), &[]).await;

    // As an engine from before the fence left them: no version, no word
    // said. One's folder is gone meanwhile.
    for id in [mine.id, gone.id, foreign.id, said.id, scratch.id] {
        let mut manifest = read(id);
        let fields = manifest.as_object_mut().unwrap();
        for field in ["version", "trust_said", "said"] {
            fields.remove(field);
        }
        std::fs::write(manifest_of(id), serde_json::to_vec(&manifest).unwrap()).unwrap();
    }
    // An engine from before the fence kept no word of the upgrade either.
    std::fs::remove_file(root.path().join(".data/said-before-fence.json")).unwrap();
    std::fs::rename(root.path().join("Gone"), root.path().join("Moved")).unwrap();
    let before = now_ms();
    let kernel = reopen(root.path(), owner, &notes, 5).await;
    let listed = kernel.projects().await;
    let said_of = |id| listed.iter().find(|one| one.id == id).unwrap().trust_said;
    for (id, trusted_then) in [
        (mine.id, true),
        (gone.id, true),
        (said.id, true),
        (foreign.id, false),
        (scratch.id, false),
    ] {
        assert_eq!(said_of(id), trusted_then, "{id}");
        let manifest = read(id);
        assert_eq!(manifest["version"], 1, "{id}");
        match trusted_then {
            true => {
                assert_eq!(manifest["said"]["by"], "upgrade", "{id}");
                assert!(manifest["said"]["at"].as_i64().unwrap() >= before);
            }
            false => assert_eq!(manifest.get("said"), None, "{id}"),
        }
    }
    let upgraded = read(mine.id)["said"].clone();

    // Made since, trusted only as nothing marked it foreign: not said, and
    // the next start leaves it so, and the upgrade's word as it was.
    let later = create(&kernel, owner, "Later").await;
    assert!(later.trusted && !later.trust_said);
    let_go(kernel, &root.path().join(".data"), &[]).await;
    // Even written as an engine from before the fence writes it, as one
    // run on the store again would: the upgrade was once, and is done.
    let mut manifest = read(later.id);
    manifest.as_object_mut().unwrap().remove("version");
    std::fs::write(
        manifest_of(later.id),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    let kernel = reopen(root.path(), owner, &notes, 6).await;
    let listed = kernel.projects().await;
    let later = listed.iter().find(|one| one.id == later.id).unwrap();
    assert!(later.trusted && !later.trust_said, "{later:?}");
    assert_eq!(read(mine.id)["said"], upgraded);
    // The Person's own word, said again, is theirs.
    let trust = json!({ "project": mine.id, "trusted": true });
    projects(&kernel, owner, "trust", trust).await.unwrap();
    assert_eq!(read(mine.id)["said"]["by"], "person");
}

/// A Project's data found in a folder under the root, as engines before
/// ADR 0026 kept it, is anyone's to write there: an Agent's, or a clone's.
/// The Project it makes is foreign, whatever it says (ADR 0083, F0-3), and
/// it never takes a folder a Project names.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "no Banda on Windows ever kept a Project's data in its folder"
)]
async fn a_project_found_in_a_folder_is_foreign_and_takes_no_folder_a_project_names() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let mine = create(&kernel, owner, "Mine").await;
    let_go(kernel, &root.path().join(".data"), &[]).await;

    // Written to look like one from before the fence, trusted, its id
    // first of all, in the Project's folder and in a new one.
    let planted = |folder: &Path, id: &str| {
        let old = folder.join(".banda");
        std::fs::create_dir_all(&old).unwrap();
        let manifest = json!({
            "id": id,
            "name": "Mine",
            "author": Participant::Person(owner),
            "command": CommandId::new(),
            "created_at": 1,
            "sees_others": true,
            "trust_said": true,
        });
        std::fs::write(old.join("project.json"), manifest.to_string()).unwrap();
    };
    planted(
        &root.path().join("Mine"),
        "00000000-0000-0000-0000-000000000000",
    );
    let cloned = root.path().join("Cloned");
    planted(&cloned, "00000000-0000-0000-0000-000000000001");

    let kernel = reopen(root.path(), owner, &notes, 2).await;
    let listed = kernel.projects().await;
    let folder_of = |name: &Path| dunce::canonicalize(name).unwrap().display().to_string();
    let theirs = listed
        .iter()
        .find(|one| one.folder == folder_of(&root.path().join("Mine")))
        .unwrap();
    assert_eq!(theirs.id, mine.id, "the Person's Project keeps its folder");
    assert!(root.path().join("Mine/.banda/project.json").is_file());
    let found = listed
        .iter()
        .find(|one| one.folder == folder_of(&cloned))
        .unwrap();
    assert!(
        !found.trusted && !found.trust_said && !found.sees_others,
        "{found:?}"
    );
}

#[tokio::test]
async fn a_scratch_project_is_a_new_folder_with_no_name() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let command = CommandId::new();
    let made = create_scratch(&kernel, owner, command).await.unwrap();
    assert_eq!(
        (made.scratch, made.name.as_str()),
        (true, ""),
        "no name is asked"
    );
    let scratch = dunce::canonicalize(root.path().join("scratch")).unwrap();
    assert_eq!(Path::new(&made.folder).parent(), Some(scratch.as_path()));
    let again = create_scratch(&kernel, owner, command).await.unwrap();
    assert_eq!(again, made, "the same command gets the same Project");
    let other = create_scratch(&kernel, owner, CommandId::new()).await;
    assert_ne!(other.unwrap().folder, made.folder, "a Thread each");
    let person = Participant::Person(owner);
    add(&kernel, person, &made, "works as any Project")
        .await
        .unwrap();

    for bad in [json!({ "scratch": true, "name": "Work" }), json!({})] {
        let refused = projects(&kernel, owner, "create", bad.clone()).await;
        assert_eq!(refused.unwrap_err().code, Code::Invalid, "{bad}");
    }
}

/// A command gets the Project it made, and no other's, however two meet.
#[tokio::test]
async fn a_command_that_makes_a_project_gets_its_own_alone_twice_at_once_too() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let (kernel, _, max) = members::beside_max(root.path(), owner, &notes).await;
    let make = async |person: PersonId, command: CommandId, params: &Value| {
        let (person, params) = (Participant::Person(person), params.clone());
        let made = kernel.call(person, "projects.create", None, Some(command), params);
        let made = serde_json::from_value::<ProjectSummary>(made.await?).unwrap();
        Ok::<_, Refusal>(made.id)
    };
    let conflicts = |made: &Result<ProjectId, Refusal>| {
        let refused = made.as_ref().err();
        refused.is_some_and(|refused| refused.code == Code::Conflict)
    };
    let named = json!({ "name": "Arc", "trusted": true });
    let scratch = json!({ "scratch": true });
    for asked in [&named, &scratch] {
        // One Person, from two devices at once; another's by that command;
        // and the first's again.
        let command = CommandId::new();
        let (one, two) = tokio::join!(make(owner, command, asked), make(owner, command, asked));
        let made = one.unwrap();
        assert_eq!(two.unwrap(), made, "{asked}");
        let same = make(max, command, asked).await;
        assert!(conflicts(&same), "{asked}: {same:?}");
        assert_eq!(make(owner, command, asked).await.unwrap(), made, "{asked}");
    }
    // Two at once, by one command or by two: it is one's alone.
    for shared in [true, false] {
        let name = json!({ "name": format!("Met {shared}") });
        let hers = CommandId::new();
        let his = if shared { hers } else { CommandId::new() };
        let (one, two) = tokio::join!(make(owner, hers, &name), make(max, his, &name));
        assert!(one.is_ok() && conflicts(&two), "{one:?} {two:?}");
    }
}

#[tokio::test]
async fn a_scratch_project_becomes_a_project_once_named_and_stays_one() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let made = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let kept = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let update = |params| projects(&kernel, owner, "update", params);
    for (bad, why) in [
        (
            json!({ "project": made.id, "scratch": false }),
            "it needs a name",
        ),
        (
            json!({ "project": made.id, "name": "Expenses" }),
            "no name in No Project",
        ),
    ] {
        assert_eq!(update(bad).await.unwrap_err().code, Code::Invalid, "{why}");
    }
    let project = update(json!({ "project": made.id, "scratch": false, "name": "Expenses" }))
        .await
        .unwrap();
    let project: ProjectSummary = serde_json::from_value(project).unwrap();
    assert_eq!(
        (project.scratch, project.name.as_str(), &project.folder),
        (false, "Expenses", &made.folder),
        "it stays where it is"
    );
    let back = update(json!({ "project": made.id, "scratch": true })).await;
    assert_eq!(back.unwrap_err().code, Code::Invalid, "no way back");

    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 2).await;
    let projects = kernel.projects().await;
    let scratch = |id| projects.iter().find(|s| s.id == id).unwrap().scratch;
    assert_eq!(
        (scratch(made.id), scratch(kept.id)),
        (false, true),
        "project.json keeps it"
    );
}

#[tokio::test]
async fn a_removed_project_loses_its_threads_but_keeps_its_files() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, person, &project, "a Thread's message")
        .await
        .unwrap();
    std::fs::write(root.path().join("Work/notes.md"), "mine").unwrap();

    let remove = || projects(&kernel, owner, "remove", json!({ "project": project.id }));
    remove().await.unwrap();
    assert!(kernel.projects().await.is_empty());
    assert_eq!(
        *notes.closed.lock().unwrap(),
        vec![project.id],
        "its modules stop what they run there"
    );
    assert_eq!(
        remove().await,
        Ok(Value::Null),
        "gone already is what was asked"
    );
    let projects_data = root.path().join(".data/projects");
    eventually(|| async { std::fs::read_dir(&projects_data).unwrap().count() == 0 }).await;
    assert_eq!(
        std::fs::read_to_string(root.path().join("Work/notes.md")).unwrap(),
        "mine"
    );

    let again = add_folder(
        &kernel,
        owner,
        json!({ "folder": root.path().join("Work") }),
    )
    .await
    .unwrap();
    assert_ne!(again.id, project.id, "added again, it is a new Project");
    let listed = kernel
        .call(person, "notes.list", Some(again.id), None, Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["items"], json!([]));
}

/// No Project is made of Banda's own folders, nor of a folder in one, by
/// the Person either (#2273): its modules would read and write Banda's
/// data, state or settings as a Project's work.
#[tokio::test]
async fn no_project_is_made_of_bandas_own_folders() {
    let dir = tempfile::tempdir().unwrap();
    let (state, data) = (dir.path().join("state"), dir.path().join("data"));
    let logs = state.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let owner = PersonId::new();
    let kernel = Kernel::builder(dir.path().join("root"), &data, owner)
        .own([state.clone()])
        .open()
        .await
        .unwrap();
    let add = |folder: &Path, create: bool| {
        let params = json!({ "folder": folder, "create": create });
        let person = Participant::Person(owner);
        kernel.call(person, "projects.add", None, Some(CommandId::new()), params)
    };
    // The folders named, one in them, and the engine's own data.
    for folder in [&state, &logs, &data.join("projects")] {
        let refused = add(folder, false).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{refused:?}");
        assert!(refused.message.contains("is Banda's own"), "{refused:?}");
    }
    // One it would make there is refused before anything is made.
    let made = state.join("a").join("new");
    assert_eq!(add(&made, true).await.unwrap_err().code, Code::Invalid);
    assert!(!state.join("a").exists());
    // A folder beside them is a Project as any other, and a missing one
    // is not found again in theirs.
    let beside = dir.path().join("work");
    std::fs::create_dir_all(&beside).unwrap();
    let project = add(&beside, false).await.unwrap()["id"].clone();
    std::fs::rename(&beside, dir.path().join("moved")).unwrap();
    let locate = json!({ "project": project, "folder": logs });
    let person = Participant::Person(owner);
    let located = kernel.call(
        person,
        "projects.locate",
        None,
        Some(CommandId::new()),
        locate,
    );
    let refused = located.await.unwrap_err();
    assert!(refused.message.contains("is Banda's own"), "{refused:?}");
}

#[tokio::test]
async fn a_project_whose_folder_went_waits_to_be_located_where_it_is_now() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, person, &project, "kept").await.unwrap();
    let other = create(&kernel, owner, "Other").await;
    drop(kernel);
    std::fs::rename(root.path().join("Work"), root.path().join("Moved")).unwrap();

    // Still listed, missing, and nothing of it opens; but the Person still
    // names, pins or archives it.
    let kernel = reopen(root.path(), owner, &notes, 2).await;
    let listed = kernel.projects().await;
    let missing = listed.iter().find(|s| s.id == project.id).unwrap();
    assert!(missing.missing);
    assert!(!listed.iter().find(|s| s.id == other.id).unwrap().missing);
    let refused = add(&kernel, person, &project, "more").await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    assert!(refused.message.contains("locate it first"), "{refused:?}");
    let pinned = projects(
        &kernel,
        owner,
        "update",
        json!({ "project": project.id, "pinned": true }),
    )
    .await
    .unwrap();
    assert_eq!(
        (pinned["pinned"].clone(), pinned["missing"].clone()),
        (json!(true), json!(true))
    );

    // A folder that is not there, or that already is a Project, is refused;
    // a Project that is not missing has nothing to locate.
    let locate = |project: ProjectId, folder: &str| {
        let folder = root.path().join(folder);
        projects(
            &kernel,
            owner,
            "locate",
            json!({ "project": project, "folder": folder }),
        )
    };
    assert_eq!(
        locate(project.id, "Nowhere").await.unwrap_err().code,
        Code::NotFound
    );
    assert_eq!(
        locate(project.id, "Other").await.unwrap_err().code,
        Code::Conflict
    );
    assert_eq!(
        locate(other.id, "Moved").await.unwrap_err().code,
        Code::Conflict
    );

    // Located, it opens there with its Threads, and stays there.
    let located: ProjectSummary =
        serde_json::from_value(locate(project.id, "Moved").await.unwrap()).unwrap();
    assert!(!located.missing && located.pinned);
    let moved = dunce::canonicalize(root.path().join("Moved")).unwrap();
    assert_eq!(located.folder, moved.display().to_string());
    let notes_of = |kernel: Arc<Kernel>| async move {
        let listed = kernel
            .call(person, "notes.list", Some(project.id), None, Value::Null)
            .await
            .unwrap();
        listed["items"].to_string()
    };
    assert!(notes_of(kernel.clone()).await.contains("kept"));
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 2).await;
    assert!(kernel.projects().await.iter().all(|s| !s.missing));
    assert!(notes_of(kernel.clone()).await.contains("kept"));
}

#[tokio::test]
async fn a_missing_folder_added_back_opens_its_project_again() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let_go(kernel, &root.path().join(".data"), &[]).await;
    let folder = root.path().join("Work");
    std::fs::rename(&folder, root.path().join("Away")).unwrap();
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    assert!(kernel.projects().await[0].missing);
    std::fs::rename(root.path().join("Away"), &folder).unwrap();
    let again = add_folder(&kernel, owner, json!({ "folder": folder }))
        .await
        .unwrap();
    assert_eq!(again.id, project.id, "the Project it was, not a new one");
    assert!(!again.missing);
}

/// A folder on a disk mounted after the engine starts, as at a login,
/// opens its Project by itself once it is there.
#[tokio::test]
async fn a_missing_folder_back_where_it_was_opens_its_project_by_itself() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, person, &project, "kept").await.unwrap();
    let_go(kernel, &root.path().join(".data"), &[]).await;
    let folder = root.path().join("Work");
    std::fs::rename(&folder, root.path().join("Away")).unwrap();
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    assert!(kernel.projects().await[0].missing);

    std::fs::rename(root.path().join("Away"), &folder).unwrap();
    for _ in 0..200 {
        if !kernel.projects().await[0].missing {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!kernel.projects().await[0].missing, "it opened again");
    let listed = kernel
        .call(person, "notes.list", Some(project.id), None, Value::Null)
        .await
        .unwrap();
    assert!(listed["items"].to_string().contains("kept"));
}

/// A Project that does not open as the engine starts is listed, closed,
/// with why in the refusal's words, and a call for it hears them (#2820).
#[tokio::test]
async fn a_project_that_did_not_open_is_listed_with_why() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let data = root.path().join(".data");
    let_go(kernel, &data, &[]).await;
    // Another Banda holds it.
    let lock = data
        .join("projects")
        .join(project.id.to_string())
        .join("project.lock");
    let held = std::fs::File::open(&lock).unwrap();
    held.lock().unwrap();

    let kernel = open(root.path(), owner, &notes).await;
    let listed = &kernel.projects().await[0];
    assert!(listed.missing, "it is not open, though its folder is there");
    let why = listed.closed.as_deref().unwrap_or_default();
    assert!(why.contains("open in another Banda"), "{why}");
    let refused = kernel
        .call(person, "notes.list", Some(project.id), None, Value::Null)
        .await
        .unwrap_err();
    assert!(
        refused
            .message
            .contains("did not open. This Project is open in another Banda")
    );
    // What another Banda holds is not this one's to write or remove.
    let renamed = json!({ "project": project.id, "name": "Other" });
    assert!(projects(&kernel, owner, "update", renamed).await.is_err());
    let removed = projects(&kernel, owner, "remove", json!({ "project": project.id })).await;
    assert!(removed.is_err() && lock.exists(), "its data stays");
    drop(held);
}

#[tokio::test]
async fn a_missing_project_is_removed_with_its_data() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    drop(kernel);
    std::fs::remove_dir(root.path().join("Work")).unwrap();
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    projects(&kernel, owner, "remove", json!({ "project": project.id }))
        .await
        .unwrap();
    assert!(kernel.projects().await.is_empty());
    let projects_data = root.path().join(".data/projects");
    eventually(|| async { std::fs::read_dir(&projects_data).unwrap().count() == 0 }).await;
}

#[tokio::test]
async fn a_removed_project_left_half_deleted_is_cleared_on_start() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let gone = root
        .path()
        .join(".data/projects")
        .join(format!("{}.gone", ProjectId::new()));
    std::fs::create_dir_all(&gone).unwrap();
    std::fs::write(gone.join("project.sqlite3"), "").unwrap();
    let kernel = open(root.path(), owner, &notes).await;
    assert!(kernel.projects().await.is_empty());
    assert!(!gone.exists());
}

// A link on Windows needs Developer Mode.
#[cfg(unix)]
#[tokio::test]
async fn the_owner_browses_the_folders_as_a_path_is_typed() {
    let root = tempfile::tempdir().unwrap();
    let place = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    for folder in ["Alpha", "alps", ".hidden", "beta"] {
        std::fs::create_dir(place.path().join(folder)).unwrap();
    }
    std::fs::write(place.path().join("almanac"), "a file").unwrap();
    std::os::unix::fs::symlink(place.path().join("beta"), place.path().join("also")).unwrap();
    let base = place.path().display().to_string();
    let browse =
        |partial: String| projects(&kernel, owner, "browse", json!({ "partial": partial }));
    let names = |browsed: Value| -> Vec<String> {
        (browsed["entries"].as_array().unwrap().iter())
            .map(|entry| entry["name"].as_str().unwrap().to_owned())
            .collect()
    };

    let typed = browse(format!("{base}/al")).await.unwrap();
    assert_eq!(typed["parent"], json!(base));
    assert_eq!(typed["exists"], json!(false), "\"al\" is no folder");
    let named = browse(format!("{base}/beta")).await.unwrap();
    assert_eq!(named["exists"], json!(true));
    assert_eq!(
        names(typed.clone()),
        ["Alpha", "alps", "also"],
        "folders only, any case, links too"
    );
    assert_eq!(typed["entries"][0]["path"], json!(format!("{base}/Alpha")));
    let all = browse(format!("{base}/")).await.unwrap();
    assert_eq!(
        names(all),
        ["Alpha", "alps", "also", "beta"],
        "hidden ones wait for a dot"
    );
    assert_eq!(
        names(browse(format!("{base}/.")).await.unwrap()),
        [".hidden"]
    );
    assert_eq!(
        names(browse(format!("{base}/nothing/")).await.unwrap()),
        Vec::<String>::new()
    );
    let relative = browse("code/".into()).await;
    assert_eq!(relative.unwrap_err().code, Code::Invalid);
    // With an ending, its files come beside the folders, each with its
    // size and when it changed; a folder says neither.
    std::fs::write(place.path().join("Atlas.BANDA"), "sealed").unwrap();
    let ending = json!({ "partial": format!("{base}/a"), "ending": "banda" });
    let files = projects(&kernel, owner, "browse", ending).await.unwrap();
    assert_eq!(
        names(files.clone()),
        ["Alpha", "alps", "also", "Atlas.BANDA"]
    );
    let atlas = &files["entries"][3];
    assert_eq!(atlas["size"], json!(6), "{atlas}");
    assert!(atlas["modified"].as_i64().unwrap() > 0, "{atlas}");
    assert_eq!(files["entries"][0].get("size"), None, "a folder has none");

    let agent = Participant::Agent(AgentId::new());
    for (method, params) in [
        ("projects.browse", json!({ "partial": format!("{base}/") })),
        ("projects.add", json!({ "folder": base })),
        (
            "projects.update",
            json!({ "project": ProjectId::new(), "pinned": true }),
        ),
        ("projects.remove", json!({ "project": ProjectId::new() })),
    ] {
        let refused = kernel
            .call(agent, method, None, Some(CommandId::new()), params)
            .await;
        assert_eq!(refused.unwrap_err().code, Code::Forbidden, "{method}");
    }
}
