//! Pairing and connecting to another machine's real engine over SSH.

use super::*;
use common::CARRIES;

/// An `ssh` for the test, in `bin` of `here`: the machine it reaches is
/// `there`'s engine, on this one. With `-W` it carries its stdin and
/// stdout to the port named, as ssh does; with `-L` it listens here and
/// carries each connection there, by perl, as bash listens on nothing; with
/// `-G` it says a config that forwards nothing; else it runs the command it
/// is given on `there`'s places. Each start but `-G` is a line of
/// `ssh-starts` in `here`: what it did. It says nothing of its own: the reader it
/// ends may have gone already, as when the door closes first, and bash's
/// word of that fell into the middle of the CLI's refusal (#2461).
fn fake_ssh(here: &tempfile::TempDir, there: &tempfile::TempDir) -> String {
    use std::os::unix::fs::PermissionsExt;
    let at = |name: &str| there.path().join(name).display().to_string();
    let script = format!(
        "#!/bin/bash\nfor arg; do last=$arg; done\n\
         [ \"$1\" = -G ] && exit 0\necho \"$last\" >> \"${{0%/*}}/../ssh-starts\"\n\
         while [ $# -gt 0 ]; do\n  \
         if [ \"$1\" = -L ]; then exec perl -e '{CARRIES}' \"$2\"; fi\n  \
         if [ \"$1\" = -W ]; then\n    exec 3<>\"/dev/tcp/127.0.0.1/${{2#127.0.0.1:}}\" || exit 255\n    \
         cat <&3 &\n    cat >&3\n    kill $! 2>/dev/null\n    exit 0\n  fi\n  shift\ndone\n\
         export BANDA_CONFIG='{}' BANDA_ROOT='{}' BANDA_DATA='{}' BANDA_STATE='{}' BANDA_CACHE='{}'\n\
         exec sh -c \"$last\"\n",
        at("config"),
        at("root"),
        at("data"),
        at("state"),
        at("cache"),
    );
    let bin = here.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("ssh"), script).unwrap();
    std::fs::set_permissions(bin.join("ssh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

/// #3380, E: the CLI is a device of this machine, the Person's `banda`
/// CLI, and this machine's engine brings another for it as it brings one
/// for the window: `banda pair` and `banda --host` go by that engine, which
/// keeps the one record of the machine, and no `cli-hosts.json` is written.
/// A CLI paired before is taken as it was, with no ssh asked to pair it;
/// one kept by a host key that door does not prove is paired again by the
/// login.
#[test]
fn the_cli_pairs_by_its_ssh_login_and_acts_on_another_machine_as_a_device_of_its_own() {
    let arc = Engine::start();
    let (here, _) = an_engine_beside(&arc);
    let mine = |args: &[&str]| {
        let output = banda(&here.dir, args).output().unwrap();
        let said = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let erred = String::from_utf8_lossy(&output.stderr).into_owned();
        // `status` says its refusal on stdout, as another machine's window
        // reads it; any other command on stderr.
        let value: Value = match serde_json::from_str(&said) {
            Ok(value) => value,
            Err(_) => refusal(&output.stderr),
        };
        (output.status.success(), value, erred)
    };

    // Paired by the login: arc lists it as a CLI, with no origin, and so
    // does this machine, as the Person's.
    let (ok, paired, erred) = mine(&["pair", "arc"]);
    assert!(ok, "{paired} {erred}");
    assert_eq!(paired["ok"]["host_key"], arc.host_key());
    let devices = arc.banda(&["devices", "list"]);
    let device = &devices["ok"]["devices"][0];
    assert_eq!(device["id"], paired["ok"]["device"]);
    assert_eq!(device["kind"], "cli");
    assert!(
        device["name"].as_str().unwrap().ends_with("CLI"),
        "{device}"
    );
    assert!(device.get("origin").is_none_or(Value::is_null), "{device}");
    let ours = here.banda(&["devices", "list"]);
    let cli = (ours["ok"]["devices"].as_array().unwrap().iter())
        .find(|one| one["kind"] == "cli")
        .cloned()
        .unwrap_or_else(|| panic!("{ours}"));
    assert!(cli.get("origin").is_none_or(Value::is_null), "{cli}");
    assert_eq!(cli["key"], device["key"], "one key, here and there");
    // Its key is its owner's alone.
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(here.dir.path().join("state/cli.key"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "{mode:o}");
    }

    // Through the door, as that device: status as arc's engine says it,
    // and a call that only the Person makes.
    let (ok, status, erred) = mine(&["--host", "arc", "status"]);
    assert!(ok, "{status} {erred}");
    assert_eq!(status["running"], true);
    assert_eq!(status["protocol"], PROTOCOL);
    assert_eq!(status.get("system"), None, "this machine's is not arc's");
    let (ok, listed, erred) = mine(&["--host", "arc", "call", "network.list"]);
    assert!(ok, "{listed} {erred}");
    assert_eq!(listed["ok"]["host_key"], arc.host_key());
    // What is this machine's alone is refused there, and the engine keeps
    // the record: none is written beside it.
    let (ok, refused, _) = mine(&["--host", "arc", "stop"]);
    assert!(!ok);
    assert_eq!(refused["error"]["code"], "invalid", "{refused}");
    assert!(!here.dir.path().join("state/cli-hosts.json").exists());
    assert_eq!(paired_by_ssh(&here), 1, "{:#?}", ssh_starts(&here));

    // What a CLI from before kept is taken once, as it was paired: no ssh
    // pairs it again, and the file stays as it was.
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let before = public(&Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap());
    std::fs::write(here.dir.path().join("state/cli.key"), pkcs8.as_ref()).unwrap();
    let add = [
        "devices", "add", "--key", &before, "--kind", "cli", "--name", "old CLI",
    ];
    let added = arc.banda(&add);
    let device = added["ok"]["id"].clone();
    let kept = json!({ "arc": { "host_key": arc.host_key(), "device": device, "door": 1 } });
    let file = here.dir.path().join("state/cli-hosts.json");
    std::fs::write(&file, kept.to_string()).unwrap();
    let (ok, listed, erred) = mine(&["--host", "arc", "call", "network.list"]);
    assert!(ok, "{listed} {erred}");
    assert!(here.dir.path().join("state/cli-hosts.moved").exists());
    assert_eq!(paired_by_ssh(&here), 1, "{:#?}", ssh_starts(&here));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), kept.to_string());

    // Where ssh fails, the CLI says why, as the engine says it.
    let ssh = "#!/bin/sh\n[ \"$1\" = -G ] && exit 0\n\
               echo 'roma@arc: Permission denied (publickey).' >&2\nexit 255\n";
    std::fs::write(here.dir.path().join("bin/ssh"), ssh).unwrap();
    let mut row = std::fs::read_to_string(here.dir.path().join("config/hosts.toml")).unwrap();
    row = row.replace("name = \"arc\"", "name = \"devbox\"");
    std::fs::write(here.dir.path().join("config/hosts.toml"), &row).unwrap();
    let (ok, refused, erred) = mine(&["pair", "devbox"]);
    assert!(!ok, "{refused}");
    assert!(erred.contains("ssh could not reach roma@arc"), "{erred}");

    // A record of arc whose host key arc's door does not prove: this
    // machine's engine believes arc about its own key as ssh reaches it, as
    // for the window, keeps that one, and pairs the CLI there again by the
    // login; the door the CLI comes to proves it.
    let dir = here.stop();
    let path = fake_ssh(&dir, &arc.dir);
    let hosts = dir.path().join("config/hosts.toml");
    std::fs::write(&hosts, row.replace("name = \"devbox\"", "name = \"arc\"")).unwrap();
    let brought = dir.path().join("state/brought.json");
    let was = std::fs::read_to_string(&brought).unwrap();
    std::fs::write(&brought, was.replace(arc.host_key(), &public(&key()))).unwrap();
    let here = Engine::start_on(dir, Some(path));
    let mut asked = banda(&here.dir, &["--host", "arc", "call", "network.list"]);
    let output = asked.output().unwrap();
    let erred = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{erred}");
    let listed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(listed["ok"]["host_key"], arc.host_key(), "{listed}");
    let kept: Value = serde_json::from_slice(&std::fs::read(&brought).unwrap()).unwrap();
    let kept = (kept.as_array().unwrap().iter()).find(|one| one["key"] == before.as_str());
    assert_eq!(kept.unwrap()["host_key"], arc.host_key(), "{kept:?}");
    assert_eq!(paired_by_ssh(&here), 2, "{:#?}", ssh_starts(&here));
}

