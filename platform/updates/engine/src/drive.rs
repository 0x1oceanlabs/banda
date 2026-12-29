//! Background update observation and restart driving: taking what
//! `banda-update` says, reporting a fallback from a copy that did not
//! start, following `banda-update`'s service, and moving once idle.

use crate::restart::{self, Drained, Next};
use crate::{
    AppPhase, Banda, MOVED, UpdateState, Updated, Updates, chosen, daemon, feed, guard, take,
};
use banda_kernel::Stream;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;
use tokio::sync::{mpsc, watch};

impl Updates {
    /// Takes what `banda-update` said into the state: what the look and
    /// the take own, never what the engine does (what the copy waits for,
    /// how the engine came to its version, machine.toml's word).
    /// A copy it names ready that did not start (`guard::bad`) is not: a
    /// look kept from before the engine came back from it says so, and
    /// does not hide why.
    pub(crate) fn heard(&self, said: &UpdateState) {
        if said.running != self.0.banda.version {
            return;
        }
        let bad = guard::bad(&self.0.banda.engine);
        let stale = (said.ready.as_ref()).is_some_and(|ready| bad.contains(ready));
        // One chosen that did not start is chosen no more, and one chosen
        // again after that is to be tried: what it said before is over.
        let chosen = (said.chosen.clone()).filter(|chosen| !bad.contains(chosen));
        let again = (self.0.came_back.get()).is_some_and(|(to, _)| chosen.as_ref() == Some(to));
        let back = self.came_back_words().filter(|_| !again);
        self.0.state.send_modify(|state| {
            state.newest.clone_from(&said.newest);
            state.looked = said.looked;
            state.taking.clone_from(&said.taking);
            state.ready = said.ready.clone().filter(|_| !stale);
            state.chosen = chosen;
            if !stale {
                state.failed = match (back, &said.failed) {
                    (Some(back), Some(failed)) => Some(format!("{back}. {failed}")),
                    (back, failed) => back.or_else(|| failed.clone()),
                };
            }
            state.off.clone_from(&said.off);
            state.published = said.published;
            state.notes.clone_from(&said.notes);
        });
    }

    /// Marks the copy this engine moved onto and came back from as one
    /// that did not start, before anything moves: it crashed, and the
    /// engine's unit, or job, started this copy again, which else moves
    /// onto it again, and again (`guard::came_back`). And says where the
    /// kernel kept what that copy wrote, as it set aside each store it
    /// stepped: the machine's, in `machine`, and each Project's.
    pub(crate) fn back_from_a_copy(&self, machine: &Path) {
        let banda = &self.0.banda;
        let now = banda_kernel::now_ms();
        let Some(to) = guard::came_back(&banda.engine, &banda.version, now) else {
            return;
        };
        if guard::moved(&banda.engine).is_some_and(|m| guard::chosen_since(&banda.engine, &m)) {
            return;
        }
        tracing::warn!(%to, running = %banda.version, "the new engine did not start: Banda went back");
        if let Err(error) = guard::mark_bad(&banda.engine, &to) {
            tracing::warn!(%error, "the copy that did not start is not marked");
            // Unmarked, it is still not moved onto while this engine runs.
        }
        let ready = in_place(banda).filter(|ready| *ready != to);
        let _ = self.0.came_back.set((to, machine.to_owned()));
        let failed = self.came_back_words();
        let chosen = chosen(&banda.engine);
        self.0.state.send_modify(|state| {
            state.chosen = chosen;
            state.ready = ready;
            state.failed = failed;
        });
    }

    /// What this start says while it runs, when it came back from a copy:
    /// that the copy did not start, and where the kernel kept what it
    /// wrote, as it set aside each store that copy stepped. Looked for
    /// again at most once a minute, as the Projects open after the machine.
    fn came_back_words(&self) -> Option<String> {
        let (to, machine) = self.0.came_back.get()?;
        let now = banda_kernel::now_ms();
        let mut kept = (self.0.kept_aside.lock()).unwrap_or_else(|poisoned| poisoned.into_inner());
        if now.saturating_sub(kept.0) >= 60_000 {
            let projects = (self.0.banda.engine.parent())
                .and_then(|data| data.join("projects").read_dir().ok());
            let folders = (projects.into_iter().flatten().flatten()).map(|entry| entry.path());
            *kept = (
                now,
                guard::kept_aside(std::iter::once(machine.clone()).chain(folders), to),
            );
        }
        let kept = &kept.1;
        let running = &self.0.banda.version;
        let mut said = format!("{to} did not start: Banda went back to {running}");
        if !kept.is_empty() {
            let kept: Vec<_> = kept.iter().map(|path| path.display().to_string()).collect();
            said.push_str(&format!(
                ". What {to} wrote before it stopped is kept, not lost: {}. Banda {running} cannot open it; once a newer Banda runs here, an Agent can put it back in its place for you. If you do not need it, delete it",
                kept.join(", ")
            ));
        }
        Some(said)
    }

    /// Starts `banda-update run` as its own service, where the engine is
    /// its machine's service too and takes updates: says whether it runs.
    pub(crate) async fn service_started(&self) -> bool {
        let (Some(program), Some(service), Some(restarting)) =
            (&self.0.program, &self.0.service, &self.0.restarting)
        else {
            return false;
        };
        if *restarting.restart.moves() != restart::Moves::Itself || self.off().is_some() {
            return false;
        }
        daemon::start(program, &self.0.banda, service).await
    }

