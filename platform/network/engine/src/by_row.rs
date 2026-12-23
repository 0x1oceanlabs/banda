//! A hold's last road, by this machine's own ssh, to a row of `hosts.toml`
//! a window brings (`bringing.rs`): when ssh goes, beside the hold's other
//! roads (`holding.rs`), and what a go of it comes to.

use crate::bringing::{Brought, Not, SSH_FIRST, Waits, row_of};
use crate::going::{Gone, HELD_LONG, Hello, Left, Reach, Welcomed};
use crate::holding::Held;
use crate::ssh::{Line, Signs};
use crate::{Paired, Seed};
use banda_kernel::{Code, DeviceId, Refusal};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};

/// How long the machine's door and relay are asked before ssh is started
/// beside them, as the tailnet often answers first.
const OTHERS_FIRST: Duration = Duration::from_secs(3);

/// What a window that brings a machine asks of its hold: ssh, by its row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Wanted {
    /// The row's name; empty where no window asks for ssh.
    name: String,
    /// Counts the asks: each has ssh go now, past its wait.
    asks: u64,
    /// Those of them to start an engine that stopped there as asked.
    starts: u64,
    /// The port of its door there, where a go just heard it.
    port: Option<u16>,
}

impl Wanted {
    /// Ssh asked for by row `name`: to start an engine that stopped there
    /// as asked where `start`, and with its door's `port` there where a go
    /// just heard it.
    pub(crate) fn of(name: &str, start: bool, port: Option<u16>) -> Wanted {
        Wanted {
            name: name.to_owned(),
            asks: 1,
            starts: u64::from(start),
            port,
        }
    }

    /// `now` asked of a hold beside what `self` did.
    pub(crate) fn and(&mut self, now: Wanted) {
        self.name = now.name;
        self.asks += now.asks;
        self.starts += now.starts;
        self.port = now.port.or(self.port);
    }
}

/// The door answered over the ssh forward. Both answers end the go.
pub(crate) enum Came {
    Live {
        /// The ID its door let this device in as.
        device: DeviceId,
        line: Line,
        session: Box<dyn Welcomed>,
    },
    Revoked {
        /// The ID ssh said hello as first, and when its door was asked.
        device: DeviceId,
        asked: Instant,
        why: String,
    },
}

/// A hold's last road, by this machine's own ssh: asked where its door and
/// its relay do not answer, beside them, as ssh may wait for the Person.
/// Its waits are its own, 2 s doubling to a minute.
pub(crate) struct ByRow {
    pub(crate) paired: Paired,
    pub(crate) doors: Arc<dyn Hello>,
    pub(crate) host_key: String,
    pub(crate) seed: Seed,
    wanted: watch::Receiver<Wanted>,
    /// The asks that were taken, and those of them to start it.
    asks: u64,
    starts: u64,
    /// A go starts an engine stopped there as asked, until it was live.
    start: bool,
    /// The line it was live by, for the next go ([`ByRow::keeps`]).
    line: Option<Line>,
    /// The port of its door there, as a go just heard it, for the first go.
    port: Option<u16>,
    /// The next go pairs the window there anew.
    pairs: bool,
    /// The Person asked to go now, which the hold takes ([`ByRow::asked`]).
    asked: bool,
    going: Option<Going>,
    /// What it last came to: none before its first go ended.
    word: Option<Held>,
    waits: Waits,
    /// When it goes next; none until the Person starts it.
    due: Option<Instant>,
    /// Whether `due` is only the others' time before it.
    others_first: bool,
    /// The ID a window had handed as the last go started.
    handed: Option<DeviceId>,
}

/// A go by ssh on its way, ended as it drops.
struct Going {
    task: JoinHandle<Result<Came, Not>>,
    link: watch::Receiver<Option<String>>,
}