/// #4646: a device the Person removed is not added back by a program's
/// own run. The CLI removed here, `--host` is refused with the line that
/// adds it back; removed on arc, its login there is refused so too. Only
/// `banda devices add --again`, the Person's, lets it in again.
#[test]
fn a_removed_cli_is_let_in_again_only_by_the_person() {
    let arc = Engine::start();
    let (here, _) = an_engine_beside(&arc);
    let host = || {
        let args = ["--host", "arc", "call", "network.list"];
        let output = banda(&here.dir, &args).output().unwrap();
        let erred = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.success(), erred)
    };
    let (ok, erred) = host();
    assert!(ok, "{erred}");
    let devices = here.banda(&["devices", "list"]);
    let cli = (devices["ok"]["devices"].as_array().unwrap().iter())
        .find(|one| one["kind"] == "cli")
        .cloned()
        .unwrap_or_else(|| panic!("{devices}"));
    let (key, name) = (cli["key"].as_str().unwrap(), cli["name"].as_str().unwrap());

    // Removed here: no run of its own pairs it again, and it says how.
    here.banda(&["devices", "remove", cli["id"].as_str().unwrap()]);
    let (ok, erred) = host();
    assert!(!ok, "{erred}");
    assert!(
        erred.contains("This device was removed from this machine. Only you can add it back"),
        "{erred}"
    );
    assert!(
        erred.contains(&format!("devices add --again --kind cli --key {key}")),
        "{erred}"
    );
    let again = [
        "devices", "add", "--key", key, "--name", name, "--kind", "cli", "--again",
    ];
    here.banda(&again);
    let (ok, erred) = host();
    assert!(ok, "{erred}");

    // Removed on arc: its login there is refused, and says the line to run
    // there; the Person runs it, and the CLI comes in.
    let theirs = arc.banda(&["devices", "list"]);
    let there = (theirs["ok"]["devices"].as_array().unwrap().iter())
        .find(|one| one["key"] == key)
        .unwrap_or_else(|| panic!("{theirs}"))["id"]
        .clone();
    arc.banda(&["devices", "remove", there.as_str().unwrap()]);
    let pairings = paired_by_ssh(&here);
    let (ok, erred) = host();
    assert!(!ok, "{erred}");
    assert!(erred.contains("arc did not pair this banda"), "{erred}");
    assert!(
        erred.contains(&format!("run on arc: banda devices add --key {key}")),
        "{erred}"
    );
    assert!(erred.contains("--kind cli --again"), "{erred}");
    assert_eq!(
        paired_by_ssh(&here),
        pairings + 1,
        "{:#?}",
        ssh_starts(&here)
    );
    arc.banda(&again);
    let (ok, erred) = host();
    assert!(ok, "{erred}");
}

