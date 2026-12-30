//! What an Agent's call meets in a machine's tab, or in one the Person
//! lent from their window (#2573, B2), before it does anything there:
//! the switches of `browser.toml`, the Person's say on the site (ADR
//! 0029, decision 7, B), asked in its Task, and the tab's waits for the
//! Person (ADR 0132, decision 5).

use super::{LISTING, MOVING, Machine, Where, Work, decoded, going, named, no_tab};
use crate::asks::{Load, shown};
use crate::driver::Driver;
use crate::settings::{self, BrowserSettings, SiteRule};
use crate::site;
use crate::{SeenTab, TabPlace};
use banda_kernel::{
    AgentId, Call, Can, Code, ModuleProject, Participant, Refusal, WeakModuleProject,
};
use banda_look::OneFile as _;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

impl Machine {
    /// The machine's `browser.toml` as it is now, over Banda's defaults.
    pub(super) fn settings(&self) -> settings::Browser {
        match &self.config {
            Some(config) => banda_look::file::resolved_at::<BrowserSettings>(
                &config.join(BrowserSettings::NAME),
            ),
            None => BrowserSettings::defaults().resolved(),
        }
    }

    /// Refuses `by` the browser's tools where the Person turned them off
    /// for Agents, and a picture where they did not turn pictures on, in
    /// the window's words for both.
    pub(super) fn access(&self, by: Participant, picture: bool) -> Result<(), Refusal> {
        let settings = self.settings();
        if by.agent().is_some() && !settings.tools {
            return Err(Refusal::forbidden(
                "Banda's browser tools are disabled in Settings → Browser.",
            ));
        }
        if picture && !settings.screenshots {
            return Err(Refusal::forbidden(
                "Page screenshots are disabled. The Person can enable agents.screenshots in \
                 Settings → Browser.",
            ));
        }
        Ok(())
    }

    /// Refuses a read or an action of `call`'s `agent` in the machine's tab
    /// `tab` on a site it may not use (ADR 0029, decision 7, B): one the
    /// Person denied, or one they have not said of yet, which its Thread
    /// then asks them (ADR 0132, decision 5). `browser.toml` says first,
    /// then what they answered this Agent since the engine started. The
    /// page is where the driver says the tab is now, at the host it
    /// answers. Its own computer's pages never ask.
    pub(super) async fn gated(
        &self,
        driver: &Driver,
        call: &Call,
        (agent, tab): (AgentId, u32),
    ) -> Result<String, Refusal> {
        let one = json!({ "tab": tab });
        let project = Some(call.project());
        let at: Where = self
            .asked(project, driver, tab, "where", one, LISTING, false)
            .await?;
        self.gate_at(call, (agent, tab), &at.url, false).await
    }

    /// Asks the window `what` of its tab `tab`, for at most `within`. An
    /// Agent's call there is gated as in a machine's tab (#2573, B2): the
    /// window says where the tab is, refused where the Agent waits for the
    /// Person there, the engine asks of its site in the Agent's Task, and
    /// the window does the call only while the tab is still at the host
    /// the engine checked. A tab that went elsewhere meanwhile is refused,
    /// and checked again where it is, so that a site it may not use asks
    /// then; the call is never sent twice. A move to an address on a site
    /// it may not use yet asks as one of a machine's tab does, and the
    /// window hears of it once the Person allows it ([`Machine::go`]).
    pub(crate) async fn in_window<T: DeserializeOwned>(
        &self,
        call: &Call,
        tab: u32,
        what: &str,
        params: &impl Serialize,
        within: Duration,
        work: Work,
    ) -> Result<T, Refusal> {
        let Some(agent) = call.participant().agent() else {
            return call.ask_window(Can::Browser, what, params, within).await;
        };
        let mut params = serde_json::to_value(params).map_err(|_| Refusal::internal())?;
        let checked = match self.window_gated(call, agent, tab, work, &params).await? {
            Gated::At(host) => host,
            Gated::Asks(site, load) => {
                return self.stays(call, (agent, &site), tab, load).await;
            }
        };
        params["checked"] = checked.into();
        let asked = call.ask_window::<Value>(Can::Browser, what, &params, within);
        let answer = match asked.await {
            Err(moved) if moved.code == Code::Conflict => {
                self.window_gated(call, agent, tab, work, &params).await?;
                return Err(moved);
            }
            answer => answer?,
        };
        self.landed(call, (tab, true), (work, None), answer).await
    }

