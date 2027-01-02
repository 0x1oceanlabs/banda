use super::*;

#[tokio::test]
async fn a_project_is_a_folder_and_opens_again_after_a_restart() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let command = CommandId::new();
    let project = create_project(&kernel, person, command, "Research")
        .await
        .unwrap();
    let data = root
        .path()
        .join(".data/projects")
        .join(project.id.to_string());
    assert!(data.join("project.json").is_file());
    assert!(!root.path().join("Research/.banda").exists());
    add(&kernel, person, &project, "first").await.unwrap();

    let again = create_project(&kernel, person, command, "Research").await;
    assert_eq!(
        again,
        Ok(project.clone()),
        "the same command gets the same Project"
    );
    let twin = create_project(&kernel, person, CommandId::new(), "Research").await;
    assert_eq!(twin.unwrap_err().code, Code::Conflict);
    for bad in ["", ".hidden", "a/b", "..", &"x".repeat(65)] {
        let refused = create_project(&kernel, person, CommandId::new(), bad).await;
        assert_eq!(refused.unwrap_err().code, Code::Invalid, "{bad:?}");
    }

    let second = open(root.path(), owner, &notes).await;
    let listed = second.projects().await;
    let closed = !listed.is_empty() && listed.iter().all(|one| one.closed.is_some());
    assert!(closed, "a Project opens in one engine at a time");
    drop(second);
    drop(kernel);

    // An effect still running holds the Project a moment longer; a real
    // restart ends the process, and the lock with it.
    let again = reopen(root.path(), owner, &notes, 1).await;
    assert_eq!(again.projects().await, vec![project.clone()]);
    let listed = again
        .call(
            Participant::Person(owner),
            "notes.list",
            Some(project.id),
            None,
            Value::Null,
        )
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["first"]));
}

/// A Project's file (ADR 0184): its store, one moment's, and its data but
/// what a module keeps for this machine alone, back on another machine under its id, or as a copy
/// beside it.
#[tokio::test]
async fn a_project_s_file_brings_it_back_on_another_machine_with_its_store_and_data() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(here.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let project = create(&kernel, owner, "Research").await;
    add(&kernel, person, &project, "first").await.unwrap();
    let data = kernel.project(project.id).await.unwrap().data().to_owned();
    std::fs::create_dir_all(data.join("files/a")).unwrap();
    std::fs::write(data.join("files/a/notes.md"), "# kept").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(here.path(), data.join("files/a/out")).unwrap();
    std::fs::create_dir_all(data.join("notes-here")).unwrap();
    std::fs::write(data.join("notes-here/cache"), "this machine's").unwrap();

    let file = here.path().join("research.banda");
    let made = std::fs::File::create(&file).unwrap();
    let whose = banda_kernel::SealedFor::Person(kernel.owner());
    let contents = kernel.pack(project.id, whose, made).await.unwrap();
    assert_eq!(contents.format, banda_kernel::FORMAT);
    assert_eq!(contents.host, host_of(here.path()));
    let [held] = &contents.projects[..] else {
        panic!("one Project: {contents:?}")
    };
    assert_eq!((held.id, held.name.as_str()), (project.id, "Research"));
    assert!(held.head > 0, "{held:?}");
    assert_eq!(held.data, data);
    add(&kernel, person, &project, "after").await.unwrap();

    let other = open(there.path(), owner, &notes).await;
    let folder = there.path().join("Research");
    std::fs::create_dir_all(&folder).unwrap();
    let landing = |anew| Landing {
        folder: folder.clone(),
        anew,
        trusted: true,
        by: Participant::Person(owner),
    };
    let phrase = |words: &str| Opening::Phrase(words.to_owned());
    let opened = std::fs::File::open(&file).unwrap();
    let wrong = other.unpack(opened, phrase("wrong"), landing(false));
    let wrong = wrong.await.unwrap_err();
    assert_eq!(wrong.code, Code::Forbidden, "{wrong:?}");
    assert!(
        other.projects().await.is_empty(),
        "a file not opened lands nothing"
    );
    let opened = std::fs::File::open(&file).unwrap();
    let (read, back) = other
        .unpack(opened, phrase(RIGHT), landing(false))
        .await
        .unwrap();
    assert_eq!(read, contents);
    assert_eq!((back.id, back.name.as_str()), (project.id, "Research"));
    assert!(
        back.trusted && back.trust_said,
        "trusted as the Person said here"
    );
    assert_eq!(
        back.folder,
        dunce::canonicalize(&folder).unwrap().display().to_string()
    );
    let listed = (other.call(person, "notes.list", Some(project.id), None, Value::Null))
        .await
        .unwrap();
    assert_eq!(
        listed["items"],
        json!(["first"]),
        "the store as it was packed"
    );
    let placed = other.project(project.id).await.unwrap().data().to_owned();
    let kept = std::fs::read_to_string(placed.join("files/a/notes.md")).unwrap();
    assert_eq!(kept, "# kept");
    let out = placed.join("files/a/out");
    assert!(!out.exists() && !out.is_symlink(), "a link is not carried");
    let mine = placed.join("notes-here");
    assert!(!mine.exists(), "what a module keeps for its machine stays");
    let packed = std::fs::read_to_string(placed.join("files/a/b/cache")).unwrap();
    assert_eq!(packed, "this machine's", "but what it packs for the file");
    let left = std::fs::read_dir(data.join("bundling")).unwrap();
    assert_eq!(left.count(), 0, "which is not kept beside it");

    let opened = std::fs::File::open(&file).unwrap();
    let twice = other.unpack(opened, phrase(RIGHT), landing(false));
    let twice = twice.await.unwrap_err();
    assert_eq!(twice.code, Code::Conflict, "{twice:?}");
    let elsewhere = here.path().join("Copy");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let copy = || Landing {
        folder: elsewhere.clone(),
        anew: true,
        trusted: false,
        by: Participant::Person(owner),
    };
    let opened = std::fs::File::open(&file).unwrap();
    let (_, copied) = kernel.unpack(opened, phrase(RIGHT), copy()).await.unwrap();
    assert_ne!(copied.id, project.id, "a copy has an id of its own");
    assert!(!copied.trusted, "a file says nothing of trust here");
    let listed = (kernel.call(person, "notes.list", Some(copied.id), None, Value::Null))
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["first"]));
    assert_eq!(kernel.projects().await.len(), 2);
    let opened = std::fs::File::open(&file).unwrap();
    let taken = kernel.unpack(opened, phrase(RIGHT), copy());
    let taken = taken.await.unwrap_err();
    assert_eq!(taken.code, Code::Conflict, "one folder is one Project");
}

/// A Project removed while something in it is open keeps its data in place
/// where it cannot be moved, as on Windows, until it closes: its file
/// restored at once waits for that (#5205).
#[tokio::test]
async fn a_project_removed_and_restored_at_once_lands_once_its_old_data_went() {
    let here = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(here.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let project = create(&kernel, owner, "Research").await;
    add(&kernel, person, &project, "first").await.unwrap();
    let file = here.path().join("research.banda");
    let ask = json!({ "project": project.id, "to": file });
    projects(&kernel, owner, "backup", ask).await.unwrap();

    let still_open = kernel.project(project.id).await.unwrap();
    // No folder moves over one with a file in it, on any system.
    let data = still_open.data().to_owned();
    let gone = data.with_extension("gone");
    std::fs::create_dir_all(&gone).unwrap();
    std::fs::write(gone.join("in the way"), "").unwrap();
    let ask = json!({ "project": project.id });
    projects(&kernel, owner, "remove", ask).await.unwrap();
    assert!(data.exists(), "it could not be moved");

    let restore = async |kernel: &Kernel, root: &Path| {
        let ask = json!({ "from": file, "phrase": RIGHT, "folder": root.join("Restored") });
        projects(kernel, owner, "restore", ask).await
    };
    let closes = async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        drop(still_open);
    };
    let (restored, ()) = tokio::join!(restore(&kernel, here.path()), closes);
    restored.unwrap();
    assert_eq!(
        notes_of(&kernel, person, project.id).await,
        json!(["first"])
    );

    // Data of no Project in the list is the Person's, and never written over.
    let other = tempfile::tempdir().unwrap();
    let kernel = open(other.path(), owner, &notes).await;
    let made = create(&kernel, owner, "Other").await;
    let beside = kernel.project(made.id).await.unwrap().data().to_owned();
    let stray = beside.with_file_name(project.id.to_string());
    std::fs::create_dir_all(&stray).unwrap();
    let refused = restore(&kernel, other.path()).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    let named = refused.message.contains(&stray.display().to_string());
    assert!(named && stray.exists(), "{refused:?}");
}