/// An engine whose `hosts.toml` reaches `there` by a fake ssh alone, and the
/// seed of its own window's key.
fn an_engine_beside(there: &Engine) -> (Engine, [u8; 32]) {
    let dir = signed_in_as(&[]);
    let path = fake_ssh(&dir, &there.dir);
    std::fs::create_dir_all(dir.path().join("config")).unwrap();
    let row = format!(
        "[[hosts]]\nname = \"arc\"\nssh = \"roma@arc\"\nbanda = \"{}\"\n",
        env!("CARGO_BIN_EXE_banda")
    );
    std::fs::write(dir.path().join("config/hosts.toml"), row).unwrap();
    let here = Engine::start_on(dir, Some(path));
    let seed = [7; 32];
    let key = public(&Ed25519KeyPair::from_seed_unchecked(&seed).unwrap());
    here.banda(&["devices", "add", "--self", "--key", &key]);
    (here, seed)
}

/// How many times `here`'s ssh paired a device there.
fn paired_by_ssh(here: &Engine) -> usize {
    (ssh_starts(here).iter())
        .filter(|one| one.contains("devices add"))
        .count()
}

fn ssh_starts(here: &Engine) -> Vec<String> {
    let starts = std::fs::read_to_string(here.dir.path().join("ssh-starts"));
    (starts.unwrap_or_default().lines())
        .map(str::to_owned)
        .collect()
}

