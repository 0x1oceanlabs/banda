//! Carries the Person's Quiet to the machines of a team where they are a
//! member (ADR 0181, decision 5; #2867). One bell: the window sets Quiet
//! on its own engine alone, and this engine comes to each team machine's
//! door as the device the window is there, by its key, and sets it there
//! with the `at` it was set at. The team machine takes it only if newer
//! than the one it holds, so a Quiet turned off at its door since stays.
//!
//! The machines are those the window dialled, or reached at their door on
//! the tailnet (`network.team_door`), in this run
//! ([`Paired::team_doors`]): it comes to the tailnet door first, then
//! through the relay line. One it has not reached since the engine
//! started gets nothing until it does. A machine that refuses (an older
//! Banda, or the Person is no member there now) is not asked again for
//! that Quiet; one that did not answer is asked once more each time a
//! connection to it is made again. Nothing is read back: a Quiet set at a
//! team machine's door is not learned here. Machines of this machine's
//! own network are not carried to, as its log carries the Quiet there.
//!
//! What it carries follows the Person's Quiet as this machine holds it,
//! which their Agent sets only as they could, where they trust its
//! Project (ADR 0162): it carries nothing the Person could not set
//! themselves. The engine says the door's hello ([`TeamDoors`]), as this
//! crate speaks no client.

use crate::dialled::TeamDoor;
use crate::going::{Gone, Road, Ways, door_pipe, first_road};
use crate::quiet::ends;
use crate::{Carried, Carry, Paired, Quiet, Quieted, Signer};
use async_trait::async_trait;
use banda_kernel::devices::Pipe;
use banda_kernel::{Code, Refusal, now_ms};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

/// How long one carry has, from the pipe to the team machine's answer.
const WITHIN: Duration = Duration::from_secs(30);

/// The doors of other machines, which the engine says hello at: the one
/// hello this crate is lent, as it speaks no client.
#[async_trait]
pub trait TeamDoors: Send + Sync {
    /// A pipe to the door on the tailnet at `door`'s address, by TLS;
    /// none where it does not take a connection.
    async fn tailnet(&self, door: &str) -> Option<Box<dyn Pipe>>;

    /// The door of the machine of `host_key`, over `pipe`, after it said
    /// welcome to the hello of `device`, signed by `sign` with the app's
    /// origin, as the window's page says it: or the door's own refusal,
    /// said after it proved `host_key`; or none where no such answer
    /// came, as from a door that did not prove that key.
    async fn hello(
        &self,
        host_key: &str,
        device: banda_kernel::DeviceId,
        pipe: Box<dyn Pipe>,
        sign: Signer,
    ) -> Result<Box<dyn Welcomed>, Option<Refusal>>;
}

/// A door that said welcome: what its methods answer there.
#[async_trait]
pub trait Welcomed: Send {
    /// What `method` answers there, or its refusal, or none where it did
    /// not answer.
    async fn ask(&mut self, method: &str, params: Value) -> Result<Value, Option<Refusal>>;
}

/// Carries the Person's Quiet to the team machines, for the engine's run.
pub(crate) fn keep(paired: Paired, doors: Arc<dyn TeamDoors>) {
    tokio::spawn(follow(paired, doors));
}

/// Each team machine's word on the Quiet carried now, and how many
/// connections to it had been made by then.
type Words = HashMap<String, (Carry, u64)>;

async fn follow(paired: Paired, doors: Arc<dyn TeamDoors>) {
    let (mut quieted, mut teams) = (paired.quieted(), paired.0.dialler.team_doors());
    let (mut at, mut words) = (None, Words::new());
    loop {
        let quiet = quieted.borrow_and_update().quiet;
        let now = theirs(&paired, &teams.borrow_and_update());
        if let Some(quiet) = quiet {
            if at != Some(quiet.at) {
                at = Some(quiet.at);
                words.clear();
            }
            if carry_due(&paired, &*doors, &teams, quiet, &now, &mut words).await {
                paired.carried(quiet.at, carried(&now, &words));
            }
        }
        tokio::select! {
            changed = quieted.changed() => if changed.is_err() { return },
            changed = teams.changed() => if changed.is_err() { return },
        }
    }
}

