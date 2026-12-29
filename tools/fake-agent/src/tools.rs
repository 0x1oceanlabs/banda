//! Scripted tool-call, media, command and permission scenarios (`cat`,
//! `doing`, `run`, `look at the screen`, `tool images`, `edit`, `propose`,
//! `ask`).

use crate::{Fake, PIXEL, prompt, say, steered_on, text, util_edit};
use agent_client_protocol::schema::v1::{
    Content, ContentBlock, Diff, ImageContent, PermissionOption, PermissionOptionKind,
    RequestPermissionOutcome, RequestPermissionRequest, SessionId, SessionUpdate, StopReason,
    Terminal, TextContent, ToolCall, ToolCallContent, ToolCallLocation, ToolCallStatus,
    ToolCallUpdate, ToolCallUpdateFields, ToolKind,
};
use agent_client_protocol::{Client, ConnectionTo, Error};
use serde_json::json;
use std::sync::atomic::Ordering;
use tokio::sync::mpsc;

/// `walk`: reads `notes.md` at its second line, then, once a message is
/// sent into its turn, appends a line to `src/util.ts` and shows the
/// change, naming each file and line as a real Harness does (ACP's
/// locations); once another comes, it says it is done.
pub(crate) async fn walk(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    steered: &mut mpsc::UnboundedReceiver<String>,
) -> Result<StopReason, Error> {
    let folder = fake.setup(session).folder;
    let notes = folder.join("notes.md");
    let read = ToolCall::new("walk-read", "Read notes.md")
        .kind(ToolKind::Read)
        .status(ToolCallStatus::Completed)
        .locations(vec![ToolCallLocation::new(notes).line(2)]);
    say(cx, session, SessionUpdate::ToolCall(read))?;
    if steered_on(fake, session, steered).await.is_none() {
        return Ok(StopReason::Cancelled);
    }
    let edit = util_edit("walk-edit", &folder, "export const three = 3", Some(2));
    say(cx, session, SessionUpdate::ToolCall(edit))?;
    if steered_on(fake, session, steered).await.is_none() {
        return Ok(StopReason::Cancelled);
    }
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("I walked the files.")),
    )?;
    Ok(StopReason::EndTurn)
}

/// The files a prompt that starts with `cat` names, each as the Person
/// wrote it, without the `@` a Message box's chip puts before it.
pub(crate) fn cat_of(words: &str) -> Option<Vec<String>> {
    let mut words = words.split_whitespace();
    (words.next()? == "cat").then(|| {
        words
            .map(|name| name.trim_start_matches('@').to_owned())
            .collect()
    })
}

/// `cat`: reads each of `names` in the session's folder, as a real
/// Harness reads on the machine it runs on, naming the whole path it read
/// (ACP's locations), and replies with what each holds.
pub(crate) fn cat(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    names: &[String],
) -> Result<StopReason, Error> {
    let folder = fake.setup(session).folder;
    let mut said = Vec::new();
    for (at, name) in names.iter().enumerate() {
        let file = folder.join(name);
        let read = ToolCall::new(format!("cat-{at}"), format!("Read {name}"))
            .kind(ToolKind::Read)
            .status(ToolCallStatus::Completed)
            .locations(vec![ToolCallLocation::new(file.clone())]);
        say(cx, session, SessionUpdate::ToolCall(read))?;
        // This throwaway trial checks the file inside the actual ACP process.
        if let Some(size) = file
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("probe5765-"))
            .and_then(|s| s.parse::<usize>().ok())
        {
            use std::io::Read;
            let mut input = std::fs::File::open(&file).unwrap();
            let mut buffer = vec![0u8; 65536];
            let mut at = 0usize;
            loop {
                let n = input.read(&mut buffer).unwrap();
                if n == 0 {
                    break;
                }
                for &byte in &buffer[..n] {
                    assert_eq!(byte, (at ^ (at >> 8) ^ (at >> 16) ^ (at >> 24)) as u8);
                    at += 1;
                }
            }
            assert_eq!(at, size);
            said.push(format!("Verified every byte of {size}"));
            continue;
        }
        said.push(match std::fs::read_to_string(&file) {
            Ok(held) => format!("{name} holds {}.", held.trim()),
            Err(_) => format!("{name} is not there."),
        });
    }
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text(&said.join(" "))),
    )?;
    Ok(StopReason::EndTurn)
}

/// What `doing` names in `words`: a tool call of a kind, a thought, the
/// reply, or the context compacted.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Doing {
    Call(ToolKind),
    Think,
    Reply,
    Compact,
}

