//! Usage through the real kernel and store, on isolated local journals.
mod common;

use banda_harnesses::{Harnesses, HarnessesModule};
use banda_kernel::{Kernel, Participant, PersonId};
use serde_json::{Value, json};
use std::{io::Write, path::Path, sync::Arc};
const DAY: i64 = 86_400_000;

fn stamp(at: i64) -> String {
    rusqlite::Connection::open_in_memory()
        .unwrap()
        .query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%fZ',?1/1000.0,'unixepoch')",
            [at],
            |row| row.get(0),
        )
        .unwrap()
}
fn claude(id: &str, at: i64, input: u64) -> Value {
    json!({"type":"assistant","sessionId":"claude-session","requestId":format!("req-{id}"),"timestamp":stamp(at),"message":{"id":id,"model":"gpt-5","content":[{"type":"text","text":"PRIVATE CONVERSATION"}],"usage":{"input_tokens":input,"cache_read_input_tokens":10,"cache_creation_input_tokens":0,"output_tokens":5}}})
}
fn codex(at: i64, input: u64, cached: u64, output: u64) -> Value {
    json!({"type":"event_msg","timestamp":stamp(at),"payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":input,"cached_input_tokens":cached,"output_tokens":output,"reasoning_output_tokens":3}}}})
}
fn append(path: &Path, value: &Value) {
    writeln!(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap(),
        "{value}"
    )
    .unwrap();
}
fn setup(root: &Path, read: bool) {
    for folder in ["claude/projects/p", "codex/sessions/2026"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let text = format!(
        "[limits]\nread=false\n[usage]\nread={read}\n\n[[harness]]\nid=\"claude\"\nenv={{CLAUDE_CONFIG_DIR={:?}}}\n\n[[harness]]\nid=\"codex\"\nenv={{CODEX_HOME={:?}}}\n\n[[harness]]\nid=\"alias\"\nname=\"Same account\"\ncommand=\"acp\"\ncli={{program=\"claude\",variable=\"CLAUDE_CODE_EXECUTABLE\"}}\nenv={{CLAUDE_CONFIG_DIR={:?}}}\n",
        root.join("claude").to_str().unwrap(),
        root.join("codex").to_str().unwrap(),
        root.join("claude").to_str().unwrap()
    );
    std::fs::write(root.join("harnesses.toml"), text).unwrap();
}
async fn open(root: &Path, owner: PersonId) -> Arc<Kernel> {
    open_with(root, owner).await.0
}
/// With the list its parts tell Usage by what they ran.
async fn open_with(root: &Path, owner: PersonId) -> (Arc<Kernel>, Harnesses) {
    let harnesses = Harnesses::load(&root.join("harnesses.toml")).unwrap();
    let kernel = Kernel::builder(root.join("projects"), root.join("data"), owner)
        .machine(root.join("machine"))
        .module(HarnessesModule::new(harnesses.clone()))
        .open()
        .await
        .unwrap();
    (kernel, harnesses)
}
async fn usage(kernel: &Kernel, owner: PersonId, read: bool) -> Value {
    ask(kernel, owner, json!({"read":read})).await
}
async fn ask(kernel: &Kernel, owner: PersonId, args: Value) -> Value {
    kernel
        .call(
            Participant::Person(owner),
            "harnesses.usage",
            None,
            None,
            args,
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn journals_are_counted_once_across_copies_aliases_reads_and_restarts() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let owner = PersonId::new();
    let kernel = open(root, owner).await;
    let now = banda_kernel::now_ms() - 10_000;
    let cl = root.join("claude/projects/p/one.jsonl");
    let cx = root.join("codex/sessions/2026/one.jsonl");
    append(&cl, &claude("one", now, 100));
    append(&cl, &claude("one", now + 1, 100));
    append(&cl, &claude("old", now - 93 * DAY, 999));
    append(
        &cl,
        &json!({"type":"user","uuid":"prompt-one","sessionId":"claude-session","timestamp":stamp(now),"message":{"content":"PRIVATE PROMPT"}}),
    );
    append(
        &cl,
        &json!({"type":"user","uuid":"tool-result","sessionId":"claude-session","timestamp":stamp(now),"message":{"content":[{"type":"tool_result","content":"PRIVATE TOOL RESULT"}]}}),
    );
    std::fs::copy(&cl, root.join("claude/projects/p/copy.jsonl")).unwrap();
    append(
        &cx,
        &json!({"type":"session_meta","payload":{"id":"codex-session"}}),
    );
    append(
        &cx,
        &json!({"type":"turn_context","payload":{"model":"gpt-5"}}),
    );
    append(&cx, &codex(now, 100, 60, 10));
    append(&cx, &codex(now, 100, 60, 10));
    append(&cx, &codex(now + 1, 150, 80, 20));
    let first = usage(&kernel, owner, true).await;
    assert_eq!(
        first["total"]["tokens"],
        json!({"input":170,"cache_read":90,"cache_write":0,"output":25})
    );
    assert_eq!(first["total"]["requests"], 3);
    assert_eq!(first["total"]["prompts"], 1);
    assert_eq!(first["total"]["sessions"], 2);
    assert_eq!(
        first["reads"].as_array().unwrap().len(),
        3,
        "each entry of a shared folder says when it was read"
    );
    assert_eq!(first["total"]["unpriced"], 0);
    assert_eq!(usage(&kernel, owner, true).await["total"], first["total"]);
    assert!(!first.to_string().contains("PRIVATE"));
    drop(kernel);
    let kernel = open(root, owner).await;
    append(&cx, &codex(now + 2, 200, 90, 30));
    let next = usage(&kernel, owner, true).await;
    assert_eq!(next["total"]["tokens"]["input"], 210);
    assert_eq!(next["total"]["tokens"]["cache_read"], 100);
    assert_eq!(next["total"]["requests"], 4);
    assert_eq!(next["total"]["sessions"], 2);
}

#[tokio::test]
async fn partial_lines_replacements_disabled_reading_and_unpriced_usage_are_explicit() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let owner = PersonId::new();
    let kernel = open(root, owner).await;
    let path = root.join("claude/projects/p/session.jsonl");
    let now = banda_kernel::now_ms() - 1000;
    let value = claude("one", now, 100).to_string();
    let half = value.len() / 2;
    std::fs::write(&path, &value[..half]).unwrap();
    assert_eq!(usage(&kernel, owner, true).await["total"]["requests"], 0);
    writeln!(
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap(),
        "{}",
        &value[half..]
    )
    .unwrap();
    assert_eq!(usage(&kernel, owner, true).await["total"]["requests"], 1);
    let mut unknown = claude("new", now, 5);
    unknown["message"]["model"] = json!("future-model");
    std::fs::write(&path, format!("{unknown}\n")).unwrap();
    let replaced = usage(&kernel, owner, true).await;
    assert_eq!(replaced["total"]["requests"], 1);
    assert_eq!(replaced["total"]["tokens"]["input"], 5);
    assert_eq!(replaced["total"]["unpriced"], 1);
    assert_eq!(replaced["total"]["cost_usd"], 0.0);
    setup(root, false);
    append(&path, &claude("unread", now, 50));
    let off = usage(&kernel, owner, true).await;
    assert_eq!(off["reading"], false);
    assert_eq!(off["total"], replaced["total"]);
    setup(root, true);
    assert_eq!(usage(&kernel, owner, true).await["total"]["requests"], 2);
    let refused = kernel
        .call(
            Participant::Person(owner),
            "harnesses.usage",
            None,
            None,
            json!({"since":0,"read":true}),
        )
        .await;
    assert!(refused.is_err());
}

#[tokio::test]
async fn exact_intervals_and_persistent_malformed_line_warnings() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let owner = PersonId::new();
    let kernel = open(root, owner).await;
    let path = root.join("claude/projects/p/session.jsonl");
    let since = banda_kernel::now_ms() - 5000;
    append(&path, &claude("before", since - 1, 99));
    let mut paid = claude("inside", since, 10);
    paid["costUSD"] = json!(0.25);
    append(&path, &paid);
    append(&path, &claude("after", since + 1000, 99));
    writeln!(
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap(),
        "broken json"
    )
    .unwrap();
    let value = kernel
        .call(
            Participant::Person(owner),
            "harnesses.usage",
            None,
            None,
            json!({"since":since,"until":since+1000,"read":true}),
        )
        .await
        .unwrap();
    assert_eq!(value["total"]["requests"], 1);
    assert_eq!(value["total"]["cost_usd"], 0.25);
    assert_eq!(value["rows"][0]["total"]["tokens"]["input"], 10);
    assert!(!value["reads"][0]["problems"].as_array().unwrap().is_empty());
    let again = usage(&kernel, owner, true).await;
    assert_eq!(value["reads"][0]["problems"], again["reads"][0]["problems"]);
}

