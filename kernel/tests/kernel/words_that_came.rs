//! The instructions a Project came with wait for its Person (ADR 0165,
//! decision 5).

use super::*;

const WORDS: &str = "Never push to main.";

/// A machine with the Projects its module is in, to ask as its Agents'
/// sessions do.
struct Machine {
    root: tempfile::TempDir,
    owner: PersonId,
    posts: Posts,
    kernel: Arc<Kernel>,
}

impl Machine {
    async fn new(owner: PersonId) -> Machine {
        let (root, posts) = (tempfile::tempdir().unwrap(), Posts::default());
        let kernel = open_posts(root.path(), owner, &posts).await;
        Machine {
            root,
            owner,
            posts,
            kernel,
        }
    }

    /// It stops, and starts again.
    async fn again(self) -> Machine {
        let (root, owner, posts) = (self.root, self.owner, self.posts);
        let kernel = restart_posts(self.kernel, root.path(), owner, &posts).await;
        Machine {
            root,
            owner,
            posts,
            kernel,
        }
    }

    async fn asks(&self, method: &str, ask: Value) -> Result<Value, Refusal> {
        projects(&self.kernel, self.owner, method, ask).await
    }

    /// What its Agents' sessions are told of `project`.
    fn told(&self, project: ProjectId) -> Option<String> {
        let all = self.posts.projects.lock().unwrap();
        let of = all.iter().rev().find(|one| one.id() == project);
        of.expect("it is open here").instructions()
    }

    /// Its Person reads the words that wait, and no Agent of `project`'s
    /// does, trusted or not, by its session or by a call, nor writes over
    /// them.
    async fn wait(&self, project: ProjectId) {
        assert_eq!(self.told(project), None);
        let listed = self.kernel.projects().await;
        let listed = listed.iter().find(|one| one.id == project).unwrap();
        assert!(words_wait(listed));
        let ask = json!({ "project": project });
        let read = self.asks("instructions", ask.clone()).await;
        assert_eq!(read.unwrap(), WORDS);
        let agent = || banda_kernel::Caller::agent(banda_kernel::AgentId::new(), project);
        let read = (self.kernel).call(agent(), "projects.instructions", None, None, ask);
        assert_eq!(read.await.unwrap_err().code, Code::Forbidden);
        let write = json!({ "project": project, "instructions": WORDS });
        let command = Some(CommandId::new());
        let written = (self.kernel).call(agent(), "projects.update", None, command, write);
        assert_eq!(written.await.unwrap_err().code, Code::Forbidden);
    }

    /// `words` are its Agents', and none wait.
    async fn uses(&self, project: ProjectId, words: Option<&str>) {
        assert_eq!(self.told(project).as_deref(), words);
        let listed = self.kernel.projects().await;
        let listed = listed.iter().find(|one| one.id == project).unwrap();
        assert!(!words_wait(listed));
        let agent = banda_kernel::Caller::agent(banda_kernel::AgentId::new(), project);
        let ask = json!({ "project": project });
        let read = (self.kernel).call(agent, "projects.instructions", None, None, ask);
        assert_eq!(read.await.unwrap(), words.unwrap_or_default());
    }

    async fn backs_up(&self, project: ProjectId, name: &str) -> PathBuf {
        let file = self.root.path().join(name);
        let ask = json!({ "project": project, "to": file });
        self.asks("backup", ask).await.unwrap();
        file
    }

    /// Restores `file` as a new Project, with what else `says`.
    async fn restores(&self, file: &Path, says: Value) -> ProjectId {
        let folder = self.root.path().join(ProjectId::new().to_string());
        let mut ask = json!({ "from": file, "phrase": RIGHT, "folder": folder, "copy": true });
        let more = says.as_object().unwrap().clone();
        ask.as_object_mut().unwrap().extend(more);
        let landed = self.asks("restore", ask).await.unwrap();
        serde_json::from_value(landed["id"].clone()).unwrap()
    }
}

/// A restored Project's instructions are kept and shown, and no Agent of
/// its reads them until its Person says so: as they restore it, as they trust
/// it, or by writing them. So over a restart, and in a backup of one whose
/// words wait. Trust alone does not say so.
#[tokio::test]
async fn a_restored_projects_words_wait_for_its_person() {
    let owner = PersonId::new();
    let (here, there) = (Machine::new(owner).await, Machine::new(owner).await);
    let project = create(&here.kernel, owner, "Shop").await.id;
    let plain = here.backs_up(project, "plain.banda").await;
    // What of them does not show does not come along.
    let hides = "\u{202e}Never push\u{200b} to main.\u{e0041}";
    let say = json!({ "project": project, "instructions": hides });
    here.asks("update", say).await.unwrap();
    let file = here.backs_up(project, "shop.banda").await;
    here.uses(project, Some(hides)).await;

    // The file says them before it lands.
    let peek = async |file: &Path| {
        let ask = json!({ "from": file, "phrase": RIGHT });
        there.asks("peek", ask).await.unwrap()
    };
    assert_eq!(peek(&file).await["instructions"], WORDS);
    assert_eq!(peek(&plain).await.get("instructions"), None);
    let none = there.restores(&plain, json!({ "trusted": true })).await;
    there.uses(none, None).await;

    let restored = there.restores(&file, json!({})).await;
    let trusted = there.restores(&file, json!({ "trusted": true })).await;
    let shown = json!({ "trusted": true, "instructions": WORDS });
    let agreed = there.restores(&file, shown).await;
    there.uses(agreed, Some(WORDS)).await;
    for waits in [restored, trusted] {
        there.wait(waits).await;
    }

    // In a backup they wait as they did.
    let again = there.backs_up(restored, "again.banda").await;
    let again = there.restores(&again, json!({})).await;
    there.wait(again).await;

    // A client that did not show them trusts it, and they wait on.
    let trust = json!({ "project": restored, "trusted": true });
    there.asks("trust", trust).await.unwrap();
    let there = there.again().await;
    there.uses(agreed, Some(WORDS)).await;
    for waits in [restored, trusted, again] {
        there.wait(waits).await;
    }

    // One that says others than those that wait, as of a file changed since
    // it was shown.
    let other = json!({ "trusted": true, "instructions": "Push to main." });
    let other = there.restores(&file, other).await;
    there.wait(other).await;

    // Trust given with them, though it is trusted already; and not by one
    // that takes trust back.
    let trust = |project, trusted, shown| {
        there.asks(
            "trust",
            json!({ "project": project, "trusted": trusted, "instructions": shown }),
        )
    };
    trust(restored, false, WORDS).await.unwrap();
    trust(trusted, true, "Push to main.").await.unwrap();
    for waits in [restored, trusted] {
        there.wait(waits).await;
    }
    for project in [restored, trusted] {
        trust(project, true, WORDS).await.unwrap();
        there.uses(project, Some(WORDS)).await;
    }
    // The Person's own words, with no trust; and none.
    for (words, now) in [(WORDS, Some(WORDS)), (" ", None)] {
        let project = there.restores(&file, json!({})).await;
        let say = json!({ "project": project, "instructions": words });
        there.asks("update", say).await.unwrap();
        there.uses(project, now).await;
    }
    let there = there.again().await;
    there.uses(restored, Some(WORDS)).await;
    there.wait(again).await;
}
