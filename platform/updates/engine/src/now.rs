//! One Update of this machine (ADR 0137, decision 3), as the Person asks
//! for it: what it would do, what it does, and in words why nothing.

use crate::restart::{self, Facts, Refused};
use crate::{AppPhase, AppUpdate, Moving, Restarting, Updates, WANTS_APP_MS, feed, guard};
use banda_kernel::Refusal;

/// How long after a move the engine is taken as on the newest, with no
/// look yet: its updater looks a minute after it starts.
const JUST_MOVED_MS: i64 = 5 * 60 * 1000;

impl Updates {
    /// Updates this machine now (ADR 0137, decision 3), by
    /// [`restart::now`]: what moves, and what is held until no Turn runs.
    pub fn update_now(&self, force: bool, wait: bool) -> Result<Moving, Refusal> {
        if let Some(there) = self.runs_it() {
            self.ask_the_app_too();
            return Ok(there);
        }
        self.update(force, wait).map(|(moving, _)| moving)
    }

    /// What an Update has to go on now: the facts, the copy in place,
    /// and the app's version ready with the one it runs. The app follows
    /// the newest, not a version the Person chose.
    fn standing<'a>(
        &self,
        restarting: &'a Restarting,
    ) -> (Facts<'a>, Option<String>, Option<(String, String)>) {
        let state = self.0.state.borrow();
        let app = (state.app.as_ref())
            .filter(|app| app.phase == AppPhase::Ready && state.chosen.is_none())
            .and_then(|app| Some((app.running.clone(), app.version.clone()?)));
        (self.facts(restarting), state.ready.clone(), app)
    }

    /// Whether an Update has something to go on: a copy the engine moves
    /// onto, or the app's version ready.
    pub(crate) fn has_ready(&self, restarting: &Restarting) -> bool {
        let (facts, _, app) = self.standing(restarting);
        app.is_some() || (facts.ready && matches!(facts.moves, restart::Moves::Itself))
    }

    /// The version this machine is to run and does not: the one the
    /// Person chose, else the newest found.
    fn behind(&self) -> Option<String> {
        let running = &self.0.banda.version;
        let state = self.0.state.borrow();
        match &state.chosen {
            Some(chosen) => Some(chosen.clone()).filter(|chosen| chosen != running),
            None => (state.newest.clone()).filter(|newest| feed::is_above(newest, running)),
        }
    }

    /// Why an Update does nothing, in words.
    fn refusal(&self, refused: Refused) -> Refusal {
        match refused {
            Refused::Nothing => Refusal::conflict(self.nothing()),
            Refused::Never(why) => Refusal::conflict(why),
            Refused::Working(turns) => {
                let agents = match turns {
                    1 => "An Agent works".to_owned(),
                    _ => format!("{turns} Agents work"),
                };
                Refusal::conflict(format!(
                    "{agents} on this machine: restarting stops them too. Nothing was \
                     restarted: force restarts anyway."
                ))
            }
        }
    }

    /// Why nothing is ready, in words.
    fn nothing(&self) -> String {
        let state = self.0.state.borrow().clone();
        let why = |why: Option<String>| why.map_or_else(String::new, |why| format!(": {why}"));
        if let Some(off) = self.off() {
            return off;
        }
        if let Some(to) = self.behind() {
            return if guard::bad(&self.0.banda.engine).contains(&to) {
                format!(
                    "{to} did not start here before, so Banda does not move onto it. \
                     banda update --version {to} tries it again, and --version newest then \
                     goes on to newer ones."
                )
            } else {
                let why = why(state.failed);
                format!("{to} is not in place yet{why}. banda update --check looks for it.")
            };
        }
        if let Some(app) = self.app_to_come() {
            let to = app.version.unwrap_or_else(|| "its new version".to_owned());
            let name = app.name;
            return match (app.phase, app.command) {
                (AppPhase::Out, Some(command)) => {
                    format!("{to} of {name} is out, and only this installs it here: {command}")
                }
                (AppPhase::Installing | AppPhase::Restarting, _) => {
                    format!("{name} installs {to} now.")
                }
                _ => format!("{name} has {to} not ready yet{}.", why(app.why)),
            };
        }
        let why = why(state.failed);
        format!("No other copy is ready{why}. banda update --check looks for one.")
    }

    /// The app's part while it takes a newer version, or could not: not
    /// once the Person chose a version, which the app does not follow.
    fn app_to_come(&self) -> Option<AppUpdate> {
        let state = self.0.state.borrow();
        (state.app.clone())
            .filter(|_| state.chosen.is_none())
            .filter(|app| !matches!(app.phase, AppPhase::None | AppPhase::Updated))
    }

    /// What an Update answers where nothing is ready because nothing is to
    /// come: this machine runs the version chosen, or the newest by a look
    /// that went well or by a move just made, as `--check` makes one
    /// (#2659). None where that is not known.
    pub(crate) fn runs_it(&self) -> Option<Moving> {
        let running = &self.0.banda.version;
        let (chosen, known) = {
            let state = self.0.state.borrow();
            let just = (state.updated.as_ref())
                .is_some_and(|moved| banda_kernel::now_ms() - moved.at < JUST_MOVED_MS);
            (
                state.chosen.as_ref() == Some(running) && state.ready.is_none(),
                state.ready.is_none() && state.failed.is_none() && (state.looked.is_some() || just),
            )
        };
        let newest = || {
            known && self.off().is_none() && self.behind().is_none() && self.app_to_come().is_none()
        };
        let there = self.0.restarting.is_some() && (chosen || newest());
        there.then(|| Moving {
            from: running.clone(),
            to: running.clone(),
            held: false,
            stops: None,
        })
    }

    /// Asks the app to restart into its version once it has it, where the
    /// engine is there and the app said nothing yet or runs an older one:
    /// as an engine that moved as the Person said asks its own. Not where
    /// the engine stops with the app, which would end its Turns unasked.
    fn ask_the_app_too(&self) {
        let itself = (self.0.restarting.as_ref())
            .is_some_and(|held| matches!(held.restart.moves(), restart::Moves::Itself));
        if !itself {
            return;
        }
        let running = &self.0.banda.version;
        self.0.state.send_if_modified(|state| {
            let behind =
                (state.app.as_ref()).is_none_or(|app| feed::is_above(running, &app.running));
            let asks = behind && state.chosen.is_none();
            if asks {
                state.wants_app = Some(banda_kernel::now_ms() + WANTS_APP_MS);
            }
            asks
        });
    }

    /// What the caller hears of an Update: the engine's move, now or
    /// held, or the app's alone.
    fn moving(
        &self,
        facts: &Facts<'_>,
        ready: Option<String>,
        app: Option<(String, String)>,
    ) -> Moving {
        let itself = matches!(facts.moves, restart::Moves::Itself);
        let (from, to) = match (ready.filter(|_| itself), app) {
            (Some(to), _) => (self.0.banda.version.clone(), to),
            (None, Some(app)) => app,
            (None, None) => unreachable!("restart::now moves the engine or the app"),
        };
        Moving {
            from,
            to,
            held: false,
            stops: None,
        }
    }

    /// What an Update would do now, and how many Turns it would end,
    /// with nothing done: what a caller asks before it asks the Person.
    /// It refuses where the version to come is not in place.
    pub fn asks(&self) -> Result<Moving, Refusal> {
        let Some(restarting) = &self.0.restarting else {
            return Err(Refusal::invalid("This engine does not restart itself."));
        };
        if let Some(there) = self.runs_it() {
            return Ok(Moving {
                stops: Some(0),
                ..there
            });
        }
        let (facts, ready, app) = self.standing(restarting);
        let stops = match restart::now(&facts, app.is_some(), false, false) {
            Ok(_) => 0,
            Err(Refused::Working(turns)) => turns,
            Err(refused) => return Err(self.refusal(refused)),
        };
        Ok(Moving {
            stops: Some(u32::try_from(stops).unwrap_or(u32::MAX)),
            ..self.moving(&facts, ready, app)
        })
    }

    /// [`Self::update_now`], and what it did.
    pub(crate) fn update(
        &self,
        force: bool,
        wait: bool,
    ) -> Result<(Moving, restart::Does), Refusal> {
        let Some(restarting) = &self.0.restarting else {
            return Err(Refusal::invalid("This engine does not restart itself."));
        };
        let (facts, ready, app) = self.standing(restarting);
        let does = restart::now(&facts, app.is_some(), force, wait)
            .map_err(|refused| self.refusal(refused))?;
        let moving = Moving {
            held: does.held,
            ..self.moving(&facts, ready, app)
        };
        // The engine first: one that cannot move after all did nothing.
        if does.engine && self.move_now(restarting, false).is_none() {
            return Err(Refusal::conflict("The copy ready is gone from its folder."));
        }
        let wants_app = does.app.then(|| banda_kernel::now_ms() + WANTS_APP_MS);
        self.0.state.send_if_modified(|state| {
            let changed = state.held != does.held || wants_app.is_some();
            state.held = does.held;
            if let Some(until) = wants_app {
                state.wants_app = Some(until);
            }
            changed
        });
        Ok((moving, does))
    }
}
