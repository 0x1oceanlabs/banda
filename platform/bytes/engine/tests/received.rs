//! Bytes sent up beside the API (P4-2, #3135): a module gives a ticket in
//! its own command, `PUT /u/<token>` lands the bytes whole or not at all,
//! and the module takes them once, by the same Project, Person and use.
//! `taker` here stands for the module that takes them, as agents does.

use banda_bytes::{Bytes, HOUR, Issued};
use banda_kernel::api::{self, OwnerSecret};
use banda_kernel::{
    AgentId, Call, Caller, CommandId, Kernel, Kind, Module, Participant, PersonId, ProjectId,
    Refusal, Right,
};
use reqwest::StatusCode;
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The module that takes bytes, as agents does: `taker.ticket` gives one
/// for `use`, at most `most` bytes, and `taker.take` takes them, as base64
/// in its answer so a test reads them.
struct Taker(Bytes);

#[async_trait::async_trait]
impl Module for Taker {
    fn name(&self) -> &'static str {
        "taker"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<Right> {
        Some(Right::Write)
    }

    fn kind(&self, _: &str) -> Option<Kind> {
        Some(Kind::Call)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        let used = match params["use"].as_str() {
            Some("attach") => "attach",
            _ => "keep",
        };
        match method {
            "ticket" => {
                let most = params["most"].as_u64().unwrap_or(100);
                let issued = self.0.ticket(&call, used, most).await?;
                Ok(json!({ "token": issued.token, "until": issued.until }))
            }
            "take" => {
                let token = params["token"].as_str().unwrap_or_default();
                let bytes = self.0.take(&call, token, used).await?;
                Ok(json!(String::from_utf8_lossy(&bytes)))
            }
            _ => Err(Refusal::not_found(method)),
        }
    }
}

struct World {
    kernel: Arc<Kernel>,
    owner: PersonId,
    project: ProjectId,
    data: PathBuf,
    address: SocketAddr,
    at: Arc<AtomicI64>,
    http: reqwest::Client,
    _root: tempfile::TempDir,
}

impl World {
    async fn new() -> World {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let at = Arc::new(AtomicI64::new(0));
        let clock = at.clone();
        let bytes = Bytes::on_clock(Arc::new(move || match clock.load(Ordering::SeqCst) {
            0 => banda_kernel::now_ms(),
            at => at,
        }));
        let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
            .module(bytes.clone())
            .module(Taker(bytes.clone()))
            .open()
            .await
            .unwrap();
        let project = make_project(&kernel, owner, "Work").await;
        let data = kernel.project(project).await.unwrap().data().to_path_buf();
        let identity = OwnerSecret {
            secret: "secret".to_owned(),
            owner,
        };
        let app = api::router(kernel.clone(), identity, "test").merge(api::bytes(bytes));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        World {
            kernel,
            owner,
            project,
            data,
            address,
            at,
            http,
            _root: root,
        }
    }

    fn person(&self) -> Caller {
        Caller::from(Participant::Person(self.owner))
    }

    async fn ticket(&self, used: &str, most: u64) -> Issued {
        let asked = json!({ "use": used, "most": most });
        let issued = (self.kernel)
            .call(
                self.person(),
                "taker.ticket",
                Some(self.project),
                None,
                asked,
            )
            .await
            .unwrap();
        serde_json::from_value(issued).unwrap()
    }

    async fn take_as(
        &self,
        by: Caller,
        project: ProjectId,
        token: &str,
        used: &str,
    ) -> Result<String, Refusal> {
        let asked = json!({ "token": token, "use": used });
        let taken = self
            .kernel
            .call(by, "taker.take", Some(project), None, asked)
            .await?;
        Ok(serde_json::from_value(taken).unwrap())
    }

    async fn take(&self, token: &str, used: &str) -> Result<String, Refusal> {
        self.take_as(self.person(), self.project, token, used).await
    }

