//! The road from a module to a device's window (ADR 0029, decision 2,
//! as amended 2026-12-14: to where the Person is, among the devices that
//! can).
//!
//! Some work is a window's: its pages, for one. A module's method asks
//! with [`crate::Call::ask_window`], saying what it needs ([`Can`]), and
//! awaits the answer, within a time it gives. A device's window hears
//! what it is asked on `window.requests`, saying as it takes the road
//! what it can do, and answers each request by `window.answer`. All need
//! [`crate::Right::Run`], so no Agent holds or answers them.
//!
//! Many windows hold the road at once, one for each session that holds
//! `window.requests`: a desktop window, a browser tab at the machine's
//! door, the phone. A window says by `window.touched` that its Person
//! touched it, and that marks only the session that calls it, at the
//! engine's time. A window is its Person's, and a request goes only to a
//! window of the Person it is for (#3375): the one touched last among
//! theirs that can do what it needs, else the newest that can. Only the
//! window it went to answers it. It goes to one
//! window only: one that stops hearing refuses what it was asked, which
//! may have been done, and no other is asked in its place. Nothing here
//! is kept: a request lives while its asker waits, and a touch in memory.

use crate::access::Members;
use crate::{DeviceId, Nothing, Participant, PersonId, ProjectId, Refusal, Stream};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use ts_rs::TS;

/// How many requests wait to be written to the window before an asker
/// waits too.
const QUEUE: usize = 64;

tokio::task_local! {
    /// The session a call or stream runs in, which the API's session sets
    /// around each one (`api::session`).
    pub(crate) static SESSION: Session;
}

/// What a call or stream knows of the session it runs in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Session {
    /// A window touched is the one that says so, and names none. This v7
    /// UUID is the one what the session writes keeps in its source (ADR
    /// 0190).
    pub(crate) id: uuid::Uuid,
    /// The device whose key opened it, at the door: none on this machine.
    pub(crate) device: Option<DeviceId>,
    /// Its hello said it is a program the Person runs on this machine, as
    /// `banda`: what it does that names no device is done where they are
    /// ([`Window::at`]). A claim, which grants nothing.
    pub(crate) program: bool,
}

/// What a window can do for the one who asks it, a closed list (ADR
/// 0029, decision 2, as amended 2026-12-14).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Can {
    /// Act for the Person in the window: open a Pane, go to a workspace.
    Act,
    /// Drive a tab of Banda's browser, which only the desktop window that
    /// holds its Chromium can.
    Browser,
}

/// What a window says as it takes the road: what it can do. A window
/// that says nothing, as one from before, can do both.
#[derive(Debug, Default, TS, schemars::JsonSchema)]
#[ts(export)]
pub(crate) struct Holding {
    #[ts(optional)]
    can: Option<Vec<Can>>,
}

/// Read from `null` too, as a caller that takes nothing sends.
impl<'de> Deserialize<'de> for Holding {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Given {
            #[serde(default)]
            can: Option<Vec<Can>>,
        }
        let given = Option::<Given>::deserialize(deserializer)?;
        Ok(Holding {
            can: given.and_then(|given| given.can),
        })
    }
}

/// One thing a module asks the window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WindowRequest {
    /// What `window.answer` names it by.
    #[ts(type = "number")]
    pub id: u64,
    /// What is asked, under its module's name: `notes.show`.
    pub method: String,
    /// The Project the asking call runs in.
    pub project: ProjectId,
    /// Who made the call that asks.
    pub by: Participant,
    #[serde(default)]
    pub params: Value,
    /// How long the asking call waits, in milliseconds: past it, the
    /// window may stop what it does, as no one hears the answer.
    #[ts(type = "number")]
    pub within: u64,
}

/// The window's answer to one request: what it gives, or why not.
#[derive(Clone, Debug, Deserialize, Serialize, TS, schemars::JsonSchema)]
#[ts(export)]
pub(crate) struct WindowAnswer {
    #[ts(type = "number")]
    pub(crate) request: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) ok: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) error: Option<Refusal>,
}

