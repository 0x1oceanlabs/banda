//! `banda by-ssh`, and by it `network.bring`'s own go by ssh (#3380): the
//! engine's code, with the machines of `hosts.toml` played by an `ssh` of
//! the test's own. What a real engine at the other end comes to is in
//! `door.rs`.
#![cfg(unix)]

mod common;

use banda_kernel::devices::PROTOCOLS;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// Longer than a go takes, whatever the machine does meanwhile.
const LONG: Duration = Duration::from_secs(30);

/// An `ssh` whose each destination is a folder of the test's: it runs what
/// that folder has for `config` (`-G`), `line` (`-L`, whose forward it is
/// given), or the command asked there, `status`, `start` or `pairs`; with
/// none of it, it reaches nothing. Each run but `config` is a line of
/// `ran`, beside them.
const SSH: &str = r#"#!/bin/bash
what=
while [ "$1" != -- ]; do
  [ "$1" = -G ] && what=config
  [ "$1" = -L ] && what=line && forward=$2
  shift
done
there=${0%/*}/../$2
case "$what $3" in
  " "*"status'") what=status ;;
  " "*"start'") what=start ;;
  " "*" devices add "*) what=pairs ;;
esac
if [ "$what" != config ]; then
  echo "$what" >> "$there/ran"
elif [ ! -e "$there/config" ]; then
  exit 0
fi
[ -e "$there/$what" ] || exit 255
. "$there/$what"
"#;

/// The host key of seed `[seed; 32]`.
fn key(seed: u8) -> String {
    let pair = Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap();
    URL_SAFE_NO_PAD.encode(pair.public_key())
}

/// What prints `said`, as a `banda` there does.
fn prints(said: &Value) -> String {
    format!("echo '{said}'\n")
}

/// `banda status` of an engine that runs there, of `host_key`.
fn runs(host_key: &str) -> Value {
    json!({ "running": true, "protocol": PROTOCOLS.max, "door": 9, "host_key": host_key })
}

/// What pairs the window there, as a device of its own.
fn pairs() -> String {
    prints(&json!({ "ok": { "id": banda_kernel::DeviceId::new() } }))
}

/// What an ssh does on a tailnet that asks the Person: it says `link`, and
/// waits until `signed` is there.
fn signs_in(link: &str, signed: &str) -> String {
    format!("echo 'visit: {link}' >&2\nwhile [ ! -e \"$there/{signed}\" ]; do sleep 0.1; done\n")
}

/// The machines of a test's `hosts.toml`, as its `ssh` has them.
struct There(tempfile::TempDir);

impl There {
    /// Each by its name, with what it does for what `ssh` is asked.
    fn of(machines: &[(&str, &[(&str, String)])]) -> There {
        let there = There(tempfile::tempdir().unwrap());
        let bin = there.0.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("ssh"), SSH).unwrap();
        std::fs::set_permissions(bin.join("ssh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut hosts = String::new();
        for (name, does) in machines {
            std::fs::create_dir_all(there.0.path().join(name)).unwrap();
            for (what, script) in *does {
                there.does(name, what, script);
            }
            hosts.push_str(&format!(
                "[[hosts]]\nname = \"{name}\"\nssh = \"{name}\"\n\n"
            ));
        }
        std::fs::create_dir_all(there.config()).unwrap();
        std::fs::write(there.config().join("hosts.toml"), hosts).unwrap();
        there
    }

    fn config(&self) -> std::path::PathBuf {
        self.0.path().join("config")
    }

    /// From now on `name` does `script` as `what` is asked of it.
    fn does(&self, name: &str, what: &str, script: &str) {
        std::fs::write(self.0.path().join(name).join(what), script).unwrap();
    }

    /// What ssh ran at `name`.
    fn ran(&self, name: &str) -> Vec<String> {
        let ran = std::fs::read_to_string(self.0.path().join(name).join("ran"));
        (ran.unwrap_or_default().lines())
            .map(str::to_owned)
            .collect()
    }

    /// `banda by-ssh` beside them.
    fn banda(&self) -> Command {
        let mut banda = common::on(&self.config());
        let path = std::env::var("PATH").unwrap_or_default();
        let at = |name: &str| self.0.path().join(name);
        banda
            .arg("by-ssh")
            .arg(at("kept"))
            .env("PATH", format!("{}:{path}", at("bin").display()))
            .env("BANDA_STATE", at("state"))
            .env("BANDA_DATA", at("data"))
            .env("BANDA_CACHE", at("cache"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        banda
    }

    fn brings(&self) -> Brings {
        let mut child = self.banda().spawn().unwrap();
        let said = BufReader::new(child.stdout.take().unwrap());
        let (tells, words) = channel();
        std::thread::spawn(move || {
            for line in said.lines().map_while(Result::ok) {
                let _ = tells.send(serde_json::from_str(&line).unwrap());
            }
        });
        Brings {
            asks: child.stdin.take(),
            child,
            words,
            heard: HashMap::new(),
        }
    }
}

/// `banda by-ssh` as main runs it.
struct Brings {
    child: Child,
    asks: Option<ChildStdin>,
    words: Receiver<Value>,
    /// What it said of each ask, not looked at yet.
    heard: HashMap<u64, Vec<Value>>,
}

impl Brings {
    fn ask(&mut self, line: &Value) {
        let asks = self.asks.as_mut().unwrap();
        writeln!(asks, "{line}").unwrap();
        asks.flush().unwrap();
    }

    /// Asks for machine `name` as `id`, its engine started though it stopped
    /// as asked where `start`.
    fn bring(&mut self, id: u64, name: &str, start: bool) {
        let seed = URL_SAFE_NO_PAD.encode([7; 32]);
        let bring = json!({ "name": name, "start": start, "seed": seed });
        self.ask(&json!({ "id": id, "bring": bring }));
    }

    /// The next word of `id` that is `wanted`; what came before it is gone.
    fn until(&mut self, id: u64, wanted: impl Fn(&Value) -> bool) -> Value {
        let until = Instant::now() + LONG;
        let mut before = Vec::new();
        loop {
            let mut heard = self.heard.remove(&id).unwrap_or_default().into_iter();
            while let Some(word) = heard.next() {
                if wanted(&word) {
                    self.heard.insert(id, heard.collect());
                    return word;
                }
                before.push(word);
            }
            let left = until.saturating_duration_since(Instant::now());
            let Ok(word) = self.words.recv_timeout(left) else {
                panic!("{id} was never so: {before:#?}");
            };
            let of = word["id"].as_u64().unwrap();
            self.heard.entry(of).or_default().push(word);
        }
    }

    /// Why `id` next stands `state` there.
    fn why(&mut self, id: u64, state: &str) -> String {
        let word = self.until(id, |word| word["held"]["reach"]["state"] == state);
        word["held"]["reach"]["why"].as_str().unwrap().to_owned()
    }
}

impl Drop for Brings {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn an_engine_stopped_there_as_asked_stays_so_until_the_person_starts_it() {
    let stopped = |as_asked: Option<bool>| {
        prints(&match as_asked {
            Some(stopped) => json!({ "running": false, "stopped": stopped }),
            None => json!({ "running": false }),
        })
    };
    let starts = |seed: u8| prints(&runs(&key(seed)));
    let there = There::of(&[
        (
            "asked",
            &[("status", stopped(Some(true))), ("start", starts(1))],
        ),
        ("older", &[("status", stopped(None)), ("start", starts(2))]),
        (
            "crashed",
            &[("status", stopped(Some(false))), ("start", starts(3))],
        ),
    ]);
    let mut brings = there.brings();
    for (id, name) in [(1, "asked"), (2, "older"), (3, "crashed")] {
        brings.bring(id, name, false);
    }
    // As asked, or a Banda from before it said which: not started.
    for (id, name) in [(1, "asked"), (2, "older")] {
        let word = brings.until(id, |word| word["held"]["stopped"] == true);
        let why = &word["held"]["reach"]["why"];
        assert_eq!(why, "its Banda was stopped there", "{word}");
        assert_eq!(there.ran(name), ["status"]);
    }
    // One that ended by itself is, and then is not paired here: away.
    assert_eq!(brings.why(3, "away"), "it did not pair this device");
    assert_eq!(there.ran("crashed")[..3], ["status", "start", "pairs"]);
    // The Person's gesture starts it, with no question first.
    brings.bring(4, "asked", true);
    assert_eq!(brings.why(4, "away"), "it did not pair this device");
    assert_eq!(there.ran("asked")[..3], ["status", "start", "pairs"]);
}

/// The Person's ask to start an engine stands until it was answered: the
/// first ssh may come to nothing, as before the tailnet is up.
#[test]
fn an_ask_to_start_an_engine_outlives_an_ssh_that_reached_nothing() {
    let stopped = prints(&json!({ "running": false, "stopped": true }));
    let there = There::of(&[("arc", &[("status", stopped)])]);
    let mut brings = there.brings();
    brings.bring(1, "arc", true);
    assert_eq!(brings.why(1, "away"), "ssh could not reach arc");
    there.does("arc", "start", &prints(&runs(&key(1))));
    assert_eq!(brings.why(1, "away"), "it did not pair this device");
    assert_eq!(there.ran("arc")[..3], ["start", "start", "pairs"]);
}

#[test]
fn what_is_wrong_there_is_said_in_banda_s_words_and_refuses_the_machine() {
    let refuses = |code: &str| {
        let refused = json!({ "error": { "code": code, "message": "no\u{1b}[31m" } });
        format!("{}exit 1\n", prints(&refused))
    };
    let mut old = runs(&key(1));
    old["protocol"] = json!(PROTOCOLS.max + 1);
    let no_door = json!({ "running": true, "protocol": PROTOCOLS.max });
    let there = There::of(&[
        ("none", &[("status", "exit 127\n".to_owned())]),
        ("doorless", &[("status", prints(&no_door))]),
        ("newer", &[("status", prints(&old))]),
        ("refuses", &[("status", refuses("internal"))]),
        ("another", &[("status", refuses("protocol"))]),
        (
            "forwards",
            &[("config", "echo 'localforward 8080 [x]:80'\n".to_owned())],
        ),
    ]);
    let mut brings = there.brings();
    let said = [
        ("none", "found there; set banda in hosts.toml"),
        ("doorless", "is older than its door; update it there"),
        ("newer", "update this window's Banda"),
        ("refuses", "banda there refused (internal)"),
        ("another", "Banda there is of another build"),
        ("forwards", "ssh's config forwards ports for forwards"),
        ("nowhere", "There is no machine \"nowhere\" in hosts.toml"),
    ];
    for (id, (name, why)) in (1..).zip(said) {
        brings.bring(id, name, false);
        let refused = brings.why(id, "refused");
        assert!(refused.contains(why), "{name}: {refused}");
    }
    // Refused by its config before any ssh goes.
    assert_eq!(there.ran("forwards"), Vec::<String>::new());
}

#[test]
fn what_may_pass_leaves_the_machine_away_and_it_is_asked_again() {
    let there = There::of(&[
        ("unreached", &[]),
        ("odd", &[("status", "echo Welcome to odd\n".to_owned())]),
        // A Mac with nobody logged in at its screen starts no engine.
        (
            "mac",
            &[
                (
                    "status",
                    prints(&json!({ "running": false, "stopped": false })),
                ),
                ("start", "exit 2\n".to_owned()),
            ],
        ),
        ("unpaired", &[("status", prints(&runs(&key(1))))]),
    ]);
    let mut brings = there.brings();
    let said = [
        ("unreached", "ssh could not reach unreached"),
        ("odd", "banda there said something unexpected"),
        ("mac", "nobody is logged in there"),
        ("unpaired", "it did not pair this device"),
    ];
    for (id, (name, why)) in (1..).zip(said) {
        brings.bring(id, name, false);
        let away = brings.why(id, "away");
        assert!(away.contains(why), "{name}: {away}");
    }
    let went = |name: &str| {
        there
            .ran(name)
            .iter()
            .filter(|one| *one == "status")
            .count()
    };
    let again = common::wait_for(LONG, || {
        (said.iter().all(|(name, _)| went(name) > 1)).then_some(())
    });
    assert!(again.is_some(), "each is asked again");
}

#[test]
fn a_sign_in_link_is_said_while_ssh_waits_for_the_person() {
    let waits = signs_in("https://login.tailscale.com/a/1bc2d3", "signed");
    let there = There::of(&[
        (
            "asks",
            &[(
                "status",
                format!("{waits}{}", prints(&json!({ "running": false }))),
            )],
        ),
        (
            "lies",
            &[(
                "status",
                waits.replace("login.tailscale.com", "login.tailscale.com.evil.example"),
            )],
        ),
    ]);
    let mut brings = there.brings();
    brings.bring(1, "asks", false);
    brings.bring(2, "lies", false);
    let word = brings.until(1, |word| word["held"].get("sign_in").is_some());
    let held = &word["held"];
    assert_eq!(held["sign_in"], "https://login.tailscale.com/a/1bc2d3");
    assert_eq!(held["reach"]["state"], "connecting", "{word}");
    // Signed in, ssh goes on, and the link is said no more.
    there.does("asks", "signed", "");
    let word = brings.until(1, |word| word["held"]["stopped"] == true);
    assert!(word["held"].get("sign_in").is_none(), "{word}");
    there.does("lies", "signed", "");
    let word = brings.until(2, |word| word["held"]["reach"]["state"] == "away");
    assert!(word["held"].get("sign_in").is_none(), "{word}");
}

/// A tailnet may ask the Person for each ssh: the one that pairs waits for
/// them too, and says its link; and a link signed in by is said no more.
#[test]
fn a_sign_in_asked_for_as_the_window_is_paired_is_said_too() {
    let asks = |n: u8| {
        signs_in(
            &format!("https://login.tailscale.com/a/{n}"),
            &n.to_string(),
        )
    };
    let waits = "while [ ! -e \"$there/pairs-now\" ]; do sleep 0.1; done\n";
    let there = There::of(&[(
        "arc",
        &[
            ("status", format!("{}{}", asks(1), prints(&runs(&key(1))))),
            ("pairs", format!("{waits}{}{}", asks(2), pairs())),
        ],
    )]);
    let mut brings = there.brings();
    brings.bring(1, "arc", false);
    let link = |word: &Value| word["held"].get("sign_in").cloned();
    let word = brings.until(1, |word| link(word).is_some());
    assert_eq!(link(&word).unwrap(), "https://login.tailscale.com/a/1");
    there.does("arc", "1", "");
    let word = brings.until(1, |word| link(word).is_none());
    assert_eq!(word["held"]["reach"]["state"], "connecting", "{word}");
    there.does("arc", "pairs-now", "");
    let word = brings.until(1, |word| link(word).is_some());
    assert_eq!(link(&word).unwrap(), "https://login.tailscale.com/a/2");
    there.does("arc", "2", "");
    brings.until(1, |word| word["held"]["host_key"] == key(1));
}

/// What the Person's ssh config starts, as a ProxyCommand's helper, may
/// outlive ssh and hold its stderr: ssh's own end is what counts.
#[test]
fn an_ssh_whose_helper_holds_its_stderr_open_has_ended_all_the_same() {
    let helper = "sleep 50 > /dev/null &\n";
    let there = There::of(&[(
        "arc",
        &[
            ("status", format!("{helper}{}", prints(&runs(&key(1))))),
            ("pairs", format!("{helper}{}", pairs())),
            ("line", format!("{helper}exit 3\n")),
        ],
    )]);
    let mut brings = there.brings();
    brings.bring(1, "arc", false);
    let word = brings.until(1, |word| word["held"]["reach"]["state"] == "away");
    let why = word["held"]["reach"]["why"].as_str().unwrap();
    assert!(why.ends_with("ended before it answered (code 3)"), "{why}");
}

#[test]
fn a_machine_that_says_the_host_key_another_proved_is_refused_and_pairs_no_window() {
    let says = |pairs: &str| {
        [
            ("status", prints(&runs(&key(1)))),
            ("pairs", pairs.to_owned()),
        ]
    };
    let there = There::of(&[("devbox", &says(&pairs())), ("arc", &says(&pairs()))]);
    let mut brings = there.brings();
    brings.bring(1, "devbox", false);
    brings.until(1, |word| word["held"]["host_key"] == key(1));
    brings.bring(2, "arc", false);
    let why = brings.why(2, "refused");
    assert_eq!(why, "it says the host key that another machine proved");
    assert_eq!(there.ran("arc"), ["status"]);
}

/// The page is told a port only once ssh itself listens on it and a door
/// says welcome there.
#[test]
fn a_line_that_comes_to_no_door_gives_no_address_and_is_made_again() {
    // Listens as the forward does, and closes what comes.
    // It ends by itself where the child that started it was killed.
    let listens = r#"exec perl -MIO::Socket::INET -e 'alarm 120;
my (undef, $from) = split /:/, $ARGV[0];
my $at = IO::Socket::INET->new(LocalAddr => "127.0.0.1", LocalPort => $from,
  Listen => 9, ReuseAddr => 1) or exit 255;
while (my $one = $at->accept) { close $one }' "$forward"
"#;
    let taken = "echo 'bind [127.0.0.1]:1: Address already in use' >&2\nexit 255\n";
    let machine = |seed: u8, line: &str| {
        [
            ("status", prints(&runs(&key(seed)))),
            ("pairs", pairs()),
            ("line", line.to_owned()),
        ]
    };
    let there = There::of(&[
        ("ends", &machine(1, "exit 3\n")),
        ("taken", &machine(2, taken)),
        ("other", &machine(3, listens)),
    ]);
    let mut brings = there.brings();
    let said = [
        ("ends", "ended before it answered (code 3)"),
        ("taken", "the forward to taken could not listen"),
        ("other", "its door did not answer through the forward"),
    ];
    for (id, (name, why)) in (1..).zip(said) {
        brings.bring(id, name, false);
        let word = brings.until(id, |word| {
            assert!(word["held"].get("address").is_none(), "{word}");
            word["held"]["reach"]["why"]
                .as_str()
                .is_some_and(|said| said.contains(why))
        });
        assert_eq!(word["held"]["reach"]["state"], "away", "{word}");
    }
    let lines = |name: &str| there.ran(name).iter().filter(|one| *one == "line").count();
    // Another port each time one was taken, and no other for any reason else.
    assert!(lines("taken") >= 3, "{:?}", there.ran("taken"));
    let again = common::wait_for(LONG, || {
        (lines("ends") > 1 && lines("other") > 1).then_some(())
    });
    assert!(again.is_some(), "made again");
    // Paired once, however often the line is made.
    let paired = there.ran("ends");
    assert_eq!(paired.iter().filter(|one| *one == "pairs").count(), 1);
}

#[test]
fn one_heard_no_more_ends_its_ssh_and_the_child_ends_with_its_stdin() {
    let waits = "echo $$ > \"$there/pid\"\nexec sleep 60\n";
    let there = There::of(&[("arc", &[("status", waits.to_owned())])]);
    let mut brings = there.brings();
    let ssh = || {
        let pid = std::fs::read_to_string(there.0.path().join("arc/pid")).ok()?;
        (!pid.trim().is_empty()).then(|| pid.trim().to_owned())
    };
    let ends = |pid: &str| {
        // One killed may stay a zombie until the child next waits for one.
        let gone = common::wait_for(LONG, || {
            let found = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
            let found = found.unwrap().stdout;
            (found.is_empty() || found.starts_with(b"Z")).then_some(())
        });
        assert!(gone.is_some(), "ssh {pid} outlives who asked for it");
        std::fs::remove_file(there.0.path().join("arc/pid")).unwrap();
    };
    brings.bring(1, "arc", false);
    let first = common::wait_for(LONG, ssh).unwrap();
    brings.ask(&json!({ "id": 1 }));
    ends(&first);
    brings.bring(2, "arc", false);
    let second = common::wait_for(LONG, ssh).unwrap();
    drop(brings.asks.take());
    let ended = common::wait_for(LONG, || brings.child.try_wait().unwrap());
    assert!(ended.expect("it ends with its stdin").success());
    ends(&second);
    // What it kept is in the folder it was given, none in the engine's.
    assert!(there.0.path().join("kept").exists());
    assert!(!there.0.path().join("state").exists());
}

/// An Agent has Banda start no ssh: the child is the window's, as
/// `network.bring` is.
#[test]
fn an_agent_s_pass_gets_no_machine_by_ssh() {
    let there = There::of(&[("arc", &[])]);
    let mut banda = there.banda();
    let pass = banda
        .env("BANDA_TOKEN", "a-pass")
        .env("BANDA_ENGINE", "http://127.0.0.1:9");
    let out = pass.stdin(Stdio::null()).output().unwrap();
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("forbidden"), "{said}");
    assert_eq!(there.ran("arc"), Vec::<String>::new());
}
