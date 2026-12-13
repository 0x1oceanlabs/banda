//! A picture or a file goes up beside the API (P4-2, #3135): the window
//! asks `agents.upload` for a token, sends the bytes to `PUT /u/<token>`,
//! and `agents.attach` or `agents.keep` takes them by `bytes` in place of
//! base64. The size is the taking command's, and the right is its own.

use banda_agents::Agents;
use banda_bytes::Bytes;
use banda_harnesses::{Harnesses, HarnessesModule};
use banda_kernel::{
    AgentId, Code, CommandId, Kernel, Participant, PersonId, ProjectId, Refusal, api,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n a picture";

struct World {
    kernel: Arc<Kernel>,
    owner: PersonId,
    project: ProjectId,
    address: SocketAddr,
}

/// The kernel with agents, which gives its tokens from `bytes`.
async fn open(root: &Path, owner: PersonId, bytes: Bytes) -> Arc<Kernel> {
    let agents = Agents::new(Harnesses::new(Vec::new())).served_by(bytes);
    Kernel::builder(root, root.join(".data"), owner)
        .machine(root.join(".machine"))
        .module(HarnessesModule::new(agents.harnesses()))
        .module(agents)
        .open()
        .await
        .unwrap()
}

/// Serves the routes beside the API of `bytes`, as the engine does.
async fn served(bytes: Bytes) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = api::bytes(bytes);
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

impl World {
    async fn new(root: &Path) -> World {
        let owner = PersonId::new();
        let bytes = Bytes::new();
        let kernel = open(root, owner, bytes.clone()).await;
        let made = kernel.call(
            Participant::Person(owner),
            "projects.create",
            None,
            Some(CommandId::new()),
            json!({ "name": "Work" }),
        );
        let made = made.await.unwrap();
        let project = serde_json::from_value(made["id"].clone()).unwrap();
        let address = served(bytes).await;
        World {
            kernel,
            owner,
            project,
            address,
        }
    }

    fn person(&self) -> Participant {
        Participant::Person(self.owner)
    }

    async fn command(
        &self,
        who: Participant,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let called = self.kernel.call(
            who,
            method,
            Some(self.project),
            Some(CommandId::new()),
            params,
        );
        called.await
    }

    /// A token for `used` of `size` bytes, as the Person's window asks.
    async fn upload(&self, used: &str, size: usize) -> String {
        let asked = json!({ "use": used, "size": size });
        let issued = self.command(self.person(), "agents.upload", asked).await;
        issued.unwrap()["token"].as_str().unwrap().to_owned()
    }

    /// Sends `body` up by `token`: the status the engine answered.
    async fn put(&self, token: &str, body: &[u8]) -> String {
        let mut stream = tokio::net::TcpStream::connect(self.address).await.unwrap();
        let head = format!(
            "PUT /u/{token} HTTP/1.1\r\nhost: x\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).await.unwrap();
        stream.write_all(body).await.unwrap();
        let mut said = String::new();
        stream.read_to_string(&mut said).await.unwrap();
        said.split(' ').nth(1).unwrap_or_default().to_owned()
    }
}

#[tokio::test]
async fn a_picture_and_a_file_sent_up_are_taken_by_their_token_as_base64_was() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;

    let token = world.upload("attach", PNG.len()).await;
    assert_eq!(world.put(&token, PNG).await, "204");
    let asked = json!({ "mime": "image/png", "bytes": token, "name": "shot.png" });
    let image = (world.command(world.person(), "agents.attach", asked))
        .await
        .unwrap();
    assert_eq!(image["size"], PNG.len());
    let read = world.kernel.call(
        world.person(),
        "agents.image",
        Some(world.project),
        None,
        json!({ "image": image["id"] }),
    );
    let read = read.await.unwrap();
    assert_eq!(BASE64.decode(read["data"].as_str().unwrap()).unwrap(), PNG);

    let text = b"a long text";
    let token = world.upload("keep", text.len()).await;
    assert_eq!(world.put(&token, text).await, "204");
    let asked = json!({ "name": "pasted text.txt", "bytes": token });
    let kept = (world.command(world.person(), "agents.keep", asked))
        .await
        .unwrap();
    let path = kept["path"].as_str().unwrap();
    assert!(path.ends_with("pasted-text.txt"), "{path}");
    assert_eq!(std::fs::read(path).unwrap(), text);
    // Taken once.
    let again = json!({ "name": "again.txt", "bytes": token });
    let refused = world.command(world.person(), "agents.keep", again).await;
    assert_eq!(refused.unwrap_err().code, Code::NotFound);
}

#[tokio::test]
async fn a_token_is_no_larger_than_its_command_takes_and_is_spent_only_by_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let refused = async |method: &str, params: Value, code: Code| {
        let refused = world
            .command(world.person(), method, params)
            .await
            .unwrap_err();
        assert_eq!(refused.code, code, "{method}: {refused:?}");
        refused.message
    };

    // Past what `attach` and `keep` take, in their own words.
    let said = refused(
        "agents.upload",
        json!({ "use": "attach", "size": 10 * 1024 * 1024 + 1 }),
        Code::Invalid,
    )
    .await;
    assert_eq!(said, "An image can be at most 10 MB.");
    let said = refused(
        "agents.upload",
        json!({ "use": "keep", "size": 20 * 1024 * 1024 + 1 }),
        Code::Invalid,
    )
    .await;
    assert_eq!(said, "A file can be at most 20 MB.");
    // Past its ticket's size, the bytes do not land.
    let token = world.upload("attach", 4).await;
    assert_eq!(world.put(&token, PNG).await, "413");

    // A token for `keep` is not spent by `attach`, and stays for `keep`.
    let token = world.upload("keep", PNG.len()).await;
    assert_eq!(world.put(&token, PNG).await, "204");
    let asked = json!({ "mime": "image/png", "bytes": token });
    refused("agents.attach", asked, Code::NotFound).await;
    let asked = json!({ "name": "shot.png", "bytes": token });
    (world.command(world.person(), "agents.keep", asked))
        .await
        .unwrap();

    // A name or a kind refused before the bytes are taken leaves them.
    let token = world.upload("keep", PNG.len()).await;
    assert_eq!(world.put(&token, PNG).await, "204");
    refused(
        "agents.keep",
        json!({ "name": "", "bytes": token }),
        Code::Invalid,
    )
    .await;
    let asked = json!({ "name": "shot.png", "bytes": token });
    (world.command(world.person(), "agents.keep", asked))
        .await
        .unwrap();
    let token = world.upload("attach", PNG.len()).await;
    assert_eq!(world.put(&token, PNG).await, "204");
    let asked = json!({ "mime": "image/svg+xml", "bytes": token });
    refused("agents.attach", asked, Code::Invalid).await;
    let asked = json!({ "mime": "image/png", "bytes": token });
    (world.command(world.person(), "agents.attach", asked))
        .await
        .unwrap();

    // The bytes come one way: base64 or a token, not both nor neither.
    let both = json!({ "mime": "image/png", "data": BASE64.encode(PNG), "bytes": "x" });
    refused("agents.attach", both, Code::Invalid).await;
    refused("agents.keep", json!({ "name": "a.txt" }), Code::Invalid).await;

    // An Agent sends its bytes in base64, as before: the route a token
    // goes up by is outside the fence.
    let agent = Participant::Agent(AgentId::new());
    let asked = json!({ "use": "attach", "size": 4 });
    let refused = world
        .command(agent, "agents.upload", asked)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
}

