//! The agents module's tables, as each step of its store made them: a
//! list that only grows, read in order.

pub const MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE agents_threads (
    id TEXT PRIMARY KEY,
    agent TEXT NOT NULL,
    -- Who started it, as JSON.
    author TEXT NOT NULL,
    title TEXT NOT NULL,
    -- The Harness's session as JSON: evidence, not identity (ADR 0002,
    -- decision 7).
    evidence TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX agents_threads_by_agent ON agents_threads (agent, updated_at);

CREATE TABLE agents_turns (
    id TEXT PRIMARY KEY,
    thread TEXT NOT NULL REFERENCES agents_threads (id),
    agent TEXT NOT NULL,
    -- Who asked for it, as JSON.
    author TEXT NOT NULL,
    -- The message that asked for this turn.
    message TEXT NOT NULL,
    state TEXT NOT NULL,
    reason TEXT,
    created_at INTEGER NOT NULL
);
CREATE INDEX agents_turns_by_thread ON agents_turns (thread, created_at);

CREATE TABLE agents_items (
    id TEXT PRIMARY KEY,
    thread TEXT NOT NULL REFERENCES agents_threads (id),
    turn TEXT,
    author TEXT NOT NULL,
    at INTEGER NOT NULL,
    body TEXT NOT NULL
);
CREATE INDEX agents_items_by_thread ON agents_items (thread);
"#,
    r#"
-- What kind of failure ended the turn, as JSON.
ALTER TABLE agents_turns ADD COLUMN failure TEXT;
"#,
    r#"
-- What the Thread runs with, and what its Harness last offered, as JSON;
-- and what each turn was sent with. Threads from before ran in their
-- Harness's own mode and asked a Person, so they stay Supervised.
ALTER TABLE agents_threads ADD COLUMN settings TEXT;
ALTER TABLE agents_threads ADD COLUMN offer TEXT;
ALTER TABLE agents_turns ADD COLUMN settings TEXT;
UPDATE agents_threads SET settings = '{"mode":"supervised"}';
"#,
    r#"
-- How full the Agent's context in the Thread is, as JSON.
ALTER TABLE agents_threads ADD COLUMN usage TEXT;
"#,
    r#"
-- The images messages carry; their bytes are files in .banda/images/.
-- One is added before its message is sent, and belongs to that message
-- once it is.
CREATE TABLE agents_images (
    id TEXT PRIMARY KEY,
    mime TEXT NOT NULL,
    name TEXT,
    size INTEGER NOT NULL,
    -- Who added it, as JSON.
    author TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    item TEXT REFERENCES agents_items (id)
);
CREATE INDEX agents_images_by_item ON agents_images (item);
"#,
    r#"
-- The Thread's queue waits for a Person: a stop or a restart held it.
ALTER TABLE agents_threads ADD COLUMN held INTEGER NOT NULL DEFAULT 0;
"#,
    r#"
-- A Thread names its Harness; the module fills it in for older Threads
-- from their Agents' files (ADR 0006).
ALTER TABLE agents_threads ADD COLUMN harness TEXT;
"#,
    r#"
-- When each turn began to run and when it ended, so a Thread can say how
-- long the Agent worked (ADR 0010, decision 4). Older turns have neither.
ALTER TABLE agents_turns ADD COLUMN started_at INTEGER;
ALTER TABLE agents_turns ADD COLUMN ended_at INTEGER;
"#,
    r#"
-- Who opened each turn (ADR 0018, decision 2). A turn from
-- before was the Agent's own when its message is a notice from Banda, and
-- its Person's otherwise.
ALTER TABLE agents_turns ADD COLUMN opener TEXT NOT NULL DEFAULT 'person';
UPDATE agents_turns SET opener = 'by_itself' WHERE message IN
    (SELECT id FROM agents_items WHERE json_extract(body, '$.kind') = 'notice');
"#,
    r#"
-- The other Thread of a turn another Thread's Agent opened (ADR 0019,
-- decision 4): the one that asked, for 'asked'; the one that answers, for
-- 'answered'. NULL for every other turn.
ALTER TABLE agents_turns ADD COLUMN from_thread TEXT;
"#,
    r#"
-- The ID the Harness gave each reply's message, which a fork of its
-- session goes to (ADR 0027).
ALTER TABLE agents_items ADD COLUMN harness_message TEXT;
"#,
    r#"
-- The Thread a Thread was forked from (ADR 0027, decision 3).
ALTER TABLE agents_threads ADD COLUMN forked_from TEXT;
"#,
    r#"
-- A Thread runs one turn at a time (ADR 0018, decision 2). A Thread that
-- ran two, as the Agent's own turn beside one the outbox ran, keeps the
-- latter, and the other was cut short.
UPDATE agents_turns
SET state = 'interrupted', reason = 'Banda stopped while the Agent worked.',
    ended_at = COALESCE(started_at, created_at)
WHERE state = 'running' AND id NOT IN (
    SELECT id FROM (
        SELECT id, ROW_NUMBER() OVER (
            PARTITION BY thread
            ORDER BY opener = 'by_itself', created_at DESC, id DESC
        ) AS kept
        FROM agents_turns WHERE state = 'running'
    ) WHERE kept = 1
);
CREATE UNIQUE INDEX agents_turns_one_running ON agents_turns (thread)
    WHERE state = 'running';
"#,
    r#"
-- A running turn was asked to stop: by a Person, or by Banda for a
-- message its Harness cannot take while it works (ADR 0018, decision 3).
ALTER TABLE agents_turns ADD COLUMN stopping INTEGER NOT NULL DEFAULT 0;
"#,
    r#"