/// `projects.backup` writes the file whole or not at all, for a Person
/// alone; `projects.restore` lands it, and a file cut short, or one the
/// phrase does not open, lands nothing, half a Project least of all.
#[tokio::test]
async fn a_person_backs_a_project_up_and_restores_it_by_its_methods() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(here.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let project = create(&kernel, owner, "Research").await;
    add(&kernel, person, &project, "first").await.unwrap();
    // Into a folder not made yet, which it makes.
    let file = here.path().join("Backups").join("research.banda");
    let backup = |caller: Participant, to: &Path| {
        let ask = json!({ "project": project.id, "to": to });
        kernel.call(caller, "projects.backup", None, None, ask)
    };

    // An Agent, in the trusted Project it may manage, makes none.
    let trust = json!({ "project": project.id, "trusted": true });
    let command = Some(CommandId::new());
    let trusted = kernel.call(person, "projects.trust", None, command, trust);
    trusted.await.unwrap();
    let agent = banda_kernel::Caller::agent(banda_kernel::AgentId::new(), project.id);
    let ask = json!({ "project": project.id, "to": file });
    let refused = kernel.call(agent, "projects.backup", Some(project.id), None, ask);
    let refused = refused.await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(refused.message.starts_with("Only a Person"), "{refused:?}");
    // What a backup the engine died in left goes as the next engine
    // starts; what one makes goes as it ends.
    let data = walkdir(here.path()).into_iter();
    let mut data = data.filter(|path| path.ends_with(project.id.to_string()) && path.is_dir());
    let bundling = data.next_back().unwrap().join("bundling");
    let stale = bundling.join("died/folder.bundle");
    std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
    std::fs::write(&stale, "half").unwrap();
    let backed = backup(person, &file).await.unwrap();
    let size = std::fs::metadata(&file).unwrap().len();
    assert_eq!(backed["size"], size, "it says the file's size");
    assert_eq!(
        std::fs::read_dir(&bundling).unwrap().count(),
        1,
        "its own went"
    );
    let parts = walkdir(here.path()).into_iter();
    let parts = parts.filter(|path| path.extension() == Some("part".as_ref()));
    assert!(file.exists() && parts.count() == 0, "only the file is left");
    let again = backup(person, &file).await.unwrap_err();
    assert_eq!(again.code, Code::Conflict, "never over a file: {again:?}");

    let other = open(there.path(), owner, &notes).await;
    let folder = there.path().join("Research");
    std::fs::create_dir_all(&folder).unwrap();
    let restore = |from: &Path, phrase: &str| {
        let ask = json!({ "from": from, "phrase": phrase, "folder": folder });
        let command = Some(CommandId::new());
        other.call(person, "projects.restore", None, command, ask)
    };
    let bytes = std::fs::read(&file).unwrap();
    let short = there.path().join("short.banda");
    std::fs::write(&short, &bytes[..bytes.len() - 10]).unwrap();
    let ask = json!({ "from": file, "phrase": RIGHT, "folder": folder });
    let command = Some(CommandId::new());
    let agent = Participant::Agent(banda_kernel::AgentId::new());
    let refused = other.call(agent, "projects.restore", None, command, ask);
    assert_eq!(refused.await.unwrap_err().code, Code::Forbidden);
    // Never into a folder with files in it; one it makes for a file that
    // does not land goes again, and one that was empty is empty again.
    std::fs::write(folder.join("mine.txt"), "mine").unwrap();
    let full = restore(&file, RIGHT).await.unwrap_err();
    assert_eq!(full.code, Code::Conflict, "{full:?}");
    assert!(full.message.contains("has files in it"), "{full:?}");
    std::fs::remove_file(folder.join("mine.txt")).unwrap();
    let missing = there.path().join("Missing");
    let ask = json!({ "from": file, "phrase": "wrong", "folder": missing });
    let made = other.call(
        person,
        "projects.restore",
        None,
        Some(CommandId::new()),
        ask,
    );
    made.await.unwrap_err();
    assert!(!missing.exists(), "the folder it made went again");
    let cut = restore(&short, RIGHT).await.unwrap_err();
    assert_eq!(cut.code, Code::Invalid, "{cut:?}");
    let wrong = restore(&file, "wrong").await.unwrap_err();
    assert_eq!(wrong.code, Code::Forbidden, "{wrong:?}");
    assert!(other.projects().await.is_empty());
    let left = walkdir(there.path()).into_iter().find(|path| {
        let name = path.file_name().unwrap().to_string_lossy();
        name.ends_with(".new") || name == project.id.to_string()
    });
    assert_eq!(left, None, "no half of a Project is left");
    assert_eq!(
        std::fs::read_dir(&folder).unwrap().count(),
        0,
        "empty again"
    );

    // A device's key opens it as the phrase does: the keys it was sealed
    // to are a Person's to ask for, and one road opens it, not two.
    let ask = json!({ "from": file });
    let sealed = other.call(person, "projects.sealed_to", None, None, ask.clone());
    let sealed = sealed.await.unwrap();
    assert_eq!(
        sealed["keys"],
        json!([{ "share": "share", "key": "wrapped" }])
    );
    let agent = Participant::Agent(banda_kernel::AgentId::new());
    let refused = other.call(agent, "projects.sealed_to", None, None, ask);
    assert_eq!(refused.await.unwrap_err().code, Code::Forbidden);
    let by = |opening: Value| {
        let mut ask = json!({ "from": file, "folder": folder });
        ask.as_object_mut()
            .unwrap()
            .extend(opening.as_object().unwrap().clone());
        let command = Some(CommandId::new());
        other.call(person, "projects.restore", None, command, ask)
    };
    let seven = "BwcHBwcHBwcHBwcHBwcHBw";
    let both = by(json!({ "key": seven, "phrase": RIGHT }))
        .await
        .unwrap_err();
    assert_eq!(both.code, Code::Invalid, "{both:?}");
    let wrong = by(json!({ "key": "CAgICAgICAgICAgICAgICA" }));
    assert_eq!(wrong.await.unwrap_err().code, Code::Forbidden);
    // What the file holds is told before it lands, opened as it would be,
    // and refused as it would be: to a Person alone, writing nothing.
    let peek = |caller: Participant, opening: Value| {
        let mut ask = json!({ "from": file });
        ask.as_object_mut()
            .unwrap()
            .extend(opening.as_object().unwrap().clone());
        other.call(caller, "projects.peek", None, None, ask)
    };
    let peeked = peek(person, json!({ "key": seven })).await.unwrap();
    assert_eq!(peeked["name"], json!("Research"), "{peeked}");
    assert_eq!(peeked["here"], json!(false), "{peeked}");
    let free = there.path().join("Research");
    assert!(free.exists(), "its root's Research is there already");
    let suggested = peeked["folder"].as_str().unwrap();
    assert!(suggested.ends_with("Research-2"), "{peeked}");
    assert!(peeked["made_at"].as_i64().unwrap() > 0, "{peeked}");
    let by_phrase = peek(person, json!({ "phrase": RIGHT })).await.unwrap();
    assert_eq!(by_phrase["name"], json!("Research"));
    let wrong = peek(person, json!({ "phrase": "wrong" }))
        .await
        .unwrap_err();
    assert_eq!(wrong.code, Code::Forbidden, "{wrong:?}");
    let wrong = peek(person, json!({ "key": "CAgICAgICAgICAgICAgICA" }));
    assert_eq!(wrong.await.unwrap_err().code, Code::Forbidden);
    let agent = Participant::Agent(banda_kernel::AgentId::new());
    let refused = peek(agent, json!({ "key": seven })).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(other.projects().await.is_empty(), "a peek lands nothing");
    let back = by(json!({ "key": seven })).await.unwrap();
    let peeked = peek(person, json!({ "key": seven })).await.unwrap();
    assert_eq!(peeked["here"], json!(true), "it is here now: {peeked}");
    assert_eq!(back["id"], json!(project.id));
    assert_eq!(back["trusted"], json!(false), "trusted only as said here");
    let listed = (other.call(person, "notes.list", Some(project.id), None, Value::Null))
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["first"]));
    let twice = restore(&file, RIGHT).await.unwrap_err();
    assert_eq!(twice.code, Code::Conflict, "{twice:?}");
    // The key and the phrase open this file alone, peeked, landed or
    // refused, and are written nowhere: not to the store, a receipt, a log
    // or a problem of the machine it opened on (#4239).
    for path in walkdir(there.path()).into_iter().chain(walkdir(&folder)) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        for (what, words) in [("key", seven), ("phrase", RIGHT)] {
            let has = bytes.windows(words.len()).any(|w| w == words.as_bytes());
            assert!(!has, "{} holds the {what}", path.display());
        }
    }
    drop(other);
    drop(kernel);
    let _again = open(here.path(), owner, &notes).await;
    assert!(!stale.exists(), "swept as the engine starts again");
}

/// Hands `project` to `to`, named `name`. Answers the epoch.
pub(super) async fn hand_on(
    kernel: &Kernel,
    project: ProjectId,
    to: &str,
    name: &str,
    by: Participant,
) -> u64 {
    handed_on(kernel, project, (to, name), by).await.unwrap()
}