type Answered = oneshot::Sender<Result<Value, Refusal>>;

/// A window that holds the road: its Person, its session, what it can
/// do, when its Person last touched it, and what it was asked and has not
/// answered.
/// Dropped as it stops hearing, it refuses those: their askers hear their
/// answers will not come.
struct Holder {
    person: PersonId,
    session: Option<uuid::Uuid>,
    /// The device it is at; none for this machine's own window.
    device: Option<DeviceId>,
    can: Vec<Can>,
    touched: Option<Instant>,
    send: mpsc::Sender<Value>,
    waiting: HashMap<u64, Answered>,
}

impl Holder {
    /// Whether it is `whose`'s, by the name this machine knows its Person
    /// by now, which a network joined may have changed since it held.
    fn is(&self, members: &Members, whose: PersonId) -> bool {
        members.named(self.person) == whose
    }
}

#[derive(Default)]
struct State {
    /// The oldest first.
    holders: Vec<Holder>,
    /// The ID of the next request.
    next: u64,
}

impl State {
    /// The windows that hear still: one that stopped leaves, and what it
    /// was asked is refused.
    fn hearing(&mut self) -> &mut Vec<Holder> {
        self.holders.retain(|holder| !holder.send.is_closed());
        &mut self.holders
    }

    /// The window of `whose` that can do `need` and hears still, touched
    /// last, else the newest: a touch outranks none.
    fn front(&mut self, members: &Members, whose: PersonId, need: Can) -> Option<&mut Holder> {
        (self.hearing().iter_mut().enumerate())
            .filter(|(_, holder)| holder.is(members, whose) && holder.can.contains(&need))
            .max_by_key(|(at, holder)| (holder.touched, *at))
            .map(|(_, holder)| holder)
    }
}

/// The road: who holds it, and what waits for an answer; and the
/// machine's members, who say whose each window is.
pub(crate) struct Window(Mutex<State>, Arc<Members>);

/// The window, which calls its own methods, never asks strictly (ADR
/// 0171, decision 4).
impl crate::methods::Reads for Participant {}

crate::methods! {
    Window(Participant) as "WindowMethods" in "./" {
        /// What modules ask the window, one request a piece, for the
        /// window that runs as the Person, which says what it can do. A
        /// window takes it beside the others that hold it; its own
        /// session's earlier hold ends.
        // It needs Run, and only listens: a window takes it again on each
        // connection.
        stream requests(Holding) -> WindowRequest, Run, read;
        /// The window's answer to a request it heard.
        call answer(WindowAnswer) -> (), Run;
        /// The Person touched the window of this session, which holds the
        /// road: a request that shows them something comes here first.
        call touched(Nothing) -> (), Run;
    }
}

/// The session a call runs in, if any.
fn session() -> Option<uuid::Uuid> {
    SESSION.try_with(|session| session.id).ok()
}

fn not_open() -> Refusal {
    Refusal::conflict("Banda's window is not open.")
}

fn closed() -> Refusal {
    Refusal::may_have_run(
        "Banda's window closed before it answered. What was asked may have been done.",
    )
}

fn late(within: Duration) -> Refusal {
    Refusal::may_have_run(format!(
        "Banda's window did not answer within {} s. What was asked may have been done.",
        within.as_secs_f64()
    ))
}

impl Window {
    pub(crate) fn of(members: Arc<Members>) -> Window {
        Window(Mutex::default(), members)
    }

    /// The Person a window's call is made by, by the name this machine
    /// knows them by. `Run` lets no one else here.
    fn person(&self, by: Participant) -> Result<PersonId, Refusal> {
        let Participant::Person(person) = by else {
            return Err(Refusal::forbidden(
                "Only a Person's window holds the road to it.",
            ));
        };
        Ok(self.1.named(person))
    }

    pub(crate) async fn call(
        &self,
        by: Participant,
        name: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        self.dispatch(by, name, params).await
    }