/// What `doing` names in `words`, and what it works on.
pub(crate) fn doing_of(words: &str) -> Option<(Doing, String)> {
    let mut after = words.split_whitespace().skip_while(|word| *word != "doing");
    let doing = match after.nth(1)? {
        "read" => Doing::Call(ToolKind::Read),
        "edit" => Doing::Call(ToolKind::Edit),
        "delete" => Doing::Call(ToolKind::Delete),
        "move" => Doing::Call(ToolKind::Move),
        "search" => Doing::Call(ToolKind::Search),
        "execute" => Doing::Call(ToolKind::Execute),
        "fetch" => Doing::Call(ToolKind::Fetch),
        "other" => Doing::Call(ToolKind::Other),
        "think" => Doing::Think,
        "reply" => Doing::Reply,
        "compact" => Doing::Compact,
        _ => return None,
    };
    Some((doing, after.collect::<Vec<_>>().join(" ")))
}

/// The tool call `doing` makes of `kind` on `on`, titled as Claude Code
/// titles its own: a file's by its path, a search by its pattern, a fetch
/// by its address, a command as it is.
pub(crate) fn call_of(id: String, kind: ToolKind, on: &str, folder: &std::path::Path) -> ToolCall {
    let title = match kind {
        ToolKind::Read => "Read",
        ToolKind::Edit => "Edit",
        ToolKind::Delete => "Delete",
        ToolKind::Move => "Move",
        ToolKind::Search => return ToolCall::new(id, format!("grep \"{on}\"")),
        ToolKind::Fetch => return ToolCall::new(id, format!("Fetch https://{on}")),
        _ => return ToolCall::new(id, on),
    };
    let place = ToolCallLocation::new(folder.join(on));
    ToolCall::new(id, format!("{title} {on}")).locations(vec![place])
}

/// `doing`: works on what each message names, a tool call as Claude Code
/// titles its calls, a thought, the reply or a compaction, until a message
/// names none (see the top).
pub(crate) async fn doing(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    mut words: String,
    steered: &mut mpsc::UnboundedReceiver<String>,
) -> Result<StopReason, Error> {
    let folder = fake.setup(session).folder;
    let mut calls = 0;
    while let Some((doing, on)) = doing_of(&words) {
        calls += 1;
        let id = format!("doing-{calls}");
        let running =
            |call: ToolCall| SessionUpdate::ToolCall(call.status(ToolCallStatus::InProgress));
        let update = match doing {
            Doing::Call(kind) => running(call_of(id.clone(), kind, &on, &folder).kind(kind)),
            // As Claude Code's adapter says it compacts: a call of its tool
            // `compact`.
            Doing::Compact => {
                let meta = json!({ "claudeCode": { "toolName": "compact" } });
                running(ToolCall::new(id.clone(), "Compact").meta(meta.as_object().cloned()))
            }
            Doing::Think => SessionUpdate::AgentThoughtChunk(text(&format!("Thinking: {on}"))),
            Doing::Reply => SessionUpdate::AgentMessageChunk(text(&format!("{on} "))),
        };
        let called = matches!(update, SessionUpdate::ToolCall(_));
        say(cx, session, update)?;
        let Some(next) = steered_on(fake, session, steered).await else {
            return Ok(StopReason::Cancelled);
        };
        let mut next = next;
        if called {
            let mut done = ToolCallUpdateFields::new().status(ToolCallStatus::Completed);
            // What the call answered, as a tool of Banda's answers in
            // words; the turn goes on until the next message.
            let answered = prompt::past_context(&next)
                .strip_prefix("answered ")
                .map(str::to_owned);
            if let Some(answer) = &answered {
                let said = ContentBlock::Text(TextContent::new(answer.clone()));
                done = done.content(vec![ToolCallContent::Content(Content::new(said))]);
            }
            say(
                cx,
                session,
                SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(id, done)),
            )?;
            if answered.is_some() {
                let Some(after) = steered_on(fake, session, steered).await else {
                    return Ok(StopReason::Cancelled);
                };
                next = after;
            }
        }
        words = next;
    }
    let reply = format!("Done: {words}.");
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

/// How the fake runs a command.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Run {
    /// Two lines, sent as they are printed, as Codex sends them.
    Quiet,
    /// More than Banda keeps, in large pieces.
    Loud,
    /// As Claude Code sends it: all it printed once it is done, then the
    /// terminal; here with an exit it does not know.
    AtOnce,
}

