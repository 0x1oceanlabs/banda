//! A Harness's setup through the kernel, as a window runs it (ADR 0140),
//! with a stand-in of its vendor's installer: the engine runs the steps
//! to their end with no call waiting, a step is done when the engine
//! finds it so, and one that fails says why and stops the rest.
// Its installer is a line of `sh`, which Windows has not.
#![cfg(unix)]

mod common;

use banda_environments::Local;
use banda_harnesses::{Harnesses, HarnessesModule};
use banda_kernel::{Kernel, Participant, PersonId};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// The kernel with one Codex whose CLI is `root/codex`, not there yet, and
/// whose adapter is no program; `line` is its installer.
async fn open(root: &Path, owner: PersonId, line: &str) -> Arc<Kernel> {
    // Git is there, whatever this computer has.
    let git = root.join("harnesses.toml");
    open_with(root, owner, line, &git, "true").await
}

/// The same, with Git at `git` and installed by `installs`.
async fn open_with(
    root: &Path,
    owner: PersonId,
    line: &str,
    git: &Path,
    installs: &str,
) -> Arc<Kernel> {
    let path = root.join("harnesses.toml");
    let text = format!(
        "[usage]\nread = false\n\n[limits]\nread = false\n\n\
         [[harness]]\nid = \"codex\"\ncommand = {:?}\n\
         env = {{ CODEX_HOME = {:?} }}\n\
         cli = {{ program = {:?}, variable = \"CODEX_PATH\" }}\n\n\
         [[harness]]\nid = \"fake\"\nname = \"Fake\"\ncommand = \"acp\"\n",
        root.join("no-adapter").display().to_string(),
        root.join("profile").display().to_string(),
        root.join("codex").display().to_string()
    );
    std::fs::write(&path, text).unwrap();
    let harnesses = Harnesses::load(&path).unwrap();
    Kernel::builder(root.join("projects"), root.join("data"), owner)
        .machine(root.join("machine"))
        .environment(Local)
        .module(
            HarnessesModule::new(harnesses)
                .installing_with("codex", line)
                .installing_with("git", installs)
                .installing_with("git-at", &git.display().to_string()),
        )
        .open()
        .await
        .unwrap()
}

async fn ask(
    kernel: &Kernel,
    owner: PersonId,
    method: &str,
    harness: &str,
) -> Result<Value, String> {
    let person = Participant::Person(owner);
    let call = kernel.call(person, method, None, None, json!({ "harness": harness }));
    call.await.map_err(|refused| refused.message)
}