/// Carries `quiet` to each of `now` that has no word on it yet, or did
/// not answer and was reached again since, all at once: whether any was.
async fn carry_due(
    paired: &Paired,
    doors: &dyn TeamDoors,
    teams: &watch::Receiver<Vec<TeamDoor>>,
    quiet: Quiet,
    now: &[TeamDoor],
    words: &mut Words,
) -> bool {
    let due: Vec<&TeamDoor> = now.iter().filter(|door| due(words, door)).collect();
    let carries = due.iter().map(|door| async move {
        let carrying = tokio::time::timeout(WITHIN, to(paired, doors, door, quiet));
        carrying.await.unwrap_or(Carry::Missed)
    });
    let carried = futures::future::join_all(carries).await;
    for (door, carry) in due.iter().zip(carried) {
        tracing::info!(machine = %door.name, ?carry, "the Person's Quiet was carried to a team's machine");
        // The connection this carry made counts as seen: only one made
        // after it asks again.
        let seen = (teams.borrow().iter())
            .find(|then| then.host_key == door.host_key)
            .map_or(door.reached, |then| then.reached);
        words.insert(door.host_key.clone(), (carry, seen));
    }
    !due.is_empty()
}

/// The team machines to carry to: those of this machine's own network
/// too are not, as its log carries the Quiet there, so a machine both is
/// reached by one road alone (#2867). One record each, by host key.
fn theirs(paired: &Paired, teams: &[TeamDoor]) -> Vec<TeamDoor> {
    (teams.iter())
        .filter(|door| !paired.is_other(&door.host_key))
        .cloned()
        .collect()
}

/// Whether `door` is to be carried to: it has no word on the Quiet yet,
/// or did not answer and was reached again since. One that took it or
/// refused it is not asked again.
fn due(words: &Words, door: &TeamDoor) -> bool {
    match words.get(&door.host_key) {
        None => true,
        Some((Carry::Missed, seen)) => door.reached > *seen,
        Some(_) => false,
    }
}

/// Sets `quiet` at `door`'s machine, as the device the window is there,
/// by the one go to a machine ([`first_road`]): at its door on the
/// tailnet where main is live there now, then through the relay line the
/// window dialled.
async fn to(paired: &Paired, doors: &dyn TeamDoors, door: &TeamDoor, quiet: Quiet) -> Carry {
    let params = json!({ "until": quiet.until, "at": quiet.at });
    let roads: Vec<(Road, &str)> = (door.door.as_deref().map(|at| (Road::Door, at)))
        .into_iter()
        .chain([(Road::Relay, "the relay the window dialled")])
        .collect();
    let mut by = Quieting {
        paired,
        doors,
        door,
        params,
    };
    let said = match first_road(&roads, &mut by).await {
        Ok((_, said)) => Ok(said),
        Err(Gone::Refused(refusal)) => Err(Some(refusal)),
        Err(Gone::Away { last, .. }) => Err(last),
    };
    match said {
        Ok(said) => taken(quiet, said),
        // What sending again changes nothing for: the door refused this
        // device, or the call.
        Err(Some(refusal)) if FINAL.contains(&refusal.code) => Carry::Refused {
            words: refusal.message,
        },
        Err(_) => Carry::Missed,
    }
}

/// A carry of the Quiet to a team machine, as the device the window is
/// there.
struct Quieting<'a> {
    paired: &'a Paired,
    doors: &'a dyn TeamDoors,
    door: &'a TeamDoor,
    params: Value,
}

#[async_trait]
impl Ways for Quieting<'_> {
    /// What the Quiet's call answers there. A call that fails after a
    /// welcome goes on to the next road, as a hello that fails does.
    type Welcome = Value;

    async fn pipe(&mut self, road: Road, by: &str) -> Result<Box<dyn Pipe>, String> {
        match road {
            Road::Door => door_pipe(self.doors, by).await,
            Road::Relay => (self.paired.0.dialler.to_team(&self.door.host_key).await)
                .ok_or_else(|| "the window reached it through no relay".to_owned()),
        }
    }

    async fn hello(&mut self, pipe: Box<dyn Pipe>) -> Result<Self::Welcome, Option<Refusal>> {
        let (dialler, door) = (&self.paired.0.dialler, self.door);
        let sign = dialler.team_signer(&door.host_key).ok_or(None)?;
        let mut there = (self.doors.hello(&door.host_key, door.device, pipe, sign)).await?;
        there.ask("network.quiet", self.params.clone()).await
    }
}

/// The refusals a carry is not sent again after, for the Quiet it
/// carried: the rest may pass later, as a disk that was full.
const FINAL: [Code; 5] = [
    Code::Invalid,
    Code::NotFound,
    Code::Forbidden,
    Code::Protocol,
    Code::Revoked,
];

/// What a team machine's answer to `quiet` carried says: it holds where
/// the Quiet it holds now ends as `quiet` does, else a later one set
/// there holds. An engine from before #2867 takes it as set now, which
/// holds too.
fn taken(quiet: Quiet, said: Value) -> Carry {
    let now = now_ms();
    let there = serde_json::from_value::<Quieted>(said)
        .ok()
        .and_then(|said| said.quiet);
    match ends(there, now) == ends(Some(quiet), now) {
        true => Carry::Holds,
        false => Carry::Later,
    }
}