/// What handing `project` on answers once no effect of it runs: each note
/// added queues one, which may run still.
pub(super) async fn handed_on(
    kernel: &Kernel,
    project: ProjectId,
    (to, name): (&str, &str),
    by: Participant,
) -> Result<u64, Refusal> {
    for _ in 0..500 {
        match kernel.hand_off(project, to.into(), name.into(), by).await {
            Err(refused) if refused.message.contains("runs now") => {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            handed => return handed.map(|handed| handed.epoch),
        }
    }
    panic!("an effect of the Project never ended");
}

/// A Project handed to another machine refuses every write and says where
/// it went, by its log, again as the engine starts; it lands only on the
/// machine it was handed to, which takes writes again (ADR 0184,
/// decision 7).
#[tokio::test]
async fn a_project_handed_on_is_read_here_and_lands_only_where_it_went() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let person = Participant::Person(owner);
    let kernel = open(here.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Atlas").await;
    add(&kernel, person, &project, "first").await.unwrap();

    // Handed elsewhere and taken back, at the next epoch: written to again.
    let away = hand_on(&kernel, project.id, "elsewhere", "devbox", person);
    assert_eq!(away.await, 1);
    let refused = add(&kernel, person, &project, "late").await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("moved to devbox"), "{refused:?}");
    let twice = kernel.hand_off(project.id, "x".to_owned(), "x".to_owned(), person);
    assert_eq!(twice.await.unwrap_err().code, Code::Conflict, "handed once");
    let wrong = kernel.take_back(project.id, 7, person).await.unwrap_err();
    assert_eq!(wrong.code, Code::Conflict, "not that move");
    kernel.take_back(project.id, 1, person).await.unwrap();
    add(&kernel, person, &project, "second").await.unwrap();
    let mine = (kernel.hand_off(project.id, host_of(here.path()), "arc".into(), person)).await;
    assert_eq!(mine.unwrap_err().code, Code::Invalid, "not to itself");
    let unhanded = std::fs::File::create(here.path().join("unhanded.banda")).unwrap();
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    let unhanded = kernel.pack(project.id, sealed, unhanded).await.unwrap_err();
    assert_eq!(
        unhanded.code,
        Code::Conflict,
        "a move's file of a Project handed nowhere"
    );

    // Handed to a machine: fenced as the engine starts again too.
    let there_key = host_of(there.path());
    let to = hand_on(&kernel, project.id, &there_key, "there", person);
    assert_eq!(to.await, 3, "taken back at 2");
    drop(kernel);
    let kernel = reopen(here.path(), owner, &notes, 1).await;
    let again = add(&kernel, person, &project, "late").await.unwrap_err();
    assert_eq!(again.code, Code::Conflict, "fenced by its log: {again:?}");
    let listed = (kernel.call(person, "notes.list", Some(project.id), None, Value::Null))
        .await
        .unwrap();
    assert_eq!(
        listed["items"],
        json!(["first", "second"]),
        "read as it was"
    );

    let file = here.path().join("atlas.banda");
    let made = std::fs::File::create(&file).unwrap();
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    let contents = kernel.pack(project.id, sealed, made).await.unwrap();
    assert_eq!(contents.projects[0].epoch, 3);

    // Its target opens it by its own key, and it is written to there.
    let other = open(there.path(), owner, &notes).await;
    let folder = there.path().join("Atlas");
    let landing = Landing {
        folder: folder.clone(),
        anew: false,
        trusted: false,
        by: person,
    };
    let opened = std::fs::File::open(&file).unwrap();
    let (_, landed) = other
        .unpack(opened, Opening::Machine, landing)
        .await
        .unwrap();
    assert_eq!(landed.id, project.id);
    let summary = |id| {
        let mut of = landed.clone();
        of.id = id;
        of
    };
    add(&other, person, &summary(project.id), "third")
        .await
        .unwrap();
    drop(other);
    let other = reopen(there.path(), owner, &notes, 1).await;
    add(&other, person, &summary(project.id), "after a start")
        .await
        .unwrap();

    // Handed on from there to a machine that is not this one: refused
    // here, and nothing of it left.
    let on = hand_on(&other, project.id, "elsewhere", "devbox", person);
    assert_eq!(on.await, 4);
    let file = there.path().join("on.banda");
    let made = std::fs::File::create(&file).unwrap();
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    other.pack(project.id, sealed, made).await.unwrap();
    let backup = there.path().join("backup.banda");
    let made = std::fs::File::create(&backup).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    other.pack(project.id, whose, made).await.unwrap();
    let third = tempfile::tempdir().unwrap();
    let kernel = open(third.path(), owner, &notes).await;
    let folder = third.path().join("Atlas");
    let landing = Landing {
        folder: folder.clone(),
        anew: false,
        trusted: false,
        by: person,
    };
    let opened = std::fs::File::open(&file).unwrap();
    let refused = kernel
        .unpack(opened, Opening::Machine, landing)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(
        refused.message.contains("to devbox, not to this machine"),
        "{refused:?}"
    );
    assert!(!folder.exists() && kernel.projects().await.is_empty());

    // The Person's own backup of it lands anywhere, as they restore it,
    // and is written to there: where its move never arrived, a way back.
    // It is taken back at the next epoch, so the move's copy is the older.
    let landing = Landing {
        folder: folder.clone(),
        anew: false,
        trusted: false,
        by: person,
    };
    let opened = std::fs::File::open(&backup).unwrap();
    let restored = kernel.unpack(opened, Opening::Phrase(RIGHT.to_owned()), landing);
    let (_, restored) = restored.await.unwrap();
    add(&kernel, person, &restored, "restored").await.unwrap();
    let again = std::fs::File::create(third.path().join("again.banda")).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    let again = kernel.pack(project.id, whose, again).await.unwrap();
    assert_eq!(again.projects[0].epoch, 5, "past the move's 4");
}

/// Moves `id` from `from` to the machine whose engine's folder is `to_root`
/// by a file at `file`, which `to` lands in `folder`: what `to` answers.
pub(super) async fn move_by_file(
    (from, to): (&Kernel, &Kernel),
    id: ProjectId,
    to_root: &Path,
    (file, folder): (&Path, &Path),
    by: Participant,
) -> Result<ProjectSummary, Refusal> {
    hand_on(from, id, &host_of(to_root), "there", by).await;
    let made = std::fs::File::create(file).unwrap();
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    from.pack(id, sealed, made).await.unwrap();
    land_moved(to, file, folder, by).await
}

/// Lands the move's file at `file` on `to`, in `folder`.
async fn land_moved(
    to: &Kernel,
    file: &Path,
    folder: &Path,
    by: Participant,
) -> Result<ProjectSummary, Refusal> {
    land(to, file, folder, Opening::Machine, by).await
}

/// Lands the file at `file`, opened so, on `to`, in `folder`.
async fn land(
    to: &Kernel,
    file: &Path,
    folder: &Path,
    opening: Opening,
    by: Participant,
) -> Result<ProjectSummary, Refusal> {
    let landing = Landing {
        folder: folder.to_owned(),
        anew: false,
        trusted: false,
        by,
    };
    let opened = std::fs::File::open(file).unwrap();
    let landed = to.unpack(opened, opening, landing).await;
    landed.map(|(_, project)| project)
}

/// A Project moved back takes the place of the copy it left, under its id,
/// and so on each move; a file of it that is the older is refused; one of
/// a copy that changed apart from the one here replaces nothing, and fences
/// the one here till the Person keeps it (#3064).
#[tokio::test]
async fn a_project_moved_back_replaces_its_copy_and_two_changed_apart_are_doubled() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let person = Participant::Person(owner);
    let (here, there) = (
        open(a.path(), owner, &notes).await,
        open(b.path(), owner, &notes).await,
    );
    let project = create(&here, owner, "Atlas").await;
    add(&here, person, &project, "first").await.unwrap();

    let to_b = (a.path().join("1.banda"), b.path().join("Atlas"));
    let moves = (&*here, &*there);
    let landed = move_by_file(moves, project.id, b.path(), (&to_b.0, &to_b.1), person);
    assert_eq!(landed.await.unwrap().id, project.id);
    add(&there, person, &project, "on b").await.unwrap();
    let to_a = (b.path().join("2.banda"), a.path().join("Back"));
    let moves = (&*there, &*here);
    let back = move_by_file(moves, project.id, a.path(), (&to_a.0, &to_a.1), person).await;
    assert_eq!(back.unwrap().id, project.id, "under its own id");
    assert_eq!(
        notes_of(&here, person, project.id).await,
        json!(["first", "on b"])
    );
    add(&here, person, &project, "back").await.unwrap();
    assert_eq!(
        here.projects().await.len(),
        1,
        "in the place of the one it left"
    );
    let older = land_moved(&here, &to_a.0, &a.path().join("Older"), person).await;
    let older = older.unwrap_err();
    assert!(
        older.message.contains("on this machine already"),
        "{older:?}"
    );
    let to_b = (a.path().join("3.banda"), b.path().join("Again"));
    let moves = (&*here, &*there);
    let again = move_by_file(moves, project.id, b.path(), (&to_b.0, &to_b.1), person).await;
    assert_eq!(again.unwrap().id, project.id, "and again there");

    // Taken back here as there it changed too: two copies changed apart.
    here.take_back(project.id, 3, person).await.unwrap();
    add(&here, person, &project, "here alone").await.unwrap();
    add(&there, person, &project, "there alone").await.unwrap();
    let to_a = (b.path().join("4.banda"), a.path().join("Apart"));
    let moves = (&*there, &*here);
    let apart = move_by_file(moves, project.id, a.path(), (&to_a.0, &to_a.1), person).await;
    let apart = apart.unwrap_err();
    assert!(
        apart.message.contains("on another machine since a move"),
        "no network names it: {apart:?}"
    );
    assert!(!to_a.1.exists() || std::fs::read_dir(&to_a.1).unwrap().next().is_none());
    let fenced = add(&here, person, &project, "late").await.unwrap_err();
    assert!(fenced.message.contains("keep one copy"), "{fenced:?}");
    let twice = land_moved(&here, &to_a.0, &a.path().join("Twice"), person).await;
    assert!(twice.unwrap_err().message.contains("keep one copy"));
    let kept = json!(["first", "on b", "back", "here alone"]);
    assert_eq!(
        notes_of(&here, person, project.id).await,
        kept,
        "read, and nothing replaced"
    );
    // Kept here: taken back past both.
    here.take_back(project.id, 4, person).await.unwrap();
    add(&here, person, &project, "kept here").await.unwrap();
}