/// Runs the tests as Codex shows a command: its output in pieces, then how
/// it exited; as one block of text at the end for a client that does not
/// take pieces. Loud, it prints far more than a Thread keeps.
pub(crate) async fn run(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    how: Run,
) -> Result<(), Error> {
    let id = "run-1";
    let terminal = || vec![ToolCallContent::Terminal(Terminal::new(id))];
    let call = if how == Run::AtOnce {
        let command = "cd /tmp/app && pnpm test";
        let input = json!({ "command": command, "description": "Run the tests" });
        ToolCall::new(id, command).raw_input(input)
    } else {
        ToolCall::new(id, "Run the tests").content(terminal())
    }
    .kind(ToolKind::Execute)
    .status(ToolCallStatus::InProgress);
    say(cx, session, SessionUpdate::ToolCall(call))?;
    let lines: Vec<String> = match how {
        // Seventy pieces of a thousand lines: over 4 MB.
        Run::Loud => (0..70)
            .map(|piece| {
                (0..1000)
                    .map(|n| format!("{:>6} {}\n", piece * 1000 + n, "x".repeat(60)))
                    .collect()
            })
            .collect(),
        Run::Quiet => vec!["test one ... ok\n".into(), "test two ... ok\n".into()],
        Run::AtOnce => vec!["test one ... ok\ntest two ... ok\n".into()],
    };
    let pieces = fake.output.load(Ordering::Relaxed);
    if pieces {
        for line in &lines {
            let meta = json!({ "terminal_output_delta": { "terminal_id": id, "data": line } });
            let update = ToolCallUpdate::new(id, ToolCallUpdateFields::new())
                .meta(meta.as_object().cloned());
            say(cx, session, SessionUpdate::ToolCallUpdate(update))?;
        }
    }
    let ended = ToolCallUpdateFields::new().status(ToolCallStatus::Completed);
    let ended = if !pieces {
        let block = format!("```console\n{}```", lines.concat());
        ended.content(vec![block.into()])
    } else if how == Run::AtOnce {
        ended.content(terminal())
    } else {
        ended
    };
    let code = if how == Run::AtOnce {
        json!(null)
    } else {
        json!(0)
    };
    let exit = json!({ "terminal_exit": { "terminal_id": id, "exit_code": code, "signal": null } });
    let update = ToolCallUpdate::new(id, ended).meta(exit.as_object().cloned());
    say(cx, session, SessionUpdate::ToolCallUpdate(update))?;
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("The tests passed.")),
    )?;
    Ok(())
}

pub(crate) fn look_at_screen(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    // The picture is `screen.png` of the session's folder, where one
    // is, else a small one of its own.
    let folder = fake.setup(session).folder.clone();
    let data = match std::fs::read(folder.join("screen.png")) {
        Ok(bytes) => {
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD.encode(bytes)
        }
        Err(_) => PIXEL.to_owned(),
    };
    let call = ToolCall::new("look-1", "mcp__banda__screen_shot")
        .kind(ToolKind::Other)
        .status(ToolCallStatus::InProgress);
    say(cx, session, SessionUpdate::ToolCall(call))?;
    let answer = json!({
        "part": "the whole screen",
        "screen_width": 2880,
        "screen_height": 1800,
        "width": 1920,
        "height": 1200,
        "taken": "2026-12-04 21:40:12 UTC",
    });
    let fields = ToolCallUpdateFields::new()
        .status(ToolCallStatus::Completed)
        .content(vec![
            ToolCallContent::Content(Content::new(ContentBlock::Text(TextContent::new(
                answer.to_string(),
            )))),
            ToolCallContent::Content(Content::new(ContentBlock::Image(ImageContent::new(
                data,
                "image/png",
            )))),
        ]);
    let update = ToolCallUpdate::new("look-1", fields);
    say(cx, session, SessionUpdate::ToolCallUpdate(update))?;
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("I looked at the screen.")),
    )?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn tool_images(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    words: &str,
) -> Result<StopReason, Error> {
    let image = || {
        ToolCallContent::Content(Content::new(ContentBlock::Image(ImageContent::new(
            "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",
            "image/png",
        ))))
    };
    if !words.contains("update only") {
        let call = ToolCall::new("shot-1", "Screenshot result")
            .kind(ToolKind::Fetch)
            .status(ToolCallStatus::InProgress)
            .content(vec![image()]);
        say(cx, session, SessionUpdate::ToolCall(call))?;
    }
    let content = vec![
        ToolCallContent::Content(Content::new(ContentBlock::Text(TextContent::new(
            "Before the screenshot.",
        )))),
        image(),
        ToolCallContent::Content(Content::new(ContentBlock::Image(ImageContent::new(
            "bad-base64",
            "image/png",
        )))),
        image(),
        ToolCallContent::Content(Content::new(ContentBlock::Text(TextContent::new(
            "After the screenshot.",
        )))),
    ];
    let fields = ToolCallUpdateFields::new()
        .title("Screenshot result")
        .status(ToolCallStatus::Completed);
    let fields = if words.contains("raw") {
        let parts: Vec<_> = content
            .into_iter()
            .filter_map(|part| match part {
                ToolCallContent::Content(content) => Some(content.content),
                _ => None,
            })
            .collect();
        fields.raw_output(json!({"result":{"content": parts}, "error":null}))
    } else {
        fields.content(content)
    };
    let update = ToolCallUpdate::new("shot-1", fields);
    say(cx, session, SessionUpdate::ToolCallUpdate(update))?;
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("The screenshots are ready.")),
    )?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn edit(cx: &ConnectionTo<Client>, session: &SessionId) -> Result<StopReason, Error> {
    let diff = Diff::new("/work/notes.md", "one\n2\nthree\nfour\n")
        .old_text("one\ntwo\nthree\n".to_owned());
    let call = ToolCall::new("edit-1", "Edit notes.md")
        .kind(ToolKind::Edit)
        .status(ToolCallStatus::Completed)
        .content(vec![ToolCallContent::Diff(diff)]);
    say(cx, session, SessionUpdate::ToolCall(call))?;
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("I edited notes.md.")),
    )?;
    Ok(StopReason::EndTurn)
}

