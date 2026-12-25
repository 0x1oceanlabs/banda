use super::*;
use crate::socket::{next, say};
use banda_kernel::api::OwnerSecret;

/// What a program of an Agent's left open in a member's turn, a stream and
/// a Project's log, ends as the owner's turn starts in the same Task,
/// though the Agent calls nothing in it; not as the member's next one does.
#[test]
fn what_an_agent_has_open_ends_as_another_persons_turn_starts_in_its_task() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    let ann = PersonId::new();
    roles::write_role(&root.join(".machine"), owner, ann, json!("member"));

    runtime().block_on(async {
        let shells = root.join("shells.json");
        let fake = harnesses_with(&[("FAKE_AGENT_SHELLS", shells.to_str().unwrap())]);
        let agents = Agents::new(fake).piped(Pipe {
            program: PathBuf::from("/bin/banda"),
            engine: "ws://127.0.0.1:4000/ws".to_owned(),
            facts: "# Banda",
            named: None,
        });
        let world = opened_with(root, owner, project, agents).await;
        let hers = Participant::Person(ann);
        let sent = world.write(hers, None, "hello").await.unwrap();
        world.ended(&sent).await;
        let task = sent["task"].clone();

        let told: Value = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let owners = OwnerSecret {
            secret: "the owner's".to_owned(),
            owner,
        };
        let app = banda_kernel::api::router(world.kernel.clone(), owners, "test");
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let (mut socket, _) = (tokio_tungstenite::connect_async(format!("ws://{address}/ws")))
            .await
            .unwrap();
        for frame in [
            json!({ "type": "hello", "protocol": 1, "token": told["session"]["BANDA_TOKEN"] }),
            json!({
                "type": "stream", "id": 1, "project": project, "method": "agents.touching",
                "params": {}
            }),
            json!({
                "type": "subscribe", "id": 2, "project": project, "after": 0,
                "filter": { "kinds": ["turn.started"] }
            }),
        ] {
            say(&mut socket, frame).await;
        }
        assert_eq!(next(&mut socket).await["type"], "welcome");
        let mut heard = Vec::new();
        for _ in 0..4 {
            heard.push(next(&mut socket).await);
        }
        let heard = |what: &dyn Fn(&Value) -> bool| heard.iter().any(what);
        assert!(heard(&|said| said["ok"]["stream"] == 1));
        assert!(heard(&|said| said["type"] == "piece"));
        assert!(heard(&|said| said["ok"]["subscription"] == 2));
        assert!(heard(&|said| said["event"]["kind"] == "turn.started"));

        // Hers again: it hears that it started, and goes on.
        let again = world.write(hers, Some(&task), "hello again").await;
        world.ended(&again.unwrap()).await;
        assert_eq!(next(&mut socket).await["event"]["kind"], "turn.started");
        // The owner's: it is told nothing more, but why.
        let mine = world
            .write(world.person(), Some(&task), "hello, says he")
            .await;
        world.ended(&mine.unwrap()).await;
        let mut ended = [next(&mut socket).await, next(&mut socket).await];
        ended.sort_by_key(|said| said["id"].as_u64());
        let why = "This stream was opened for another person. Open it again.";
        for (said, id) in ended.iter().zip([1, 2]) {
            let is = json!({
                "type": "result", "id": id, "error": { "code": "forbidden", "message": why }
            });
            assert_eq!(*said, is);
        }
    });
}
