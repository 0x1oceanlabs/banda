//! Sub-agent work scenarios (`asks`, `form`, `nested`, `slow`, `again`,
//! `queued`, `edit`) and how each ends.

use super::{AGAIN, Ended, NESTED, Parent, Sub, claude, tag, why};
use crate::{allowed, choose, util_edit};
use agent_client_protocol::Error;
use agent_client_protocol::schema::v1::{
    IdleStopReason, PermissionOption, PermissionOptionKind, RequestPermissionRequest,
    RequiresActionStateUpdate, RunningStateUpdate, SessionUpdate, StateUpdate,
    SubagentSessionCapabilities, SubagentUpdate, ToolCall, ToolCallStatus, ToolCallUpdate,
    ToolCallUpdateFields, ToolKind,
};
use serde_json::json;
use std::sync::atomic::Ordering;
use std::time::Duration;

impl Parent {
    /// What `sub` does, from its model on, as the words say; how it ended.
    pub(super) async fn work(&self, sub: &Sub) -> Result<Ended, Error> {
        self.begin(sub)?;
        if self.on(sub, "queued") {
            self.queued(sub)?;
        }
        if self.on(sub, "edit") {
            self.edit(sub)?;
        }
        if self.on(sub, "asks") {
            self.asks(sub).await?;
            // Stopped while it asked, as Banda stops it when its Thread
            // moves.
            if self.apart && self.fake.cancelled(&sub.session) {
                return Ok(Ended::Stopped);
            }
        }
        let mut answer = sub.brief.answer.to_owned();
        if self.on(sub, "form") {
            let chose = match self.fake.forms.load(Ordering::Relaxed) {
                true => {
                    choose(
                        &self.cx,
                        self.its(sub),
                        false,
                        false,
                        false,
                        false,
                        std::path::Path::new(""),
                    )
                    .await
                }
                false => Ok("I cannot ask you here.".to_owned()),
            };
            let chose = chose.unwrap_or_else(|_| "The question was cancelled.".to_owned());
            answer = format!("{chose} {answer}");
        }
        if self.on(sub, "nested") {
            self.nested(sub)?;
        }
        if self.on(sub, "dies") {
            // What it said gets out first.
            tokio::time::sleep(Duration::from_millis(200)).await;
            std::process::exit(3);
        }
        if self.on(sub, "slow") || (!sub.acted && self.asks_for("lingers")) {
            self.slow(sub).await?;
            return Ok(Ended::Stopped);
        }
        if self.on(sub, "unknown") {
            self.state(sub, StateUpdate::Running(RunningStateUpdate::new()))?;
        }
        if self.on(sub, "fails") {
            let brief = sub.brief;
            return Ok(Ended::Failed(format!(
                "{} could not read {}.",
                brief.role, brief.reads
            )));
        }
        if self.apart {
            self.replies(sub, &answer, format!("msg-{}", sub.n))?;
        }
        Ok(Ended::Done(answer))
    }

    /// `sub` ends as `ended` says, as its Harness says it.
    pub(super) fn end(&self, sub: &Sub, ended: &Ended) -> Result<(), Error> {
        if !self.apart {
            if let Ended::Stopped = ended {
                self.slow_fails(sub)?;
            }
            self.launched(sub, ended)?;
            if self.on(sub, "late") {
                self.read_ends(sub)?;
            }
            return Ok(());
        }
        match ended {
            Ended::Done(answer) => {
                if self.codex {
                    self.says(&sub.session, self.options(sub, true))?;
                }
                let reports = !self.codex && !self.on(sub, "background");
                let early = reports && self.on(sub, "early");
                let answer = match self.on(sub, "reworded") || early {
                    true => format!("{answer}, the first line of {}", sub.brief.reads),
                    false => answer.clone(),
                };
                let report = tag(&self.tools(sub), &format!("\n\n{answer}"));
                if early {
                    self.report(sub, &sub.launch, &report)?;
                }
                self.idle(sub, why(ended))?;
                if self.on(sub, "late") {
                    self.read_ends(sub)?;
                }
                if reports && !early {
                    self.report(sub, &sub.launch, &report)?;
                }
            }
            Ended::Failed(_) => self.idle(sub, why(ended))?,
            Ended::Stopped if self.codex => {
                if self.on(sub, "slow") {
                    self.slow_fails(sub)?;
                }
                self.idle(sub, why(ended))?;
            }
            Ended::Stopped => {
                // Claude Code says its call failed only after it is idle.
                self.idle(sub, why(ended))?;
                if self.on(sub, "slow") {
                    self.slow_fails(sub)?;
                }
            }
        }
        self.no_stop(sub)?;
        self.save(sub, Some(ended));
        if let (Ended::Done(_), true) = (ended, self.on(sub, "again")) {
            self.again(sub)?;
        }
        Ok(())
    }

