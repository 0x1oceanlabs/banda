//! [`Agents`] setup, shared helpers, fact emission, and [`Module`] lifecycle.

use crate::acp::Connection;
use crate::live::Live;
use crate::model::{Fact, ThreadId};
use crate::sending::Target;
use crate::{
    Agents, FROM_PROJECTS, GONE, Pipe, STUCK, arcs, aside, asks, between, chosen_modes, crews,
    effects, elsewhere, lanes, laters, laying, leaving, live, marks, memory, model, moving,
    notices, offers, old_agents, points, questions, queue, queued, retirements, rings, rules,
    search, sending, sent, standing, starters, store, switching, task_copies, time_comes, titles,
    waits, wakes,
};
use banda_bytes::Bytes;
use banda_harnesses::hosts::IDLE;
use banda_harnesses::{Harness, Harnesses, PickedModel};
use banda_kernel::{
    Call, Effect, Error, Kind, Module, ModuleProject, OnRestart, Outcome, Participant, PersonId,
    Refusal, Retry, Right, Settled, Tool, Tx, Working,
};
use banda_look::OneFile as _;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::Value;
use std::fmt::Display;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

impl Agents {
    pub fn new(harnesses: Harnesses) -> Self {
        let (working, offers) = (Working::new(), Arc::<offers::Offers>::default());
        Self {
            harnesses,
            config: None,
            modes: None,
            live: Arc::new(Live::new(
                IDLE,
                between::QUIET,
                STUCK,
                None,
                working.clone(),
                offers.clone(),
                None,
            )),
            offers,
            idle: IDLE,
            quiet: between::QUIET,
            stuck: STUCK,
            grace: live::STOP_GRACE,
            pipe: None,
            working,
            bytes: Bytes::new(),
            names: false,
            lays: laying::LaysOut::new(),
            moves: Arc::default(),
            swept: Arc::default(),
            arcs: Arc::default(),
            carries: moving::Carries::new(),
        }
    }

    /// A Task's move takes the roads `carries` has, this engine's own
    /// methods and another machine's door (ADR 0125, decision 1).
    pub fn carried_by(self, carries: moving::Carries) -> Self {
        Self { carries, ..self }
    }

    /// Lays a Visual's page out through `lays`, the machine's browser
    /// where the engine has one (ADR 0132, decision 7).
    pub fn laid_out_by(self, lays: laying::LaysOut) -> Self {
        Self { lays, ..self }
    }

    /// Names each new Thread after its first turn, or not (ADR 0118).
    pub fn names_new_threads(self, names: bool) -> Self {
        Self { names, ..self }
    }

    /// Gives a Visual's page its token from `bytes`, the engine's, whose
    /// routes serve it.
    pub fn served_by(self, bytes: Bytes) -> Self {
        Self { bytes, ..self }
    }

    /// Reads its settings files in `config`, `~/.config/banda`: each new
    /// Thread starts as `agents.toml` there says for its Harness.
    pub fn config_in(self, config: PathBuf) -> Self {
        Self {
            config: Some(config),
            ..self
        }
        .live_again()
    }

    /// Keeps what each Harness entry offers on this machine in
    /// `file`, in the engine's state folder ([`offers`]).
    pub fn offers_kept_in(self, file: PathBuf) -> Self {
        let offers = Arc::new(offers::Offers::kept_in(file));
        Self { offers, ..self }.live_again()
    }

    /// Reads the modes the Person chose for each Harness's new Threads in
    /// Settings from `file`, in the engine's state folder ([`chosen_modes`]).
    pub fn modes_chosen_in(self, file: PathBuf) -> Self {
        Self {
            modes: Some(file),
            ..self
        }
    }

    /// What this machine is called now, if the engine names it: a
    /// message to another machine's Task says it.
    pub(crate) fn machine_named(&self) -> Option<String> {
        self.pipe.as_ref().and_then(Pipe::machine)
    }

    /// Hands every session it opens `banda mcp` through `pipe`.
    pub fn piped(self, pipe: Pipe) -> Self {
        Self {
            pipe: Some(pipe),
            ..self
        }
        .live_again()
    }

    /// Counts each turn in `working` while it runs, a Question it waits on
    /// too: the engine's count, which keeps its machine awake (ADR 0097,
    /// decision 1).
    pub fn counted_in(self, working: Working) -> Self {
        Self { working, ..self }.live_again()
    }

    /// Lets a Harness process go after `idle` with nothing to do, instead
    /// of half an hour.
    pub fn idle_after(self, idle: Duration) -> Self {
        Self { idle, ..self }.live_again()
    }

