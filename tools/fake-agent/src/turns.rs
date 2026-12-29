//! Scripted turn scenarios that need no file writes: pacing, steering,
//! plans, session inspection, memory, commands, and background continuations.

use crate::session::remembered;
use crate::{Fake, allowed, choose, commands, crew, prompt, refusals, say, steered_on, text};
use agent_client_protocol::schema::v1::{
    ContentBlock, Cost, CreateElicitationRequest, ElicitationAction, ElicitationContentValue,
    ElicitationFormMode, ElicitationSchema, ElicitationSessionScope, EnumOption, MessageId,
    MultiSelectPropertySchema, PermissionOption, PermissionOptionKind, Plan, PlanEntry,
    PlanEntryPriority, PlanEntryStatus, RequestPermissionRequest, SessionId, SessionUpdate,
    StopReason, StringPropertySchema, ToolCall, ToolCallStatus, ToolCallUpdate,
    ToolCallUpdateFields, ToolKind, UsageUpdate,
};
use agent_client_protocol::{Client, ConnectionTo, Error};
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::sync::mpsc;

pub(crate) async fn silent(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    words: &str,
) -> Result<StopReason, Error> {
    let seconds = (words.split_whitespace())
        .skip_while(|word| *word != "silent")
        .nth(1)
        .and_then(|word| word.parse().ok())
        .unwrap_or(1);
    let until = tokio::time::Instant::now() + Duration::from_secs(seconds);
    while tokio::time::Instant::now() < until {
        if fake.cancelled(session) {
            return Ok(StopReason::Cancelled);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let reply = format!("I was silent for {seconds} s.");
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) async fn slow(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    for piece in 0..40 {
        if fake.cancelled(session) {
            return Ok(StopReason::Cancelled);
        }
        say(
            cx,
            session,
            SessionUpdate::AgentMessageChunk(text(&format!("{piece} "))),
        )?;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(StopReason::EndTurn)
}

pub(crate) async fn wait(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    steered: &mut mpsc::UnboundedReceiver<String>,
) -> Result<StopReason, Error> {
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("Waiting.")),
    )?;
    loop {
        if fake.cancelled(session) {
            return Ok(StopReason::Cancelled);
        }
        let heard = tokio::time::timeout(Duration::from_millis(50), steered.recv()).await;
        if let Ok(Some(words)) = heard {
            let words = prompt::past_context(&words);
            let reply = format!("Steered: {words}.");
            say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
            return Ok(StopReason::EndTurn);
        }
    }
}

pub(crate) fn steps(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    clear: bool,
) -> Result<StopReason, Error> {
    // A plan of three steps, done one by one, as Claude Code's todos.
    let steps = ["Read the notes", "Fix the typo", "Check the result"];
    for done in 0..=steps.len() {
        let entries = steps
            .iter()
            .enumerate()
            .map(|(at, step)| {
                let status = match at.cmp(&done) {
                    std::cmp::Ordering::Less => PlanEntryStatus::Completed,
                    std::cmp::Ordering::Equal => PlanEntryStatus::InProgress,
                    std::cmp::Ordering::Greater => PlanEntryStatus::Pending,
                };
                PlanEntry::new(*step, PlanEntryPriority::Medium, status)
            })
            .collect();
        say(cx, session, SessionUpdate::Plan(Plan::new(entries)))?;
    }
    if clear {
        say(cx, session, SessionUpdate::Plan(Plan::new(vec![])))?;
    }
    let usage = UsageUpdate::new(52_000, 200_000).cost(Cost::new(0.25, "USD"));
    say(cx, session, SessionUpdate::UsageUpdate(usage))?;
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("All three steps are done.")),
    )?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn remember_word(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    word: &str,
) -> Result<StopReason, Error> {
    let id = format!(
        "kept-{}-{}",
        std::process::id(),
        fake.sessions.fetch_add(1, Ordering::Relaxed)
    );
    fake.keep_reply(session, word, &id);
    let chunk = text(&format!("I will remember {word}.")).message_id(MessageId::new(id));
    say(cx, session, SessionUpdate::AgentMessageChunk(chunk))?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn what_do_you_remember(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let mut kept = fake.kept.lock().unwrap();
    let session_kept = kept
        .entry(session.clone())
        .or_insert_with(|| remembered(session));
    let words: Vec<&str> = session_kept.iter().map(|(word, _)| word.as_str()).collect();
    let reply = format!("I remember: {}.", words.join(", "));
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn twice(cx: &ConnectionTo<Client>, session: &SessionId) -> Result<StopReason, Error> {
    // Two messages, told apart only by their IDs, as Codex's plan and
    // the reply after it.
    for (id, words) in [("m1", "First."), ("m1", " Still first."), ("m2", "Second.")] {
        let chunk = text(words).message_id(MessageId::new(id));
        say(cx, session, SessionUpdate::AgentMessageChunk(chunk))?;
    }
    Ok(StopReason::EndTurn)
}

pub(crate) fn background_detached(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let tool = "detached-1";
    say(
        cx,
        session,
        SessionUpdate::ToolCall(
            ToolCall::new(tool, "Run the server")
                .kind(ToolKind::Execute)
                .status(ToolCallStatus::Completed),
        ),
    )?;
    let (after, its) = (cx.clone(), session.clone());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let mut meta = serde_json::Map::new();
        meta.insert(
            "terminal_exit".to_owned(),
            serde_json::json!({ "terminal_id": tool, "exit_code": null, "signal": null }),
        );
        let exit = ToolCallUpdate::new(tool, ToolCallUpdateFields::new()).meta(meta);
        let _ = say(&after, &its, SessionUpdate::ToolCallUpdate(exit));
        let used = SessionUpdate::UsageUpdate(UsageUpdate::new(70_000, 200_000));
        let _ = say(&after, &its, used);
    });
    Ok(StopReason::EndTurn)
}

