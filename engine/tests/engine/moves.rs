//! Moving Tasks and Projects between engines over SSH and across Copies.

use super::*;
use common::git;

/// `script` as the `ssh` a program finds first: the `PATH` that has it,
/// in `dir`.
fn ssh_that(dir: &Path, script: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("ssh"), script).unwrap();
    std::fs::set_permissions(bin.join("ssh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

/// An `ssh` for an engine's own road to another machine: with `-W` it
/// carries its stdin and stdout to the port named, on this machine, as
/// ssh does there. Each start of it is a line of `ssh-starts` in `dir`.
fn ssh_to_this_machine(dir: &Path) -> String {
    let script = "#!/bin/bash\necho started >> \"${0%/*}/../ssh-starts\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = -W ]; then\n    \
                  exec 3<>\"/dev/tcp/127.0.0.1/${2#127.0.0.1:}\" || exit 255\n    \
                  cat <&3 &\n    cat >&3\n    kill $!\n    exit 0\n  fi\n  shift\ndone\nexit 255\n";
    ssh_that(dir, script)
}

/// An `ssh`, in `dir`, that reaches `there` as its own login: a forward
/// to its door, on its stdin and stdout (`-W`) or from a port here (`-L`,
/// as this machine's engine brings `there` for its CLI, #3380), a config
/// that forwards nothing (`-G`), or a command run as `there`'s `banda`.
fn ssh_as(there: &Places, dir: &Path) -> String {
    let at = |path: &Path| path.display().to_string();
    let script = format!(
        "#!/bin/bash\nfor arg; do last=$arg; done\n[ \"$1\" = -G ] && exit 0\n\
         while [ $# -gt 0 ]; do\n  \
         if [ \"$1\" = -L ]; then exec perl -e '{}' \"$2\"; fi\n  \
         if [ \"$1\" = -W ]; then\n    exec 3<>\"/dev/tcp/127.0.0.1/${{2#127.0.0.1:}}\" || exit 255\n    \
         cat <&3 &\n    cat >&3\n    kill $! 2>/dev/null\n    exit 0\n  fi\n  shift\ndone\n\
         export BANDA_CONFIG='{}' BANDA_ROOT='{}' BANDA_DATA='{}' BANDA_STATE='{}' BANDA_CACHE='{}'\n\
         exec sh -c \"$last\"\n",
        common::CARRIES,
        at(&there.config),
        at(&there.root),
        at(&there._dir.path().join("data")),
        at(&there.state),
        at(&there._dir.path().join("cache")),
    );
    ssh_that(dir, &script)
}

/// Writes `here`'s hosts.toml with `name`, whose ssh and `banda` are
/// `ssh_as`'s.
fn hosts_name(here: &Places, name: &str) {
    let hosts = format!(
        "[[hosts]]\nname = \"{name}\"\nssh = \"roma@{name}\"\nbanda = \"{}\"\n",
        env!("CARGO_BIN_EXE_banda")
    );
    std::fs::write(here.config.join("hosts.toml"), hosts).unwrap();
}

/// #3380, Roma's word: the engine goes to a machine by ssh only for the
/// Person's gesture on this machine, so an Agent's pass reaches none of the
/// methods that start one, even where they trust its Project, and no ssh
/// starts.
#[test]
fn an_agent_has_the_engine_go_to_no_machine_by_ssh() {
    let places = Places::new();
    std::fs::create_dir_all(&places.config).unwrap();
    let row = "[[hosts]]\nname = \"devbox\"\nssh = \"devbox\"\n";
    std::fs::write(places.config.join("hosts.toml"), row).unwrap();
    let path = ssh_to_this_machine(places._dir.path());
    let (engine, _stdin, _) = places.serve_with(&[("PATH", &path)]);
    let _ends = Ends(engine);
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let hello = json!({ "harness": "fake", "text": "hello" });
    places.ok("agents.send", Some(text(&work["id"])), hello);
    let shells = wait_for(Duration::from_secs(30), || {
        serde_json::from_slice::<Value>(&std::fs::read(&places.shells).ok()?).ok()
    });
    let shells = shells.expect("the session told what its shells get");
    // The key of a `banda` CLI of the Person's here, which brings a
    // machine for them (#3380): an Agent's pass brings none by it.
    let seed = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc";
    let cli = ring::signature::Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let cli = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        ring::signature::KeyPair::public_key(&cli).as_ref(),
    );
    let add = json!({ "key": cli, "name": "arc CLI", "kind": "cli" });
    places.ok("network.add", None, add);
    for (method, ask) in [
        ("bring", json!({ "name": "devbox", "seed": seed })),
        ("try_ssh", json!({ "ssh": "devbox" })),
        ("install", json!({ "ssh": "devbox" })),
        ("installing", json!({ "ssh": "devbox" })),
        ("cancel_install", json!({ "ssh": "devbox" })),
        ("stop_there", json!({ "name": "devbox" })),
        ("open_port", json!({ "name": "devbox", "port": 3000 })),
    ] {
        let (method, ask) = (format!("network.{method}"), ask.to_string());
        for whose in ["session", "process"] {
            let asked = places.as_agent(&shells[whose], &["call", &method, "--params", &ask]);
            assert_eq!(refusal(&asked), "forbidden", "{method}, {whose}: {asked:?}");
        }
    }
    assert!(!places._dir.path().join("ssh-starts").exists());
}

/// The Tasks a Project lists, by their IDs.
fn tasks(places: &Places, project: &str) -> Vec<String> {
    let listed = places.ok("agents.tasks", Some(project), json!({}));
    let all = listed["tasks"].as_array().or(listed["threads"].as_array());
    (all.expect("a list of Tasks").iter())
        .map(|task| text(&task["id"]).to_owned())
        .collect()
}

/// What a Task's notices say, in order.
fn lines(places: &Places, project: &str, task: &str) -> Vec<String> {
    let view = places.ok("agents.task", Some(project), json!({ "thread": task }));
    (view["items"].as_array().expect("its items").iter())
        .filter(|item| item["body"]["kind"] == "notice")
        .map(|item| text(&item["body"]["text"]).to_owned())
        .collect()
}

#[test]
fn the_engines_carry_a_task_at_work_to_another_machine_when_its_turn_ends() {
    let (arc, devbox) = (Places::new(), Places::new());
    // arc's own ssh reaches devbox, as its hosts.toml names it.
    let path = ssh_to_this_machine(arc._dir.path());
    let hosts = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let (arc_engine, _arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, devbox_runs) = devbox.serve();
    let _ends = (Ends(arc_engine), Ends(devbox_engine));

    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let there = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let (here, there) = (text(&here["id"]), text(&there["id"]));

    // A Task at work on arc.
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "slow" }),
    );
    let task = text(&sent["task"]).to_owned();

    // The device the Person asks from tells devbox to expect arc, then
    // asks arc's engine, and has no more to do.
    let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
    let expected = devbox.ok("network.expect", None, expect);
    assert_eq!(expected["host_key"], devbox_runs["host_key"]);
    let to = json!({
        "machine": "devbox", "host_key": expected["host_key"],
        "device": expected["guest"]["id"], "project": there, "port": expected["port"],
    });
    let ask = json!({
        "thread": task, "project": there, "name": "Work", "there": to, "message": "go on",
    });
    arc.ok("agents.move_to", Some(here), ask.clone());
    // It waits for the turn, and is asked once.
    assert_eq!(tasks(&arc, here), std::slice::from_ref(&task));
    let again = arc.call("agents.move_to", Some(here), ask);
    assert_eq!(refusal(&again), "conflict");
    // A message sent meanwhile waits behind the turn, and goes with the
    // Task.
    let waits = json!({ "thread": task, "text": "and then this" });
    let waits = arc.ok("agents.send", Some(here), waits);

    // The turn ends, and the Task is on devbox, and no more on arc.
    let moved = common::wait_for(Duration::from_secs(60), || {
        (tasks(&devbox, there).contains(&task) && tasks(&arc, here).is_empty()).then_some(())
    });
    assert!(moved.is_some(), "arc: {:?}", lines(&arc, here, &task));
    // The message that waited got its turn there, and after it the one
    // the Person wrote for the move; devbox expects arc no more.
    let went_on = common::wait_for(Duration::from_secs(30), || {
        let view = devbox.ok("agents.task", Some(there), json!({ "thread": task }));
        let turns = view["turns"].as_array().expect("its turns");
        let done = |turn: &&Value| turn["state"] == "done";
        let waited = turns.iter().find(|turn| turn["id"] == waits["turn"])?;
        (done(&waited) && turns.iter().filter(done).count() == 3).then_some(view)
    });
    let view = went_on.expect("the messages went along");
    assert_eq!(view["held"], json!(false), "its queue goes on there");
    let said = view["items"].to_string();
    let (waited, moved) = (said.find("and then this"), said.find("go on"));
    assert!(
        waited.is_some() && waited < moved,
        "in the order sent: {said}"
    );
    let left = common::wait_for(Duration::from_secs(10), || {
        let listed = devbox.ok("network.list", None, json!({}));
        (listed["guests"] == json!([])).then_some(())
    });
    assert!(left.is_some(), "the guest left");
    // The carry, the Person's words and the leave went by one ssh.
    let starts = std::fs::read_to_string(arc._dir.path().join("ssh-starts")).unwrap();
    assert_eq!(starts.lines().count(), 1, "{starts}");

    // Its Agent there stands as devbox's own Person, who took it in, and
    // administers as they do (ADR 0179, decision 21; S3a).
    administers(&devbox);
}

