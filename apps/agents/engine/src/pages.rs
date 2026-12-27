//! A Task read in pages (P4-1, #3273): the window asks for its latest
//! entries, and for the page before one as its Person scrolls up, so a
//! long Task opens at once on a weak link. Asked for none, `agents.task`
//! answers the whole Task, as an older window asks.

use crate::full_access::Chosen;
use crate::model::{
    Body, Item, ItemId, Mode, Subagent, ThreadId, ThreadView, ToolContent, ToolStatus, TurnId,
    TurnView,
};
use crate::queue;
use crate::store::{self, ITEM, LANE_EDIT, read_item};
use crate::transcript::fit;
use banda_kernel::Error;
use rusqlite::{Connection, params};
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::HashSet;
use ts_rs::TS;

/// The most a page's entries weigh, as the window gets them, so a slow
/// machine's page is not so long on its way that its window takes it for a
/// silent one (#5307). Its sub-agents' edits come on top, and what the
/// latest page says of the whole Task, as its turns and sub-agents.
const MOST_BYTES: usize = 1024 * 1024;

/// The most of an ended tool's output, or of one of its texts, a page
/// carries: the rest only once the Person opens it (P4-1a-2).
const HEAD: usize = 32 * 1024;

/// What `agents.task` is asked: a Task, whole, or a page of its entries.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct TaskAsk {
    /// The Task's ID, as `tasks` lists it.
    #[serde(rename = "task", alias = "thread")]
    #[ts(rename = "thread")]
    pub thread: ThreadId,
    /// Its last entries: this many, and back to the message that asked
    /// for the oldest one's turn, each turn whole; the turns before the
    /// newest only as they fit in 1 MiB; then the messages that wait for
    /// theirs. None for the whole Task.
    #[serde(default)]
    #[ts(optional)]
    pub latest: Option<u32>,
    /// With `latest`, the page before this entry, as `earlier` named it:
    /// its entries and edits, with no `now` or `crews`, which the Task's
    /// latest page said, and `subagents` and `turns` only as `joins` and
    /// `joins_turns` say.
    #[serde(default)]
    #[ts(optional)]
    pub before: Option<ItemId>,
    /// The asker joins the pages it reads (#5307): the latest leaves out
    /// `prompt` and `report` of a sub-agent that ended in a turn before that
    /// page, and the page with its turn has it whole in `subagents`, as
    /// `agents.subagent` does. Left out, the latest page says all of them.
    /// Nothing without `latest`.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub joins: bool,
    /// The asker joins their turns too (#5307): a page has in `turns` those
    /// of its own entries and messages, and those whose sub-agent or Crew
    /// worked on since it began; the latest also those that wait or run, the
    /// Task's first and last, the last that began, the last that ended and
    /// the first on each account.
    /// Left out, the latest page says all of them. Nothing without `latest`.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub joins_turns: bool,
    /// This one entry, whole, as a page that cut it said with `more`, and
    /// none of those lists; with no `latest` or `before`.
    #[serde(default)]
    #[ts(optional)]
    pub entry: Option<ItemId>,
}

impl TaskAsk {
    /// Whether it opens the Task, asked whole or its latest page: what came
    /// before, or one entry, does not.
    pub fn opens(&self) -> bool {
        self.entry.is_none() && (self.latest.is_none() || self.before.is_none())
    }
}

/// The Task as `ask` asks for it; none where there is no such Task. Its `at`
/// is the caller's to say.
pub(crate) fn view(sql: &Connection, ask: &TaskAsk) -> Result<Option<ThreadView>, Error> {
    let thread = ask.thread;
    let Some(summary) = store::thread(sql, thread)? else {
        return Ok(None);
    };
    let paged = read(sql, ask)?;
    // What opened the Task said its lists already (#5307).
    let (mut turns, mut now, mut crews) = Default::default();
    let joins_turns = ask.joins_turns && ask.latest.is_some() && ask.entry.is_none();
    if ask.opens() || joins_turns {
        // What may be done with a turn is worked out among all of them.
        let all = queue::answer(sql, thread)?;
        turns = all.turns;
        if joins_turns {
            let own = own_turns(sql, ask, &turns, &paged.items)?;
            turns.retain(|turn| own.contains(&turn.id));
        }
        if ask.opens() {
            (now, crews) = (Some(all.now), store::crews(sql, thread)?);
        }
    }
    let settings = store::settings(sql, thread)?;
    let unfenced = settings.mode == Mode::FullAccess
        && store::full_access(sql, thread)? == Some(Chosen::Unfenced);
    Ok(Some(ThreadView {
        at: 0,
        items: paged.items,
        earlier: paged.earlier,
        turns,
        settings,
        offer: store::offer(sql, thread)?,
        usage: store::usage(sql, thread)?,
        held: store::held(sql, thread)?,
        now,
        forked_from: store::forked_from(sql, thread)?,
        side_of: store::sides::of(sql, thread)?,
        unfenced,
        subagents: paged.subagents,
        crews,
        edits: paged.edits,
        told: store::told(sql, thread)?,
        thread: summary,
    }))
}