#[tokio::test]
async fn a_viewer_reads_the_usage_kept_and_starts_no_scan() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let (first, owner) = (PersonId::new(), PersonId::new());
    drop(open(root, first).await);
    common::let_go(root).await;
    let kernel = open(root, owner).await;
    common::lowered(&kernel, owner, first).await;
    let path = root.join("claude/projects/p/session.jsonl");
    append(&path, &claude("one", banda_kernel::now_ms() - 1000, 100));
    assert_eq!(usage(&kernel, first, true).await["total"]["requests"], 0);
    assert_eq!(usage(&kernel, owner, true).await["total"]["requests"], 1);
    assert_eq!(usage(&kernel, first, true).await["total"]["requests"], 1);
    let refused = kernel
        .call(
            Participant::Person(first),
            "harnesses.usage",
            None,
            None,
            json!({"split_sessions":[],"read":true}),
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code, banda_kernel::Code::Forbidden);
    // Asked by Task it is told the counts, without the Tasks.
    let kept = ask(&kernel, first, json!({"by_task":true})).await;
    assert_eq!(kept["total"]["requests"], 1);
    assert!(kept["rows"][0].get("task").is_none());
}

#[tokio::test]
async fn codex_uses_requests_once_across_reads_and_counts_cache_writes_inside_input() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let owner = PersonId::new();
    let kernel = open(root, owner).await;
    let path = root.join("codex/sessions/2026/astra.jsonl");
    let now = banda_kernel::now_ms() - 10_000;
    append(
        &path,
        &json!({"type":"turn_context","payload":{"model":"gpt-6.3-astra"}}),
    );
    let tokens = json!({"input_tokens":100, "cached_input_tokens":60,
        "cache_write_input_tokens":15, "output_tokens":10, "reasoning_output_tokens":4});
    let request = json!({"type":"token_usage_record", "timestamp":stamp(now),
        "payload":{"response_id":"r1", "usage":tokens}});
    append(&path, &request);
    let first = usage(&kernel, owner, true).await;
    let expected = json!({"input":25,"cache_read":60,"cache_write":15,"output":10});
    assert_eq!(first["total"]["tokens"], expected);
    assert_eq!(first["total"]["requests"], 1);
    assert_eq!(first["total"]["unpriced"], 0);
    assert!((first["total"]["cost_usd"].as_f64().unwrap() - 0.000774).abs() < 1e-10);
    append(&path, &request);
    append(
        &path,
        &json!({"type":"event_msg","timestamp":stamp(now+1),
        "payload":{"type":"token_count","info":{"total_token_usage":tokens,"last_token_usage":tokens}}}),
    );
    assert_eq!(usage(&kernel, owner, true).await["total"], first["total"]);
    append(
        &path,
        &json!({"type":"turn_context","payload":{"model":"gpt-6.2-astra"}}),
    );
    let mut next = codex(now + 2, 200, 120, 20);
    next["payload"]["info"]["total_token_usage"]["cache_write_input_tokens"] = json!(30);
    append(&path, &next);
    let both = usage(&kernel, owner, true).await;
    assert_eq!(both["total"]["requests"], 2);
    assert_eq!(both["total"]["unpriced"], 0);
    assert_eq!(both["rows"].as_array().unwrap().len(), 2);
    for row in both["rows"].as_array().unwrap() {
        assert_eq!(row["total"]["tokens"], expected);
    }
}