/// The ID of the one move `project`'s log holds.
async fn handed_off(kernel: &Kernel, person: Participant, project: ProjectId) -> Value {
    let moves = EventFilter {
        kinds: Some(vec!["project.handed_off".to_owned()]),
        ..EventFilter::default()
    };
    let log = kernel.follow(person, project).await.unwrap();
    let moves = log.events_after(0, moves, 100).await.unwrap();
    assert_eq!(moves.len(), 1);
    json!(moves[0].id)
}

/// A Person's backup of a Project made where it arrived replaces the copy
/// it left, fenced since, whatever its epoch: its log holds the move. A
/// second file of a copy changed apart leaves the fence up as it was.
#[tokio::test]
async fn a_backup_made_where_it_arrived_replaces_the_copy_it_left() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let person = Participant::Person(owner);
    let (here, there) = (
        open(a.path(), owner, &notes).await,
        open(b.path(), owner, &notes).await,
    );
    let project = create(&here, owner, "Atlas").await;
    // A backup made before the move, which the move goes past.
    let before = a.path().join("before.banda");
    let made = std::fs::File::create(&before).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    here.pack(project.id, whose, made).await.unwrap();
    let to_b = (a.path().join("1.banda"), b.path().join("Atlas"));
    let moves = (&*here, &*there);
    let landed = move_by_file(moves, project.id, b.path(), (&to_b.0, &to_b.1), person);
    assert_eq!(landed.await.unwrap().id, project.id);
    add(&there, person, &project, "on b").await.unwrap();
    // Its source asks whether the move landed: there, at its epoch; not
    // at the source, whose log holds the move to another machine.
    // The same where it names the move by its event, as another of that
    // number is not it; one of an older Banda names the number alone.
    let moved = handed_off(&there, person, project.id).await;
    let another = json!(Uuid::now_v7());
    for (kernel, epoch, event, landed) in [
        (&there, 1, &Value::Null, true),
        (&there, 1, &moved, true),
        (&there, 1, &another, false),
        (&there, 2, &Value::Null, false),
        (&there, 2, &moved, false),
        (&here, 1, &Value::Null, false),
        (&here, 1, &moved, false),
    ] {
        let mut ask = json!({ "project": project.id, "epoch": epoch });
        if !event.is_null() {
            ask["event"] = event.clone();
        }
        let said = kernel.call(person, "projects.landed", None, None, ask);
        assert_eq!(said.await.unwrap(), json!(landed), "at {epoch}, {event}");
    }
    let elsewhere = json!({ "project": ProjectId::new(), "epoch": 1 });
    let said = there.call(person, "projects.landed", None, None, elsewhere);
    assert_eq!(said.await.unwrap(), json!(false), "never there");

    let file = b.path().join("backup.banda");
    let made = std::fs::File::create(&file).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    there.pack(project.id, whose, made).await.unwrap();
    // A window follows the copy it left: what was added there alone, as a
    // backup made before the note was published says too that it was not
    // (#3825).
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut window, _) = connect(serve(&here, owner).await, hello).await;
    let follow = |id: u64| json!({ "type": "subscribe", "id": id, "project": project.id, "after": 0, "filter": { "module": "notes", "kinds": ["added"] } });
    say(&mut window, follow(1)).await;
    assert_eq!(next(&mut window).await["ok"]["subscription"], 1);
    // Peeked here, the file made after the move takes the place of the
    // copy it left, and the one made before lands only anew.
    for (file, here_still) in [(&file, false), (&before, true)] {
        let ask = json!({ "from": file, "phrase": RIGHT });
        let peeked = here.call(person, "projects.peek", None, None, ask);
        let peeked = peeked.await.unwrap();
        assert_eq!(peeked["here"], json!(here_still), "{}", file.display());
    }
    let landing = Landing {
        folder: a.path().join("Restored"),
        anew: false,
        trusted: false,
        by: person,
    };
    let opened = std::fs::File::open(&file).unwrap();
    let restored = here.unpack(opened, Opening::Phrase(RIGHT.to_owned()), landing);
    let (_, restored) = restored.await.unwrap();
    assert_eq!(restored.id, project.id, "under its own id");
    assert_eq!(here.projects().await.len(), 1);
    assert_eq!(notes_of(&here, person, project.id).await, json!(["on b"]));
    // It reads again now that the Project is open, and goes on from there;
    // of one that is gone for good it hears nothing (#3735).
    assert_eq!(
        next(&mut window).await,
        json!({ "type": "resync", "subscription": 1 })
    );
    say(&mut window, follow(2)).await;
    assert_eq!(next(&mut window).await["ok"]["subscription"], 2);
    assert_eq!(next(&mut window).await["event"]["payload"]["text"], "on b");
    // One that was away meanwhile comes back with its place in the log that
    // was here, which this one has not come to (#3783).
    let mut away = follow(3);
    away["after"] = json!(1_000);
    say(&mut window, away).await;
    assert_eq!(next(&mut window).await["ok"]["subscription"], 3);
    assert_eq!(
        next(&mut window).await,
        json!({ "type": "resync", "subscription": 3 })
    );
    projects(&here, owner, "remove", json!({ "project": project.id }))
        .await
        .unwrap();
    create(&here, owner, "Other").await;
    let silent = tokio::time::timeout(Duration::from_millis(100), next(&mut window));
    assert!(silent.await.is_err(), "the Projects' list says it went");
}

/// A Project is not handed on while one of its effects runs, whose end
/// neither machine would then write; once it settled, it is, and what
/// still waits goes with it: a worker here leases none of it.
#[tokio::test]
async fn a_project_is_not_handed_on_while_an_effect_of_it_runs() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(posts.clone())
        .sealer(Phrased(host_of(root.path())))
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    post(&kernel, owner, &project, "post", "a").await;
    post(&kernel, owner, &project, "post", "b").await;
    let worker = worker_of(&posts);
    let minute = Duration::from_secs(60);
    let lease = worker.lease("w1", &["post"], minute).await.unwrap();
    let lease = lease.expect("the engine left it for a worker");

    let hand = || kernel.hand_off(project.id, "elsewhere".into(), "devbox".into(), person);
    let refused = hand().await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("runs now"), "{refused:?}");
    worker
        .finish(lease.claim, posted("w1", person))
        .await
        .unwrap();
    assert_eq!(hand().await.unwrap().epoch, 1);
    let left = worker.lease("w2", &["post"], minute).await.unwrap();
    assert!(left.is_none(), "b waits, and goes with the file");
}

