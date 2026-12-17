//! A long turn of work, as the window's bench draws it (`toil`).

use super::*;

/// `toil`: `count` tool calls, each started and then ended with what it
/// read, a thought before every fifth and a paragraph of markdown after
/// every eighth, then the reply; `paced`, 50 milliseconds apart, the
/// reply in pieces (see the top).
pub(super) async fn toil(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    count: usize,
    paced: bool,
) -> Result<StopReason, Error> {
    const KINDS: [ToolKind; 4] = [
        ToolKind::Read,
        ToolKind::Search,
        ToolKind::Execute,
        ToolKind::Edit,
    ];
    let folder = fake.setup(session).folder;
    // The calls of a session's every turn have IDs of their own.
    let turn = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let pause = async || {
        if paced {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    for at in 0..count {
        if fake.cancelled(session) {
            return Ok(StopReason::Cancelled);
        }
        if at % 5 == 0 {
            let thought = format!("Thinking: what call {at} of {count} should read. ");
            say(
                cx,
                session,
                SessionUpdate::AgentThoughtChunk(text(&thought)),
            )?;
            pause().await;
        }
        let id = format!("toil-{turn}-{at}");
        let kind = KINDS[at % KINDS.len()];
        let call = call_of(id.clone(), kind, &format!("src/part-{at}.rs"), &folder)
            .kind(kind)
            .status(ToolCallStatus::InProgress);
        say(cx, session, SessionUpdate::ToolCall(call))?;
        pause().await;
        let read: String = (0..12)
            .map(|line| format!("{line:>3}  let part_{at}_{line} = read(\"part-{at}.rs\")?;\n"))
            .collect();
        let said = ContentBlock::Text(TextContent::new(read));
        let done = ToolCallUpdateFields::new()
            .status(ToolCallStatus::Completed)
            .content(vec![ToolCallContent::Content(Content::new(said))]);
        say(
            cx,
            session,
            SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(id, done)),
        )?;
        pause().await;
        if at % 8 == 7 {
            let between = format!(
                "Call {at} is done: **part-{at}.rs** reads as it should, and `part_{at}` is kept.\n\n"
            );
            say(
                cx,
                session,
                SessionUpdate::AgentMessageChunk(text(&between)),
            )?;
            pause().await;
        }
    }
    let reply = format!(
        "## Done\n\nThe work of {count} calls is done.\n\n| Part | State |\n|---|---|\n| read | done |\n| written | done |\n\n```rs\nfn part() -> usize {{\n    {count}\n}}\n```\n\n- one\n- two\n- three\n"
    );
    if !paced {
        say(cx, session, SessionUpdate::AgentMessageChunk(text(&reply)))?;
        return Ok(StopReason::EndTurn);
    }
    for piece in reply.split_inclusive(' ') {
        if fake.cancelled(session) {
            return Ok(StopReason::Cancelled);
        }
        say(cx, session, SessionUpdate::AgentMessageChunk(text(piece)))?;
        pause().await;
    }
    Ok(StopReason::EndTurn)
}
