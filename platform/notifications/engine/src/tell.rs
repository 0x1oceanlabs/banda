//! What is news to a Person in how their Tasks stand, and the pushes that
//! tell them.

use crate::Pushes;
use banda_kernel::{PersonId, now_ms};
use banda_network::{Paired, Pushed};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use std::collections::HashMap;
use tokio::task::{JoinHandle, JoinSet};

/// Reads who calls a Person: their Tasks on this machine, as they are
/// listed for them.
pub trait Calls: Clone + Send + Sync + 'static {
    /// Where a Task stands, which this part only compares.
    type Stands: PartialEq + Send + 'static;

    /// Hands `teller` `person`'s Tasks, whole, now and each time one may
    /// stand elsewhere, until it is dropped.
    fn follow(
        &self,
        person: PersonId,
        teller: Teller<Self::Stands>,
    ) -> impl Future<Output = ()> + Send;
}

/// A Task as it stands for its reader.
pub struct Standing<S> {
    /// Which it is: a later push of the same takes the place of this one.
    pub task: String,
    pub stands: S,
    /// What it calls them for; none while it calls them for nothing.
    pub call: Option<Called>,
}

/// A Task's call, in its App's words.
pub struct Called {
    pub title: String,
    pub project: String,
    /// What it calls for, in a word: `Asks`, `Done`.
    pub what: &'static str,
    /// What it tells them as it calls.
    pub words: Option<String>,
    /// What a tap on it opens, as the page's `pane.pick` takes it.
    pub opens: Value,
}

/// Tells each Person's devices of each Task that begins to call them, for
/// as long as the engine runs. `calls` is read for a Person only while
/// some device of theirs takes pushes.
pub fn start(paired: Paired, calls: impl Calls) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut changes = paired.changes();
        // Each one's reading ends as it is dropped.
        let mut followed: HashMap<PersonId, JoinSet<()>> = HashMap::new();
        loop {
            let pushed = paired.pushed();
            followed.retain(|person, _| pushed.contains_key(person));
            for person in pushed.into_keys() {
                followed.entry(person).or_insert_with(|| {
                    let (calls, teller) = (calls.clone(), Teller::new(paired.clone(), person));
                    let mut reading = JoinSet::new();
                    reading.spawn(async move { calls.follow(person, teller).await });
                    reading
                });
            }
            if changes.changed().await.is_err() {
                return;
            }
        }
    })
}

/// Tells one Person's devices what is news in how their Tasks stand.
pub struct Teller<S> {
    paired: Paired,
    person: PersonId,
    news: News<S>,
}

impl<S: PartialEq> Teller<S> {
    fn new(paired: Paired, person: PersonId) -> Self {
        Teller {
            paired,
            person,
            news: News(None),
        }
    }

    /// Takes `tasks`, all the Person's as they stand now on the machine
    /// called `machine`, and pushes what is news to each of their devices
    /// that takes pushes. What is held then is told of no more.
    pub fn take(&mut self, tasks: Vec<Standing<S>>, machine: Option<&str>) {
        let began = self.news.began(tasks, machine);
        if began.is_empty() {
            return;
        }
        let Pushes { devices, held } = Pushes::now(&self.paired, self.person, now_ms());
        if held.is_some() {
            return;
        }
        for device in devices {
            for pushed in began.clone() {
                let paired = self.paired.clone();
                tokio::spawn(async move {
                    if let Err(refusal) = paired.push(device, &pushed).await {
                        tracing::info!(%device, %refusal.message, "a call was not pushed");
                    }
                });
            }
        }
    }
}

/// Where each Task stood before, by its tag; none before the first time,
/// which tells of nothing: those called already.
struct News<S>(Option<HashMap<String, S>>);

impl<S: PartialEq> News<S> {
    /// What a push says of each of `tasks` that calls and stands elsewhere
    /// than before, on the machine called `machine`.
    fn began(&mut self, tasks: Vec<Standing<S>>, machine: Option<&str>) -> Vec<Pushed> {
        let began = match &self.0 {
            Some(known) => (tasks.iter())
                .filter(|task| known.get(&task.task) != Some(&task.stands))
                .filter_map(|task| Some(said(&task.task, task.call.as_ref()?, machine)))
                .collect(),
            None => Vec::new(),
        };
        self.0 = Some((tasks.into_iter().map(|task| (task.task, task.stands))).collect());
        began
    }
}

