//! A Project's file that is refused leaves the Project it met here as it was.

use super::backup_move::{
    Carrier, Cut, Leaves, hand_on, handed_on, move_by_file, moved, open_carrying,
};
use super::*;

/// The handing facts in the log of `project` of the machine at `root`, each
/// by its kind and what it says.
fn handing(root: &Path, project: &ProjectSummary) -> Vec<(String, String)> {
    let log = sqlite(&root.join(".data"), project);
    let mut read = log
        .prepare("SELECT kind, payload FROM kernel_events WHERE kind LIKE 'project.%' ORDER BY seq")
        .unwrap();
    let rows = read.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    rows.unwrap().collect::<Result<_, _>>().unwrap()
}

/// Writes into the log of `project` at `root` that it was taken back there at
/// `epoch`, as one who makes a file of it by hand may.
fn says_epoch(root: &Path, project: &ProjectSummary, epoch: &str) {
    let said = format!("{{\"epoch\":{epoch}}}");
    says(root, project, "project.taken_back", said);
}

/// Writes `said` into the log of `project` at `root`, as its next handing
/// event, of `kind`.
fn says(root: &Path, project: &ProjectSummary, kind: &str, said: String) {
    let wrote = sqlite(&root.join(".data"), project).execute(
        "INSERT INTO kernel_events (id, module, kind, version, author_kind, author_id, at, payload)
         SELECT ?1, module, ?2, version, author_kind, author_id, at, ?3
         FROM kernel_events WHERE kind LIKE 'project.%' ORDER BY seq DESC LIMIT 1",
        [Uuid::now_v7().to_string(), kind.to_owned(), said],
    );
    assert_eq!(wrote.unwrap(), 1);
}

/// A Person's backup of `project`, made on `kernel` at `file`: the epoch it
/// says.
async fn backed_up(kernel: &Kernel, project: &ProjectSummary, by: PersonId, file: &Path) -> u64 {
    let made = std::fs::File::create(file).unwrap();
    let whose = banda_kernel::SealedFor::Person(by);
    let held = kernel.pack(project.id, whose, made).await.unwrap();
    held.projects[0].epoch
}

/// Two machines with one Project, which went from `a` to `b` and was kept on
/// `a` too, so each goes on apart. That of `b` carries its moves to `a` by
/// its door, there with it, as one come in for `of`.
async fn apart(
    (a, b): (&Path, &Path),
    owner: PersonId,
    of: GuestFor,
) -> (Arc<Kernel>, Arc<Kernel>, ProjectSummary, impl Sized) {
    let (by, notes) = (Participant::Person(owner), Notes::default());
    let (here, guest) = (open(a, owner, &notes).await, DeviceId::new());
    let carrier = Carrier {
        there: here.clone(),
        by,
        of,
        device: Some(guest),
        cut: Arc::new(Mutex::new(Cut::Not)),
    };
    let there = open_carrying(b, owner, notes, carrier).await;
    let project = create(&here, owner, "Atlas").await;
    let door = Leaves::let_in(&here, (guest, owner), project.id, of);
    add(&here, by, &project, "first").await.unwrap();
    let (file, folder) = (a.join("1.banda"), b.join("Atlas"));
    let went = move_by_file((&here, &there), project.id, b, (&file, &folder), by);
    went.await.unwrap();
    here.take_back(project.id, 1, by).await.unwrap();
    add(&here, by, &project, "here alone").await.unwrap();
    add(&there, by, &project, "there alone").await.unwrap();
    (here, there, project, door)
}

/// Why `project` does not move from `there` to the machine at `a`, into a
/// folder of its own there; none where it does.
async fn moves_back(
    there: &Kernel,
    by: Participant,
    project: &ProjectSummary,
    a: &Path,
) -> Option<Refusal> {
    let ask = json!({
        "project": project.id, "to": host_of(a), "name": "here", "seal": "machine-key",
        "door": {}, "folder": a.join("Restored"),
    });
    moved(there, by, ask).await.err()
}

