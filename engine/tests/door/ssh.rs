//! The engine's SSH methods, with an ssh of the test's own (#3380,
//! #3787). The cases in door/ssh_pairing.rs go on to a real engine at the other end.

use super::{Engine, Hearing, common, signed_in_as};
use banda_kernel::devices::PROTOCOLS;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, ExitStatus};
use std::time::Duration;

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
struct There(Engine);

impl There {
    /// Each by its name, with what it does for what `ssh` is asked.
    fn of(machines: &[(&str, &[(&str, String)])]) -> There {
        let dir = signed_in_as(&[]);
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("ssh"), SSH).unwrap();
        std::fs::set_permissions(bin.join("ssh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut hosts = String::new();
        for (name, does) in machines {
            let at = dir.path().join(name);
            std::fs::create_dir_all(&at).unwrap();
            for (what, script) in *does {
                std::fs::write(at.join(what), script).unwrap();
            }
            hosts.push_str(&format!(
                "[[hosts]]\nname = \"{name}\"\nssh = \"{name}\"\n\n"
            ));
        }
        std::fs::write(dir.path().join("config/hosts.toml"), hosts).unwrap();
        let path = std::env::var("PATH").unwrap_or_default();
        let there = There(Engine::start_on(
            dir,
            Some(format!("{}:{path}", bin.display())),
        ));
        there
            .0
            .banda(&["devices", "add", "--self", "--key", &key(7)]);
        there
    }

    /// Reap the engine while its ssh and state are still in place.
    fn stop(&mut self) -> Option<ExitStatus> {
        let child = &mut self.0.child;
        drop(child.stdin.take());
        let status = common::wait_for(LONG, || child.try_wait().ok().flatten());
        if status.is_none() {
            let _ = child.kill();
            let _ = child.wait();
        }
        status
    }

    /// Asks the engine to bring this window's device to `name`.
    fn bring(&self, name: &str, start: bool) -> Hearing {
        let seed = URL_SAFE_NO_PAD.encode([7; 32]);
        let ask = json!({ "name": name, "start": start, "seed": seed });
        Hearing::of(&self.0, "network.bring", &ask, LONG)
    }

    /// From now on `name` does `script` as `what` is asked of it.
    fn does(&self, name: &str, what: &str, script: &str) {
        std::fs::write(self.0.dir.path().join(name).join(what), script).unwrap();
    }

    /// How many seconds of silence the line to `name` takes, as
    /// [`SAYS_SILENCE`] wrote it.
    fn silence(&self, name: &str) -> u64 {
        let said = std::fs::read_to_string(self.0.dir.path().join(name).join("silence"));
        said.unwrap().trim().parse().unwrap()
    }

    /// What ssh ran at `name`.
    fn ran(&self, name: &str) -> Vec<String> {
        let ran = std::fs::read_to_string(self.0.dir.path().join(name).join("ran"));
        (ran.unwrap_or_default().lines())
            .map(str::to_owned)
            .collect()
    }

    /// The process of the ssh at `name`, which says it in `pid`.
    fn pid(&self, name: &str) -> String {
        let pid = common::wait_for(LONG, || {
            let pid = std::fs::read_to_string(self.0.dir.path().join(name).join("pid")).ok()?;
            (!pid.trim().is_empty()).then(|| pid.trim().to_owned())
        });
        let pid = pid.expect("an ssh runs there");
        std::fs::remove_file(self.0.dir.path().join(name).join("pid")).unwrap();
        pid
    }

    /// Waits until that ssh, `pid`, is gone.
    fn ends(pid: &str) {
        // One killed may stay a zombie until the child next waits for one.
        let gone = common::wait_for(LONG, || {
            let found = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
            let found = found.unwrap().stdout;
            (found.is_empty() || found.starts_with(b"Z")).then_some(())
        });
        assert!(gone.is_some(), "ssh {pid} outlives who asked for it");
    }
}

impl Drop for There {
    fn drop(&mut self) {
        if self.0.child.stdin.is_some() {
            self.stop();
        }
    }
}

impl Hearing {
    #[track_caller]
    fn why(&self, state: &str) -> String {
        self.until(state)["reach"]["why"]
            .as_str()
            .unwrap()
            .to_owned()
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
    let asked = there.bring("asked", false);
    let older = there.bring("older", false);
    let crashed = there.bring("crashed", false);
    // As asked, or a Banda from before it said which: not started.
    for (stream, name) in [(asked, "asked"), (older, "older")] {
        let word = stream.hear(|word| word["stopped"] == true);
        let why = &word["reach"]["why"];
        assert_eq!(why, "its Banda was stopped there", "{word}");
        assert_eq!(there.ran(name), ["status"]);
    }
    // One that ended by itself is, and then is not paired here: away.
    assert_eq!(crashed.why("away"), "it did not pair this device");
    assert_eq!(there.ran("crashed")[..3], ["status", "start", "pairs"]);
    // The Person's gesture starts it, with no question first.
    let started = there.bring("asked", true);
    assert_eq!(started.why("away"), "it did not pair this device");
    assert_eq!(there.ran("asked")[..3], ["status", "start", "pairs"]);
}

/// The Person's ask to start an engine stands until it was answered: the
/// first ssh may come to nothing, as before the tailnet is up.
#[test]
fn an_ask_to_start_an_engine_outlives_an_ssh_that_reached_nothing() {
    let stopped = prints(&json!({ "running": false, "stopped": true }));
    let there = There::of(&[("arc", &[("status", stopped)])]);
    let brings = there.bring("arc", true);
    assert_eq!(brings.why("away"), "ssh could not reach arc");
    there.does("arc", "start", &prints(&runs(&key(1))));
    assert_eq!(brings.why("away"), "it did not pair this device");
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
    let said = [
        ("none", "found there; set banda in hosts.toml"),
        ("doorless", "is older than its door; update it there"),
        ("newer", "update this window's Banda"),
        ("refuses", "banda there refused (internal)"),
        ("another", "Banda there is of another build"),
        ("forwards", "ssh's config forwards ports for forwards"),
        ("nowhere", "There is no machine \"nowhere\" in hosts.toml"),
    ];
    for (name, why) in said {
        let refused = there.bring(name, false).why("refused");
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
    let said = [
        ("unreached", "ssh could not reach unreached"),
        ("odd", "banda there said something unexpected"),
        ("mac", "nobody is logged in there"),
        ("unpaired", "it did not pair this device"),
    ];
    let streams = said.map(|(name, _)| there.bring(name, false));
    for (brings, (name, why)) in streams.iter().zip(said) {
        let away = brings.why("away");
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
    let brings = there.bring("asks", false);
    let lies = there.bring("lies", false);
    let word = brings.hear(|word| word.get("sign_in").is_some());
    assert_eq!(word["sign_in"], "https://login.tailscale.com/a/1bc2d3");
    assert_eq!(word["reach"]["state"], "connecting", "{word}");
    // Signed in, ssh goes on, and the link is said no more.
    there.does("asks", "signed", "");
    let word = brings.hear(|word| word["stopped"] == true);
    assert!(word.get("sign_in").is_none(), "{word}");
    there.does("lies", "signed", "");
    let word = lies.until("away");
    assert!(word.get("sign_in").is_none(), "{word}");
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
    let brings = there.bring("arc", false);
    let link = |word: &Value| word.get("sign_in").cloned();
    let word = brings.hear(|word| link(word).is_some());
    assert_eq!(link(&word).unwrap(), "https://login.tailscale.com/a/1");
    there.does("arc", "1", "");
    let word = brings.hear(|word| link(word).is_none());
    assert_eq!(word["reach"]["state"], "connecting", "{word}");
    there.does("arc", "pairs-now", "");
    let word = brings.hear(|word| link(word).is_some());
    assert_eq!(link(&word).unwrap(), "https://login.tailscale.com/a/2");
    there.does("arc", "2", "");
    brings.hear(|word| word["host_key"] == key(1));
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
    let brings = there.bring("arc", false);
    brings.hear(|word| word["sign_in"] == link);
    assert!(there.silence("arc") > 600);
    assert_eq!(there.ran("arc"), ["status", "pairs", "line"]);
    there.does("arc", "signed", "");
    // In, it is asked for its door, which this test has none of.
    let word = brings.until("away");
    let why = word["reach"]["why"].as_str().unwrap();
    assert!(
        why.contains("its door did not answer through the forward"),
        "{why}"
    );
    assert!(word.get("sign_in").is_none(), "{word}");
}

/// What the Person's ssh config starts, as a ProxyCommand's helper, may
/// outlive ssh and hold its stdout and stderr, as on macOS may a program
/// started beside it (#3934): ssh's own end is what counts.
#[test]
fn an_ssh_whose_pipes_another_program_holds_open_has_ended_all_the_same() {
    let helper = "sleep 50 &\n";
    let there = There::of(&[(
        "arc",
        &[
            ("config", helper.to_owned()),
            ("status", format!("{helper}{}", prints(&runs(&key(1))))),
            ("pairs", format!("{helper}{}", pairs())),
            ("line", format!("{helper}exit 3\n")),
        ],
    )]);
    let brings = there.bring("arc", false);
    let word = brings.until("away");
    let why = word["reach"]["why"].as_str().unwrap();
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
    let brings = there.bring("devbox", false);
    brings.hear(|word| word["host_key"] == key(1));
    let why = there.bring("arc", false).why("refused");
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
    let said = [
        ("ends", "ended before it answered (code 3)"),
        ("taken", "the forward to taken could not listen"),
        ("other", "its door did not answer through the forward"),
    ];
    let streams = said.map(|(name, _)| there.bring(name, false));
    for (brings, (name, why)) in streams.iter().zip(said) {
        let word = brings.hear(|word| {
            assert!(word.get("address").is_none(), "{word}");
            word["reach"]["why"]
                .as_str()
                .is_some_and(|said| said.contains(why))
        });
        assert_eq!(word["reach"]["state"], "away", "{name}: {word}");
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
fn the_ssh_ends_when_the_stream_or_its_engine_ends() {
    let waits = "echo $$ > \"$there/pid\"\nexec sleep 60\n";
    let mut there = There::of(&[("arc", &[("status", waits.to_owned())])]);
    let first = there.bring("arc", false);
    let pid = there.pid("arc");
    drop(first);
    There::ends(&pid);
    let _second = there.bring("arc", false);
    let pid = there.pid("arc");
    let status = there.stop().expect("the engine stops with its window");
    assert!(status.success(), "{status}");
    There::ends(&pid);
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
        "system": "Arch Linux\u{1b}[31m", "named": { "name": "arc\u{202e}", "icon": "rocket" },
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
    let tried = |name: &str| {
        there.0.banda(&[
            "call",
            "network.try_ssh",
            "--params",
            &json!({"ssh":name}).to_string(),
        ])["ok"]
            .clone()
    };
    let banda = json!({ "build": "1d72", "version": "0.1763.0" });
    assert_eq!(
        tried("runs"),
        json!({
            "state": "found", "system": "Arch Linux[31m",
            "named": { "name": "arc", "icon": "desktop" }, "banda": banda,
            "engine": { "build": "1d72", "version": "0.1763.0", "speaks": true },
        })
    );
    let newer = tried("newer");
    let engine = json!({ "build": null, "version": "0.1763.0", "speaks": false });
    assert_eq!(newer["engine"], engine, "{newer}");
    let rests = tried("rests");
    assert_eq!(rests["engine"], Value::Null, "{rests}");
    assert_eq!(rests["system"], "Linux", "as its uname says: {rests}");
    let missing = tried("none");
    assert_eq!(missing["state"], "missing", "{missing}");
    assert_eq!(missing["system"], "Arch Linux", "{missing}");
    assert_eq!(missing["arch"], "x86_64", "{missing}");
    let url = "https://login.tailscale.com/a/1bc2d3";
    assert_eq!(tried("asks"), json!({ "state": "signin", "url": url }));
    for (name, state, why) in [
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
    ] {
        let said = tried(name);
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
    let named = there.0.banda(&[
        "call",
        "network.try_ssh",
        "--params",
        &json!({ "ssh": "none", "banda": "~/banda" }).to_string(),
    ]);
    let named = &named["ok"];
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
    let installing = |ssh: &str| {
        let ask = json!({ "ssh": ssh });
        there
            .0
            .banda(&["call", "network.install", "--params", &ask.to_string()]);
        Hearing::of(&there.0, "network.installing", &ask, LONG)
    };
    let ends = |stream: &Hearing| stream.hear(|word| word.get("ended").is_some());
    let done = ends(&installing("arc"));
    let installed = json!({
        "state": "installed", "version": "0.9.0", "path": "/home/roma/a b/0.9.0",
    });
    assert_eq!(done["ended"], installed, "{done}");
    assert_eq!(done["lines"].as_array().unwrap().len(), 11, "{done}");
    let asked = std::fs::read_to_string(there.0.dir.path().join("arc/asked")).unwrap();
    let script = asked.strip_prefix("echo ").unwrap().split(' ').next();
    let script = base64::engine::general_purpose::STANDARD.decode(script.unwrap());
    assert_eq!(
        script.unwrap(),
        include_bytes!("../../../scripts/install.sh")
    );
    let how = format!(
        "| base64 -d | sh -s -- --channel dev {}",
        env!("BANDA_VERSION")
    );
    assert!(asked.trim().ends_with(&how), "{how}");

    let failed = ends(&installing("full"));
    let why = json!({ "state": "failed", "why": "no room there" });
    assert_eq!(failed["ended"], why);

    // One at an address, until it is cancelled; its ssh goes with it.
    let slow = installing("slow");
    slow.hear(|word| word["lines"][0] == "downloading banda 50");
    let ask = json!({"ssh":"slow"}).to_string();
    let again = there
        .0
        .refused(&["call", "network.install", "--params", &ask]);
    assert_eq!(
        again["error"]["message"],
        "Banda is being installed on slow already"
    );
    let cancelled = there
        .0
        .banda(&["call", "network.cancel_install", "--params", &ask]);
    assert_eq!(cancelled["ok"], Value::Null);
    let failed = ends(&slow);
    assert_eq!(failed["ended"]["why"], "Install was cancelled", "{failed}");
    There::ends(&there.pid("slow"));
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
    for (name, force, said) in [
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
    ] {
        let params = json!({ "name": name, "force": force }).to_string();
        let args = ["call", "network.stop_there", "--params", &params];
        let answer = match said {
            "stopped" | "working" => there.0.banda(&args)["ok"].clone(),
            _ => there.0.refused(&args)["error"]["message"].clone(),
        };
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
    // A port of this machine's that this test holds: the next one is free
    // enough, or the one after.
    let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port();
    let opens = |name: &str, same: bool| {
        let ask = json!({ "name": name, "port": port, "same": same });
        let stream = Hearing::of(&there.0, "network.open_port", &ask, LONG);
        let said = stream.hear(|word| word["state"] != "opening");
        (stream, said)
    };
    let (heard, open) = opens("arc", false);
    assert_eq!(open["state"], "open", "{open}");
    let next = u16::try_from(open["port"].as_u64().unwrap()).unwrap();
    assert!((port + 1..port + 10).contains(&next), "{open}");
    // No hold pings it: its own ssh ends it once that machine is silent.
    assert!(there.silence("arc") < 30);
    // At that number alone, it is taken.
    assert_eq!(opens("arc", true).1, json!({ "state": "taken" }));
    drop(held);
    // Let go of, it may be held a moment more: by another test's
    // connection given it meanwhile, or by a child just forked, which has
    // the listener until its program starts (#3945).
    let own = common::wait_for(LONG, || {
        let own = opens("arc", true);
        (own.1["state"] != "taken").then_some(own)
    });
    let (_own, said) = own.expect("the port was let go of");
    assert_eq!(said, json!({ "state": "open", "port": port }));
    let (_, ends) = opens("ends", false);
    let why = format!("ssh to ends did not open its port {port}.");
    assert_eq!(ends, json!({ "state": "refused", "why": why }));
    // A bad port is refused while the other streams stay open.
    let bad = json!({ "name": "arc", "port": 0 }).to_string();
    let refused = there
        .0
        .refused(&["call", "network.open_port", "--params", &bad]);
    assert_eq!(refused["error"]["code"], "invalid", "{refused}");
    // Heard no more, it listens no more.
    assert!(std::net::TcpStream::connect(("127.0.0.1", next)).is_ok());
    drop(heard);
    let closed = common::wait_for(LONG, || {
        std::net::TcpStream::connect(("127.0.0.1", next))
            .is_err()
            .then_some(())
    });
    assert!(closed.is_some(), "it is open with nobody hearing it");
}
