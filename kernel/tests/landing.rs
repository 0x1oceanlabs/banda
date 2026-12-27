//! What the engine's end leaves of a Project's file as it lands
//! (`Kernel::unpack`, ADR 0184): the data as it stands at each step is
//! copied, as a crash would leave it, and an engine starts on the copy. It
//! finds the Project whole or not at all, and never loses the older copy
//! here without the file that took its place (#4828).

use banda_kernel::{
    Bundled, Call, CommandId, Copier, Environment, Error, Kernel, Kind, Landing, Lost, Made,
    Module, ModuleProject, Opening, Participant, PersonId, ProjectCopy, ProjectId, Refusal, Right,
    SealedFor, Sealer, Sealing, Wrapped,
};
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Copies an engine's `.data` to a folder a step, as it stands then.
#[derive(Clone, Default)]
struct Steps(Arc<Mutex<Option<(PathBuf, PathBuf)>>>);

impl Steps {
    /// From now on, of `data` into `to`.
    fn watch(&self, data: &Path, to: &Path) {
        *self.0.lock().unwrap() = Some((data.to_owned(), to.to_owned()));
    }

    fn stop(&self) {
        *self.0.lock().unwrap() = None;
    }

    fn take(&self, step: &str) {
        if let Some((data, to)) = &*self.0.lock().unwrap() {
            let to = to.join(step).join(".data");
            let _ = fs::remove_dir_all(&to);
            copied(data, &to);
        }
    }
}

fn copied(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let (at, to) = (entry.path(), to.join(entry.file_name()));
        match at.is_dir() {
            true => copied(&at, &to),
            // One gone as it is met, as SQLite's own beside a store.
            false => drop(fs::copy(at, to)),
        }
    }
}

/// `note` writes a note, and `notes` reads them; it says as the older copy
/// here is put away.
struct Notes(Steps);

#[async_trait::async_trait]
impl Module for Notes {
    fn name(&self) -> &'static str {
        "notes"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &["CREATE TABLE notes_items (text TEXT NOT NULL)"]
    }

    fn right(&self, method: &str) -> Option<Right> {
        match method {
            "note" => Some(Right::Write),
            "notes" => Some(Right::Read),
            _ => None,
        }
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "note" => Some(Kind::Command),
            "notes" => Some(Kind::Call),
            _ => None,
        }
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        match fs::read(project.folder().join("work")) {
            Ok(work) if work == SHUT => Err(Refusal::conflict("No note opens.").into()),
            _ => Ok(()),
        }
    }

    async fn closing(&self, _: ModuleProject) {
        self.0.take("put away");
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        if method == "notes" {
            let read = call.project().read(|sql| {
                let mut notes = sql.prepare("SELECT text FROM notes_items ORDER BY rowid")?;
                let notes = notes.query_map([], |row| row.get::<_, String>(0))?;
                Ok(json!(notes.collect::<Result<Vec<_>, _>>()?))
            });
            return Ok(read.await?);
        }
        let text = params["text"].as_str().unwrap().to_owned();
        call.command(move |tx| {
            tx.sql()
                .execute("INSERT INTO notes_items (text) VALUES (?1)", [&text])?;
            Ok(json!({}))
        })
        .await
    }
}

/// The work of a Project whose store a newer Banda stepped as it lands.
const NEWER: &[u8] = b"a newer Banda's";

/// The work of a Project whose notes do not open, though its store does.
const SHUT: &[u8] = b"shut";

/// The folder is one file, `work`: brought in two halves, with a step
/// between.
struct Folders(Steps);

#[async_trait::async_trait]
impl Copier for Folders {
    fn source_files(&self, of: &Path) -> Vec<PathBuf> {
        vec![of.join("source")]
    }

    async fn source(&self, of: &Path) -> Option<String> {
        fs::read_to_string(of.join("source")).ok()
    }

    async fn takes(&self, _: &Path, _: Arc<dyn Environment>) -> Result<(), Refusal> {
        Ok(())
    }

