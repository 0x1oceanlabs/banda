//! Harness sign-ins, fallback and quiet state shared across a network.

use super::*;

/// The Harnesses of `dir`: a default, `claude`, whose folder keeps no
/// sign-in, and Antigravity as the fallback, whose `agy login --status`
/// says that it is signed in while the file `signed-in` is there. `more`
/// ends its entry. Each time it is asked is a line of the file `asked`.
#[cfg(unix)]
fn with_antigravity(dir: &std::path::Path, more: &str) {
    use std::os::unix::fs::PermissionsExt;
    let agy = dir.join("agy");
    let script = format!(
        "#!/bin/sh\nif [ \"$1 $2\" = 'login --status' ]; then\n  echo one >> {:?}\n  \
         [ -e {:?} ] && echo 'Signed in as ann@example.com (Google OAuth).' || echo 'Not signed in.'\n  \
         exit\nfi\nexec {:?} \"$@\"\n",
        dir.join("asked"),
        dir.join("signed-in"),
        common::fake_agent(),
    );
    std::fs::write(&agy, script).unwrap();
    std::fs::set_permissions(&agy, PermissionsExt::from_mode(0o755)).unwrap();
    let listed = format!(
        "[[harness]]\nid = \"claude\"\ncommand = \"true\"\nenv = {{ CLAUDE_CONFIG_DIR = {:?} }}\n\
         [[harness]]\nid = \"antigravity\"\ncommand = {agy:?}\n{more}",
        dir.join("none"),
    );
    std::fs::write(dir.join("config/harnesses.toml"), listed).unwrap();
    let start = "[start]\naccount = \"claude\"\nfallback = \"antigravity\"\n";
    std::fs::write(dir.join("config/agents.toml"), start).unwrap();
}

/// A new Task starts on Antigravity as the fallback once it said that it is
/// signed in, asked behind the read as the default is out, and once: its
/// folder says nothing of it (#4884). A read of its limits that finds no
/// one signed in takes it back.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn antigravity_is_the_fallback_while_it_says_it_is_signed_in() {
    let dir = signed_in_as(&[]);
    with_antigravity(dir.path(), "");
    let (signed_in, asked) = (dir.path().join("signed-in"), dir.path().join("asked"));
    std::fs::write(&signed_in, "yes").unwrap();
    let engine = Engine::start_in(dir);
    let first = engine.banda(&["call", "harnesses.starts_on"])["ok"]["starts"].clone();
    assert_eq!(first["id"], "claude", "not known yet: {first}");
    assert_eq!(first["out"]["signed_out"], true, "{first}");
    let now = starts_on(&engine, "antigravity");
    assert_eq!(now["id"], "antigravity", "{now}");
    assert_eq!(now["fallback"], true, "{now}");
    let times = std::fs::read_to_string(&asked).unwrap().lines().count();
    assert_eq!(times, 1, "asked once while its answer is fresh");

    std::fs::remove_file(&signed_in).unwrap();
    engine.banda(&["call", "harnesses.limits", "--params", r#"{"read":true}"#]);
    let now = starts_on(&engine, "claude");
    assert_eq!(now["id"], "claude", "signed out: {now}");
}

/// A sign-in that ends takes the place of what Antigravity said before it:
/// a new Task starts there at once, not when that answer is old (#4884).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn antigravity_is_the_fallback_as_its_sign_in_ends() {
    let dir = signed_in_as(&[]);
    // With a home the fake says itself who is signed in, and signs in.
    let home = format!(
        "env = {{ FAKE_AGENT_HOME = {:?} }}\n[limits]\nread = false\n",
        dir.path(),
    );
    with_antigravity(dir.path(), &home);
    let engine = Engine::start_in(dir);
    let one = r#"{"harness":"antigravity"}"#;
    let account = engine.banda(&["call", "harnesses.account", "--params", one]);
    let who = &account["ok"]["account"]["signed_in_as"];
    assert_eq!(who["signed_in"], false, "{account}");
    let now = engine.banda(&["call", "harnesses.starts_on"])["ok"]["starts"].clone();
    assert_eq!(now["id"], "claude", "{now}");

    let way = r#"{"harness":"antigravity","way":"fake-browser"}"#;
    let login = engine.banda(&["call", "harnesses.login_account", "--params", way]);
    assert!(login["ok"]["login"].is_string(), "{login}");
    let now = starts_on(&engine, "antigravity");
    assert_eq!(now["id"], "antigravity", "{now}");
}

/// The last name the Person gave a login, on whichever machine, is its
/// name on every machine that holds it (ADR 0174, decision 5).
#[tokio::test(flavor = "multi_thread")]
async fn a_login_renamed_on_one_machine_is_called_so_on_the_others() {
    let arc = Engine::start_in(signed_in_as(&["work"]));
    let mac = Engine::start_in(signed_in_as(&["work"]));
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])
    };
    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let log = call(&arc, "devices.admit", admit);
    let joined = call(&mac, "devices.join", json!({ "entries": log["ok"] }));
    let taken = json!({ "entries": joined["ok"]["entries"] });
    call(&arc, "devices.take", taken);
    // Each machine reads the other's log, as the network carries it.
    let carry = || {
        for (from, to) in [(&arc, &mac), (&mac, &arc)] {
            let log = from.banda(&["call", "devices.log"]);
            call(to, "devices.take", json!({ "entries": log["ok"] }));
        }
    };
    let called = |engine: &Engine| {
        let listed = call(engine, "harnesses.accounts", json!({}));
        let work = (listed["ok"]["accounts"].as_array().into_iter().flatten())
            .find(|one| one["id"] == "claude-work")
            .cloned()
            .unwrap_or_default();
        (work["name"].clone(), work["icon"].clone())
    };
    let both = |name: &str, icon: Value| {
        let wanted = (json!(name), icon);
        let met = common::wait_for(Duration::from_secs(15), || {
            carry();
            (called(&arc) == wanted && called(&mac) == wanted).then_some(())
        });
        let (arc, mac) = (called(&arc), called(&mac));
        assert!(met.is_some(), "{name}: arc says {arc:?}, the Mac {mac:?}");
    };
    let rename = |engine: &Engine, change: Value| {
        let renamed = call(engine, "harnesses.update_account", change);
        assert!(renamed["ok"].is_object(), "{renamed}");
    };

    // The Mac names it, with an icon: arc calls it so too.
    rename(
        &mac,
        json!({ "harness": "claude-work", "name": "Ours", "icon": "team" }),
    );
    both("Ours", json!("team"));
    // Each names it apart before it hears the other: the later wins, on
    // both.
    rename(&mac, json!({ "harness": "claude-work", "name": "First" }));
    rename(&arc, json!({ "harness": "claude-work", "name": "Second" }));
    both("Second", json!("team"));
}