/// Two machines, and a Task that moves from the first to the second: `ssh`
/// breaks off once it landed there, before that machine's answer comes,
/// and does `as_it_breaks`, Perl's, first.
struct Cut {
    arc: Places,
    devbox: Places,
    here: String,
    there: String,
    task: String,
    _ends: (Ends, Ends, ChildStdin, ChildStdin),
}

const DEVBOX_BY_SSH: &str = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";

/// The Person's words for the move [`cut_as_it_landed`] asks.
const WORDS: &str = "carry on with the plan";

fn cut_as_it_landed(as_it_breaks: &str) -> Cut {
    let (arc, devbox) = (Places::new(), Places::new());
    // Its first start ends as the answer of `agents.unpack_task` comes.
    let script = r#"#!/bin/bash
at=${0%/*}/../ssh-starts
echo started >> "$at"
while [ "$1" != -W ]; do [ $# -gt 0 ] || exit 255; shift; done
exec 3<>"/dev/tcp/127.0.0.1/${2#127.0.0.1:}" || exit 255
if [ "$(wc -l < "$at")" -eq 1 ]; then
  perl -e 'while (sysread STDIN, my $came, 65536) {
    $said = substr(($said // "") . $came, -70000);
    if ($said =~ /"ok":\{"thread":/) { AS_IT_BREAKS; kill "KILL", getppid; exit }
    syswrite STDOUT, $came }' <&3 &
else
  cat <&3 &
fi
cat >&3
kill $!
"#;
    let path = ssh_that(
        arc._dir.path(),
        &script.replace("AS_IT_BREAKS", as_it_breaks),
    );
    std::fs::write(arc.config.join("hosts.toml"), DEVBOX_BY_SSH).unwrap();
    let config = arc.config.display().to_string();
    let (arc_engine, arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path), ("CUT_AT", &config)]);
    let (devbox_engine, devbox_stdin, _) = devbox.serve();
    let ends = (
        Ends(arc_engine),
        Ends(devbox_engine),
        arc_stdin,
        devbox_stdin,
    );
    let made = |places: &Places| {
        let made = places.ok("projects.create", None, json!({ "name": "Work" }));
        text(&made["id"]).to_owned()
    };
    let (here, there) = (made(&arc), made(&devbox));
    let hello = json!({ "harness": "fake", "text": "hello" });
    let sent = arc.ok("agents.send", Some(&here), hello);
    let task = text(&sent["task"]).to_owned();
    let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
    let expected = devbox.ok("network.expect", None, expect);
    let to = json!({
        "machine": "devbox", "host_key": expected["host_key"],
        "device": expected["guest"]["id"], "project": there, "port": expected["port"],
    });
    let ask = json!({
        "thread": task, "project": there, "name": "Work", "there": to, "message": WORDS,
    });
    arc.ok("agents.move_to", Some(&here), ask);
    Cut {
        arc,
        devbox,
        here,
        there,
        task,
        _ends: ends,
    }
}

/// The road breaks off once the Task landed on the other machine, before
/// that machine's answer comes: this one asks again, hears what was done,
/// and the Task is there alone (#3768).
#[test]
fn a_task_whose_landing_was_not_heard_of_is_on_one_machine_all_the_same() {
    let cut = cut_as_it_landed("");
    let (arc, here) = (&cut.arc, &cut.here);
    let left = common::wait_for(Duration::from_secs(60), || {
        tasks(arc, here).is_empty().then_some(())
    });
    assert!(left.is_some(), "arc: {:?}", lines(arc, here, &cut.task));
    assert_eq!(
        tasks(&cut.devbox, &cut.there),
        std::slice::from_ref(&cut.task)
    );
    // Its Person's words landed with it once, and ran there once (#4779).
    let ran = common::wait_for(Duration::from_secs(60), || {
        let ask = json!({ "thread": cut.task });
        let view = cut.devbox.ok("agents.task", Some(&cut.there), ask);
        let turns = view["turns"].as_array()?;
        let done = turns.iter().all(|turn| turn["state"] == "done");
        (done && view["held"] == json!(false)).then_some(view)
    });
    let view = ran.expect("its words ran there");
    let words = (view["items"].as_array().unwrap().iter())
        .filter(|item| item["body"]["kind"] == "message" && item["body"]["text"] == WORDS);
    assert_eq!(words.count(), 1, "{view}");
    let starts = std::fs::read_to_string(arc._dir.path().join("ssh-starts")).unwrap();
    assert_eq!(starts.lines().count(), 2, "{starts}");
}

/// The same, with no road back to that machine: the Task stays here and
/// says it may be there too, and is taken out there once a road is (#3938).
#[test]
fn a_task_that_landed_where_no_road_goes_any_more_is_taken_out_once_one_does() {
    let cut = cut_as_it_landed(r#"unlink "$ENV{CUT_AT}/hosts.toml""#);
    let (arc, here) = (&cut.arc, &cut.here);
    let says = did_not_move(arc, here, &cut.task);
    let copy = "devbox may have a copy of it: Banda takes it out as soon as devbox answers.";
    assert!(says.ends_with(copy), "{says}");
    assert_eq!(
        tasks(&cut.devbox, &cut.there),
        std::slice::from_ref(&cut.task)
    );

    std::fs::write(arc.config.join("hosts.toml"), DEVBOX_BY_SSH).unwrap();
    let gone = common::wait_for(Duration::from_secs(60), || {
        tasks(&cut.devbox, &cut.there).is_empty().then_some(())
    });
    assert!(gone.is_some(), "its copy goes");
    assert_eq!(tasks(arc, here), [cut.task]);
}

/// A Task at work moves to another Project of its machine as its turn
/// ends, and the message that waits in it gets its turn there (#3718):
/// with no words for the move, and before them where there are some.
#[test]
fn the_engine_lets_the_turns_that_wait_in_a_moved_task_go_on() {
    let places = Places::new();
    let (engine, _stdin, _) = places.serve();
    let _ends = Ends(engine);
    let made = |name: &str| {
        let made = places.ok("projects.create", None, json!({ "name": name }));
        text(&made["id"]).to_owned()
    };
    let (work, home) = (made("Work"), made("Home"));
    for words in [None, Some("go on")] {
        let slow = json!({ "harness": "fake", "text": "slow" });
        let task = places.ok("agents.send", Some(&work), slow)["task"].clone();
        let ask = json!({ "thread": task, "project": home, "message": words });
        places.ok("agents.move_to", Some(&work), ask);
        let waits = json!({ "thread": task, "text": "and then this" });
        places.ok("agents.send", Some(&work), waits);

        let turns = 2 + usize::from(words.is_some());
        let went_on = common::wait_for(Duration::from_secs(60), || {
            if !tasks(&places, &home).contains(&text(&task).to_owned()) {
                return None;
            }
            let view = places.ok("agents.task", Some(&home), json!({ "thread": task }));
            let all = view["turns"].as_array()?;
            let done = all.iter().filter(|turn| turn["state"] == "done").count();
            (done == turns && view["held"] == json!(false)).then_some(view)
        });
        let view = went_on.expect("its turns went on there");
        let said = view["items"].to_string();
        if let Some(words) = words {
            assert!(said.find("and then this") < said.find(words), "{said}");
        }
        assert!(tasks(&places, &work).is_empty());
    }
}

/// A Project moves to another machine of the Person's network by
/// `projects.move_to`, on the road a Task's carry goes by: it lands there
/// under its id with its Task and its folder's files, written to there,
/// and here it is read, fenced; the guest leaves (ADR 0184, decision 7;
/// #3064).
#[test]
fn the_engines_move_a_project_to_another_machine() {
    let (arc, devbox) = (Places::new(), Places::new());
    let path = ssh_as(&devbox, arc._dir.path());
    hosts_name(&arc, "devbox");
    let (arc_engine, _arc_stdin, _) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, _) = devbox.serve();
    let _ends = (Ends(arc_engine), Ends(devbox_engine));

    // A Project on arc whose folder is a repository with a commit, which
    // its file carries, and a Task at rest.
    let made = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let (project, folder) = (
        text(&made["id"]).to_owned(),
        Path::new(text(&made["folder"])),
    );
    std::fs::write(folder.join("notes.md"), "kept").unwrap();
    git(folder, &["init", "-q", "-b", "main"]);
    git(folder, &["add", "notes.md"]);
    git(folder, &["commit", "-qm", "First"]);
    let hello = json!({ "harness": "fake", "text": "hello" });
    let sent = arc.ok("agents.send", Some(&project), hello);
    let task = text(&sent["task"]).to_owned();
    let rests = || {
        let rested = common::wait_for(Duration::from_secs(30), || {
            let view = arc.ok("agents.task", Some(&project), json!({ "thread": task }));
            let turns = view["turns"].as_array()?;
            turns
                .iter()
                .all(|turn| turn["state"] == "done")
                .then_some(())
        });
        assert!(rested.is_some(), "its turn ended");
    };
    rests();

    // The Person moves it from arc's CLI, paired at devbox (#3584): a
    // check first, which moves nothing. A machine hosts.toml does not name
    // is refused before anything is asked.
    let banda = |args: &[&str]| arc.banda(args).env("PATH", &path).output().unwrap();
    let paired = banda(&["pair", "devbox"]);
    assert!(paired.status.success(), "{paired:?}");
    let landed_at = devbox._dir.path().join("Moved");
    let landed = landed_at.display().to_string();
    let moving = |to: &str, check: bool| {
        let mut args = vec![
            "project",
            "move",
            project.as_str(),
            "--to",
            to,
            "--folder",
            landed.as_str(),
        ];
        args.extend(check.then_some("--check"));
        let said = banda(&args);
        let answer: Value = serde_json::from_slice(&said.stdout).unwrap_or_default();
        (said, answer)
    };
    let (said, _) = moving("attic", true);
    let words = String::from_utf8_lossy(&said.stdout) + String::from_utf8_lossy(&said.stderr);
    assert!(
        !said.status.success() && words.contains("attic"),
        "{said:?}"
    );
    let (said, checked) = moving("devbox", true);
    assert!(said.status.success(), "{said:?}");
    let checked = &checked["ok"];
    assert_eq!(checked["held"], json!([]), "{checked}");
    assert_eq!(checked["left_out"], json!([]), "its folder goes: {checked}");
    assert_eq!(checked["epoch"], Value::Null, "a check moves nothing");
    let guests = devbox.ok("network.list", None, json!({}))["guests"].clone();
    assert_eq!(guests, json!([]), "a check leaves nothing expected there");
    // Refused there, its folder having files: it is here as it was, and
    // works on at once.
    std::fs::create_dir(&landed_at).unwrap();
    std::fs::write(landed_at.join("theirs.md"), "theirs").unwrap();
    let (said, _) = moving("devbox", false);
    let words = String::from_utf8_lossy(&said.stdout) + String::from_utf8_lossy(&said.stderr);
    assert!(
        !said.status.success() && words.contains("it is here as it was"),
        "{said:?}"
    );
    let on = json!({ "thread": task, "text": "goes on" });
    arc.ok("agents.send", Some(&project), on);
    rests();
    std::fs::remove_dir_all(&landed_at).unwrap();
    let guests = devbox.ok("network.list", None, json!({}))["guests"].clone();
    assert_eq!(guests, json!([]), "the refused guest left too");

    let (said, moved) = moving("devbox", false);
    assert!(said.status.success(), "{said:?}");
    assert_eq!(moved["ok"]["epoch"], json!(3), "{moved}");
    // From a machine that is none of devbox's network: as a restored one.
    assert_eq!(moved["ok"]["trusted"], json!(false), "{moved}");

    // There: under its id, with its Task and its file, and written to.
    let kept = std::fs::read_to_string(landed_at.join("notes.md")).unwrap();
    assert_eq!(kept, "kept");
    assert!(tasks(&devbox, &project).contains(&task));
    let there = json!({ "thread": task, "text": "on devbox" });
    devbox.ok("agents.send", Some(&project), there);
    // Here: read, and fenced, in words that say where it went.
    assert!(tasks(&arc, &project).contains(&task));
    let late = json!({ "thread": task, "text": "late" });
    let late = arc.call("agents.send", Some(&project), late);
    assert_eq!(refusal(&late), "conflict", "{late:?}");
    let words = refused(&late)["error"]["message"].to_string();
    assert!(words.contains("moved to devbox"), "{words}");
    let left = common::wait_for(Duration::from_secs(10), || {
        let listed = devbox.ok("network.list", None, json!({}));
        (listed["guests"] == json!([])).then_some(())
    });
    assert!(left.is_some(), "the guest left");
}

/// The last session `places`' fake Harness opened passes a method that
/// needs `Administer`, as its Agent's shell runs `banda`: its Person is
/// the machine's admin, in a Project they trust.
fn administers(places: &Places) {
    let read = || {
        let bytes = std::fs::read(&places.shells).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    };
    let shells = common::wait_for(Duration::from_secs(30), read).expect("a session opened");
    let usage = json!({ "file": "harnesses.toml", "key": "usage.read", "value": "false" });
    let usage = usage.to_string();
    let usage = ["call", "keys.settings_set", "--params", &usage];
    let set = places.as_agent(&shells["session"], &usage);
    assert!(set.status.success(), "{set:?}");
}

/// A Task a device paired at the machine's door started: the device acts
/// as the machine's own Person, and so does the Task's Agent (ADR 0179,
/// decision 21; S3a).
#[test]
fn a_task_a_paired_device_started_stands_as_the_machines_admin() {
    let (devbox, here) = (Places::new(), Places::new());
    let (engine, _stdin, _) = devbox.serve();
    let _ends = Ends(engine);
    let work = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]).to_owned();

    let path = ssh_as(&devbox, here._dir.path());
    hosts_name(&here, "devbox");
    // This machine's engine pairs its CLI there, by its own ssh (#3380).
    let (here_engine, _here_stdin, _) = here.serve_with(&[("PATH", &path)]);
    let _here_ends = Ends(here_engine);
    let mine = |args: &[&str]| here.banda(args).env("PATH", &path).output().unwrap();

    let paired = mine(&["pair", "devbox"]);
    assert!(paired.status.success(), "{paired:?}");
    let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
    let send = [
        "--host",
        "devbox",
        "call",
        "agents.send",
        &hello,
        "--project",
        &work,
    ];
    let sent = mine(&send);
    assert!(sent.status.success(), "{sent:?}");
    administers(&devbox);
}

/// The line that says in `task` why it did not move.
fn did_not_move(places: &Places, project: &str, task: &str) -> String {
    let said = common::wait_for(Duration::from_secs(60), || {
        (lines(places, project, task).into_iter()).find(|line| line.contains("did not move"))
    });
    said.expect("its line")
}

/// Asks `places` to move `task` to `machine`, which answers at no door, by
/// its own ssh: to port 22 there, by the name `host` if one is given.
fn moves_by_ssh(places: &Places, project: &str, task: &str, machine: &str, host: Option<&str>) {
    let there = uuid::Uuid::now_v7();
    let to = json!({
        "machine": machine, "host": host, "port": 22, "project": there,
        "host_key": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "device": uuid::Uuid::now_v7(),
    });
    let ask = json!({ "thread": task, "project": there, "name": "Work", "there": to });
    places.ok("agents.move_to", Some(project), ask);
}

/// Where ssh goes never comes over the wire (#3380): a move says names,
/// and this machine's engine starts an ssh only to what its own
/// `hosts.toml` writes by one of them.
#[test]
fn a_move_starts_ssh_only_to_a_machine_that_hosts_toml_names() {
    let arc = Places::new();
    let hosts = "[[hosts]]\nname = \"attic\"\nssh = \"roma@attic\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    // An ssh that reaches nothing, and keeps what it was asked.
    let asked = arc._dir.path().join("asked");
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\nexit 255\n",
        asked.display()
    );
    let path = ssh_that(arc._dir.path(), &script);
    let (engine, _stdin, _) = arc.serve_with(&[("PATH", &path)]);
    let _ends = Ends(engine);

    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let here = text(&here["id"]);
    let hello = json!({ "harness": "fake", "text": "hello" });
    let sent = arc.ok("agents.send", Some(here), hello);
    let task = text(&sent["task"]);
    let option = Some("-oProxyCommand=true");
    moves_by_ssh(&arc, here, task, "roma@elsewhere", option);
    let said = did_not_move(&arc, here, task);
    assert!(said.contains("add roma@elsewhere to hosts.toml"), "{said}");
    assert!(!asked.exists(), "{:?}", std::fs::read_to_string(&asked));

    // By a name a row has, ssh goes where that row says.
    moves_by_ssh(&arc, here, task, "roma@elsewhere", Some("attic"));
    let went = common::wait_for(Duration::from_secs(60), || {
        let went = std::fs::read_to_string(&asked).ok();
        went.filter(|went| went.ends_with('\n'))
    });
    let went = went.expect("its ssh started");
    assert!(went.ends_with("-W 127.0.0.1:22 -- roma@attic\n"), "{went}");
}

/// An engine that finds no `ssh` to start waits for no machine by it: the
/// move ends at once, and the Task says why.
#[test]
fn a_move_by_ssh_alone_ends_at_once_where_no_ssh_starts() {
    let arc = Places::new();
    let hosts = "[[hosts]]\nname = \"attic\"\nssh = \"roma@attic\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let nothing = arc._dir.path().join("nothing");
    std::fs::create_dir(&nothing).unwrap();
    let (engine, _stdin, _) = arc.serve_with(&[("PATH", &nothing.display().to_string())]);
    let _ends = Ends(engine);

    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let here = text(&here["id"]);
    let hello = json!({ "harness": "fake", "text": "hello" });
    let sent = arc.ok("agents.send", Some(here), hello);
    let task = text(&sent["task"]);
    moves_by_ssh(&arc, here, task, "attic", None);
    let said = did_not_move(&arc, here, task);
    assert!(said.contains("ssh did not start"), "{said}");
}

#[test]
fn a_move_that_cannot_go_on_says_why_in_the_task_and_one_cancelled_leaves_it() {
    let arc = Places::new();
    let (engine, _stdin, _) = arc.serve();
    let _ends = Ends(engine);
    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let here = text(&here["id"]);
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "wait" }),
    );
    let task = text(&sent["task"]).to_owned();

    // A machine arc has no road to: no door on the tailnet, and none in
    // its hosts.toml.
    let to = json!({
        "machine": "devbox", "host_key": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "device": uuid::Uuid::now_v7(), "project": uuid::Uuid::now_v7(),
    });
    let ask = json!({ "thread": task, "project": to["project"], "name": "Work", "there": to });
    arc.ok("agents.move_to", Some(here), ask.clone());
    // Cancelled while it waits, the Task stays, and may be asked again.
    arc.ok("agents.cancel_move", Some(here), json!({ "thread": task }));
    let none = arc.call("agents.cancel_move", Some(here), json!({ "thread": task }));
    assert_eq!(refusal(&none), "not_found");

    // Asked again with Stop and move now: the turn stops, and the job
    // says in the Task why it did not move.
    let mut now = ask;
    now["stop"] = json!(true);
    arc.ok("agents.move_to", Some(here), now);
    let said = did_not_move(&arc, here, &task);
    assert!(
        said.contains("Work on devbox") && said.contains("add devbox to hosts.toml"),
        "{said}"
    );
    assert_eq!(tasks(&arc, here), std::slice::from_ref(&task));
}

#[test]
fn a_move_asked_before_the_engine_restarts_is_carried_by_the_next() {
    let (arc, devbox) = (Places::new(), Places::new());
    let path = ssh_to_this_machine(arc._dir.path());
    let hosts = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let (arc_engine, arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, _) = devbox.serve();
    let _devbox_ends = Ends(devbox_engine);
    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let there = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let (here, there) = (text(&here["id"]), text(&there["id"]));
    // A turn that never ends by itself.
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "wait" }),
    );
    let task = text(&sent["task"]).to_owned();
    // Each ask comes as a guest of its own, as the device that asks has it.
    let ask = || {
        let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
        let expected = devbox.ok("network.expect", None, expect);
        let to = json!({
            "machine": "devbox", "host_key": expected["host_key"],
            "device": expected["guest"]["id"], "project": there, "port": expected["port"],
        });
        json!({ "thread": task, "project": there, "name": "Work", "there": to })
    };
    let guests = || {
        let listed = devbox.ok("network.list", None, json!({}));
        listed["guests"].as_array().expect("its guests").len()
    };
    // One asked and cancelled as it waits, and the next one, behind it.
    arc.ok("agents.move_to", Some(here), ask());
    arc.ok("agents.cancel_move", Some(here), json!({ "thread": task }));
    arc.ok("agents.move_to", Some(here), ask());
    assert_eq!(guests(), 2);

    // arc's engine goes, with the turn it ran, and the next finds the
    // ask: the Task is at rest now, so it carries it.
    drop(arc_stdin);
    drop(Ends(arc_engine));
    let (again, _stdin, _) = arc.serve_with(&[("PATH", &path)]);
    let _arc_ends = Ends(again);
    let moved = common::wait_for(Duration::from_secs(60), || {
        tasks(&devbox, there).contains(&task).then_some(())
    });
    assert!(moved.is_some(), "arc: {:?}", lines(&arc, here, &task));
    assert!(tasks(&arc, here).is_empty());
    // Neither is expected any more, and the first left without the other's
    // (#3717).
    let left = common::wait_for(Duration::from_secs(60), || (guests() == 0).then_some(()));
    assert!(left.is_some(), "{} expected still", guests());
}

#[test]
fn a_task_in_a_copy_moves_with_its_copys_work_into_a_copy_and_a_busy_folder_there_is_not_touched() {
    let (arc, devbox) = (Places::new(), Places::new());
    let path = ssh_to_this_machine(arc._dir.path());
    let hosts = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let (arc_engine, _arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, _devbox_runs) = devbox.serve();
    let _ends = (Ends(arc_engine), Ends(devbox_engine));

    // One repository on both, and devbox's folder has work of its own.
    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let there = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let (ours, theirs) = (
        PathBuf::from(text(&here["folder"])),
        PathBuf::from(text(&there["folder"])),
    );
    let (here, there) = (text(&here["id"]), text(&there["id"]));
    std::fs::write(ours.join("feed.txt"), "one\n").unwrap();
    git(&ours, &["init", "-q", "-b", "main"]);
    git(&ours, &["add", "-A"]);
    git(&ours, &["commit", "-qm", "First"]);
    git(&theirs, &["init", "-q", "-b", "main"]);
    git(
        &theirs,
        &["pull", "-q", &ours.display().to_string(), "main"],
    );
    // devbox's main went on since, so a Copy made there starts later
    // than the one on arc did.
    std::fs::write(theirs.join("later.txt"), "later\n").unwrap();
    git(&theirs, &["add", "-A"]);
    git(&theirs, &["commit", "-qm", "Later, on devbox"]);
    std::fs::write(theirs.join("feed.txt"), "devbox's own\n").unwrap();

    // A Task in a Copy on arc, at rest, with work that is not committed.
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "feed", "copy": true }),
    );
    let task = text(&sent["task"]).to_owned();
    let copies = |places: &Places, project: &str| {
        let listed = places.ok("projects.copies", None, json!({ "project": project }));
        let all = listed.as_array().or(listed["copies"].as_array()).cloned();
        all.expect("its Copies")
    };
    let made = copies(&arc, here);
    assert_eq!(made.len(), 1, "{made:?}");
    let copy = PathBuf::from(text(&made[0]["folder"]));
    let rested = common::wait_for(Duration::from_secs(30), || {
        let view = arc.ok("agents.task", Some(here), json!({ "thread": task }));
        (view["turns"][0]["state"] == "done").then_some(())
    });
    assert!(rested.is_some(), "its turn ended");
    std::fs::write(copy.join("feed.txt"), "one\ntwo\n").unwrap();
    std::fs::write(copy.join("notes.txt"), "new\n").unwrap();
    let branch = git(&copy, &["symbolic-ref", "--short", "HEAD"]);
    let was = git(&copy, &["status", "--porcelain"]);

    let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
    let expected = devbox.ok("network.expect", None, expect);
    let to = json!({
        "machine": "devbox", "host_key": expected["host_key"],
        "device": expected["guest"]["id"], "project": there, "port": expected["port"],
    });
    let ask = json!({ "thread": task, "project": there, "name": "Work", "there": to });
    arc.ok("agents.move_to", Some(here), ask);
    let moved = common::wait_for(Duration::from_secs(60), || {
        (tasks(&devbox, there).contains(&task) && tasks(&arc, here).is_empty()).then_some(())
    });
    assert!(moved.is_some(), "arc: {:?}", lines(&arc, here, &task));

    // It works in a Copy on devbox, as its Copy on arc was: the branch,
    // and the changes not committed. devbox's folder is as it was.
    let landed = copies(&devbox, there);
    assert_eq!(landed.len(), 1, "{landed:?}");
    let arrived = PathBuf::from(text(&landed[0]["folder"]));
    assert_eq!(git(&arrived, &["symbolic-ref", "--short", "HEAD"]), branch);
    assert_eq!(git(&arrived, &["status", "--porcelain"]), was);
    let read = |folder: &Path, name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!(read(&arrived, "feed.txt"), "one\ntwo\n");
    assert_eq!(read(&arrived, "notes.txt"), "new\n");
    assert_eq!(read(&theirs, "feed.txt"), "devbox's own\n");
    let listed = devbox.ok("agents.tasks", Some(there), json!({}));
    assert_eq!(listed["tasks"][0]["copy"], landed[0]["name"]);
    let said = lines(&devbox, there, &task).join(" ");
    assert!(said.contains("a Copy of this Project's folder"), "{said}");
    // The Copy it left on arc is removed: all of it went along.
    let left = common::wait_for(Duration::from_secs(10), || {
        copies(&arc, here).is_empty().then_some(())
    });
    assert!(left.is_some(), "arc keeps no Copy");
    assert!(!copy.exists());
}

#[test]
fn a_task_that_moves_to_a_folder_with_changes_of_its_own_works_in_a_copy_there() {
    let (arc, devbox) = (Places::new(), Places::new());
    let path = ssh_to_this_machine(arc._dir.path());
    let hosts = "[[hosts]]\nname = \"devbox\"\nssh = \"roma@devbox\"\n";
    std::fs::write(arc.config.join("hosts.toml"), hosts).unwrap();
    let (arc_engine, _arc_stdin, arc_runs) = arc.serve_with(&[("PATH", &path)]);
    let (devbox_engine, _devbox_stdin, _devbox_runs) = devbox.serve();
    let _ends = (Ends(arc_engine), Ends(devbox_engine));

    let here = arc.ok("projects.create", None, json!({ "name": "Work" }));
    let there = devbox.ok("projects.create", None, json!({ "name": "Work" }));
    let (ours, theirs) = (
        PathBuf::from(text(&here["folder"])),
        PathBuf::from(text(&there["folder"])),
    );
    let (here, there) = (text(&here["id"]), text(&there["id"]));
    std::fs::write(ours.join("feed.txt"), "one\n").unwrap();
    git(&ours, &["init", "-q", "-b", "main"]);
    git(&ours, &["add", "-A"]);
    git(&ours, &["commit", "-qm", "First"]);
    git(&theirs, &["init", "-q", "-b", "main"]);
    git(
        &theirs,
        &["pull", "-q", &ours.display().to_string(), "main"],
    );
    std::fs::write(theirs.join("feed.txt"), "devbox's own\n").unwrap();

    // A Task in arc's own folder, at rest, with work not committed.
    let sent = arc.ok(
        "agents.send",
        Some(here),
        json!({ "harness": "fake", "text": "feed" }),
    );
    let task = text(&sent["task"]).to_owned();
    let rested = common::wait_for(Duration::from_secs(30), || {
        let view = arc.ok("agents.task", Some(here), json!({ "thread": task }));
        (view["turns"][0]["state"] == "done").then_some(())
    });
    assert!(rested.is_some(), "its turn ended");
    std::fs::write(ours.join("feed.txt"), "one\ntwo\n").unwrap();

    let expect = json!({ "key": arc_runs["host_key"], "name": "arc", "project": there });
    let expected = devbox.ok("network.expect", None, expect);
    let to = json!({
        "machine": "devbox", "host_key": expected["host_key"],
        "device": expected["guest"]["id"], "project": there, "port": expected["port"],
    });
    let ask = json!({ "thread": task, "project": there, "name": "Work", "there": to });
    arc.ok("agents.move_to", Some(here), ask);
    let moved = common::wait_for(Duration::from_secs(60), || {
        (tasks(&devbox, there).contains(&task) && tasks(&arc, here).is_empty()).then_some(())
    });
    assert!(moved.is_some(), "arc: {:?}", lines(&arc, here, &task));

    // devbox made it a Copy, named from its words. Its folder has `main`
    // checked out, so the Copy keeps the branch made with it, at the
    // same commit, with the work not committed.
    let listed = devbox.ok("projects.copies", None, json!({ "project": there }));
    let landed = listed.as_array().or(listed["copies"].as_array()).cloned();
    let landed = landed.expect("its Copies");
    assert_eq!(landed.len(), 1, "{landed:?}");
    let (name, arrived) = (
        text(&landed[0]["name"]),
        PathBuf::from(text(&landed[0]["folder"])),
    );
    assert!(name.starts_with("feed-"), "{name}");
    let branch = git(&arrived, &["symbolic-ref", "--short", "HEAD"]);
    assert_eq!(branch.trim(), format!("banda/{name}"));
    assert_eq!(
        git(&arrived, &["rev-parse", "HEAD"]),
        git(&ours, &["rev-parse", "HEAD"])
    );
    let read = |folder: &Path| std::fs::read_to_string(folder.join("feed.txt")).unwrap();
    assert_eq!(read(&arrived), "one\ntwo\n");
    assert_eq!(read(&theirs), "devbox's own\n");
    // arc's folder is as it was: the work is not taken out of it.
    assert_eq!(read(&ours), "one\ntwo\n");
}
