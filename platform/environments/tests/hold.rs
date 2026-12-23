//! The terminals' holder (ADR 0175), driven as the engine drives it: a
//! real `sh` on a terminal in a holder of its own, read, typed to,
//! resized and stopped, and met again by the next owner with its tail.
#![cfg(unix)]

use banda_environments::hold::{self, Holder, Left};
use banda_kernel::{KeptTerminal, Program, PtySize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};

const SIZE: PtySize = PtySize { rows: 24, cols: 80 };

/// A holder on a socket in a folder of its own, in a runtime of its own,
/// as `banda hold` is a process of its own; it says once it ended.
fn holder() -> (tempfile::TempDir, PathBuf, std::sync::mpsc::Receiver<()>) {
    let folder = tempfile::tempdir().unwrap();
    let socket = folder.path().join("hold.sock");
    let ends = serving(&socket, "a");
    (folder, socket, ends)
}

/// A holder of Banda's `build` on `socket`, as [`holder`] starts one.
fn serving(socket: &Path, build: &'static str) -> std::sync::mpsc::Receiver<()> {
    let serving = socket.to_owned();
    let (ended, ends) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(hold::serve(&serving, build)).unwrap();
        let _ = ended.send(());
    });
    // Its file is there a moment before it listens (#5284's macOS run).
    for _ in 0..100 {
        if std::os::unix::net::UnixStream::connect(socket).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    ends
}

fn sh(script: &str) -> Program {
    let mut program = Program::terminal("sh", vec!["-c".into(), script.into()]);
    program.env.insert("PS1".into(), "$ ".into());
    program
}

/// Reads `output` till what it printed holds `wanted`.
async fn until(output: &mut (impl AsyncRead + Unpin), wanted: &str) -> String {
    let mut seen = Vec::new();
    let mut chunk = [0; 4096];
    let read = async {
        while !String::from_utf8_lossy(&seen).contains(wanted) {
            let read = output.read(&mut chunk).await.unwrap();
            assert!(read > 0, "it ended before it printed {wanted:?}");
            seen.extend(&chunk[..read]);
        }
    };
    tokio::time::timeout(Duration::from_secs(10), read)
        .await
        .unwrap_or_else(|_| panic!("no {wanted:?} in {:?}", String::from_utf8_lossy(&seen)));
    String::from_utf8_lossy(&seen).into_owned()
}