/// What a Project's file abandoned of its outbox, each effect's module
/// hears as the file's Project opens, once; one it cannot settle stays
/// unheard, and the Project opens all the same. The Project the file was
/// made of hears nothing, and its effects still wait there (#3555).
#[tokio::test]
async fn a_module_hears_once_what_a_projects_file_abandoned_as_it_lands() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (posts_a, posts_b) = (Posts::default(), Posts::default());
    let here = open_posts(a.path(), owner, &posts_a).await;
    let project = create(&here, owner, "Work").await;
    post(&here, owner, &project, "post", "a").await;
    post(&here, owner, &project, "notify", "b").await;
    // One its module cannot settle stays unheard, and holds back nothing.
    post(&here, owner, &project, "notify", "stuck").await;
    let file = a.path().join("work.banda");
    let made = std::fs::File::create(&file).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    here.pack(project.id, whose, made).await.unwrap();
    assert_eq!(lost(&here, &project).await, Vec::<Value>::new());
    let minute = Duration::from_secs(60);
    let waits = worker_of(&posts_a).lease("w1", &["post"], minute).await;
    assert!(
        waits.unwrap().is_some(),
        "it still runs where it was queued"
    );

    let there = open_posts(b.path(), owner, &posts_b).await;
    let (folder, opening) = (b.path().join("Work"), Opening::Phrase(RIGHT.to_owned()));
    let landed = land(&there, &file, &folder, opening, Participant::Person(owner));
    let landed = landed.await.unwrap();
    let both = vec![
        json!({ "kind": "post", "how": "abandoned" }),
        json!({ "kind": "notify", "how": "abandoned" }),
    ];
    assert_eq!(lost(&there, &landed).await, both);
    // That the Project was restored, it heard before (#4767).
    let restored = ["restored", "lost", "lost"];
    assert_eq!(heard(&there, &landed).await, restored);
    let none = worker_of(&posts_b)
        .lease("w2", &["post", "notify"], minute)
        .await;
    assert!(none.unwrap().is_none(), "never run from the file");

    // Opened again, it hears nothing more.
    let there = restart_posts(there, b.path(), owner, &posts_b).await;
    assert_eq!(lost(&there, &landed).await, both);
    assert_eq!(heard(&there, &landed).await, restored);
}

/// What a module says it heard of its Project's file, in order.
async fn heard(kernel: &Kernel, project: &ProjectSummary) -> Vec<String> {
    let mut kinds = kinds(kernel, project).await;
    kinds.retain(|kind| ["restored", "lost"].contains(&&**kind));
    kinds
}

/// A Project that moved here goes on: its modules hear what its file
/// carried, and not that it was restored (ADR 0184, decision 6; #4767).
#[tokio::test]
async fn a_module_does_not_hear_of_a_project_that_moved_that_it_was_restored() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let posts = Posts::default();
    let here = open_posts(a.path(), owner, &posts).await;
    let project = create(&here, owner, "Work").await;
    post(&here, owner, &project, "post", "a").await;
    let there = open_posts(b.path(), owner, &posts).await;
    let (carried, folder) = (b.path().join("move.banda"), b.path().join("Work"));
    let (roads, by) = ((&*here, &*there), Participant::Person(owner));
    let moved = move_by_file(roads, project.id, b.path(), (&carried, &folder), by);
    assert_eq!(heard(&there, &moved.await.unwrap()).await, ["lost"]);
}

/// What a Project's Agents see of the others is its Person's to say on this
/// machine (ADR 0032): a file says nothing of it, their own backup too, until
/// they let them again. A trusted Project a Person moved goes on as it was;
/// one an Agent moved, which lands not trusted, does not.
#[tokio::test]
async fn a_restored_projects_agents_see_no_other_projects_panes_till_let_again() {
    let [a, b, c] = [(); 3].map(|()| tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    let [here, back, there] = [&a, &b, &c].map(|root| open(root.path(), owner, &notes));
    let (here, back, there) = (here.await, back.await, there.await);
    let lets = async |kernel: &Kernel, project: ProjectId| {
        let ask = json!({ "project": project, "sees_others": true });
        let command = Some(CommandId::new());
        let let_them = kernel.call(person, "projects.update", None, command, ask);
        assert_eq!(let_them.await.unwrap()["sees_others"], true);
    };
    let pack = async |project: ProjectId, whose: banda_kernel::SealedFor, file: &Path| {
        let made = std::fs::File::create(file).unwrap();
        here.pack(project, whose, made).await.unwrap();
    };

    let project = create(&here, owner, "Work").await.id;
    lets(&here, project).await;
    let file = a.path().join("work.banda");
    pack(project, banda_kernel::SealedFor::Person(owner), &file).await;
    let phrase = Opening::Phrase(RIGHT.to_owned());
    let restored = land(&back, &file, &b.path().join("Work"), phrase, person).await;
    assert!(!restored.unwrap().sees_others);
    lets(&back, project).await;

    for (name, trusted) in [("Mine", true), ("Its", false)] {
        let project = create(&here, owner, name).await.id;
        lets(&here, project).await;
        hand_on(&here, project, &host_of(c.path()), "there", person).await;
        let file = c.path().join(format!("{name}.banda"));
        let whose = banda_kernel::SealedFor::Machine("machine-key".to_owned());
        pack(project, whose, &file).await;
        let landing = Landing {
            folder: c.path().join(name),
            anew: false,
            trusted,
            by: person,
        };
        let opened = std::fs::File::open(&file).unwrap();
        let moved = there.unpack(opened, Opening::Machine, landing).await;
        assert_eq!(moved.unwrap().1.sees_others, trusted, "{name}");
    }
}

/// A Project a machine of the network moves here is taken at its word. One
/// from outside it lands as a restored one, whatever the other machine says:
/// not trusted, its Agents seeing no other Project and reading none of its
/// instructions, and its modules hearing that it was restored. The machine it left hears which it is.
#[tokio::test]
async fn a_project_moved_from_outside_the_network_lands_as_a_restored_one() {
    let owner = PersonId::new();
    let (posts, by) = (Posts::default(), Participant::Person(owner));
    for (of, known) in [
        (GuestFor::Project, true),
        (GuestFor::ProjectFromOutside, false),
    ] {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let there = open_posts(b.path(), owner, &posts).await;
        let cut = Arc::new(Mutex::new(Cut::Not));
        let carrier = Carrier {
            there: there.clone(),
            by,
            of,
            device: None,
            cut,
        };
        let here = open_carrying(a.path(), owner, posts.clone(), carrier).await;
        let project = create(&here, owner, "Atlas").await;
        let lets = json!({
            "project": project.id, "sees_others": true, "instructions": "Be brief.",
        });
        projects(&here, owner, "update", lets).await.unwrap();
        post(&here, owner, &project, "post", "a").await;

        let checked = move_to(&here, by, project.id, b.path(), true).await;
        assert_eq!(checked.unwrap()["trusted"], json!(true), "it goes so");
        let went = move_to(&here, by, project.id, b.path(), false).await;
        assert_eq!(went.unwrap()["trusted"], json!(known), "{of:?}");
        let landed = there.projects().await.remove(0);
        assert_eq!((landed.trusted, landed.sees_others), (known, known));
        assert_eq!(words_wait(&landed), !known);
        let told = posts
            .projects
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .instructions();
        assert_eq!(told.is_some(), known, "{of:?}");
        let restored = (heard(&there, &landed).await).contains(&"restored".to_owned());
        assert_eq!(restored, !known, "{of:?}");

        // A Task in No Project is trusted, so one from outside does not land,
        // and works on where it is.
        let scratch = create_scratch(&here, owner, CommandId::new()).await;
        let scratch = scratch.unwrap();
        let ask = json!({
            "project": scratch.id, "to": host_of(b.path()), "name": "there",
            "seal": "machine-key", "door": {}, "folder": b.path().join("Scratch"),
        });
        let went = moved(&here, by, ask).await;
        if known {
            assert_eq!(went.unwrap()["trusted"], json!(true));
            continue;
        }
        let refused = went.unwrap_err().message;
        assert!(refused.contains("it is here as it was"), "{refused}");
        post(&here, owner, &scratch, "post", "b").await;
        assert_eq!(there.projects().await.len(), 1);
        assert!(!b.path().join("Scratch").exists());
    }
}

/// The devices of a door whose one guest is there for `of`, one each time it
/// is asked for and the last from then on; none where it is expected no more.
pub(super) struct Leaves {
    guest: DeviceId,
    owner: PersonId,
    project: ProjectId,
    of: &'static [Option<GuestFor>],
    asked: Arc<AtomicUsize>,
}

impl Leaves {
    /// The door of `kernel` that lets the device `guest` of `owner` in for
    /// `of`, to bring `project`: as long as it is held.
    pub(super) fn let_in(
        kernel: &Arc<Kernel>,
        (guest, owner): (DeviceId, PersonId),
        project: ProjectId,
        of: GuestFor,
    ) -> impl Sized + use<> {
        let of: &[_] = match of {
            GuestFor::Project => &[Some(GuestFor::Project)],
            _ => &[Some(GuestFor::ProjectFromOutside)],
        };
        let asked = Arc::default();
        let devices = Leaves {
            guest,
            owner,
            project,
            of,
            asked,
        };
        banda_kernel::devices::router(kernel.clone(), devices, "test")
    }
}

impl banda_kernel::devices::Devices for Leaves {
    fn host_key(&self) -> [u8; 32] {
        [0; 32]
    }

    fn sign(&self, _: &[u8]) -> [u8; 64] {
        [0; 64]
    }

    fn device(&self, id: DeviceId) -> Option<banda_kernel::devices::Device> {
        assert_eq!(id, self.guest);
        let asked = self.asked.fetch_add(1, Ordering::SeqCst);
        let guest = banda_kernel::devices::Guest {
            project: self.project,
            until: i64::MAX,
            of: self.of[asked.min(self.of.len() - 1)]?,
        };
        Some(banda_kernel::devices::Device {
            key: [0; 32],
            person: self.owner,
            origin: None,
            removed: false,
            guest: Some(guest),
        })
    }

    fn removals(&self) -> tokio::sync::watch::Receiver<u64> {
        tokio::sync::watch::channel(0).1
    }
}

/// Whether a move's machine is of the network is asked as its Project lands,
/// not as its session opened: one that left before it arrived lands as from
/// outside, and one that left as it landed lands nothing, its Project whole
/// and at work where it is. So does one expected here no more: its door lets
/// it ask no more whether it landed, so its Person keeps the Project there.
#[tokio::test]
async fn a_move_whose_machine_leaves_the_network_on_the_way_brings_no_trust() {
    let owner = PersonId::new();
    let by = Participant::Person(owner);
    const IN: Option<GuestFor> = Some(GuestFor::Project);
    const OUT: Option<GuestFor> = Some(GuestFor::ProjectFromOutside);
    let (left, gone) = ("of one network no more", "expects no Task");
    let cases: [(&'static [Option<GuestFor>], _); 6] = [
        (&[IN], Ok(true)),
        (&[OUT], Ok(false)),
        (&[IN, OUT], Err(left)),
        (&[None], Err(gone)),
        (&[IN, None], Err(gone)),
        (&[OUT, None], Err(gone)),
    ];
    for (of, lands) in cases {
        let cut = match lands == Err(gone) {
            true => Cut::Gone,
            false => Cut::Not,
        };
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let posts = Posts::default();
        let there = open_posts(b.path(), owner, &posts).await;
        let guest = DeviceId::new();
        let carrier = Carrier {
            there: there.clone(),
            by,
            of: GuestFor::Project,
            device: Some(guest),
            cut: Arc::new(Mutex::new(cut)),
        };
        let here = open_carrying(a.path(), owner, posts.clone(), carrier).await;
        let project = create(&here, owner, "Atlas").await;
        post(&here, owner, &project, "post", "a").await;
        let asked = Arc::new(AtomicUsize::new(0));
        let devices = Leaves {
            guest,
            owner,
            project: project.id,
            of,
            asked: asked.clone(),
        };
        let _door = banda_kernel::devices::router(there.clone(), devices, "test");

        let went = move_to(&here, by, project.id, b.path(), false).await;
        let all = there.projects().await;
        assert!(asked.load(Ordering::SeqCst) > 0, "the door was asked");
        match lands {
            Ok(trusted) => {
                assert_eq!(went.unwrap()["trusted"], json!(trusted), "{of:?}");
                assert_eq!(all[0].trusted, trusted, "{of:?}");
            }
            Err(why) => {
                let refused = went.unwrap_err().message;
                assert!(refused.contains(why), "{of:?}: {refused}");
                assert!(all.is_empty(), "nothing of it landed: {of:?}");
                assert!(!b.path().join("Atlas").exists());
                let waits = walkdir(&b.path().join(".data/moves"));
                assert!(!waits.iter().any(|path| path.is_file()), "nor its file");
                if why == gone {
                    let keep = json!({ "project": project.id, "epoch": 1 });
                    projects(&here, owner, "keep_here", keep).await.unwrap();
                }
                post(&here, owner, &project, "post", "b").await;
            }
        }
    }
}

/// A file one of whose modules cannot write that it was restored does not
/// land, so nothing it carried goes on by itself (#4767).
#[tokio::test]
async fn a_file_does_not_land_where_a_module_cannot_say_it_was_restored() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let here = open_posts(a.path(), owner, &Posts::default()).await;
    let project = create(&here, owner, "Work").await;
    post(&here, owner, &project, "post", "a").await;
    let file = a.path().join("work.banda");
    let made = std::fs::File::create(&file).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    here.pack(project.id, whose, made).await.unwrap();

    let shy = Posts {
        shy: true,
        ..Posts::default()
    };
    let there = open_posts(b.path(), owner, &shy).await;
    let (folder, opening) = (b.path().join("Work"), Opening::Phrase(RIGHT.to_owned()));
    let landed = land(&there, &file, &folder, opening, Participant::Person(owner));
    let refused = landed.await.map(|_| ()).unwrap_err();
    assert!(refused.message.contains("says nothing"), "{refused:?}");
    let gone = there.project(project.id).await.map(|_| ()).unwrap_err();
    assert_eq!(gone.code, Code::NotFound, "nothing of it stays");
}

/// Where a move's road gives out, as [`Carrier`] carries it.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Cut {
    /// Nowhere: it lands.
    Not,
    /// Its pieces came, and it never arrived.
    BeforeArrive,
    /// It arrived, and the answer was lost.
    AfterArrive,
    /// The target answers nothing at all, once asked to land it.
    Silent,
    /// It arrived, and the target answers nothing since.
    Gone,
    /// The road is slow: it goes on once this is another.
    Held,
    /// The target is of the network no more.
    Left,
}

