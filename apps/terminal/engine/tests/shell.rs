//! Banda's shell integration (#1833): a bash, zsh or fish a terminal
//! starts reads the Person's own files as ever, and marks its prompts and
//! commands (OSC 133); a new shell here starts where the last was (#1479).
#![cfg(unix)]

mod common;

use banda_terminal::Terminals;
use banda_terminal::model::{Piece, TerminalId};
use common::{World, found, marks_commands, next, until};
use serde_json::json;
use std::path::Path;

fn write(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

#[tokio::test]
async fn each_shell_reads_its_own_files_and_marks_its_prompts_and_commands() {
    let shells = tempfile::tempdir().unwrap();
    let terminals = Terminals::new().shells_in(shells.path().to_owned());
    let world = World::with(terminals).await;
    let mut tried = Vec::new();
    for name in ["bash", "zsh", "fish"] {
        let Some(shell) = found(name) else { continue };
        tried.push(name);
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        // A prompt command that ends in `;`, and unset words refused.
        let bashrc = "echo from-own-rc\nPROMPT_COMMAND=\"history -a; $PROMPT_COMMAND\"\nset -u\n";
        write(&home.join(".bashrc"), bashrc);
        write(&home.join(".zshenv"), "echo from-own-env\n");
        write(&home.join(".zshrc"), "echo from-own-rc\n");
        write(&home.join(".config/fish/config.fish"), "echo from-own-rc\n");
        let terminal = TerminalId::new();
        let open = json!({
            "terminal": terminal, "program": shell,
            "env": { "HOME": home, "XDG_CONFIG_HOME": home.join(".config") },
            "size": { "cols": 120, "rows": 30 },
        });
        world.call("terminal.open", open).await.unwrap();
        let mut watching = world.watch(terminal).await;
        let prompt = |screen: &str| screen.contains("\x1b]133;A");
        let (screen, _) = until(&mut watching, prompt).await;
        assert!(screen.contains("from-own-rc"), "{name}: {screen:?}");
        if name == "zsh" {
            assert!(screen.contains("from-own-env"), "{screen:?}");
        }
        // Banda's own lines leave the first prompt the status the Person's
        // files ended with.
        if name == "bash" {
            assert!(screen.contains("\x1b]133;D;0"), "{screen:?}");
        }
        let typed = match name {
            "fish" => "echo zd=[$ZDOTDIR] xdg=[$XDG_DATA_DIRS]; false\r",
            // The Person's bashrc refuses unset words, and zsh reads an
            // unquoted [ as a pattern.
            _ => "echo \"zd=[${ZDOTDIR-}] xdg=[${XDG_DATA_DIRS-}]\"; false\r",
        };
        let write = json!({ "terminal": terminal, "data": typed });
        world.call("terminal.write", write).await.unwrap();
        let ended = |screen: &str| screen.contains("\x1b]133;D;1");
        let (screen, _) = until(&mut watching, ended).await;
        // bash before 4.4, as macOS's 3.2, has no PS0: only its prompts
        // are marked (shell/banda.bash).
        if marks_commands(name, &shell) {
            assert!(screen.contains("\x1b]133;C"), "{name}: {screen:?}");
        }
        for wrong in ["syntax error", "unbound variable", "command not found"] {
            assert!(!screen.contains(wrong), "{name}: {screen:?}");
        }
        // What Banda started it with is put back.
        for said in ["zd=[", "xdg=["] {
            let ours = format!("{said}{}", shells.path().display());
            assert!(!screen.contains(&ours), "{name}: {screen:?}");
        }
        world
            .call("terminal.close", json!({ "terminal": terminal }))
            .await
            .unwrap();
    }
    assert!(!tried.is_empty(), "no bash, zsh or fish here");
}

/// ble.sh, the line editor of Omarchy's bash, attached as the Person's
/// bashrc ends, hides their prompt command and puts it back as each
/// prompt comes: what Banda set after was dropped, so no command's end
/// was marked. Banda adds its marks in ble.sh's hook there. This stands in
/// for it: it keeps the prompt command, and gives it back between its
/// hooks and its run.
#[tokio::test]
async fn a_bash_under_ble_sh_marks_its_prompts_and_commands() {
    let Some(shell) = found("bash") else { return };
    if !marks_commands("bash", &shell) {
        return;
    }
    let shells = tempfile::tempdir().unwrap();
    let terminals = Terminals::new().shells_in(shells.path().to_owned());
    let world = World::with(terminals).await;
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let ble = r#"
BLE_ATTACHED=1
_ble_precmd=() _ble_kept=('echo from-own-prompt-command')
blehook() {
  [[ $1 == PRECMD+=* ]] && _ble_precmd+=("${1#PRECMD+=}")
}
_ble_prompt() {
  local status=$? one
  PROMPT_COMMAND=("${_ble_kept[@]}")
  for one in "${_ble_precmd[@]}"; do (exit "$status"); "$one"; done
  for one in "${PROMPT_COMMAND[@]}"; do (exit "$status"); eval "$one"; done
  _ble_kept=("${PROMPT_COMMAND[@]}") PROMPT_COMMAND=(_ble_prompt)
}
PROMPT_COMMAND=(_ble_prompt)
"#;
    write(&home.join(".bashrc"), ble);
    let terminal = TerminalId::new();
    let open = json!({
        "terminal": terminal, "program": shell,
        "env": { "HOME": home },
        "size": { "cols": 120, "rows": 30 },
    });
    world.call("terminal.open", open).await.unwrap();
    let mut watching = world.watch(terminal).await;
    until(&mut watching, |screen| screen.contains("\x1b]133;A")).await;
    let write = json!({ "terminal": terminal, "data": "false\r" });
    world.call("terminal.write", write).await.unwrap();
    // Its end, then the Person's own prompt command, then the prompt: what
    // is set at the first prompt alone is gone by this one.
    let again = |screen: &str| {
        (screen.split("\x1b]133;D;1").nth(1))
            .and_then(|after| after.split("from-own-prompt-command").nth(1))
            .is_some_and(|after| after.contains("\x1b]133;A"))
    };
    let (screen, _) = until(&mut watching, again).await;
    assert!(screen.contains("\x1b]133;C"), "{screen:?}");
    assert!(!screen.contains("command not found"), "{screen:?}");
    world
        .call("terminal.close", json!({ "terminal": terminal }))
        .await
        .unwrap();
}

/// The Person's shell, which shows where it is, named alone: the words
/// Banda started it with for its marks are not the Person's.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn a_new_shell_here_starts_where_the_last_one_was() {
    let shells = tempfile::tempdir().unwrap();
    let world = World::with(Terminals::new().shells_in(shells.path().to_owned())).await;
    let terminal = TerminalId::new();
    let open = json!({ "terminal": terminal, "size": { "cols": 100, "rows": 30 } });
    world.call("terminal.open", open.clone()).await.unwrap();
    let mut watching = world.watch(terminal).await;
    let typed = json!({ "terminal": terminal, "data": "mkdir -p deep && cd deep\r" });
    world.call("terminal.write", typed).await.unwrap();
    let deep =
        |piece: &Piece| matches!(piece, Piece::Titled { title } if title.folder.ends_with("deep"));
    let heard = next(&mut watching, deep).await;
    let Some(Piece::Titled { title }) = heard else {
        panic!("it heard where it is: {heard:?}")
    };
    assert!(!title.program.contains(' '), "{title:?}");
    let typed = json!({ "terminal": terminal, "data": "exit\r" });
    world.call("terminal.write", typed).await.unwrap();
    let exited = |piece: &Piece| matches!(piece, Piece::Exited { .. });
    assert!(next(&mut watching, exited).await.is_some());

    world.call("terminal.open", open).await.unwrap();
    let mut again = world.watch(terminal).await;
    let typed = json!({ "terminal": terminal, "data": "echo at=$(pwd)\r" });
    world.call("terminal.write", typed).await.unwrap();
    let (screen, _) = until(&mut again, |screen| screen.contains("at=/")).await;
    let at = screen.split("at=/").nth(1).unwrap_or_default();
    assert!(
        at.lines()
            .next()
            .unwrap_or_default()
            .trim()
            .ends_with("deep"),
        "{screen:?}"
    );
    world
        .call("terminal.close", json!({ "terminal": terminal }))
        .await
        .unwrap();
}
