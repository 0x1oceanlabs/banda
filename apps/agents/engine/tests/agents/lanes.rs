//! A Harness's sub-agents, each in a lane of its Thread, as the engine
//! hears them (ADR 0103, step 1).

use super::*;

/// Whether the Thread has `n` sub-agents and none of them works.
pub fn lanes_ended(view: &ThreadView, n: usize) -> bool {
    view.subagents.len() == n && view.subagents.iter().all(|lane| !lane.state.works())
}

/// The Thread's sub-agent titled `title`.
pub fn lane<'a>(view: &'a ThreadView, title: &str) -> &'a Subagent {
    let mut lanes = view.subagents.iter();
    lanes
        .find(|lane| lane.title == title)
        .unwrap_or_else(|| panic!("no sub-agent {title}: {:?}", view.subagents))
}

/// The entry that shows sub-agent `lane` where it started.
pub fn anchor(lane: &Subagent) -> String {
    format!("sub-agent: {}", lane.id)
}

/// The Thread's open Question, and the sub-agent its body names.
pub fn asked(view: &ThreadView) -> Option<(ItemId, Option<SubagentId>)> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Question {
            state: QuestionState::Open,
            sub,
            ..
        } => Some((item.id, *sub)),
        _ => None,
    })
}

/// Each Question in `view`: the sub-agent that asked it, and its answer.
pub fn questions(view: &ThreadView) -> Vec<(Option<SubagentId>, Option<&str>)> {
    view.items
        .iter()
        .filter_map(|item| match &item.body {
            Body::Question { sub, answer, .. } => Some((*sub, answer.as_deref())),
            _ => None,
        })
        .collect()
}

/// What the facts of sub-agent `lane` say, in short, the first first:
/// `started`, each change with the fields it names, and each end with
/// its state and why.
pub fn told(facts: &[(String, Value)], lane: &Subagent) -> Vec<String> {
    let id = json!(lane.id);
    let of = |fact: &Value| fact["subagent"] == id || fact["subagent"]["id"] == id;
    (facts.iter())
        // A message to it is an entry, not its record (ADR 0103, decision 25).
        .filter(|(kind, fact)| of(fact) && kind != "subagent.messaged")
        .map(|(kind, fact)| match kind.as_str() {
            "subagent.started" => "started".to_owned(),
            "subagent.changed" => {
                let mut fields: Vec<String> = (fact.as_object().unwrap().iter())
                    .filter(|(key, _)| *key != "subagent")
                    .map(|(key, value)| match value.as_str() {
                        Some(text) => format!("{key}={text}"),
                        None => format!("{key}={value}"),
                    })
                    .collect();
                fields.sort();
                format!("changed {}", fields.join(" "))
            }
            "subagent.ended" => match fact["why"].as_str() {
                Some(why) => format!("ended {}: {why}", fact["state"].as_str().unwrap()),
                None => format!("ended {}", fact["state"].as_str().unwrap()),
            },
            other => other.to_owned(),
        })
        .collect()
}

impl World {
    /// Sends `text` and waits for its turn to end, and for the Thread's
    /// `n` sub-agents to end too.
    pub async fn lanes_end(
        &self,
        thread: Option<&Value>,
        text: &str,
        n: usize,
    ) -> (Value, ThreadView) {
        let sent = self.send(thread, text).await;
        let view = (self.until(&sent["task"], |v| {
            !ongoing(v, &sent["turn"]) && lanes_ended(v, n)
        }))
        .await;
        (sent, view)
    }

    /// Sub-agent `lane` as its Pane reads it.
    pub async fn subagent(&self, lane: &Subagent) -> SubagentView {
        let params = json!({ "subagent": lane.id });
        let read = self.call(self.person(), "agents.subagent", params).await;
        serde_json::from_value(read.unwrap()).unwrap()
    }

    /// The Project's facts of its sub-agents, the first first: each one's
    /// kind and what it says.
    pub async fn lane_facts(&self) -> Vec<(String, Value)> {
        let project = self.kernel.project(self.project).await.unwrap();
        let events = project.events_after(0, EventFilter::default(), usize::MAX);
        let events = events.await.unwrap().into_iter();
        (events.filter(|event| event.kind.starts_with("subagent.")))
            .map(|event| (event.kind, event.payload))
            .collect()
    }

    /// What sub-agent `lane`'s facts say, once they say it ended `n`
    /// times, waiting up to ten seconds.
    pub async fn told_ended(&self, lane: &Subagent, n: usize) -> Vec<String> {
        for _ in 0..1000 {
            let told = told(&self.lane_facts().await, lane);
            if told.iter().filter(|said| said.starts_with("ended")).count() >= n {
                return told;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{} never ended {n} times", lane.title);
    }

    /// Answers Question `item` with `choice`.
    pub async fn answer(&self, item: ItemId, choice: &str) {
        let params = json!({ "item": item, "choice": choice });
        (self.call(self.person(), "agents.answer", params).await).unwrap();
    }
}

impl World {
    /// Sends `text` and waits for its turn to end while its sub-agent
    /// still works, as `outlive` has it.
    pub async fn outlived(&self, thread: Option<&Value>, text: &str) -> (Value, ThreadView) {
        let sent = self.send(thread, text).await;
        let view = (self.until(&sent["task"], |v| {
            let at_work = v.subagents.iter().any(|lane| lane.state.works());
            !ongoing(v, &sent["turn"]) && at_work
        }))
        .await;
        (sent, view)
    }
}