/// Who made a Person's file is not known here, nor who made that of a move
/// from outside the network. Where such a file met a Project here that
/// changed apart from it, it is refused and writes nothing here, whatever it
/// says of itself: the Project is written, kept, backed up and handed on as
/// before.
#[tokio::test]
async fn a_refused_file_leaves_the_project_here_as_it_was() {
    let owner = PersonId::new();
    let by = Participant::Person(owner);
    // The last epoch there is, and those no engine writes.
    let epochs = [
        None,
        Some("9007199254740991"),
        Some("9007199254740992"),
        Some("9223372036854775807"),
        Some("18446744073709551615"),
        Some("-1"),
        Some("\"9\""),
        Some("null"),
        Some("garbage"),
    ];
    let ways = [
        (
            true,
            "Nothing changed here. Restore the backup as a new Project",
        ),
        (false, "Each stays on its own machine, as it was"),
    ];
    let cases = (epochs.into_iter()).flat_map(|epoch| ways.map(|way| (epoch, way)));
    for (epoch, (restored, why)) in cases {
        // One with none left stays there, and asks nothing here.
        let why = match (epoch, restored) {
            (Some("9007199254740991"), false) => "it stays here",
            _ => why,
        };
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let of = GuestFor::ProjectFromOutside;
        let (here, there, project, _door) = apart((a.path(), b.path()), owner, of).await;
        if let Some(epoch) = epoch {
            says_epoch(b.path(), &project, epoch);
        }
        let was = handing(a.path(), &project);
        let refused = match restored {
            true => {
                let file = b.path().join("backup.banda");
                backed_up(&there, &project, owner, &file).await;
                let restore = json!({
                    "from": file, "phrase": RIGHT, "folder": a.path().join("Restored"),
                });
                projects(&here, owner, "restore", restore).await.err()
            }
            false => moves_back(&there, by, &project, a.path()).await,
        };
        let refused = refused.expect("it is refused").message;
        let case = format!("restored: {restored}, epoch: {epoch:?}, {refused}");
        assert!(refused.contains(why), "{case}");
        assert_eq!(handing(a.path(), &project), was, "{case}");
        assert!(!a.path().join("Restored").exists(), "{case}");
        // Each goes on, the one it is a file of too.
        add(&there, by, &project, "on").await.unwrap();
        add(&here, by, &project, "on").await.unwrap();
        let ours = json!(["first", "here alone", "on"]);
        assert_eq!(notes_of(&here, by, project.id).await, ours, "{case}");
        let after = a.path().join("after.banda");
        assert_eq!(backed_up(&here, &project, owner, &after).await, 2, "{case}");
        assert_eq!(hand_on(&here, project.id, "k", "m", by).await, 3, "{case}");
    }
}