-- What the turn's Agent tells its Person when it ends (ADR 0057).
ALTER TABLE agents_turns ADD COLUMN note TEXT;
"#,
    r#"
-- The notices another module posted for the Thread's Agent, as git's
-- after a commit from the Thread's card, and the message whose prompt
-- took them: NULL until one did, which sends them again in each of its
-- turns.
CREATE TABLE agents_notices (
    item TEXT PRIMARY KEY,
    thread TEXT NOT NULL,
    taken_by TEXT
);
CREATE INDEX agents_notices_untaken ON agents_notices (thread)
    WHERE taken_by IS NULL;
CREATE INDEX agents_notices_taken ON agents_notices (taken_by)
    WHERE taken_by IS NOT NULL;
"#,
    r#"
-- The Thread's latest snooze, as JSON (ADR 0074).
ALTER TABLE agents_threads ADD COLUMN snooze TEXT;
"#,
    r#"
-- The Thread's title before its Person last renamed it (ADR 0077).
ALTER TABLE agents_threads ADD COLUMN was_title TEXT;
"#,
    r#"
-- The Harness entry, the account, each turn ran on, kept as it starts
-- (ADR 0078, decision 2).
ALTER TABLE agents_turns ADD COLUMN harness TEXT;
"#,
    r#"
-- How a Thread's Full access was chosen (ADR 0083): 'fenced' where the
-- fence held whole, 'unfenced' by its Person where it did not. NULL for
-- any other mode, and for Full access from before the fence.
ALTER TABLE agents_threads ADD COLUMN full_access TEXT;
"#,
    r#"
-- When its Person archived the Thread, as JSON (ADR 0096): its host
-- keeps it beside the Later, as each window kept it before.
ALTER TABLE agents_threads ADD COLUMN archived TEXT;
"#,
    r#"
-- The latest ended turn of the Thread its Person saw (ADR 0096), beside
-- the archive; a rewind that takes that turn out clears it.
ALTER TABLE agents_threads ADD COLUMN seen TEXT;
-- When its Person last took a mark off the Thread by hand, unread or
-- unarchived: a window's old marks moved after leave it as they chose.
ALTER TABLE agents_threads ADD COLUMN cleared_at INTEGER;
"#,
    r#"
-- A snooze is called Later now (ADR 0098, decision 28).
ALTER TABLE agents_threads RENAME COLUMN snooze TO later;
"#,
    r#"
-- The sessions of each Harness the Thread ran on but its own now, by
-- where they live, as JSON: a Thread that goes back to one goes on with
-- it (ADR 0078, decision 5).
ALTER TABLE agents_threads ADD COLUMN sessions TEXT;
"#,
    r#"
-- A handoff is pending until its first ordinary prompt succeeds. A failed
-- attempt, a slash command or a restart must not consume its history.
ALTER TABLE agents_threads ADD COLUMN arrival TEXT;
"#,
    r#"
-- A Thread's sub-agents, each a lane of it (ADR 0103, decision 8): the
-- turn it started in, its root's for a nested one; the lane that started
-- it; its anchor, the entry where it shows; and its own words and state.
-- `stopping` is unused: Banda stops no sub-agent (ADR 0103, call 11), so
-- nothing writes it.
-- `evidence` is the Harness's child session, as JSON (ADR 0002, decision
-- 7): a Thread keeps one lane for each.
CREATE TABLE agents_subagents (
    id TEXT PRIMARY KEY,
    thread TEXT NOT NULL,
    turn TEXT NOT NULL,
    parent TEXT,
    item TEXT NOT NULL,
    title TEXT NOT NULL,
    role TEXT,
    model TEXT,
    state TEXT NOT NULL,
    why TEXT,
    can_stop INTEGER NOT NULL DEFAULT 0,
    stopping TEXT,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    prompt TEXT,
    report TEXT,
    evidence TEXT
);
CREATE UNIQUE INDEX agents_subagents_by_evidence ON agents_subagents (thread, evidence)
    WHERE evidence IS NOT NULL;
CREATE INDEX agents_subagents_by_thread ON agents_subagents (thread);

-- The lane an entry is of; NULL for the Thread's own. A lane's Question
-- is the Thread's, NULL here, and names its lane in its body.
ALTER TABLE agents_items ADD COLUMN sub TEXT;
CREATE INDEX agents_items_by_sub ON agents_items (sub) WHERE sub IS NOT NULL;
"#,
    r#"
-- How many lines each turn's tool calls changed, with its sub-agents'
-- edits (ADR 0103, decision 8), as JSON, kept as it ends so the list says
-- it without reading its diffs again (ADR 0098, decision 8). NULL when it
-- changed none, and for turns that ended before.
ALTER TABLE agents_turns ADD COLUMN changed_lines TEXT;
"#,
    r#"
-- The Thread whose Agent started the Thread through Banda: its parent
-- (ADR 0098, decision 24). A Thread from before takes it from its
-- `author`, who wrote its `thread.started` too, when that is the Agent
-- of another Thread: the latest, as `thread_of` finds it. A fork is no
-- one's child.
ALTER TABLE agents_threads ADD COLUMN parent TEXT;
UPDATE agents_threads SET parent = (
    SELECT p.id FROM agents_threads p
    WHERE p.agent = json_extract(agents_threads.author, '$.id')
      AND p.id != agents_threads.id
    ORDER BY p.updated_at DESC, p.id DESC LIMIT 1
)
WHERE forked_from IS NULL AND json_extract(author, '$.kind') = 'agent';
"#,
    r#"
