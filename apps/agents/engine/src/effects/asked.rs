//! What a prompt waits for before the Harness gets it: the Questions of the
//! turn it goes into, which it would leave unanswered.

use crate::live::Live;
use crate::model::{Body, Item, QuestionState, TurnId};
use crate::store;
use banda_kernel::{Error, ModuleProject};

/// Waits while the Agent asks a Person in a turn of its own in the Thread
/// of `turn`: the Harness takes a prompt into what it does, and the
/// Question would go unanswered.
pub(super) async fn after_questions(
    live: &Live,
    project: &ModuleProject,
    turn: TurnId,
) -> Result<(), Error> {
    let own = project
        .read(move |sql| {
            let Some(turn) = store::turn(sql, turn)? else {
                return Ok(None);
            };
            let Some(running) = store::running(sql, turn.thread)? else {
                return Ok(None);
            };
            Ok(running.opener.by_itself().then_some(running.id))
        })
        .await?;
    if let Some(own) = own {
        live.answered(own).await;
    }
    Ok(())
}

/// Waits until the answers its Person gave `turn`'s Questions are handed
/// over, so the no a message says goes before the message (#4071): a
/// prompt the Harness takes first leaves the Question unanswered. A
/// Question with no answer holds nothing.
pub(super) async fn after_answers(
    live: &Live,
    project: &ModuleProject,
    turn: TurnId,
) -> Result<(), Error> {
    let asked = live.questions_of(turn);
    if asked.is_empty() {
        return Ok(());
    }
    let answered = project
        .read(move |sql| {
            let mut answered = Vec::new();
            for item in asked {
                if let Some((_, Item { body, .. })) = store::item(sql, item)?
                    && let Body::Question {
                        state: QuestionState::Answered,
                        ..
                    } = body
                {
                    answered.push(item);
                }
            }
            Ok(answered)
        })
        .await?;
    live.handed(&answered).await;
    Ok(())
}