/// A Person is asked for a copy at once where only one can land: of a Project
/// that moved on from here and one that changed apart from it, whatever
/// their epochs say. One that comes after the move from here takes its place.
#[tokio::test]
async fn a_file_opened_says_a_copy_is_asked_for_where_both_moved_on_apart() {
    let owner = PersonId::new();
    let by = Participant::Person(owner);
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let of = GuestFor::ProjectFromOutside;
    let (here, there, project, _door) = apart((a.path(), b.path()), owner, of).await;
    let opened = async |file: &Path| {
        let ask = json!({ "from": file, "phrase": RIGHT });
        projects(&here, owner, "peek", ask).await.unwrap()["here"].clone()
    };
    // Each at its third epoch, by moves of its own.
    assert_eq!(hand_on(&there, project.id, "x", "x", by).await, 2);
    there.take_back(project.id, 2, by).await.unwrap();
    assert_eq!(hand_on(&here, project.id, "k", "m", by).await, 3);
    let file = b.path().join("apart.banda");
    assert_eq!(backed_up(&there, &project, owner, &file).await, 3);
    assert_eq!(opened(&file).await, json!(true));
    let placed = std::fs::read_dir(a.path().join(".data/projects")).unwrap();
    assert_eq!(placed.count(), 1, "what it read of the file is gone");
    let restore = |folder: &str, copy: bool| json!({ "from": file, "phrase": RIGHT, "folder": a.path().join(folder), "copy": copy });
    let refused = projects(&here, owner, "restore", restore("Restored", false)).await;
    let refused = refused.unwrap_err().message;
    assert!(
        refused.contains("as a new Project to keep both"),
        "{refused}"
    );
    // Where this machine cannot write it aside to read, nobody is told that
    // the Project is not here.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let data = a.path().join(".data/projects");
        let may = |mode| std::fs::set_permissions(&data, PermissionsExt::from_mode(mode)).unwrap();
        may(0o500);
        let ask = json!({ "from": file, "phrase": RIGHT });
        let peeked = projects(&here, owner, "peek", ask).await;
        may(0o700);
        assert_eq!(peeked.unwrap_err().code, Code::Internal);
        assert_eq!(opened(&file).await, json!(true));
    }
    // One whose log Banda does not read is refused as it lands, in words.
    let odd = b.path().join("odd.banda");
    let view = "CREATE VIEW kernel_odd AS SELECT 1 AS seq";
    sqlite(&b.path().join(".data"), &project)
        .execute(view, [])
        .unwrap();
    backed_up(&there, &project, owner, &odd).await;
    assert_eq!(opened(&odd).await, json!(false));
    let ask = json!({ "from": odd, "phrase": RIGHT, "folder": a.path().join("Odd") });
    let refused = projects(&here, owner, "restore", ask).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
    // So is one a newer Banda wrote.
    let newer = "INSERT INTO kernel_migrations (ledger, step, at) VALUES ('kernel', 999, 1)";
    let log = sqlite(&b.path().join(".data"), &project);
    log.execute("DROP VIEW kernel_odd", []).unwrap();
    log.execute(newer, []).unwrap();
    drop(log);
    let odd = b.path().join("newer.banda");
    backed_up(&there, &project, owner, &odd).await;
    assert_eq!(opened(&odd).await, json!(false));
    let ask = json!({ "from": odd, "phrase": RIGHT, "folder": a.path().join("Newer") });
    let refused = projects(&here, owner, "restore", ask).await.unwrap_err();
    assert!(refused.message.contains("a newer Banda"), "{refused:?}");
    let copy = projects(&here, owner, "restore", restore("Copy", true)).await;
    let copy: ProjectSummary = serde_json::from_value(copy.unwrap()).unwrap();
    let theirs = json!(["first", "there alone"]);
    assert_eq!(notes_of(&here, by, copy.id).await, theirs);
    let ours = json!(["first", "here alone"]);
    assert_eq!(notes_of(&here, by, project.id).await, ours, "both are here");

    let project = create(&here, owner, "Went").await;
    add(&here, by, &project, "first").await.unwrap();
    let (file, folder) = (a.path().join("went.banda"), b.path().join("Went"));
    let went = move_by_file((&here, &there), project.id, b.path(), (&file, &folder), by);
    went.await.unwrap();
    let file = b.path().join("after.banda");
    assert_eq!(backed_up(&there, &project, owner, &file).await, 1);
    assert_eq!(opened(&file).await, json!(false));
}