/// Which of the Task's `turns` the page of `items` carries to a window that
/// joins them, as [`TaskAsk::joins_turns`] says: with one that runs a
/// message, every other that does, by which a window tells its first.
fn own_turns(
    sql: &Connection,
    ask: &TaskAsk,
    turns: &[TurnView],
    items: &[Item],
) -> Result<HashSet<TurnId>, Error> {
    let on: HashSet<TurnId> = items.iter().filter_map(|item| item.turn).collect();
    let ran = turns.iter().filter(|turn| on.contains(&turn.id));
    let mut messages: HashSet<ItemId> = ran.map(|turn| turn.message).collect();
    messages.extend(items.iter().map(|item| item.id));
    let asks = |turn: &TurnView| messages.contains(&turn.message);
    // One that wrote nothing is on the page by its message alone.
    let asked = turns.iter().filter(|turn| asks(turn)).map(|turn| turn.id);
    let asked: Vec<TurnId> = asked.collect();
    let mut own = match items.first() {
        Some(first) => {
            let on = serde_json::to_string(&asked)?;
            store::turns_worked_on(sql, ask.thread, first.at, &on)?
        }
        None => HashSet::new(),
    };
    own.extend(asked);
    if !ask.opens() {
        // One after the page's last is a later page's.
        let after = turns.iter().rposition(asks).map_or(0, |last| last + 1);
        let until = turns[..after].iter().map(|turn| turn.id);
        return Ok(until.filter(|turn| own.contains(turn)).collect());
    }
    let first = turns.iter().find(|turn| !turn.state.withdrawn());
    let ended = turns.iter().filter(|turn| turn.ended.is_some());
    let ended = ended.max_by_key(|turn| (turn.started.is_some(), turn.ended));
    let whole = [first, ended, turns.last()].into_iter().flatten();
    own.extend(whole.map(|turn| turn.id));
    own.extend(store::last_begun(sql, ask.thread)?.map(|latest| latest.turn));
    own.extend(store::latest_told(sql, ask.thread)?.map(|told| told.turn));
    let mut accounts = HashSet::new();
    for turn in turns {
        let goes = turn.state.ongoing();
        let account = turn.harness.as_ref();
        if goes || account.is_some_and(|account| accounts.insert(account)) {
            own.insert(turn.id);
        }
    }
    Ok(own)
}

/// A Task's entries as `agents.task` was asked for them, with the edits of
/// its sub-agents in their turns, and the sub-agents [`TaskAsk`] says.
pub(crate) struct Paged {
    pub items: Vec<Item>,
    pub edits: Vec<Item>,
    pub subagents: Vec<Subagent>,
    /// The entry the page before this one ends before; none at the start.
    pub earlier: Option<ItemId>,
}

