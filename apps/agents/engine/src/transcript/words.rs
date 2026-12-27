//! The Agent's words as they come, its replies and thoughts: gathered a
//! moment and written in pieces, each reply its own item, and one that is
//! the word for silence (`rules::message::silence`) never written.

use super::{GATHER, Holder, Piece, Text, Transcript};
use crate::model::{Item, ItemId};
use crate::rules::message::silence;
use crate::{emit, plain, store};
use banda_kernel::{Error, Participant, Tx};
use tokio::time::Instant;

/// Writes the reply of `turn`, which ends with the word for silence and may
/// not be silent, as someone waits for its words: what the word means.
pub(crate) fn in_words(tx: &mut Tx<'_>, turn: &store::Turn) -> Result<(), Error> {
    let (id, agent) = (ItemId::new(), Participant::Agent(turn.agent));
    let text = silence::IN_WORDS.to_owned();
    let item = Item {
        id,
        turn: Some(turn.id),
        author: agent,
        at: tx.now(),
        body: Text::Reply.body(text.clone()),
    };
    // The ID its Harness gave the word, which the entry before it keeps.
    let named = store::last_named_reply(tx.sql(), turn.thread, turn.id)?;
    store::put(tx.sql(), turn.thread, &item, named.as_deref(), None)?;
    let grew = Text::Reply.grew(id, turn.id, text, None);
    emit(tx, agent, turn.thread, &grew)
}

impl Transcript {
    /// Whether the last it said was the one word for silence, which was not
    /// written. Whether the turn is silent is its end's word
    /// (`crate::writer`), which says it [`in_words`] where it is not.
    pub fn ends_silent(&self) -> bool {
        self.pieces.silent()
    }

    pub(super) async fn gather(&mut self, kind: Text, text: &str) -> Result<(), String> {
        if let Some(ended) = self.pieces.add(kind, text, ItemId::new()) {
            self.write(ended).await?;
        }
        if self.due.is_none() {
            self.due = Some(Instant::now() + GATHER);
        }
        Ok(())
    }

    /// Writes what has gathered.
    pub async fn write_gathered(&mut self) -> Result<(), String> {
        self.due = None;
        if let Some(piece) = self.pieces.take() {
            self.write(piece).await?;
        }
        self.write_output().await
    }

    /// Writes what is gathered and ends the open item.
    pub async fn close(&mut self) -> Result<(), String> {
        self.due = None;
        self.end_text().await?;
        self.write_output().await
    }

    /// A message a Person sent into the turn ends what the Agent said
    /// before it, for a Harness that does not name its messages. What it says
    /// next may still be the word for silence, of the news it was told.
    pub(super) async fn after_steer(&mut self, holder: Holder<'_>) -> Result<(), String> {
        if !holder.take_steered() {
            return Ok(());
        }
        self.end_text().await?;
        // A silence before the message is no answer to it.
        self.pieces.steered();
        Ok(())
    }

    /// A message the Harness names anew ends the one it said before.
    pub(super) async fn next_message(&mut self, message: Option<String>) -> Result<(), String> {
        if message.is_none() {
            return Ok(());
        }
        if self.message.is_some() && message != self.message {
            self.end_text().await?;
        }
        self.message = message;
        Ok(())
    }

    /// Ends the open message or thought: what the Agent says next starts a
    /// new one.
    pub(super) async fn end_text(&mut self) -> Result<(), String> {
        match self.pieces.close() {
            Some(piece) => self.write(piece).await,
            None => Ok(()),
        }
    }

    /// Writes a piece of a reply or a thought; a reply keeps the ID the
    /// Harness gave its message, which a fork goes to (ADR 0027). Of one that
    /// was silence only that ID is kept.
    pub(super) async fn write(&self, Piece { item, kind, text }: Piece) -> Result<(), String> {
        if text.is_empty() {
            let (turn, named) = (self.turn, self.message.clone());
            let kept = (self.project).write(move |tx| store::name_last(tx.sql(), turn, named));
            return kept.await.map_err(plain);
        }
        let grew = kind.grew(item, self.turn, text.clone(), self.sub);
        let named = match kind {
            Text::Reply => self.message.clone(),
            Text::Thought => None,
        };
        self.put(item, kind.body(text), grew, named).await
    }
}
