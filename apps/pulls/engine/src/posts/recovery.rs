//! A post the engine stopped during (#4397). Read the request back from
//! the log for its author and Question. Never issue a GitHub request here.

use super::{POSTS, Posting, move_slot, save};
use crate::fact::{AnswerUnposted, Fact};
use banda_kernel::{Error, Event, EventFilter, Listener, ModuleProject, Participant, Refusal};
use rusqlite::OptionalExtension;
use std::collections::BTreeMap;

pub(super) enum Recovery {
    Ready,
    Interrupted(i64),
    Older { through: i64 },
}

/// Take the upper bound *before* starting the listener. A request that
/// arrives during the scan is live, not late or already acknowledged.
pub(super) async fn read(project: &ModuleProject) -> Result<Recovery, Error> {
    let (through, slot) = project
        .view(|sql| {
            let row = sql.query_row("SELECT sending FROM pulls_posts", [], |row| {
                row.get::<_, Option<i64>>(0)
            });
            Ok(row.optional()?)
        })
        .await?;
    Ok(match slot {
        Some(None) => Recovery::Ready,
        Some(Some(seq)) => Recovery::Interrupted(seq),
        None => Recovery::Older { through },
    })
}

impl Recovery {
    /// Before the listener starts sending, settle any post whose result did
    /// not commit. The warning and clearing the slot commit together too.
    pub(super) async fn settle(self, heard: &Listener) -> Result<(), Error> {
        let project = heard.project().ok_or(Error::Closed)?;
        let interrupted = match self {
            Self::Ready => return Ok(()),
            Self::Interrupted(seq) => {
                let event = project
                    .events_after(seq - 1, project.hears(POSTS)?, 1)
                    .await?
                    .pop()
                    .filter(|event| event.seq == seq && Posting::of(event).is_some())
                    .ok_or_else(|| {
                        Refusal::not_found("The interrupted post is missing from the log.")
                    })?;
                vec![event]
            }
            Self::Older { through } => older(&project, heard, through).await?,
        };
        save(project, move |tx| {
            for event in &interrupted {
                if let Some(post) = Posting::of(event) {
                    let fact = Fact::AnswerUnposted(AnswerUnposted {
                        item: post.item,
                        attempt: post.attempt,
                        why: "Banda stopped before it could confirm the comment.".to_owned(),
                        uncertain: Some(true),
                    });
                    fact.emit(tx, event.subject.as_deref(), event.author)?;
                }
            }
            if let Self::Interrupted(seq) = self {
                move_slot(tx, Some(seq), None)?;
            } else {
                tx.sql()
                    .execute("INSERT INTO pulls_posts (slot) VALUES (1)", [])?;
            }
            Ok(())
        })
        .await
        .map(drop)
    }
}

/// Once per older Project. The previous listener acked before sending,
/// without keeping a slot. Of its requests without a result, leave those
/// still queued to the listener. Only the last request of a Question
/// can still be waiting on its card.
async fn older(
    project: &ModuleProject,
    heard: &Listener,
    through: i64,
) -> Result<Vec<Event>, Error> {
    let requests = project.hears(POSTS)?;
    let filter = EventFilter {
        kinds: Some(vec![
            "question.posting".into(),
            "answer.posted".into(),
            "answer.unposted".into(),
        ]),
        ..EventFilter::default()
    };
    let mut pending = BTreeMap::new();
    let mut after = 0;
    'pages: while after < through {
        let page = project.events_after(after, filter.clone(), 256).await?;
        if page.is_empty() {
            break;
        }
        for event in page {
            if event.seq > through {
                break 'pages;
            }
            after = event.seq;
            let Participant::Person(_) = event.author else {
                continue;
            };
            let Some(item) = event.payload["item"].as_str() else {
                continue;
            };
            match event.kind.as_str() {
                "question.posting" if requests.matches(&event) => {
                    if heard.late(&event) || event.payload["attempt"].is_string() {
                        pending.remove(item);
                    } else {
                        pending.insert(item.to_owned(), event);
                    }
                }
                "answer.posted" | "answer.unposted" if event.module == "pulls" => {
                    pending.remove(item);
                }
                _ => {}
            }
        }
    }
    Ok(pending.into_values().collect())
}