-- The messages a Person searches (ADR 0098, decision 17): each message's
-- text, its Person's and its Agents', under its item's rowid, and the
-- item's ID beside it (`search.rs`). The tokenizer folds case in every
-- script, and Latin accents.
CREATE VIRTUAL TABLE agents_search USING fts5(
    text, item UNINDEXED, tokenize = 'unicode61 remove_diacritics 2'
);
-- How far the index came with the messages written before it: those
-- with a rowid below this are not in it yet; 0 once none is left.
CREATE TABLE agents_backfill (below INTEGER NOT NULL);
INSERT INTO agents_backfill SELECT COALESCE(MAX(rowid), 0) + 1 FROM agents_items;
"#,
    r#"
-- A Thread's Crews (ADR 0103, decisions 2, 9 and 10): the turn it started
-- in, its anchor, Claude's task and run it is, as raw frames name them;
-- its script's title, description and phases, and its agents, as JSON;
-- its state, and what it gave back. `went_on` is the turn Claude went on
-- with by itself after it ended.
CREATE TABLE agents_crews (
    id TEXT PRIMARY KEY,
    thread TEXT NOT NULL,
    turn TEXT NOT NULL,
    item TEXT NOT NULL,
    task TEXT NOT NULL,
    run TEXT,
    title TEXT NOT NULL,
    description TEXT,
    phases TEXT NOT NULL,
    agents TEXT NOT NULL,
    state TEXT NOT NULL,
    why TEXT,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    tokens INTEGER,
    log TEXT,
    script TEXT,
    result TEXT,
    went_on TEXT
);
CREATE UNIQUE INDEX agents_crews_by_task ON agents_crews (thread, task);
CREATE INDEX agents_crews_by_state ON agents_crews (state);

-- A lane's Crew and phase, whether it runs in the background, and the
-- tool use that launched it, which ties it to Claude's raw frames.
ALTER TABLE agents_subagents ADD COLUMN crew TEXT;
ALTER TABLE agents_subagents ADD COLUMN phase INTEGER;
ALTER TABLE agents_subagents ADD COLUMN background INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agents_subagents ADD COLUMN launch TEXT;

-- The Crew a call of the Thread's is, as one of its agents made it between
-- turns: it ends as the Crew ends.
ALTER TABLE agents_items ADD COLUMN crew TEXT;
CREATE INDEX agents_items_by_crew ON agents_items (crew) WHERE crew IS NOT NULL;
"#,
    r#"
-- Where the Person wrote a message from, as JSON (ADR 0122): their
-- window's machine, and whether it was the Task's. NULL when no window
-- said, and for every item but a Person's message. And the one the
-- Thread's session was last told of: NULL while it was told of none.
ALTER TABLE agents_items ADD COLUMN written_from TEXT;
ALTER TABLE agents_threads ADD COLUMN told_from TEXT;
"#,
    r#"
-- The Copy of its Project's folder a Thread works in, by its name (ADR
-- 0145): kept as it starts, it stays. NULL for one that works in the
-- Project's folder, as every Thread from before did.
ALTER TABLE agents_threads ADD COLUMN copy TEXT;
"#,
    r#"
-- The Copies this App has to settle, by name (ADR 0145, decision 5): one
-- it makes, written before its folder is and until its Thread is, and
-- one whose last Thread it deletes, until its folder went or was kept.
-- One left here, as the engine stopped meanwhile, is found as the
-- Project opens. A Copy made by hand is never here.
CREATE TABLE agents_copies (
    name TEXT PRIMARY KEY,
    made_at INTEGER NOT NULL
);
"#,
    r#"
-- Where each Task that left this Project went (ADR 0150, decision 7): a
-- window that was closed as it moved asks as it next opens, and puts
-- its Panes again there. The row goes as the Task comes back.
CREATE TABLE agents_left (
    thread TEXT PRIMARY KEY,
    project TEXT NOT NULL,
    machine TEXT,
    at INTEGER NOT NULL
);
"#,
    r#"
-- A Thread's Plan (ADR 0163): the steps of its work as its Agent keeps
-- them, as JSON. NULL while it has none.
ALTER TABLE agents_threads ADD COLUMN plan TEXT;
"#,
    r#"
-- What each Task waits on (ADR 0159, decision 2): a subject of an App's
-- facts, in that App's own words, as a pull request's address. News of
-- it is told the Task's Agent.
CREATE TABLE agents_waits (
    thread TEXT NOT NULL,
    source TEXT NOT NULL,
    subject TEXT NOT NULL,
    set_at INTEGER NOT NULL,
    PRIMARY KEY (thread, source, subject)
);
CREATE INDEX agents_waits_on ON agents_waits (source, subject);
"#,
    r#"
-- The turn a Thread's Plan was last kept in (ADR 0163): its Agent is
-- reminded of a Plan a later turn ended without. NULL once it was
-- reminded, and for a Plan kept before this was.
ALTER TABLE agents_threads ADD COLUMN plan_turn TEXT;
"#,
    r#"
-- Who of another Project of this machine wrote a turn's message: the
-- Task that asked, with the chain of those that wait for it, or the one
-- that answers (ADR 0166, `elsewhere.rs`), as JSON; for one that
-- answers, the turn whose answer it is, kept once.
CREATE TABLE agents_askers (
    turn TEXT PRIMARY KEY,
    asker TEXT NOT NULL,
    answers TEXT UNIQUE
);
"#,
    r#"