    async fn make(
        &self,
        _: &Path,
        _: Arc<dyn Environment>,
        _: &Path,
        _: &str,
    ) -> Result<Made, Refusal> {
        Err(Refusal::invalid("No Copy here."))
    }

    async fn again(
        &self,
        _: &Path,
        _: Arc<dyn Environment>,
        _: &ProjectCopy,
    ) -> Result<(), Refusal> {
        Err(Refusal::invalid("No Copy here."))
    }

    async fn lost(&self, _: &ProjectCopy, _: Arc<dyn Environment>) -> Result<Lost, Refusal> {
        Ok(Lost::default())
    }

    async fn remove(
        &self,
        _: &Path,
        _: Arc<dyn Environment>,
        _: &ProjectCopy,
        _: bool,
    ) -> Result<(), Refusal> {
        Ok(())
    }

    async fn bundle(
        &self,
        of: &Path,
        _: Arc<dyn Environment>,
        to: &Path,
        _: &[ProjectCopy],
    ) -> Result<(Bundled, Vec<(String, Bundled)>), Refusal> {
        fs::copy(of.join("work"), to).unwrap();
        let bundled = Bundled {
            branch: None,
            head: "head".into(),
            snapshot: "snapshot".into(),
            remotes: Vec::new(),
            stashes: Vec::new(),
            left_out: Vec::new(),
        };
        Ok((bundled, Vec::new()))
    }

    async fn unbundle(
        &self,
        from: &Path,
        into: &Path,
        _: Arc<dyn Environment>,
        _: &Bundled,
        _: &[(String, Bundled)],
    ) -> Result<(), Refusal> {
        let work = fs::read(from).unwrap();
        if work == NEWER {
            let sql = rusqlite::Connection::open(from.with_file_name("project.sqlite3")).unwrap();
            let step =
                "INSERT INTO kernel_migrations (ledger, step, at) VALUES ('kernel', 9999, 0)";
            sql.execute(step, []).unwrap();
        }
        fs::write(into.join("work"), &work[..work.len() / 2]).unwrap();
        self.0.take("half the folder");
        fs::write(into.join("work"), &work).unwrap();
        self.0.take("the folder");
        Ok(())
    }
}

/// Seals nothing, for the machine whose host key it holds; it takes a step
/// each time more of a file is read.
struct Clear(String, Steps);

struct Seal(Box<dyn Write + Send>);

impl Write for Seal {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Sealing for Seal {
    fn finish(mut self: Box<Self>) -> std::io::Result<()> {
        self.0.flush()
    }
}

struct Opened(Box<dyn Read + Send>, Steps);

impl Read for Opened {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        self.1.take("being read");
        self.0.read(into)
    }
}

impl Sealer for Clear {
    fn seal(
        &self,
        _: PersonId,
        _: &[PersonId],
        to: Box<dyn Write + Send>,
    ) -> Result<Box<dyn Sealing>, Refusal> {
        Ok(Box::new(Seal(to)))
    }

    fn host_key(&self) -> String {
        self.0.clone()
    }

    fn open(
        &self,
        from: Box<dyn Read + Send>,
        _: &Opening,
    ) -> Result<Box<dyn Read + Send>, Refusal> {
        Ok(Box::new(Opened(from, self.1.clone())))
    }

    fn wrapped(&self, _: Box<dyn Read + Send>) -> Result<Vec<Wrapped>, Refusal> {
        Ok(Vec::new())
    }

    fn machine_key(&self) -> Result<String, Refusal> {
        Ok(self.0.clone())
    }

    fn seal_to(&self, _: &str, to: Box<dyn Write + Send>) -> Result<Box<dyn Sealing>, Refusal> {
        Ok(Box::new(Seal(to)))
    }
}