/// Carries a move to the kernel `there` as the engine does on its road:
/// the file in pieces, then its arrival, each as a guest of the Project
/// alone; and asks it there whether it landed, so too.
pub(super) struct Carrier {
    pub(super) there: Arc<Kernel>,
    pub(super) by: Participant,
    pub(super) of: GuestFor,
    /// The device its session came in as, at the door of `there`.
    pub(super) device: Option<DeviceId>,
    pub(super) cut: Arc<Mutex<Cut>>,
}

impl Carrier {
    /// Who its session there acts as, as it was let in.
    fn guest(&self, project: ProjectId) -> Caller {
        let guest = Caller::from(self.by).as_guest(project, self.of);
        match self.device {
            Some(device) => guest.on(device),
            None => guest,
        }
    }
}

#[async_trait::async_trait]
impl banda_kernel::Mover for Carrier {
    fn until_left(&self, _: &Value) -> futures::future::BoxFuture<'static, Refusal> {
        match *self.cut.lock().unwrap() {
            Cut::Left => Box::pin(std::future::ready(Refusal::conflict("there left"))),
            _ => Box::pin(std::future::pending()),
        }
    }

    async fn carry(
        &self,
        _: &Value,
        id: &str,
        file: &Path,
        arrive: Value,
        _: futures::future::BoxFuture<'static, Refusal>,
    ) -> Result<bool, (Refusal, bool)> {
        use base64::Engine as _;
        eventually(|| async { *self.cut.lock().unwrap() != Cut::Held }).await;
        let cut = *self.cut.lock().unwrap();
        if cut == Cut::Silent {
            return Err((Refusal::conflict("the road is cut"), true));
        }
        let project: ProjectId = serde_json::from_value(arrive["project"].clone()).unwrap();
        let guest = self.guest(project);
        let bytes = std::fs::read(file).unwrap();
        for (n, piece) in bytes.chunks(4096).enumerate() {
            let data = base64::engine::general_purpose::STANDARD.encode(piece);
            let piece = json!({ "project": project, "move": id, "at": n * 4096, "data": data });
            let command = Some(CommandId::new());
            let took = self
                .there
                .call(guest.clone(), "projects.take_piece", None, command, piece);
            took.await.map_err(|refused| (refused, false))?;
        }
        if cut == Cut::BeforeArrive {
            return Err((
                Refusal::conflict("the road was cut before it arrived"),
                false,
            ));
        }
        let command = Some(CommandId::new());
        let landed = (self
            .there
            .call(guest, "projects.arrive", None, command, arrive))
        .await
        .map_err(|refused| (refused, true))?;
        match cut {
            Cut::AfterArrive | Cut::Gone => {
                Err((Refusal::conflict("the road was cut as it arrived"), true))
            }
            _ => Ok(landed["trusted"] == true),
        }
    }

    async fn ask(&self, _: &Value, method: &str, params: Value) -> Result<Value, Refusal> {
        if matches!(*self.cut.lock().unwrap(), Cut::Silent | Cut::Gone) {
            return Err(Refusal::conflict("no answer"));
        }
        let project: ProjectId = serde_json::from_value(params["project"].clone()).unwrap();
        let guest = self.guest(project);
        self.there.call(guest, method, None, None, params).await
    }
}

/// Opens the machine at `here` that moves its Projects to `there`, its
/// road cut as `cut` says.
async fn open_mover(
    here: &Path,
    owner: PersonId,
    notes: &Notes,
    there: Arc<Kernel>,
    cut: Arc<Mutex<Cut>>,
) -> Arc<Kernel> {
    let carrier = Carrier {
        there,
        by: Participant::Person(owner),
        of: GuestFor::Project,
        device: None,
        cut,
    };
    open_carrying(here, owner, notes.clone(), carrier).await
}

/// Opens the machine at `here` with `module`, its moves carried by `carrier`.
pub(super) async fn open_carrying(
    here: &Path,
    owner: PersonId,
    module: impl Module,
    carrier: Carrier,
) -> Arc<Kernel> {
    Kernel::builder(here, here.join(".data"), owner)
        .module(module)
        .sealer(Phrased(host_of(here)))
        .mover(carrier)
        .open()
        .await
        .unwrap()
}