impl Drop for Going {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl ByRow {
    pub(crate) fn new(
        paired: Paired,
        doors: Arc<dyn Hello>,
        host_key: String,
        seed: Seed,
        wanted: watch::Receiver<Wanted>,
    ) -> Self {
        let Wanted {
            asks, starts, port, ..
        } = *wanted.borrow();
        let handed = handed_now(&paired, &seed, &host_key);
        Self {
            paired,
            doors,
            host_key,
            seed,
            wanted,
            asks,
            starts,
            start: starts > 0,
            line: None,
            port,
            pairs: false,
            asked: false,
            going: None,
            word: None,
            waits: Waits::default(),
            due: Some(Instant::now() + OTHERS_FIRST),
            others_first: true,
            handed,
        }
    }

    /// Whether a window brings the machine so.
    pub(crate) fn wants(&self) -> bool {
        !self.wanted.borrow().name.is_empty()
    }

    /// What the window hears when no road is live. A door's refusal
    /// stands if ssh could not reach the machine. Where both refuse,
    /// keep the signed removal, which a new invitation ends (#5056).
    pub(crate) fn says(&self, held: Held) -> Held {
        // After the forward confirmed a removal there is no ssh in
        // progress. A later change of record still says the refusal.
        if !self.wants() || (self.word.is_none() && self.due.is_none()) {
            return held;
        }
        let word = self
            .word
            .clone()
            .unwrap_or_else(|| Held::of(Reach::Connecting));
        match (&held.reach, &word.reach) {
            (Reach::Refused { .. }, Reach::Away { .. }) if !word.stopped => held,
            (Reach::Refused { code, .. }, Reach::Refused { .. }) if *code == Code::Revoked => held,
            _ => Held {
                why: held.why,
                ..word
            },
        }
    }

    /// Whether the Person asked to go there now since this was last asked.
    pub(crate) fn asked(&mut self) -> bool {
        std::mem::take(&mut self.asked)
    }

    /// The hold goes anew: where another ID was handed since ssh's last go
    /// started, ssh goes beside it too, though it sleeps or waits long
    /// since its door or the login refused the last one (#5208).
    pub(crate) fn goes_again(&mut self) {
        if self.going.is_none() && self.handed_now() != self.handed {
            let soon = Instant::now() + OTHERS_FIRST;
            self.others_first = true;
            self.due = Some(self.due.map_or(soon, |due| due.min(soon)));
        }
    }

    fn handed_now(&self) -> Option<DeviceId> {
        handed_now(&self.paired, &self.seed, &self.host_key)
    }

    /// The door and the relay came to nothing: ssh waits for them no more,
    /// and pairs the window there anew where its door refused it.
    pub(crate) fn others_ended(&mut self, refused: bool) {
        self.pairs |= refused;
        if std::mem::take(&mut self.others_first) {
            self.due = Some(Instant::now());
        }
    }

    /// Keeps `line` for the next go, as the hold goes anew, its record here
    /// changed, or the door there closed its session: what the page asks
    /// there meanwhile, as Add's, is not cut (#3352), and no ssh starts.
    pub(crate) fn keeps(&mut self, line: Line) {
        self.line = Some(line);
    }

    /// A road of the hold ended as `word`, or with none to say as the hold
    /// goes anew at once, after `lasted`, ssh's own or another: ssh waits
    /// its time, or the others', before it goes; with a line kept, not the
    /// first time.
    pub(crate) fn lost(&mut self, word: Option<Held>, lasted: Duration, own: bool) {
        if lasted >= HELD_LONG {
            self.waits = Waits::default();
        }
        // An ask to start it was answered as it was live: one it stops as
        // asked after that stays stopped.
        Wanted {
            asks: self.asks,
            starts: self.starts,
            ..
        } = *self.wanted.borrow();
        (self.start, self.asked) = (false, false);
        let kept = self.line.is_some();
        let wait = match own {
            _ if kept && word.is_none() => Duration::ZERO,
            true => match self.waits.next() {
                SSH_FIRST if kept => Duration::ZERO,
                wait => wait,
            },
            false => OTHERS_FIRST,
        };
        self.word = word;
        self.others_first = !own;
        self.due = Some(Instant::now() + wait);
    }

