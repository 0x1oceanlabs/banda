//! A terminal calls its Person as an Agent does (ADR 0161): a long
//! command that ended, the bell and a program's notice call, as the
//! window hears them; seeing the terminal takes the call back.
#![cfg(unix)]

mod common;

use banda_kernel::Stream;
use banda_terminal::Terminals;
use banda_terminal::model::{Calls, Look, TerminalId};
use common::{World, found, marks_commands, until as shown_until};
use serde_json::json;
use std::time::Duration;

/// What the window hears next of the Project's calls.
async fn heard(calls: &mut Stream) -> Calls {
    let said = tokio::time::timeout(Duration::from_secs(10), calls.recv())
        .await
        .expect("the calls changed in time")
        .expect("the calls go on");
    serde_json::from_value(said).unwrap()
}

/// What the window hears until `wanted` holds for it.
async fn until(calls: &mut Stream, wanted: impl Fn(&Calls) -> bool) -> Calls {
    loop {
        let calls = heard(calls).await;
        if wanted(&calls) {
            return calls;
        }
    }
}

#[tokio::test]
async fn the_bell_and_a_notice_ask_and_the_persons_look_takes_it_back() {
    let world = World::new().await;
    let mut calls = world.calls().await;
    assert!(heard(&mut calls).await.terminals.is_empty());
    let terminal = world.run("printf 'no match\\a'; sleep 30").await;
    let rang = until(&mut calls, |calls| !calls.terminals.is_empty()).await;
    let called = rang.terminals[0].called.clone().unwrap();
    assert_eq!(rang.terminals[0].terminal, terminal);
    assert_eq!(
        (called.look, called.words.as_str()),
        (Look::Asking, "rang the bell")
    );

    world
        .call("terminal.seen", json!({ "terminal": terminal }))
        .await
        .unwrap();
    until(&mut calls, |calls| calls.terminals.is_empty()).await;

    let other = TerminalId::new();
    world
        .open(
            other,
            "printf '\\033]9;Approve running cargo test?\\007'; sleep 30",
        )
        .await
        .unwrap();
    let asked = until(&mut calls, |calls| !calls.terminals.is_empty()).await;
    assert_eq!(
        asked.terminals[0].called.as_ref().unwrap().words,
        "Approve running cargo test?"
    );
}

#[tokio::test]
async fn a_long_command_in_a_marked_shell_calls_as_it_ends_named_as_it_ran() {
    // A shell that marks where a command starts, which times it: not a
    // bash before 4.4, as macOS's 3.2, whose commands end unmarked.
    let marking = ["bash", "zsh"].into_iter().find_map(|name| {
        let shell = found(name)?;
        marks_commands(name, &shell).then_some(shell)
    });
    let Some(shell) = marking else { return };
    let config = tempfile::tempdir().unwrap();
    std::fs::write(config.path().join("terminal.toml"), "notify-after = 0.5\n").unwrap();
    let shells = tempfile::tempdir().unwrap();
    let terminals = Terminals::new()
        .config_in(config.path().to_owned())
        .shells_in(shells.path().to_owned());
    let world = World::with(terminals).await;
    let home = tempfile::tempdir().unwrap();
    let terminal = TerminalId::new();
    let open = json!({
        "terminal": terminal, "program": shell,
        "env": { "HOME": home.path() },
        "size": { "cols": 100, "rows": 30 },
    });
    world.call("terminal.open", open).await.unwrap();
    let mut calls = world.calls().await;
    assert!(heard(&mut calls).await.terminals.is_empty());
    // A short one calls no one; the long one that fails does.
    let typed = "true; sleep 2; false\r";
    // Its marked prompt first, so the line is the shell's.
    let mut watching = world.watch(terminal).await;
    shown_until(&mut watching, |screen| screen.contains("\x1b]133;A")).await;
    let write = json!({ "terminal": terminal, "data": typed });
    world.call("terminal.write", write).await.unwrap();
    // Once it ran a while it says since when, and calls no one (decision
    // 5).
    let running = until(&mut calls, |calls| !calls.terminals.is_empty()).await;
    assert!(running.terminals[0].runs.is_some(), "{running:?}");
    assert_eq!(running.terminals[0].called, None, "{running:?}");
    let called = |calls: &Calls| {
        calls
            .terminals
            .first()
            .is_some_and(|one| one.called.is_some())
    };
    let ended = until(&mut calls, called).await;
    assert_eq!(ended.terminals[0].runs, None, "{ended:?}");
    let called = ended.terminals[0].called.clone().unwrap();
    assert_eq!(called.look, Look::Failed, "{called:?}");
    assert!(called.words.starts_with("exit 1 · ran "), "{called:?}");
    assert!(called.name.starts_with("sleep"), "{called:?}");
}