    /// Ends a turn the Agent went on with by itself after `quiet` with
    /// nothing said, instead of a minute.
    pub fn quiet_after(self, quiet: Duration) -> Self {
        Self { quiet, ..self }.live_again()
    }

    /// Shows a turn at work stuck after `stuck` with nothing said,
    /// instead of three minutes: a test's clock.
    pub fn stuck_after(self, stuck: Duration) -> Self {
        Self { stuck, ..self }.live_again()
    }

    /// Ends a turn its Person stopped, and its Harness did not end, after
    /// `grace` instead of a minute: a test's clock.
    pub fn stop_ends_after(self, grace: Duration) -> Self {
        Self { grace, ..self }.live_again()
    }

    fn live_again(mut self) -> Self {
        let (offers, file) = (self.offers.clone(), self.agents_file());
        let runs = move |of: &Harnesses, id: &str, picked: Option<&PickedModel>| {
            offers.starting(of, file.as_deref(), id, picked)
        };
        self.harnesses.runs_from(runs);
        let live = Live::new(
            self.idle,
            self.quiet,
            self.stuck,
            self.pipe.clone(),
            self.working.clone(),
            self.offers.clone(),
            self.agents_file(),
        );
        self.live = Arc::new(live.stops_after(self.grace));
        self
    }

    /// What Banda does for an Arc of this machine, as its `agents.toml`
    /// says now: how many turns it opens a day and for what news.
    pub(crate) fn arc(&self) -> sending::ArcSettings {
        sending::arc(self.config.as_deref())
    }

    /// Whether a Task whose Plan waits for its Person stays in Your turn,
    /// as its `agents.toml` says now (ADR 0163, decision 6).
    pub(crate) fn holds(&self) -> bool {
        (self.config.as_deref()).is_none_or(sending::waits_in_inbox)
    }

    /// Whom a Task calls of those who wrote in it, as its `agents.toml`
    /// says now (#3425).
    pub(crate) fn rings(&self) -> rings::Rings {
        sending::rings(self.config.as_deref())
    }

    /// This machine's `agents.toml`, for an engine that keeps settings.
    fn agents_file(&self) -> Option<PathBuf> {
        (self.config.as_ref()).map(|config| config.join(sending::AgentsSettings::NAME))
    }

    /// What a new Thread on Harness entry `id` starts with, when Threads
    /// may start with it.
    /// Full access in `agents.toml` counts only as the Person chose it in
    /// Settings (ADR 0083, F0-3): one the file says by itself is no one's
    /// choice, and the fence's default holds.
    pub(crate) fn new_start(&self, id: &str) -> Result<sending::Start, Refusal> {
        let harness = self.harness(id)?;
        let mut start =
            (self.agents_file()).map_or_else(Default::default, |file| sending::start(&file, id));
        start.own_modes = harness.own_modes();
        let offers = self.live.offers();
        start.offered = offers.of(id);
        if start.offered.is_none() {
            start.borrowed = offers.borrowed(&self.harnesses, &harness);
        }
        let chosen = (self.modes.as_deref()).and_then(|modes| chosen_modes::chosen(modes, id));
        if start.mode == Some(model::Mode::FullAccess) && chosen != start.mode {
            start.mode = None;
        }
        Ok(start)
    }

    /// Where a message goes, or who writes (`agents.write`): a Thread,
    /// else a new one on `harness`, with what its entry starts it with,
    /// where it may run for `call`.
    pub(crate) async fn target(
        &self,
        call: &Call,
        thread: Option<ThreadId>,
        harness: Option<String>,
    ) -> Result<Target, Refusal> {
        match (thread, harness) {
            (Some(thread), _) => Ok(Target::Thread(thread)),
            (None, Some(harness)) => {
                switching::may_start(call, &self.harness(&harness)?).await?;
                let start = self.new_start(&harness)?;
                Ok(Target::New(harness, Box::new(start), None))
            }
            (None, None) => Err(Refusal::invalid(
                "Name a Task, or a Harness to start one on.",
            )),
        }
    }

    /// The Harness list it starts from, which the machine's module
    /// `harnesses` shares (ADR 0040).
    pub fn harnesses(&self) -> Harnesses {
        self.harnesses.clone()
    }

    pub(crate) fn harness(&self, id: &str) -> Result<Harness, Refusal> {
        self.harnesses.get(id).map_err(Refusal::invalid)
    }