-- The Tasks of other Projects of this machine that wait for a turn of a
-- Task of this one to end (ADR 0166, decision 5; `elsewhere.rs`): told
-- once, and then no longer kept.
CREATE TABLE agents_watchers (
    thread TEXT NOT NULL,
    project TEXT NOT NULL,
    watcher TEXT NOT NULL,
    PRIMARY KEY (thread, project, watcher)
);
"#,
    r#"
-- The messages of other Projects' Agents that wait for the Person's yes
-- (ADR 0166, decision 3; `elsewhere.rs`): each by the Question that
-- asks for it, with who wrote it, as JSON, until it is answered.
CREATE TABLE agents_held (
    item TEXT PRIMARY KEY,
    thread TEXT NOT NULL,
    held TEXT NOT NULL,
    at INTEGER NOT NULL
);
"#,
    r#"
-- Where a Thread stands for its Person, as the engine last said it by
-- `thread.stands` (ADR 0169), as JSON: a change is said once. NULL until
-- it was said of.
ALTER TABLE agents_threads ADD COLUMN stands TEXT;
"#,
    r#"
-- What a wait is called where it shows, in its App's words, as a pull request's number
-- (ADR 0168, decision 5). NULL for one kept before this was.
ALTER TABLE agents_waits ADD COLUMN label TEXT;
"#,
    r#"
-- What this Project does with a message from an Agent of a Project its
-- Person has not trusted (ADR 0166, decision 3), as JSON: `accept`,
-- `hold` or `refuse`. The row of project '' says it for every such
-- Project, and none is `hold`; a row of a Project's ID says it for that
-- one, as its Person's "always from this Project" does.
CREATE TABLE agents_inbound (
    project TEXT PRIMARY KEY,
    says TEXT NOT NULL
);
"#,
    r#"
-- How long a wait lasts with no news of its subject, and until when by now, both in
-- milliseconds (ADR 0168, decision 6). One kept before this was lasts a day from here:
-- what news came of it before was not kept.
ALTER TABLE agents_waits ADD COLUMN lasts INTEGER;
ALTER TABLE agents_waits ADD COLUMN until INTEGER;
UPDATE agents_waits SET lasts = 86400000,
    until = CAST(strftime('%s', 'now') AS INTEGER) * 1000 + 86400000;
"#,
    r#"
-- What the engine last said a Person may do in the Thread, by the fact
-- `thread.can` (ADR 0170, decision 2), so it says only what changed.
ALTER TABLE agents_threads ADD COLUMN said TEXT;
"#,
    r#"
-- What a Thread's session was told of Banda as it last opened (ADR 0165,
-- decision 6): as its details name it, as JSON, and the whole text. Apart
-- from the Thread's row, which each of its entries writes again.
CREATE TABLE agents_told (
    thread TEXT PRIMARY KEY,
    told TEXT NOT NULL,
    text TEXT NOT NULL
);
"#,
    r#"
-- A Thread's questions, found without reading its every item: the list of
-- Tasks asks each Thread for its open ones. The query names the kind in
-- these words, or the index is not taken.
CREATE INDEX agents_items_questions ON agents_items (thread)
    WHERE json_extract(body, '$.kind') = 'question';
"#,
    r#"
-- The asking Task's entry of what asked a turn (ADR 0166, decision 11).
CREATE TABLE agents_sent (
    turn TEXT PRIMARY KEY,
    item TEXT NOT NULL
);
"#,
    r#"
-- A turn a restart cut, which Banda went on with once (ADR 0018,
-- decision 4, amended): a restart that cuts it again leaves it cut.
ALTER TABLE agents_turns ADD COLUMN restarted INTEGER NOT NULL DEFAULT 0;
"#,
    // A row while the engine drains before a restart (`queue.rs`).
    "CREATE TABLE agents_drains (since INTEGER NOT NULL);",
    r#"
-- The answers of other Projects' Tasks that came for a Task of this one
-- (ADR 0166, decision 3; `elsewhere.rs`), each by the turn it answers:
-- one held or not let in opens no turn, and is taken once all the same.
CREATE TABLE agents_answers (turn TEXT PRIMARY KEY, thread TEXT NOT NULL);
INSERT INTO agents_answers SELECT a.answers, t.thread FROM agents_askers a
    JOIN agents_turns t ON t.id = a.turn WHERE a.answers IS NOT NULL;
"#,
    // A Task's kind (ADR 0185): an ordinary one, or an Arc.
    "ALTER TABLE agents_threads ADD COLUMN kind TEXT NOT NULL DEFAULT 'task';",
    "DELETE FROM agents_answers WHERE thread IN (SELECT thread FROM agents_left) AND thread NOT IN (SELECT id FROM agents_threads);", // what Tasks that left took before they took it along (#3142)
    // What an Arc hears, and what it was woken for once (`arcs.rs`, `wakes.rs`).
    "ALTER TABLE agents_threads ADD COLUMN hears TEXT; CREATE TABLE agents_woken (arc TEXT NOT NULL, task TEXT NOT NULL, cause TEXT NOT NULL, mark TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (arc, task, cause, mark));",
    // A turn's items, as an Arc's unread are read by the turns after its
    // `seen` (ADR 0187, decision 8).
    "CREATE INDEX agents_items_by_turn ON agents_items (turn);",
    "ALTER TABLE agents_threads ADD COLUMN main INTEGER NOT NULL DEFAULT 0;", // the Person's main Arc (ADR 0187; `arcs.rs`)
    "ALTER TABLE agents_threads ADD COLUMN pinned INTEGER;", // when its Person pinned the Task (#3205; `marks.rs`)
    "ALTER TABLE agents_turns ADD COLUMN news TEXT;", // the wait whose news opened the turn, by its label (#3300; `waits.rs`)
    "CREATE INDEX agents_items_by_writer ON agents_items (thread, author) WHERE json_extract(body, '$.kind') = 'message'; CREATE INDEX agents_items_by_answerer ON agents_items (thread, json_extract(body, '$.answered_by')) WHERE json_extract(body, '$.answered_by') IS NOT NULL;", // who wrote into a Task, read before each of its Agent's calls (#3374; `starters.rs`)
    "CREATE TABLE agents_queued (id TEXT PRIMARY KEY, key TEXT NOT NULL);", // a message that waits in the outbox for another Project's Task: its command, and its outbox key (#3048; `queued.rs`)
    "CREATE INDEX agents_items_by_editor ON agents_items (thread) WHERE json_extract(body, '$.edited_by') IS NOT NULL;", // who changed a waiting message, a writer too (#3407; `starters.rs`)
    r#"