/// `projects.move_to` of `project` to the machine at `there`, as `by`,
/// once no effect of it runs; a check alone where `check`.
async fn move_to(
    kernel: &Kernel,
    by: impl Into<Caller>,
    project: ProjectId,
    there: &Path,
    check: bool,
) -> Result<Value, Refusal> {
    let ask = json!({
        "project": project, "to": host_of(there), "name": "there", "seal": "machine-key",
        "door": { "machine": "there" }, "folder": there.join("Atlas"), "check": check,
    });
    moved(kernel, by, ask).await
}

/// `projects.move_to` asked `ask`, as `by`, once no effect of its Project
/// runs.
pub(super) async fn moved(
    kernel: &Kernel,
    by: impl Into<Caller>,
    ask: Value,
) -> Result<Value, Refusal> {
    let by = by.into();
    for _ in 0..500 {
        let command = Some(CommandId::new());
        match kernel
            .call(by.clone(), "projects.move_to", None, command, ask.clone())
            .await
        {
            Err(refused) if refused.message.contains("runs now") => {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            moved => return moved,
        }
    }
    panic!("an effect of the Project never ended");
}

/// A Project moves by `projects.move_to`: a check says what stays and how
/// it lands and moves nothing, and the move carries it whole to the
/// machine it names, which writes to it there while this one reads it
/// fenced; its file is left on neither (ADR 0184, decision 7; #3064).
#[tokio::test]
async fn a_project_moves_to_another_machine_by_its_method() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (notes, person) = (Notes::default(), Participant::Person(owner));
    let there = open(b.path(), owner, &notes).await;
    let cut = Arc::new(Mutex::new(Cut::Not));
    let here = open_mover(a.path(), owner, &notes, there.clone(), cut).await;
    let project = create(&here, owner, "Atlas").await;
    add(&here, person, &project, "first").await.unwrap();
    let trust = json!({ "project": project.id, "trusted": true });
    projects(&here, owner, "trust", trust).await.unwrap();

    let none = move_to(&there, person, project.id, a.path(), false).await;
    assert!(none.unwrap_err().message.contains("moves no Project"));
    let checked = move_to(&here, person, project.id, b.path(), true)
        .await
        .unwrap();
    assert_eq!(checked["held"], json!([]));
    assert_eq!(checked["trusted"], json!(true), "a Person's move");
    assert_eq!(checked["epoch"], Value::Null, "a check moves nothing");
    let folder = checked["left_out"][0].clone();
    assert_eq!(folder["why"], json!("folder"), "no Copier bundles it here");
    let agent = Caller::agent(AgentId::new(), project.id);
    let by_agent = move_to(&here, agent, project.id, b.path(), true).await;
    assert_eq!(
        by_agent.unwrap()["trusted"],
        json!(false),
        "never an Agent's"
    );
    add(&here, person, &project, "second").await.unwrap();

    let moved = move_to(&here, person, project.id, b.path(), false)
        .await
        .unwrap();
    assert_eq!(moved["left_out"], json!([folder]), "said as it moved too");
    assert_eq!(moved["epoch"], json!(1));
    assert_eq!(moved["trusted"], json!(true), "as it was said there");
    let late = add(&here, person, &project, "late").await.unwrap_err();
    assert!(late.message.contains("moved to there"), "{late:?}");
    let landed = there.projects().await.remove(0);
    assert_eq!(landed.id, project.id);
    assert!(landed.trusted, "trusted there as here, by a Person's move");
    add(&there, person, &landed, "third").await.unwrap();
    let all = json!(["first", "second", "third"]);
    assert_eq!(notes_of(&there, person, project.id).await, all);
    // Made apart where it goes from, and waiting in `moves` where it comes.
    for moves in [
        a.path().join(".data/moves-out"),
        b.path().join(".data/moves"),
    ] {
        let left = walkdir(&moves);
        let files: Vec<_> = left.into_iter().filter(|path| path.is_file()).collect();
        assert_eq!(files, Vec::<PathBuf>::new(), "no move's file is left");
    }
}

/// A move cut before it arrived is taken back, and the Project is written
/// to here again; one whose answer was lost as it arrived is a move; one
/// the target says nothing of stays fenced, and the next move asks it
/// first and carries it again (ADR 0184, decision 7).
#[tokio::test]
async fn a_move_cut_short_is_taken_back_or_stays_fenced_till_its_target_answers() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (notes, person) = (Notes::default(), Participant::Person(owner));
    let there = open(b.path(), owner, &notes).await;
    let cut = Arc::new(Mutex::new(Cut::BeforeArrive));
    let here = open_mover(a.path(), owner, &notes, there.clone(), cut.clone()).await;
    let project = create(&here, owner, "Atlas").await;
    add(&here, person, &project, "first").await.unwrap();

    // A file never made here was carried nowhere: the fence is lifted,
    // and nothing is asked there.
    let unmade = json!({
        "project": project.id, "to": host_of(b.path()), "name": "there", "seal": "no-key",
        "door": { "machine": "there" }, "folder": b.path().join("Atlas"),
    });
    let unmade = moved(&here, person, unmade).await.unwrap_err();
    assert!(
        unmade.message.contains("no machine's seal key"),
        "{unmade:?}"
    );
    add(&here, person, &project, "not fenced").await.unwrap();

    // To a machine that left the network: no fence is put up, so the epochs
    // below do not count it.
    *cut.lock().unwrap() = Cut::Left;
    let refused = move_to(&here, person, project.id, b.path(), false).await;
    assert_eq!(refused.unwrap_err().message, "there left");
    *cut.lock().unwrap() = Cut::BeforeArrive;

    let refused = move_to(&here, person, project.id, b.path(), false).await;
    let refused = refused.unwrap_err();
    assert!(
        refused.message.contains("it is here as it was"),
        "{refused:?}"
    );
    add(&here, person, &project, "second").await.unwrap();
    assert!(there.projects().await.is_empty());

    *cut.lock().unwrap() = Cut::Silent;
    let silent = move_to(&here, person, project.id, b.path(), false).await;
    let silent = silent.unwrap_err();
    assert!(silent.message.contains("stays fenced here"), "{silent:?}");
    assert!(
        silent.message.contains("it said: no answer"),
        "why: {silent:?}"
    );
    let fenced = add(&here, person, &project, "late").await.unwrap_err();
    assert!(fenced.message.contains("moved to there"), "{fenced:?}");

    // Asked again once that machine left: it answers that it has none, so the
    // Project is taken back, and that is said.
    *cut.lock().unwrap() = Cut::Left;
    let refused = move_to(&here, person, project.id, b.path(), false).await;
    let refused = refused.unwrap_err();
    assert_eq!(
        refused.message,
        "The Project did not leave for there (there left): it is here as it was."
    );
    add(&here, person, &project, "third").await.unwrap();
    *cut.lock().unwrap() = Cut::Silent;
    let silent = move_to(&here, person, project.id, b.path(), false).await;
    silent.unwrap_err();

    *cut.lock().unwrap() = Cut::AfterArrive;
    let moved = move_to(&here, person, project.id, b.path(), false)
        .await
        .unwrap();
    assert_eq!(moved["epoch"], json!(9), "taken back at 8, unheard at 7");
    assert_eq!(moved["trusted"], json!(false), "its answer was lost");
    let all = json!(["first", "not fenced", "second", "third"]);
    assert_eq!(notes_of(&there, person, project.id).await, all);
    *cut.lock().unwrap() = Cut::Not;
    let again = move_to(&here, person, project.id, b.path(), false)
        .await
        .unwrap();
    assert_eq!(
        again["epoch"],
        json!(9),
        "it landed there: asked, not carried"
    );
    assert_eq!(again["trusted"], json!(false), "nor heard now");
}