    pub(crate) async fn stream(
        &self,
        by: Participant,
        name: &str,
        params: Value,
    ) -> Result<Stream, Refusal> {
        self.dispatch_stream(by, name, params).await
    }

    async fn requests(&self, by: Participant, holding: Holding) -> Result<Stream, Refusal> {
        let person = self.person(by)?;
        let (send, hear) = mpsc::channel(QUEUE);
        let session = SESSION.try_with(|session| *session).ok();
        let device = session.and_then(|session| session.device);
        let session = session.map(|session| session.id);
        let can = holding.can.unwrap_or_else(|| vec![Can::Act, Can::Browser]);
        let mut state = self.0.lock().unwrap();
        let holders = state.hearing();
        holders.retain(|holder| session.is_none() || holder.session != session);
        holders.push(Holder {
            person,
            session,
            device,
            can,
            touched: None,
            send,
            waiting: HashMap::new(),
        });
        Ok(hear)
    }

    async fn touched(&self, _: Participant, _: Nothing) -> Result<(), Refusal> {
        let none = || {
            Refusal::conflict(
                "This session holds no road to a window: only a window that hears window.requests says it was touched.",
            )
        };
        let session = session().ok_or_else(none)?;
        let mut state = self.0.lock().unwrap();
        let holder = (state.hearing().iter_mut()).find(|holder| holder.session == Some(session));
        holder.ok_or_else(none)?.touched = Some(Instant::now());
        Ok(())
    }

    async fn answer(&self, by: Participant, answer: WindowAnswer) -> Result<(), Refusal> {
        let (person, session) = (self.person(by)?, session());
        // Only the window the request went to answers it; to any other it
        // is as unknown as one that never was.
        let answered = (self.0.lock().unwrap().holders.iter_mut())
            .filter(|holder| holder.is(&self.1, person) && holder.session == session)
            .find_map(|holder| holder.waiting.remove(&answer.request));
        let answered = answered.ok_or_else(|| {
            Refusal::not_found(format!(
                "No request {} waits for an answer: it was answered, or its time ran out.",
                answer.request
            ))
        })?;
        let _ = answered.send(match answer.error {
            Some(refusal) => Err(refusal),
            None => Ok(answer.ok.unwrap_or(Value::Null)),
        });
        Ok(())
    }

    /// Whether a window that can do `need` holds the road and hears it
    /// still: anyone's, or with `by`, one of the Person it stands as
    /// ([`Members::own`]), whom [`Window::ask`] would ask.
    pub(crate) fn open(&self, need: Can, by: Option<&Participant>) -> bool {
        let Ok(whose) = by.map(|by| self.1.own(by)).transpose() else {
            return false;
        };
        let mut state = self.0.lock().unwrap();
        state.hearing().iter().any(|holder| {
            holder.can.contains(&need) && whose.is_none_or(|whose| holder.is(&self.1, whose))
        })
    }

    /// Where the Person is, for a call of a program they run on this
    /// machine ([`Session::program`]), as `banda`: the device of their
    /// window that can act, the one [`Window::ask`] would ask. None for
    /// any other call, for an Agent's, and where that window is this
    /// machine's own or none holds the road.
    pub(crate) fn at(&self, by: &Participant) -> Option<DeviceId> {
        let program = SESSION.try_with(|session| session.program);
        if !program.unwrap_or(false) {
            return None;
        }
        let whose = self.person(*by).ok()?;
        let mut state = self.0.lock().unwrap();
        state.front(&self.1, whose, Can::Act)?.device
    }