    /// As Codex, once `sub` is idle it can no longer be stopped: Codex
    /// says `{cancel: null}`, which is `{}`.
    fn no_stop(&self, sub: &Sub) -> Result<(), Error> {
        if !self.codex {
            return Ok(());
        }
        let none = SubagentSessionCapabilities::new();
        let update = SubagentUpdate::new(sub.session.clone()).capabilities(none);
        self.of(sub, update)
    }

    /// The tools `sub` used, as Claude Code's tag names them.
    pub(super) fn tools(&self, sub: &Sub) -> String {
        let used = [
            ("Read", true),
            ("Edit", self.on(sub, "edit")),
            ("Bash", self.on(sub, "asks") || self.on(sub, "slow")),
            ("Agent", self.on(sub, "nested")),
        ];
        let used: Vec<&str> = (used.iter())
            .filter(|(_, it)| *it)
            .map(|(tool, _)| *tool)
            .collect();
        used.join(", ")
    }

    /// `edit`: `sub` adds a line to `src/util.ts`, as `walk` does, and
    /// shows the change.
    fn edit(&self, sub: &Sub) -> Result<(), Error> {
        let id = format!("{}-edit", sub.launch);
        let call = util_edit(id, &self.folder, "export const four = 4", None)
            .meta(self.stamp(sub, "Edit"));
        self.says(self.its(sub), SessionUpdate::ToolCall(call))
    }

    /// `asks`: `sub` waits on the Person and asks on its own session to run
    /// `pnpm vitest`; in Claude Code's old shape, its parent asks.
    async fn asks(&self, sub: &Sub) -> Result<(), Error> {
        let id = format!("{}-vitest", sub.launch);
        let call = ToolCall::new(id.clone(), "pnpm vitest")
            .kind(ToolKind::Execute)
            .status(ToolCallStatus::Pending)
            .meta(self.stamp(sub, "Bash"));
        self.says(self.its(sub), SessionUpdate::ToolCall(call))?;
        if self.apart {
            let waits = RequiresActionStateUpdate::new();
            self.state(sub, StateUpdate::RequiresAction(waits))?;
        }
        let options = vec![
            PermissionOption::new("allow-once", "Yes", PermissionOptionKind::AllowOnce),
            PermissionOption::new(
                "allow-with-updates",
                "Yes, and allow pnpm vitest commands",
                PermissionOptionKind::AllowAlways,
            ),
            PermissionOption::new("reject", "No", PermissionOptionKind::RejectOnce),
        ];
        let fields = ToolCallUpdateFields::new()
            .title("pnpm vitest")
            .kind(ToolKind::Execute)
            .status(ToolCallStatus::Pending);
        let asked = ToolCallUpdate::new(id.clone(), fields).meta(self.stamp(sub, "Bash"));
        let question = RequestPermissionRequest::new(self.its(sub).clone(), asked, options);
        let allowed = allowed(&self.cx, question, &["allow-once", "allow-with-updates"]).await;
        if self.apart {
            self.state(sub, StateUpdate::Running(RunningStateUpdate::new()))?;
        }
        let status = match allowed {
            true => ToolCallStatus::Completed,
            false => ToolCallStatus::Failed,
        };
        let ran = ToolCallUpdate::new(id, ToolCallUpdateFields::new().status(status))
            .meta(self.stamp(sub, "Bash"));
        self.says(self.its(sub), SessionUpdate::ToolCallUpdate(ran))
    }