/// #3380: the engine of this machine brings a row of `hosts.toml` by its
/// own ssh, and no other road there is: the window is paired there, the
/// line carries its page's session, and one that ends is made again.
#[tokio::test(flavor = "multi_thread")]
async fn a_window_brings_a_machine_by_ssh_and_is_held_there_while_it_is_heard() {
    let arc = Engine::start();
    let (here, seed) = an_engine_beside(&arc);
    let ask = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode(seed) });
    let brings = Hearing::of(&here, "network.bring", &ask, Duration::from_secs(60));
    let live = brings.until("live");
    assert_eq!(live["reach"]["ssh"], true, "{live}");
    assert_eq!(live["host_key"], arc.host_key(), "{live}");
    // How it runs there, the pairing, and the line: one ssh each.
    let starts = ssh_starts(&here);
    assert_eq!(starts.len(), 3, "{starts:#?}");
    // arc knows the window as a desktop from Banda's own page.
    let devices = arc.banda(&["devices", "list"]);
    let device = devices["ok"]["devices"][0].clone();
    assert_eq!(device["id"], live["device"], "{devices}");
    assert_eq!(device["kind"], "desktop", "{device}");
    assert_eq!(device["origin"], WINDOW, "{device}");
    // The page's session goes to arc's door by the line.
    let port = |held: &Value| -> u64 {
        let address = held["address"].as_str().unwrap().to_owned();
        let port = address.strip_prefix("ws://127.0.0.1:").unwrap();
        port.strip_suffix("/ws").unwrap().parse().unwrap()
    };
    let key = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let (_socket, welcome) = come_in(port(&live), &live["device"], &key).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");

    // Its ssh ends: away, with why, then there again, paired once only.
    let line = format!("127.0.0.1:{}:127.0.0.1:{}", port(&live), arc.door());
    let killed = Command::new("pkill").args(["-f", &line]).status().unwrap();
    assert!(killed.success());
    let away = brings.until("away");
    let why = away["reach"]["why"].as_str().unwrap();
    assert!(why.starts_with("it stopped answering through ssh"), "{why}");
    let again = brings.until("live");
    assert_eq!(again["device"], live["device"], "{again}");
    assert_eq!(paired_by_ssh(&here), 1);

    // Nobody hears it: its ssh goes with it.
    let line = format!("127.0.0.1:{}:127.0.0.1:{}", port(&again), arc.door());
    drop(brings);
    let gone = common::wait_for(Duration::from_secs(10), || {
        let found = Command::new("pgrep").args(["-f", &line]).output().unwrap();
        found.stdout.is_empty().then_some(())
    });
    assert!(gone.is_some(), "the line outlives its window");

    // #5056. The door now says the window was removed. Its signed
    // answer stands when the login cannot pair the window again.
    arc.banda(&["devices", "remove", device["id"].as_str().unwrap()]);
    let brings = Hearing::of(&here, "network.bring", &ask, Duration::from_secs(60));
    let refused = brings.until("refused");
    assert_eq!(refused["host_key"], arc.host_key(), "{refused}");
    assert_eq!(paired_by_ssh(&here), 2);
    assert_eq!(refused["reach"]["code"], "revoked", "{refused}");

    // #5208. It is paired there again, and a window hands the new ID, with
    // a door that does not answer: ssh goes by it, and pairs nothing.
    let public = public(&key);
    let again = arc.banda(&[
        "devices", "add", "--key", &public, "--name", "window", "--kind", "desktop", "--origin",
        WINDOW, "--again",
    ]);
    let new = again["ok"]["id"].clone();
    assert_ne!(new, device["id"], "{again}");
    let own = here.banda(&["devices", "list"])["ok"]["devices"][0]["id"].clone();
    let machine = json!({
        "name": "arc", "host_key": arc.host_key(), "device": new, "door": "https://arc.invalid",
    });
    let hand = json!({ "device": own, "machines": [machine] });
    here.banda(&["call", "network.hand", "--params", &hand.to_string()]);
    let live = brings.until("live");
    assert_eq!(live["reach"]["ssh"], true, "{live}");
    assert_eq!(live["device"], new, "{live}");
    assert_eq!(paired_by_ssh(&here), 2);
}