/// An engine on `root/.data`, of the machine `host`.
async fn engine(root: &Path, host: &str, owner: PersonId, steps: &Steps) -> Arc<Kernel> {
    Kernel::builder(root, root.join(".data"), owner)
        .module(Notes(steps.clone()))
        .copier(Folders(steps.clone()))
        .sealer(Clear(host.into(), steps.clone()))
        .open()
        .await
        .unwrap()
}

async fn note(kernel: &Kernel, by: Participant, id: ProjectId, text: &str) {
    let command = Some(CommandId::new());
    let noted = kernel.call(by, "notes.note", Some(id), command, json!({ "text": text }));
    noted.await.unwrap();
}

/// Every Project of `kernel`: its id, its notes, and what its folder holds.
async fn found(kernel: &Kernel, by: Participant) -> Vec<(ProjectId, Value, usize)> {
    let mut found = Vec::new();
    for project in kernel.projects().await {
        assert_eq!(project.closed, None, "{project:?}");
        let notes = kernel.call(by, "notes.notes", Some(project.id), None, Value::Null);
        let work = fs::read(Path::new(&project.folder).join("work")).map_or(0, |work| work.len());
        found.push((project.id, notes.await.unwrap(), work));
    }
    found
}

/// The names in `root`'s `projects/`, but a removed one's, which goes as
/// what held it lets go.
fn data_of(root: &Path) -> Vec<String> {
    let names = fs::read_dir(root.join(".data/projects")).unwrap().flatten();
    let names = names.map(|entry| entry.file_name().into_string().unwrap());
    names.filter(|name| !name.ends_with(".gone")).collect()
}

/// Waits till no engine holds `lock`: an effect still running may, a
/// moment longer.
async fn let_go(lock: &Path) {
    for _ in 0..500 {
        if fs::File::open(lock).unwrap().try_lock().is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the engine never let go of {}", lock.display());
}

/// Moves the Project `id` of `by` from an engine to the one of the machine
/// `key`, by `file`, into `folder`: the move's epoch, and what landed.
async fn moved(
    from: &Kernel,
    to: &Kernel,
    (id, by): (ProjectId, Participant),
    key: &str,
    file: &Path,
    folder: PathBuf,
) -> (u64, Result<ProjectId, Refusal>) {
    let handed = from.hand_off(id, key.into(), key.into(), by).await.unwrap();
    let sealed = SealedFor::Machine(key.into());
    let made = fs::File::create(file).unwrap();
    from.pack(id, sealed, made).await.unwrap();
    let landing = Landing {
        folder,
        anew: false,
        trusted: true,
        by,
    };
    let opened = fs::File::open(file).unwrap();
    let landed = to.unpack(opened, Opening::Machine, landing).await;
    (handed.epoch, landed.map(|(_, landed)| landed.id))
}

/// The engines of the machines `here` and `there`, each in its folder of
/// `dir`, and a Project `here` with a note, whose folder's file is `work`.
async fn two(
    dir: &Path,
    owner: PersonId,
    steps: &Steps,
    work: &[u8],
) -> (Arc<Kernel>, Arc<Kernel>, ProjectId) {
    let by = Participant::Person(owner);
    for root in ["here", "there"] {
        fs::create_dir_all(dir.join(root)).unwrap();
    }
    let here = engine(&dir.join("here"), "here", owner, steps).await;
    let there = engine(&dir.join("there"), "there", owner, steps).await;
    let (made, command) = (json!({ "name": "Atlas" }), Some(CommandId::new()));
    let made = here.call(by, "projects.create", None, command, made).await;
    let made = made.unwrap();
    let id: ProjectId = serde_json::from_value(made["id"].clone()).unwrap();
    let folder = PathBuf::from(made["folder"].as_str().unwrap());
    fs::write(folder.join("work"), work).unwrap();
    note(&here, by, id, "here").await;
    (here, there, id)
}

#[tokio::test]
async fn a_moved_project_follows_its_folder_on_the_receiving_machine() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (here, there, id) = two(root.path(), owner, &Steps::default(), b"work").await;
    let folder = root.path().join("there/Atlas");
    let file = root.path().join("1.banda");
    let what = (id, Participant::Person(owner));
    let (_, landed) = moved(&here, &there, what, "there", &file, folder.clone()).await;
    assert_eq!(landed.unwrap(), id);
    fs::write(folder.join("source"), "new").unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while there.projects().await[0].source.as_deref() != Some("new") {
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    })
    .await
    .expect("the new machine picked up the source");
}