async fn owner(socket: &Path) -> (Holder, Vec<KeptTerminal>) {
    Holder::connect(socket).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_in_the_holder_is_read_typed_to_and_ends_with_its_status() {
    let (_folder, socket, _) = holder();
    let (holder, kept) = owner(&socket).await;
    assert_eq!(holder.left(), Left::None);
    assert!(kept.is_empty());
    let (mut started, mut pty) = holder
        .spawn(&sh("echo hi; read x; echo got $x; exit 3"), SIZE, "{}")
        .unwrap();
    assert!(started.id().is_some());
    until(&mut pty.output, "hi").await;
    pty.input.write_all(b"yo\n").await.unwrap();
    until(&mut pty.output, "got yo").await;
    let status = started.wait().await.unwrap();
    assert_eq!(status.code(), Some(3));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_size_reaches_the_program() {
    let (_folder, socket, _) = holder();
    let (holder, _) = owner(&socket).await;
    let (_started, mut pty) = holder.spawn(&sh("read x; stty size"), SIZE, "{}").unwrap();
    pty.control
        .resize(PtySize {
            rows: 30,
            cols: 100,
        })
        .unwrap();
    // The size is sent before what is typed, on the one connection.
    pty.input.write_all(b"\n").await.unwrap();
    until(&mut pty.output, "30 100").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_next_owner_meets_each_terminal_with_its_tail_and_holds_it_on() {
    let (_folder, socket, _) = holder();
    let (first, _) = owner(&socket).await;
    let (_, mut pty) = first
        .spawn(&sh("echo before; exec cat"), SIZE, r#"{"terminal":"a"}"#)
        .unwrap();
    until(&mut pty.output, "before").await;
    // What the engine leaves for the next, beside what it started with.
    pty.control.keep(r#"{"history":"b"}"#).unwrap();
    first.handover().unwrap();
    drop(pty);
    drop(first);
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (next, mut kept) = owner(&socket).await;
    assert_eq!(next.left(), Left::Handover);
    assert_eq!(kept.len(), 1);
    let mut it = kept.remove(0);
    assert_eq!(it.meta, r#"{"terminal":"a"}"#);
    assert_eq!(it.record, r#"{"history":"b"}"#);
    assert_eq!(it.size, SIZE);
    assert!(String::from_utf8_lossy(&it.tail).contains("before"));
    assert_eq!(
        it.printed,
        it.tail.len() as u64,
        "all it printed is in its tail"
    );
    it.pty.input.write_all(b"again\n").await.unwrap();
    until(&mut it.pty.output, "again").await;
    // What the last engine left was for the next owner alone.
    let (_third, mut kept) = owner(&socket).await;
    assert_eq!(
        (kept[0].meta.as_str(), kept[0].record.as_str()),
        (r#"{"terminal":"a"}"#, "")
    );
    // Stopped by its session, as one of the engine's own is.
    kept[0].started.stop(Duration::from_secs(1)).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_owner_that_went_without_a_word_left_as_a_crash_and_a_new_one_takes_over() {
    let (_folder, socket, _) = holder();
    let (first, _) = owner(&socket).await;
    let (_kept, _pty) = first.spawn(&sh("exec cat"), SIZE, "{}").unwrap();
    let (second, kept) = owner(&socket).await;
    assert_eq!(second.left(), Left::Crash);
    assert_eq!(kept.len(), 1);
    // The first, told it owns the holder no more, starts nothing there.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(first.spawn(&sh("true"), SIZE, "{}").is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_owner_gone_with_no_word_leaves_its_terminals_and_an_end_ends_them() {
    let (_folder, socket, ended) = holder();
    // An engine of its own, which goes whole, as a process does.
    let engine = tokio::runtime::Runtime::new().unwrap();
    let pid = {
        let socket = socket.clone();
        let spawned = engine.spawn(async move {
            let (holder, _) = owner(&socket).await;
            // One that hears no hangup and no TERM ends all the same.
            let deaf = "trap '' HUP TERM; echo ready; while :; do sleep 1; done";
            let (started, mut pty) = holder.spawn(&sh(deaf), SIZE, "{}").unwrap();
            until(&mut pty.output, "ready").await;
            let pid = started.id().unwrap();
            std::mem::forget((holder, started, pty));
            pid
        });
        spawned.await.unwrap()
    };
    engine.shutdown_background();
    // As after a crash: the next engine meets it, with what it was
    // started with and nothing left for it.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (next, kept) = owner(&socket).await;
    assert_eq!(next.left(), Left::Crash);
    assert_eq!((kept[0].meta.as_str(), kept[0].record.as_str()), ("{}", ""));
    assert!(alive(pid));
    // Quit.
    next.end().unwrap();
    tokio::task::spawn_blocking(move || ended.recv_timeout(Duration::from_secs(10)))
        .await
        .unwrap()
        .expect("the holder ended");
    assert!(!socket.exists());
    // Its program was stopped with it, as a close stops one.
    for _ in 0..100 {
        if !alive(pid) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the program outlived its holder");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_runs_in_front_is_said_for_a_program_that_prints_nothing() {
    let (_folder, socket, _) = holder();
    let (holder, _) = owner(&socket).await;
    let (started, mut pty) = holder.spawn(&sh("exec sh -i"), SIZE, "{}").unwrap();
    until(&mut pty.output, "$ ").await;
    let shell = started.id();
    assert_eq!(pty.control.front(), shell);
    // The shell prints the line's end, then starts it: nothing after.
    pty.input.write_all(b"sleep 30\n").await.unwrap();
    for _ in 0..100 {
        if pty.control.front() != shell {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the shell stayed in front while sleep ran");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_read_to_its_end_and_let_go_of_still_says_how_it_ended() {
    let (_folder, socket, _) = holder();
    let (holder, _) = owner(&socket).await;
    let (mut started, mut pty) = holder.spawn(&sh("echo bye; exit 1"), SIZE, "{}").unwrap();
    // As the terminal App reads: to the end, and lets go of what it read.
    let mut all = Vec::new();
    let _ = pty.output.read_to_end(&mut all).await;
    drop(pty);
    let status = tokio::time::timeout(Duration::from_secs(10), started.wait()).await;
    assert_eq!(status.unwrap().unwrap().code(), Some(1));
}

// Linux's `setsid` leaves a program behind; macOS has none.
#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn a_terminal_let_go_of_whose_program_ended_is_forgotten_though_another_holds_it() {
    let (_folder, socket, ended) = holder();
    let (holder, _) = owner(&socket).await;
    // What it left behind holds the PTY open: no end is ever read on it.
    let (mut started, pty) = holder
        .spawn(&sh("setsid sleep 5 & exit 0"), SIZE, "{}")
        .unwrap();
    holder.drain();
    drop(pty);
    started.wait().await.unwrap();
    tokio::task::spawn_blocking(move || ended.recv_timeout(Duration::from_secs(10)))
        .await
        .unwrap()
        .expect("the holder ended");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_drained_holder_takes_no_terminal_and_ends_with_its_last() {
    let (_folder, socket, ended) = holder();
    let (holder, _) = owner(&socket).await;
    let (mut started, mut pty) = holder.spawn(&sh("read x"), SIZE, "{}").unwrap();
    holder.drain();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(holder.spawn(&sh("true"), SIZE, "{}").is_err());
    pty.input.write_all(b"\n").await.unwrap();
    started.wait().await.unwrap();
    tokio::task::spawn_blocking(move || ended.recv_timeout(Duration::from_secs(10)))
        .await
        .unwrap()
        .expect("the holder ended");
    assert!(!socket.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_engine_owns_every_holder_drains_those_of_another_build_and_takes_their_terminals_up() {
    let folder = tempfile::tempdir().unwrap();
    let old_socket = folder
        .path()
        .join(format!("hold-v{}.1.sock", hold::VERSION));
    let old_ended = serving(&old_socket, "a");
    let (before, _) = owner(&old_socket).await;
    let (_, old_pty) = before
        .spawn(&sh("read x; echo old"), SIZE, r#"{"t":"old"}"#)
        .unwrap();
    drop(old_pty);
    before.handover().unwrap();
    drop(before);
    // A holder of build "b" beside it, as an engine of "b" starts one.
    let new_socket = folder
        .path()
        .join(format!("hold-v{}.2.sock", hold::VERSION));
    let _new_ended = serving(&new_socket, "b");

    let held = hold::start(Path::new("/nowhere/banda"), folder.path(), None, "b")
        .await
        .unwrap();
    let own = held.own.unwrap();
    assert_eq!(own.build(), "b");
    let [drained] = <[_; 1]>::try_from(held.draining).ok().unwrap();
    assert_eq!(drained.build(), "a");
    let [mut old] = <[_; 1]>::try_from(held.kept).ok().unwrap();
    assert_eq!(old.meta, r#"{"t":"old"}"#);
    // The new takes new terminals, and the old one's goes on.
    let (_, mut new_pty) = own.spawn(&sh("echo new"), SIZE, "{}").unwrap();
    until(&mut new_pty.output, "new").await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(drained.spawn(&sh("true"), SIZE, "{}").is_err());
    old.pty.input.write_all(b"\n").await.unwrap();
    until(&mut old.pty.output, "old").await;
    old.started.wait().await.unwrap();
    drop(old);
    tokio::task::spawn_blocking(move || old_ended.recv_timeout(Duration::from_secs(10)))
        .await
        .unwrap()
        .expect("the drained holder ended with its last terminal");
    // A next engine of "b" meets the one that drained no more, and owns "b"'s.
    drop((own, drained));
    let next = hold::start(Path::new("/nowhere/banda"), folder.path(), None, "b")
        .await
        .unwrap();
    assert_eq!(next.own.unwrap().build(), "b");
    assert!(next.draining.is_empty());
}

/// Whether process `pid` is there, a zombie too, on every Unix: macOS has
/// no `/proc`.
fn alive(pid: u32) -> bool {
    let pid = i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw);
    pid.is_some_and(|pid| rustix::process::test_kill_process(pid).is_ok())
}