pub(crate) async fn propose(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    words: &str,
) -> Result<StopReason, Error> {
    let tool = "plan-1";
    let input = json!({ "plan": "# Tidy the notes\n\n1. Read them.\n2. Sort them." });
    say(
        cx,
        session,
        SessionUpdate::ToolCall(
            ToolCall::new(tool, "Approve Plan")
                .kind(ToolKind::SwitchMode)
                .status(ToolCallStatus::Pending)
                .raw_input(input.clone()),
        ),
    )?;
    let options = vec![
        PermissionOption::new(
            "acceptEdits",
            "Yes, auto-accept edits",
            PermissionOptionKind::AllowAlways,
        ),
        PermissionOption::new(
            "default",
            "Yes, manually approve edits",
            PermissionOptionKind::AllowOnce,
        ),
        PermissionOption::new(
            "plan",
            "No, keep planning",
            PermissionOptionKind::RejectOnce,
        ),
    ];
    let fields = ToolCallUpdateFields::new()
        .title("Approve Plan")
        .kind(ToolKind::SwitchMode)
        .raw_input(input);
    let question =
        RequestPermissionRequest::new(session.clone(), ToolCallUpdate::new(tool, fields), options);
    let answer = cx.send_request(question).block_task().await?;
    let RequestPermissionOutcome::Selected(selected) = answer.outcome else {
        return Ok(StopReason::Cancelled);
    };
    if selected.option_id.0.as_ref() == "plan" {
        if words.contains("and go on") {
            let more = SessionUpdate::AgentMessageChunk(text("I go on."));
            say(cx, session, more)?;
        }
        return Ok(StopReason::Cancelled);
    }
    if let Some(update) = fake.leave_plan(session) {
        say(cx, session, update)?;
    }
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("The notes are tidy.")),
    )?;
    Ok(StopReason::EndTurn)
}

pub(crate) async fn ask(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let tool = "check-1";
    say(
        cx,
        session,
        SessionUpdate::ToolCall(
            ToolCall::new(tool, "Run a check")
                .kind(ToolKind::Execute)
                .status(ToolCallStatus::Pending),
        ),
    )?;
    let options = vec![
        PermissionOption::new("allow", "Allow", PermissionOptionKind::AllowOnce),
        PermissionOption::new("always", "Always allow", PermissionOptionKind::AllowAlways),
        PermissionOption::new("reject", "Reject", PermissionOptionKind::RejectOnce),
    ];
    let question = RequestPermissionRequest::new(
        session.clone(),
        ToolCallUpdate::new(tool, ToolCallUpdateFields::new().title("Run a check")),
        options,
    );
    let answer = cx.send_request(question).block_task().await?;
    let allowed = match answer.outcome {
        RequestPermissionOutcome::Cancelled => return Ok(StopReason::Cancelled),
        RequestPermissionOutcome::Selected(selected) => selected.option_id.0.as_ref() != "reject",
        _ => false,
    };
    let (status, reply) = if allowed {
        (ToolCallStatus::Completed, "The check passed.")
    } else {
        (ToolCallStatus::Failed, "I did not run the check.")
    };
    say(
        cx,
        session,
        SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
            tool,
            ToolCallUpdateFields::new().status(status),
        )),
    )?;
    say(cx, session, SessionUpdate::AgentMessageChunk(text(reply)))?;
    Ok(StopReason::EndTurn)
}