/// The setup once the engine no longer runs it.
async fn ended(kernel: &Kernel, owner: PersonId) -> Value {
    for _ in 0..1000 {
        let now = ask(kernel, owner, "harnesses.setup", "codex")
            .await
            .unwrap();
        if now["running"] == false {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the setup did not end");
}

fn states(setup: &Value) -> Vec<&str> {
    let steps = setup["steps"].as_array().unwrap();
    steps
        .iter()
        .map(|step| step["state"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn a_setup_installs_with_no_call_waiting_then_stops_at_the_step_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let cli = root.path().join("codex");
    let line = format!(
        "echo fetching codex; printf '#!/bin/sh\\necho codex-cli 0.166.0\\n' > {0:?}; chmod +x {0:?}",
        cli.display().to_string()
    );
    let kernel = open(root.path(), owner, &line).await;

    let before = ask(&kernel, owner, "harnesses.setup", "codex")
        .await
        .unwrap();
    assert_eq!(before["name"], "Codex");
    assert_eq!(states(&before), ["done", "waiting", "waiting"]);
    assert_eq!(before["steps"][1]["says"], "The Agent itself, from OpenAI");
    assert_eq!(before["running"], false);
    assert_eq!(before["ready"], false);
    // One with no steps is its Person's to set up: ready, as far as Banda
    // can tell.
    let own = ask(&kernel, owner, "harnesses.setup", "fake")
        .await
        .unwrap();
    assert_eq!(own["steps"], json!([]));
    assert_eq!(own["ready"], true);

    let started = ask(&kernel, owner, "harnesses.setup_start", "codex")
        .await
        .unwrap();
    assert_eq!(started["running"], true);

    // Its CLI is found, so the first step is done; its adapter does not
    // start, so the sign-in fails and says why.
    let after = ended(&kernel, owner).await;
    assert_eq!(states(&after), ["done", "done", "failed"]);
    assert!(after["output"].as_str().unwrap().contains("fetching codex"));
    assert!(after["steps"][2]["note"].is_string());
    assert!(cli.exists());

    // Asked again, what stopped it is still said, and the install is done.
    let again = ask(&kernel, owner, "harnesses.setup", "codex")
        .await
        .unwrap();
    assert_eq!(states(&again), ["done", "done", "failed"]);
}

#[tokio::test]
async fn an_installer_that_installs_nothing_fails_its_step_and_one_stopped_fails_none() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner, "echo nothing to do").await;
    ask(&kernel, owner, "harnesses.setup_start", "codex")
        .await
        .unwrap();
    let after = ended(&kernel, owner).await;
    assert_eq!(states(&after), ["done", "failed", "waiting"]);
    let note = after["steps"][1]["note"].as_str().unwrap();
    assert!(note.contains("still not on this computer"), "{note}");

    // Stopped by the Person, the step did not finish, and says so.
    let root = tempfile::tempdir().unwrap();
    let kernel = open(root.path(), owner, "echo slow; sleep 30").await;
    ask(&kernel, owner, "harnesses.setup_start", "codex")
        .await
        .unwrap();
    let twice = ask(&kernel, owner, "harnesses.setup_start", "codex").await;
    assert!(twice.unwrap_err().contains("is being set up already"));
    ask(&kernel, owner, "harnesses.setup_cancel", "codex")
        .await
        .unwrap();
    let after = ended(&kernel, owner).await;
    assert_eq!(states(&after), ["done", "failed", "waiting"]);
    assert_eq!(after["steps"][1]["note"], "It was stopped.");
}

#[tokio::test]
async fn a_harness_banda_does_not_know_has_no_steps_and_is_not_set_up() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner, "true").await;
    let fake = ask(&kernel, owner, "harnesses.setup", "fake")
        .await
        .unwrap();
    assert_eq!(fake["steps"], json!([]));
    let refused = ask(&kernel, owner, "harnesses.setup_start", "fake").await;
    assert!(
        refused
            .unwrap_err()
            .contains("does not know how Fake is set up")
    );
}

/// The kernel with a Git that is not there, and does not install.
async fn with_no_git(root: &Path, owner: PersonId, line: &str) -> Arc<Kernel> {
    let git = root.join("git");
    open_with(root, owner, line, &git, "echo no git for you; exit 1").await
}

#[tokio::test]
async fn a_git_that_does_not_install_fails_its_step_and_holds_back_no_other() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let cli = root.path().join("codex").display().to_string();
    let line =
        format!("printf '#!/bin/sh\\necho codex-cli 0.166.0\\n' > {cli:?}; chmod +x {cli:?}");
    let kernel = with_no_git(root.path(), owner, &line).await;
    ask(&kernel, owner, "harnesses.setup_start", "codex")
        .await
        .unwrap();
    let after = ended(&kernel, owner).await;
    assert_eq!(states(&after), ["failed", "done", "failed"]);
    // Its words say why, and that the Agent works without it (#3359).
    let note = after["steps"][0]["note"].as_str().unwrap();
    assert!(note.contains("works without it"), "{note}");
}

fn program(path: &Path, script: &str) {
    std::fs::write(path, script).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(path, mode).unwrap();
}

