//! `choose …`: the Agent asks with a form, as Claude Code's adapter does:
//! one question in the form's title, or several, each in its own field.

use crate::PIXEL;
use agent_client_protocol::schema::v1::{
    CreateElicitationRequest, ElicitationAction, ElicitationContentValue, ElicitationFormMode,
    ElicitationSchema, ElicitationSessionScope, EnumOption, MultiSelectPropertySchema, SessionId,
    StringPropertySchema,
};
use agent_client_protocol::{Client, ConnectionTo, Error};
use serde_json::json;
use std::time::Duration;

/// Asks a colour as Claude Code asks its questions: the choice, and an
/// "Other" answer beside it. Asked with `drinks`, the colour must be
/// answered. What to reply.
pub(crate) async fn a_colour(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    quickly: bool,
    drinks: bool,
    marked: bool,
    previews: bool,
    folder: &std::path::Path,
) -> Result<String, Error> {
    let (asks, sea) = match marked {
        true => {
            // The file its choice names is there, so its path is a link.
            let sea = folder.join("sea.css");
            let _ = std::fs::write(&sea, ":root { --sea: #2a6; }\n");
            (
                format!(
                    "Which colour?\n\n![the mock]({})",
                    folder.join("mock.png").display()
                ),
                format!("Like the sea: `--sea` in {}", sea.display()),
            )
        }
        false => ("Which colour?".to_owned(), "Like the sea".to_owned()),
    };
    // `previews`, each colour says what it looks like, as Claude Code's
    // adapter carries an option's `preview`: Red a picture, `red.png` of
    // the session's folder, Blue a table and code.
    let preview = |words: String| {
        let meta = json!({ "_claude/askUserQuestionOption": { "preview": words } });
        previews.then(|| meta.as_object().cloned()).flatten()
    };
    let red = folder.join("red.png");
    if previews
        && !red.exists()
        && let Ok(pixel) = {
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD.decode(PIXEL)
        }
    {
        let _ = std::fs::write(&red, pixel);
    }
    let red = format!("![Red]({})", red.display());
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