/// A Project is handed on and taken back at the highest epochs too, and one
/// that has none left for both stays here, at work. A log an engine from
/// before wrote an epoch into that is none goes on from its last sound one,
/// again after a restart, its fence lifted as any other.
#[tokio::test]
async fn a_project_goes_on_at_the_last_epochs_and_past_one_that_is_none() {
    const LAST: u64 = (1 << 53) - 1;
    let owner = PersonId::new();
    let by = Participant::Person(owner);
    let (a, notes) = (tempfile::tempdir().unwrap(), Notes::default());
    let here = open(a.path(), owner, &notes).await;
    let project = create(&here, owner, "Atlas").await;
    add(&here, by, &project, "first").await.unwrap();
    assert_eq!(hand_on(&here, project.id, "k", "m", by).await, 1);
    here.take_back(project.id, 1, by).await.unwrap();

    says_epoch(a.path(), &project, &(LAST - 2).to_string());
    assert_eq!(hand_on(&here, project.id, "k", "m", by).await, LAST - 1);
    here.take_back(project.id, LAST - 1, by).await.unwrap();
    let file = a.path().join("last.banda");
    assert_eq!(backed_up(&here, &project, owner, &file).await, LAST);
    add(&here, by, &project, "at the last").await.unwrap();
    let none = handed_on(&here, project.id, ("k", "m"), by)
        .await
        .unwrap_err();
    assert!(none.message.contains("it stays here"), "{none:?}");
    add(&here, by, &project, "still").await.unwrap();

    // Doubled as an engine before this one did, at an epoch that is none.
    let project = create(&here, owner, "Doubled").await;
    add(&here, by, &project, "first").await.unwrap();
    assert_eq!(hand_on(&here, project.id, "k", "m", by).await, 1);
    let said = r#"{"to":"k","name":"m","epoch":18446744073709551615}"#;
    says(a.path(), &project, "project.doubled", said.to_owned());
    drop(here);
    let here = open(a.path(), owner, &notes).await;
    let fenced = add(&here, by, &project, "late").await.unwrap_err();
    assert!(fenced.message.contains("keep one copy"), "{fenced:?}");
    let keep = |ask: Value| projects(&here, owner, "keep_here", ask);
    let said = keep(json!({ "project": project.id, "check": true }))
        .await
        .unwrap();
    assert_eq!(said["epoch"], json!(2), "one more than its last sound one");
    let at = json!({ "project": project.id, "epoch": 2 });
    keep(at.clone()).await.unwrap();
    // Its answer lost, it is asked again.
    keep(at).await.unwrap();
    add(&here, by, &project, "kept").await.unwrap();
    drop(here);
    let here = open(a.path(), owner, &notes).await;
    add(&here, by, &project, "again").await.unwrap();
    assert_eq!(hand_on(&here, project.id, "k", "m", by).await, 5);
    here.take_back(project.id, 5, by).await.unwrap();
    add(&here, by, &project, "back").await.unwrap();
    // Its backup brings it back whole, and goes on from there.
    let file = a.path().join("doubled.banda");
    let epoch = backed_up(&here, &project, owner, &file).await;
    let restore = json!({
        "from": file, "phrase": RIGHT, "folder": a.path().join("Copy"), "copy": true,
    });
    let copy = projects(&here, owner, "restore", restore).await.unwrap();
    let copy: ProjectSummary = serde_json::from_value(copy).unwrap();
    let all = json!(["first", "kept", "again", "back"]);
    assert_eq!(notes_of(&here, by, copy.id).await, all);
    add(&here, by, &copy, "on").await.unwrap();
    assert_eq!(hand_on(&here, copy.id, "k", "m", by).await, epoch + 1);
}

/// Both copies are the owner's own where the file comes from a machine of the
/// network: the one here stops till one is kept (#3064). It says the machine
/// by the key that proved itself at the door, not by the file's own word.
#[tokio::test]
async fn a_file_from_the_network_says_whose_it_is_by_the_key_its_machine_proved() {
    use base64::Engine as _;
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, of) = (PersonId::new(), GuestFor::Project);
    let by = Participant::Person(owner);
    let (here, there, project, _door) = apart((a.path(), b.path()), owner, of).await;
    let refused = moves_back(&there, by, &project, a.path()).await;
    let refused = refused.expect("it is refused").message;
    assert!(refused.contains("keep one copy"), "{refused}");
    let (kind, said) = handing(a.path(), &project).pop().unwrap();
    assert_eq!(kind, "project.doubled");
    let said: Value = serde_json::from_str(&said).unwrap();
    let key = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([0; 32]);
    assert_eq!((&said["to"], &said["epoch"]), (&json!(key), &json!(2)));
    let late = add(&here, by, &project, "late").await.unwrap_err();
    assert!(late.message.contains("keep one copy"), "{late:?}");
}