    /// Harness entry `id`'s process in `project` for work of `person`, as
    /// their turns', started if need be, for a run apart from every turn.
    pub(crate) async fn running(
        &self,
        project: &ModuleProject,
        id: &str,
        person: Option<PersonId>,
    ) -> Result<Arc<Connection>, Refusal> {
        let harness = self.harness(id)?;
        let connection = (self.live)
            .connection(project, &self.harnesses, &harness, person, None)
            .await;
        connection.map_err(Refusal::from)
    }

    /// A title for `thread`, from its Harness's small model, in a run apart
    /// from it (ADR 0077, decision 4); it renames nothing. A caller that
    /// goes away stops the run: its turn and its session.
    pub(crate) async fn title_for(
        &self,
        project: &ModuleProject,
        thread: ThreadId,
    ) -> Result<String, Refusal> {
        let asking = move |sql: &_| {
            let person = starters::works_alone(sql, thread)?;
            Ok(titles::asking(sql, thread)?.map(|asked| (asked, person)))
        };
        let found = project.read(asking).await?;
        let ((harness, settings, prompt), person) =
            found.ok_or_else(|| Refusal::not_found("There is no such Task."))?;
        if harness.is_empty() {
            return Err(Refusal::conflict(GONE));
        }
        let connection = self.running(project, &harness, person).await?;
        let name = connection.process().name().to_owned();
        let folder = titles::folder(project.data()).await.map_err(Error::from)?;
        let (_held, let_go) = tokio::sync::oneshot::channel::<()>();
        let told = effects::ran::told(&self.harnesses, project, Some(thread));
        let ran = tokio::spawn(async move {
            let stopped = async { _ = let_go.await };
            let small = aside::Model::Small;
            aside::write(connection, &folder, &settings, small, prompt, told, stopped).await
        });
        let reply = ran.await.map_err(|_| Refusal::internal())??;
        rules::title::suggested(&reply)
            .ok_or_else(|| Refusal::conflict(format!("{name} suggested no title.")))
    }

    /// Names a Thread after its first turn, for its Person (ADR 0118). A
    /// title that does not come is no failure: the Thread keeps its own.
    async fn auto_title(&self, project: ModuleProject, effect: &Effect) -> Outcome {
        let Ok(titles::AutoTitle { thread }) = serde_json::from_value(effect.payload.clone())
        else {
            return Outcome::Fail("The title could not be read.".to_owned());
        };
        if !self.names {
            return Outcome::Done;
        }
        let title = match self.title_for(&project, thread).await {
            Ok(title) => title,
            Err(refusal) => {
                tracing::info!(%thread, %refusal, "no title came for a new Task");
                return Outcome::Done;
            }
        };
        let person = Participant::Person(effects::banda(&project));
        Outcome::done_writing(move |tx| titles::auto(tx, person, thread, title.clone()))
    }
}

/// An error in plain words, for a turn that fails by it.
pub(crate) fn plain(error: impl Display) -> String {
    error.to_string()
}

/// Writes one of the module's facts about `thread`, and wakes the Thread
/// if it sleeps and the fact calls its Person (ADR 0074).
pub(crate) fn emit(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    fact: &Fact,
) -> Result<(), Error> {
    emit_at(tx, author, thread, fact).map(drop)
}

/// [`emit`], and the fact's place in the log.
pub(crate) fn emit_at(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    fact: &Fact,
) -> Result<i64, Error> {
    let place = write_fact(tx, author, Some(thread), fact)?;
    laters::heard(tx, author, thread, fact)?;
    queue::heard(tx, author, thread, fact)?;
    Ok(place)
}

/// Writes one of the module's facts about the Project's Threads together:
/// no one Thread is its subject.
pub(crate) fn emit_in_project(
    tx: &mut Tx<'_>,
    author: Participant,
    fact: &Fact,
) -> Result<(), Error> {
    write_fact(tx, author, None, fact).map(drop)
}

/// Writes `fact`, and answers its place in the log.
pub(crate) fn write_fact(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: Option<ThreadId>,
    fact: &Fact,
) -> Result<i64, Error> {
    let subject = thread.map(|thread| thread.to_string());
    Ok(tx.say(fact, subject.as_deref(), author)?.seq)
}