-- Each Person's own marks of a Task (#3425; `marks.rs`, their one
-- writer): the latest turn they saw, their Later, when they last took a
-- mark off by hand, and their pin, as `agents_threads` kept them for its
-- one Person, which `marks::moved_in` moves here as the engine opens.
-- Archive stays the Task's, shared.
CREATE TABLE agents_views (
    thread TEXT NOT NULL,
    person TEXT NOT NULL,
    seen TEXT,
    later TEXT,
    cleared_at INTEGER,
    pinned INTEGER,
    PRIMARY KEY (thread, person)
);
"#,
    // Who wrote into a Task and when they last did, by this index alone,
    // as `rings.rs` reads whom it rings (#3425). A module drops no index,
    // so `agents_items_by_writer` stays beside it.
    "CREATE INDEX agents_items_by_writer_at ON agents_items (thread, author, at) WHERE json_extract(body, '$.kind') = 'message';",
    "ALTER TABLE agents_waits ADD COLUMN words TEXT;", // what the Agent meant to do as its wait ends, its own words, said back in its Task alone; NULL where it said none (#3446; `waits.rs`)
    r#"
-- A Task's move that was asked and has not ended (#3700; `moving.rs`):
-- its ask, written with its job, whose payload names it. It goes as its
-- Task is deleted or leaves (`store.rs`).
CREATE TABLE agents_moves (
    thread TEXT PRIMARY KEY,
    id TEXT NOT NULL,
    asked TEXT NOT NULL
);
"#,
    // Whether the step of a move that nothing undoes began, so a cancel and
    // its job decide by one thing (#3706).
    "ALTER TABLE agents_moves ADD COLUMN arriving INTEGER NOT NULL DEFAULT 0;",
    "ALTER TABLE agents_turns ADD COLUMN calls_from INTEGER;", // when its end began to call its Person, where the wait it went into ended after it with no turn; NULL else (#3715; `waits.rs`)
    // A Task something happened in since its archive left it (ADR 0096): its
    // mark goes, as `writer::touched` takes it off since (#3197).
    "UPDATE agents_threads SET archived = NULL WHERE updated_at > json_extract(archived, '$.at');",
    "DELETE FROM agents_told WHERE thread NOT IN (SELECT id FROM agents_threads);", // what the sessions of Tasks that left were told, as they did not take it along (#3117)
    // Whether a Task's title is settled (#3896; `titles.rs`): its Person
    // gave it or kept it, or the engine named it once.
    "ALTER TABLE agents_threads ADD COLUMN titled TEXT; UPDATE agents_threads SET titled = 'true' WHERE was_title IS NOT NULL; UPDATE agents_threads SET was_title = NULL WHERE was_title = title;",
    // Who asked the turns of Tasks that left, which each takes along since
    // (#3738): one that comes back is as it came, with none beside it.
    "DELETE FROM agents_askers WHERE turn NOT IN (SELECT id FROM agents_turns);",
    r#"
