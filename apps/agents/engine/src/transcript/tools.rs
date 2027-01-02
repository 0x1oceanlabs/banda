//! Writing tool calls, tool output, plans, compaction dividers, and lane
//! messages for [`Transcript`].

use super::{Transcript, content, output};
use crate::acp::{ToolChange, ToolPart};
use crate::full_access::runs_supervised;
use crate::model::{Body, Fact, ItemId, Mode, PlanStep, Settings, ToolKind, ToolStatus};
use crate::touching::{Place, diffed};
use crate::{emit, plain, store};
use banda_kernel::Participant;

/// A tool call the Thread shows.
pub(super) struct Shown {
    pub(super) item: ItemId,
    pub(super) title: String,
    /// What it does in its Harness's words, which Claude Code says again
    /// with each part of its input.
    pub(super) about: Option<String>,
    pub(super) kind: ToolKind,
    pub(super) printed: output::Printed,
}

impl Transcript {
    /// Writes a message to sub-agent `child` after its brief, `message`,
    /// with its words so far (ADR 0103, decision 25): where its parent
    /// sent it, that it went; in its own lane, what it said. The same
    /// message again is the same entry, with its words now. One to a child
    /// the Thread keeps no lane for shows nothing.
    pub(super) async fn messaged(
        &mut self,
        child: String,
        message: String,
        text: Option<String>,
    ) -> Result<(), String> {
        let item = match self.messages.get(&message) {
            Some((_, said)) if *said == text => return Ok(()),
            Some((item, _)) => *item,
            None => ItemId::new(),
        };
        let thread = self.thread;
        let to = self
            .project
            .read(move |sql| store::lane_of_child(sql, thread, &child))
            .await
            .map_err(plain)?;
        let Some(subagent) = to else {
            return Ok(());
        };
        self.messages.insert(message, (item, text.clone()));
        let fact = Fact::SubagentMessaged {
            item,
            turn: self.turn,
            subagent,
            text: text.clone(),
            sub: self.sub,
        };
        self.put(item, Body::Messaged { subagent, text }, fact, None)
            .await
    }

    /// The mode a sub-agent's Question is answered by as it asks, and the
    /// Agent's own one: the Thread's now, Supervised and none where the
    /// fence does not keep its Full access, as a turn's start makes it.
    pub(super) async fn mode_now(&self) -> Result<(Mode, Option<String>), String> {
        let (thread, fence) = (self.thread, self.project.environment().fence());
        self.project
            .read(move |sql| {
                let Settings { mode, own_mode, .. } = store::settings(sql, thread)?;
                let chosen = store::full_access(sql, thread)?;
                Ok(match runs_supervised(mode, chosen, &fence) {
                    Some(_) => (Mode::Supervised, None),
                    None => (mode, own_mode),
                })
            })
            .await
            .map_err(plain)
    }

    #[expect(clippy::too_many_arguments, reason = "a call as its Harness starts it")]
    pub(super) async fn start_tool(
        &mut self,
        call: String,
        title: String,
        about: Option<String>,
        tool: ToolKind,
        status: ToolStatus,
        content: Vec<ToolPart>,
        places: &[Place],
    ) -> Result<(), String> {
        let id = ItemId::new();
        // Only a command is said by its purpose.
        let about = about.filter(|_| tool == ToolKind::Execute);
        let shown = Shown {
            item: id,
            title: title.clone(),
            about: about.clone(),
            kind: tool,
            printed: output::Printed::default(),
        };
        self.tools.insert(call, shown);
        let content = content::keep(&self.project, content).await?;
        if let Some(toucher) = &self.toucher {
            toucher.tool(tool, places, diffed(&content));
        }
        let started = Fact::ToolStarted {
            item: id,
            turn: self.turn,
            title: title.clone(),
            about: about.clone(),
            tool,
            status,
            content: content.clone(),
            sub: self.sub,
        };
        let body = Body::Tool {
            title,
            about,
            tool,
            status,
            content,
            output: None,
            more: false,
        };
        self.put(id, body, started, None).await
    }

    /// The Thread's divider where its Harness compacts its session
    /// (#3529): what was said above it, the Agent has only in summary.
    pub(super) async fn compacted(&self) -> Result<(), String> {
        let (thread, turn, agent) = (self.thread, self.turn, Participant::Agent(self.agent));
        self.project
            .write(move |tx| crate::divider::compacted(tx, agent, thread, turn))
            .await
            .map_err(plain)
    }

    pub(super) async fn change_tool(&self, id: ItemId, change: ToolChange) -> Result<(), String> {
        let (thread, agent) = (self.thread, Participant::Agent(self.agent));
        let ToolChange {
            title,
            about,
            status,
            content,
            exit,
        } = change;
        let content = match content {
            Some(parts) => Some(content::keep(&self.project, parts).await?),
            None => None,
        };
        self.project
            .write(move |tx| {
                if let Some((_, mut item)) = store::item(tx.sql(), id)?
                    && let Body::Tool {
                        title: shown,
                        about: said,
                        status: now,
                        content: shows,
                        output,
                        ..
                    } = &mut item.body
                {
                    if let Some(title) = &title {
                        shown.clone_from(title);
                    }
                    if about.is_some() {
                        said.clone_from(&about);
                    }
                    if let Some(status) = status {
                        *now = status;
                    }
                    if let Some(content) = &content {
                        store::tool_images(tx.sql(), content, id, agent, tx.now())?;
                        shows.clone_from(content);
                    }
                    if exit.is_some() {
                        output.get_or_insert_default().exit.clone_from(&exit);
                    }
                    store::set_body(tx.sql(), id, &item.body)?;
                }
                let changed = Fact::ToolChanged {
                    item: id,
                    title,
                    about,
                    status,
                    content,
                    exit,
                };
                emit(tx, agent, thread, &changed)
            })
            .await
            .map_err(plain)
    }

    pub(super) async fn change_plan(&self, id: ItemId, steps: Vec<PlanStep>) -> Result<(), String> {
        let (thread, agent) = (self.thread, Participant::Agent(self.agent));
        self.project
            .write(move |tx| {
                store::set_body(
                    tx.sql(),
                    id,
                    &Body::Plan {
                        steps: steps.clone(),
                    },
                )?;
                emit(tx, agent, thread, &Fact::PlanChanged { item: id, steps })
            })
            .await
            .map_err(plain)
    }

    /// Writes what each command printed since the last time, as far as the
    /// Thread keeps it.
    pub(super) async fn write_output(&mut self) -> Result<(), String> {
        let printed: Vec<_> = self
            .tools
            .values_mut()
            .filter_map(|shown| {
                let (text, cut) = shown.printed.take()?;
                Some((shown.item, text, cut))
            })
            .collect();
        if printed.is_empty() {
            return Ok(());
        }
        let (thread, agent) = (self.thread, Participant::Agent(self.agent));
        self.project
            .write(move |tx| {
                for (id, text, cut) in printed {
                    if let Some((_, mut item)) = store::item(tx.sql(), id)?
                        && let Body::Tool { output, .. } = &mut item.body
                    {
                        let output = output.get_or_insert_default();
                        output.text.push_str(&text);
                        output.cut |= cut;
                        store::set_body(tx.sql(), id, &item.body)?;
                    }
                    let fact = Fact::ToolOutput {
                        item: id,
                        text,
                        cut,
                    };
                    emit(tx, agent, thread, &fact)?;
                }
                Ok(())
            })
            .await
            .map_err(plain)
    }
}
