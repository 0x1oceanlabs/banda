//! The port a Project's file moves to another machine by.

use crate::Refusal;
use futures::future::BoxFuture;
use serde_json::Value;
use std::path::Path;

/// What carries a Project's move to another machine of the Person's
/// network and asks it there (ADR 0184, decision 7; #3064): the engine
/// gives it, on the one road it reaches other machines by. The kernel
/// names no road: `door` is the engine's own word for the machine, as
/// `projects.move_to` was given it, passed through.
#[async_trait::async_trait]
pub trait Mover: Send + Sync + 'static {
    /// Waits until the machine `door` names leaves the network, and says so:
    /// at once for one it removed before, never for one from outside as this
    /// is called.
    fn until_left(&self, door: &Value) -> BoxFuture<'static, Refusal>;

    /// Carries the file `file` to the machine `door` names as the move
    /// `id`, in pieces through its `projects.take_piece`, then lands it
    /// there by `projects.arrive`, asked `arrive` but for its `asks`: the method
    /// and the params that machine is asked by, where it refuses, whether it
    /// landed all the same. Answers once it landed, with whether that
    /// machine says it is trusted there; refused in words where it did not,
    /// or where that is not known, with whether it may be there: not where
    /// `projects.arrive` was never asked, nor where `asks` is answered false.
    /// Once `left` ends ([`Mover::until_left`]), nothing more is sent but what
    /// is on its way, and it is not asked to land it: refused with what `left`
    /// says. Where it was asked, `left` ends nothing.
    async fn carry(
        &self,
        door: &Value,
        id: &str,
        file: &Path,
        arrive: Value,
        left: BoxFuture<'static, Refusal>,
    ) -> Result<bool, (Refusal, bool)>;

    /// Asks the machine `door` names `method` with `params`: a move asks
    /// whether it landed (`projects.landed`).
    async fn ask(&self, door: &Value, method: &str, params: Value) -> Result<Value, Refusal>;
}