/// What a push says of `task`, which makes `call` on the machine called
/// `machine`.
fn said(task: &str, call: &Called, machine: Option<&str>) -> Pushed {
    let at = machine.map_or(String::new(), |machine| format!(" on {machine}"));
    let words = (call.words.as_deref()).map_or(String::new(), |words| format!(": {words}"));
    Pushed {
        title: format!("{} · {}", call.title, call.project),
        body: format!("{}{at}{words}", call.what),
        tag: task.to_owned(),
        // In base64url, as the page's `PushTap.tsx` reads it.
        to: Some(format!(
            "./#go/{}",
            URL_SAFE_NO_PAD.encode(call.opens.to_string())
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A Task that stands at `stands`, and calls for `what` with `words`.
    fn task(task: &str, stands: u8, call: Option<(&'static str, Option<&str>)>) -> Standing<u8> {
        Standing {
            task: task.to_owned(),
            stands,
            call: call.map(|(what, words)| Called {
                title: "Deploy docs".to_owned(),
                project: "banda".to_owned(),
                what,
                words: words.map(str::to_owned),
                opens: json!({ "project": "01", "pane": { "kind": "a.pane" } }),
            }),
        }
    }

    #[test]
    fn a_push_says_the_task_what_happened_and_where() {
        let says = |what, words, machine| {
            let one = task("one", 1, Some((what, words)));
            said(&one.task, &one.call.unwrap(), machine)
        };
        let asks = says(
            "Asks",
            Some("Keep the old rows, or drop them?"),
            Some("arc"),
        );
        assert_eq!(asks.title, "Deploy docs · banda");
        assert_eq!(asks.body, "Asks on arc: Keep the old rows, or drop them?");
        assert_eq!(asks.tag, "one");
        // The tap opens what its App says it does, as the page's
        // `PushTap.tsx` reads it.
        let to = asks.to.unwrap();
        let went = URL_SAFE_NO_PAD.decode(to.strip_prefix("./#go/").unwrap());
        let went: Value = serde_json::from_slice(&went.unwrap()).unwrap();
        assert_eq!(
            went,
            json!({ "project": "01", "pane": { "kind": "a.pane" } })
        );

        assert_eq!(says("Done", None, Some("devbox")).body, "Done on devbox");
        // A machine with no name of its own says none.
        let failed = says("Failed", Some("Out of credit"), None);
        assert_eq!(failed.body, "Failed: Out of credit");
    }

    #[test]
    fn a_task_is_told_of_as_it_begins_to_call_and_not_while_it_goes_on() {
        let mut news = News(None);
        let asks = || task("asks", 2, Some(("Asks", Some("Yes?"))));
        let mut told = |tasks: Vec<Standing<u8>>| -> Vec<String> {
            (news.began(tasks, None).into_iter())
                .map(|pushed| format!("{}: {}", pushed.tag, pushed.body))
                .collect()
        };
        // The first time tells of none: what called already.
        assert!(told(vec![task("works", 1, None), asks()]).is_empty());
        // Nothing changed: nothing began.
        assert!(told(vec![task("works", 1, None), asks()]).is_empty());
        // The one at work is done, and a new one fails; the one that asked
        // goes on asking.
        let now = || {
            let done = task("works", 3, Some(("Done", None)));
            vec![done, asks(), task("new", 4, Some(("Failed", None)))]
        };
        assert_eq!(told(now()), ["works: Done", "new: Failed"]);
        assert!(told(now()).is_empty());
        // One that stands elsewhere and calls for nothing is no news; it is
        // once it calls again.
        assert!(told(vec![task("works", 1, None)]).is_empty());
        assert_eq!(
            told(now()),
            ["works: Done", "asks: Asks: Yes?", "new: Failed"]
        );
    }
}