#[tokio::test]
async fn multi_provider_clis_need_no_single_provider_login() {
    for id in ["opencode", "goose"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let owner = PersonId::new();
        let cli = root.join(id);
        program(&cli, "#!/bin/sh\n[ \"$1\" = --version ] && echo 2.6.7\n");
        let path = root.join("harnesses.toml");
        std::fs::write(&path, format!(
        "[[harness]]\nid = '{id}'\ncommand = {cli:?}\nargs = ['acp']\ncli = {{ program = {cli:?}, variable = '' }}\n"
    )).unwrap();
        let kernel = Kernel::builder(root.join("projects"), root.join("data"), owner)
            .machine(root.join("machine"))
            .environment(Local)
            .module(HarnessesModule::new(Harnesses::load(&path).unwrap()))
            .open()
            .await
            .unwrap();
        let setup = ask(&kernel, owner, "harnesses.setup", id).await.unwrap();
        assert_eq!(setup["ready"], true);
        assert_eq!(setup["steps"].as_array().unwrap().len(), 2);
    }
}

/// Grok only reports authentication at startup. The same running
/// process cannot see a sign-in or sign-out in another terminal.
#[tokio::test]
async fn grok_status_sees_an_external_sign_in_and_sign_out() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let owner = PersonId::new();
    let grok = root.join("grok");
    let status = root.join("grok.status");
    let script = r#"#!/bin/sh
if [ "$1" = "--version" ]; then echo grok 1.0.112; exit 0; fi
IFS= read -r request
id=$(printf '%s' "$request" | sed -En 's/.*"id":("[^"]+"|[0-9]+).*/\1/p')
[ -n "$id" ] || exit 1
printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{},"_meta":{"defaultAuthMethodId":%s}}}\n' "$id" "$(cat "$0.status")"
cat >/dev/null
"#;
    program(&grok, script);
    let path = root.join("harnesses.toml");
    let text = format!(
        "[usage]\nread = false\n[limits]\nread = false\n[[harness]]\nid = \"grok\"\ncommand = {grok:?}\ncli = {{ program = {grok:?}, variable = \"\" }}\n"
    );
    std::fs::write(&path, text).unwrap();
    let kernel = Kernel::builder(root.join("projects"), root.join("data"), owner)
        .machine(root.join("machine"))
        .environment(Local)
        .module(HarnessesModule::new(Harnesses::load(&path).unwrap()))
        .open()
        .await
        .unwrap();
    for (method, signed) in [("null", false), (r#""grok.com""#, true), ("null", false)] {
        std::fs::write(&status, method).unwrap();
        let reply = ask(&kernel, owner, "harnesses.account_status", "grok")
            .await
            .unwrap();
        assert_eq!(reply["signed_in_as"]["signed_in"], signed);
    }
}

// An ACP adapter that declares a sign-in report and optionally sends it.
fn adapter(root: &Path, report: &str) {
    let script = r#"#!/bin/sh
IFS= read -r request
id=$(printf '%s' "$request" | sed -En 's/.*"id":("[^"]+"|[0-9]+).*/\1/p')
[ -n "$id" ] || exit 1
printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"authMethods":[{"id":"chat-gpt","name":"Browser"}],"agentCapabilities":{"_meta":{"authStatus":{}}}}}\n' "$id"
if [ -n 'REPORT' ]; then
  printf '%s\n' '{"jsonrpc":"2.0","method":"_auth/status_update","params":{"authStatus":{"kind":"REPORT","label":"Test"}}}'
fi
cat >/dev/null
"#;
    program(&root.join("no-adapter"), &script.replace("REPORT", report));
}

#[tokio::test]
async fn a_missing_adapter_is_not_ready_and_a_new_check_can_confirm_sign_in() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    program(
        &root.path().join("codex"),
        "#!/bin/sh\necho codex-cli 0.166.0\n",
    );
    let kernel = open(root.path(), owner, "true").await;
    let check = || ask(&kernel, owner, "harnesses.setup", "codex");
    let before = check().await.unwrap();
    assert_eq!(before["ready"], false);
    assert_eq!(before["sign_in_unknown"], true);
    assert_eq!(states(&before), ["done", "done", "waiting"]);

    adapter(root.path(), "account");
    let after = check().await.unwrap();
    assert_eq!(after["ready"], true);
    assert_eq!(after["sign_in_unknown"], false);
    assert_eq!(states(&after), ["done", "done", "done"]);
}