    /// What `call`'s caller may hear of its `work` in the tab `tab`, whose
    /// `answer` says where the page is: it may be on another site once the
    /// call is done, or its site denied meanwhile. A read tells an Agent of
    /// it, and is gated there; what an action or a move is told is only
    /// where it went, and where that is denied, that it was done, in the
    /// words of `done`, if any.
    pub(crate) async fn landed<T: DeserializeOwned>(
        &self,
        call: &Call,
        (tab, yours): (u32, bool),
        (work, done): (Work, Option<&str>),
        mut answer: Value,
    ) -> Result<T, Refusal> {
        if let Some(agent) = call.participant().agent() {
            let at = answer.get("url").and_then(Value::as_str);
            let at = at.unwrap_or_default();
            if matches!(work, Work::Reads | Work::Pictures) {
                self.gate_at(call, (agent, tab), at, yours).await?;
            } else {
                // What was done is not to be done again.
                let done = done.unwrap_or(match work {
                    Work::Moves => "The tab went on.",
                    _ => "It was done.",
                });
                self.unsaid(agent, at, yours).map_err(|denied| Refusal {
                    message: format!("{done} {}", denied.message),
                    ..denied
                })?;
            }
            if let Some(opened) = answer.get_mut("opened") {
                *opened = json!(self.listed(call, decoded(opened.take())?));
            }
            // Of a tab of the Person's window, the window said it.
            if !yours {
                self.say_touched(agent, tab, &mut answer);
            }
        }
        decoded(answer)
    }

    /// What `call`'s caller hears of its `work` in the machine's tab `tab`,
    /// which was `refused`: a conflict may be that the page went to another
    /// host than the one checked, or say what the page lacks. It is checked
    /// again where it is by now, so that a site the Agent may not use says
    /// so and nothing of its page, and one with no rule asks (#5737).
    pub(crate) async fn unlanded(
        &self,
        driver: &Driver,
        call: &Call,
        (tab, work): (u32, Work),
        refused: Refusal,
    ) -> Refusal {
        if refused.code != Code::Conflict {
            return refused;
        }
        let again = self.may(driver, call, tab, work).await;
        again.err().unwrap_or(refused)
    }

    /// `tabs`, the window's and the machine's, as `call`'s caller hears of
    /// them: an Agent of one on a site the Person denied, its site alone,
    /// with no path and no title.
    pub(crate) fn listed(&self, call: &Call, mut tabs: Vec<SeenTab>) -> Vec<SeenTab> {
        if let Some(agent) = call.participant().agent() {
            for tab in &mut tabs {
                let yours = tab.place == TabPlace::Window;
                if self.unsaid(agent, &tab.url, yours).is_err() {
                    tab.url = site::root(&tab.url);
                    tab.title.clear();
                }
            }
        }
        tabs
    }

    /// Refuses `agent`'s `work` in the window's tab `tab`, the Person's,
    /// as [`Machine::gated`] does in a machine's (#2573, B2): the window
    /// says where it is, refused where the Agent waits for the Person
    /// there. A move, to the address its `params` name, if any, is refused
    /// only where the Person denied the site: an address on one with no
    /// rule is theirs to allow first, and back, forward and reload ask as
    /// the page is read.
    async fn window_gated(
        &self,
        call: &Call,
        agent: AgentId,
        tab: u32,
        work: Work,
        params: &Value,
    ) -> Result<Gated, Refusal> {
        let one = json!({ "tab": tab });
        let at: Where = call
            .ask_window(Can::Browser, "where", &one, LISTING)
            .await?;
        // What the Person turned off is refused before any site is asked.
        self.access(Participant::Agent(agent), work == Work::Pictures)?;
        // The window refuses a page a site made of its own, whatever they
        // say of the site: they are not asked of it, and no host is named
        // as checked, as the tab may go on to that site itself.
        if work != Work::Moves && at.url.starts_with("blob:") {
            self.unsaid(agent, &at.url, true)?;
            return Ok(Gated::At(String::new()));
        }
        if work != Work::Moves {
            let host = self.gate_at(call, (agent, tab), &at.url, true).await?;
            return Ok(Gated::At(host));
        }
        if let Some((site, load)) = self.ahead(agent, params, Some(at.url.clone()))? {
            return Ok(Gated::Asks(site, load));
        }
        let to = going(params).unwrap_or(&at.url);
        self.unsaid(agent, to, true)?;
        Ok(Gated::At(site::host(to)))
    }

    /// The site and the load of the address a move's `params` name, where
    /// `agent` may not use it until the Person says so; `from` is where a
    /// tab of the Person's own window is.
    pub(super) fn ahead(
        &self,
        agent: AgentId,
        params: &Value,
        from: Option<String>,
    ) -> Result<Option<(String, Load)>, Refusal> {
        let Some(url) = going(params) else {
            return Ok(None);
        };
        let site = self.unsaid(agent, url, from.is_some())?;
        let url = url.to_owned();
        Ok(site.map(|site| (site, Load { url, from })))
    }