#[tokio::test]
async fn claude_skips_local_placeholders_and_counts_advisor_calls_once() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let owner = PersonId::new();
    let kernel = open(root, owner).await;
    let path = root.join("claude/projects/p/advisor.jsonl");
    let now = banda_kernel::now_ms() - 1000;
    let mut local = claude("placeholder", now, 0);
    local["message"]["model"] = json!("<synthetic>");
    append(&path, &local);
    let mut turn = claude("one", now, 20);
    turn["message"]["usage"]["iterations"] = json!([
        {"type":"message","input_tokens":20},
        {"type":"advisor_message","model":"claude-opus-4-6","input_tokens":3,"output_tokens":7}
    ]);
    append(&path, &turn);
    append(&path, &turn);
    let result = usage(&kernel, owner, true).await;
    assert_eq!(result["total"]["requests"], 2);
    assert_eq!(
        result["total"]["tokens"],
        json!({"input":23,"cache_read":10,"cache_write":0,"output":12})
    );
    assert_eq!(result["total"]["unpriced"], 0);
    assert_eq!(result["total"]["sessions"], 1);
}

#[tokio::test]
async fn codex_fork_inherits_the_parent_history_without_charging_it_again() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let owner = PersonId::new();
    let kernel = open(root, owner).await;
    let now = banda_kernel::now_ms() - 20_000;
    let folder = root.join("codex/sessions/2026");
    let request = |id: &str, at: i64| {
        json!({"type":"token_usage_record","timestamp":stamp(at),
        "payload":{"response_id":id,"usage":{"input_tokens":60,"output_tokens":5}}})
    };
    let parent = folder.join("parent.jsonl");
    append(
        &parent,
        &json!({"type":"session_meta","payload":{"id":"parent"}}),
    );
    append(&parent, &request("r1", now));
    for (name, origin) in [
        ("fork", json!({"forked_from_id":"parent"})),
        (
            "child",
            json!({"source":{"subagent":{"thread_spawn":{"parent_thread_id":"parent"}}}}),
        ),
    ] {
        let path = folder.join(format!("{name}.jsonl"));
        let mut meta = origin;
        meta["id"] = json!(name);
        append(
            &path,
            &json!({"type":"session_meta","timestamp":stamp(now+1000),"payload":meta}),
        );
        append(
            &path,
            &json!({"type":"event_msg","timestamp":stamp(now+1001),"payload":{"type":"task_started"}}),
        );
        append(&path, &request("r1", now + 1001));
        append(&path, &codex(now + 1002, 60, 0, 5));
        append(
            &path,
            &json!({"type":"session_meta","payload":{"id":"parent"}}),
        );
        assert_eq!(
            usage(&kernel, owner, true).await["total"]["requests"],
            if name == "fork" { 1 } else { 2 }
        );
        append(
            &path,
            &json!({"type":"event_msg","timestamp":stamp(now+5000),"payload":{"type":"task_started"}}),
        );
        append(&path, &request(name, now + 6000));
    }
    let counted = usage(&kernel, owner, true).await;
    assert_eq!(counted["total"]["requests"], 3);
    assert_eq!(counted["total"]["sessions"], 3);
    assert_eq!(counted["total"]["prompts"], 2);
    assert_eq!(counted["total"]["tokens"]["input"], 180);
}