    /// Follows what the service keeps of each look (`engine/state.json`),
    /// until the service is gone (#1828).
    pub(crate) async fn follow_service(&self) {
        let mut seen = None;
        let mut check = tokio::time::Instant::now() + daemon::CHECK;
        loop {
            if let Some((said, when)) = guard::kept_state(&self.0.banda.engine)
                && seen != Some(when)
            {
                seen = Some(when);
                self.heard(&said);
            }
            tokio::time::sleep(Duration::from_secs(10)).await;
            if tokio::time::Instant::now() < check {
                continue;
            }
            check = tokio::time::Instant::now() + daemon::CHECK;
            if let Some(service) = &self.0.service
                && !daemon::runs(service).await
            {
                tracing::warn!(service = %service.name, "banda-update's service is gone: it starts again");
                return;
            }
        }
    }

    /// Moves onto a copy ready once [`restart::next`] says, and says what
    /// it waits for meanwhile; until the engine moves.
    pub(crate) async fn drive(self) {
        let Some(restarting) = &self.0.restarting else {
            return;
        };
        let mut state = self.watch();
        let mut turns = restarting.working.count();
        let mut hands = restarting.hands.clone();
        let mut take = self.0.take.clone();
        let mut draining = restart::Draining::default();
        let mut holds: Option<banda_kernel::Drains> = None;
        loop {
            state.borrow_and_update();
            turns.borrow_and_update();
            hands.borrow_and_update();
            take.borrow_and_update();
            let held = self.0.state.borrow().held;
            let facts = self.facts(restarting);
            let next = restart::next(&facts);
            let drained = draining.step(held, &next, facts.turns, facts.now);
            // The app's restart asked stops an engine that stops with it:
            // nothing starts until it comes.
            let app_stops = self.0.state.borrow().wants_app.is_some()
                && !matches!(restarting.restart.moves(), restart::Moves::Itself);
            let drains = matches!(drained, Drained::Open(_)) || app_stops;
            if drains != holds.is_some() {
                holds = drains.then(|| restarting.working.drain());
            }
            // With nothing left to update, an Update held is over, unless
            // the app takes a newer version now.
            if held && !self.has_ready(restarting) {
                let taking = (self.0.state.borrow().app.as_ref())
                    .is_some_and(|app| app.phase == AppPhase::Downloading);
                if !taking {
                    tracing::info!("the Update held is over: nothing is left to update");
                    self.0.state.send_modify(|state| state.held = false);
                    continue;
                }
            } else if held && *restarting.working.count().borrow() == 0 {
                // None works now: no new Turn starts from here on, and one
                // that started just before is waited for.
                holds.get_or_insert_with(|| restarting.working.drain());
                if *restarting.working.count().borrow() > 0 {
                    continue;
                }
                match self.update(false, true) {
                    // The engine moves: nothing is left to decide.
                    Ok((_, does)) if does.engine => return,
                    Ok(_) => {}
                    Err(refusal) => {
                        tracing::info!(why = %refusal.message, "the Update held is over");
                        self.0.state.send_modify(|state| state.held = false);
                    }
                }
            }
            let waits = match next {
                Next::Move if self.move_now(restarting, true).is_some() => return,
                Next::Move | Next::Nothing => None,
                Next::Wait(waits) => Some(waits),
            };
            let waits = draining.says(waits, *restarting.working.count().borrow());
            // It looks again as a key stops holding it, or the drain
            // would change.
            let quiet = [waits.as_ref().and_then(|w| w.typed_until), draining.looks()]
                .into_iter()
                .flatten()
                .min()
                .map(|until| until - banda_kernel::now_ms());
            self.0.state.send_if_modified(|state| {
                let changed = state.waits != waits;
                state.waits = waits;
                changed
            });
            let quiet = async move {
                match quiet {
                    Some(left) => {
                        let left = u64::try_from(left.max(0)).unwrap_or_default();
                        tokio::time::sleep(Duration::from_millis(left)).await;
                    }
                    None => std::future::pending().await,
                }
            };
            let gone = tokio::select! {
                changed = state.changed() => changed.is_err(),
                changed = turns.changed() => changed.is_err(),
                changed = hands.changed() => changed.is_err(),
                changed = take.changed() => changed.is_err(),
                () = quiet => false,
            };
            if gone {
                return;
            }
        }
    }
}

/// How the engine that runs `version` came to it, as `engine/moved`
/// says, when it moved onto it.
pub(crate) fn moved(engine: &Path, version: &str) -> Option<Updated> {
    #[derive(Deserialize)]
    struct Moved {
        to: String,
        #[serde(flatten)]
        updated: Updated,
    }
    let said: Moved =
        serde_json::from_str(&std::fs::read_to_string(engine.join(MOVED)).ok()?).ok()?;
    (said.to == version).then_some(said.updated)
}

/// The copy in place `banda` moves onto: the one chosen, when it is not
/// the one running, else the newest above it.
pub(crate) fn in_place(banda: &Banda) -> Option<String> {
    let copies = takeable(&banda.engine);
    match chosen(&banda.engine) {
        Some(chosen) => (chosen != banda.version && copies.contains(&chosen)).then_some(chosen),
        None => (copies.into_iter()).find(|copy| feed::is_above(copy, &banda.version)),
    }
}

/// The copies in place that may be moved onto: all but those that did
/// not start (`guard::bad`).
pub(crate) fn takeable(engine: &Path) -> Vec<String> {
    let bad = guard::bad(engine);
    (take::copies(engine).into_iter())
        .filter(|copy| !bad.contains(copy))
        .collect()
}

/// Each value of `changes`, the current one first, as a stream's pieces.
pub(crate) fn follow(mut changes: watch::Receiver<UpdateState>) -> Stream {
    let (say, heard) = mpsc::channel(1);
    tokio::spawn(async move {
        loop {
            let now = changes.borrow_and_update().clone();
            let Ok(said) = serde_json::to_value(&now) else {
                return;
            };
            if say.send(said).await.is_err() || changes.changed().await.is_err() {
                return;
            }
        }
    });
    heard
}