/// Quiet is the Person's on every machine (ADR 0181): set on one, it
/// holds on the other once they meet, and the last said holds on both.
#[tokio::test(flavor = "multi_thread")]
async fn the_person_s_quiet_set_on_one_machine_holds_on_the_other() {
    let (arc, mac) = (Engine::start(), Engine::start());
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])
    };
    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let log = call(&arc, "network.admit", admit);
    let joined = call(&mac, "network.join", json!({ "entries": log["ok"] }));
    let taken = json!({ "entries": joined["ok"]["entries"] });
    call(&arc, "network.take", taken);
    let carry = || {
        for (from, to) in [(&arc, &mac), (&mac, &arc)] {
            let log = from.banda(&["call", "network.log"]);
            call(to, "network.take", json!({ "entries": log["ok"] }));
        }
    };
    let quieted = |engine: &Engine| {
        let said = engine.banda(&["call", "network.quieted", "--count", "1"]);
        said.get("ok").cloned().unwrap_or(said)
    };
    let until = |engine: &Engine| quieted(engine)["quiet"]["until"].clone();

    // On until turned off, set on the Mac: arc holds it as they meet.
    let set = call(&mac, "network.quiet", json!({ "until": null }));
    assert_eq!(set["ok"]["here_only"], false, "{set}");
    carry();
    let quiet = quieted(&arc);
    assert!(
        quiet["quiet"].is_object() && quiet["quiet"]["until"].is_null(),
        "{quiet}"
    );
    // Turned off on arc: off on the Mac too.
    call(&arc, "network.quiet", json!({ "until": 0 }));
    carry();
    assert_eq!(until(&mac), json!(0));
    assert_eq!(until(&arc), json!(0));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_answers_the_logins_its_networks_other_machines_hold_and_it_lacks() {
    let arc = Engine::start_in(signed_in_as(&["work"]));
    let mac = Engine::start_in(signed_in_as(&["work", "home"]));
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])
    };
    let elsewhere =
        |engine: &Engine| call(engine, "harnesses.accounts", json!({}))["ok"]["elsewhere"].clone();
    // Alone, a machine knows no other's logins.
    assert_eq!(elsewhere(&arc), json!([]));

    // One network: each says its logins in the log they share.
    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let log = call(&arc, "network.admit", admit);
    let joined = call(&mac, "network.join", json!({ "entries": log["ok"] }));
    call(
        &arc,
        "network.take",
        json!({ "entries": joined["ok"]["entries"] }),
    );

    // arc lacks `home`, which the Mac holds: it answers it, on the Mac,
    // and not `work`, which it holds itself. The Mac lacks none.
    let found = common::wait_for(Duration::from_secs(10), || {
        let found = elsewhere(&arc);
        (!found.as_array()?.is_empty()).then_some(found)
    })
    .unwrap_or_default();
    assert_eq!(found.as_array().map(Vec::len), Some(1), "{found}");
    assert_eq!(found[0]["harness"], "claude", "{found}");
    assert_eq!(found[0]["login"]["id"], "home", "{found}");
    assert_eq!(found[0]["login"]["email"], "home@example.com", "{found}");
    assert_eq!(found[0]["name"], "HOME", "{found}");
    assert_eq!(found[0]["on"], json!(["m1pro"]), "{found}");
    let log = arc.banda(&["call", "network.log"]);
    call(&mac, "network.take", json!({ "entries": log["ok"] }));
    assert_eq!(elsewhere(&mac), json!([]));
    // Under each Account of the Mac's, where else its login is held:
    // `work` on arc too, `home` not.
    let said = || call(&mac, "harnesses.accounts", json!({}))["ok"]["machines"].clone();
    let machines = common::wait_for(Duration::from_secs(10), || {
        let said = said();
        (said.as_array()?.len() == 2).then_some(said)
    })
    .unwrap_or_else(|| panic!("the Mac's accounts' machines: {}", said()));
    let of = |account: &str| {
        let mut all = machines.as_array().unwrap().iter();
        all.find(|one| one["account"] == account)
            .cloned()
            .unwrap_or_default()
    };
    assert_eq!(of("claude-work")["not_on"], json!([]), "{machines}");
    assert_eq!(of("claude-home")["on"], json!([]), "{machines}");
    assert_eq!(
        of("claude-work")["on"],
        of("claude-home")["not_on"],
        "{machines}"
    );
    assert_eq!(
        of("claude-work")["on"].as_array().map(Vec::len),
        Some(1),
        "{machines}"
    );
    // No token, folder or end travels in the log.
    let log = arc.banda(&["call", "network.log"]).to_string();
    for secret in ["refresh-", "test", "claude-home", "ends"] {
        assert!(!log.contains(secret), "{secret} in {log}");
    }
}