#[async_trait::async_trait]
impl Module for Agents {
    fn name(&self) -> &'static str {
        "agents"
    }

    fn manifest(&self) -> &'static str {
        include_str!("../../../app.toml")
    }

    fn migrations(&self) -> &'static [&'static str] {
        store::MIGRATIONS
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    fn guests_reach(&self, method: &str) -> bool {
        Self::method_guests(method)
    }

    fn arrives(&self, method: &str) -> banda_kernel::Arrives {
        let how = FROM_PROJECTS.iter().find(|(name, _)| *name == method);
        how.map_or(banda_kernel::Arrives::Not, |(_, how)| *how)
    }

    /// A title waits for a Harness's model to write it.
    fn runs_on(&self, method: &str) -> bool {
        method == "suggest_title"
    }

    fn tools(&self) -> Vec<Tool> {
        Self::method_tools(self.name())
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        starters::gone::before(&call).await?;
        self.dispatch(call, method, params).await
    }

    async fn stream(
        &self,
        call: Call,
        method: &str,
        params: Value,
    ) -> Result<banda_kernel::Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }

    async fn run(&self, project: ModuleProject, effect: Effect) -> Outcome {
        match effect.kind.as_str() {
            effects::START => effects::start(&self.live, &self.harnesses, project, &effect).await,
            effects::STOP => effects::stop(&self.live, project, &effect).await,
            questions::REPLY => questions::reply(&self.live, &effect),
            effects::STEER => effects::steer(&self.live, &self.harnesses, project, &effect).await,
            titles::AUTO => self.auto_title(project, &effect).await,
            moving::MOVE => moving::run(&self.moves, &self.carries, project, &effect).await,
            moving::OVER => moving::run_over(&self.live, &self.carries, project, &effect).await,
            moving::BACK => moving::run_back(&self.carries, project, &effect).await,
            elsewhere::ANSWER => elsewhere::carry(project, &effect, self.machine_named()).await,
            elsewhere::ANSWER_ON => elsewhere::carry_on(project, &effect).await,
            elsewhere::ENDED => elsewhere::carry_end(project, &effect).await,
            waits::WATCH => waits::finish(project, &effect).await,
            points::WATCH => points::carry_pointing(project, &effect, "pointer_watch").await,
            points::MOVED => points::carry_pointing(project, &effect, "pointed_moved").await,
            sent::SAID => sent::carry_said(project, &effect).await,
            wakes::WAKE | wakes::limits::WARN | wakes::CATCH_UP => {
                wakes::run(project, &effect, &self.arcs, self.arc(), self.holds()).await
            }
            arcs::ELECTED => Outcome::Done,
            memory::LOG => memory::carry(project, &effect).await,
            queued::ASK => queued::carry(project, &effect).await,
            leaving::PACKS => leaving::pack(&self.harnesses, &project, &effect).await,
            other => Outcome::Fail(format!("agents runs no effect of kind {other}")),
        }
    }

    /// From now on, a Project lets go of its hosts of a Harness whose
    /// account changed (ADR 0040, decision 4).
    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        // First, as all that follows reads who wrote.
        starters::wrote::logged::start(&project).await;
        self.moves.opened(&project).await?;
        let removed = starters::names::start(&project).await?;
        queue::follow_drains(&project, &self.working);
        // Once for a Project, as the engine starts: nothing of this run
        // is in its way then.
        if self.swept.lock().unwrap().insert(project.id()) {
            tokio::spawn(task_copies::sweep(project.clone()));
        }
        let (agents, draining) = (old_agents::read(project.data()), self.working.draining());
        let owner = effects::banda(&project);
        project
            .write(move |tx| {
                marks::moved_in(tx.sql(), owner)?; // Before anything writes a mark (#3425).
                queue::drained(tx, draining)?; // A drain an ended engine left goes first.
                store::fill_harnesses(tx.sql(), &agents)?;
                between::cut_short(tx)?;
                waits::unfinished(tx)?;
                lanes::lost(tx)?;
                crews::lost(tx)
            })
            .await?;
        starters::gone::ends(&project, removed).await;
        let harnesses = self.harnesses.clone();
        project
            .write(move |tx| retirements::quiet(tx, &harnesses))
            .await?;
        if let Some(heard) = project
            .listen_to_machine("removed-accounts", project.hears("removed-accounts")?)
            .await?
        {
            tokio::spawn(retirements::follow(heard, self.harnesses.clone(), true));
        }
        // What a removed member had waiting here ends with that (#5369).
        let gone = project.hears(starters::gone::LISTENER)?;
        if let Some(heard) = (project.listen_to_machine(starters::gone::LISTENER, gone)).await? {
            tokio::spawn(starters::gone::follow(heard));
        }
        let ended = project.listen("removed-accounts-turns", retirements::ended());
        tokio::spawn(retirements::follow(
            ended.await?,
            self.harnesses.clone(),
            false,
        ));
        // What git did from a Thread's card and the tabs its Person lent
        // it, its Agent reads next; what a Task waits on, its Agent is
        // told. Each once.
        for (name, waits) in notices::HEARD {
            let heard = project.listen(name, project.hears(name)?).await?;
            tokio::spawn(notices::follow(heard, waits));
        }
        // What an installed App publishes, a Task may wait on (ADR 0217).
        waits::listen(&project).await?;
        // What an App asks the Person in a Thread, and what it says once
        // they answered.
        let heard = project.listen(asks::HEARD, project.hears(asks::HEARD)?);
        tokio::spawn(asks::follow(heard.await?));
        // A put-off Thread's failed turn goes on as its time comes.
        let heard = project.listen(time_comes::LISTENER, time_comes::put_off());
        tokio::spawn(time_comes::watch(heard.await?));
        // Where each Task stands is said as it moves (ADR 0169).
        let heard = project.listen(standing::LISTENER, standing::moves());
        tokio::spawn(standing::watch(heard.await?, self.config.clone()));
        wakes::start(&project, self.arcs.clone(), self.config.clone()).await?;
        // A pointer of another machine hears as its Question moves (#4096).
        let heard = project.listen(points::LISTENER, points::moves());
        tokio::spawn(points::moved(heard.await?));
        let filter = project.hears(Live::ACCOUNTS)?;
        if let Some(heard) = project.listen_to_machine(Live::ACCOUNTS, filter).await? {
            let live = self.live.clone();
            tokio::spawn(live.let_go_as_accounts_change(project.id(), heard));
        }
        effects::ran::say(&project, &self.harnesses);
        // The messages from before the message index join it meanwhile.
        tokio::spawn(search::backfill(project.downgrade()));
        Ok(())
    }

    async fn can_move(&self, project: ModuleProject) -> Result<(), Refusal> {
        leaving::can_move(&project).await
    }

    async fn moving(&self, project: ModuleProject) {
        self.live.close(project.id()).await;
    }

    /// Its Harness processes go, and the next turn's reads the Project's
    /// trust as it is now (ADR 0083, decision 5).
    async fn trust_changed(&self, project: ModuleProject) {
        self.live.let_go(project.id());
    }

    async fn closing(&self, project: ModuleProject) {
        self.live.close(project.id()).await;
    }

    /// Every effect of this module dies with the Harness's process.
    fn on_restart(&self, kind: &str) -> OnRestart {
        match kind {
            // A move cut short is carried again from the start, as ADR
            // 0116 lets one be (ADR 0125, decision 2).
            moving::MOVE | moving::OVER | moving::BACK => OnRestart::Replay,
            // Carried again, it arrives once: its command's receipt there
            // answers.
            kind if elsewhere::CARRIED.contains(&kind) => OnRestart::Replay,
            _ => OnRestart::Abandon,
        }
    }

    /// What goes to another Project's Task waits for its machine (ADR
    /// 0166, decision 6), a minute apart at most.
    fn retry(&self, kind: &str) -> Retry {
        let to_a_task =
            |within| Retry::within(within).waiting(Duration::from_secs(1), Duration::from_secs(60));
        match kind {
            moving::OVER | queued::ASK => to_a_task(elsewhere::WAITS_FOR),
            kind if elsewhere::CARRIED.contains(&kind) => to_a_task(elsewhere::CARRIED_WITHIN),
            moving::BACK => Retry::within(moving::BACK_WITHIN)
                .waiting(Duration::from_secs(1), Duration::from_secs(5 * 60)),
            wakes::CATCH_UP => wakes::CATCH_UP_WAITS,
            _ => Retry::default(),
        }
    }

    fn settle(&self, tx: &mut Tx<'_>, effect: &Effect, settled: &Settled) -> Result<(), Error> {
        match effect.kind.as_str() {
            moving::MOVE => moving::settle(&self.moves, tx, effect, settled),
            // A Task that left waits where it is now for its Person.
            moving::OVER => {
                tracing::warn!(ask = effect.key, why = ?settled, "the last word of a move was not heard");
                Ok(())
            }
            moving::BACK => moving::settle_back(tx, effect, settled),
            queued::ASK => queued::settle(tx, effect, settled),
            // An answer that never reached the Harness closes its Question.
            questions::REPLY => questions::abandoned(tx, effect),
            _ => effects::settle(tx, effect, settled),
        }
    }
}

/// The bytes of `data`, which a call sends in base64, of `what`.
pub(crate) fn decoded(data: &str, what: &str) -> Result<Vec<u8>, Refusal> {
    BASE64
        .decode(data.as_bytes())
        .map_err(|_| Refusal::invalid(format!("The {what}'s bytes are not base64.")))
}