    /// Takes `agent`'s tab `tab` of the Person's window from `from` to
    /// `url`, whose site they allowed since, as its call would have: not
    /// where they stopped it or have the tab, nor where the tab went on
    /// `from` there, which the window looks at as it begins: their yes
    /// does not take the page they went to from them.
    async fn go_in_window(
        &self,
        project: &ModuleProject,
        (agent, tab): (AgentId, u32),
        (url, from): (&str, &str),
    ) -> Result<Where, Refusal> {
        let by = Participant::Agent(agent);
        let to = json!({ "tab": tab, "to": url, "checked": site::host(url), "from": from });
        let at = project.ask_window(by, Can::Browser, "navigate", to, MOVING);
        decoded(at.await?)
    }

    /// Takes `agent`'s tab `tab` of the machine to `url`, whose site the
    /// Person allowed since: not where they stopped it or have the tab.
    async fn go_in_machine(
        &self,
        (agent, tab): (AgentId, u32),
        url: &str,
    ) -> Result<Where, Refusal> {
        let driver = {
            let state = self.state();
            let driver = state.driver.clone();
            let driver = driver.filter(|_| state.tabs.contains_key(&tab));
            driver.ok_or_else(|| no_tab(tab))?
        };
        self.waiting_for(agent, tab)?;
        let mut params = json!({ "tab": tab, "to": url });
        named(&mut params, Participant::Agent(agent));
        self.tabs.change(tab, false, |kept| kept.called(agent));
        self.asked(None, &driver, tab, "navigate", params, MOVING, true)
            .await
    }

    /// Refuses `agent`'s read or action in the tab `tab`, whose page is at
    /// `url`, on a site it may not use, as [`Machine::gated`] does; and
    /// answers the host it checked, empty for a page with no site. `yours`
    /// is a tab of the Person's window they lent its Task (ADR 0083,
    /// decision 4), which is signed in as them: its Question says so.
    pub(super) async fn gate_at(
        &self,
        call: &Call,
        (agent, tab): (AgentId, u32),
        url: &str,
        yours: bool,
    ) -> Result<String, Refusal> {
        let Some(site) = self.unsaid(agent, url, yours)? else {
            return Ok(site::host(url));
        };
        let thread = asking_in(call, &site, || format!("Tab {tab}"))?;
        let named = self.named.as_ref();
        let asked = (self.asks).ask(call, (agent, thread), (&site, tab, None), (named, yours));
        asked.await?;
        Err(Refusal::forbidden(format!(
            "Tab {tab} is on {site}, which you may not use yet: Banda asked your Person in \
             your Task. End your turn, and their message says what they chose."
        )))
    }

    /// The site of `url` that `agent` may not use until the Person says
    /// so, and none where it may: refused where they denied it.
    /// `browser.toml` says first, then what they answered this Agent since
    /// the engine started, in their own tabs where `yours`. This
    /// computer's own pages never ask.
    pub(super) fn unsaid(
        &self,
        agent: AgentId,
        url: &str,
        yours: bool,
    ) -> Result<Option<String>, Refusal> {
        let Some(at) = site::at(url) else {
            return Ok(None);
        };
        let rule = site::rule(&self.settings().sites, &at);
        match rule.or_else(|| self.asks.answered(agent, &at.site, yours)) {
            Some(SiteRule::Allow) => Ok(None),
            Some(SiteRule::Deny) => Err(Refusal::forbidden(format!(
                "The Person lets no Agent use {}. Do not use it: carry on without it, or tell \
                 them why you need it.",
                at.site
            ))),
            None => Ok(Some(at.site)),
        }
    }

    /// Where an Agent's call of `call` goes to an address on `site`, which
    /// it may not use yet, before anything loads there (ADR 0029, decision
    /// 7, B, as amended on 2026-12-09): the tab `tab` asks the Person in
    /// the call's Task, and does `load` once they allow it. `stays` says
    /// what the tab shows meanwhile. What it answers says so: the call
    /// did not fail, and its Task waits for the Person by the Question.
    pub(super) async fn ask_ahead(
        &self,
        call: &Call,
        (agent, site): (AgentId, &str),
        (tab, load): (u32, Load),
        stays: &str,
    ) -> Result<String, Refusal> {
        let (url, yours) = (load.url.clone(), load.from.is_some());
        let thread = asking_in(call, site, || format!("Tab {tab} {stays}: {url}"))?;
        let named = self.named.as_ref();
        let on = (site, tab, Some(load));
        let asked = self.asks.ask(call, (agent, thread), on, (named, yours));
        asked.await?;
        Ok(format!(
            "Tab {tab} {stays}: {url} is on {site}, which you may not use yet, and nothing \
             was loaded there. Banda asked your Person in your Task; the tab goes there once \
             they allow it. End your turn, and their message says what they chose."
        ))
    }

