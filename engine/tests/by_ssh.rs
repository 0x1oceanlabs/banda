//! `banda by-ssh`, and by it what the engine does by this machine's ssh
//! (#3380): `network.bring`'s own go, and Test, Install, Stop Banda and a
//! port opened here. It is the engine's code, with the machines of `hosts.toml` played by an `ssh` of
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
/// given, and the `silence` its ssh takes, in seconds), or the command
/// asked there, `status`, `start`, `pairs`, `probe` (Test), `check` or
/// `install` (`install.sh`), or `stop`; with none of it, it reaches
/// nothing. Each run but `config` is a line of `ran`, beside them.
const SSH: &str = r#"#!/bin/bash
what=
while [ "$1" != -- ]; do
  [ "$1" = -G ] && what=config
  [ "$1" = -L ] && what=line && forward=$2
  case "$1" in
    ServerAliveInterval=*) every=${1#*=} ;;
    ServerAliveCountMax=*) silence=$((every * ${1#*=})) ;;
  esac
  shift
done
there=${0%/*}/../$2
case "$what $3" in
  " "*"uname -s"*) what=probe ;;
  " echo "*" --check "*) what=check ;;
  " echo "*) what=install && asked=$3 ;;
  " "*" stop"*"'") what=stop && asked=$3 ;;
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

/// A line as `-L` asks for it: it listens on its port here, and closes what
/// comes. It ends by itself where the child that started it was killed.
const LISTENS: &str = r#"exec perl -MIO::Socket::INET -e 'alarm 120;
my (undef, $from) = split /:/, $ARGV[0];
my $at = IO::Socket::INET->new(LocalAddr => "127.0.0.1", LocalPort => $from,
  Listen => 9, ReuseAddr => 1) or exit 255;
while (my $one = $at->accept) { close $one }' "$forward"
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

/// A line first writes how long a silence its ssh takes
/// ([`There::silence`]).
const SAYS_SILENCE: &str = "echo \"$silence\" > \"$there/silence\"\n";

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

    /// How many seconds of silence the line to `name` takes, as
    /// [`SAYS_SILENCE`] wrote it.
    fn silence(&self, name: &str) -> u64 {
        let said = std::fs::read_to_string(self.0.path().join(name).join("silence"));
        said.unwrap().trim().parse().unwrap()
    }

    /// What ssh ran at `name`.
    fn ran(&self, name: &str) -> Vec<String> {
        let ran = std::fs::read_to_string(self.0.path().join(name).join("ran"));
        (ran.unwrap_or_default().lines())
            .map(str::to_owned)
            .collect()
    }

    /// The process of the ssh at `name`, which says it in `pid`.
    fn pid(&self, name: &str) -> String {
        let pid = common::wait_for(LONG, || {
            let pid = std::fs::read_to_string(self.0.path().join(name).join("pid")).ok()?;
            (!pid.trim().is_empty()).then(|| pid.trim().to_owned())
        });
        pid.expect("an ssh runs there")
    }

    /// Waits until that ssh, `pid`, is gone.
    fn ends(&self, name: &str, pid: &str) {
        // One killed may stay a zombie until the child next waits for one.
        let gone = common::wait_for(LONG, || {
            let found = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
            let found = found.unwrap().stdout;
            (found.is_empty() || found.starts_with(b"Z")).then_some(())
        });
        assert!(gone.is_some(), "ssh {pid} outlives who asked for it");
        std::fs::remove_file(self.0.path().join(name).join("pid")).unwrap();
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
        self.asks(id, "bring", bring);
    }

    /// Asks `network`'s `method` as `id`.
    fn asks(&mut self, id: u64, method: &str, params: Value) {
        self.ask(&json!({ "id": id, "method": method, "params": params }));
    }

    /// What `id` is answered: the next thing said, or why not.
    fn said(&mut self, id: u64) -> Value {
        let word = self.until(id, |word| word.get("ended").is_none());
        match word.get("said") {
            Some(said) => said.clone(),
            None => word["refused"]["message"].clone(),
        }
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
        let word = self.until(id, |word| word["said"]["reach"]["state"] == state);
        word["said"]["reach"]["why"].as_str().unwrap().to_owned()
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
        let word = brings.until(id, |word| word["said"]["stopped"] == true);
        let why = &word["said"]["reach"]["why"];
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
    let word = brings.until(1, |word| word["said"].get("sign_in").is_some());
    let held = &word["said"];
    assert_eq!(held["sign_in"], "https://login.tailscale.com/a/1bc2d3");
    assert_eq!(held["reach"]["state"], "connecting", "{word}");
    // Signed in, ssh goes on, and the link is said no more.
    there.does("asks", "signed", "");
    let word = brings.until(1, |word| word["said"]["stopped"] == true);
    assert!(word["said"].get("sign_in").is_none(), "{word}");
    there.does("lies", "signed", "");
    let word = brings.until(2, |word| word["said"]["reach"]["state"] == "away");
    assert!(word["said"].get("sign_in").is_none(), "{word}");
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
    let link = |word: &Value| word["said"].get("sign_in").cloned();
    let word = brings.until(1, |word| link(word).is_some());
    assert_eq!(link(&word).unwrap(), "https://login.tailscale.com/a/1");
    there.does("arc", "1", "");
    let word = brings.until(1, |word| link(word).is_none());
    assert_eq!(word["said"]["reach"]["state"], "connecting", "{word}");
    there.does("arc", "pairs-now", "");
    let word = brings.until(1, |word| link(word).is_some());
    assert_eq!(link(&word).unwrap(), "https://login.tailscale.com/a/2");
    there.does("arc", "2", "");
    brings.until(1, |word| word["said"]["host_key"] == key(1));
}

/// The line asks for a sign-in too, on a tailnet that asks at each ssh: it
/// waits as long as the Person is given, ten minutes, and goes on once they
/// signed in.
#[test]
fn a_line_waits_for_a_sign_in_and_goes_on_by_it() {
    let link = "https://login.tailscale.com/a/1bc2d3";
    let line = format!("{SAYS_SILENCE}{}{LISTENS}", signs_in(link, "signed"));
    let there = There::of(&[(
        "arc",
        &[
            ("status", prints(&runs(&key(1)))),
            ("pairs", pairs()),
            ("line", line),
        ],
    )]);
    let mut brings = there.brings();
    brings.bring(1, "arc", false);
    brings.until(1, |word| word["said"]["sign_in"] == link);
    assert!(there.silence("arc") > 600);
    assert_eq!(there.ran("arc"), ["status", "pairs", "line"]);
    there.does("arc", "signed", "");
    // In, it is asked for its door, which this test has none of.
    let word = brings.until(1, |word| word["said"]["reach"]["state"] == "away");
    let why = word["said"]["reach"]["why"].as_str().unwrap();
    assert!(
        why.contains("its door did not answer through the forward"),
        "{why}"
    );
    assert!(word["said"].get("sign_in").is_none(), "{word}");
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
    let word = brings.until(1, |word| word["said"]["reach"]["state"] == "away");
    let why = word["said"]["reach"]["why"].as_str().unwrap();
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
    brings.until(1, |word| word["said"]["host_key"] == key(1));
    brings.bring(2, "arc", false);
    let why = brings.why(2, "refused");
    assert_eq!(why, "it says the host key that another machine proved");
    assert_eq!(there.ran("arc"), ["status"]);
}

/// The page is told a port only once ssh itself listens on it and a door
/// says welcome there.
#[test]
fn a_line_that_comes_to_no_door_gives_no_address_and_is_made_again() {
    // As ssh says it of the port it was asked to listen on.
    let taken = r#"from=${forward#*:}
echo "bind [127.0.0.1]:${from%%:*}: Address already in use" >&2
exit 255
"#;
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
        ("other", &machine(3, LISTENS)),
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
            assert!(word["said"].get("address").is_none(), "{word}");
            word["said"]["reach"]["why"]
                .as_str()
                .is_some_and(|said| said.contains(why))
        });
        assert_eq!(word["said"]["reach"]["state"], "away", "{word}");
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
    brings.bring(1, "arc", false);
    let first = there.pid("arc");
    brings.ask(&json!({ "id": 1 }));
    there.ends("arc", &first);
    brings.bring(2, "arc", false);
    let second = there.pid("arc");
    drop(brings.asks.take());
    let ended = common::wait_for(LONG, || brings.child.try_wait().unwrap());
    assert!(ended.expect("it ends with its stdin").success());
    there.ends("arc", &second);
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

/// What `banda --version` says there, and then its `status`.
fn probed(status: &Value) -> String {
    format!(
        "echo Linux\necho 'Banda Dev 0.1763.0 (a1b2c3d, 2026-12-01) (build 1d72)'\n\
         echo 'protocol 3'\necho 'app api 1'\necho 'migrations agents 4'\n{}",
        prints(status)
    )
}

#[test]
fn test_says_what_is_at_an_address_and_starts_nothing_there() {
    let running = json!({
        "running": true, "protocol": PROTOCOLS.max, "version": "0.1763.0", "build": "1d72",
        "system": "Arch Linux\u{1b}[31m", "named": { "name": "arc\u{202e}", "icon": "A toaster" },
    });
    let mut newer = running.clone();
    newer["protocol"] = json!(PROTOCOLS.max + 1);
    newer["build"] = json!("<b>");
    let refused = "echo 'failed Banda has no engine for riscv64' >&2\nexit 1\n";
    let there = There::of(&[
        ("runs", &[("probe", probed(&running))]),
        ("newer", &[("probe", probed(&newer))]),
        ("rests", &[("probe", probed(&json!({ "running": false })))]),
        (
            "older",
            &[(
                "probe",
                "echo Darwin\necho banda 0.1.0\nexit 3\n".to_owned(),
            )],
        ),
        ("odd", &[("probe", "echo Linux\necho Welcome\n".to_owned())]),
        (
            "none",
            &[
                ("probe", "exit 127\n".to_owned()),
                (
                    "check",
                    "echo 'machine linux x86_64 Arch Linux'\n".to_owned(),
                ),
            ],
        ),
        (
            "riscv",
            &[
                ("probe", "exit 127\n".to_owned()),
                ("check", refused.to_owned()),
            ],
        ),
        (
            "asks",
            &[(
                "probe",
                "echo 'visit: https://login.tailscale.com/a/1bc2d3' >&2\nexec sleep 60\n"
                    .to_owned(),
            )],
        ),
        (
            "forwards",
            &[("config", "echo 'localforward 8080 [x]:80'\n".to_owned())],
        ),
        ("unreached", &[]),
    ]);
    let mut brings = there.brings();
    let mut tried = |id: u64, name: &str| {
        brings.asks(id, "try_ssh", json!({ "ssh": name }));
        brings.said(id)
    };
    let banda = json!({ "build": "1d72", "version": "0.1763.0" });
    assert_eq!(
        tried(1, "runs"),
        json!({
            "state": "found", "system": "Arch Linux[31m",
            "named": { "name": "arc", "icon": "desktop" }, "banda": banda,
            "engine": { "build": "1d72", "version": "0.1763.0", "speaks": true },
        })
    );
    let newer = tried(2, "newer");
    let engine = json!({ "build": null, "version": "0.1763.0", "speaks": false });
    assert_eq!(newer["engine"], engine, "{newer}");
    let rests = tried(3, "rests");
    assert_eq!(rests["engine"], Value::Null, "{rests}");
    assert_eq!(rests["system"], "Linux", "as its uname says: {rests}");
    let missing = tried(4, "none");
    assert_eq!(missing["state"], "missing", "{missing}");
    assert_eq!(missing["system"], "Arch Linux", "{missing}");
    assert_eq!(missing["arch"], "x86_64", "{missing}");
    let url = "https://login.tailscale.com/a/1bc2d3";
    assert_eq!(tried(5, "asks"), json!({ "state": "signin", "url": url }));
    for (id, (name, state, why)) in (6..).zip([
        (
            "older",
            "refused",
            "could not say whether its engine runs (code 3)",
        ),
        ("odd", "away", "banda there said something unexpected"),
        ("riscv", "refused", "Banda has no engine for riscv64"),
        (
            "forwards",
            "refused",
            "ssh's config forwards ports for forwards",
        ),
        ("unreached", "away", "ssh could not reach unreached"),
    ]) {
        let said = tried(id, name);
        assert_eq!(said["state"], state, "{name}: {said}");
        assert!(
            said["why"].as_str().unwrap().contains(why),
            "{name}: {said}"
        );
    }
    assert_eq!(
        there.ran("runs"),
        ["probe"],
        "asked once, and nothing started"
    );
    // A `banda` the Person named is looked for nowhere else.
    brings.asks(20, "try_ssh", json!({ "ssh": "none", "banda": "~/banda" }));
    let named = brings.said(20);
    assert_eq!(named["why"], "no ~/banda there; check banda in hosts.toml");
}

#[test]
fn install_puts_this_banda_there_by_its_own_script_one_at_a_time_and_can_be_cancelled() {
    // The script comes whole, and runs as `sh` there has it.
    let whole = "echo \"$asked\" > \"$there/asked\"\n\
                 echo 'machine linux x86_64 Arch Linux'\n\
                 for one in 1 2 3 4 5 6 7 8 9; do echo \"warning $one\"; done\n\
                 echo 'installed 0.9.0 /home/roma/a b/0.9.0'\n";
    let waits = "echo 'downloading banda 50'\necho $$ > \"$there/pid\"\nexec sleep 60\n";
    let there = There::of(&[
        ("arc", &[("install", whole.to_owned())]),
        ("slow", &[("install", waits.to_owned())]),
        (
            "full",
            &[(
                "install",
                "echo 'failed no room there' >&2\nexit 1\n".to_owned(),
            )],
        ),
    ]);
    let mut brings = there.brings();
    let mut id = 0;
    let mut asks = |brings: &mut Brings, method: &str, ssh: &str| {
        id += 1;
        brings.asks(id, method, json!({ "ssh": ssh }));
        id
    };
    let ends = |brings: &mut Brings, id: u64| {
        let word = brings.until(id, |word| word["said"].get("ended").is_some());
        word["said"].clone()
    };
    let heard = asks(&mut brings, "install", "arc");
    let done = ends(&mut brings, heard);
    let installed = json!({
        "state": "installed", "version": "0.9.0", "path": "/home/roma/a b/0.9.0",
    });
    assert_eq!(done["ended"], installed, "{done}");
    assert_eq!(done["lines"].as_array().unwrap().len(), 11, "{done}");
    let asked = std::fs::read_to_string(there.0.path().join("arc/asked")).unwrap();
    let script = asked.strip_prefix("echo ").unwrap().split(' ').next();
    let script = base64::engine::general_purpose::STANDARD.decode(script.unwrap());
    assert_eq!(script.unwrap(), include_bytes!("../../scripts/install.sh"));
    let how = format!(
        "| base64 -d | sh -s -- --channel dev {}",
        env!("BANDA_VERSION")
    );
    assert!(asked.trim().ends_with(&how), "{how}");

    let heard = asks(&mut brings, "install", "full");
    let failed = ends(&mut brings, heard);
    let why = json!({ "state": "failed", "why": "no room there" });
    assert_eq!(failed["ended"], why);

    // One at an address, until it is cancelled; its ssh goes with it.
    let heard = asks(&mut brings, "install", "slow");
    brings.until(heard, |word| {
        word["said"]["lines"][0] == "downloading banda 50"
    });
    let again = asks(&mut brings, "install", "slow");
    assert_eq!(
        brings.said(again),
        "Banda is being installed on slow already"
    );
    let cancelled = asks(&mut brings, "cancel_install", "slow");
    assert_eq!(brings.said(cancelled), Value::Null);
    let failed = ends(&mut brings, heard);
    assert_eq!(failed["ended"]["why"], "Install was cancelled", "{failed}");
    there.ends("slow", &there.pid("slow"));
}

#[test]
fn stop_banda_stops_it_there_but_while_agents_work_only_as_the_person_says_so() {
    let refuses = |code: &str| {
        let refused = json!({ "error": { "code": code, "message": "no" } });
        format!("{}exit 1\n", prints(&refused))
    };
    let works = format!(
        "case \"$asked\" in *--force*) echo '{{}}' ;; *) {} ;; esac\n",
        refuses("conflict").trim().replace('\n', "; ")
    );
    let there = There::of(&[
        ("rests", &[("stop", "echo '{}'\n".to_owned())]),
        ("works", &[("stop", works)]),
        ("refuses", &[("stop", refuses("forbidden"))]),
        ("breaks", &[("stop", "exit 9\n".to_owned())]),
        ("unreached", &[]),
    ]);
    let mut brings = there.brings();
    for (id, (name, force, said)) in (1..).zip([
        ("rests", false, "stopped"),
        ("works", false, "working"),
        ("works", true, "stopped"),
        ("refuses", false, "banda there refused (forbidden)"),
        ("breaks", true, "Banda there did not stop (code 9)"),
        ("unreached", false, "ssh could not reach unreached"),
        // Only a row's machine, by its name.
        (
            "roma@rests",
            false,
            "There is no machine \"roma@rests\" in hosts.toml",
        ),
    ]) {
        brings.asks(id, "stop_there", json!({ "name": name, "force": force }));
        let answer = brings.said(id);
        assert!(
            answer.as_str().unwrap().starts_with(said),
            "{name}: {answer}"
        );
    }
}

/// A port of another machine is open here at its own number where that is
/// free, for as long as it is heard.
#[test]
fn a_port_there_opens_here_at_its_own_number_or_the_next_free_one_while_it_is_heard() {
    let there = There::of(&[
        ("arc", &[("line", format!("{SAYS_SILENCE}{LISTENS}"))]),
        ("ends", &[("line", "exit 3\n".to_owned())]),
    ]);
    let mut brings = there.brings();
    // A port of this machine's that this test holds: the next one is free
    // enough, or the one after.
    let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port();
    let opens = |brings: &mut Brings, id: u64, name: &str, port: u16, same: bool| {
        brings.asks(
            id,
            "open_port",
            json!({ "name": name, "port": port, "same": same }),
        );
        brings.until(id, |word| word["said"]["state"] != "opening")["said"].clone()
    };
    let open = opens(&mut brings, 1, "arc", port, false);
    assert_eq!(open["state"], "open", "{open}");
    let next = u16::try_from(open["port"].as_u64().unwrap()).unwrap();
    assert!((port + 1..port + 10).contains(&next), "{open}");
    // No hold pings it: its own ssh ends it once that machine is silent.
    assert!(there.silence("arc") < 30);
    // At that number alone, it is taken.
    assert_eq!(
        opens(&mut brings, 2, "arc", port, true),
        json!({ "state": "taken" })
    );
    drop(held);
    // Let go of, it may be held a moment more: by another test's
    // connection given it meanwhile, or by a child just forked, which has
    // the listener until its program starts (#3945).
    let mut asks = 100..;
    let own = common::wait_for(LONG, || {
        let own = opens(&mut brings, asks.next().unwrap(), "arc", port, true);
        (own["state"] != "taken").then_some(own)
    });
    assert_eq!(own, Some(json!({ "state": "open", "port": port })));
    let ends = opens(&mut brings, 4, "ends", port, false);
    let why = format!("ssh to ends did not open its port {port}.");
    assert_eq!(ends, json!({ "state": "refused", "why": why }));
    // An ask the child does not read is refused, and the others go on.
    brings.asks(5, "open_port", json!({ "name": "arc", "port": 0 }));
    assert_eq!(
        brings.said(5),
        "banda by-ssh does not read what it was asked."
    );
    // Heard no more, it listens no more.
    assert!(std::net::TcpStream::connect(("127.0.0.1", next)).is_ok());
    brings.ask(&json!({ "id": 1 }));
    let closed = common::wait_for(LONG, || {
        std::net::TcpStream::connect(("127.0.0.1", next))
            .is_err()
            .then_some(())
    });
    assert!(closed.is_some(), "it is open with nobody hearing it");
}