    /// Asks the one window that can do `need` of the Person `by` stands as
    /// ([`Members::own`]), touched last or else the newest, and waits for
    /// its answer, at most `within`. Refused where `by`'s Person is not
    /// known, with no window asked.
    pub(crate) async fn ask(
        &self,
        need: Can,
        method: String,
        project: ProjectId,
        by: Participant,
        params: Value,
        within: Duration,
    ) -> Result<Value, Refusal> {
        let whose = self.1.own(&by)?;
        let (id, send, answer) = {
            let mut state = self.0.lock().unwrap();
            let id = state.next;
            state.next += 1;
            let holder = state.front(&self.1, whose, need).ok_or_else(not_open)?;
            let (answered, answer) = oneshot::channel();
            holder.waiting.insert(id, answered);
            (id, holder.send.clone(), answer)
        };
        let request = WindowRequest {
            id,
            method,
            project,
            by,
            params,
            within: u64::try_from(within.as_millis()).unwrap_or(u64::MAX),
        };
        let asked = async {
            let request = crate::methods::answer(request)?;
            send.send(request).await.map_err(|_| closed())?;
            tokio::select! {
                answer = answer => answer.map_err(|_| closed())?,
                // A window that stops hearing will not answer.
                () = send.closed() => Err(closed()),
            }
        };
        let answered = tokio::time::timeout(within, asked).await;
        for holder in &mut self.0.lock().unwrap().holders {
            // A window that let it go unanswered, as one whose connection
            // went dead unseen, loses its touch: the next goes elsewhere.
            if holder.waiting.remove(&id).is_some() && answered.is_err() {
                holder.touched = None;
            }
        }
        answered.unwrap_or_else(|_| Err(late(within)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Code, PersonId};
    use serde_json::json;
    use std::sync::Arc;
    use tokio::task::JoinHandle;

    const SOON: Duration = Duration::from_secs(5);

    /// The Person whose windows these are; another's is Bob's.
    static ANN: std::sync::LazyLock<PersonId> = std::sync::LazyLock::new(PersonId::new);

    /// The road of a machine whose one member is Ann; Bob, no member,
    /// is named by his own ID.
    fn road() -> Window {
        Window::of(Arc::new(Members::of(*ANN)))
    }

    fn person() -> Participant {
        Participant::Person(*ANN)
    }

    async fn ask(window: &Window, within: Duration) -> Result<Value, Refusal> {
        asked(window, Can::Act, within).await
    }

    async fn asked(window: &Window, need: Can, within: Duration) -> Result<Value, Refusal> {
        let params = json!({ "tab": "a" });
        let by = person();
        (window.ask(
            need,
            "notes.show".into(),
            ProjectId::new(),
            by,
            params,
            within,
        ))
        .await
    }

    /// Asks the window from a task of its own, as a module's call does.
    fn asking(window: &Arc<Window>) -> JoinHandle<Result<Value, Refusal>> {
        asking_for(window, Can::Act)
    }

    fn asking_for(window: &Arc<Window>, need: Can) -> JoinHandle<Result<Value, Refusal>> {
        let window = window.clone();
        tokio::spawn(async move { asked(&window, need, SOON).await })
    }

    /// A session of this machine's, as the API's: by its number.
    fn on(session: u128) -> Session {
        let id = uuid::Uuid::from_u128(session);
        Session {
            id,
            device: None,
            program: false,
        }
    }

    async fn hold(window: &Window) -> Stream {
        (window.stream(person(), "requests", Value::Null).await).unwrap()
    }

    /// Holds the road in `session`, as a window that can do `can`.
    async fn hold_in(window: &Window, session: u128, can: &[Can]) -> Stream {
        let holding = json!({ "can": can });
        let held = window.stream(person(), "requests", holding);
        (SESSION.scope(on(session), held).await).unwrap()
    }

    async fn touch(window: &Window, session: u128) -> Result<Value, Refusal> {
        let touched = window.call(person(), "touched", Value::Null);
        SESSION.scope(on(session), touched).await
    }

    async fn heard(hear: &mut Stream) -> WindowRequest {
        serde_json::from_value(hear.recv().await.unwrap()).unwrap()
    }

    /// Answers `request` from `session`, or from none, as Ann.
    async fn reply(
        window: &Window,
        session: Option<u128>,
        request: u64,
        ok: Option<Value>,
    ) -> Result<Value, Refusal> {
        let error = None;
        let answer = json!(WindowAnswer { request, ok, error });
        let answered = window.call(person(), "answer", answer);
        match session {
            Some(session) => SESSION.scope(on(session), answered).await,
            None => answered.await,
        }
    }

    #[tokio::test]
    async fn with_no_window_the_ask_is_refused_at_once() {
        let window = road();
        assert_eq!(ask(&window, SOON).await, Err(not_open()));
    }

    #[tokio::test]
    async fn the_window_hears_a_request_and_its_answer_comes_back() {
        let window = Arc::new(road());
        let mut hear = hold(&window).await;
        let asking = asking(&window);
        let asked = heard(&mut hear).await;
        assert_eq!(asked.method, "notes.show");
        assert_eq!(asked.params, json!({ "tab": "a" }));
        let ok = json!({ "tree": "- button" });
        reply(&window, None, asked.id, Some(ok.clone()))
            .await
            .unwrap();
        assert_eq!(asking.await.unwrap(), Ok(ok));
        let again = reply(&window, None, asked.id, None).await.unwrap_err();
        assert_eq!(again.code, Code::NotFound, "an answer counts once");
    }

    #[tokio::test]
    async fn a_refusal_from_the_window_is_the_askers() {
        let window = Arc::new(road());
        let mut hear = hold(&window).await;
        let asking = asking(&window);
        let asked = heard(&mut hear).await;
        let refusal = Refusal::not_found("There is no such tab.");
        let answer = WindowAnswer {
            request: asked.id,
            ok: None,
            error: Some(refusal.clone()),
        };
        (window.call(person(), "answer", json!(answer)).await).unwrap();
        assert_eq!(asking.await.unwrap(), Err(refusal));
    }

    #[tokio::test]
    async fn a_late_answer_is_refused_and_says_it_may_have_run() {
        let window = road();
        let _hear = hold(&window).await;
        let refusal = ask(&window, Duration::from_millis(20)).await.unwrap_err();
        assert_eq!(refusal.code, Code::MayHaveRun);
        assert!(refusal.message.contains("may have been done"));
    }

    #[tokio::test]
    async fn the_window_touched_last_hears_and_one_touched_none_the_newest() {
        let window = Arc::new(road());
        let mut desk = hold_in(&window, 1, &[Can::Act, Can::Browser]).await;
        let mut phone = hold_in(&window, 2, &[Can::Act]).await;
        let newest = asking(&window);
        reply(&window, Some(2), heard(&mut phone).await.id, None)
            .await
            .unwrap();
        assert_eq!(
            newest.await.unwrap(),
            Ok(Value::Null),
            "none touched: the newest"
        );
        touch(&window, 1).await.unwrap();
        let first = asking(&window);
        reply(&window, Some(1), heard(&mut desk).await.id, None)
            .await
            .unwrap();
        assert_eq!(first.await.unwrap(), Ok(Value::Null), "the desk, touched");
        touch(&window, 2).await.unwrap();
        let then = asking(&window);
        reply(&window, Some(2), heard(&mut phone).await.id, None)
            .await
            .unwrap();
        assert_eq!(
            then.await.unwrap(),
            Ok(Value::Null),
            "the phone, touched since"
        );
    }

    #[tokio::test]
    async fn two_touches_leave_the_road_as_one_does() {
        let window = Arc::new(road());
        let mut desk = hold_in(&window, 1, &[Can::Act]).await;
        let mut phone = hold_in(&window, 2, &[Can::Act]).await;
        touch(&window, 1).await.unwrap();
        touch(&window, 1).await.unwrap();
        let holders = |window: &Window| {
            let state = window.0.lock().unwrap();
            let held = state.holders.iter();
            held.map(|holder| {
                (
                    holder.session.map(|session| session.as_u128()),
                    holder.touched.is_some(),
                )
            })
            .collect::<Vec<_>>()
        };
        assert_eq!(holders(&window), [(Some(1), true), (Some(2), false)]);
        let asked = asking(&window);
        reply(&window, Some(1), heard(&mut desk).await.id, None)
            .await
            .unwrap();
        assert_eq!(
            asked.await.unwrap(),
            Ok(Value::Null),
            "the desk, as after one"
        );
        assert!(phone.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_request_goes_to_the_window_that_can_whoever_was_touched() {
        let window = Arc::new(road());
        let mut desk = hold_in(&window, 1, &[Can::Act, Can::Browser]).await;
        let _phone = hold_in(&window, 2, &[Can::Act]).await;
        touch(&window, 2).await.unwrap();
        let tab = asking_for(&window, Can::Browser);
        reply(&window, Some(1), heard(&mut desk).await.id, None)
            .await
            .unwrap();
        assert_eq!(tab.await.unwrap(), Ok(Value::Null));
        drop(desk);
        let none = asked(&window, Can::Browser, SOON).await.unwrap_err();
        assert_eq!(none, not_open(), "the phone has no browser");
    }

    #[tokio::test]
    async fn a_request_is_never_asked_again_of_another_window() {
        let window = Arc::new(road());
        let mut desk = hold_in(&window, 1, &[Can::Act, Can::Browser]).await;
        let mut phone = hold_in(&window, 2, &[Can::Act]).await;
        let asked = asking(&window);
        heard(&mut phone).await;
        drop(phone);
        assert_eq!(asked.await.unwrap(), Err(closed()), "it may have run");
        assert!(desk.try_recv().is_err(), "and the desk is not asked it");
    }

    #[tokio::test]
    async fn a_window_that_lets_a_request_go_unanswered_loses_its_touch() {
        let window = Arc::new(road());
        let mut dead = hold_in(&window, 1, &[Can::Act]).await;
        touch(&window, 1).await.unwrap();
        let mut again = hold_in(&window, 2, &[Can::Act]).await;
        let short = Duration::from_millis(50);
        assert_eq!(ask(&window, short).await, Err(late(short)));
        heard(&mut dead).await;
        let next = asking(&window);
        reply(&window, Some(2), heard(&mut again).await.id, None)
            .await
            .unwrap();
        assert_eq!(next.await.unwrap(), Ok(Value::Null), "the newest hears it");
    }

    #[tokio::test]
    async fn only_the_session_that_holds_the_road_says_it_was_touched() {
        let window = road();
        let _desk = hold_in(&window, 1, &[Can::Act]).await;
        let refused = touch(&window, 2).await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict);
        let outside = window.call(person(), "touched", Value::Null).await;
        assert_eq!(
            outside.unwrap_err().code,
            Code::Conflict,
            "no session, none touched"
        );
        touch(&window, 1).await.unwrap();
    }

    #[tokio::test]
    async fn a_session_that_takes_the_road_again_ends_its_own_earlier_hold() {
        let window = Arc::new(road());
        let mut old = hold_in(&window, 1, &[Can::Act]).await;
        let first = asking(&window);
        heard(&mut old).await;
        let mut new = hold_in(&window, 1, &[Can::Act]).await;
        assert_eq!(first.await.unwrap(), Err(closed()));
        assert_eq!(old.recv().await, None, "the old hold stops hearing");
        let second = asking(&window);
        reply(&window, Some(1), heard(&mut new).await.id, None)
            .await
            .unwrap();
        assert_eq!(second.await.unwrap(), Ok(Value::Null));
    }

    #[tokio::test]
    async fn a_window_that_stops_hearing_refuses_what_it_was_asked() {
        let window = Arc::new(road());
        let mut hear = hold(&window).await;
        let asking = asking(&window);
        heard(&mut hear).await;
        drop(hear);
        assert_eq!(asking.await.unwrap(), Err(closed()));
        assert_eq!(ask(&window, SOON).await, Err(not_open()));
    }

    #[tokio::test]
    async fn a_request_for_ann_never_reaches_bobs_window_though_he_touched_it_last() {
        let window = Arc::new(road());
        let mut anns = hold_in(&window, 1, &[Can::Act]).await;
        let bob = Participant::Person(PersonId::new());
        let held = window.stream(bob, "requests", json!({ "can": [Can::Act] }));
        let mut bobs = (SESSION.scope(on(2), held).await).unwrap();
        let touched = window.call(bob, "touched", Value::Null);
        (SESSION.scope(on(2), touched).await).unwrap();
        let asked = asking(&window);
        let request = heard(&mut anns).await.id;
        assert!(
            bobs.try_recv().is_err(),
            "Bob's window hears nothing of Ann's"
        );
        // Bob's window, nor any of Ann's sessions it was not sent to,
        // answers it: to them it is no request.
        let answer = json!(WindowAnswer {
            request,
            ok: None,
            error: None
        });
        let bobs_answer = window.call(bob, "answer", answer);
        let refused = SESSION.scope(on(2), bobs_answer).await;
        assert_eq!(refused.unwrap_err().code, Code::NotFound);
        let elsewhere = reply(&window, Some(3), request, None).await;
        assert_eq!(elsewhere.unwrap_err().code, Code::NotFound);
        assert!(!asked.is_finished(), "Ann still waits for her own window");
        reply(&window, Some(1), request, None).await.unwrap();
        assert_eq!(asked.await.unwrap(), Ok(Value::Null));
        drop(anns);
        let none = ask(&window, SOON).await;
        assert_eq!(none, Err(not_open()), "Bob's window is no window of Ann's");
        assert!(!window.open(Can::Act, Some(&person())), "none of Ann's");
        assert!(window.open(Can::Act, Some(&bob)), "Bob's");
        assert!(window.open(Can::Act, None), "anyone's");
    }

    #[tokio::test]
    async fn a_program_of_the_person_is_at_the_device_of_their_window_touched_last() {
        let window = road();
        let at = |program: bool, by: Participant| {
            let session = Session { program, ..on(9) };
            SESSION.sync_scope(session, || window.at(&by))
        };
        assert_eq!(at(true, person()), None, "no window holds the road: here");
        let _desk = hold_in(&window, 1, &[Can::Act, Can::Browser]).await;
        let tab = DeviceId::new();
        let held = window.stream(person(), "requests", json!({ "can": [Can::Act] }));
        let at_tab = Session {
            device: Some(tab),
            ..on(2)
        };
        let _tab = (SESSION.scope(at_tab, held).await).unwrap();
        assert_eq!(
            at(true, person()),
            Some(tab),
            "none touched: the newest, the tab"
        );
        touch(&window, 1).await.unwrap();
        assert_eq!(
            at(true, person()),
            None,
            "the desk touched: this machine's own window"
        );
        touch(&window, 2).await.unwrap();
        assert_eq!(at(true, person()), Some(tab), "the tab touched since");
        // `program` grants nothing: a window's own page, and a CLI from
        // before, which say nothing, stay here; an Agent's that says it
        // stays where an Agent is.
        assert_eq!(
            at(false, person()),
            None,
            "a window's own page, an older CLI: here"
        );
        let agent = Participant::Agent(crate::AgentId::new());
        assert_eq!(at(true, agent), None, "an Agent's call places as it did");
        // Bob's window, at a device of his and touched last, is never Ann's.
        let bob = Participant::Person(PersonId::new());
        let held = window.stream(bob, "requests", Value::Null);
        let his = Session {
            device: Some(DeviceId::new()),
            ..on(3)
        };
        let _bobs = (SESSION.scope(his, held).await).unwrap();
        let touched = window.call(bob, "touched", Value::Null);
        (SESSION.scope(on(3), touched).await).unwrap();
        assert_eq!(at(true, person()), Some(tab), "Ann's tab still");
    }

    #[tokio::test]
    async fn only_a_person_holds_the_road() {
        let window = road();
        let agent = Participant::Agent(crate::AgentId::new());
        let refused = window.stream(agent, "requests", Value::Null).await;
        assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    }
}