    /// [`Machine::ask_ahead`] of a tab that shows a page already, as the
    /// answer of the move that waits.
    pub(super) async fn stays<T: DeserializeOwned>(
        &self,
        call: &Call,
        (agent, site): (AgentId, &str),
        tab: u32,
        load: Load,
    ) -> Result<T, Refusal> {
        let asked = self.ask_ahead(call, (agent, site), (tab, load), "stays where it is");
        let shown = crate::Shown {
            tab,
            asked: Some(asked.await?),
            ..crate::Shown::default()
        };
        decoded(serde_json::to_value(shown).map_err(|_| Refusal::internal())?)
    }

    /// Refuses a call of `call`'s Agent on the machine's tab `tab` where
    /// the Person stopped it, and every Agent's while the tab is handed to
    /// the Person, in the window's words (`drive.ts`, `waitRefused`).
    pub(super) fn waiting(&self, call: &Call, tab: u32) -> Result<(), Refusal> {
        match call.participant().agent() {
            Some(agent) => self.waiting_for(agent, tab),
            None => Ok(()),
        }
    }

    /// [`Machine::waiting`], for `agent`.
    pub(super) fn waiting_for(&self, agent: AgentId, tab: u32) -> Result<(), Refusal> {
        let state = self.state();
        let Some(kept) = state.tabs.get(&tab) else {
            return Ok(());
        };
        if kept.stopped == Some(agent) {
            return Err(Refusal::forbidden(format!(
                "The Person stopped you on tab {tab}. Do not use it until they let you drive \
                 again: say where you stopped and end your turn, and they will tell you."
            )));
        }
        match &kept.handed {
            Some((by, why)) if *by == agent => Err(Refusal::forbidden(format!(
                "You handed tab {tab} to the Person: \"{why}\". Do not use it until they hand \
                 it back: end your turn, and their message says when."
            ))),
            Some(_) => Err(Refusal::forbidden(format!(
                "Tab {tab} is the Person's now, for a step of theirs. Do not use it until they \
                 hand it back."
            ))),
            None => Ok(()),
        }
    }

    /// What takes a tab of `project` to the address that waited for the
    /// Person's yes on its site, as its Agent's call would have: the tab
    /// shows that Agent driving it. A tab gone meanwhile is said so.
    pub(crate) fn go(self: &Arc<Self>, project: WeakModuleProject) -> crate::asks::Go {
        let machine = Arc::downgrade(self);
        Arc::new(move |tab, load, agent| {
            let (machine, project) = (machine.clone(), project.clone());
            Box::pin(async move {
                let machine = machine.upgrade().ok_or_else(|| no_tab(tab))?;
                let Load { url, from } = load;
                // As the Agent's own call: not where the Person turned the
                // tools off, or denied the site meanwhile.
                machine.access(Participant::Agent(agent), false)?;
                let yours = from.is_some();
                machine.unsaid(agent, &url, yours)?;
                let at = if let Some(from) = from {
                    let project = project.upgrade().ok_or_else(|| no_tab(tab))?;
                    let goes = machine.go_in_window(&project, (agent, tab), (&url, &from));
                    goes.await?
                } else {
                    machine.go_in_machine((agent, tab), &url).await?
                };
                machine.unsaid(agent, &at.url, yours)?;
                Ok(now_on(tab, &at))
            })
        })
    }
}

/// What [`Machine::window_gated`] says of a call it does not refuse.
enum Gated {
    /// It goes to the window, at the host checked, which it names.
    At(String),
    /// It is a move to an address on this site, the Person's to allow
    /// before anything loads.
    Asks(String, Load),
}

/// What an Agent hears of a tab that went where it asked.
fn now_on(tab: u32, at: &Where) -> String {
    let on = format!("Tab {tab} is on {} now.", shown(&at.url));
    match &at.failed {
        Some(why) => format!("{on} {}", crate::unopened(why)),
        None => on,
    }
}

/// The Thread whose Person `call`'s Agent asks of `site`: refused where
/// its pass names none, with the setting that allows it; `what` says
/// where the call was.
fn asking_in(call: &Call, site: &str, what: impl FnOnce() -> String) -> Result<Uuid, Refusal> {
    call.thread().ok_or_else(|| {
        Refusal::forbidden(format!(
            "{} is on {site}, which you may not use yet. Your Person allows it in Settings → \
             Browser, or with `banda settings set browser.toml 'agents.sites.\"{site}\"' \
             allow`: tell them why you need it.",
            what()
        ))
    })
}