pub(crate) struct Background {
    pub(crate) long: bool,
    pub(crate) asks: bool,
    pub(crate) quiet: bool,
    pub(crate) dies: bool,
    pub(crate) pause: bool,
    pub(crate) waits: Option<PathBuf>,
}

pub(crate) async fn background_goes_on(
    fake: Fake,
    after: ConnectionTo<Client>,
    its: SessionId,
    how: Background,
) {
    if let Some(ended) = how.waits {
        let cost = UsageUpdate::new(50_000, 200_000).cost(Cost::new(0.25, "USD"));
        let still = SessionUpdate::AgentMessageChunk(text("Still running. "));
        let _ = say(&after, &its, still);
        let _ = say(&after, &its, SessionUpdate::UsageUpdate(cost));
        while !ended.exists() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        crew::command(&after, &its, false);
        if how.pause {
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }
    let found = SessionUpdate::AgentMessageChunk(text("The task finished."));
    let _ = say(&after, &its, found);
    if how.dies {
        // What it said gets out first.
        tokio::time::sleep(Duration::from_millis(200)).await;
        std::process::exit(3);
    }
    if how.asks {
        let tool = "check-2";
        let check = ToolCall::new(tool, "Run a check")
            .kind(ToolKind::Execute)
            .status(ToolCallStatus::Pending);
        let _ = say(&after, &its, SessionUpdate::ToolCall(check));
        let options = vec![
            PermissionOption::new("allow", "Allow", PermissionOptionKind::AllowOnce),
            PermissionOption::new("reject", "Reject", PermissionOptionKind::RejectOnce),
        ];
        let question = RequestPermissionRequest::new(
            its.clone(),
            ToolCallUpdate::new(tool, ToolCallUpdateFields::new().title("Run a check")),
            options,
        );
        let (status, reply) = if allowed(&after, question, &["allow"]).await {
            (ToolCallStatus::Completed, "The check passed.")
        } else {
            (ToolCallStatus::Failed, "I did not run the check.")
        };
        let ran = ToolCallUpdate::new(tool, ToolCallUpdateFields::new().status(status));
        let _ = say(&after, &its, SessionUpdate::ToolCallUpdate(ran));
        let _ = say(&after, &its, SessionUpdate::AgentMessageChunk(text(reply)));
    }
    if how.quiet {
        return;
    }
    // What the cycle cost ends it, as Claude Code's result does.
    let cost = UsageUpdate::new(60_000, 200_000).cost(Cost::new(0.5, "USD"));
    let ended = SessionUpdate::UsageUpdate(cost);
    if !how.long {
        let _ = say(&after, &its, ended);
        return;
    }
    loop {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if fake.running.lock().unwrap().contains_key(&its) {
            return;
        }
        if fake.cancelled(&its) {
            let _ = say(&after, &its, ended);
            return;
        }
    }
}

pub(crate) fn later(cx: &ConnectionTo<Client>, session: &SessionId) -> Result<StopReason, Error> {
    // What it used, said after the turn ended, as Claude Code does
    // between turns.
    let (after, its) = (cx.clone(), session.clone());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let usage = UsageUpdate::new(150_000, 200_000);
        let _ = say(&after, &its, SessionUpdate::UsageUpdate(usage));
    });
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("Done for now.")),
    )?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn new_command(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("Before")),
    )?;
    say(
        cx,
        session,
        commands::said(true, &fake.setup(session).folder),
    )?;
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text(" and after.")),
    )?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn blocks(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    prompt: &[ContentBlock],
) -> Result<StopReason, Error> {
    let blocks: Vec<String> = prompt
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(format!("[{}]", text.text)),
            _ => None,
        })
        .collect();
    let reply = format!("Blocks: {}", blocks.join(" "));
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn what_did_you_read(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    prompt: &[ContentBlock],
) -> Result<StopReason, Error> {
    // The prompt as it came, for a test of what Banda put before the
    // message, as a moved Thread's history (ADR 0078).
    let read: String = (prompt.iter())
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect();
    let reply = format!("Session {} read: {read}", session.0);
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) async fn limit_wait(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    steered: &mut mpsc::UnboundedReceiver<String>,
) -> Result<StopReason, Error> {
    refusals::limit_reached(cx, session)?;
    let Some(words) = steered_on(fake, session, steered).await else {
        return Ok(StopReason::Cancelled);
    };
    let reply = format!("Steered: {words}.");
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn how_many_turns(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let running = fake.running.lock().unwrap().len();
    let closed = fake.closed.load(Ordering::Relaxed);
    let reply = format!("Turns running {running}, sessions closed {closed}");
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn which_effort(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let setup = fake.setup(session);
    let reply = format!("Effort {}, fast {}", setup.effort, setup.fast);
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn which_settings(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let setup = fake.setup(session);
    let reply = format!(
        "Mode {}, model {}, brief {}",
        setup.mode, setup.model, setup.brief
    );
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn switch_yourself_later(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let (after, its, fake) = (cx.clone(), session.clone(), fake.clone());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let _ = say(&after, &its, fake.switch_itself(&its));
    });
    let reply = SessionUpdate::AgentMessageChunk(text("Soon in Auto."));
    say(cx, session, reply)?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn switch_yourself(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    say(cx, session, fake.switch_itself(session))?;
    let reply = SessionUpdate::AgentMessageChunk(text("Now in Auto."));
    say(cx, session, reply)?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn plan_done(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let left = fake.leave_plan(session);
    let planned = left.is_some();
    if let Some(update) = left {
        say(cx, session, update)?;
    }
    let reply = if planned {
        "The plan is ready."
    } else {
        "There was no plan."
    };
    say(cx, session, SessionUpdate::AgentMessageChunk(text(reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn clear_plan(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    say(cx, session, SessionUpdate::Plan(Plan::new(vec![])))?;
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("Nothing to plan.")),
    )?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn which_session(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let reply = format!("Session {} in process {}", session.0, std::process::id());
    say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
    Ok(StopReason::EndTurn)
}

pub(crate) fn which_token(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
) -> Result<StopReason, Error> {
    let token = match std::env::var("GH_TOKEN") {
        Ok(token) if token.starts_with("test-") => token,
        _ => "none of a test's".to_owned(),
    };
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text(&format!("Token {token}"))),
    )?;
    Ok(StopReason::EndTurn)
}

pub(crate) async fn choose_turn(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    words: &str,
) -> Result<StopReason, Error> {
    let shown = words.contains("shown");
    let draw = |id: &'static str, title: &str| {
        let call = ToolCall::new(id, title)
            .kind(ToolKind::Execute)
            .status(ToolCallStatus::Completed);
        say(cx, session, SessionUpdate::ToolCall(call))
    };
    if shown {
        draw("draw-1", "Draw the mock")?;
        draw("draw-2", "Take its picture")?;
        let mock = fake.setup(session).folder.join("mock.png");
        let words = format!("Two colours:\n\n![the mock]({})", mock.display());
        let chunk = text(&words).message_id(MessageId::new("shown"));
        say(cx, session, SessionUpdate::AgentMessageChunk(chunk))?;
    }
    let reply = if fake.forms.load(Ordering::Relaxed) {
        choose(
            cx,
            session,
            words.contains("quickly"),
            words.contains("drinks"),
            words.contains("marked"),
            words.contains("previews"),
            &fake.setup(session).folder,
        )
        .await?
    } else {
        "I cannot ask you here.".to_owned()
    };
    let mut chunk = text(&reply);
    if shown {
        draw("draw-3", "Paint it")?;
        chunk = chunk.message_id(MessageId::new("chose"));
    }
    say(cx, session, SessionUpdate::AgentMessageChunk(chunk))?;
    Ok(StopReason::EndTurn)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn choose_form(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    asks: String,
    sea: String,
    red: String,
    quickly: bool,
    drinks: bool,
    previews: bool,
) -> Result<String, Error> {
    // `previews`, each colour says what it looks like, as Claude Code's
    // adapter carries an option's `preview`: Red a picture, `red.png` of
    // the session's folder, Blue a table and code.
    let preview = |words: String| {
        let meta = json!({ "_claude/askUserQuestionOption": { "preview": words } });
        previews.then(|| meta.as_object().cloned()).flatten()
    };
    let blue = "| Part | Colour |\n|---|---|\n| Sea | blue |\n\n```css\n--sea: blue;\n```";
    // Several are asked each in its own field, as Claude Code's adapter does.
    let (asks, own) = match drinks {
        true => (
            "Please answer the following questions.".to_owned(),
            Some(asks),
        ),
        false => (asks, None),
    };
    let mut colour = StringPropertySchema::new().title("Colour").one_of(vec![
        EnumOption::new("Red", "Red").meta(preview(red)),
        EnumOption::new("Blue", "Blue")
            .description(sea)
            .meta(preview(blue.to_owned())),
    ]);
    if let Some(own) = own {
        colour = colour.description(own);
    }
    let other = StringPropertySchema::new().title("Other");
    let mut schema = ElicitationSchema::new()
        .property("question_0", colour, drinks)
        .property("question_0_custom", other.clone(), false);
    if drinks {
        let drink = MultiSelectPropertySchema::titled(vec![
            EnumOption::new("Tea", "Tea"),
            EnumOption::new("Coffee", "Coffee"),
        ])
        .title("Drinks")
        .description("What to drink?");
        schema =
            schema
                .property("question_1", drink, false)
                .property("question_1_custom", other, false);
    }
    let scope = ElicitationSessionScope::new(session.clone()).tool_call_id("ask-1");
    let form = ElicitationFormMode::new(scope, schema);
    let request = CreateElicitationRequest::new(form, asks);
    let asked = cx.send_request(request);
    if quickly {
        let give_up = asked.cancellation_handle();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = give_up.cancel();
        });
    }
    let answer = asked.block_task().await?;
    Ok(match answer.action {
        ElicitationAction::Accept(accepted) => {
            let content = accepted.content.unwrap_or_default();
            let said = |key: &str| match content.get(key) {
                Some(ElicitationContentValue::String(s)) if !s.is_empty() => Some(s.clone()),
                _ => None,
            };
            let colour = match said("question_0_custom").or_else(|| said("question_0")) {
                Some(colour) => format!("You chose {colour}."),
                None => "You chose nothing.".to_owned(),
            };
            let mut drunk = match content.get("question_1") {
                Some(ElicitationContentValue::StringArray(picks)) => picks.clone(),
                _ => Vec::new(),
            };
            drunk.extend(said("question_1_custom"));
            if drunk.is_empty() {
                colour
            } else {
                format!("{colour} To drink: {}.", drunk.join(", "))
            }
        }
        ElicitationAction::Decline => "You skipped the question.".to_owned(),
        _ => "The question was cancelled.".to_owned(),
    })
}
