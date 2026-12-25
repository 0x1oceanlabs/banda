//! The fence a Project handed on is behind in its store: every module's
//! write is refused, the kernel's goes on, and the outbox takes no effect
//! to run ([`crate::handed`]).

use super::{Changed, KERNEL, Store, Tx, publish, transact};
use crate::Error;
use crate::handed::{Handed, fence_of, fenced};
use rusqlite::Connection;

/// Refuses `module`'s write where `fence` is up; the kernel's passes.
pub(super) fn holds(module: &str, fence: &Option<Handed>) -> Result<bool, Error> {
    match fence {
        Some(handed) if module != KERNEL => Err(fenced(handed).into()),
        _ => Ok(true),
    }
}

impl Store {
    /// Runs `change` as `module`, as [`Store::write`] says, where `go` lets
    /// it by the fence as it stands, and then sets the fence where `sets`
    /// reads one in its answer: in one turn of the writer, so no write
    /// slips between. Answers none where `go` passed it over. It answers
    /// once each gate the change closed was read since ([`crate::gates`]).
    pub(super) async fn fenced<T: Send + 'static>(
        &self,
        module: &'static str,
        go: fn(&str, &Option<Handed>) -> Result<bool, Error>,
        change: impl FnOnce(&mut Tx<'_>) -> Result<T, Error> + Send + 'static,
        sets: fn(&T) -> Option<Option<Handed>>,
    ) -> Result<Option<T>, Error> {
        let (published, outbox) = (self.published.clone(), self.outbox.clone());
        let (authorizer, fence) = (self.writer_authorizer.clone(), self.fence.clone());
        // Read here, in the task that asks: the writer's thread is none.
        let source = crate::events::current();
        let gates = self.gates.clone();
        let wrote = self.on_writer(move |sql| {
            if !go(module, &fence.lock().unwrap())? {
                return Ok(None);
            }
            let Changed {
                value,
                emitted,
                enqueued,
                shut,
            } = transact(sql, &authorizer, module, source, &gates, change)?;
            if let Some(set) = sets(&value) {
                *fence.lock().unwrap() = set;
                // What waited behind it may run again.
                outbox.notify_one();
            }
            publish(&published, &outbox, emitted, enqueued);
            Ok(Some((value, shut)))
        });
        let Some((value, shut)) = wrote.await? else {
            return Ok(None);
        };
        for gate in shut {
            gate.read().await;
        }
        Ok(Some(value))
    }

    /// Fences the store as its log says, once the Project's modules picked
    /// up their work as it opened.
    pub(crate) async fn fence_as_logged(&self) -> Result<(), Error> {
        let fence = self.fence.clone();
        let logged = move |sql: &mut Connection| {
            *fence.lock().unwrap() = fence_of(sql)?;
            Ok(())
        };
        self.on_writer(logged).await
    }

    /// Whether the Project was handed on to another machine.
    pub(crate) fn handed_on(&self) -> bool {
        self.fence.lock().unwrap().is_some()
    }

    /// Writes `change` as the kernel where no fence is up; where one is,
    /// nothing, and answers none: what the outbox takes to run.
    pub(crate) async fn unless_fenced<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut Tx<'_>) -> Result<T, Error> + Send + 'static,
    ) -> Result<Option<T>, Error> {
        let open = |_: &str, fence: &Option<Handed>| Ok(fence.is_none());
        self.fenced(KERNEL, open, change, |_| None).await
    }

    /// Writes `change` as the kernel, and sets the fence to what it
    /// answers.
    pub(crate) async fn hand(
        &self,
        change: impl FnOnce(&mut Tx<'_>) -> Result<Option<Handed>, Error> + Send + 'static,
    ) -> Result<Option<Handed>, Error> {
        let sets = |handed: &Option<Handed>| Some(handed.clone());
        let handed = self.fenced(KERNEL, |_, _| Ok(true), change, sets).await?;
        Ok(handed.flatten())
    }
}