/// What the window is told of `words`, in the order the machines were
/// dialled.
fn carried(now: &[TeamDoor], words: &Words) -> Vec<Carried> {
    (now.iter())
        .filter_map(|door| {
            let (carry, _) = words.get(&door.host_key)?;
            Some(Carried {
                machine: door.name.clone(),
                carry: carry.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_that_did_not_answer_is_asked_again_once_reached_and_one_that_refused_never() {
        let door = |reached| TeamDoor {
            host_key: "team".to_owned(),
            device: banda_kernel::DeviceId::new(),
            name: "team".to_owned(),
            door: None,
            reached,
        };
        let mut words = Words::new();
        assert!(due(&words, &door(0)), "no word yet");
        words.insert("team".to_owned(), (Carry::Missed, 1));
        assert!(!due(&words, &door(1)), "not reached again since");
        assert!(due(&words, &door(2)), "reached again");
        let refused = Carry::Refused {
            words: "older".to_owned(),
        };
        words.insert("team".to_owned(), (refused, 1));
        assert!(!due(&words, &door(5)), "a refusal is not asked again");
        words.insert("team".to_owned(), (Carry::Holds, 1));
        assert!(!due(&words, &door(5)));
    }

    #[test]
    fn a_carry_holds_where_the_machine_s_quiet_ends_as_it_does() {
        let ours = Quiet { until: None, at: 5 };
        let answer = |quiet: Option<Quiet>| json!({ "quiet": quiet, "here_only": false });
        assert_eq!(taken(ours, answer(Some(ours))), Carry::Holds);
        // An engine from before #2867 takes it as set now.
        let now = Quiet {
            until: None,
            at: now_ms(),
        };
        assert_eq!(taken(ours, answer(Some(now))), Carry::Holds);
        // Turned off at its door since: that holds.
        let off = Quiet {
            until: Some(0),
            at: 9,
        };
        assert_eq!(taken(ours, answer(Some(off))), Carry::Later);
        assert_eq!(taken(ours, answer(None)), Carry::Later);
    }

    /// The road the carry took: the door it asked on the tailnet, and
    /// whether it was asked there.
    #[derive(Default)]
    struct Roads(std::sync::Mutex<Vec<String>>);

    #[async_trait]
    impl TeamDoors for Roads {
        async fn tailnet(&self, door: &str) -> Option<Box<dyn Pipe>> {
            self.0.lock().unwrap().push(door.to_owned());
            Some(Box::new(tokio::io::duplex(64).0))
        }

        async fn hello(
            &self,
            _: &str,
            _: banda_kernel::DeviceId,
            _: Box<dyn Pipe>,
            sign: Signer,
        ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
            assert!(!sign(b"hello").is_empty());
            Ok(Box::new(Takes))
        }
    }

    /// A team machine's door that takes the Quiet it is set.
    struct Takes;

    #[async_trait]
    impl Welcomed for Takes {
        async fn ask(&mut self, _: &str, params: Value) -> Result<Value, Option<Refusal>> {
            let quiet = Quiet {
                until: params["until"].as_i64(),
                at: params["at"].as_i64().unwrap(),
            };
            Ok(json!({ "quiet": quiet, "here_only": false }))
        }
    }

    #[tokio::test]
    async fn a_team_s_machine_main_reached_on_the_tailnet_is_carried_to_there_with_no_relay() {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        use base64::Engine as _;
        let encoded = |bytes: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
        let host_key = encoded(iroh::SecretKey::from_bytes(&[3; 32]).public().as_bytes());
        let door = "https://team.example.ts.net";
        let at = crate::TeamAt {
            host_key: host_key.clone(),
            door: door.to_owned(),
            seed: serde_json::from_value(json!(encoded(&[4; 32]))).unwrap(),
            team: crate::DialledTeam {
                device: banda_kernel::DeviceId::new(),
                name: "team".to_owned(),
            },
        };
        paired.0.dialler.team_at(at).unwrap();
        let team = paired.0.dialler.team_doors().borrow()[0].clone();
        let roads = Roads::default();
        let quiet = Quiet { until: None, at: 7 };
        assert_eq!(to(&paired, &roads, &team, quiet).await, Carry::Holds);
        assert_eq!(*roads.0.lock().unwrap(), [door]);

        // Once it is a machine of this one's own network too, its log
        // carries the Quiet there, and the carry does not: one road.
        let teams = paired.0.dialler.team_doors().borrow().clone();
        assert_eq!(theirs(&paired, &teams), std::slice::from_ref(&team));
        paired.0.members.send_modify(|members| {
            members.push(crate::Member {
                host_key: host_key.clone(),
                name: None,
                here: false,
                added_at: 1,
                doors: Vec::new(),
                relay: None,
            })
        });
        assert_eq!(theirs(&paired, &teams), []);
    }
}
