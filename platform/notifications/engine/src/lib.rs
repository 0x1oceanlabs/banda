//! The notifications module's engine part: whom this machine tells that a
//! Task calls them, and on which of their devices (ADR 0196, decisions 2
//! and 5 to 7; ADR 0124, decision 10). While a Person looks at Banda on
//! some device of theirs, that device's window tells them, as ever; while
//! they look at none, the machine pushes to each of their devices that
//! takes pushes. Where another Person looks, and another's Quiet, holds
//! none of it.
//!
//! Who calls a Person, how, and what a tap on the call opens are said by
//! whoever reads their Tasks for them ([`start`]), in the agents module's
//! words: this part names no App. The network module keeps the facts of
//! each Person's devices ([`Paired`]) and sends the pushes.
//!
//! A Task calls as it begins to ask, fails, or is done: one that called so
//! before the machine started, or before its Person looked away, is told
//! of no more. While their Quiet holds (ADR 0181) nothing is pushed, and a
//! call made in it is not told as Quiet ends.

mod tell;
mod windows;

use banda_kernel::{
    Call, DeviceId, Kind, Module, Nothing, PersonId, Refusal, Right, Scope, Stream, now_ms,
};
use banda_network::Paired;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

pub use tell::{Called, Chime, Read, Said, Standing, Tell, Teller, start};
pub use windows::Windows;

/// The notifications' engine part, over the network's devices.
pub struct Notifications {
    paired: Paired,
    windows: Windows,
}

impl Notifications {
    /// Over `windows`, those [`start`] tells.
    pub fn new(paired: Paired, windows: Windows) -> Self {
        Self { paired, windows }
    }

    async fn pushes(&self, call: Call, _: Nothing) -> Result<Pushes, Refusal> {
        let person = call.own(Right::Read).await?;
        Ok(Pushes::now(&self.paired, person))
    }

    async fn tells(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        let device = call.device().ok_or_else(|| {
            Refusal::invalid("Only a device's window is told: a program on the machine is none.")
        })?;
        Ok(self.windows.hear(call.own(Right::Read).await?, device))
    }
}

/// Where a Task that begins to call a Person is pushed to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "notifications/")]
pub struct Pushes {
    /// Their devices that take pushes from this machine.
    pub devices: Vec<DeviceId>,
    /// Why none is pushed to now; none while each of them is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub held: Option<Held>,
}

/// What holds a Person's pushes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "notifications/")]
pub enum Held {
    /// They look at Banda on one of their devices, whose window tells
    /// them.
    Looking,
    /// Their Quiet holds, where nothing tells them (ADR 0181).
    Quiet,
}

impl Pushes {
    /// Where a call of `person`'s goes now: the one place that says
    /// it, for what pushes and for who asks.
    fn now(paired: &Paired, person: PersonId) -> Pushes {
        Pushes {
            devices: paired.pushed().remove(&person).unwrap_or_default(),
            held: held(paired.looking(person), paired.quiet_holds(person, now_ms())),
        }
    }
}

/// Whether the windows of `device` tell `person` of a call now: those of
/// one they look at, or each while they look at none; none in their Quiet.
fn tells_on(paired: &Paired, person: PersonId, device: DeviceId) -> bool {
    !paired.quiet_holds(person, now_ms())
        && (paired.looks_at(person, device) || !paired.looking(person))
}

/// What holds the pushes of a Person who looks at Banda on some device of
/// theirs (`looking`), or whose Quiet holds (`quiet`).
fn held(looking: bool, quiet: bool) -> Option<Held> {
    match (looking, quiet) {
        (true, _) => Some(Held::Looking),
        (false, true) => Some(Held::Quiet),
        (false, false) => None,
    }
}

banda_kernel::methods! {
    Notifications(Call) as "NotificationsMethods" in "notifications/" {
        /// Where this machine pushes a Task that begins to call you, now:
        /// your devices that take its pushes, and what holds them, as you
        /// look at Banda on one of yours or your Quiet holds. Each Person
        /// is told of their own alone.
        call pushes(Nothing) -> Pushes, Read;
        /// Your Tasks that begin to call you, for this device's window to
        /// tell you of, as they do: none while your Quiet holds, or while
        /// you look at Banda on another device and not at this one. First
        /// it says which call you already.
        stream tells(Nothing) -> Said, Read;
    }
}

#[async_trait::async_trait]
impl Module for Notifications {
    fn name(&self) -> &'static str {
        "notifications"
    }

    /// The machine's, as the devices are.
    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_pushed_only_while_the_person_looks_nowhere_and_is_not_in_quiet() {
        assert_eq!(held(false, false), None);
        assert_eq!(
            held(true, false),
            Some(Held::Looking),
            "a window tells them"
        );
        assert_eq!(held(false, true), Some(Held::Quiet), "Quiet holds it");
        assert!(held(true, true).is_some());
    }
}