#[tokio::test]
async fn copies_share_opaque_keys_but_their_continuations_are_distinct() {
    let owner = PersonId::new();
    let now = banda_kernel::now_ms() - 10_000;
    let mut keys = Vec::new();
    for machine in ["left", "right"] {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        setup(root, true);
        let kernel = open(root, owner).await;
        let path = root.join(format!("claude/projects/p/{machine}.jsonl"));
        append(&path, &claude("copied", now, 12));
        append(&path, &claude(machine, now, 23));
        // Even a matching session ID must not join different Harnesses.
        let other = root.join("codex/sessions/2026/other.jsonl");
        append(
            &other,
            &json!({"type":"session_meta","payload":{"id":"claude-session"}}),
        );
        append(&other, &codex(now, 7, 0, 3));
        let ordinary = usage(&kernel, owner, true).await;
        assert!(ordinary["rows"][0].get("session").is_none());
        let index = kernel
            .call(
                Participant::Person(owner),
                "harnesses.usage",
                None,
                None,
                json!({"split_sessions":[]}),
            )
            .await
            .unwrap();
        assert_eq!(index["total"], ordinary["total"]);
        let rows = index["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row.get("record").is_none()));
        assert_ne!(rows[0]["session"], rows[1]["session"]);
        let session =
            rows.iter().find(|row| row["harness"] == "claude").unwrap()["session"].clone();
        assert_eq!(session.as_str().unwrap().len(), 22);
        let details = kernel
            .call(
                Participant::Person(owner),
                "harnesses.usage",
                None,
                None,
                json!({"split_sessions":[session, session]}),
            )
            .await
            .unwrap();
        let rows = details["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(details["total"]["requests"], 2);
        assert_eq!(details["total"]["sessions"], 1);
        assert!(rows.iter().all(|row| row["session"] == session));
        for forbidden in [
            "PRIVATE",
            "claude-session",
            "req-copied",
            "jsonl",
            root.to_str().unwrap(),
        ] {
            assert!(!index.to_string().contains(forbidden));
            assert!(!details.to_string().contains(forbidden));
        }
        let key = |n| {
            rows.iter()
                .find(|row| row["total"]["tokens"]["input"] == n)
                .unwrap()["record"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        keys.push((session, key(12_u64), key(23_u64)));
        let refused = kernel
            .call(
                Participant::Person(owner),
                "harnesses.usage",
                None,
                None,
                json!({"split_sessions":["claude-session"]}),
            )
            .await
            .unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Invalid);
    }
    assert_eq!(keys[0].0, keys[1].0);
    assert_eq!(keys[0].1, keys[1].1);
    assert_ne!(keys[0].2, keys[1].2);
    assert_ne!(keys[0].1, keys[0].2);
}

/// Two accounts of one Harness can keep one folder of journals. What Banda
/// ran is the account's and the Task's it ran for, from the moment the
/// session changed hands, and a sub-agent's is its root's. The rest is
/// nobody's by name, and known later, it is counted right with no reading.
#[tokio::test]
async fn a_shared_folders_usage_is_the_accounts_and_tasks_that_ran_it() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let owner = PersonId::new();
    let (kernel, harnesses) = open_with(root, owner).await;
    // Inside one hour, so the ledger tells the two sides of the change.
    let hour = (banda_kernel::now_ms() / 3_600_000 - 2) * 3_600_000;
    let at = |minute: i64| hour + minute * 60_000;
    let path = root.join("claude/projects/p/one.jsonl");
    append(&path, &claude("first", at(10), 1));
    append(&path, &claude("second", at(40), 20));
    let mut outside = claude("outside", at(20), 300);
    outside["sessionId"] = json!("a-terminals");
    append(&path, &outside);
    let codex_file = |name: &str, meta: Value, input: u64| {
        let path = root.join(format!("codex/sessions/2026/{name}.jsonl"));
        append(
            &path,
            &json!({"type":"session_meta","timestamp":stamp(at(0)),"payload":meta}),
        );
        append(
            &path,
            &json!({"type":"token_usage_record","timestamp":stamp(at(30)),
            "payload":{"response_id":name,"usage":{"input_tokens":input,"output_tokens":1}}}),
        );
    };
    codex_file("root", json!({"id":"root","session_id":"root"}), 4000);
    codex_file("sub", json!({"id":"sub","session_id":"root"}), 50000);

    let project = banda_kernel::ProjectId::new();
    let ran = |account: &str, session: &str, task: &str, since: i64| {
        harnesses.ran(banda_harnesses::usage::Ran {
            account: account.into(),
            session: session.into(),
            project,
            task: Some(task.into()),
            since,
        });
    };
    let inputs = |answer: &Value| {
        let mut rows: Vec<(String, String, bool, u64)> = (answer["rows"].as_array().unwrap())
            .iter()
            .map(|row| {
                (
                    row["harness"].as_str().unwrap().into(),
                    row["task"]["id"].as_str().unwrap_or("").into(),
                    row["outside"] == true,
                    row["total"]["tokens"]["input"].as_u64().unwrap(),
                )
            })
            .collect();
        rows.sort();
        rows
    };
    let ask = async |args: Value| ask(&kernel, owner, args).await;
    let row = |harness: &str, task: &str, outside, input| {
        (harness.to_owned(), task.to_owned(), outside, input)
    };

    // Nothing is known yet: the folder's two entries are not told apart,
    // Codex's is alone in its own.
    let first = ask(json!({"read":true})).await;
    assert_eq!(
        inputs(&first),
        [row("claude", "", true, 321), row("codex", "", false, 54000)]
    );
    assert_eq!(first["reads"].as_array().unwrap().len(), 3);

    // A turn that starts while what ran before is still told waits for it.
    let telling = harnesses.tells();
    ran("alias", "claude-session", "t1", at(35));
    assert_eq!(inputs(&ask(json!({"read":true})).await), inputs(&first));
    ran("claude", "claude-session", "t1", at(5));
    ran("codex", "root", "t2", at(1));
    // Said again at each turn, it is no change.
    ran("codex", "root", "t2", at(25));
    drop(telling);
    let told = ask(json!({"read":true})).await;
    assert_eq!(
        inputs(&told),
        [
            row("alias", "", false, 20),
            row("claude", "", false, 1),
            row("claude", "", true, 300),
            row("codex", "", false, 54000),
        ]
    );
    assert_eq!(told["total"], first["total"]);
    let tasks = [
        row("alias", "t1", false, 20),
        row("claude", "", true, 300),
        row("claude", "t1", false, 1),
        row("codex", "t2", false, 54000),
    ];
    let by_task = ask(json!({"by_task":true})).await;
    assert_eq!(inputs(&by_task), tasks);
    let of = by_task["rows"].as_array().unwrap().iter();
    assert!(
        of.filter_map(|row| row.get("task"))
            .all(|task| task["project"] == json!(project))
    );

    // By session, and by its records.
    let index = ask(json!({"split_sessions":[]})).await;
    assert_eq!(index["total"], first["total"]);
    let key = (index["rows"].as_array().unwrap().iter())
        .find(|row| row["harness"] == "alias")
        .unwrap()["session"]
        .clone();
    let records = ask(json!({"split_sessions":[key]})).await;
    assert_eq!(
        inputs(&records),
        [row("alias", "t1", false, 20), row("claude", "t1", false, 1)]
    );
}

/// Gives the second account a folder of its own.
fn apart(root: &Path) -> std::path::PathBuf {
    let toml = root.join("harnesses.toml");
    let text = std::fs::read_to_string(&toml).unwrap();
    let second = root.join("second");
    std::fs::create_dir_all(second.join("projects/p")).unwrap();
    let (before, alias) = text.split_once("id=\"alias\"").unwrap();
    // As TOML has them, where a Windows path has its `\` escaped.
    let quoted = |path: &Path| format!("{:?}", path.to_str().unwrap());
    let alias = alias.replace(&quoted(&root.join("claude")), &quoted(&second));
    std::fs::write(&toml, format!("{before}id=\"alias\"{alias}")).unwrap();
    second
}

/// A session that goes on with an account of a folder of its own takes its
/// transcript there: what stands in both folders is one request each, of
/// who ran it.
#[tokio::test]
async fn a_session_copied_into_another_accounts_folder_counts_once() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let second = apart(root);
    let owner = PersonId::new();
    let (kernel, harnesses) = open_with(root, owner).await;
    let now = banda_kernel::now_ms() - 20_000;
    let first = root.join("claude/projects/p/one.jsonl");
    let copy = second.join("projects/p/one.jsonl");
    append(&first, &claude("a", now, 100));
    std::fs::copy(&first, &copy).unwrap();
    append(&copy, &claude("b", now + 10_000, 7));
    for (account, since) in [("claude", now - 1000), ("alias", now + 5000)] {
        harnesses.ran(banda_harnesses::usage::Ran {
            account: account.into(),
            session: "claude-session".into(),
            project: banda_kernel::ProjectId::new(),
            task: None,
            since,
        });
    }
    let counted = usage(&kernel, owner, true).await;
    assert_eq!(counted["total"]["requests"], 2);
    assert_eq!(counted["total"]["sessions"], 1);
    let of = |id: &str| {
        let rows = counted["rows"].as_array().unwrap();
        let row = rows.iter().find(|row| row["harness"] == id).unwrap();
        row["total"]["tokens"]["input"].clone()
    };
    assert_eq!((of("claude"), of("alias")), (json!(100), json!(7)));
}

/// A copy that counts can be in the folder of an account that is off now:
/// the other folder has the session all the same.
#[tokio::test]
async fn a_copy_still_counts_as_the_first_folders_account_is_turned_off() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    setup(root, true);
    let second = apart(root);
    let owner = PersonId::new();
    let kernel = open(root, owner).await;
    let first = root.join("claude/projects/p/one.jsonl");
    append(&first, &claude("a", banda_kernel::now_ms() - 20_000, 100));
    std::fs::copy(&first, second.join("projects/p/one.jsonl")).unwrap();
    let counted = usage(&kernel, owner, true).await;
    assert_eq!(counted["rows"][0]["harness"], "claude");

    let toml = root.join("harnesses.toml");
    let text = std::fs::read_to_string(&toml).unwrap();
    let off = text.replacen("id=\"claude\"", "id=\"claude\"\nenabled=false", 1);
    std::fs::write(&toml, off).unwrap();
    let after = usage(&kernel, owner, true).await;
    assert_eq!(after["total"], counted["total"]);
    assert_eq!(after["rows"][0]["harness"], "alias");
}