#[tokio::test]
async fn a_report_that_times_out_is_distinct_from_a_sign_out() {
    for (report, unknown) in [("", true), ("none", false)] {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        program(
            &root.path().join("codex"),
            "#!/bin/sh\necho codex-cli 0.166.0\n",
        );
        adapter(root.path(), report);
        let kernel = open(root.path(), owner, "true").await;
        let watch = kernel.stream(
            Participant::Person(owner),
            "harnesses.setup_watch",
            None,
            json!({"harness":"codex"}),
        );
        // A missing report waits six seconds. Opening must not wait for it.
        let mut stream = tokio::time::timeout(Duration::from_secs(3), watch)
            .await
            .unwrap()
            .unwrap();
        let found = stream.recv().await.unwrap();
        assert_eq!(found["sign_in_unknown"], unknown, "{found}");
        assert_eq!(found["ready"], false);
        // The adapter only reports once. Signing in outside Banda must
        // be visible on a new check, even with its former process alive.
        adapter(root.path(), "account");
        let next = ask(&kernel, owner, "harnesses.setup", "codex")
            .await
            .unwrap();
        assert_eq!(next["ready"], true, "{next}");
    }
}

#[tokio::test]
async fn a_ready_harness_tries_its_history_again_alone_and_asks_no_sign_in() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    program(
        &root.path().join("codex"),
        "#!/bin/sh\necho codex-cli 0.166.0\n",
    );
    adapter(root.path(), "account");
    let kernel = with_no_git(root.path(), owner, "true").await;
    let before = ask(&kernel, owner, "harnesses.setup", "codex")
        .await
        .unwrap();
    assert_eq!(before["ready"], true);
    assert_eq!(states(&before), ["waiting", "done", "done"]);
    ask(&kernel, owner, "harnesses.setup_start", "codex")
        .await
        .unwrap();
    let after = ended(&kernel, owner).await;
    assert_eq!(states(&after), ["failed", "done", "done"]);
    assert!(after["login"].is_null());
}

/// What a step printed, as a sign-in's link, is the machine's admin's to
/// read (#3418): a member reads how the setup stands without it. To look
/// starts the Harness, so a viewer reads none.
#[tokio::test]
async fn a_member_reads_where_a_setup_stands_and_not_what_its_step_printed() {
    let root = tempfile::tempdir().unwrap();
    let (first, owner) = (PersonId::new(), PersonId::new());
    let line = "echo open https://sign-in.example/code; exit 1";
    // A member from before: the one who had the machine first.
    drop(open(root.path(), first, line).await);
    common::let_go(root.path()).await;
    let kernel = open(root.path(), owner, line).await;
    common::stands(&kernel, owner, first, "member").await;
    let member =
        banda_kernel::Caller::from(Participant::Person(first)).on(banda_kernel::DeviceId::new());
    let refused = kernel
        .call(
            member,
            "harnesses.setup_start",
            None,
            None,
            json!({"harness":"codex"}),
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code, banda_kernel::Code::Forbidden);

    ask(&kernel, owner, "harnesses.setup_start", "codex")
        .await
        .unwrap();
    let admins = ended(&kernel, owner).await;
    assert!(
        admins["output"]
            .as_str()
            .unwrap()
            .contains("sign-in.example")
    );
    let read = ask(&kernel, first, "harnesses.setup", "codex")
        .await
        .unwrap();
    assert_eq!(states(&read), states(&admins));
    assert_eq!(read["output"], "", "{read}");
    // Why a step failed may quote what it printed.
    let why = |setup: &Value| {
        let steps = setup["steps"].as_array().unwrap();
        let failed = steps.iter().find(|step| step["state"] == "failed");
        failed.unwrap()["note"].is_string()
    };
    assert!(why(&admins) && !why(&read), "{admins} {read}");
    let of = json!({ "harness": "codex" });
    for (who, printed) in [(owner, true), (first, false)] {
        let who = Participant::Person(who);
        let heard = kernel.stream(who, "harnesses.setup_watch", None, of.clone());
        let now = heard.await.unwrap().recv().await.unwrap();
        let output = now["output"].as_str().unwrap();
        assert_eq!(output.contains("sign-in.example"), printed, "{now}");
    }
    common::lowered(&kernel, owner, first).await;
    let refused = ask(&kernel, first, "harnesses.setup", "codex").await;
    assert!(refused.unwrap_err().contains("viewer"));
    let who = Participant::Person(first);
    let refused = kernel.stream(who, "harnesses.setup_watch", None, of).await;
    assert_eq!(refused.unwrap_err().code, banda_kernel::Code::Forbidden);
}

