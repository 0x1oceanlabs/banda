//! The terminals' holder (ADR 0175), driven as the engine drives it: a
//! real `sh` on a terminal in a holder of its own, read, typed to,
//! resized and stopped, and met again by the next owner with its tail.
#![cfg(unix)]

use banda_environments::hold::{self, Holder, Kept, Left};
use banda_kernel::{Program, PtySize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};

const SIZE: PtySize = PtySize { rows: 24, cols: 80 };

/// A holder on a socket in a folder of its own, in a runtime of its own,
/// as `banda hold` is a process of its own; it says once it ended.
fn holder() -> (tempfile::TempDir, PathBuf, std::sync::mpsc::Receiver<()>) {
    let folder = tempfile::tempdir().unwrap();
    let socket = folder.path().join("hold.sock");
    let serving = socket.clone();
    let (ended, ends) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(hold::serve(&serving)).unwrap();
        let _ = ended.send(());
    });
    for _ in 0..100 {
        if socket.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    (folder, socket, ends)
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

async fn owner(socket: &Path) -> (Holder, Vec<Kept>) {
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
    first.handover();
    drop((first, pty));
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (next, mut kept) = owner(&socket).await;
    assert_eq!(next.left(), Left::Handover);
    assert_eq!(kept.len(), 1);
    let mut it = kept.remove(0);
    assert_eq!(it.meta, r#"{"terminal":"a"}"#);
    assert_eq!(it.size, SIZE);
    assert!(String::from_utf8_lossy(&it.tail).contains("before"));
    it.pty.input.write_all(b"again\n").await.unwrap();
    until(&mut it.pty.output, "again").await;
    // Stopped by its session, as one of the engine's own is.
    it.started.stop(Duration::from_secs(1)).await.unwrap();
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
