//! A Person's Stop always ends (ADR 0109, decision 4): a Harness that has
//! not ended a stopped turn a grace after the stop reached it is no longer
//! waited for, and Banda gives the turn up.

use super::*;

impl Live {
    /// Waits `grace` for a stopped turn's Harness to end it, instead of
    /// [`STOP_GRACE`]: a test's clock.
    pub fn stops_after(self, grace: Duration) -> Live {
        Live { grace, ..self }
    }

    /// Returns once `turn` of `thread` in `project` was stopped and its
    /// Harness, which heard so, has not ended it within the grace since
    /// (ADR 0109, decision 4), having given it up: its session and its
    /// sub-agents at work are let go, and so is its process, as the hung
    /// prompt holds it, unless other work goes on there. A turn nobody
    /// stopped is never timed (decision 5), and the grace starts only once
    /// its prompt went, as a stop reaches the Harness then.
    pub async fn unanswered(self: &Arc<Self>, project: ProjectId, thread: ThreadId, turn: TurnId) {
        // Its prompt still runs in its session, unanswered.
        let heard = |turns: &Turns| {
            let stopped = turns.cancelled.contains(&turn);
            let session = stopped.then(|| turns.running.get(&turn)).flatten();
            session.filter(|session| session.prompting()).cloned()
        };
        // Still so once the grace passed, or timed again.
        let session = loop {
            self.until(heard).await;
            tokio::time::sleep(self.grace).await;
            let mut turns = self.turns.lock().unwrap();
            if let Some(session) = heard(&turns) {
                turns.given_up.insert(turn);
                break session;
            }
        };
        // Whole once begun, even if the Harness ends the turn meanwhile.
        let live = self.clone();
        let given = tokio::spawn(async move { live.give_up(project, thread, &session).await });
        let _ = given.await;
    }

    async fn give_up(&self, project: ProjectId, thread: ThreadId, session: &Session) {
        let harness = session.harness();
        // Its turn hears no more, and waits for no answer.
        session.abandon();
        self.cut_off(&Cut::Unanswered, |held| {
            (held.project, held.thread) == (project, thread) && held.harness == harness
        });
        // Read before its slot is taken: whether it serves looks at the
        // system. Only the process its slot holds now: one let go already
        // may have a new one there.
        if !session.shared() {
            (self.hosts)
                .let_go_if(project, harness, |host| session.runs_in(host))
                .await;
        }
        // Closed within its time: the Thread's next turn opens one again.
        session.connection().forget_thread(thread).await;
    }
}