    /// Its go ended with a removal, and the hold went on by a pairing
    /// handed since, to `went`. Where that is neither live nor refused, ssh
    /// goes again too: after its wait, or at once as the Person asked
    /// meanwhile; and what it came to is said until then.
    pub(crate) fn goes_on(&mut self, went: &Result<Left, Refusal>) {
        let reach = match went {
            Ok((Reach::Live { .. } | Reach::Refused { .. }, _)) => return,
            Ok((reach, _)) => reach.clone(),
            Err(no) => Reach::Away {
                why: no.message.clone(),
            },
        };
        self.word = Some(Held::of(reach));
        self.due = Some(Instant::now() + self.waits.next());
    }

    /// Lets go of a go on its way: another road is live.
    pub(crate) fn rests(&mut self) {
        (self.going, self.line) = (None, None);
    }

    /// A go by ssh that waits for the Person, for a test of what the hold
    /// does meanwhile.
    #[cfg(test)]
    pub(crate) fn pends(&mut self) {
        let task = tokio::spawn(std::future::pending());
        let link = watch::channel(Some("https://login.tailscale.com/a/1".to_owned())).1;
        self.others_first = false;
        self.going = Some(Going { task, link });
    }

    /// A go by ssh that comes to `came`, for a test of what the hold does
    /// after it.
    #[cfg(test)]
    pub(crate) fn comes(&mut self, came: Came) {
        self.handed = self.handed_now();
        let task = tokio::spawn(std::future::ready(Ok(came)));
        let link = watch::channel(None).1;
        self.others_first = false;
        self.going = Some(Going { task, link });
    }

    /// Waits for what ssh comes to next: a session there, or none as its
    /// word changed, or the Person asked. It may be let go of midway: a go
    /// on its way goes on. It never comes to anything where no window asked
    /// for ssh.
    pub(crate) async fn next(&mut self) -> Option<Came> {
        loop {
            let Wanted { asks, starts, .. } = *self.wanted.borrow_and_update();
            if asks > self.asks {
                self.start |= starts > self.starts;
                (self.asks, self.starts) = (asks, starts);
                // One asked for now, past its wait.
                if !self.others_first {
                    self.due = Some(Instant::now());
                }
                self.asked = true;
                // A link the Person is to sign in by stands: that ssh goes on.
                let link = (self.going.as_ref()).and_then(|going| going.link.borrow().clone());
                let word = link.map(|link| Held::signs_in(Some(link)));
                if std::mem::replace(&mut self.word, word).is_some() {
                    return None;
                }
            }
            if !self.wants() {
                hears(&mut self.wanted).await;
            } else if let Some(going) = &mut self.going {
                tokio::select! {
                    ended = &mut going.task => {
                        self.going = None;
                        let ended = ended.unwrap_or_else(|error| {
                            Err(Not::Away(format!("the go by ssh broke: {error}")))
                        });
                        return self.ended(ended);
                    }
                    Ok(()) = going.link.changed() => {
                        self.word = Some(Held::signs_in(going.link.borrow_and_update().clone()));
                        return None;
                    }
                    () = hears(&mut self.wanted) => {}
                }
            } else if let Some(due) = self.due {
                tokio::select! {
                    () = sleep_until(due) => self.goes(),
                    () = hears(&mut self.wanted) => {}
                }
            } else {
                hears(&mut self.wanted).await;
            }
        }
    }

    /// Starts a go by ssh, beside whatever the hold does.
    fn goes(&mut self) {
        self.others_first = false;
        let handed = self.handed_now();
        // An ID handed since is no more the one the door refused: it is
        // said first, and the login pairs anew only where it is too.
        self.pairs &= handed == self.handed;
        self.handed = handed;
        let line = self.line.take().map(Way::Line);
        // Not for a go that starts it.
        let port = self.port.take().filter(|_| !self.start && !self.pairs);
        let (signs, link) = watch::channel(None);
        let go = Go {
            paired: self.paired.clone(),
            doors: self.doors.clone(),
            host_key: self.host_key.clone(),
            seed: self.seed.clone(),
            name: self.wanted.borrow().name.clone(),
            start: self.start,
            pairs: self.pairs,
            heard: line.or(port.map(Way::Port)),
        };
        self.going = Some(Going {
            task: tokio::spawn(async move { go.went(signs).await }),
            link,
        });
    }