-- How a Task came here by a move, kept a day (#3938; `moving/came.rs`): the
-- move, its Task, and what gives its copy back, as JSON; no Task for one
-- given back before it landed, which lands no more.
CREATE TABLE agents_landed (
    id TEXT PRIMARY KEY,
    thread TEXT,
    at INTEGER NOT NULL,
    came TEXT
);
"#,
    "ALTER TABLE agents_threads ADD COLUMN ran TEXT;", // what a Task's last turn ran with, which its divider is said against (#3529; `divider.rs`)
    // The moves the landings a job began are known as where they went, so a
    // job cut short by a restart asks their copies back (#3938).
    "ALTER TABLE agents_moves ADD COLUMN landings TEXT NOT NULL DEFAULT '[]';",
    "ALTER TABLE agents_threads ADD COLUMN reactions_read INTEGER;", // when its Agent last read its Person's reactions (#4146; `reactions.rs`)
    // The words of the times that opened a turn, which its Stop ends
    // (#4153; `waits.rs`): a turn Banda opened that may still be stopped
    // takes those of its Task's times its news names, as its Stop matched
    // before.
    r#"
ALTER TABLE agents_turns ADD COLUMN times TEXT NOT NULL DEFAULT '[]';
UPDATE agents_turns SET times = (
    SELECT json_group_array(w.subject) FROM agents_waits w
    WHERE w.thread = agents_turns.thread AND w.source = 'agents.time'
      AND instr(', ' || agents_turns.news || ', ', ', ' || w.label || ', ') > 0
)
WHERE opener = 'told' AND news IS NOT NULL AND state IN ('queued', 'running');
"#,
    "ALTER TABLE agents_threads ADD COLUMN summarised INTEGER;", // its session was compacted since its Agent was told what it owes (#4233; `divider.rs`)
    "ALTER TABLE agents_threads RENAME COLUMN summarised TO forgot;", // what its Agent lost since it was told: 1 summarised, 2 a session afresh (#4236; `divider::Forgot`)
    r#"
-- The pointers of another machine's Tasks at a Question of a Task of this
-- Project (#4096; `points.rs`): `entry` of the Task `pointer` of Project
-- `project` points at `item` of `thread`. Told once as it is answered or
-- closed, and then no longer kept; they go as `thread` leaves.
CREATE TABLE agents_pointer_watches (
    item TEXT NOT NULL,
    thread TEXT NOT NULL,
    project TEXT NOT NULL,
    pointer TEXT NOT NULL,
    entry TEXT NOT NULL,
    PRIMARY KEY (item, project, entry)
);
"#,
    "ALTER TABLE agents_views ADD COLUMN hidden TEXT;", // when a Person archived a Task for themselves alone, as `{at}`, the Task's own `archived` beside it (#3425; `marks.rs`)
    // Of a side chat (#4909, ADR 0209; `sides.rs`), the Task it stands
    // beside and that one's turn its session was forked at.
    "ALTER TABLE agents_threads ADD COLUMN side_of TEXT;
     ALTER TABLE agents_threads ADD COLUMN side_at TEXT;
     CREATE INDEX agents_sides ON agents_threads (side_of) WHERE side_of IS NOT NULL;",
    // An Arc's pointer `follows` what comes of the answer (#4673;
    // `points.rs`): its row stays past it, with the message that is the
    // `answer`, until the turn that takes that message ends.
    r#"
ALTER TABLE agents_pointer_watches ADD COLUMN follows INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agents_pointer_watches ADD COLUMN answer TEXT;
CREATE INDEX agents_pointer_watches_answered ON agents_pointer_watches (thread)
    WHERE answer IS NOT NULL;
"#,
    "ALTER TABLE agents_threads ADD COLUMN arc_since INTEGER;", // when a Task became the Arc it is: what came to its Person's turn before was no news to it (#4778); unread since ADR 0220, whose step takes it into what the main Arc asks
    // The Question discussed by a side chat's message (ADR 0209).
    "ALTER TABLE agents_items ADD COLUMN side_question TEXT;",
    "ALTER TABLE agents_turns ADD COLUMN forgotten INTEGER NOT NULL DEFAULT 0;", // whether its Thread's session holds nothing of it, lost or cleared since (#4733; `divider.rs`)
    // The bounded part of the Task a side chat takes into a fresh session
    // when it cannot fork, kept through rewinds of either chat (#5006).
    "ALTER TABLE agents_threads ADD COLUMN side_history TEXT;",
    // Whether a Task carries an Arc's conversation (#3418;
    // `store/arc_talk.rs`): 2 for an Arc's Task and one that was (its
    // `arc_since` stays), 1 for each forked from or opened beside one
    // that does, as the rows say it now.
    r#"
ALTER TABLE agents_threads ADD COLUMN arc_talk INTEGER NOT NULL DEFAULT 0;
WITH RECURSIVE talk(id) AS (
    SELECT id FROM agents_threads WHERE kind = 'arc' OR arc_since IS NOT NULL
    UNION SELECT t.id FROM agents_threads t JOIN talk
        ON t.forked_from = talk.id OR t.side_of = talk.id
)
UPDATE agents_threads
    SET arc_talk = CASE WHEN kind = 'arc' OR arc_since IS NOT NULL THEN 2 ELSE 1 END
    WHERE id IN (SELECT id FROM talk);
"#,
    r#"
-- A backup can rewind the counter. Row zero names this Project's
-- series. A watched Task keeps the series it saw from each peer
-- in order, until the Task leaves.
CREATE TABLE agents_watch_series (
    seen INTEGER PRIMARY KEY,
    thread TEXT,
    project TEXT,
    id TEXT NOT NULL,
    CHECK ((seen = 0 AND thread IS NULL AND project IS NULL)
        OR (seen > 0 AND thread IS NOT NULL AND project IS NOT NULL)),
    UNIQUE (thread, project, id)
);
-- A request to wait on another Project's Task (ADR 0212). Keep the
-- earlier numbers while the wait lasts, so a delayed reply can be
-- told once. AUTOINCREMENT never reuses a number after a cancellation.
-- numbered is NULL until the other engine answers, then whether it
-- echoed the number. Only this Project keeps the Agent's words.
CREATE TABLE agents_remote_waits (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    series TEXT NOT NULL,
    thread TEXT NOT NULL,
    subject TEXT NOT NULL,
    project TEXT NOT NULL,
    numbered INTEGER
);
CREATE INDEX agents_remote_waits_on ON agents_remote_waits (thread, subject);
-- On the watched side an earlier registration can arrive even after
-- the turn ended. Keep the highest number even if an older engine
-- registers an unnumbered watch next. Existing watches are active.
ALTER TABLE agents_watchers ADD COLUMN watch INTEGER;
ALTER TABLE agents_watchers ADD COLUMN series TEXT;
ALTER TABLE agents_watchers ADD COLUMN active INTEGER NOT NULL DEFAULT 1;
ALTER TABLE agents_watchers ADD COLUMN numbered INTEGER NOT NULL DEFAULT 0;
"#,
    r#"
-- The other IDs this machine's owner goes by, among the Persons this
-- Project's rows name (#5215; `starters/names.rs`), each with the ID they
-- have here: a Task another machine of theirs began is theirs.
CREATE TABLE agents_owner_names (
    person TEXT PRIMARY KEY,
    owner TEXT NOT NULL
);
"#,
    // The turn whose end each watcher of another Project was told of last:
    // a watch that comes late is not told of it again (#4952).
    "ALTER TABLE agents_watchers ADD COLUMN told TEXT;",
    r#"
-- A turn stopped as it waited stands before those that ran (#5355;
-- `store/latest.rs`). Who saw one saw what came before it: their mark
-- names the latest of those that ran, or each would count as unread. One
-- that came after it stays unseen. One stopped before a turn's start was
-- kept ran if it has entries: it gets one, as its list says it. A Question
-- is none: Banda's own are written in a Task's latest turn.
UPDATE agents_turns SET started_at = created_at
    WHERE state = 'stopped' AND started_at IS NULL
      AND EXISTS (SELECT 1 FROM agents_items i WHERE i.turn = agents_turns.id
          AND json_extract(i.body, '$.kind') <> 'question');
UPDATE agents_views SET seen = COALESCE((
        SELECT t.id FROM agents_turns t JOIN agents_turns x ON x.id = agents_views.seen
        WHERE t.thread = agents_views.thread AND t.rowid < x.rowid
          AND t.state NOT IN ('queued', 'running', 'withdrawn')
          AND (t.state <> 'stopped' OR t.started_at IS NOT NULL)
        ORDER BY t.rowid DESC LIMIT 1), seen)
    WHERE seen IN (SELECT t.id FROM agents_turns t
        WHERE t.state = 'stopped' AND t.started_at IS NULL);
"#,
    r#"
-- Whose a Task an Agent began is, by the ID the rows have for them, kept as
-- it begins (#5368; `starters.rs`): the Task whose Agent did may go, or this
-- one move. Empty where its author says it, and where no one is known. Those
-- there take it as `starters::up` read it until now.
ALTER TABLE agents_threads ADD COLUMN person TEXT;
WITH RECURSIVE began (task, parent, kind, id) AS (
    SELECT id, parent, json_extract(author, '$.kind'), json_extract(author, '$.id')
        FROM (SELECT id, parent, CASE WHEN json_valid(author) THEN author END AS author
              FROM agents_threads)
), up (task, parent, kind, id, steps) AS (
    SELECT task, parent, kind, id, 0 FROM began WHERE kind = 'agent'
    UNION ALL
    SELECT up.task, began.parent, began.kind, began.id, up.steps + 1
        FROM up JOIN began ON began.task = COALESCE(up.parent, (
            SELECT t.id FROM agents_threads t WHERE t.agent = up.id
            ORDER BY t.updated_at DESC LIMIT 1))
        WHERE up.kind = 'agent' AND up.steps < 1000
)
UPDATE agents_threads SET person = up.id FROM up
    WHERE up.task = agents_threads.id AND up.kind = 'person';
"#,
    r#"
-- A Task's turns stand by their rows, not by a clock (#5128): SQLite ends
-- each entry of an index with the row's, so this one reads them in order,
-- as `agents_turns_by_thread` does by the clock.
CREATE INDEX agents_turns_in_order ON agents_turns (thread);
"#,
    // Where in the log a wait on an App's fact began, or its Agent was told
    // last (ADR 0217; `waits/facts.rs`); NULL on every other wait.
    "ALTER TABLE agents_waits ADD COLUMN place INTEGER;",
    r#"
-- An Arc is told of other Tasks only while it asked to be (ADR 0220;
-- `waits/tasks.rs`). The main Arc there asks for every Task, since it is an
-- Arc: what came while Banda was off is told, once, and with it what stands
-- still of which another Arc was told in its place. Every other reads once,
-- as the engine starts, that it is told no more by itself.
INSERT INTO agents_waits (thread, source, subject, set_at, label, lasts, until)
    SELECT id, 'agents.tasks', 'person', COALESCE(arc_since, created_at),
        'every Task', 0, 9223372036854775807
    FROM agents_threads WHERE kind = 'arc' AND main;
CREATE TABLE agents_arcs_untold (arc TEXT PRIMARY KEY);
INSERT INTO agents_arcs_untold
    SELECT id FROM agents_threads WHERE kind = 'arc' AND NOT main;
"#,
    r#"
-- Whose a turn no Person's message opened is, and a wait: the Person's its
-- Agent worked for then (#5369; `starters::whose_turn`); and what waits for
-- a Person's yes, or for another machine, `stopped` once they left
-- (`queued.rs`). NULL: as before, whose the Task is.
ALTER TABLE agents_turns ADD COLUMN person TEXT;
ALTER TABLE agents_waits ADD COLUMN person TEXT;
ALTER TABLE agents_held ADD COLUMN person TEXT;
ALTER TABLE agents_queued ADD COLUMN person TEXT;
ALTER TABLE agents_queued ADD COLUMN at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agents_queued ADD COLUMN stopped INTEGER NOT NULL DEFAULT 0;
CREATE INDEX agents_turns_by_person ON agents_turns (person) WHERE person IS NOT NULL;
CREATE INDEX agents_turns_by_message ON agents_turns (message);
CREATE INDEX agents_turns_waiting ON agents_turns (state, thread) WHERE state = 'queued';
"#,
    r#"
-- Whether Banda gave an Arc the news it is told, as it does the main Arc,
-- and takes back alone (#5511; `waits/tasks.rs`). What an Agent meant to do
-- at each says it asked for that itself; an ask of a main Arc's with no such
-- words, made in the hours since the update above, reads as given.
ALTER TABLE agents_waits ADD COLUMN given INTEGER NOT NULL DEFAULT 0;
UPDATE agents_waits SET given = 1
    WHERE source = 'agents.tasks' AND subject = 'person' AND words IS NULL
    AND thread IN (SELECT id FROM agents_threads WHERE kind = 'arc' AND main);
"#,
    r#"
-- Who wrote in a Task or up its chain, kept as those words go with a Task
-- deleted, moved or rewound (`starters/wrote.rs`), as its entries named them.
CREATE TABLE agents_wrote (
    thread TEXT NOT NULL, agent TEXT NOT NULL, author TEXT NOT NULL,
    UNIQUE (thread, author)
);
CREATE INDEX agents_wrote_by_agent ON agents_wrote (agent, author);
"#,
    r#"
-- Whose each message a Task sent another Project is, by the ID that went with
-- it (#5369; `sent/whose.rs`); no one's where they were not known.
CREATE TABLE agents_asked (
    item TEXT PRIMARY KEY, thread TEXT NOT NULL, asked TEXT NOT NULL, person TEXT
);
CREATE INDEX agents_asked_by_thread ON agents_asked (thread);
CREATE INDEX agents_asked_by_person ON agents_asked (person) WHERE person IS NOT NULL;
"#,
    r#"
-- Up to which change what each removed member had here has ended (#5369;
-- `starters/gone.rs`): the fact that removed them, or made them one again.
CREATE TABLE agents_gone (person TEXT PRIMARY KEY, fact TEXT NOT NULL);
-- And the last message and turn, by rowid, each Task had here then: theirs up
-- to those are from before, whatever a clock says.
CREATE TABLE agents_before (
    thread TEXT NOT NULL, person TEXT NOT NULL,
    item INTEGER NOT NULL, turn INTEGER NOT NULL,
    PRIMARY KEY (thread, person)
) WITHOUT ROWID;
-- But the messages changed since, which are new for that Person.
CREATE TABLE agents_anew (
    item TEXT NOT NULL, person TEXT NOT NULL, thread TEXT NOT NULL,
    PRIMARY KEY (item, person)
) WITHOUT ROWID;
-- And of what they had sent another Project, that it is over: it goes with its
-- Task, where the marks above do not.
ALTER TABLE agents_asked ADD COLUMN over INTEGER NOT NULL DEFAULT 0;
"#,
    r#"
-- That the Project's log was read for who wrote in its older Tasks
-- (`starters/wrote/logged.rs`), and to where, for who looks into a store.
CREATE TABLE agents_log_read (through INTEGER NOT NULL);
"#,
    r#"
-- Who says whose a message is where its Person does not, `file` or `app`, and
-- whether a Task came in its Project's file (`store/filed.rs`).
ALTER TABLE agents_items ADD COLUMN said_by TEXT;
ALTER TABLE agents_threads ADD COLUMN from_file INTEGER NOT NULL DEFAULT 0;
"#,
    r#"
-- Whether a turn left its Person nothing (#5390; `TurnView::silent`), and
-- whether it went into a wait (`waits::into_wait`), kept as it ends: one from
-- before stays as it was written.
ALTER TABLE agents_turns ADD COLUMN silent INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agents_turns ADD COLUMN into_wait INTEGER;
"#,
    r#"
-- A wait on a change in what an App's call answers (ADR 0226;
-- `waits/calls.rs`): what it answered last, as JSON, when it last answered
-- and when that was last another answer, in milliseconds since the epoch,
-- and how many calls in a row gave none since. A look that changes nothing
-- is kept here alone, and writes no fact.
ALTER TABLE agents_waits ADD COLUMN answer TEXT;
ALTER TABLE agents_waits ADD COLUMN looked INTEGER;
ALTER TABLE agents_waits ADD COLUMN changed INTEGER;
ALTER TABLE agents_waits ADD COLUMN failed INTEGER NOT NULL DEFAULT 0;
"#,
    r#"
-- Every Arc is equal (ADR 0227; `arcs.rs`). The one that was main hears every
-- Project as its own setting now, and what it asked to be told of stays; no
-- code reads `main`, nor `given` of `agents_waits`, from here on. And each
-- has its place among its Person's: as they became Arcs, where that is
-- known, the one that was main before all.
ALTER TABLE agents_threads ADD COLUMN place TEXT;
UPDATE agents_threads
    SET place = printf('%012x', iif(main, 0, COALESCE(arc_since, created_at)))
        || substr(id, -12) || '8'
    WHERE kind = 'arc';
UPDATE agents_threads SET hears = NULL, main = 0 WHERE main;
"#,
    "ALTER TABLE agents_waits ADD COLUMN stands TEXT;", // how its subject stands, in its App's words, for a card; NULL where it said none (#5776; `waits.rs`)
    r#"
-- The Arc that leads the Task since it was handed on (ADR 0227, decision 8;
-- `handing.rs`). None while it is led by whose Agent started it, `parent`.
-- `lead_at` is since when: a Task that stood at its Person's turn before is
-- news to that Arc from then.
ALTER TABLE agents_threads ADD COLUMN lead TEXT;
ALTER TABLE agents_threads ADD COLUMN lead_at INTEGER;
"#,
    r#"
-- What a line kept for an Arc its Person put off is about, by its App and the
-- App's subject: of one, its Agent reads the last few (#5817;
-- `store::notices_of`). NULL for any other line.
ALTER TABLE agents_notices ADD COLUMN about TEXT;
"#,
];
