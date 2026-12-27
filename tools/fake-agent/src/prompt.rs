//! Reading the Person's words out of a Harness prompt (ADR 0122, ADR 0209).

use super::ContentBlock;

pub(super) fn words_of(prompt: &[ContentBlock]) -> String {
    prompt
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The Person's message in `said`, a prompt's words, past the notices
/// Banda puts before it (the agents engine's `notices::before`), and what
/// a Task still owes after a summary or a session lost (its
/// `divider::Forgot`).
pub(super) fn asked(said: &str) -> &str {
    // In the order the engine puts them: notices first.
    const BEFORE: [&str; 3] = [
        "Since your last turn, Banda told your Person this",
        "Your conversation was summarised.",
        "Your session started afresh:",
    ];
    BEFORE
        .iter()
        .fold(said, |said, before| match said.strip_prefix(before) {
            Some(line) => line.split_once("\n\n").map_or(said, |(_, asked)| asked),
            None => said,
        })
}

/// The prompt past Banda's lines of the machine its Person writes from
/// (ADR 0122), of a side chat (ADR 0209) and of silence (#5390), which it
/// reads and does not say back: "what did you read" shows them.
pub(super) fn past_context(said: &str) -> &str {
    // A word in quoted history, such as "wait", is not the request.
    let said = if said.starts_with("[Banda: these are earlier entries for a side chat.")
        || said.starts_with("[Banda: this Task ran on ")
    {
        let end = if said.contains("]\n\n<missed>\n") {
            "</missed>\n\n"
        } else {
            "</history>\n\n"
        };
        said.rsplit_once(end).map_or(said, |(_, rest)| rest)
    } else {
        said
    };
    let lines = [
        "Your Person writes this from",
        "This is a side chat of your Task",
    ];
    // The word it is offered to say nothing by (the agents engine's
    // `rules::message::silence`), it takes where it is told `say nothing`; and what takes that back.
    let said = [
        "\n\nWhere this leaves nothing",
        "\n\nYour Person wrote this just now",
    ]
    .iter()
    .fold(said, |said, last| said.split(last).next().unwrap_or(said));
    lines
        .iter()
        .fold(said, |said, line| match said.starts_with(line) {
            true => said.split_once("\n\n").map_or(said, |(_, rest)| rest),
            false => said,
        })
}