/// A Project moved to a machine that never answers is kept here by its
/// Person, an admin, and by no Agent, once a check said what follows. What
/// arrived there goes on apart, and neither is lost as the two meet: there
/// it is kept by the same method (#3578).
#[tokio::test]
async fn a_person_keeps_here_a_project_whose_other_machine_never_answers() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (notes, person) = (Notes::default(), Participant::Person(owner));
    let there = open(b.path(), owner, &notes).await;
    let (cut, guest) = (Arc::new(Mutex::new(Cut::Gone)), DeviceId::new());
    let carrier = Carrier {
        there: there.clone(),
        by: person,
        of: GuestFor::Project,
        device: Some(guest),
        cut: cut.clone(),
    };
    let here = open_carrying(a.path(), owner, notes.clone(), carrier).await;
    let project = create(&here, owner, "Atlas").await;
    let _door = Leaves::let_in(&there, (guest, owner), project.id, GuestFor::Project);
    add(&here, person, &project, "first").await.unwrap();
    let keep = async |kernel: &Kernel, by: Caller, with: Value| {
        let mut ask = json!({ "project": project.id });
        (ask.as_object_mut().unwrap()).extend(with.as_object().unwrap().clone());
        let command = Some(CommandId::new());
        (kernel.call(by, "projects.keep_here", None, command, ask)).await
    };

    let never = keep(&here, person.into(), json!({})).await.unwrap_err();
    assert!(
        never.message.contains("on this machine already"),
        "{never:?}"
    );
    let unheard = move_to(&here, person, project.id, b.path(), false).await;
    let unheard = unheard.unwrap_err();
    assert!(
        unheard.message.contains("by projects.keep_here"),
        "the way out is named: {unheard:?}"
    );

    // A check says where it went and what follows, and lifts nothing.
    let check = json!({ "check": true });
    let said = keep(&here, person.into(), check.clone()).await.unwrap();
    assert_eq!(said["to"], json!(host_of(b.path())));
    assert_eq!(
        (&said["name"], &said["epoch"]),
        (&json!("there"), &json!(1))
    );
    assert!(said["at"].as_i64().unwrap() > 0);
    let follows = said["follows"].as_str().unwrap();
    assert!(
        follows.starts_with("If it arrived on there, it goes on there apart"),
        "{follows}"
    );
    // No Agent does, where its Project is trusted too.
    let agent = || Caller::agent(AgentId::new(), project.id);
    for (trusted, words) in [
        (false, "Only the owner or an admin of this machine"),
        (true, "Only a Person who is an admin of this machine"),
    ] {
        let trust = json!({ "project": project.id, "trusted": trusted });
        projects(&here, owner, "trust", trust).await.unwrap();
        let refused = keep(&here, agent(), json!({})).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden);
        assert!(refused.message.starts_with(words), "{refused:?}");
    }
    let stranger = Participant::Person(PersonId::new());
    let refused = keep(&here, stranger.into(), json!({})).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    let other = keep(&here, person.into(), json!({ "epoch": 7 })).await;
    assert_eq!(other.unwrap_err().code, Code::Conflict, "not that move");
    let unsaid = keep(&here, person.into(), json!({})).await;
    assert_eq!(unsaid.unwrap_err().code, Code::Invalid, "no epoch said");
    let fenced = add(&here, person, &project, "late").await.unwrap_err();
    assert!(fenced.message.contains("moved to there"), "{fenced:?}");

    let kept = keep(&here, person.into(), json!({ "epoch": 1 }));
    assert_eq!(kept.await.unwrap(), said);
    add(&here, person, &project, "here alone").await.unwrap();
    let again = keep(&here, person.into(), json!({ "epoch": 1 }));
    assert_eq!(again.await.unwrap(), said, "its answer was lost");

    // It had arrived, and the machine is back: moved there again, the two
    // meet as changed apart. This one stays as it is, and that one is kept
    // there by its Person.
    add(&there, person, &project, "there alone").await.unwrap();
    *cut.lock().unwrap() = Cut::Not;
    let again = json!({
        "project": project.id, "to": host_of(b.path()), "name": "there", "seal": "machine-key",
        "door": { "machine": "there" }, "folder": b.path().join("Again"),
    });
    let met = moved(&here, person, again).await.unwrap_err();
    assert!(met.message.contains("it is here as it was"), "{met:?}");
    add(&here, person, &project, "on").await.unwrap();
    let doubled = add(&there, person, &project, "late").await.unwrap_err();
    assert!(doubled.message.contains("keep one copy"), "{doubled:?}");
    let said = keep(&there, person.into(), check).await.unwrap();
    let follows = said["follows"].as_str().unwrap();
    assert!(follows.starts_with("The one on another machine goes on there apart"));
    let epoch = json!({ "epoch": said["epoch"] });
    keep(&there, person.into(), epoch).await.unwrap();
    add(&there, person, &project, "kept").await.unwrap();
    let ours = json!(["first", "here alone", "on"]);
    assert_eq!(notes_of(&here, person, project.id).await, ours);
    let theirs = json!(["first", "there alone", "kept"]);
    assert_eq!(notes_of(&there, person, project.id).await, theirs);

    // A move under way is not cut from under itself, nor holds back
    // another's.
    let away = hand_on(&here, project.id, "elsewhere", "devbox", person).await;
    let other = create(&here, owner, "Borea").await;
    *cut.lock().unwrap() = Cut::Held;
    let carried = move_to(&here, person, other.id, b.path(), false);
    let asked = async {
        eventually(|| async { add(&here, person, &other, "waits").await.is_err() }).await;
        let ask = json!({ "project": other.id, "epoch": 1 });
        let busy = keep(&here, person.into(), ask).await;
        let free = keep(&here, person.into(), json!({ "epoch": away })).await;
        assert_eq!(free.unwrap()["epoch"], json!(away));
        *cut.lock().unwrap() = Cut::Silent;
        busy
    };
    let (carried, busy) = tokio::join!(carried, asked);
    assert_eq!(busy.unwrap_err().code, Code::Busy);
    let carried = carried.unwrap_err();
    assert!(carried.message.contains("stays fenced here"), "{carried:?}");
}

/// `projects.take_piece`, `projects.arrive` and `projects.landed` are the
/// only methods of the kernel's a guest reaches, for its own Project alone,
/// and a member reaches neither of the first two; `landed` answers one
/// boolean; a file of another Project than its guest's is not landed.
#[tokio::test]
async fn a_guest_reaches_a_move_of_its_own_project_alone() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (notes, person) = (Notes::default(), Participant::Person(owner));
    let here = open(a.path(), owner, &notes).await;
    let there = open(b.path(), owner, &notes).await;
    let project = create(&here, owner, "Atlas").await;
    let other = ProjectId::new();
    let guest = Caller::from(person).as_guest(other, GuestFor::Project);
    let id = Uuid::new_v4().to_string();
    let piece = |project: ProjectId| json!({ "project": project, "move": id, "at": 0, "data": "" });
    let call = |by: Caller, method: &'static str, params: Value| {
        there.call(by, method, None, Some(CommandId::new()), params)
    };

    let member = call(person.into(), "projects.take_piece", piece(other)).await;
    assert_eq!(member.unwrap_err().code, Code::Forbidden, "a member's");
    let elsewhere = call(guest.clone(), "projects.take_piece", piece(project.id)).await;
    assert_eq!(
        elsewhere.unwrap_err().code,
        Code::Forbidden,
        "another Project"
    );
    let listed = call(guest.clone(), "projects.list", Value::Null).await;
    assert_eq!(listed.unwrap_err().code, Code::Forbidden, "no other method");
    let landed = |project: ProjectId| json!({ "project": project, "epoch": 1 });
    let asked = there.call(
        guest.clone(),
        "projects.landed",
        None,
        None,
        landed(project.id),
    );
    assert_eq!(
        asked.await.unwrap_err().code,
        Code::Forbidden,
        "another Project's"
    );
    let asked = there.call(guest.clone(), "projects.landed", None, None, landed(other));
    assert_eq!(
        asked.await.unwrap(),
        json!(false),
        "one boolean, and nothing else"
    );
    // A machine of the network, come to bring what its Projects deliver,
    // moves none here; nor does one expected to bring a Task into it
    // (#3596), though it reaches that Task's move.
    for of in [GuestFor::Network, GuestFor::Module] {
        let by = Caller::from(person).as_guest(other, of);
        let asked = there.call(by.clone(), "projects.landed", None, None, landed(other));
        assert_eq!(asked.await.unwrap_err().code, Code::Forbidden, "{of:?}");
        let took = call(by, "projects.take_piece", piece(other)).await;
        let refused = took.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{of:?}");
        let said = refused.message.contains("moves: true");
        assert_eq!(said, of == GuestFor::Module, "{refused:?}");
    }

    // The file of `project`, carried as `other`'s, is refused and goes.
    hand_on(&here, project.id, &host_of(b.path()), "there", person).await;
    let file = a.path().join("atlas.banda");
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    let made = std::fs::File::create(&file).unwrap();
    here.pack(project.id, sealed, made).await.unwrap();
    let bytes = std::fs::read(&file).unwrap();
    let data = {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    };
    let piece = json!({ "project": other, "move": id, "at": 0, "data": data });
    call(guest.clone(), "projects.take_piece", piece)
        .await
        .unwrap();
    let sha256 = {
        use sha2::Digest as _;
        let hash = sha2::Sha256::digest(&bytes);
        hash.iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    };
    let folder = b.path().join("Atlas");
    let arrive = json!({
        "project": other, "move": id, "sha256": sha256, "folder": folder, "trusted": false,
    });
    let refused = call(guest.clone(), "projects.arrive", arrive.clone()).await;
    let refused = refused.unwrap_err();
    assert!(refused.message.contains("another Project"), "{refused:?}");
    assert!(there.projects().await.is_empty() && !folder.exists());
    let gone = call(guest, "projects.arrive", arrive).await.unwrap_err();
    assert_eq!(gone.code, Code::NotFound, "its file went: {gone:?}");
}

/// Every path beneath `root`.
fn walkdir(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(walkdir(&path));
        }
        found.push(path);
    }
    found
}