/// A machine of the network whose log is near the last epoch stops the copy
/// here no longer than any other: its Person keeps it, and it moves on.
#[tokio::test]
async fn a_file_from_the_network_takes_no_epochs_the_copy_here_moves_by() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, of) = (PersonId::new(), GuestFor::Project);
    let by = Participant::Person(owner);
    let (here, there, project, _door) = apart((a.path(), b.path()), owner, of).await;
    says_epoch(b.path(), &project, "9007199254740988");
    let refused = moves_back(&there, by, &project, a.path()).await;
    let refused = refused.expect("it is refused").message;
    assert!(refused.contains("keep one copy"), "{refused}");
    let (_, said) = handing(a.path(), &project).pop().unwrap();
    let epoch = serde_json::from_str::<Value>(&said).unwrap()["epoch"].clone();
    let keep = json!({ "project": project.id, "epoch": epoch });
    projects(&here, owner, "keep_here", keep).await.unwrap();
    add(&here, by, &project, "kept").await.unwrap();
    let epoch = epoch.as_u64().unwrap();
    assert_eq!(hand_on(&here, project.id, "k", "m", by).await, epoch + 2);
}

/// An ask to lift a fence, sent again, lifts no later one: the copy here that
/// has no epoch left for one of its own is stopped by no file.
#[tokio::test]
async fn a_file_from_the_network_stops_no_copy_that_has_no_epoch_to_be_kept_by() {
    const LAST: u64 = (1 << 53) - 1;
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (owner, of) = (PersonId::new(), GuestFor::Project);
    let by = Participant::Person(owner);
    let (here, there, project, _door) = apart((a.path(), b.path()), owner, of).await;
    says_epoch(a.path(), &project, &(LAST - 1).to_string());
    let doubles = async || {
        let refused = moves_back(&there, by, &project, a.path()).await;
        refused.expect("it is refused").message
    };
    assert!(doubles().await.contains("keep one copy"));
    let keep = json!({ "project": project.id, "epoch": LAST - 1 });
    let keeps = || projects(&here, owner, "keep_here", keep.clone());
    keeps().await.unwrap();
    let before = handing(a.path(), &project);
    let refused = doubles().await;
    assert!(
        refused.contains("Each stays on its own machine"),
        "{refused}"
    );
    assert_eq!(handing(a.path(), &project), before);
    keeps().await.unwrap();
    add(&here, by, &project, "on").await.unwrap();
}

