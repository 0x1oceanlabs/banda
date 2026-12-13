//! A Task read in pages (P4-1, #3273): the window asks for its latest
//! entries, and for the page before one as its Person scrolls up, so a
//! long Task opens at once on a weak link. Asked for none, `agents.task`
//! answers the whole Task, as an older window asks.

use crate::model::{Body, Item, ItemId, ThreadId, ToolContent, ToolStatus};
use crate::store::{self, ITEM, LANE_EDIT, read_item};
use crate::transcript::fit;
use banda_kernel::Error;
use rusqlite::{Connection, params};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// The most a page's entries weigh, as the window gets them: well under
/// the largest message a session takes (P2-4).
const MOST_BYTES: usize = 4 * 1024 * 1024;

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
    /// newest only as they fit in 4 MiB. None for the whole Task.
    #[serde(default)]
    #[ts(optional)]
    pub latest: Option<u32>,
    /// With `latest`, the page before this entry, as `earlier` named it.
    #[serde(default)]
    #[ts(optional)]
    pub before: Option<ItemId>,
    /// This one entry, whole, as a page that cut it said with `more`.
    #[serde(default)]
    #[ts(optional)]
    pub entry: Option<ItemId>,
}

/// A Task's entries as `agents.task` was asked for them, and the edits of
/// its sub-agents in their turns.
pub(crate) struct Paged {
    pub items: Vec<Item>,
    pub edits: Vec<Item>,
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
            earlier: None,
        });
    }
    let Some(most) = ask.latest else {
        let (items, edits) = (store::items(sql, thread)?, store::edits(sql, thread)?);
        return Ok(Paged {
            items,
            edits,
            earlier: None,
        });
    };
    let (items, earlier) = page(sql, thread, ask.before, most.max(1))?;
    // The edits of the page's turns alone, by the turns' index.
    let turns: Vec<_> = items.iter().filter_map(|item| item.turn).collect();
    let mut of_turns = sql.prepare(&format!(
        "{ITEM} WHERE thread = ?1 AND turn IN (SELECT value FROM json_each(?2)) \
         AND {LANE_EDIT} ORDER BY rowid"
    ))?;
    let turns = serde_json::to_string(&turns)?;
    let rows = of_turns.query_map(params![thread, turns], read_item)?;
    let edits = rows.collect::<rusqlite::Result<_>>()?;
    Ok(Paged {
        items,
        edits,
        earlier,
    })
}

/// At most `most` of `thread`'s own entries before `before`, or its last,
/// in the order they came: from the first entry of the turn the oldest is
/// in, so no turn is read in part, and at most [`MOST_BYTES`] but one
/// turn, which comes whole however large it is.
fn page(
    sql: &Connection,
    thread: ThreadId,
    before: Option<ItemId>,
    most: u32,
) -> Result<(Vec<Item>, Option<ItemId>), Error> {
    let own = "thread = ?1 AND sub IS NULL";
    // Before `?2`, or before none when it is null: an entry the Task has
    // no more, as a rewind took it, has none before it.
    let below = "(?2 IS NULL OR rowid < (SELECT rowid FROM agents_items WHERE id = ?2))";
    let mut newest = sql.prepare(&format!(
        "{ITEM} WHERE {own} AND {below} ORDER BY rowid DESC LIMIT ?3"
    ))?;
    let rows = newest.query_map(params![thread, before, most], read_item)?;
    let mut items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    // Back to the first entry of the oldest turn read, the message that
    // asked for it (kept with no turn), with all that came since, a
    // message queued or a notice between its entries too: its turn whole,
    // and nothing left between this page and the one before.
    let oldest_turn = items.iter().rev().find_map(|item| item.turn);
    if let (Some(oldest), Some(turn)) = (items.last(), oldest_turn) {
        let mut rest = sql.prepare(&format!(
            "{ITEM} WHERE {own} AND {below} AND rowid >= \
             (SELECT MIN(rowid) FROM agents_items WHERE {own} AND (turn = ?3 OR \
             id = (SELECT message FROM agents_turns WHERE id = ?3))) ORDER BY rowid DESC"
        ))?;
        let asked = params![thread, oldest.id, turn];
        let rows = rest.query_map(asked, read_item)?;
        items.extend(rows.collect::<rusqlite::Result<Vec<_>>>()?);
    }
    // Weighed as it goes out: cut first.
    items.iter_mut().for_each(by_reference);
    within_bytes(&mut items);
    items.reverse();
    let earlier = match items.first() {
        Some(first) => {
            let before = sql.query_row(
                &format!("SELECT EXISTS ({ITEM} WHERE {own} AND {below})"),
                params![thread, first.id],
                |row| row.get::<_, bool>(0),
            )?;
            before.then_some(first.id)
        }
        None => None,
    };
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

/// Keeps of `newest`, newest first, the turns that fit in [`MOST_BYTES`],
/// each whole; the newest turn whatever it weighs. An entry of no turn,
/// as a notice, goes with the turn it came in.
fn within_bytes(newest: &mut Vec<Item>) {
    let mut bytes = 0;
    let mut kept = 0;
    let mut turn_starts = 0;
    let mut turn = None;
    for (at, item) in newest.iter().enumerate() {
        if item.turn.is_some() && item.turn != turn {
            if turn.is_some() {
                turn_starts = at;
            }
            turn = item.turn;
        }
        bytes += serde_json::to_vec(item).map_or(0, |json| json.len());
        if bytes > MOST_BYTES && turn_starts > 0 {
            kept = turn_starts;
            break;
        }
        kept = at + 1;
    }
    newest.truncate(kept);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Body, TurnId};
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

    /// Past 4 MiB the page ends at a turn's start; the newest turn comes
    /// whole however large it is.
    #[test]
    fn a_page_keeps_the_turns_that_fit_and_the_newest_whatever_it_weighs() {
        let (newest, middle, oldest) = (TurnId::new(), TurnId::new(), TurnId::new());
        let mb = 1024 * 1024;
        let mut notice = said(newest, 10);
        notice.turn = None;
        let mut items = vec![said(newest, mb), notice, said(newest, mb), said(middle, mb)];
        items.extend([said(middle, mb), said(oldest, 10)]);
        // Weighed as it goes out: cut first.
    items.iter_mut().for_each(by_reference);
    within_bytes(&mut items);
        assert_eq!(items.len(), 3, "the middle turn would pass 4 MiB");

        let mut large = vec![said(newest, 3 * mb), said(newest, 3 * mb), said(oldest, 10)];
        within_bytes(&mut large);
        assert_eq!(large.len(), 2, "the newest turn, whole");
    }
}