/// Writes `person`'s `role` on the machine, as an invitation does.
fn write_role(machine: &Path, by: PersonId, person: PersonId, role: &str) {
    let sql = rusqlite::Connection::open(machine.join("project.sqlite3")).unwrap();
    sql.execute(
        "INSERT INTO kernel_events (id, module, kind, version, subject, author_kind, author_id, at, payload)
         VALUES (?1, 'members', 'changed', 1, ?2, 'person', ?3, ?4, ?5)",
        rusqlite::params![
            uuid::Uuid::now_v7().to_string(),
            person.to_string(),
            by.to_string(),
            banda_kernel::now_ms(),
            json!({ "person": person, "role": role }).to_string()
        ],
    )
    .unwrap();
}

/// Waits until no Project under `root` is still held, as the engine lets
/// go of each a moment after its runtime ends.
fn let_go(root: &Path) {
    let projects = std::fs::read_dir(root.join(".data").join("projects"));
    let locks: Vec<_> = (projects.into_iter().flatten().flatten())
        .map(|entry| entry.path().join("project.lock"))
        .chain([root.join(".machine").join("project.lock")])
        .collect();
    let held = |lock: &std::path::PathBuf| {
        std::fs::File::open(lock).is_ok_and(|file| file.try_lock().is_err())
    };
    for _ in 0..1000 {
        if !locks.iter().any(held) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("a Project was never let go");
}

/// `agents.upload` asks Write, as `attach` and `keep` do: a viewer of the
/// machine is given no token.
#[test]
fn a_viewer_is_given_no_token() {
    let root = tempfile::tempdir().unwrap();
    let run = || tokio::runtime::Runtime::new().unwrap();
    let (owner, project) = run().block_on(async {
        let world = World::new(root.path()).await;
        (world.owner, world.project)
    });
    let_go(root.path());
    let viewer = PersonId::new();
    write_role(&root.path().join(".machine"), owner, viewer, "viewer");
    run().block_on(async {
        let kernel = open(root.path(), owner, Bytes::new()).await;
        let asked = json!({ "use": "attach", "size": 4 });
        let viewer = Participant::Person(viewer);
        let given = kernel.call(
            viewer,
            "agents.upload",
            Some(project),
            Some(CommandId::new()),
            asked,
        );
        assert_eq!(given.await.unwrap_err().code, Code::Forbidden);
        // The owner is.
        let asked = json!({ "use": "attach", "size": 4 });
        let given = kernel.call(
            Participant::Person(owner),
            "agents.upload",
            Some(project),
            Some(CommandId::new()),
            asked,
        );
        given.await.unwrap();
    });
}
