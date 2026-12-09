//! Whom this machine tells that a Thread calls its Person (ADR 0124,
//! decision 10; ADR 0081, decision 6; SE7): while the Person looks at
//! Banda on some device, that device's window tells them, as ever; while
//! they look at none, the machine pushes to each device that takes pushes.
//!
//! It reads who calls where everything else outside a window does: this
//! machine's line, as `banda status --follow` works it out (`status.rs`),
//! over a connection of its own to its own engine. A Thread calls as it
//! begins to ask, fails, or is done: one that called so before the
//! machine started, or before the Person looked away, is told of no more.
//! While the Person's Quiet holds (ADR 0181), it pushes nothing, and a
//! call made in it is not told as Quiet ends.

use crate::places::Places;
use crate::status::{Reader, ReaderGone, Status};
use banda_agents::counts::{Calls, CountedThread, Stands};
use banda_agents::model::ThreadId;
use banda_kernel::now_ms;
use banda_network::{Paired, Pushed};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use std::collections::HashMap;

/// Tells `paired`'s devices of each Thread that begins to call, for as
/// long as the engine runs.
pub(crate) fn start(places: Places, paired: Paired) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        // Followed only while some device takes pushes: a machine with
        // none reads no line for nobody.
        let mut changes = paired.changes();
        loop {
            if paired.pushed().is_empty() {
                if changes.changed().await.is_err() {
                    return;
                }
                continue;
            }
            let mut teller = Teller {
                paired: paired.clone(),
                known: None,
            };
            let none_takes =
                async { while changes.changed().await.is_ok() && !paired.pushed().is_empty() {} };
            tokio::select! {
                _ = crate::status::watch(&places, &mut teller, None) => return,
                () = none_takes => {}
            }
        }
    })
}

struct Teller {
    paired: Paired,
    /// Where each Thread stood in the line before; none before the
    /// first, which tells of nothing: those called already.
    known: Option<HashMap<ThreadId, Stands>>,
}

impl Reader for Teller {
    fn take(&mut self, line: &Status) -> Result<(), ReaderGone> {
        let Some(agents) = &line.agents else {
            return Ok(());
        };
        let machine = line.named.as_ref().map(|named| named.name.as_str());
        let now = (agents.threads.iter())
            .map(|thread| (thread.thread, thread.stands))
            .collect();
        let known = self.known.replace(now);
        let began: Vec<Pushed> = (known.iter())
            .flat_map(|known| began(known, &agents.threads))
            .filter_map(|thread| pushed(thread, machine))
            .collect();
        let (looking, quiet) = (self.paired.looking(), self.paired.quiet_holds(now_ms()));
        if began.is_empty() || !pushes(looking, quiet) {
            return Ok(());
        }
        for device in self.paired.pushed() {
            for pushed in began.clone() {
                let paired = self.paired.clone();
                tokio::spawn(async move {
                    if let Err(refusal) = paired.push(device, &pushed).await {
                        tracing::info!(%device, %refusal.message, "a call was not pushed");
                    }
                });
            }
        }
        Ok(())
    }
}

/// Whether a call is pushed: not while the Person looks at Banda on some
/// device, whose window tells them, nor in their Quiet, where nothing
/// does (ADR 0181).
fn pushes(looking: bool, quiet: bool) -> bool {
    !looking && !quiet
}

/// The `threads` that stand elsewhere than `known` had them.
fn began<'a>(
    known: &'a HashMap<ThreadId, Stands>,
    threads: &'a [CountedThread],
) -> impl Iterator<Item = &'a CountedThread> {
    (threads.iter()).filter(|thread| known.get(&thread.thread) != Some(&thread.stands))
}

/// What a push says of `thread`, on the machine called `machine`; none
/// for one that does not call its Person: it works, or only woke.
fn pushed(thread: &CountedThread, machine: Option<&str>) -> Option<Pushed> {
    let what = match thread.stands.calls? {
        Calls::Asking if thread.held_message => "Held",
        Calls::Asking => "Asks",
        Calls::Done => "Done",
        Calls::Failed => "Failed",
        // A step that waits calls no one (ADR 0163, decision 6).
        Calls::Woke | Calls::Held => return None,
    };
    let at = machine.map_or(String::new(), |machine| format!(" on {machine}"));
    let words = (thread.calls.as_deref()).map_or(String::new(), |words| format!(": {words}"));
    Some(Pushed {
        title: format!("{} · {}", thread.title, thread.project_name),
        body: format!("{what}{at}{words}"),
        // A later call of the same Thread takes the place of this one.
        tag: thread.thread.to_string(),
        to: Some(to(thread)),
    })
}