/// The entries `ask` asks for.
pub(crate) fn read(sql: &Connection, ask: &TaskAsk) -> Result<Paged, Error> {
    let thread = ask.thread;
    if let Some(entry) = ask.entry {
        let found = store::item(sql, entry)?.filter(|(of, _)| *of == thread);
        return Ok(Paged {
            items: found.map(|(_, item)| item).into_iter().collect(),
            edits: Vec::new(),
            subagents: Vec::new(),
            earlier: None,
        });
    }
    let Some(most) = ask.latest else {
        return Ok(Paged {
            items: store::items(sql, thread)?,
            edits: store::edits(sql, thread)?,
            subagents: store::subagents(sql, thread)?,
            earlier: None,
        });
    };
    let (items, earlier) = page(sql, thread, ask.before, most.max(1))?;
    // The edits of the page's turns alone, by the turns' index.
    let turns: HashSet<TurnId> = items.iter().filter_map(|item| item.turn).collect();
    let mut of_turns = sql.prepare(&format!(
        "{ITEM} WHERE thread = ?1 AND turn IN (SELECT value FROM json_each(?2)) \
         AND {LANE_EDIT} ORDER BY rowid"
    ))?;
    let of = serde_json::to_string(&turns)?;
    let rows = of_turns.query_map(params![thread, of], read_item)?;
    let edits = rows.collect::<rusqlite::Result<_>>()?;
    let subagents = match (ask.opens(), ask.joins) {
        (true, false) => store::subagents(sql, thread)?,
        (true, true) => {
            let mut lanes = store::subagents(sql, thread)?;
            for lane in &mut lanes {
                if lane.ended.is_some() && !turns.contains(&lane.turn) {
                    (lane.prompt, lane.report) = (None, None);
                }
            }
            lanes
        }
        (false, true) => store::subagents_of(sql, thread, &of)?,
        (false, false) => Vec::new(),
    };
    Ok(Paged {
        items,
        edits,
        subagents,
        earlier,
    })
}

/// At most `most` of `thread`'s own entries before `before`, or its last,
/// in the order they came: from the first entry of the turn the oldest is
/// in, so no turn is read in part, and at most [`MOST_BYTES`] but one
/// turn, which comes whole however large it is. A message that waits for
/// its turn has no place among them yet: the last page ends with all that
/// do, as the queue shows them, and none is one a page ends before.
fn page(
    sql: &Connection,
    thread: ThreadId,
    before: Option<ItemId>,
    most: u32,
) -> Result<(Vec<Item>, Option<ItemId>), Error> {
    let mut waiting = Vec::new();
    for turn in store::queued(sql, thread)? {
        if store::starts_last(sql, &turn)? {
            waiting.push(turn.message);
        }
    }
    let waits = serde_json::to_string(&waiting)?;
    let own = "thread = ?1 AND sub IS NULL AND id NOT IN (SELECT value FROM json_each(?3))";
    // Before `?2`, or before none when it is null: an entry the Task has
    // no more, as a rewind took it, has none before it.
    let below = "(?2 IS NULL OR rowid < (SELECT rowid FROM agents_items WHERE id = ?2))";
    let mut newest = sql.prepare(&format!(
        "{ITEM} WHERE {own} AND {below} ORDER BY rowid DESC LIMIT ?4"
    ))?;
    let rows = newest.query_map(params![thread, before, waits, most], read_item)?;
    let mut items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    // Back to the first entry of the oldest turn read, the message that
    // asked for it (kept with no turn), with all that came since, a
    // notice between its entries too: its turn whole, and nothing left
    // between this page and the one before.
    let oldest_turn = items.iter().rev().find_map(|item| item.turn);
    if let (Some(oldest), Some(turn)) = (items.last(), oldest_turn) {
        let mut rest = sql.prepare(&format!(
            "{ITEM} WHERE {own} AND {below} AND rowid >= \
             (SELECT MIN(rowid) FROM agents_items WHERE {own} AND (turn = ?4 OR \
             id = (SELECT message FROM agents_turns WHERE id = ?4))) ORDER BY rowid DESC"
        ))?;
        let asked = params![thread, oldest.id, waits, turn];
        let rows = rest.query_map(asked, read_item)?;
        items.extend(rows.collect::<rusqlite::Result<Vec<_>>>()?);
    }
    // Weighed as it goes out: cut first.
    items.iter_mut().for_each(by_reference);
    let mut last = Vec::new();
    if before.is_none() {
        for message in waiting {
            last.extend(store::item(sql, message)?.map(|(_, item)| item));
        }
    }
    within_bytes(&mut items, last.iter().map(weight).sum());
    items.reverse();
    let earlier = match items.first() {
        Some(first) => {
            let before = sql.query_row(
                &format!("SELECT EXISTS ({ITEM} WHERE {own} AND {below})"),
                params![thread, first.id, waits],
                |row| row.get::<_, bool>(0),
            )?;
            before.then_some(first.id)
        }
        None => None,
    };
    items.extend(last);
    Ok((items, earlier))
}