/// A Project that moved from `here` to `there`, and changed there: its
/// folder's file is `work` now. What came of it as it went back into
/// `here/Back`, and its epoch, on the engine that has the older copy.
async fn back(
    dir: &Path,
    by: PersonId,
    work: &[u8],
) -> (Arc<Kernel>, ProjectId, u64, Result<ProjectId, Refusal>) {
    let (here, there, id) = two(dir, by, &Steps::default(), b"work").await;
    let (at, by) = (|name: &str| dir.join(name), Participant::Person(by));
    let (file, folder) = (at("1.banda"), at("there/Atlas"));
    let (_, landed) = moved(&here, &there, (id, by), "there", &file, folder.clone()).await;
    assert_eq!(landed.unwrap(), id);
    note(&there, by, id, "there").await;
    fs::write(folder.join("work"), work).unwrap();
    if work == SHUT {
        // Past the look for closed Projects of a start, which finds none.
        tokio::time::sleep(Duration::from_millis(2_500)).await;
    }
    let (file, folder) = (at("2.banda"), at("here/Back"));
    let (epoch, landed) = moved(&there, &here, (id, by), "here", &file, folder).await;
    (here, id, epoch, landed)
}

/// A file whose store this Banda does not open lands nothing, and the
/// older copy here stays as it was, open: neither gone nor replaced
/// (#4847).
#[tokio::test]
async fn a_file_that_does_not_open_leaves_the_older_copy_here() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let by = Participant::Person(owner);
    let (here, id, epoch, landed) = back(dir.path(), owner, NEWER).await;
    let refused = landed.unwrap_err();
    assert!(refused.message.contains("newer Banda"), "{refused:?}");
    let older = [(id, json!(["here"]), 4)];
    assert_eq!(found(&here, by).await, older);
    assert_eq!(data_of(&dir.path().join("here")), [id.to_string()]);
    let folder = dir.path().join("here/Back");
    assert!(!folder.exists(), "the folder it made is gone too");
    let ask = json!({ "project": id, "epoch": epoch });
    let landed = here.call(by, "projects.landed", None, None, ask).await;
    assert_eq!(landed.unwrap(), json!(false), "so the source keeps it");
}

/// One that took the older copy's place and does not open all the same
/// stays, whole and closed with its why, and opens by itself once it can,
/// as after a start (#4847).
#[tokio::test]
async fn a_file_in_place_that_does_not_open_stays_closed_till_it_does() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (here, id, _, landed) = back(dir.path(), owner, SHUT).await;
    assert_eq!(landed.unwrap(), id);
    let listed = here.projects().await;
    let [project] = &listed[..] else {
        panic!("one Project: {listed:?}");
    };
    assert_eq!(project.closed.as_deref(), Some("No note opens."));
    assert_eq!(data_of(&dir.path().join("here")).len(), 1);
    let work = dir.path().join("here/Back/work");
    assert_eq!(fs::read(&work).unwrap(), SHUT, "its folder with it");

    fs::write(&work, "open").unwrap();
    let opens = async {
        while here.projects().await[0].closed.is_some() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let opened = tokio::time::timeout(Duration::from_secs(60), opens).await;
    opened.expect("it is tried again");
    let notes = json!(["here", "there"]);
    assert_eq!(
        found(&here, Participant::Person(owner)).await,
        [(id, notes, 4)]
    );
}