/// #5301: which row of `hosts.toml` a machine is, is this engine's word to
/// a program here, now and as the file is changed by hand; a device at the
/// door hears of no row, and of no machine only ssh reaches.
#[tokio::test(flavor = "multi_thread")]
async fn a_program_here_is_told_which_row_a_machine_is_and_a_device_is_not() {
    let arc = Engine::start();
    let (here, seed) = an_engine_beside(&arc);
    let device = here.banda(&["devices", "list"])["ok"]["devices"][0]["id"].clone();
    let whose = json!({ "device": device });
    let hears = Hearing::of(&here, "network.machines", &whose, Duration::from_secs(60));
    let ask = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode(seed) });
    let brings = Hearing::of(&here, "network.bring", &ask, Duration::from_secs(60));
    brings.until("live");
    let said = hears.hear(|word| word[0]["row"] == "arc");
    assert_eq!(said[0]["host_key"], arc.host_key(), "{said}");
    assert_eq!(said[0].get("door"), None, "{said}");

    let key = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let (mut socket, _) = come_in(here.door(), &device, &key).await;
    let own = json!({ "type": "stream", "id": 1, "method": "network.machines" });
    called(&mut socket, own).await;
    let told = next(&mut socket).await.to_string();
    assert!(!told.contains(arc.host_key()), "{told}");

    // Handed with a door too, and its row written anew by hand, at that
    // door and by another name.
    let door = "https://arc.invalid";
    let machine = json!({
        "name": "arc", "host_key": arc.host_key(), "device": said[0]["device"], "door": door,
    });
    let hand = json!({ "device": device, "machines": [machine] });
    here.banda(&["call", "network.hand", "--params", &hand.to_string()]);
    hears.hear(|word| word[0]["row"] == "arc" && word[0]["door"] == door);
    let told = next(&mut socket).await.to_string();
    assert!(told.contains(arc.host_key()), "{told}");
    assert!(!told.contains("\"row\""), "{told}");
    let row = format!("[[hosts]]\nname = \"attic\"\ndoor = \"{door}\"\n");
    let hosts = here.dir.path().join("config/hosts.toml");
    std::fs::write(&hosts, row).unwrap();
    hears.hear(|word| word[0]["row"] == "attic");
    std::fs::write(&hosts, "").unwrap();
    hears.hear(|word| word[0]["door"] == door && word[0].get("row").is_none());
}