    fn ended(&mut self, went: Result<Came, Not>) -> Option<Came> {
        let not = match went {
            Ok(came) => {
                (self.start, self.pairs) = (false, false);
                self.due = None;
                self.word = None;
                return Some(came);
            }
            Err(not) => not,
        };
        tracing::info!(
            machine = self.wanted.borrow().name,
            ?not,
            "ssh brought it not"
        );
        self.due = match self.waits.after(&not) {
            Some(wait) => Some(Instant::now() + wait),
            // Started meanwhile by the Person, or not until then.
            None => self.start.then(Instant::now),
        };
        self.word = Some(not.held());
        None
    }
}

/// The ID a window handed `seed`'s device for the machine of `host_key`.
fn handed_now(paired: &Paired, seed: &Seed, host_key: &str) -> Option<DeviceId> {
    let handed = paired.handed_to(&seed.secret().public(), host_key);
    handed.map(|one| one.device)
}

/// Waits until what is asked of ssh changes; for ever where no window can
/// ask any more.
async fn hears(wanted: &mut watch::Receiver<Wanted>) {
    if wanted.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// One go by ssh to a machine this engine holds.
struct Go {
    paired: Paired,
    doors: Arc<dyn Hello>,
    host_key: String,
    seed: Seed,
    name: String,
    start: bool,
    pairs: bool,
    /// Its Banda was just heard to run there.
    heard: Option<Way>,
}

/// What a go takes to the door there.
enum Way {
    /// A line there is to it still.
    Line(Line),
    /// A line to this port, its door's there.
    Port(u16),
}

impl Go {
    /// A line to the door there and the session its hello makes, once its
    /// Banda runs and the window is paired there. The roads that machine
    /// says it has are kept with it, so its door is asked first from then.
    async fn went(mut self, signs: Signs) -> Result<Came, Not> {
        let heard = self.heard.take();
        let Go { paired, seed, .. } = &self;
        let here = paired.ssh_here()?;
        // Whether this go paired the window there already: by a line kept
        // none did, though its door refused it on another road since.
        let mut anew = false;
        let (row, mut brought, way) = match heard.zip(paired.brought(&self.name, seed)) {
            Some((way, brought)) => (row_of(here, &self.name)?, brought, way),
            None => {
                let brings = paired.brings(&self.name, seed, self.start, self.pairs, &signs);
                let (row, brought, port) = brings.await?;
                anew = self.pairs;
                (row, brought, Way::Port(port))
            }
        };
        if brought.host_key != self.host_key {
            // What is kept of the row says so: it is held there from now on.
            return Err(Not::Away("another machine answers there now".to_owned()));
        }
        let line = match way {
            Way::Line(line) => line,
            Way::Port(port) => (row.line(here, port, &signs).await).map_err(Not::Away)?,
        };
        let mut ids = paired.ids_there(&seed.secret().public(), &brought.host_key);
        // The one the login gave comes after them, said alone; so does the
        // row's own, where its record went meanwhile.
        let mut from = 0;
        if anew || ids.is_empty() {
            from = ids.len();
            ids.push(brought.device);
        }
        let mut session = loop {
            let no = match self.welcomed(&mut brought, &ids[from..], line.port).await {
                Ok(session) => break session,
                Err(no) => no,
            };
            // Paired once more, as the login may.
            let mut why = None;
            if !matches!(no, Unwelcome::Away(_)) && !std::mem::replace(&mut anew, true) {
                let host_key = self.host_key.clone();
                match paired.pairs_there(here, &row, host_key, seed, &signs).await {
                    Ok(new) => {
                        from = ids.len();
                        ids.push(new.device);
                        brought = new;
                        continue;
                    }
                    // Keep the login's instructions, including how to
                    // restore a CLI. Only a signed goodbye confirms
                    // removal, never a conflict from devices add; where it
                    // signed that of one ID alone, a login that only failed
                    // is asked again.
                    Err(not) => match &no {
                        Unwelcome::Removed { each, .. }
                            if *each || matches!(not, Not::Refused(_)) =>
                        {
                            why = Some(not.why());
                        }
                        _ => return Err(not),
                    },
                }
            }
            let no = match no {
                Unwelcome::Removed { asked, said, .. } => {
                    let (device, why) = (ids[from], why.unwrap_or(said));
                    return Ok(Came::Revoked { device, asked, why });
                }
                Unwelcome::Unknown(no) | Unwelcome::Away(no) => no,
            };
            tracing::info!(machine = self.name, why = no, "no welcome through ssh");
            return Err(Not::Away(
                "its door did not answer through the forward".to_owned(),
            ));
        };
        paired.known_as(&seed.public_text(), &brought.machine(), &ids);
        paired
            .learn_roads(session.as_mut(), &brought.host_key)
            .await;
        Ok(Came::Live {
            device: brought.device,
            line,
            session,
        })
    }

    /// The session of the first of `ids` that the door on loopback `port`
    /// takes, which `row` names from then on; or why none.
    async fn welcomed(
        &self,
        row: &mut Brought,
        ids: &[DeviceId],
        port: u16,
    ) -> Result<Box<dyn Welcomed>, Unwelcome> {
        let (mut unknown, mut each) = (true, true);
        let (mut removed, mut last) = (None, String::new());
        for id in ids {
            row.device = *id;
            let (machine, asked) = (row.machine(), Instant::now());
            let hello = (self.paired).line_as(self.doors.as_ref(), &machine, &self.seed, port);
            let (gone, refused) = match hello.await {
                Ok(session) => return Ok(session),
                Err(gone) => gone,
            };
            // A member's log that is yet to confirm an ID its door took,
            // with no word of refusal, is waited for: no login makes it come.
            unknown &= refused && !matches!(gone, Gone::Away { last: None, .. });
            match gone {
                Gone::Refused(refusal) => {
                    removed.get_or_insert((asked, refusal.message));
                }
                Gone::Away { why, .. } => (each, last) = (false, why),
            }
            if !refused {
                break;
            }
        }
        Err(match removed {
            _ if !unknown => Unwelcome::Away(last),
            Some((asked, said)) => Unwelcome::Removed { asked, said, each },
            None => Unwelcome::Unknown(last),
        })
    }
}

/// Why the door took no hello over the forward, by any ID there.
#[derive(Debug, PartialEq)]
enum Unwelcome {
    /// It did not say so of each: asked again.
    Away(String),
    /// It knows none of them any more, or knows this device by another ID,
    /// as once the two became one network (#3352).
    Unknown(String),
    /// It knows none of them, and signed that one was removed: when it was
    /// asked, its words, and whether it signed so of `each`.
    Removed {
        asked: Instant,
        said: String,
        each: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bringing::REFUSED_WAITS;
    use crate::holding::tests::Roads;

    /// The last road of a hold, for which row `arc` was asked `starts`
    /// times to be started; no ssh runs here, as this engine starts none.
    fn by_row(starts: u64) -> (tempfile::TempDir, watch::Sender<Wanted>, ByRow) {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        let (wanted, wants) = watch::channel(asks(starts));
        let doors = Arc::new(NoDoors);
        let row = ByRow::new(
            paired,
            doors,
            Seed([1; 32]).public_text(),
            Seed([7; 32]),
            wants,
        );
        (dir, wanted, row)
    }

    fn asks(starts: u64) -> Wanted {
        Wanted {
            starts,
            ..Wanted::of("arc", false, Some(9))
        }
    }

    struct NoDoors;

    #[async_trait::async_trait]
    impl Hello for NoDoors {
        async fn tailnet(&self, _: &str) -> Option<Box<dyn banda_kernel::devices::Pipe>> {
            None
        }

        async fn hello(
            &self,
            _: Box<dyn banda_kernel::devices::Pipe>,
            _: &str,
            _: crate::going::Coming,
        ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
            Err(None)
        }
    }

    /// The login refused to pair it, which is asked again in ten minutes:
    /// an ID handed meanwhile is gone by soon, and said before the login
    /// is asked again.
    #[tokio::test(start_paused = true)]
    async fn an_id_handed_while_ssh_waits_long_is_gone_by_soon() {
        let (_dir, paired, seed, window) = crate::bringing::tests::at_arc();
        let row = paired.brought("arc", &seed).unwrap();
        let wants = watch::channel(asks(0)).1;
        let host_key = row.host_key.clone();
        let mut ssh = ByRow::new(paired.clone(), Arc::new(NoDoors), host_key, seed, wants);
        ssh.others_ended(true);
        assert!(ssh.ended(Err(Not::Refused("no".to_owned()))).is_none());
        let long = Instant::now() + REFUSED_WAITS;
        ssh.goes_again();
        assert_eq!((ssh.due, ssh.pairs), (Some(long), true));
        let handed = crate::Machine {
            device: DeviceId::new(),
            door: Some("https://arc.example.ts.net".to_owned()),
            ..row.machine()
        };
        let owner = crate::invited::Owner::machine();
        paired.hand(owner, window, vec![handed]).unwrap();
        ssh.goes_again();
        assert_eq!(ssh.due, Some(Instant::now() + OTHERS_FIRST));
        ssh.goes();
        assert!(!ssh.pairs);
        ssh.rests();
    }

    /// Over the forward as at the door: where the first ID is refused the
    /// other is said, and what a door signed as removed is kept (#5208).
    #[tokio::test(start_paused = true)]
    async fn ssh_says_hello_by_each_id_there_until_the_door_takes_one() {
        let removed = || Refusal::new(Code::Revoked, "Removed here.");
        let stranger = || Refusal::forbidden("Not paired here.");
        let busy = || Refusal::app_unavailable("Not now.");
        let (_dir, paired, seed, _) = crate::bringing::tests::at_arc();
        let row = paired.brought("arc", &seed).unwrap();
        let ids = [DeviceId::new(), DeviceId::new()];
        let signed = |each| Unwelcome::Removed {
            asked: Instant::now(),
            said: "Removed here.".to_owned(),
            each,
        };
        let unknown = || Unwelcome::Unknown("Not paired here.".to_owned());
        let away = || Unwelcome::Away("Not now.".to_owned());
        // What the door says, the ID it took or the last said, and why it
        // took none.
        for (says, by, no) in [
            (vec![], 0, None),
            (vec![removed()], 1, None),
            (vec![stranger()], 1, None),
            (vec![removed(), removed()], 1, Some(signed(true))),
            (vec![removed(), stranger()], 1, Some(signed(false))),
            (vec![stranger(), removed()], 1, Some(signed(false))),
            (vec![stranger(), stranger()], 1, Some(unknown())),
            // The other may be the one: asked again, not paired anew.
            (vec![removed(), busy()], 1, Some(away())),
            (vec![busy()], 0, Some(away())),
        ] {
            let door = Arc::new(Roads::says(says));
            let (mut row, go) = (row.clone(), go(&paired, &seed, door.clone()));
            let went = go.welcomed(&mut row, &ids, 9).await.err();
            assert_eq!((row.device, went), (ids[by], no));
            assert_eq!(*door.comers.lock().unwrap(), ids[..=by]);
        }
    }

    fn go(paired: &Paired, seed: &Seed, doors: Arc<dyn Hello>) -> Go {
        Go {
            paired: paired.clone(),
            doors,
            host_key: paired.brought("arc", seed).unwrap().host_key,
            seed: seed.clone(),
            name: "arc".to_owned(),
            start: false,
            pairs: false,
            heard: None,
        }
    }

    /// A member's door took an ID that its log is yet to confirm: that is
    /// waited for, whatever the door says of the other.
    #[tokio::test(start_paused = true)]
    async fn an_id_a_member_s_log_is_yet_to_confirm_is_waited_for_not_paired_anew() {
        use crate::joining::tests::{machine, pair};
        let (_dir, paired, seed) = crate::bringing::tests::here(crate::bringing::tests::ARC);
        let (_other, arc) = machine();
        crate::bringing::tests::adopt(&paired, &seed, arc.host_key_text());
        pair(&paired, &arc);
        let mut row = paired.brought("arc", &seed).unwrap();
        let ids = [row.device, DeviceId::new()];
        let removed = Refusal::new(Code::Revoked, "Removed here.");
        let door = Arc::new(Roads::takes_then_says(
            serde_json::json!(arc.entries()),
            removed,
        ));
        let go = go(&paired, &seed, door.clone());
        let no = go.welcomed(&mut row, &ids, 9).await.err().unwrap();
        assert!(matches!(no, Unwelcome::Away(_)));
        assert_eq!(*door.comers.lock().unwrap(), ids);
    }

    fn away(why: &str) -> Held {
        Not::Away(why.to_owned()).held()
    }

    #[tokio::test(start_paused = true)]
    async fn ssh_goes_after_the_other_roads_had_their_time_or_ended_and_waits_ever_longer() {
        let (_dir, _wanted, mut row) = by_row(0);
        let started = Instant::now();
        assert!(row.next().await.is_none());
        assert_eq!(started.elapsed(), OTHERS_FIRST);
        assert_eq!(row.word, Some(away("this engine starts no ssh")));
        // Then by its own waits: 2 s, 4 s, to a minute.
        for wait in [2, 4, 8, 16, 32, 60, 60] {
            let started = Instant::now();
            assert!(row.next().await.is_none());
            assert_eq!(started.elapsed(), Duration::from_secs(wait));
        }
        // Where the others came to nothing first, it goes at once.
        let (_dir, _wanted, mut row) = by_row(0);
        row.others_ended(false);
        let started = Instant::now();
        assert!(row.next().await.is_none());
        assert_eq!(started.elapsed(), Duration::ZERO);
        assert!(!row.pairs);
        row.others_ended(true);
        assert!(row.pairs, "its door refused the window: paired anew");
    }

    #[tokio::test(start_paused = true)]
    async fn the_person_s_ask_goes_past_its_wait_and_starts_one_stopped_as_asked() {
        let (_dir, wanted, mut row) = by_row(0);
        assert!(row.ended(Err(Not::Stopped)).is_none());
        assert_eq!(row.due, None, "not until the Person starts it");
        assert!(row.word.as_ref().unwrap().stopped);
        let waits = tokio::time::timeout(REFUSED_WAITS * 2, row.next()).await;
        assert!(waits.is_err(), "nothing goes there");
        wanted.send_modify(|was| was.and(asks(1)));
        row.others_first = false;
        assert!(row.next().await.is_none());
        assert!((row.asked(), row.start) == (true, true));
        assert_eq!(row.says(away("its door")).reach, Reach::Connecting);
        assert!(!row.asked(), "asked once");
    }

    /// A window that starts asks for its machines' engines to be started;
    /// one that was live then and is stopped as asked later stays stopped.
    #[tokio::test(start_paused = true)]
    async fn an_ask_to_start_is_answered_once_the_machine_was_live() {
        let (_dir, wanted, mut row) = by_row(1);
        assert!(row.start);
        wanted.send_modify(|was| was.and(asks(1)));
        row.rests();
        row.lost(Some(away("its door closed")), HELD_LONG, false);
        let next = tokio::time::timeout(OTHERS_FIRST / 2, row.next()).await;
        assert!(next.is_err(), "the others first");
        assert!((row.asked(), row.start) == (false, false));
    }

    /// Asked to start it, it is asked to until it was live, whatever its
    /// goes came to; the port heard before is for a first go alone, and not
    /// for one that starts it.
    #[tokio::test(start_paused = true)]
    async fn an_ask_to_start_stands_while_ssh_comes_to_nothing() {
        let (_dir, _wanted, mut row) = by_row(1);
        for _ in 0..3 {
            assert!(row.next().await.is_none());
            assert_eq!(row.word, Some(away("this engine starts no ssh")));
            assert!(row.start);
        }
        assert_eq!(row.port, None);
    }

    /// A window that brings it again, as the page's Try again has main do,
    /// has ssh go now, though it starts nothing stopped there.
    #[tokio::test(start_paused = true)]
    async fn each_window_that_brings_it_has_ssh_go_past_its_wait() {
        let (_dir, wanted, mut row) = by_row(0);
        row.others_first = false;
        assert!(
            row.ended(Err(Not::Refused("no banda".to_owned())))
                .is_none()
        );
        wanted.send_modify(|was| was.and(asks(0)));
        let started = Instant::now();
        assert!(row.next().await.is_none());
        assert!((row.asked(), row.start) == (true, false));
        assert!(row.next().await.is_none());
        assert_eq!(started.elapsed(), Duration::ZERO);
    }

    /// The link the Person is to sign in by stands as another window brings
    /// the machine too: the ssh that waits for it goes on.
    #[tokio::test(start_paused = true)]
    async fn a_sign_in_link_stands_as_it_is_brought_again() {
        let (_dir, wanted, mut row) = by_row(0);
        row.pends();
        let link = "https://login.tailscale.com/a/1";
        row.word = Some(Held::signs_in(Some(link.to_owned())));
        wanted.send_modify(|was| was.and(asks(0)));
        assert!(row.next().await.is_none());
        let said = row.says(Held::of(Reach::Connecting));
        assert_eq!(said.sign_in.as_deref(), Some(link));
    }

    /// A road that moves, as from its door to its relay, says no away: ssh
    /// has no word of its own then.
    #[tokio::test(start_paused = true)]
    async fn a_hold_that_goes_anew_at_once_is_on_its_way_by_ssh_too() {
        let (_dir, _wanted, mut row) = by_row(0);
        row.lost(None, HELD_LONG, false);
        let connecting = Held::of(Reach::Connecting);
        assert_eq!(row.says(connecting.clone()), connecting);
    }

    #[test]
    fn an_ssh_removal_is_still_said_after_a_retry_with_no_new_answer() {
        let (_dir, _wanted, mut row) = by_row(0);
        row.others_first = false;
        let why = "removed".to_owned();
        let answer = Came::Revoked {
            device: DeviceId::new(),
            asked: Instant::now(),
            why: why.clone(),
        };
        assert!(row.ended(Ok(answer)).is_some());
        row.others_ended(true);
        let removed = Held::of(Reach::Refused {
            code: Code::Revoked,
            why,
        });
        assert_eq!(row.says(removed.clone()), removed);
    }

    #[test]
    fn ssh_cannot_hide_or_supply_the_doors_confirmation_of_removal() {
        let (_dir, _wanted, mut row) = by_row(0);
        let removed = Held::of(Reach::Refused {
            code: Code::Revoked,
            why: "This device was removed from this machine.".to_owned(),
        });
        let refused = Not::Refused("ssh could not pair it".to_owned()).held();
        row.word = Some(refused.clone());
        assert_eq!(row.says(away("its door")), refused);
        assert_eq!(
            row.says(Not::Refused("another refusal".to_owned()).held()),
            refused
        );
        assert_eq!(row.says(removed.clone()), removed);
        row.word = Some(Not::Stopped.held());
        assert!(row.says(removed).stopped);
    }

    #[test]
    fn ssh_s_word_is_the_last_but_a_door_s_refusal_stands_where_it_reached_nothing() {
        let (_dir, _wanted, mut row) = by_row(0);
        let refused = |why: &str| Not::Refused(why.to_owned()).held();
        let connecting = Held::of(Reach::Connecting);
        assert_eq!(row.says(away("its door")), connecting, "ssh goes yet");
        row.word = Some(away("ssh could not reach arc"));
        assert_eq!(row.says(refused("removed")), refused("removed"));
        let away = Held {
            why: Some("it closed".to_owned()),
            ..away("its door")
        };
        // Why it went anew is the hold's to say, whatever ssh came to.
        let said = row.says(away.clone());
        assert_eq!(said.reach, row.word.as_ref().unwrap().reach);
        assert_eq!(said.why, away.why);
        row.word = Some(Not::Stopped.held());
        assert!(row.says(refused("removed")).stopped);
        // With no window that asks for ssh, the other roads' word stands.
        let (_dir, wanted, row) = by_row(0);
        wanted.send_replace(Wanted::default());
        assert_eq!(row.says(refused("removed")), refused("removed"));
    }
}