/// A Project moves to `there`, which has none of it, and then back `here`,
/// in the place of the copy it left.
#[tokio::test]
async fn an_engine_that_ends_as_a_file_lands_leaves_the_project_whole_or_not_at_all() {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let (owner, steps) = (PersonId::new(), Steps::default());
    let by = Participant::Person(owner);
    // More than one read of the file brings, and nothing zstd makes small.
    let mut rows = 1_u64;
    let work: Vec<u8> = std::iter::repeat_with(|| {
        rows = rows.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (rows >> 56) as u8
    })
    .take(1_000_000)
    .collect();
    let (here, there, id) = two(dir.path(), owner, &steps, &work).await;

    let lands = async |from: &Kernel, to: &Kernel, key: &str, file: PathBuf, folder: PathBuf| {
        let (epoch, landed) = moved(from, to, (id, by), key, &file, folder).await;
        assert_eq!(landed.unwrap(), id);
        epoch
    };
    let whole = work.len();

    // To a machine that has none of it: until it is in place, a start there
    // finds nothing, and says that it never landed.
    steps.watch(&at("there/.data"), &at("new"));
    let epoch = lands(&here, &there, "there", at("1.banda"), at("there/Atlas")).await;
    steps.stop();
    let landed = async |kernel: &Kernel, epoch: u64| {
        let ask = json!({ "project": id, "epoch": epoch });
        let landed = kernel.call(by, "projects.landed", None, None, ask);
        landed.await.unwrap()
    };
    assert_eq!(landed(&there, epoch).await, json!(true));
    let quiet = Steps::default();
    for step in ["being read", "half the folder", "the folder"] {
        let root = at("new").join(step);
        assert!(data_of(&root).concat().ends_with(".new"), "{step}");
        let started = engine(&root, "there", owner, &quiet).await;
        assert_eq!(found(&started, by).await, [], "{step}");
        assert_eq!(landed(&started, epoch).await, json!(false), "{step}");
        assert_eq!(data_of(&root), [""; 0], "{step}");
    }

    // Back in the place of the copy it left: that one as it was, until it
    // is put away; the file whole from then on.
    note(&there, by, id, "there").await;
    steps.watch(&at("here/.data"), &at("back"));
    let epoch = lands(&there, &here, "here", at("2.banda"), at("here/Back")).await;
    steps.stop();
    let after = [(id, json!(["here", "there"]), whole)];
    assert_eq!(found(&here, by).await, after);
    // In place, and the older copy not put away; and the step before.
    let left = |step: &str| at("back").join(step).join(".data/projects");
    for step in ["in place", "whole"] {
        copied(&at("back/put away"), &at("back").join(step));
        // Windows moves no data that is open: there it stayed.
        let gone = left(step).join(format!("{id}.gone"));
        if gone.exists() {
            fs::rename(gone, left(step).join(id.to_string())).unwrap();
        }
    }
    let names = data_of(&at("back/whole"));
    let landed_in = names.iter().find(|name| **name != id.to_string()).unwrap();
    fs::rename(
        left("whole").join(landed_in),
        left("whole").join(format!("{landed_in}.new")),
    )
    .unwrap();
    let older = [(id, json!(["here"]), whole)];
    for (step, finds) in [
        ("being read", &older),
        ("half the folder", &older),
        ("the folder", &older),
        ("whole", &older),
        ("in place", &after),
        ("put away", &after),
    ] {
        let root = at("back").join(step);
        let started = engine(&root, "here", owner, &quiet).await;
        assert_eq!(found(&started, by).await, *finds, "{step}");
        assert_eq!(
            landed(&started, epoch).await,
            json!(*finds == after),
            "{step}"
        );
        assert_eq!(data_of(&root).len(), 1, "{step}");
        // And so it is at the start after, once the one before let go.
        drop(started);
        let lock = root.join(".data/projects").join(&data_of(&root)[0]);
        let_go(&lock.join("project.lock")).await;
        let started = engine(&root, "here", owner, &quiet).await;
        assert_eq!(found(&started, by).await, *finds, "{step}, again");
    }
}