/// #3352: a machine only ssh reaches is made one network with this one on
/// the session its hold keeps, as any other road's: both know each other,
/// and the window is held there after it as a device of that network.
#[tokio::test(flavor = "multi_thread")]
async fn a_machine_only_ssh_reaches_becomes_one_network_with_this_one() {
    let arc = Engine::start();
    let (here, seed) = an_engine_beside(&arc);
    let ask = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode(seed) });
    let brings = Hearing::of(&here, "network.bring", &ask, Duration::from_secs(60));
    let live = brings.until("live");
    let address = live["address"].clone();
    let unite = json!({ "host_key": arc.host_key(), "name": "arc", "here": "laptop" });
    let united = here.banda(&["call", "network.unite", "--params", &unite.to_string()]);
    assert_eq!(united["ok"]["united"], true, "{united}");
    let members = |of: &Engine| {
        let list = of.banda(&["call", "network.list"]);
        list["ok"]["machines"].as_array().unwrap().len()
    };
    let both = common::wait_for(Duration::from_secs(20), || {
        (members(&here) == 2 && members(&arc) == 2).then_some(())
    });
    assert!(both.is_some(), "{} and {}", members(&here), members(&arc));
    // The window is one device of it, and its hold is live by the id it
    // knows there, which that machine takes as this one (#4698).
    let device = here.banda(&["devices", "list"])["ok"]["devices"][0]["id"].clone();
    let held = match live["device"] == device {
        true => live.clone(),
        false => brings.until("live"),
    };
    assert_eq!(held["device"], live["device"], "{held}");
    // By the line there was, so what a page asks there meanwhile, as Add's,
    // is not cut.
    assert_eq!(held["address"], address, "{held}");
    let known = arc.banda(&["devices", "list"]);
    let devices = known["ok"]["devices"].as_array().unwrap();
    assert!(devices.iter().any(|one| one["id"] == device), "{known}");
}

/// #3380, Roma's word: only the Person's gesture on this machine has the
/// engine go to a machine by ssh. A device at the door is refused each
/// method that does, a seed that is no window's key is refused, an address
/// that is an option of ssh's or holds one is no address, and none of them
/// starts an ssh. An Agent's pass is refused them in `engine.rs`.
#[tokio::test(flavor = "multi_thread")]
async fn no_agent_and_no_device_at_the_door_has_the_engine_start_an_ssh() {
    let arc = Engine::start();
    let (here, seed) = an_engine_beside(&arc);
    let ask = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode(seed) });
    // The window's own key, at the door.
    let key = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let device = here.banda(&["devices", "list"])["ok"]["devices"][0]["id"].clone();
    let (mut socket, welcome) = come_in(here.door(), &device, &key).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    for (id, (kind, method, params)) in (1..).zip([
        ("stream", "bring", ask),
        ("call", "try_ssh", json!({ "ssh": "roma@arc" })),
        ("call", "install", json!({ "ssh": "roma@arc" })),
        ("stream", "installing", json!({ "ssh": "roma@arc" })),
        ("call", "cancel_install", json!({ "ssh": "roma@arc" })),
        ("call", "stop_there", json!({ "name": "arc" })),
        (
            "stream",
            "open_port",
            json!({ "name": "arc", "port": 3000 }),
        ),
    ]) {
        let mut frame = json!({
            "type": kind, "id": id, "method": format!("network.{method}"), "params": params,
        });
        if ["install", "cancel_install", "stop_there"].contains(&method) {
            frame["command"] = json!(banda_kernel::CommandId::new());
        }
        let refused = called(&mut socket, frame).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{method}: {refused}");
    }
    // A program here, by a key that is no window's.
    let other = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode([9u8; 32]) });
    let refused = here.refused(&["call", "network.bring", "--params", &other.to_string()]);
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    // An address the Person typed is where ssh goes, and nothing it is told.
    for typed in [
        "-oProxyCommand=touch ssh-starts",
        "-W",
        "arc -oProxyCommand=x",
        "arc\t-L1:arc:1",
        "arc\n-v",
        "arc;reboot",
        "$(reboot)",
        "",
    ] {
        for method in ["network.try_ssh", "network.install"] {
            let typed = json!({ "ssh": typed }).to_string();
            let refused = here.refused(&["call", method, "--params", &typed]);
            assert_eq!(
                refused["error"]["code"], "invalid",
                "{method} {typed}: {refused}"
            );
        }
    }
    let odd = json!({ "ssh": "roma@arc", "banda": "/bin/banda; reboot" }).to_string();
    let refused = here.refused(&["call", "network.try_ssh", "--params", &odd]);
    assert_eq!(refused["error"]["code"], "invalid", "{refused}");
    assert_eq!(ssh_starts(&here), Vec::<String>::new());
}