/// Where a tap on `thread`'s push goes, in the page: its Project and its
/// Pane, as the page's `pane.pick` takes them and a row of the menu bar
/// opens it, in base64url (`PushTap.tsx` in the page). The Thread Pane's
/// kind is the agents module's.
fn to(thread: &CountedThread) -> String {
    let pick = serde_json::json!({
        "project": thread.project,
        "pane": {
            "kind": "agents.task",
            "args": { "thread": thread.thread, "harness": "", "title": thread.title },
        },
    });
    format!("./#go/{}", URL_SAFE_NO_PAD.encode(pick.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_agents::counts::Stand;
    use banda_kernel::ProjectId;

    const WORKING: Stands = Stands::at(Stand::Working);

    fn thread(stands: Stands, calls: Option<&str>) -> CountedThread {
        CountedThread {
            thread: ThreadId::new(),
            title: "Deploy docs".to_owned(),
            project: ProjectId::new(),
            project_name: "banda".to_owned(),
            stands,
            calls: calls.map(str::to_owned),
            held_message: false,
        }
    }

    #[test]
    fn a_push_says_the_thread_what_happened_and_where() {
        let asks = thread(
            Stands::turn(Calls::Asking),
            Some("Keep the old rows, or drop them?"),
        );
        let said = pushed(&asks, Some("arc")).unwrap();
        assert_eq!(said.title, "Deploy docs · banda");
        assert_eq!(said.body, "Asks on arc: Keep the old rows, or drop them?");
        assert_eq!(said.tag, asks.thread.to_string());
        // The tap goes to the Thread's Pane, as the page's `pane.pick`
        // takes it.
        let to = said.to.unwrap();
        let went = URL_SAFE_NO_PAD.decode(to.strip_prefix("./#go/").unwrap());
        let went: serde_json::Value = serde_json::from_slice(&went.unwrap()).unwrap();
        assert_eq!(went["project"], asks.project.to_string());
        assert_eq!(went["pane"]["kind"], "agents.task");
        assert_eq!(went["pane"]["args"]["thread"], asks.thread.to_string());
        assert_eq!(went["pane"]["args"]["title"], "Deploy docs");

        let done = pushed(&thread(Stands::turn(Calls::Done), None), Some("devbox")).unwrap();
        assert_eq!(done.body, "Done on devbox");
        // A machine with no name of its own says none.
        let failed = pushed(
            &thread(Stands::turn(Calls::Failed), Some("Out of credit")),
            None,
        )
        .unwrap();
        assert_eq!(failed.body, "Failed: Out of credit");
        // A message held for its Person's yes is said as its card says it.
        let held = CountedThread {
            held_message: true,
            ..thread(
                Stands::turn(Calls::Asking),
                Some("Site copy: count the files"),
            )
        };
        let said = pushed(&held, Some("arc")).unwrap();
        assert_eq!(said.body, "Held on arc: Site copy: count the files");

        assert!(pushed(&thread(WORKING, None), None).is_none());
        assert!(pushed(&thread(Stands::turn(Calls::Woke), None), None).is_none());
    }

    #[test]
    fn a_call_is_pushed_only_while_the_person_looks_nowhere_and_is_not_in_quiet() {
        assert!(pushes(false, false));
        assert!(!pushes(true, false), "a window tells them");
        assert!(!pushes(false, true), "Quiet holds it");
        assert!(!pushes(true, true));
    }

    #[test]
    fn a_thread_is_told_of_as_it_begins_to_call_and_not_while_it_goes_on() {
        let mut working = thread(WORKING, None);
        let asking = thread(Stands::turn(Calls::Asking), Some("Yes?"));
        let known: HashMap<_, _> = [&working, &asking]
            .map(|thread| (thread.thread, thread.stands))
            .into();
        // Nothing changed: nothing began.
        let same = [working.clone(), asking.clone()];
        assert_eq!(began(&known, &same).count(), 0);
        // The one at work is done, and a new one fails; the one that
        // asked goes on asking.
        working.stands = Stands::turn(Calls::Done);
        let failed = thread(Stands::turn(Calls::Failed), None);
        let now = [working.clone(), asking, failed.clone()];
        let told: Vec<_> = began(&known, &now).map(|thread| thread.thread).collect();
        assert_eq!(told, [working.thread, failed.thread]);
    }
}