    fn url(&self, token: &str) -> String {
        format!("http://{}/u/{token}", self.address)
    }

    async fn put(&self, token: &str, body: &'static str) -> StatusCode {
        let sent = self.http.put(self.url(token)).body(body).send().await;
        sent.unwrap().status()
    }

    /// What is in the Project's `received/` folder.
    fn received(&self) -> Vec<String> {
        let Ok(files) = std::fs::read_dir(self.data.join("received")) else {
            return Vec::new();
        };
        let mut names: Vec<String> = files
            .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// Sends `head` and then `body` by hand: with `cut`, ends the
    /// connection there, as a device that went away; else reads what the
    /// engine answered.
    async fn by_hand(&self, head: String, body: &[u8], cut: bool) -> String {
        let mut stream = tokio::net::TcpStream::connect(self.address).await.unwrap();
        stream.write_all(head.as_bytes()).await.unwrap();
        let _ = stream.write_all(body).await;
        if cut {
            return String::new();
        }
        let mut said = vec![0; 1024];
        let read =
            tokio::time::timeout(std::time::Duration::from_secs(5), stream.read(&mut said)).await;
        let read = read.unwrap().unwrap();
        String::from_utf8_lossy(&said[..read]).into_owned()
    }
}

async fn make_project(kernel: &Kernel, owner: PersonId, name: &str) -> ProjectId {
    let made = (kernel.call(
        Participant::Person(owner),
        "projects.create",
        None,
        Some(CommandId::new()),
        json!({ "name": name }),
    ))
    .await
    .unwrap();
    serde_json::from_value(made["id"].clone()).unwrap()
}

#[tokio::test]
async fn bytes_sent_up_land_whole_and_are_taken_once_by_their_own_ticket() {
    let world = World::new().await;
    let ticket = world.ticket("attach", 100).await;
    assert_eq!(ticket.token.len(), 64, "256 bits");

    // A page of any origin may send them, as the token is the right.
    let asked = (world.http)
        .request(reqwest::Method::OPTIONS, world.url(&ticket.token))
        .header("origin", "http://100.64.0.1:7777")
        .header("access-control-request-method", "PUT")
        .send()
        .await
        .unwrap();
    assert_eq!(asked.status(), StatusCode::NO_CONTENT);
    assert_eq!(asked.headers()["access-control-allow-origin"], "*");
    assert_eq!(asked.headers()["access-control-allow-methods"], "PUT");

    assert_eq!(
        world.put(&ticket.token, "a picture").await,
        StatusCode::NO_CONTENT
    );
    // Once: the ticket took its bytes.
    assert_eq!(
        world.put(&ticket.token, "another").await,
        StatusCode::NOT_FOUND
    );
    let landed = world.received();
    assert_eq!(landed.len(), 1);
    assert_eq!(landed[0].len(), 64, "a name made by the module: {landed:?}");
    assert!(
        !landed[0].contains(&ticket.token),
        "the token names no file"
    );

    assert_eq!(
        world.take(&ticket.token, "attach").await.unwrap(),
        "a picture"
    );
    assert!(
        world.take(&ticket.token, "attach").await.is_err(),
        "taken once"
    );
    assert_eq!(world.received(), Vec::<String>::new(), "nothing left");

    // Only `PUT` and `OPTIONS` there.
    let got = world
        .http
        .get(world.url(&ticket.token))
        .send()
        .await
        .unwrap();
    assert_eq!(got.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(world.put("not-a-ticket", "x").await, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_ticket_is_taken_only_by_its_project_its_person_and_its_use() {
    let world = World::new().await;
    let ticket = world.ticket("attach", 100).await;

    // Not yet sent: nothing to take.
    assert!(world.take(&ticket.token, "attach").await.is_err());
    assert_eq!(
        world.put(&ticket.token, "mine").await,
        StatusCode::NO_CONTENT
    );

    // Another use, another Project, another participant: each refused,
    // and the ticket stays for its own.
    let refused = world.take(&ticket.token, "keep").await.unwrap_err();
    assert_eq!(refused.code, banda_kernel::Code::NotFound);
    let other = make_project(&world.kernel, world.owner, "Other").await;
    assert!(
        (world
            .take_as(world.person(), other, &ticket.token, "attach")
            .await)
            .is_err(),
        "another Project"
    );
    let agent = Caller::agent(AgentId::new(), world.project);
    assert!(
        (world
            .take_as(agent, world.project, &ticket.token, "attach")
            .await)
            .is_err(),
        "another participant"
    );
    assert_eq!(world.take(&ticket.token, "attach").await.unwrap(), "mine");
}

#[tokio::test]
async fn bytes_past_the_ticket_s_size_or_cut_short_leave_nothing_and_spend_it() {
    let world = World::new().await;

    // Said too large: refused before a byte is read.
    let ticket = world.ticket("keep", 8).await;
    assert_eq!(
        world.put(&ticket.token, "nine bytes").await,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(
        world.put(&ticket.token, "ok").await,
        StatusCode::NOT_FOUND,
        "spent"
    );

    // Sent in pieces with no length, past the size as it comes.
    let ticket = world.ticket("keep", 8).await;
    let head = format!(
        "PUT /u/{} HTTP/1.1\r\nhost: x\r\ntransfer-encoding: chunked\r\n\r\n",
        ticket.token
    );
    let said = world
        .by_hand(head, b"5\r\nhello\r\n5\r\nworld\r\n0\r\n\r\n", false)
        .await;
    assert!(said.starts_with("HTTP/1.1 413"), "{said}");
    assert_eq!(world.received(), Vec::<String>::new());

    // A clean end to a shorter request must not publish a partial file.
    let ticket = world.ticket("keep", 8).await;
    assert_eq!(
        world.put(&ticket.token, "short").await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        world.put(&ticket.token, "12345678").await,
        StatusCode::NOT_FOUND
    );
    assert!(world.received().is_empty());

    // Cut halfway: the connection ends before the length it said.
    let ticket = world.ticket("keep", 100).await;
    let head = format!(
        "PUT /u/{} HTTP/1.1\r\nhost: x\r\ncontent-length: 40\r\n\r\n",
        ticket.token
    );
    world.by_hand(head, b"twenty bytes of forty", true).await;
    // The engine hears the end a moment after.
    for _ in 0..50 {
        if world.received().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(world.received(), Vec::<String>::new(), "no half is left");
    assert!(world.take(&ticket.token, "keep").await.is_err());
}

#[tokio::test]
async fn bytes_not_taken_within_the_hour_go() {
    let world = World::new().await;
    let now = banda_kernel::now_ms();
    world.at.store(now, Ordering::SeqCst);
    let ticket = world.ticket("attach", 100).await;
    assert_eq!(
        world.put(&ticket.token, "left").await,
        StatusCode::NO_CONTENT
    );
    let late = world.ticket("attach", 100).await;

    // Sent at the end of its ticket's hour, they wait the hour after for
    // their module; those not taken go once their hour ends.
    world.at.store(now + HOUR - 1000, Ordering::SeqCst);
    assert_eq!(world.put(&late.token, "late").await, StatusCode::NO_CONTENT);
    assert_eq!(world.received().len(), 2);
    world.at.store(now + HOUR + 1000, Ordering::SeqCst);
    assert_eq!(world.take(&late.token, "attach").await.unwrap(), "late");
    assert_eq!(world.received(), Vec::<String>::new());
    assert!(world.take(&ticket.token, "attach").await.is_err());

    // A ticket past its hour takes no bytes.
    let next = world.ticket("attach", 100).await;
    world.at.store(now + 2 * HOUR + 1000, Ordering::SeqCst);
    assert_eq!(world.put(&next.token, "late").await, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_file_a_restart_left_goes_after_the_hour_and_a_removed_project_takes_nothing() {
    let world = World::new().await;
    let now = banda_kernel::now_ms();
    world.at.store(now, Ordering::SeqCst);
    let folder = world.data.join("received");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("left-by-a-restart"), "old").unwrap();
    world.ticket("attach", 100).await;
    assert_eq!(world.received(), ["left-by-a-restart"], "not yet an hour");
    world.at.store(now + HOUR + 1000, Ordering::SeqCst);
    world.ticket("attach", 100).await;
    assert_eq!(world.received(), Vec::<String>::new());

    // Removed between its ticket and its bytes: its data is not made again.
    let ticket = world.ticket("attach", 100).await;
    let removed = world.kernel.call(
        world.person(),
        "projects.remove",
        None,
        Some(CommandId::new()),
        json!({ "project": world.project }),
    );
    removed.await.unwrap();
    // Windows may refuse to move a removed Project's data away, and the
    // kernel leaves it in place then (#2895): nothing here to hold.
    if world.data.exists() && cfg!(windows) {
        return;
    }
    assert!(!world.data.exists());
    assert_eq!(
        world.put(&ticket.token, "late").await,
        StatusCode::NOT_FOUND
    );
    assert!(!world.data.exists());
}

#[tokio::test]
async fn large_drops_reach_the_projects_files_byte_for_byte() {
    let world = World::new().await;
    for size in [60_775_296usize, 94_433_671] {
        let issued = world
            .kernel
            .call(
                world.person(),
                "bytes.upload",
                Some(world.project),
                None,
                json!({"size": size}),
            )
            .await
            .unwrap();
        let token = issued["token"].as_str().unwrap();
        let mut stream = tokio::net::TcpStream::connect(world.address).await.unwrap();
        let head = format!(
            "PUT /u/{token} HTTP/1.1\r\nhost: x\r\nconnection: close\r\ncontent-length: {size}\r\n\r\n"
        );
        stream.write_all(head.as_bytes()).await.unwrap();
        let block = |i: usize| {
            let mut chunk = vec![i as u8; (size - i * 65536).min(65536)];
            chunk[..8].copy_from_slice(&(i as u64).to_le_bytes());
            chunk
        };
        let blocks = size.div_ceil(65536);
        for i in 0..blocks {
            stream.write_all(&block(i)).await.unwrap();
        }
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 204"), "{answer}");
        let kept = world
            .kernel
            .call(
                world.person(),
                "bytes.keep",
                Some(world.project),
                Some(CommandId::new()),
                json!({"name":"clip.mp4","bytes":token}),
            )
            .await
            .unwrap();
        let path = PathBuf::from(kept["path"].as_str().unwrap());
        assert!(path.starts_with(world.data.join("files")));
        assert!(world.received().is_empty());
        let mut file = tokio::fs::File::open(path).await.unwrap();
        assert_eq!(file.metadata().await.unwrap().len(), size as u64);
        let mut read = vec![0; 65536];
        for i in 0..blocks {
            let expected = block(i);
            let got = &mut read[..expected.len()];
            file.read_exact(got).await.unwrap();
            assert!(got == expected.as_slice(), "block {i} of {size}");
        }
    }
}

#[tokio::test]
async fn a_failed_keep_spends_the_ticket_and_removes_the_upload() {
    let world = World::new().await;
    let ticket = world.ticket("keep", 4).await;
    assert_eq!(
        world.put(&ticket.token, "data").await,
        StatusCode::NO_CONTENT
    );
    std::fs::write(world.data.join("files"), "blocked").unwrap();
    let result = world
        .kernel
        .call(
            world.person(),
            "bytes.keep",
            Some(world.project),
            Some(CommandId::new()),
            json!({"name":"clip.mp4","bytes":ticket.token}),
        )
        .await;
    assert!(result.is_err());
    assert!(world.received().is_empty());
    assert!(world.take(&ticket.token, "keep").await.is_err());
}