    /// `nested`: `sub` starts one of its own, which works and reports on
    /// `sub`'s session. In Claude Code's old shape only its Agent call
    /// comes, stamped with `sub`'s, done with its report: its work does
    /// not come at all.
    fn nested(&self, sub: &Sub) -> Result<(), Error> {
        let inner = self.sub(&NESTED, &sub.session, false);
        if self.apart {
            self.start(&inner)?;
            self.begin(&inner)?;
            self.replies(&inner, NESTED.answer, format!("msg-{}", inner.n))?;
            return self.end(&inner, &Ended::Done(NESTED.answer.to_owned()));
        }
        self.launch(&inner, Some(sub))?;
        let report = tag("Read", &format!("\n\n{}", NESTED.answer));
        let fields = (ToolCallUpdateFields::new())
            .status(ToolCallStatus::Completed)
            .content(vec![report.into()]);
        let ended =
            ToolCallUpdate::new(inner.launch.clone(), fields).meta(self.stamp(sub, "Agent"));
        self.says(&self.session, SessionUpdate::ToolCallUpdate(ended))
    }

    /// `slow`: `sub`'s command works until its own session is cancelled,
    /// or its parent's turn.
    async fn slow(&self, sub: &Sub) -> Result<(), Error> {
        let id = format!("{}-tail", sub.launch);
        let call = ToolCall::new(id, "timeout 60 tail -f /dev/null")
            .kind(ToolKind::Execute)
            .status(ToolCallStatus::InProgress)
            .meta(self.stamp(sub, "Bash"));
        self.says(self.its(sub), SessionUpdate::ToolCall(call))?;
        while !self.fake.cancelled(self.its(sub)) && !self.fake.cancelled(&self.session) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        Ok(())
    }

    fn slow_fails(&self, sub: &Sub) -> Result<(), Error> {
        let fields = ToolCallUpdateFields::new().status(ToolCallStatus::Failed);
        let failed = ToolCallUpdate::new(format!("{}-tail", sub.launch), fields)
            .meta(self.stamp(sub, "Bash"));
        self.says(self.its(sub), SessionUpdate::ToolCallUpdate(failed))
    }

    /// `again`: once `sub` is idle, its parent resumes it and sends it
    /// more, as Claude Code's SendMessage does (`claude-message.jsonl`,
    /// lines 127–129): it says it runs again, and nothing more of it, then
    /// the message under an ID of its own, seen from both sessions. It
    /// replies and goes idle, and no report comes of it, as none did
    /// there. As Codex, it is announced again, with no message.
    fn again(&self, sub: &Sub) -> Result<(), Error> {
        let message = format!("{}-again", sub.launch);
        if self.codex {
            self.announce(sub, &message, AGAIN)?;
        } else {
            self.state(sub, StateUpdate::Running(RunningStateUpdate::new()))?;
            self.message(sub, &message, AGAIN)?;
        }
        self.replies(sub, sub.brief.answer, format!("msg-{}-again", sub.n))?;
        self.idle(sub, IdleStopReason::EndTurn)?;
        self.no_stop(sub)
    }

    /// `queued`: while `sub` works, its parent's SendMessage to it is
    /// queued, as Claude Code's is for a sub-agent at work
    /// (`claude-message.jsonl`, line 48): a call with no input, done as it
    /// comes, whose result names `sub`. Its words never come.
    fn queued(&self, sub: &Sub) -> Result<(), Error> {
        let id = &sub.session.0;
        let result = json!({
            "success": true,
            "message": format!(
                "Message queued for delivery to {id} at its next tool round. If it finishes first, it is resumed with the message and notifies again, so wait for that notification before resending."
            ),
            "pin": { "id": id, "name": id, "ref": format!("{:06x}", sub.n) },
        })
        .to_string();
        let call = ToolCall::new(format!("{}-queued", sub.launch), "SendMessage")
            .kind(ToolKind::Other)
            .status(ToolCallStatus::Completed)
            .raw_input(json!({}))
            .content(vec![result.clone().into()])
            .raw_output(json!([{ "type": "text", "text": result }]))
            .meta(claude(json!({ "toolName": "SendMessage" })));
        self.says(&sub.parent, SessionUpdate::ToolCall(call))
    }
}