/// Cuts an ended tool's long output and texts to their [`HEAD`], and
/// says `more`. A running one stays whole: what it prints next is added
/// to its end.
fn by_reference(item: &mut Item) {
    let Body::Tool {
        status: ToolStatus::Done | ToolStatus::Failed,
        content,
        output,
        more,
        ..
    } = &mut item.body
    else {
        return;
    };
    let mut cut = |text: &mut String| {
        if text.len() > HEAD {
            text.truncate(fit(text, HEAD).len());
            *more = true;
        }
    };
    output.iter_mut().for_each(|output| cut(&mut output.text));
    for shown in content {
        if let ToolContent::Text { text } = shown {
            cut(text);
        }
    }
}

/// How many bytes `item` is on its way to the window.
fn weight(item: &Item) -> usize {
    serde_json::to_vec(item).map_or(0, |json| json.len())
}

/// Keeps of `newest`, newest first, the turns that fit in [`MOST_BYTES`]
/// beside the `bytes` that go with them, each whole; the newest turn
/// whatever it weighs. An entry of no turn, as a notice, goes with the
/// turn it came in, and so does a Question of a sub-agent or a Crew, which
/// may come in a later turn than the one that started them.
fn within_bytes(newest: &mut Vec<Item>, mut bytes: usize) {
    let mut turn_starts = 0;
    let mut turn = None;
    for (at, item) in newest.iter().enumerate() {
        let own = !matches!(
            item.body,
            Body::Question { sub: Some(_), .. } | Body::Question { crew: Some(_), .. }
        );
        if own && item.turn.is_some() && item.turn != turn {
            if turn.is_some() {
                turn_starts = at;
            }
            turn = item.turn;
        }
        bytes += weight(item);
        if bytes > MOST_BYTES && turn_starts > 0 {
            newest.truncate(turn_starts);
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Body, SubagentId, TurnId};
    use banda_kernel::{AgentId, Participant};

    fn said(turn: TurnId, bytes: usize) -> Item {
        Item {
            id: ItemId::new(),
            turn: Some(turn),
            author: Participant::Agent(AgentId::new()),
            at: 0,
            body: Body::Thought {
                text: "x".repeat(bytes),
            },
        }
    }

    /// Past 1 MiB the page ends at a turn's start; the newest turn comes
    /// whole however large it is.
    #[test]
    fn a_page_keeps_the_turns_that_fit_and_the_newest_whatever_it_weighs() {
        let (newest, middle, oldest) = (TurnId::new(), TurnId::new(), TurnId::new());
        let quarter = MOST_BYTES / 4;
        let mut notice = said(newest, 10);
        notice.turn = None;
        let of = |turn| said(turn, quarter);
        let mut items = vec![of(newest), notice, of(newest), of(middle), of(middle)];
        items.push(said(oldest, 10));
        let mut beside = items.clone();
        within_bytes(&mut items, 0);
        assert_eq!(items.len(), 3, "the middle turn would pass 1 MiB");
        beside.truncate(4);
        within_bytes(&mut beside, 0);
        assert_eq!(beside.len(), 4, "one of its entries fits");
        within_bytes(&mut beside, quarter);
        assert_eq!(beside.len(), 3, "not beside a message that waits");

        let mut large = vec![said(newest, 3 * quarter), said(newest, 3 * quarter)];
        large.push(said(oldest, 10));
        within_bytes(&mut large, 0);
        assert_eq!(large.len(), 2, "the newest turn, whole");
    }

    /// A sub-agent's Question names the turn that started it, and cuts no
    /// later turn it came in.
    #[test]
    fn a_page_is_not_cut_at_a_sub_agents_question() {
        let (newest, oldest) = (TurnId::new(), TurnId::new());
        let mut asks = said(oldest, 0);
        asks.body = serde_json::from_value(serde_json::json!({
            "kind": "question", "title": "Run it?", "choices": [], "state": "open",
            "sub": SubagentId::new(),
        }))
        .unwrap();
        let half = MOST_BYTES / 2;
        let mut items = vec![
            said(newest, half),
            asks,
            said(newest, half),
            said(newest, 10),
        ];
        items.push(said(oldest, 10));
        within_bytes(&mut items, 0);
        assert_eq!(items.len(), 4, "the newest turn, whole, and no older one");
    }
}