/// A move that is refused is never answered as landed, though the Project
/// came there once before by another move that had the same number.
#[tokio::test]
async fn a_refused_move_is_not_taken_for_one_that_landed_before() {
    let owner = PersonId::new();
    let by = Participant::Person(owner);
    let roots = [(); 3].map(|()| tempfile::tempdir().unwrap());
    let [a, b, c] = roots.each_ref().map(|root| root.path());
    let here = open(a, owner, &Notes::default()).await;
    let there = open(b, owner, &Notes::default()).await;
    let project = create(&here, owner, "Atlas").await;
    add(&here, by, &project, "first").await.unwrap();
    let went = (a.join("1.banda"), b.join("Atlas"));
    let went = move_by_file((&here, &there), project.id, b, (&went.0, &went.1), by);
    went.await.unwrap();
    let backup = b.join("backup.banda");
    assert_eq!(backed_up(&there, &project, owner, &backup).await, 1);
    let came = (b.join("2.banda"), a.join("Back"));
    let came = move_by_file((&there, &here), project.id, a, (&came.0, &came.1), by);
    came.await.unwrap();

    let third = from_outside(c, owner, &here, Cut::Gone).await;
    let ask = json!({ "from": backup, "phrase": RIGHT, "folder": c.join("Atlas") });
    projects(&third, owner, "restore", ask).await.unwrap();
    add(&third, by, &project, "third alone").await.unwrap();
    // It is refused there, and nothing of that is heard here.
    let unheard = moves_back(&third, by, &project, a).await.unwrap();
    assert!(unheard.message.contains("stays fenced here"), "{unheard:?}");
    let numbers = async |kernel: &Kernel| -> Vec<Value> {
        let project = kernel.project(project.id).await.unwrap();
        let moves = EventFilter {
            kinds: Some(vec!["project.handed_off".to_owned()]),
            ..Default::default()
        };
        let moves = project
            .events_after(0, moves, 100)
            .await
            .unwrap()
            .into_iter();
        moves
            .map(|moved| json!([moved.payload["to"], moved.payload["epoch"]]))
            .collect()
    };
    let last = numbers(&third).await.pop().unwrap();
    let landed = numbers(&here).await;
    assert!(landed.contains(&last), "{last} is of another, {landed:?}");

    // Both start again, and it is asked there first.
    let_go(third, &c.join(".data"), &[]).await;
    let_go(here, &a.join(".data"), &[]).await;
    let here = open(a, owner, &Notes::default()).await;
    let third = from_outside(c, owner, &here, Cut::Not).await;
    let refused = moves_back(&third, by, &project, a).await;
    let refused = refused.expect("it did not land").message;
    assert!(
        refused.contains("Each stays on its own machine"),
        "{refused}"
    );
    add(&third, by, &project, "on").await.unwrap();
    add(&here, by, &project, "on").await.unwrap();
}

/// A move that landed, its answer lost, is known for it once both machines
/// started again, and is not carried twice: by its own event, and by its
/// number alone as an older Banda asks.
#[tokio::test]
async fn a_move_that_landed_is_known_for_it_after_both_started_again() {
    let owner = PersonId::new();
    let by = Participant::Person(owner);
    let roots = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let [a, b] = roots.each_ref().map(|root| root.path());
    let there = open(b, owner, &Notes::default()).await;
    let here = from_outside(a, owner, &there, Cut::Gone).await;
    let project = create(&here, owner, "Atlas").await;
    add(&here, by, &project, "first").await.unwrap();
    let unheard = moves_back(&here, by, &project, b).await.unwrap();
    assert!(unheard.message.contains("stays fenced here"), "{unheard:?}");

    let_go(here, &a.join(".data"), &[]).await;
    let_go(there, &b.join(".data"), &[]).await;
    let there = open(b, owner, &Notes::default()).await;
    let here = from_outside(a, owner, &there, Cut::Not).await;
    let landed = handing(b, &project);
    assert!(moves_back(&here, by, &project, b).await.is_none());
    assert_eq!(handing(b, &project), landed, "asked, not carried");
    add(&there, by, &project, "there").await.unwrap();
    let late = add(&here, by, &project, "late").await.unwrap_err();
    assert!(late.message.contains("moved to here"), "{late:?}");
    for (epoch, is) in [(1, true), (2, false)] {
        let ask = json!({ "project": project.id, "epoch": epoch });
        let said = there.call(by, "projects.landed", None, None, ask).await;
        assert_eq!(said.unwrap(), json!(is), "{epoch}");
    }
}

/// The machine at `root`, whose moves go to `there` as from outside its
/// network, their road cut as `cut` says.
async fn from_outside(root: &Path, owner: PersonId, there: &Arc<Kernel>, cut: Cut) -> Arc<Kernel> {
    let carrier = Carrier {
        there: there.clone(),
        by: Participant::Person(owner),
        of: GuestFor::ProjectFromOutside,
        device: None,
        cut: Arc::new(Mutex::new(cut)),
    };
    open_carrying(root, owner, Notes::default(), carrier).await
}