/// A fresh installation on the Project's machine. Its adapter offers
/// only browser login. The CLI itself supplies the device flow.
#[tokio::test]
async fn setup_from_another_device_uses_the_account_pages_device_code_and_can_stop() {
    use banda_kernel::{Caller, DeviceId};

    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let device = DeviceId::new();
    let other = || Caller::from(Participant::Person(owner)).on(device);
    adapter(root.path(), "none");
    let cli = root.path().join("codex");
    let line = format!(
        r#"cat > {0:?} <<'END'
#!/bin/sh
if [ "$1" = "--version" ]; then echo codex-cli 0.166.0; exit 0; fi
[ "$*" = "login --device-auth" ] || exit 1
echo waiting-for-device
read -r reply
END
chmod +x {0:?}"#,
        cli.display().to_string()
    );
    let member = PersonId::new();
    drop(open(root.path(), member, &line).await);
    common::let_go(root.path()).await;
    let kernel = open(root.path(), owner, &line).await;
    common::stands(&kernel, owner, member, "member").await;
    let of = json!({"harness":"codex"});
    let mut watch = kernel
        .stream(other(), "harnesses.setup_watch", None, of.clone())
        .await
        .unwrap();
    let first = watch.recv().await.unwrap();
    assert_eq!(states(&first), ["done", "waiting", "waiting"]);
    kernel
        .call(other(), "harnesses.setup_start", None, None, of.clone())
        .await
        .unwrap();
    let waiting = async {
        loop {
            let now = watch.recv().await.unwrap();
            if now["running"] == false
                || now["output"]
                    .as_str()
                    .unwrap()
                    .contains("waiting-for-device")
            {
                break now;
            }
        }
    };
    let now = tokio::time::timeout(Duration::from_secs(15), waiting)
        .await
        .unwrap();
    assert_eq!(now["running"], true, "{now}");
    assert!(now["login"].is_string());
    assert_eq!(now["device_login"], true);
    let limited = ask(&kernel, member, "harnesses.setup", "codex")
        .await
        .unwrap();
    assert_eq!(limited["running"], true);
    assert_eq!(states(&limited), ["done", "done", "running"]);
    assert!(limited["device_login"].is_null());
    assert!(limited["login"].is_null());
    assert_eq!(limited["output"], "");
    let login = kernel
        .call(
            other(),
            "harnesses.login_status",
            None,
            None,
            json!({"login":now["login"]}),
        )
        .await
        .unwrap();
    assert_eq!(login["device_login"], true);
    let status = kernel
        .call(other(), "harnesses.account_status", None, None, of.clone())
        .await
        .unwrap();
    assert_eq!(status["login"]["login"], now["login"]);
    assert_eq!(status["login"]["way"], "device-code");
    assert_eq!(status["ways"][0]["anywhere"], true);
    assert_eq!(status["ways"][1]["anywhere"], false);
    let stale = json!({"harness":"codex","way":"chat-gpt"});
    let refusal = kernel
        .call(other(), "harnesses.login_account", None, None, stale)
        .await
        .unwrap_err();
    assert_eq!(refusal.code, banda_kernel::Code::Invalid);
    kernel
        .call(other(), "harnesses.setup_cancel", None, None, of)
        .await
        .unwrap();
    let stopped = ended(&kernel, owner).await;
    assert!(stopped["login"].is_null());
    assert!(stopped["device_login"].is_null());
    assert_eq!(stopped["output"], "");
    assert_eq!(stopped["ready"], false);
}
