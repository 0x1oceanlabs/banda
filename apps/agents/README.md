# Agents

The agents App: Threads, turns, Questions, Visuals, sub-agents, and the
adapter that speaks to every Harness. Its engine part is `engine/`, its
Panes are `pane/` ([their files](pane/README.md)), and what it runs in
the window's main process is `desktop/`.
[The architecture](../../docs/architecture.md#modules) is the map this
page is one part of. A change to this App changes this page in the same
PR.

## What it does

A Task's list entry carries its Plan mode separately from its Plan steps
(ADR 0206). The list reads the setting with the Task and follows
`thread.started` and `thread.configured` without opening the Task.

- **Who a Task writes to and how** (ADR 0114) is one hook,
  `composer/choice.ts`: the account, the model and its effort, the
  handoff that asks first, and why a new Task starts on another, from the
  machine's accounts and limits and the session's Harness, settings and
  offer. Its rules are pure (`who.ts`, `how.ts`, `thread/moves.ts`), and
  one menu of accounts (`WhoMenu`) serves a started Task and a new one.
  Its "how", `useHow`, is the account page's Starts with too.

- **Another App writes into a Task's composer by Banda's verb**
  `draft.message@1` (ADR 0157), which `agents.task.draft` answers: the
  words go before the draft kept for the Task (`composer/drafts.ts`), or
  of a New Task, and its Pane opens. Nothing is sent: the Person reads and
  sends, as for pulls' "Fix with the Agent" (ADR 0154, decision 5).

- **A place that writes a Thread's messages** (the phone's box, #4422)
  takes the Thread's Send from `PaneProps.writes` (`thread/placed.ts`):
  what was written there goes as the composer's Send does, one at a
  time, and its refusal's words go back to the place, drawn nowhere in
  the Thread. A new Task there is made by its first send (#4452). The
  place is told whether a Question stands open (`asking`, #4513), and
  the Thread pads by what of it lies under the place's own controls
  (`--under-top`, `--under-bottom`, #4512).

- **A Task has a side chat** (ADR 0209): `agents.side_chat` answers the
  Thread to open, the latest while the Task went no further, else a new
  one whose session starts at its last ended turn (`rewinding::forked`).
  A running turn, a queued message and a sub-agent still at work never
  enter that snapshot. During the first turn the session starts empty.
  If the last reply came from another account, `rewinding::side_can_fork`
  checks that the same session arrived on the current account (`Moved::Same`)
  before using that reply as its fork point. When the session travels
  again before the next turn, `to_machine::arrival` keeps the account that
  actually ran the turn.
  Without a named reply, session evidence or Harness support for a fork,
  `effects` opens an independent session. Its first successful ordinary
  prompt reads `handoff::beside` through the Task's last ended turn, `side_at`.
  A bounded selection stays in `side_history` when a fork is unavailable
  or a rewind would remove those turns. Rewinding the side chat starts a fresh
  session with that history and its surviving entries. A side chat's
  `/clear` still holds if a rewind removes the divider itself. A switch
  reads only ended turns (`store::ended_items`), never messages waiting
  or taken back. A rewind forgets parked sessions even if a switch did
  not finish. Only
  `store/sides.rs` writes the mark, `agents_threads.side_of`, and the turn it
  knows the Task to, `side_at`. `store::thread_rows` leaves a marked one
  out, and so every list, count, card and Arc; `listing::asking` puts what
  it asks with its Task's Questions, and `standing::moved` says the Task's
  row again as a side chat's facts move it. Each message to it goes with
  `side_prompt` before it (`effects/prompting.rs`). When a Person opens it
  from a Question, `agents.send.discusses` names that entry on each message.
  Only its ID is kept (`agents_items.side_question`). The store accepts
  only an open Question of this Task. If it closes while the message
  waits, the words go without a quote. The Agent reads the open card's
  words as a quote, without defaults, secret fields, the draft or an answer.
  A Person asks for a draft with `agents.send.draft` alone (a message)
  or with `discusses` (an answer on a numbered page of that Question).
  A choice and its own words share a page. Only a field for plain words
  takes a draft. The message and `message.posted` keep the request and a
  short label. Editing it in the queue clears the request. Only the
  Harness reads the instruction, built at delivery by `draft_request`.
  Without a selection the latest tab can read a lone open Harness Question
  for ordinary discussion.
  Both paths require the Person's own message, including any edits, as
  `/clear` does (`store::person_message`). Rewinding the Task retires the
  first turn's empty snapshot before another Question can use that tab.
  A side chat is deleted with its Task. A move to another Project or
  machine takes every side chat with it. `to_project::group` collects the
  Task first. A departure or a give-back checks all the original rows and
  the set of tabs, then takes the Task out last. Links between members
  stay local. The final acknowledgement releases only the queues the move
  held (`writer::arrived`).
  Between machines, `to_machine/protocol.rs` defines the version of the
  move and exchanges pieces of the archive. `to_machine.rs` stages and
  checks one archive for the group. Its Persons stay who they are only
  where this engine knows that a Project here packed those very bytes
  (`to_machine/known.rs`); a Task that another machine brings is wholly
  its bringer's (ADR 0116, decision 5), and one that is neither is refused.
  The same move come again goes on with a copy the version before let
  land, which becomes wholly its bringer's too (`moving/rows/unsaid.rs`).
  An Agent has one Task in a Project, so none lands, from a Project here or
  a machine, whose Agent works in another Task there, nor whose rows name
  another Task's Agent, turn or entry (`moving/rows/others.rs`).
  Each tab keeps its own attachments, account and session. A pending fork
  can use the Task's journal if it landed. Without its session the tab
  starts fresh with the same bounded history as above.
  A Claude Code session may come back to a Project it left, where its
  Harness wrote its closing lines once the Task was packed. Where that
  copy went another way and no Task there has the session, it is set aside
  beneath `moves/`, to the sweep, and the copy that comes takes its place
  (`to_project::set_aside`, #5255), then that of the account's own copy
  (`newer` in the adapter's `sessions.ts`).
  Only the Task gets the Person's message for the move. A handoff reads
  only ended turns. A retry compares the group already there, including
  the last message by insertion order, without replacing files or journals.
  A move an Agent asked for (`agents.move_to`) is judged as the Task rests, by
  whom that Agent's Task works for then, the same after a restart. One no Task
  here has moves it only where the machine never had a second member
  (`to_project::move_task`). Cut short by a restart once it landed in the other
  Project, that one move is ended, as its asker's (`moving::begun`); not landed
  yet, it is judged anew, and refused leaves the Task whole. While the ask's
  `landings` say that a copy may stand there, the Task's line says only to look
  for it (`moving::stayed`).
  In the window it is the Pane `agents.side` (`thread/SidePane.tsx`), the Task's
  own drawn under another kind, which the item action `agents.side.open`
  opens in the Task's Group from the card's +, its menus, `/side` or
  a selection in one reply. Side chat on a waiting Question opens it
  with that Question in sight. The card supplies its public words and
  the way back. Only the original form takes a draft or an answer (#5373).
  The action's `quote` puts Markdown into the
  side chat's editor for the Person to read and change. The Task's
  shortcut (`agents.task.side`) reads its selection. Only the Person
  may use it or give `quote` or `ask`, which by itself sends words at
  once. A quote keeps the open discussion's answer field (#5336).
  When a side turn ends, `writer::end` posts one notice in its Task.
  `changes::side_notice` uses the Changed files calculation on completed
  tool calls only, including those of sub-agents. Only the changed paths
  are named, or their count if too long. As with other notices the Agent
  reads it with its next prompt. Shell writes without a reported diff and
  later edits by a background sub-agent are outside that turn's list.

- **A Task is of a kind** (ADR 0185): an ordinary one, or an Arc, which
  keeps its Person's work in view (`TaskKind`, `agents_threads.kind`, on
  `ThreadSummary` and `TaskCard`, said by `thread.kind`). Only `arcs.rs`
  writes it, for `agents.make_arc`, in a trusted Project. Since an
  Arc is woken unasked, which widens what its Agent does, its Person
  alone makes one, with `Trust`, as `projects.trust` asks; an Agent offers
  it (ADR 0227, decision 3). No other member changes it or turns it back.
  A Person starts a new
  one with `agents.send { arc: { hears?, title?, others? } }`, in one write
  (`arcs::start`): it is an Arc from its first message, and a `title` is
  its Person's, which no turn takes over. An Arc hears every
  Project, or those `hears` names (none named is every one).
  Its row in its own Person's list says which (`ListedThread::hears`,
  #3912), so a window has it while the Arc's machine is away. In
  another's list its row says whose it is (`ListedThread::of`, #5370).
  An Arc's row and card count its `unread` (ADR 0187, decision 8): the
  messages its own Agent wrote its Person in the turns after `seen`, or
  in its latest turn that began when none is seen, but a turn another
  Task asked (`store::unread`, for Arcs alone in `listing::listed`).
  `tasks` says the sum of the reader's own Arcs in the Project not
  archived, whatever its limit, as `arcs` `{unread, of}` (`model::ArcsUnread`),
  which windows before the section Arcs add up; today's reads each row's.
  Beside it, `arcs.waiting` counts the messages the Project's Tasks sent
  that wait in its outbox for another machine, by the Task they wait for
  (`queued::waiting_by`, from `agents_queued`): for it to answer, for its
  Banda to be updated, or behind an earlier one. Added over every list,
  for an Arc whose machine is away, it is how many wait for it, which
  the window is to show (#4224).
  `tasks {task}`, a window's alone, reads one Task's row as the whole
  list has it, with that sum, and no row for a Task this Project has
  not: the list (`pane/src/list/list.ts`, `readRow`) reads one row again
  after a fact only the engine can tell of that Task, and reads whole
  only for marks moved, a Task that came, a new title others wait on and
  an Arc deleted.

- **Every Arc is equal** (ADR 0227; `arcs.rs`): a Person has as many as
  they make, none above another, and any is archived, deleted or turned
  back into a Task as any, the last too. None is made in its place. The
  word `main` stays in the contract for an engine from before, which
  elects one of its own; no code here says it or reads it, and an
  `arc-main` effect such an engine left ends with nothing done. The
  update made hearing every Project the setting of the Arc that was main.
  `agents.arcs` says none of a Project not trusted.
- **A Person's first Arc is told of every Task from its start** (ADR 0227,
  decision 4): in the write that makes it, the core asks for `person`
  (`tasks::every`) where they have no other listed. The engine lists this
  machine's itself, those not archived of trusted Projects
  (`arcs::others_here`, and its own Project's in the write); of the other
  machines it knows by `others`, a hint of who asks, as the window has every
  machine's list. Left out, there is none: two first Arcs on machines apart
  are both told, which is better than none.
- **Who leads a Task is handed on** (ADR 0227, decision 8; `handing.rs`):
  `agents_threads.lead`, beside `parent`, empty until then. `parent`, who
  started it, never changes, nor whose the Task is with it. What wakes an
  Arc by its `started`, and `ListedThread::parent`, read the lead, else the
  parent (`store::lead_of`). `agents.hand_on {task, to}` runs on the Task's
  own machine, for its Person, or for the Agent of the Arc that leads it, by
  the engines' road where the Task is another Project's; `to` is an open Arc
  of the same Person, on any machine reached now (`wakes::Known`).
  The Task goes on, `thread.led` says it and a line in it. That an Arc is
  told of every Task (`person`), or of those it leads (`started`), its
  Person hands on with `agents.hear`, theirs alone, as it widens what wakes
  an Agent. A Task at its Person's turn as it is handed on is told the Arc
  it goes to (`wakes.rs`, `LED`), though it knew how the Task stood
  (`ArcWake::led`), and one away then as it catches up: the Task is news to
  it since `lead_at`, once. An Arc nothing would wake for the Task is
  refused: one that did not ask for what it leads, one of a Project whose
  words the Task's lets not in, and one of another Project where the Task
  has an Arc's talk in it. Not one whose own Project lets the Task's words
  not in: this machine does not know that.
- **The Arcs stand in their Person's order** (ADR 0227, decision 6):
  `agents_threads.place`, on the Arc's row (`ListedThread::place`), a text
  of hex digits compared as text, so every window sorts the Arcs of all
  machines alike and one drag writes one row, the dragged Arc's, with
  `agents.place_arc`, as a pin is written. An Arc gets its place as it
  becomes one (`arcs::made_at`): the moment, in 12 digits, then the last 12
  of its ID, then `8`. So it comes last, no two are equal, and as none ends
  in `0` another always fits between two. It keeps it through an archive
  and a move, and loses it turned back into a Task. A new place is said as
  `thread.kind`, at which a list reads the row again.

- **An Arc's Agent is told what an Arc is** (#4293): the Banda skill's
  topic `arc` (`skill/arc.md`) is the one text of it, in the glossary's
  words. As an Arc's session opens, it is told under where its Task is
  that it is an Arc and to read that topic (`rules/prompt.rs`), and its
  Person's `[arc] tells` and `turns-a-day` as they are then (`arc_is`,
  ADR 0207, decision 2), read where the signature is; a Task made an Arc
  is told so with its Memory's path, and its `[arc]` at its next session.

- **An Arc keeps a Memory of its own** (ADR 0185, decision 4; ADR 0156;
  `memory.rs`, #3626), its folder `memory/arcs/<arc>/` in the Project's
  data, by the Arc's ID. As its session opens, it is told its
  `MEMORY.md` (up to `memory::INDEX_MOST`, 8,000 characters, cut at a
  line), under a heading that says these are notes from files, not its
  Person's or Banda's word, and to keep what it learns there and nowhere
  else, not in its Harness's own memory, which Banda leaves alone (ADR
  0156, decision 7; `memory::ONLY_HERE`, #4474). A Task made an Arc is
  told it too. As each of its turns ends, Banda adds a line
  to `log/<date>.md`: when, what opened the turn, and the first line of
  the reply: the effect `arc-log`, queued where a turn's end is written
  (`writer.rs`), whoever opened it, so the turn never waits for it. The
  effect has the line whole, so it is written though the Arc moved since.
  Its topic files are the Agent's. A Task made an Arc is told the whole path
  of its Memory before its next message, as its running session was told
  nothing (#3869); one turned back is told after it that it is an ordinary
  Task again and writes nothing more there, so the line it reads last is
  how it stands (#3876). Its Person reads a short line of each, as the
  notice's `text`, and the Agent its `agent` in place of it: the path and
  what to do there are the Agent's (`notices::put`, #4129). Banda reads and writes there name by name through no link
  (`host::read_beneath`, `write_beneath`), and a file that is missing,
  not text or a link is read as nothing, and fails no start or end. The folder outlives the Arc turned back or deleted. A Project's
  move or backup carries it, and so does an Arc's own move
  (`memory::take`, #3627), to another Project or machine: whole, but for
  links and what is deeper than `host::copy_beneath` goes, in place of
  what an earlier stay of the Arc's left there. A file beside the folder,
  `memory/arcs/<arc>.carried`, says which states of the Memory were
  carried, by a hash of each, and how long each day of its log was then:
  what an earlier stay left goes beneath `moves/`, to the sweep, where it
  is one of them or no more than Banda's log, and the lines its log got
  since are added to the one that comes. So it goes too where the Agent deleted its whole
  folder since (#3721). One that was carried nowhere, as an engine from
  before #3627 leaves it, is kept beside the Arc's folder, as
  `memory/arcs/<arc>.earlier-<ID>/`, and the Arc's sessions in that
  Project are told so; Banda never removes it. A copy that fails puts
  back what was there. An engine that dies before the copy ends puts
  nothing back by itself, and need not: the Arc is still where it was,
  with its Memory whole, and the next move keeps the part that came
  aside and comes whole. A move the Memory stops says so and names the
  file (`to_project::refusal`, #3741): one Banda cannot read, as the copy
  says (`host::copy_beneath`, #3812), a link where the Memory goes, and
  one the machine it goes to cannot hold by its name, be it read there as
  another or too like one beside it (`memory::Landing`).
  The Harness's process is the Project's, so its fence hole is the whole
  `memory/arcs/`, in a trusted Project only: that an Arc writes only its
  own folder is held by the words it is told alone (#3628).

- **An Arc's goals are documents in its Memory** (ADR 0224;
  `memory::goals`, #5615): each plain file `goals/<name>.md` that has
  text, by its short goal: the file's first heading, or its first line
  of text where it has none. That one function reads them, through no
  link and no more than each file's start, for both who ask:
  `memory::told`, which tells a session as it opens each short goal and
  its document's path, before its Memory and outside `INDEX_MOST`, so a
  long `MEMORY.md` cuts none; and the `Read` call `agents.goals`,
  `{ thread }`, for the Arc's desk, whose `path` is there only for one
  who administers the machine (`Call::reaches_whole`), who alone opens a
  file of a Project's data. `memory::GOALS_MOST` bounds how many are
  told and listed, the first by their files' names. No goals, or a Task
  that is no Arc: nothing is told, and the list is empty. Nothing is
  kept of them in the database, and no event says one changed.

- **An Arc's details are a Task's card with sections of its own** (#5598,
  #5769; `thread/Details.tsx`, `thread/Desk.tsx`): one card, called
  Details, in one order: For you, Plan, On it, the modules' rows, Goals,
  Keeping an eye on, and last what it hears. Plan and the modules' rows
  are any Task's, the rest an Arc's; what is an Arc's alone this code
  calls its desk. "For you" is all that waits for its
  Person, one list from one function (`forYou`, `client/ui/src/lib/for-you.ts`):
  its own open Questions, those of the Tasks it leads, each once, and the
  steps of its Plan that wait. A row is `Listed.needs`, which `needsOf`
  (`list/rows.ts`) makes of a row's `asking` and `plan`. The list's
  length is the one count of it: over "For you", on the card's button at
  the Arc's head where the card is not in sight, and in the line over its
  message box (`AskBar`, which for an Arc takes this list in place of the
  chat's own). The Arc's line in the sidebar has no number (ADR 0227,
  decision 6). `web-for-you-readers` in
  `client/web/src/architecture.test.ts` holds who reads it. "On it" is
  the Tasks it leads that work now (`led.ts`'s group, read with `useLed`),
  three at most, with the way to all of them; "Plan", folded until opened,
  with the step now under its head; "Goals", what `agents.goals` answers, asked as the
  Arc opens, as a turn of its starts or ends and as its machine is back, a row opening its
  document with `show.file@1`; "Keeping an eye on", its row's `waits`,
  each by what is watched, with how often and when under it (#5698), folded until opened, its
  head saying how many, or "1 of 3 no answer". "Hears" (`HearsLine.tsx`)
  is its row's `hears`: pressed, a menu changes it by `agents.make_arc`, to
  every Project or to those ticked, of its own machine; the last one
  ticked stays, as the engine takes none named for every one. A section
  with nothing is not drawn, but "For you", whose head says "Nothing
  needed", so a new Arc has a card from its start; git's Changes shows in
  it only where there are some. While its machine is away the card says as
  of when it is, and neither stops a wait nor changes what it hears. What a Task put off asks is not counted until it
  wakes; another member's Arc, and an Arc in a window that lists nothing,
  have the card of any Task. A row of
  "For you" leads to where the thing is: in the chat, or, for a led
  Task's Question the Arc did not point at, the Task. The Thread reads an
  Arc's own row whole (`writersSource`), as a wait's words are its
  reader's own.
- **A Task at its Person's turn wakes the Arcs that asked for it** (ADR
  0185, decision 6; ADR 0220; `wakes.rs`). An Arc's Agent asks with `wait`
  and `tasks`: `started`, the Tasks it started in any Project; `project`,
  its own Project's or the one `project` names, which the Arc hears;
  `person`, every one's it hears; and with `off` for no more of that. Each
  is a wait of its own (`waits/tasks.rs`, a row of `agents_waits` under
  `agents.tasks`), which no time ends and `off` alone leaves. It is the
  Arc's own Person's, whoever's turn asked (#5369). It is no end
  a turn waits for, so the Arc that has it alone stands Open
  (`store::waits_on`), and "Stop waiting" ends it with the rest. Banda
  asks for `person` for a Person's first Arc as it starts, and for no other
  (`tasks::every`): from then on it is as its Agent's own. The update to ADR
  0220 told the Arcs there were, but the main one then, that they are told
  of nothing by themselves, once (`tasks::untold`). The listener `arc-wakes` hears `thread.stands`;
  where `counts::for_person` holds, it queues the effect `wake-arcs` in
  the same transaction, marked with the Task's latest turn and why it
  calls (`Calls`): a turn that ended well with a step of its Plan
  waiting for its Person calls as that step, Held, at once, where
  `waits-in-inbox` keeps such a Task in Your turn, though its Person's
  card says Done until they see it; so an Arc that hears only what needs
  it hears it then, and one told of all hears it once (`cause_of`;
  an Arc's read of `tasks` counts a Done as that Held too, #4730). The
  effect reads the Arcs of the Task's Person with
  `agents.arcs`, on this machine and on the others of the network, each
  Project answering for who began the Task, whoever wrote in it since, as
  the kernel names them there (`starters::arcs_elsewhere`, #5302), none
  from a Project not trusted or archived. A read stands ten minutes, a
  minute where a Project did not answer or whom the Task is for went
  unread; a new Arc here reads again, and so does an
  `agents.at_turn` asked, as an Arc of another machine, made now or met
  again, catches up (#4580). It carries
  `agents.wake_arc` to each that asked for the Task (`ArcOf.asked`;
  `tasks::covers`), and none is told in the place of one that is away. The
  Arc's engine judges it anew by what the Arc asks there now, whatever the
  other said: once, where two of its waits cover the Task. It
  (`wakes::woken`) opens a turn with Banda's own line,
  no words of the Task's: its notice names the Task by its ID alone
  (`Body::Notice.task`, as the catch-up's of one Task does), and the
  Pane reads its title by the Person's own `tasks` across their
  Projects, after the line (#4613), and again as one of this
  machine is renamed (#4750); one of another machine has the title
  the window lists it by (`useTitleElsewhere`, #4729). It opens it once for the same Arc, Task, cause and turn
  (`agents_woken`, a week), in a trusted Project, for an Arc of the same
  Person. A Task the Arc's Agent read in `tasks` at its Person's turn is
  kept as told so too (`wakes::shown`, by the turn its card's `turn`
  says, #4583): its wake after opens no turn. A turn Banda opened on an App's news keeps that wait's label
  (`agents_turns.news`, made with the turn by `waits::tell_both`), and
  the wake carries it as `told`: the line says "on Banda's news of #7" (#3300); not for a
  Task woken from Later nor from a Project not trusted. Where either
  Project's Person holds or refuses the other's words by name
  (`elsewhere::named_out`, #3518), no wake goes between them: the Task's
  Project wakes none of that one's Arcs, and answers its `agents.at_turn`
  with none; the Arc's Project lets none in, nor reads one as it catches
  up. With
  `[arc] turns-a-day` in its machine's `agents.toml` (decision 8), once
  Banda opened that many of the Arc's turns since midnight there, a
  wake's or catch-up's line is only posted, for its next turn
  (`waits::tell_within`); news the Arc waits on counts, but opens its
  turn still, as it asked for it. With none, no bound. `[arc] tells`
  there (ADR 0207, decision 2; `sending::Tells::lets`) says which news
  opens a turn: `needs`, the default, a Task that asks, waits on its
  Plan or failed, and an account near its limit; `all` also a turn that
  ended well and a Task that woke; `asked` none. `woken` and the
  catch-up keep the news left out as told all the same, so news let in
  later is the next, not what passed: the ADR's "One owner" line says
  "not kept as told", against its own reason, and waits on Roma's word
  to be set right. An account of
  this machine that passes `[limits] warn` wakes them too (#3449,
  `wakes/limits.rs`): the listener `arc-limits` hears the machine's
  `limits.warned` in each Project; one with a Task on that account, not
  in the Archive, carries `agents.warn_arc` for each Person who has one, to
  their Arcs that asked for every Task, `person`, and no other word
  (ADR 0220, decision 5), and each is told once for a window. The line
  names a Task on the account, the limit, the share and when it starts
  anew, not the account. It has no catch-up: an Arc no machine reached
  then, or made since, is not told. An Arc's own
  facts wake no Arc; an engine that knows no
  `wake_arc` is let be. As its engine opens its Project, each Arc catches
  up once (decision 9, effect `arc-catch-up`, `wakes/catch_up.rs`): after a second for the
  network to join, it reads `agents.at_turn` (its Person's Tasks
  at their turn, why and which turn, no words) on this machine and the
  others, again while a machine does not answer, some thirty seconds,
  or until the Project opens again, whose own takes its place (#5518),
  and is told in one turn of those `agents_woken` does not hold yet, of
  those it asked for. What it was told is kept by
  Task, cause and turn, never by a time of another machine, and while
  the Task stands so: a week after it stands so no more. The turn is the
  one the standing counts from, not one begun since. A standing heard
  after a later turn began wakes no Arc: that turn says its own as it
  ends. What came to its turn before the Arc asked for it no catch-up tells
  it of (#4778): as an Arc asks, a quiet one keeps that as told, and tells
  it of a Task that came to its turn since, as `at_turn` says it, as by its
  wake, once whichever comes first (#4756). A machine away then is read so
  as it is met. A Task marked unread or brought out of the Archive counts
  from when it first called, and so does one of a Project the Arc comes
  to hear later: it is told of what comes to its turn there since, and
  reads the rest with `tasks`. What an Arc asked goes with it to another
  machine, as its times do, but not since when, which was by the other's
  clock: there it is woken anew (`ThreadRows::tasks_asked_before`). To
  another Project of its machine what it was told goes too (`wakes::had`).
  As its move is through (`writer::arrived`) it catches up either way
  (`wakes::moved`), so what ended meanwhile is told, and every machine reads
  its Arcs again then, not as its copy lands, while two of it stand. What it
  is told of only as its own Project's is so since it landed there. One its
  Person put off is stopped (ADR 0227, decision 9;
  `wakes::put_off`): no news opens its turn, a message does, and a turn that
  waited in its queue by then still runs. News of a Task is
  not kept as told, a time stays due, and other news is a line for its next
  message; as the Later ends, a catch-up tells it all in one turn. Of what an App
  says about one subject, as a pull request, it reads the last ten lines, the
  first of which says how many came before (#5817, `store::notices_of`); the
  chat keeps them all. The
  network coming back under a running
  engine catches it up the same way (#3170): the network says `met` on the
  machine's log as it and another machine meet again after either did not
  reach the other, which listener `arc-met` hears, and the Arc's line says
  the machines did not reach each other. That catch-up waits behind its
  start's, and one said while the Project was closed is let be. The first run's Arc and how the window shows
  one are later slices (#2748).

- **It says who started a Task** (ADR 0179, decision 21): `Starters`,
  the kernel's port, which the engine wires as it wires git's `Copier`.
  A Task's row keeps its author from its first step; one an Agent
  started is the Person's that Agent worked for then, and says so itself
  from its first step (`starters::keep`), so it stays theirs once the
  other Task is gone or this one moved (#5368); one that does not say is
  its `parent`'s, or that Agent's own Task's, up the chain
  (`starters.rs`). Each other who wrote
  a message into it, changed one of its waiting messages (the message
  keeps them, `edited_by`, #3407) or answered one of its Questions (an
  App's Question, which its Agent never hears, aside), in it or up that
  chain, counts too: an Agent as its own Task's, and one whose Task this
  Project does not keep, of another Project or deleted, or a machine's
  message, as no one known (#3374). Who answered a Question, or changed
  a message, is kept from the build that keeps it on; one before counts
  for no one. The kernel asks before each of the Agent's calls, and its
  Agent stands as the Person it works for now does, or lower where another
  of them does. Each time that fell, the Task says so, in a line its Agent
  reads too. Who wrote stays known as the words go: `agents_wrote` keeps
  the authors of a Task, and the Tasks above it, as it is deleted, leaves
  for another Project or is rewound (`starters/wrote.rs`), by its ID and
  its Agent's, so a Task its Agent began is for them still. A Task that
  moves takes those of its whole chain along, and is refused as changed
  where another wrote there meanwhile; another machine keeps none of it,
  as it is wholly its bringer's there. A fork keeps its source's, and a
  side chat is for whom its Task is, as it knows what was said there, and
  so is a fork of it. A row has the author as the entry named them, never
  a role, and rows are only added: a Task that comes back is also for
  those who wrote in it before it left. A word from another Project is no
  Agent's of here, though a Task here, or where the Task goes, has its ID
  (`wrote::from_elsewhere`): it counts as of one not known, also once its
  Agent's own Task comes here. A quiet line is no message and counts for no
  one. Words that went before `agents_wrote` kept them are read once from the
  Project's log, as it opens (`starters/wrote/logged.rs`), a restored one's
  too. It only adds who wrote, so no Task gets a Person by it and none is
  for fewer; a fork counts all who had written in its source as it began, as
  no fact says where it was forked. What no log here can say is kept as
  such (`wrote::LOST`): of a Task that was in another Project of the machine
  before, or a fork whose source is not known any more. The kernel hears it
  beside those who wrote (`Starters::acts_for`), and counts one more not known
  on a machine that has or had another member; on one that never did nothing
  changes. So of every Task there as its Project is restored
  (`wrote::from_a_file`), whoever restores it: a file is sealed for a Person,
  and does not prove who made it. A copy's Agents have the IDs of those in the
  Project it was made of, and the kernel knows an Agent by its ID, so there
  one that acts in the copy lowers its like in the other too, until Banda
  starts again. Where the read fails it is tried again: until it went well, an
  Agent's call on a machine that had another member is refused as busy, no
  turn holds a Person's token, and no Task moves.

- **A turn is one Person's** (`starters::whose_turn`, #5369). A Person's
  message runs as its writer's, or as theirs who changed it last while it
  waited; one sent into a turn that runs joins that turn, which stays whose
  it is. Any other keeps whose it is
  (`agents_turns.person`), from as it was queued: an Agent's word is theirs
  for whom that Agent works, an answer theirs whose turn asked, news of a
  wait theirs whose turn set it (`agents_waits.person`), and what the Agent
  goes on with by itself theirs whose turn ran last. An Agent works for the
  Person whose turn runs, or ran last (`starters::works_now`), and for who
  began the Task before any ran; a Task it starts is that Person's
  (`agents_threads.person`). One kept before this is read as it was then:
  the Task's, by who began it. So a message held for a yes keeps whose it
  is, and so does one that waits for a machine that is away
  (`agents_held.person`, `agents_queued.person`): where it goes, it is
  judged as theirs, as is a wait asked of another Project again, whoever's
  turn ran since. News of two Persons' waits opens a turn each. A Task has
  one wait on a thing: asked for again in another's turn, it is that
  Person's. In a Task that came from another machine, each of these is the
  Person's it lands as.
- **A removed member has no turn start for them** (#5367, #5369). As they
  are removed, listener `gone-members` ends what waits and is theirs in each
  Task here: each queued turn, one whose message they changed too, ends
  unrun, with no answer back to a Task here that asked it for them, and a
  Task in Archive stays there, as it does when another Project answers it or
  refuses its message: that message alone says so; so do each wait a turn of theirs
  set, each failed turn of theirs, or that they put off, that was to go
  again by itself, and each message one left for a machine that is away,
  whose entry says why, or that waits here for a yes (`starters/gone.rs`,
  `queued::stop`, `held::stop`). Their messages
  stay, and the Task says it in one line. So it is as the Project opens, for
  one removed while it was closed, though they are a member again by then.
  Where it fails, as on a row this engine cannot read, or comes late, their
  own next command here ends it before it writes (`gone::before`), and is
  refused until it did; and each turn of theirs ends as it would start, as
  none is newer (`gone::is_over`). `agents_gone` keeps which removal, or
  coming back, that was done for, and `agents_before` how far each Task's log
  went then. So no clock says what is from before: what an Agent goes on with
  by itself, or a message put aside, that comes of a turn up to there starts
  none, another's turn since or not, until they write there anew or change a
  message that waits, or send it now (`agents_anew`). An answer to what was
  asked before stands in its entry alone, whatever they write since, and
  wherever their Task moves (`agents_asked.over`). What a
  turn that runs on waits for, or asks another Task, once they are a member
  again is new. What comes with a Task from another Project or machine is as
  new as its coming. What was ended goes no more by itself though they are a
  member again: they write anew. Their Arc then goes on with what it had, but
  what it left for another machine. The Task itself is not held: another
  member's message runs as that member's, with their rights, and what is
  another's goes on. What comes after, as a command that ends, opens no turn
  (`starters::stays`), and nothing is sent into a turn of theirs. A turn that
  runs as they are removed goes on to its end, and one a restart cut ends
  stopped. Their Arc is held whole, in Archive too, whoever writes in it, as
  it reads their other Projects for them; only a failed turn there goes again
  no more by itself, as it would let the queue go. The kernel says who was a
  member and is none now; one it never had, as the owner of a Project from a
  machine it does not know, has theirs start as ever. It knows the owner's
  other names before a Project opens (#5272), one of which may have been a
  member's here.
- **The owner is one Person by every ID of theirs** (ADR 0179, decision
  8; #5215; `starters/names.rs`). A Project another machine of theirs
  began keeps the ID that machine knew them by, in its Tasks' authors and
  messages. `agents_owner_names` keeps which of the Persons the rows name
  are the owner, as the kernel says it (`ModuleProject::known`), read as
  the Project opens, every 5 s while the rows name another Person, and as a
  Task comes in: the kernel knows the network's names before a Project
  opens (#5272). Who a Task acts for,
  who wrote in it and whom it rings read each Person through it; the kernel
  is told each as written, and knows their names itself. The rows stay as
  written, but the marks under the other IDs, which join the
  owner's (`marks::joined`): what they saw is the later turn, and a Later
  and an archive are as they left them last, by whichever ID, never one of
  each. A change is said (`marks.moved`), and the lists show the
  Task calling its owner again. One that called the other ID is said to no
  one again, so many old Tasks ring for none; one they wrote in here, which
  called no one, rings now, and what comes next rings and wakes their Arcs.
- **A message answers another, and carries its Person's reactions**
  (#4146, rows 68 and 81 of #2742). `agents.send`'s `replies` names a
  message of the same Task, and the engine refuses any other. The message
  keeps it, `message.posted` and `message.steered` carry it, and the
  Harness reads that message's first line before the words:
  `In reply to:\n> …` (`queue::replying`). A fork's copy answers the
  copy. `agents.react` sets or takes back one of the six `REACTIONS` on a
  message. It is a Person's Write, and an Agent is refused: it answers in
  words. The message keeps them, `reactions`, as `item.reacted` says, and
  each Person's emoji is named anew as a Task moves. A reaction opens no
  turn and wakes nothing. The next prompt reads those set since the Agent
  last read them, once (`reactions.rs`; the Task's `reactions_read`). A
  turn that runs a command leaves them for the next.

- **A Thread works in its Project's folder, or in a Copy of its own**
  (ADR 0145). `agents.send` with `copy: true` starts a new Task in a Copy
  the engine makes for it first (`ModuleProject::make_copy`), named by the
  message's first words and four characters of the command's ID, so a
  command sent again finds its own; a Task that then does not start
  leaves none (`task_copies.rs`: `make`, then `settle`). The Thread
  keeps the Copy's name as it keeps its Harness
  (`agents_threads.copy`, `ThreadSummary.copy`, `thread.started`), and
  each turn opens its session in the Copy's folder (`effects.rs`). A fork
  works where its source does. Deleting a Thread removes its Copy once
  its session closed, when no other Thread works there and nothing would
  be lost; with work that is nowhere else the Copy stays, the Project's
  still, unless `agents.delete` says `lose`. A Thread in a Copy moves to
  another machine, into a Copy there, and to no other Project of this
  one (`rules::to_project::moves_here`), which the move's dialog asks
  before (`agents.may_move_here`). A turn whose Copy's folder is
  gone, as one removed by hand, makes it again from its branch first
  (`copy_again`) and works there; with the branch gone too, it fails and
  says so. A Task's short run (`agents.write`) works where the Task does,
  whatever Copy it is asked from (`effects::works_in`). A line of a new one's Project menu says
  where it will work and opens the two (`composer/WorksIn.tsx`; ADR 0231,
  decision 2): "Works in its folder", or "a copy of its own", which its
  message box's row then says too, "copy". It asks the engine whether a Copy can be made there each time it opens
  (`projects.may_copy`), and shows the reason under the choice it turns
  off, as for a folder that is no git repository; an engine from before
  Copies turns it off too. The choice is kept with the draft
  (`ThreadArgs.copy`). One in No Project has no such line. The pass of a
  session in a Copy names the Copy (`effects.rs`), so what its tools ask
  of Banda acts there; the pass its Harness's process hands every shell
  names no Thread and so no Copy, and a `banda` run from a shell acts in
  the Project's folder unless it says `--copy`. A Harness's process is
  the whole Project's, started in its folder whichever Copy asked for it
  (`Live::connection`). Once started, no header of its Pane names its
  Copy beside the title (#5839): the card of its
  signs does, in a list and in every head of it: its card's, one beside
  another, the drawer's and a window's of its own (#5840). The Diff it
  opens beside itself shows the Copy, a sub-agent's too (`turnDiffPane`), and its
  details card reads the Copy: its engine there is the Copy's view
  (`Engine.in`), and a Pane a row opens is given the Copy
  (`DetailsProps.copy`). Run on a line of its reply runs in a
  terminal that starts in the Copy (`run-line.ts`). Its row in a list
  carries its Copy (`Listed.copy`), and the delete dialog asks what would
  be lost there (`projects.copy_lost`): with work that is nowhere else it
  offers "Delete, keep the copy" and "Delete both" (`agents.delete`'s
  `lose`). Its Pane says its Copy to the Window (`PaneKind.copy`), so
  what a gesture opens beside it, as the Diff by its key or a terminal,
  is in its Copy, and Files opens at its Copy's folder. So is a Pane its
  Agent opens (`open_pane`): the workspaces name the session's Copy in
  the args of the Diff, a terminal and Files. Not yet (#2154): a file it
  opens by a path from the Project's folder.
  The App keeps the Copies it has to settle (`agents_copies`):
  one it makes, from before the folder is until its Thread is written,
  and one whose last Thread it deletes, until the folder went or was
  kept. One left there, as the engine stopped meanwhile or its store
  failed, is settled as its Project first opens (`task_copies::sweep`), as
  a deleted Thread's is: it goes when nothing would be lost, and stays
  otherwise.
  One kept for its work is the Project's from then on: Banda never comes
  back for it. One that could not be judged or removed, as while another
  git worked there, stays there, and is looked at again as the Project
  opens after the next start. A Copy made by hand is never there.
  `agents.send` that says no `copy` starts a new Task as its Project's
  settings say (`starts_in_copy`), in the folder where a Copy cannot be
  made; the start's line shows that, its menu's foot says it and leads to
  the Project's settings, and the window says `copy` only as its Person
  chose for this Task.
  "Edit from here" on a Thread in a Copy asks one thing more, "Revert
  files too", off as it opens (ADR 0153): the Pane reads how many files
  would change (`git.rewindable`), and with the box on asks whether the
  Thread may go back (`agents.may_rewind`), then git for the
  files (`git.rewind`), then the rewind itself; git's two are asked in
  the Copy. A Thread in its Project's folder is asked as before. Where
  the rewind's answer is lost, the message goes to the draft once its
  turn leaves the Thread (`becameOf`, `thread/rewind.ts`).
- **A Thread is a session with a Harness** (ADR 0006). The first message
  starts it: `agents.send` with a `harness` and no `task`. Its Harness is
  its own from then on, and each Thread gets an Agent ID of its own. A new
  Thread is offered its Harness's options, such as its model, before its
  first turn, and runs with those its entry's `start` names; the rest stay
  the Harness's own, never an earlier Thread's choice (ADR 0114). The
  engine keeps each entry's options, with the values a new session (not a
  fork) offered before Banda set any, in its state folder's `offers.json`
  (`offers.rs`; an entry that has not run shows another's of its
  Harness and kind; the Project's last offer gives the commands and skills).
  The engine tells the Harnesses which model that starts, by which a limit
  of some models puts an account out or not (#5570).
  A No Project draft reads its settings in another Project, and its
  commands and skills nowhere there (`agents.commands`; `offers/own.rs`,
  #2289): the engine asks its entry alone, behind that read, in a session
  with no message in a folder of its own, in `no-project` beside
  `offers.json`, emptied first, and keeps them in memory till its account
  changes or ten minutes went by. Until it said them, or where it wants a sign-in first,
  only Banda's own show. A new Thread starts
  in the mode its entry's `start` names, else the one the fence
  gives (`agents.defaults`; `full_access.rs`): Full access where it holds
  whole; elsewhere Auto on a Harness with modes of its own, and
  Supervised on any other (ADR 0144). Defaults a Person sets per Harness
  entry (ADR 0006, decision 3) are not built yet.
  - **The divider** (`Body::Moved`, #3529): one thin line before a turn's
    reply says what changed of who runs the Task since its turn before,
    and only that: its account (ADR 0078), and in `changed` its model and
    machine by name, its mode, and a session that starts afresh. The
    engine keeps what each turn ran with (`divider.rs`, column `ran`) and
    says it against the next as it settles; a model the Person chose that
    the Harness offers not here is `missing`, drawn orange, beside
    `instead`, the model the session says runs in its place where no
    change of model says it. A compaction
    writes one too, where it starts.
  - **`/clear`** (`clearing.rs`, #4733), Banda's own on every Harness: a
    Person's message that is it alone (or `/reset` or `/new`, where the
    Task has no command so named) asks the Harness nothing. Its turn drops
    the sessions the Task had, on this Harness and those before, and ends
    with the divider, whose `changed` says `cleared`; the log, the Plan and
    the waits stay. The next message opens a new session, whose Agent is
    told only what the Task owes, and a later move to another Harness hands
    over nothing said before it. Sent into a turn, it waits for its end,
    and what is sent after it waits behind it (`now` says `stopping`); while
    sub-agents work, or its Agent went on by itself, it is refused, and holds the queue behind it.
    A Task that waits for this one's turn is told nothing of it, and waits on. A session
    the Harness lost and one cleared leave the same gap: each turn the session
    does not hold is `forgotten`, as the Task as read and `thread.can` say,
    and none of them is forked or gone back to.
  - Projects from before ADR 0006 kept their Agents in
    `.banda/agents/<name>.toml`, now `projects/<id>/agents/` (ADR 0026). Opening the module reads those files
    once to learn each older Thread's Harness, and leaves them as they are.
    Older Threads keep the Agent ID they had, so one old Agent's Threads
    still share it.
- **The Harness list is a text file** of the machine. It says how to start
  each Harness. Without one, the engine knows Claude Code and Codex through
  their ACP adapters, at exact versions. On Omarchy, the engine also reads
  Omarchy's display-safe Account registries and discovers installed
  OpenCode, Oh My Pi and Pi's ACP adapter (ADR 0176). Explicit entries win,
  duplicate profile folders are skipped, and `[omarchy] enabled = false`
  turns this off. No credentials are copied or settings written. Reading
  the ACP Registry comes next.
- **Banda carries the adapters, and the host runs them** (ADR 0059; ADR
  0062, step S1). The harnesses' host package,
  `platform/harnesses/adapters`, bundles both adapters into one file each,
  Claude Code's with Banda's shim of the Agent SDK, which keeps a Thread's
  sessions in its Project (ADR 0078), and Codex's with Banda's patch.
  `banda serve` finds them and a Node itself, as it starts
  (`platform/harnesses/engine/src/carried.rs`): the adapters in
  `BANDA_ADAPTERS`, else beside its program (a packed app's
  `resources/adapters`, and the engine's own copy's), else what a
  checkout's package built; the Node in `BANDA_NODE`, which the window sets
  to its own Electron, else the Node the app carries in `node/` beside the
  engine's program (Linux's and Windows', ADR 0090, decision 5: their
  window then names no Electron), else the packed app's Electron beside the
  engine's resources, else the Electron the copy's `electron` file names,
  else the first `node` on PATH of at least Node 22. An Electron runs them with
  `ELECTRON_RUN_AS_NODE`; a `node` needs nothing. So an engine started in
  a shell, with no window, runs Banda's own entries through them too.
  With no adapters or no Node, those entries start through `npx`.
  - The engine follows the file: each look at the list reads it again once
    it changed, so a changed entry starts its next process as the file now
    says, and a file that no longer reads leaves the list before it in
    force (ADR 0016). An entry with `enabled = false` stays in the list,
    and no Thread starts on it.
  - An entry may name the Person's own CLI the adapter runs (`[harness.cli]`
    with `program` and `variable`): `claude` through
    `CLAUDE_CODE_EXECUTABLE`, `codex` through `CODEX_PATH` (ADR 0003,
    decision 3). Each start finds it on the host's PATH as it is now, to
    which Windows adds the user's and the system's from the registry, so
    one installed while the engine runs is found (ADR 0090, decision 3).
    On Windows the vendors' own folders come first (Claude Code's
    installer puts `claude.exe` on no PATH), a program itself comes before
    a `.cmd`, a program under `WindowsApps` is never one, and a `claude`
    that does not say "(Claude Code)" is passed over. It asks its version;
    a CLI that is not installed stops the start, so no bundled copy runs
    in its place.
  - Its `minimum` is the oldest version the adapter supports: Claude
    Code 2.1.327, Codex 0.165.0. Banda starts an older CLI all the same,
    and the settings Pane's Agents and the Threads warn; the adapter may
    refuse it, as Claude's does one older than 2.1.327. Checking the
    Harness again finds the CLI again, so an update ends the warning
    without a restart.
- **A message queues a turn.** The outbox runs one Thread's turns one at a
  time, in order (`turn.start`, keyed by the Thread). Threads run side by
  side. A stop (`turn.stop`) and an answer
  (`question.reply`) have keys of their own, so neither waits behind the
  turn it is for. While the engine drains before a restart (the kernel's
  `Working`, ADR 0086, decision 6), a turn waits to start, and its
  Thread's next ones behind it; cut short by the restart before it
  began, it starts again by itself. The order is `store::queued`'s, not
  that of the starts in the outbox, where such a one comes last: a turn
  that finds another first lets it go ahead (`writer::yields`, #5450).
- **An Agent signs what it publishes.** A session is told, with where
  its Task is, to end the description of a pull request or issue it
  opens with `Made in [Banda](https://banda.so)`, after any line its
  Harness adds, and the message of a commit it makes with the trailer
  `Co-Authored-By: Banda <noreply@banda.so>`, which GitHub shows as the
  user `banda-app` while that address is a verified one of its account
  (tried 2026-12-06). `signature = false` and `co-author = false` in the
  machine's `agents.toml` end each for the sessions that open after; a
  file, or a key, that does not read signs nothing. Settings → Agents
  has a switch for each, under "What your Agents publish". The Commit button's
  commits carry no trailer (`apps/git/engine/src/message.rs`).
- **While the Agent works, a message goes into its turn or waits**, as in
  T3 Code (ADR 0003, decision 8). Send now puts it into the running turn
  (steering): the engine hands it over through `_session/steering`, which
  Claude Code's and Codex's adapters share (`turn.steer`, keyed by the
  Thread's steering), and what the Agent says of it follows it in the
  Thread. Queue has it wait for a turn of its own. Enter does one of the
  two, Send now unless `agents.toml` says `enter = "queue"` (the settings'
  Agents writes it), and Ctrl+Enter the other. A click on the send
  button follows Enter. Ctrl+click does the other, including on macOS
  where Command+click also works. A
  message the turn cannot take, as when it just ended or a Person stopped
  it, waits for its own turn instead; a Harness that cannot steer stops its
  turn for it, and says so. A message sent into a turn whose Harness still
  starts waits for the turn to begin. A Person reaches the Agent so in
  any turn that runs while the queue goes on, whoever opened it: one
  Banda opened by telling the Agent (ADR 0159) takes the message as their
  own does, and the Agent's own takes it as a turn that takes it over.
- **The queue shows after the Thread.** A waiting message can be changed
  (`agents.edit`), taken back (`agents.withdraw`) or sent now into the
  running turn (`agents.steer`). It reads where its turn starts. A Person's
  stop and a Harness that stopped, whoever opened its turn, hold the
  queue (`thread.held`) until the Person continues (`agents.resume`),
  sends another message or tries the failed turn again, which goes first.
  When a restart interrupts a turn, Banda resumes it ahead of its queue
  and tells the Agent and the Task. Another interruption holds the queue
  for the Person unless the Agent made progress since resuming (#5257).
  It must have completed at least two of its own tool calls successfully,
  one started five minutes or more into that run. Time offline alone
  cannot earn another attempt. A Person's stop still holds the queue.
  If Banda was stopping the turn for a message, the message goes next
  (ADR 0018, decision 4, tested in `rules::next`).
  A Project restored from a file is at rest (ADR 0184, decision 6;
  `between::restored`): a turn that ran as the file was made ends
  stopped, and calls no one and wakes no Arc; every Task's queue is held, as
  after its Person's stop, so a message, a wait's news and an Arc's wait
  there until its Person writes to it or lets it go on; and a put-off
  Task's failed turn does not go on by itself. Restored as a copy, it lets
  no other Project hear of a turn that ran or waited as the file was made,
  nor of a message held for the Person's yes: both may go on there.
  Its Threads go on in the sessions they had. Claude Code's are in the
  Project's data. Codex keeps its own in its home, so the Project's file,
  a backup's or a move's, takes the journals of its Threads' sessions
  (`leaving::pack`), and each waits in the data it lands in, in
  `sessions/codex/`, till its Thread's next turn, or its move: that takes
  it to the home of the account the Thread is on (`leaving::land`), by the
  rules of a Task's move, and it waits no more (#4467). Where the session
  went on in that home, as after the Project went on there too, the Thread
  is handed its history instead, and so it is on another account than the
  one that began it, where that one is not here. So a machine may
  be signed in to Codex after the restore.
  The queue's commands are in `queue.rs`, beside what it says: a message
  posted, changed, taken back, sent now, or put back to wait when its turn
  could not take it. Each asks the one rule whether a message sent now
  joins the turn that runs (ADR 0170, decision 5). A turn is stopped or
  tried again there too.
- **The engine says what a Person may do with a Task in the list**
  (P1-11; `rules/archive.rs`). Each listed Task a Person reads carries
  `can`: archive, delete and pin, by the rules those commands ask and the
  right their methods ask (`Manage`), for that reader. An Agent reads
  none, and its `manages` says whether they hold that right. Each
  `thread.stands` says what one who does may do now, which the list takes
  where its reader does, with no read; the window offers only what it
  allows.
- **The engine says what a Person may do in a Task** (ADR 0170,
  decision 2; `queue.rs`). A Task as read carries what may be done with
  each turn (`can`) and what a message sent now does (`now`: it starts a
  turn, joins the one that runs, takes over the Agent's own, or waits for
  an answer, a stop or a restart). After each fact of a turn, the hold, a
  Question, a sub-agent or a Crew, the engine works both out again and says
  `thread.can` when they changed, naming the turns it changed for; the
  Task's row keeps what it last said. While the engine drains, what would
  start a turn waits for the restart (`restarts`, "Sends after the restart" in the Pane): each open Project keeps
  a row of the drain (`agents_drains`), which a watch of `Working` keeps
  in step, and a row an ended engine left goes as the Project opens. As
  the drain starts and ends, each Task with a turn that waits or runs is
  said again; one at rest is said as it next moves. A window
  that does not know a `now` says the message is only Queued. The fact is the queue's: whether a
  turn forks or is gone back to turns for every turn at once, so the Pane
  works those two out, and the checkpoints hold it to the engine. The engine
  says whether a Person opened a turn (`by_person`, on the turn,
  `message.posted` and `turn.queued`; #2285): only such a turn is gone
  back to. The Pane reads its message's author only where an engine from
  before says none. The
  Pane applies the fact and works out nothing else (decision 3); where an
  engine from before says no `now`, it offers nothing of the queue. In the
  Pane the queue is
  one module, `thread/queued.ts`: which messages wait, whether one sent
  now reaches the Agent, and the commands on one that waits. A message sent
  into a turn that could not take it waits for a turn of its own, which
  says so (`requeued`, on the turn and `turn.queued`; #3470): where it
  waits it reads "Not read, queued", so it does not read as lost.
- **The Agent can go on by itself between turns**, as Claude Code does
  when a background task it started ends or a wakeup fires. Each session
  that ran a turn has a listener (`between.rs`): what the session says
  then opens a turn of the Agent's own, whose message is a notice from
  Banda. The turn ends when the Harness says what that cost, unless it
  asks a Person (#3221): then at its next cost once answered, or at once
  if the Harness withdraws the Question after a cost, and a message for
  the Thread waits for the answer; when a Person's message goes, which the
  Harness takes into what it does; when a Person stops it; or after a
  minute with nothing said, no tool call of it running and nothing asked.
  While a command the session started still goes on in the background
  (`Routes::waits`: no sub-agent and no Crew, which keep their Thread at
  work themselves), it ends by neither what it cost nor its silence: the
  Agent has more to go on with, so the Thread stays at work, calls no one,
  and says it stepped never, which a window does not read as stuck. A
  Person's stop ends it all the same, and so does half an hour with
  nothing said (`PATIENCE`), as with a server left running; a restart
  interrupts it, and the command with it. Once the command ends, the turn
  has one whole quiet more for what the Agent says of it (#3263). A
  message sent meanwhile gets a turn of its own, which waits while the
  Agent asks a Person; a turn the Agent started is not tried again. It
  keeps its Harness process as any turn does, and a restart interrupts it
  (`opened`). A tool call that changes between turns belongs to the turn
  that ended, as when a command Claude Code sent to the background ends,
  and opens none.
- **A Harness's sub-agents work in lanes of their Thread** (ADR 0103):
  Banda declares sub-agents to each Harness it starts. Each sub-agent
  says what it does on a child session of its own, which the session's
  lanes channel carries apart from its turns, so nothing a sub-agent says
  opens a turn (`lanes.rs`, one task per lane, in the order the Harness
  said it). Its start is written where its parent said it, after what
  came before: by the turn that heard it, or by its parent's lane for a
  nested one, in the root's launch turn; one child session is one lane
  (`agents_subagents`, by its evidence), so a child announced again or
  replayed goes on in its own.
  Its words are the lane's entries (`agents_items.sub`), written by a
  Transcript of the lane, and never move the Thread; its Question is the
  Thread's, which it moves and takes out of Archive. It names the lane, is
  answered by the Thread's mode as it asks, and closes as the lane ends,
  not with the turn. Its record changes
  in the same write as its fact: `subagent.started`, `subagent.changed`
  (only what changed) and `subagent.ended`, with its report, its last
  words to its parent. A lane at work keeps its process and the machine
  from going idle, and stops a folder moving; one Banda cut off as it let
  the process go, or that was at work at a restart, ends Lost in words
  that say why. As a Thread's next turn starts on another entry, its
  lanes still at work in the old process are stopped, and the Questions
  they wait on let go, before the old session closes.
- **One Harness process per Project and Harness entry.** Every Thread on it is
  a session in that process. The engine starts it on the first turn, one
  start at a time; starts it again after a growing pause if it keeps dying;
  and lets it go after 30 minutes with nothing to do. It runs in its own
  process group and dies with the engine. A Harness that can resume or
  load sessions also picks up [CLI updates](../../platform/harnesses/README.md)
  as the pool next needs its process, beside the old one while that still
  works; a Task whose own sub-agent or command goes on there stays with it
  until that ended (`Live::connection`).
- **A turn holds the GitHub token of the Person who wrote its message**
  (ADR 0179, decision 18; #2950; `starters.rs`): the one they keep of
  their own, else the machine's, as `harnesses::github` answers. An
  Agent's message, and what Banda tells one, is the Person's its Task is
  for. Words several Persons wrote, a Task's several wrote in, those of
  no one known here, or whose turn is another's, hold the machine's. So
  do those that came in the Project's file, though a Person change them
  (`agents_items.said_by`, which goes with a Task that moves and to its
  fork). Where one not known may have written in the Task
  (`wrote::LOST`), also on a machine of one Person, only their own new
  message holds theirs, not what an App or Banda says they answered. A
  token that cannot be read fails the turn, and the queue waits behind
  it, as where a Harness did not start. A Person's own token has a
  process of its own, where the Task's session opens again as after a
  restart; its lanes at work in the other are stopped, as when it moves
  to another entry. A message sent into a turn that holds another token
  waits for a turn of its own. A run apart holds its asker's: a title
  the one Person's its Task is for, `write` its caller's.
- **A Claude session of a Task takes no message from another session**
  (ADR 0166, decision 9): each opens with
  `_meta.claudeCode.options.settings: { crossSessionInbound: "refuse" }`,
  Claude Code's flag settings, over the Person's own. A Task is reached
  through Banda (`send`, `tell`, `wait`), where its Person sees it and
  Banda bounds it; what Claude sends its own sub-agents and teammates
  stays (ADR 0103). The skill's core says so to every Harness; its
  brief is full, and the tools say the rest.
- **A Project not trusted loads only the Person's own settings** (ADR 0083,
  decision 5). Every Harness process of a Project carries
  `BANDA_UNTRUSTED`, `1` when it is not trusted and empty when it is,
  whatever the engine's own environment says. In a Project not trusted:
  - Each session opens with `_meta.claudeCode.options.settingSources:
    ["user"]`, so Claude Code reads none of the folder's `.claude/`
    settings, hooks, `CLAUDE.md` or `.mcp.json` servers. The Claude Code
    adapter Banda carries resolves the settings it reads itself, for its
    models, effort and modes, from the Person's alone too (its shim of the
    SDK, `claude-sdk.mjs`).
  - The Codex adapter Banda carries is patched
    (`platform/harnesses/adapters/patches/`) to mark no session's folder
    trusted, where it marks every one trusted otherwise, so Codex loads no
    `.codex/` config of the folder. Codex still reads `AGENTS.md`.
  - Another Harness, or a Codex the Person runs from a command of their
    own, is not told: it loads what it loads.

  A change of trust lets every process of the Project go; a turn that runs
  keeps its own, and the next starts one that reads the trust as it is.
- **A session is told of Banda as it opens** (ADR 0165). Where the
  Harness takes a system prompt (`sessionCapabilities.systemPrompt`),
  every session that opens, resumes, loads or forks with `banda mcp` gets
  one, appended to the Harness's own: the skill's brief (the engine's
  `Pipe::facts`), then where its Task is: its Project, or No Project, its
  Copy and branch, and the machine (`rules/prompt.rs`), then the Person's
  words, `agents.toml`'s `instructions`, which only the Person writes
  (ADR 0173, decision 8): the engine refuses an Agent the key, and the
  fence keeps the file where it holds; then theirs for its Project
  (`projects.update`'s `instructions`), both read as it opens. A Harness
  that takes no system prompt gets all but the brief after the one from
  its `banda mcp` (`BANDA_TOLD`). A session that runs keeps what it was
  given. A short run (`agents.write`) is told nothing. As a session opens
  with Banda, the Thread keeps what it was told (decision 6): how and
  when, and how many characters of each set of words (`SessionTold`,
  in `agents.task` and the fact `thread.told`), and the whole text, with
  Banda's facts first (`agents.told`, which a viewer is refused: it holds
  the Person's words, #3418), in `agents_told`, apart from the Thread's
  busy row. Details omit this text (#3822).
- **A session belongs to its Thread.** The Thread keeps the Harness's
  session ID as evidence. A Thread whose process went resumes its session,
  or loads it; when the Harness can do neither, the Thread starts a new one
  and says so.
- **A turn runs until its Harness ends it or a Person stops it.** Starting
  a Harness and opening a session have time limits; a turn has none. A turn
  the Harness cancels when no Person asked fails, so nobody reads a stop
  that no Person made. One it cancels as its plan was not approved, as
  Claude Code's adapter does on "No, keep planning", ends stopped on that
  answer, and what waits in the queue goes on (#4744). A Person's stop
  always ends (ADR 0109, decision 4):
  a Harness that has not ended the turn a minute after it is no longer
  waited for (`drive`, and `Live::unanswered` in `live/unanswered.rs`; the
  grace starts once the stop reached the Harness). The turn ends stopped
  with what it said kept, and
  its end says why. Its prompt is given up where it runs (`Session::abandon`):
  nothing more it says is heard, and the Harness is asked to drop the
  request (`$/cancel_request`), which it may not. Its Thread's session and
  sub-agents are let go, and so
  is its process, unless other work goes on there (another Thread's turn,
  one still opening its session too, sub-agent or background command, or a
  server an Agent started; each hold of the process says whose work it
  is): its next message then starts a new one. A turn the Agent went on with by itself
  is not timed so: once stopped, quiet ends it, a call it never ended too.
- **A failed turn says why, and what can be done.** Its class is one of:
  sign-in needed, usage limit (with when it resets, if the Harness says,
  and with `account` where the account itself is stopped, on hold or for
  its billing: its card says that and no reset, #5574),
  Harness stopped, or provider error. A provider error with `refused` is a
  command its Harness would refuse again, as Claude Code's `/clear` with
  more after it: said in Banda's words and never tried again, by any door.
  It broke nothing, so its Task calls as for a turn that ended (#4733). A session that cannot open on a
  CLI older than the Harness's minimum says that, in Banda's words. The
  Thread's latest other turn that failed
  or was cut short can be tried again (`agents.retry`): its message goes
  in a new turn, and the failed one stays as it ended. A turn whose
  message went again already leaves nothing to do, and the retry answers
  none, as `mkdir -p` does (ADR 0040, decision 5). It runs ahead of what
  waits, and as it begins those stand behind it (`store::waiting_behind`): a
  Task's turns stand as they run, by their rows and no clock, as one may
  come from a machine whose clock is ahead.
  A turn its usage limit stopped goes on by its Person's pick on its card
  (`agents.go_on`): on another account, with another Agent, or with another
  `model` of the account it is on, in the session it has (#5570). The card
  names a model only where its machine says it has room (`Limits.models`),
  and none is picked for them.
- **A Person signs in to a Harness in a way it offers** (ACP's auth
  methods; `harnesses.account`; ADR 0004), and the Harness keeps the
  credentials: Banda holds none and reads none of its files.
  - A Harness whose sign-in the engine runs, Claude Code's, Codex's or
    Antigravity's (the entry's `signs_in`), signs in by one door
    (ADR 0186, decision 1): the Task's card and Settings both show
    `AccountLogin`, which runs the way by `harnesses.login_account` and
    streams its output, link and reply. Once it ended well, the Task
    tries the turn that needed it again (`agents.retry`). A second ask
    for the same way answers the sign-in that runs, and `account_status`
    says the one that runs (`login`): a card that comes back to it, as
    after a reload, watches it on and still sends the turn again.
  - On a machine where another member may run Tasks, a viewer not, the
    window says so where a sign-in is offered, and under a gateway's key
    and Codex's OpenAI key: "Agents of this machine's members can read
    this sign-in" (or "this key"), as each runs on the machine's accounts
    (ADR 0179, decision 18; #3383). One part says it,
    `settings/ReadBy.tsx`.
  - For another machine, in its Task or in Settings for it, only the
    ways that work from this
    computer show, as `account_status` marks them (`anywhere`): each of
    Claude's and Antigravity's, which run in a terminal there whose
    link opens here and whose code is typed back, and Codex's device
    code alone, since its page answers to the machine's own port
    (ADR 0120, decision 3). `harnesses.sign_in` refuses a terminal's
    way of such a Harness, an older window's.
  - Another Harness, as OpenCode's, offers ways in a terminal: the
    entry's program with the way's arguments and environment, run in a
    terminal Pane in a tile below. Once its program ended with code 0,
    that Pane sends the sign-in on the machine (`harnesses.sign_in
    {harness, way}`), then tries the turn again. A way it does by
    itself, over ACP, signs in at a click (`harnesses.sign_in`).
  - A sign-in writes nothing to the Project, and its receipt keeps the
    answer. Every process of that Harness entry is let go, so each reads
    the account when it next starts.
  - A sign-in or sign-out that failed in a way that may pass, as a
    Harness that did not start, took too long or answered an error, is
    refused as `internal`, which its receipt does not keep, so the same
    command sent again runs. Only a state that lasts is `conflict`: a CLI
    that is not installed, an ACP version Banda does not speak, a Harness
    that does not sign out from Banda.
  - A turn that failed for a sign-in offers the ways, and goes again once
    the Person signed in.
  - Who is signed in comes from the Harness itself: Claude Code's and
    Codex's adapters push it (`_auth/status_update`, their extension, until
    ACP has it). `harnesses.account` gives it with the program's name and
    version; it waits a few seconds for a Harness that reports it but has
    not yet. A Harness that does not report it shows no one.
  - A Harness that declares ACP's logout signs out when asked
    (`harnesses.sign_out`), and its processes are let go as after a sign-in.
    The adapter signs its CLI out, so the Person's own terminal too.
  - A Harness is set up from its row, in one sheet (ADR 0140, decisions
    6 to 9; `platform/harnesses/pane/src/accounts/setup/`). The row says where its setup is and has
    one button, which opens the sheet: the engine's steps in a list, one
    button that runs what is left, Stop while it runs, and what its
    programs printed under Details. The sheet only draws
    `harnesses.setup_watch` and names no Harness; closed, the setup goes
    on. A new Thread shows the rows as "Connect an Agent" under
    its message box, which can be written in, while no Harness on the machine is `ready`, and an
    account's card in the settings has the same button while it does not
    start or is signed out. Where Banda says it keeps no history as Git
    is not installed (#3361), its Set up asks the verb `setup.agent@1`
    with the Project and the entry: `harnesses.setup_sheet` answers it with the
    same sheet in the Window's Top layer, of that entry or, where Banda
    does not set that one up, of the one a new Task starts on.
  - Settings → Agents groups each Agent's Accounts across the machines
    the Window reaches (ADR 0203). An entry belongs to its machine, even
    when another uses the same ID. Each machine offers its own setup,
    enabled state and Account page. The selected machine supplies usage,
    default and fallback, and the custom ACP entry form. The page shows
    each entry with its CLI and adapter versions, who is signed in, Sign
    in, and Sign out where a logout ends the sign-in: an account's, not a
    key's. Check again asks the Harness anew; a sign-in or sign-out
    anywhere reads it again as `account_changed` arrives. It needs no
    Project: subscription Accounts use the engine's sign-in flow; a custom
    Harness's terminal way shows its command when there is no Project.
    What a new Thread starts with, which a Project offers, does not show
    without one. Entry settings use the existing writer (ADR 0016);
    subscription setup and removal use the Account contract (ADR 0104).
    An entry with a known ID, `claude` or `codex`, takes each key it leaves
    out from Banda, so a new Banda
    moves its adapter; the window shows what is wrong in the file as in
    the look's. What a new Thread on each starts with, its mode, plan and
    options, as the Message box shows them (`agents.defaults`), is
    `agents.toml`'s `[start.<id>]`, set on the account's page with the
    Message box's own mode and model pickers,
    which writes it through the engine as the Person (ADR 0083):
    `harnesses.toml` says only how the Harnesses start (ADR 0040). Which
    account a new Thread starts on, `[start]`'s `account` and `fallback`,
    is each machine's own (ADR 0106, step 5a): the window takes the default
    and the fallback from that machine's `harnesses.accounts`, which names
    them (ADR 0108, decision 4).
- **Accounts has one lifecycle owner**, `platform/harnesses/engine/src/accounts`.
  Its `Accounts` service owns profile discovery and connection, duplicate
  folder checks, the provider process pool, bounded sign-in sessions and
  account-change publication. The machine API preserves its `harnesses.*`
  methods and rights and delegates to this service. Which keys an
  Account's entry and `agents.toml`'s `[start]` and `[models]` hold is
  said in `accounts/keys.rs` alone; its `AccountStore` boundary only reads
  a settings file and sets or resets a key of it, which Settings does
  through the comment-preserving writer, knowing no key of an Account
  (ADR 0186, decision 3). Omarchy discovery lives inside this boundary;
  the Harness list still owns the effective list and explicit overrides.
  Thread defaults, fallback and moving Threads stay with Agents.
- **Agents connect Accounts through the engine** (ADR 0104).
  `banda account` uses the caller's pass. `account_profiles` discovers
  folders without reading credentials; `connect_account` adopts an
  existing folder or creates a private one under the engine's data,
  through the one settings writer. It accepts no command or arbitrary
  environment. A managed profile opens only its own folder in its
  Harness's fence. `account_status` omits sign-in programs and their
  environments. `login_account`, `login_status`, `login_input`,
  `login_cancel` and `login_finish` hold the Harness's sign-in in the
  engine for at most ten minutes; the Person completes the provider's
  browser or interactive step. Settings uses this same contract for its
  three-step subscription setup: a private or existing profile, name and
  emblem, then sign-in. A copied link lets a Person finish on another
  computer; provider status confirms the identity. The new Account appears
  in mounted pickers as soon as it is connected. A new Thread uses its
  fallback only after that Account reports a sign-in and available limits.
  Finishing emits the same account change
  as the window's sign-in, and a fresh status confirms the identity.
  `remove_account` records the destination and caller, hides the Account
  and refuses new starts on it. Each Project moves idle Threads through
  its own store, and moves a running Thread after its Turn ends. A queued
  Turn checks again before opening its Harness. Reopened Projects apply
  the same instruction. The source entry and profile remain for session
  resumption; removal never signs out or deletes an adopted profile.
  The default cannot be removed until another enabled default is chosen.
- **An Agent asks to move Tasks to another account** (#2866,
  `switch_asks.rs`): `ask_switch` names Tasks of its Project, whoever
  started them (#3449), each to another account of its Harness. Its Task
  asks one Question with a tick per Task and `moves_to`, by which the
  window shows both accounts' limits (`asking/SwitchAsk.tsx`). Only the
  Person's yes moves them, by `switching::switch`, the move
  `agents.switch` makes, and the Agent is told as their message. An
  Agent's `switch` is refused.
- **A member's own account runs their Tasks alone** (ADR 0179, decision
  18): `switching::may_run` refuses a Task on an entry kept for another
  Person than the one it acts for (`starters::acts_for`), or for none.
  Every move to an account asks it, `switching::switch`, so does a new
  Task or a run aside on it (`may_start`, for the Person who calls or an
  Agent's own Task's), and each turn as it opens; an Agent's asked move,
  and a removed account's, leave such a Task where it is.
- **The Harness's notices**, such as warnings, join the Thread as lines of
  their own.
- **A notice for the Agent** says what another module did for the
  Person, as git's fact `git.acted` after a commit from the Thread's card
  (`notices.rs` hears it): a line of the Thread between turns, which the
  next message to reach the Harness, a turn's or one sent into it, takes
  before it (`agents_notices.taken_by`); every turn of that message sends
  it again, for any Harness. It starts no turn; a slash command the
  Harness runs leaves it for the message after. One prompt step
  (`effects::prompting::prompt_of`) puts who wrote a message, its skills as
  commands and its notices together.
  A notice that is not one short line is skipped. A failed write of a
  valid line holds the next notice behind it, as for an App's Question,
  a pointer's move or a wake of an Arc (the kernel's Listener, #4012).
- **What a Task waits on, Banda tells its Agent** (ADR 0159; all of it
  is `waits.rs`, whose one entry hears the facts):
  a fact `{ notice }` about a subject of an App its `app.toml` names
  under `told`, as `pulls`' about a pull request, is told every Task
  that waits on that subject. Who waits on what is kept here alone
  (`agents_waits`: the Task, the App, the subject) and said as the facts
  `wait.set` and `wait.ended`; an App asks for a wait, or its end, on
  the same road, `{ thread, waits }` about the subject. As the last
  thing a Task waits on ends, one its Agent put off comes back to its
  Person (`Wake::Waited`); one its Person put off sleeps on. Banda's line shows
  in the Task and opens a turn (`Opener::Told`), behind the turn that
  runs; its prompt is the line and whose words they are. News that comes
  while that turn waits joins it as a notice, and after a hundred such
  turns in a row within a day, with no other turn between, the news is
  only shown until the first of them is a day old
  (`rules::to_thread::IN_A_ROW`: a fuse, not a limit on a Task's work).
  Its Person is called as it stops; where that would be for less than an
  hour it goes on at once (`waits::stops`, #5616).
- **An Agent told news may leave its Person no word** (#5390;
  `rules/message/silence.rs`). A Harness ends each turn with a reply, so the
  prompt of a turn no one waits on, one Banda opened with news or another
  Task's Agent with an answer or a tell, offers one word that as a whole
  reply is none. Not where a Person wrote into it, a Task waits for its end,
  the turn before went wrong, a hundred would be silent in a row within a day
  or Banda tells it for the last time, so a loop comes to its Person: one rule
  says it, for the prompt and for what is said (`waits::may_be_silent`). A
  Person's message into such a turn takes the offer back.
  `transcript::output::Pieces` holds a reply back while it may still be that
  word and drops it if it is, so it is never streamed or kept; only the ID
  its Harness gave it is, for a fork or a rewind (`store::name_last`). A turn
  that ends well with that word last, no Question, nothing shown, as a
  picture, and no step of its Plan come to wait for them says it was `silent`
  (`TurnView`, `turn.ended`; `store::set_silent`); another that ends well with
  it gets a reply that says so in words (`transcript::in_words`). To the list
  a silent one is as if it never was: the turn before it stands as it did,
  calls or not (`store::latest_told`), from then on where the silent one hid
  its end (`waits::hand_back`). A Later till its end is over, and calls no one.
- **A turn Banda opened that a usage limit stopped goes on** (#5609;
  `waits/limited.rs`). It can be tried again as a Person's can, on another
  account too, and then runs on the same notice, its Agent told to go on from
  where it stood. By itself it does so once: as it ends, Banda puts its Task
  off till the reset with the Later its Person would have set, which wakes
  without a call and is over once any turn starts. Not where the reset is not
  known or a time the Task waits on comes before it, where its Person wrote
  into the turn or it left them a note, nor in a Task that asks them, has a step of its Plan wait for
  them or that they put off themselves: then it stands as failed, and calls
  them, but while a turn that goes on with it is on its way
  (`ListedThread.starting`). The next turn on news, one that waited behind it
  too, tells its Agent that this one was stopped.
- **A Task may wait on what an installed App publishes** (ADR 0217;
  `waits/facts.rs`), by its name, `basket.wanted@1`, and of one subject or
  any: `wait` with a `fact`. The listener `app-facts` names no App, and
  the kernel gives it only what an App that is on publishes. The wait is a
  row of `agents_waits` whose source is that name, with its `place` in the
  log: what was said before it is passed over. The payload is quoted as
  the App's data, and no field of it is read. What the Task's own Agent
  made the App say is not told, but what a Harness's shells did under
  their shared pass is (#5439). While the turn it opens waits, ten lines
  more join it, the last saying from where `follow` reads the rest. No
  time ends such a wait: its Agent does (`off`), its Person, or the App as
  it is removed, turned off, or publishes the fact no more, which its
  Agent is told. A move to another Project ends it too, as every wait but
  one on a time, and says nothing yet (#5435). One archived for
  everyone is not brought back: it keeps one quiet line that there was
  more. One a member put away in their own list alone still is (#5443).
- **A Task may wait on a change in what an installed App answers** (ADR
  0226; `waits/calls.rs`): `wait` with `every` and a `call`, a method of
  kind `call` of an App installed from a folder, and its `params`. Banda
  asks the App as the wait is set, in no write, and answers what it said;
  then at each moment, as the Task's Agent, by the kernel's
  `ModuleProject::ask_app`, which only `agents` calls. The wait is a row
  of `agents_waits` whose source is `agents.call`, its subject the method
  and its params, its period and its next moment kept as a time's, so the
  one clock (`time_comes`) brings it round: moments missed are one call,
  and one that has not answered is not asked again beside itself. The row
  keeps the last answer and when it came (`answer`, `looked`, `changed`,
  `failed`): the same answer, its keys in any order, is written there
  alone, with no fact, no line and no turn. Another opens a turn, whose
  line quotes both, 2,000 characters of JSON each at most; while a turn
  Banda opened still waits, or it opens no more, it is told once one can,
  against the answer the Agent read last, so an answer that is another at
  each look is no line at each. A tool of the App's MCP server that says
  it only reads, and the App's screen as text, are such calls too. Three calls in
  a row with no answer are told once, and the wait goes on. It ends by
  `off` with the `call`, by its Person's Stop of a turn it opened or of
  all the Task waits on, with the Task, and as the App goes or has the
  call no more, which its Agent is told. An answer that comes after it
  ended, in Archive, or after it was set again, is dropped, and in
  Archive nothing is asked, as in a Task closed for everyone. It goes
  with a Task that moves, as its times do, and ends where the App is not.
- **A Task that only waits stands Waits on, and calls no one** (ADR
  0168). While no turn of it runs, nothing calls its Person and it waits
  on a fact, its `Stands` say `Stand::WaitsOn`: no notice, no push, and
  `banda status` counts it apart (`waits_on`). A turn that ended Done is
  silent only when it went into the wait (`LatestTurn.into_wait`,
  `waits::into_wait`): a turn the Person did not open, or one a wait was
  set after it began, while the Task waits still or the news that ends
  the wait is in its queue. A turn the Person opened in a Task that
  waited already, or wrote into, calls as Done, and once seen the Task
  stands Waits on again; so does the hundredth turn in a row Banda opened
  within a day.
  Where it stands is said in `standing.rs` (ADR 0169), which `counted`
  reads.
  The App that asks for a wait may give its `label` ("#2365"); a wait on
  a Task says that Task's title. The list entry carries them
  (`ListedThread.waits`), and the window reads its list again on
  `wait.set` and `wait.ended`. A wait lasts a day with no news of its
  subject (`waits::LASTS`, or the `lasts` its App gives in milliseconds;
  `agents_waits.until`), and news starts the time again. When it is up,
  the clock that wakes a Later ends the wait (`time_comes.rs`,
  `waits::overdue`) and tells the Agent, which reports to its Person
  once its Task waits on nothing more: that turn calls as Done.
- **A wait keeps what its Agent meant to do** (#3446): `wait` on a Task
  or a time takes `to`, one line of at most 200 characters, kept on the
  wait's row (`agents_waits.words`) and said back whole after Banda's
  news of the end, "You meant to: …" (`waits::meant`): a time come, a
  Task's turn ended or gone, an App's news, a wait that lasted its time,
  and an end with no news of its own, as the answer of a Task it asked.
  They are the Agent's own note: its line carries them, never the line
  its Person reads (#4731). A wait on a Task gives its Person a sentence
  of their own too, "A Task this Agent waited on ended its turn.", with the Task
  by its ID (`Body::Notice.task`), or by its title once it is gone,
  where the Agent reads Banda's words
  with its ID and reply (`waits::of_task`, beside `waits::watch_ended`).
  So do a time that came, "The time this Agent waited for has come: …",
  which in an Arc's chat leaves one set once to the time of its line (#5644),
  and a wait that lasted its time, "Banda stopped watching #7 for this
  Agent: no news for 24 h.", which leaves one Task alone to the window,
  by its ID, and names several by their titles (#4743).
  A wait asked again takes the words it gives, or none. The Agent's
  line, in that Task, carries them, and the list's entry of it as the Person it
  acts for reads it (`listing.rs`): no wait's fact, label or card, no
  other Person's or Agent's read of the list, no Arc's wake or other
  Task's news. `wait` with nothing asked reads the
  Task's own waits, each by its label, words, since and end
  (`waits::read`), as its Agent does after a summary of its
  conversation. Where its Harness says it summarised (Claude Code's
  `compact`, the divider's Compacted), the next message its Agent reads
  starts with one line of what the Task still owes: its waits with their
  words, and its Plan's steps not done (`waits::owed`, #4233). It comes
  once, in the Plan's reminder's place, and only when something is owed.
  A session its Harness could not pick up (the divider's Afresh) loses
  more: the next message its Agent reads starts, always and once, with
  where it reads what was said, Banda's `read` tool, then what is owed
  (`divider::Forgot`, #4236); a session lost outweighs a summary kept
  for the same message. The message stays as written
  (`queue::read_by_agent`, what an Agent reads before a message). A wait
  the Task has already, as a linked pull request's, takes its words by its name: `on: "#42"` with `to` (`waits::worded`),
  or its address where two are called so; `on` alone is refused, so it
  takes no words off. They never pass through
  `pulls`, whose facts others read, and come back with each news of it
  until its watch ends.
- **A Thread has settings: a mode, Plan, and the Harness's options.** The
  modes are Supervised, Auto-accept edits, Auto and Full access. Only a Person changes them, in the message box
  (`agents.configure`, which needs the Decide right): how freely an Agent
  acts decides what it asks. Claude Code's, Codex's and Antigravity's own
  modes are offered too (`offer.modes`, ADR 0200), by their own names,
  each with its shield where Banda knows it, and not the one that plans:
  the one picked (`own_mode`) runs while the mode is its shield, and
  picking it sets the mode so (`full_access::own_mode_kept`). One the
  Agent moves to by itself, in a turn or between turns, is the Thread's
  then, and a notice says so (`transcript::runs`, from what the session
  `ran` to what it runs `now`); one it does not offer is refused. Where
  Banda bridges Full access, the list ends with Banda's own "Never ask"
  (`full_access`); a Harness with no modes gets Banda's three rows, "Ask
  me", "Accept edits" and "Never ask" (`options::BANDA_ROWS`); one whose
  modes Banda does not know, as Gemini, lists them with no shield: the
  one picked runs, the mode stays, and Banda answers none of its
  Questions (`Running::answers_by_mode`). The window does not
  show them yet (#3818). Each message keeps the settings its Thread
  had when it was sent, and its turn sets them on the session when it
  starts. The options come from the Harness, as it last offered them in
  the Thread (`thread.offered`); Banda keeps no model list of its own.
  An offer names the version of the CLI that made it (`Offer.cli`). As a
  Task is read, or a new one's defaults are, and another version is
  installed by then, the engine asks that one once, in a session with no
  prompt, and the Task takes its models (`offers::look`, #5162);
  `harness.offered` has a new Task's composer read its defaults again.
  A Harness may rename a model's word between versions, as Claude Code
  has Fable 5.2 as `claude-fable-5-2` and as `fable`: a kept model the
  session offers under another word is set under that word, and the
  Thread keeps the word it runs by (`options::same_model`, `kept_model`).
  One it offers under none is a notice, once: the Thread keeps the model
  that runs instead.
  When the Harness starts or leaves a plan by itself, the Thread's settings
  follow; a mode it moves to otherwise, or a stricter one it runs in
  because it lacks the chosen one, is a notice.
- **A Question is answered by a Person.** It shows every answer the
  Harness offers, its "always" answers too. A Harness without modes of its
  own does not ask: the engine answers its Questions by the Thread's mode,
  allowing once where the mode allows, and asks the Person otherwise.
- **A Question may hold a form** when the Harness asks for more than a
  choice, as Claude Code does for its own questions and Codex in a plan
  (ACP's form elicitation). Submit sends what the Person filled in, which
  the engine checks against the form first; Skip declines. No mode answers
  a form. What a Person types in a field the Harness marks secret reaches
  the Harness from memory only: the Thread and the outbox keep a mask. A
  form Banda cannot show goes unanswered, with a notice. A choice may say
  what it looks like, its `preview` in markdown, which Claude Code's
  adapter carries in the option's `_meta` (`_claude/askUserQuestionOption`):
  the card shows it beside the choices, a pick there is a look and Submit
  answers, and the answered line opens the one chosen (#2361).
- **A Question closes** when the Harness stops waiting for it, as when it
  times out, when its turn ends unanswered, and when its answer never
  reached the Harness.
- **An Agent asks its Person to decide with Banda's `ask`** (ADR 0191,
  `own_asks.rs`; `agents.ask`): a title, what it is about, and two to
  eight answers, one of them marked as its pick. What it is about is
  required, markdown as a reply's, written for a Person who read nothing
  else of the Task: the Question keeps it as `about`, and the card shows
  up to two lines. When there is more, the whole preview opens the full
  context in place. “Recommended” stays with the Agent's pick, including
  after the Person chooses another answer. The Question
  is the engine's to keep, as an App's is (`asks::write`), so no Harness
  waits for it: the end of the turn and a restart of the engine leave it
  open. It is a form of one choice, the pick its default, with the
  Person's own words beside it; a choice that comes picked is a look, and
  Submit answers. The answer is told to the Task's Agent as the Person's
  message (`own_asks::decided`), which starts its next turn: what they
  chose by its name, what they wrote, or that they skipped it. A
  Harness's own questions say nothing of what they are about. An Agent's
  Question is its own Task's, whatever Task it names; a Person names the
  Task.
  While it waits it holds no turn: the Task takes its Person's message
  and another Task's (`own_asks::asks_otherwise`), a turn's own Question docks
  before it, and Esc stops a turn that runs beside it. The Task asks its
  Person all the same: it stands as theirs, and moves to another Project
  only once answered. A new session is handed one that waits still
  (`handoff.rs`).
  Its own Agent alone takes back one that needs no answer any more
  (`agents.unask`, `banda unask`; #3492, ADR 0191's decision 5), named by
  its entry when its Task has several open: it closes, as one a Harness
  took back does, the Person sees "No longer asked", and no turn opens.
  A closed Question keeps who closed it, `closed_by`, and the words of an
  Agent that gave its `why` in taking it back, `closed_why` (#4001).
  What the Person decided is read by any Task of the Project
  (`agents.decisions`, `decisions.rs`; #3445, by ADR 0191's decision 4):
  such Questions, open or answered, 50 a page, the latest first, each with
  its Task, the answers offered and the Agent's pick, what they answered by
  name and in their own words, who answered and when (`by` and `answered`, from the entry's
  `answered_by` and `answered_at`; one answered before they were kept
  says neither). It is read where the Task keeps it, with no copy; a
  fork's copy is its source's while the source holds that Question and
  the fork answered none of it. So another Task reads an answer, with
  `banda decisions`, rather than having it typed again: a tool an Agent
  uses seldom, which `banda mcp` does not list (the tools' budget).
  `earlier` in the answer says more came before, and is the next `before`.
  What each is about comes only with `on`, as in a list it is most of it.
  `read` says such a Question so too, its answers and not the form's
  buttons (`own_asks::offered`).
  A Question says what it decides with `on`, a pull request's or an
  issue's page, made whole by `banda_forge` (`PullRef::url`, an issue's
  as a pull request's) and refused in any other form, a bare `#12` too;
  `decisions { on }` reads those on it, its case aside, and with
  `answered` only those answered, the latest answered first: the
  Question's drawer draws that one under its title, "Answered before in
  ‹Task›: ‹answer›". One asked again
  on the same page is asked all the same, and `ask` tells the Agent the
  answer given last on it: the latest stands.
- **A Task points at another's Question in its reply** (`agents.point`,
  `banda point`, a tool used seldom that `banda mcp` does not list; `points.rs`; #3493, ADR 0191's decision 4): an entry of its Agent's
  turn, a message whose `points` names the Question by its Project, Task
  and entry alone. Its `text` is the line a window from before `points`
  says instead (ADR 0183, decision 7, refuses a new kind of entry): it
  names the Task, not the Question. An Agent finds its entry on that
  Task's card as `asks`, the first Question it asked with `ask`, apart
  from `stands.by`, which may be its Harness's own (`cards.rs`, #4488).
  Only a Question another Task asked
  with `ask` and that waits is pointed at, never a Harness's own, whose
  words are its turn's; one of another Project is checked where it is
  drawn. The window reads it in its Task (`agents.task` with `entry`),
  again on that Task's facts about it and after its own answer settles
  (even a refusal can mean it was answered elsewhere), and draws it as that Task's chat
  does, its name first: the card, answered there by `agents.answer`, or
  its line (`asking/Pointed.tsx`); a quiet line where it is gone or out of
  reach. One of another machine's Project (#4091) the window cannot read:
  it asks its own engine, `agents.pointed` with the entry that points, for
  the Person that Task works for alone. That engine asks the asker's
  Project by `ask`, as the Agent that pointed, from a Project trusted;
  `pointed` is carried there (`FROM_PROJECTS`), answers for a Question
  asked with `ask` alone, not to a Project held out by name, without what
  the Person typed in a secret field, and says its machine. The card answers by the
  Window's `agents.answer`, a toast's door, which goes to that machine,
  then reads again (`asking/away.ts`). That machine tells this one as the
  Question is answered or closed there (#4096): `point`, of a Project
  trusted, asks it `pointer_watch`, which keeps the pointer in
  `agents_pointer_watches`; the answer's transaction takes the rows, or
  the listener `pointed-moves` as it hears `question.closed`, and carries
  `pointed_moved`, ids alone, back to the pointer's Project, which writes
  `pointed.moved` with the pointer's entry on its Thread; its card reads
  again. The rows go as the asking Task leaves, untold.
  An Arc hears what came of the answer too, wherever that Task is, with
  no `wait` of its Agent's (Roma, 2026-12-21, #4673): its pointer's row
  says `follows`, one of the Arc's own Project is kept too, and one of
  another Project of this machine is asked `pointer_watch` as another
  machine's is. Past the answer the row stays, with the message that is
  the `answer`; as the turn that takes that message ends,
  `waits::turn_ended` tells the Arc as it tells one that waits, once
  where it does both, in another Project by the same `ended`, with the
  turn as `follows`. So the end of a turn that ran as they answered is
  no news, nor an answer taken back. The Arc has no wait of its own by
  it: what it says still calls its Person. The card reads
  again itself too, in its one reader, for a machine from before and for
  a Task gone: as it comes into sight, as the window comes to the front,
  as it sends an answer, and every 30 s while it waits in sight in a
  window in front. A read that does not reach that machine keeps the card as last
  read; one out of reach reads again as the window comes to the front.
  The asking engine judges the answer, and refuses one to a
  Question answered, closed or gone in its own words (#4096). A machine from before answers
  no `pointed`, and a Question refused to this Person or Project is out of
  reach: the line, which says where to answer. Nothing shows while it
  reads.
- **In the new window a Thread's chat is a talk, a Task's as an Arc's**
  (#5597; ADR 0187, decision 6; #5716 for every Task). An Arc's head in
  the card is 44 px as a Task's: its Mark, its name, and at its end one
  line of words for how it stands (`headWords`, at work the words of its
  card, `worksWords`). It speaks in plain text, as any
  Agent. `asTalk` (`thread/arc-chat.ts`) puts what a turn that ended did
  in one line after the words it led to, the files it changed inside; and
  its first words after a message its Person wrote into a running turn
  stay out of that line. A turn no Person opened (`TurnView.by_person`)
  says "Came by itself" and when, on the notice that opened it. Its
  message box is a Task's (`Composer.tsx`, below). The window doesn't say
  yet which Projects it hears (`ListedThread.hears`; #5769). The rest,
  its entries, menus and lines, is a Task's. `ThreadAround.arc` says it,
  from the row's `kind`.
- **A Thread's screen has one rule** (#5698 for an Arc, #5716 for every
  Task): two sizes, one grey line, one set of gaps, one clock by 24
  hours (`talkClock`). The sizes are the type scale's
  (`client/ui`'s `globals.css`): what someone says, its message box and
  its desk's rows are 14, all else 12, a reply's heading its size in
  bold, code its own. All that is no one's words is `Quiet`
  (`lines/quiet.tsx`), *what · when · detail* at the talk's left edge
  with no sign, a small chevron where it opens, and colour only for a
  message held, refused or not delivered: a notice, a wake, the turns it
  looked in, a letter, what it asked or told another Task, its pause and
  what a turn did, a call, a thought and a turn that was stopped are
  drawn with it, and none has classes of its own; a turn that failed
  keeps its sign and its Try again. A
  line of Banda's loses its full stop there. `ThreadAround.clock` is the
  chat's clock, by 24 hours in every Thread's, as its details' is. A Task's
  fold says how long and what it did ("Worked for 2m · read 6 files,
  edited 3 files"), an Arc's the time and its files; what an Arc does by
  itself (the turns it looked in, its letters) is an Arc's alone. While a
  turn runs all its work is that one line under its last words, with the
  clock and the step ("Working for 45s · Running pnpm test"), opening to
  the steps so far (`working`, `thread/timeline.ts`): its fold takes the
  line's place and key as it ends, so nothing over the last words moves
  and one opened stays open. `talkRoom`
  (`thread/Transcript.tsx`) keeps the two gaps: 8 px between a grey line
  and the reply it belongs to, 24 between turns, a Question's card a
  turn's gap off its fold. A block (code, a table, steps, a console, a
  Question's card) stands on the plain fill with no edge, its head 44 px;
  one sign says "asks you", the orange triangle (`asking/AskMark.tsx`),
  and a Question's card has no orange edge and no coloured words. The
  message box's + and the Question's line over it share a column: a
  sign's middle at 22 px. The Question's line shows only while an open Question
  is out of sight (ADR 0230). In an Arc's details a row of
  "Keeping an eye on" begins with what is watched, a time's too, and says
  under it how often and when (`lineOf`, `thread/eye.ts`). A short turn's
  fold shows only under the pointer in an Arc's talk alone (#5644).
- **The message box is one** in a Task, an Arc and a New Task (#5762):
  the words over the whole width, then a row of controls at the box's
  foot: +, Plan when on, and at the right access (its icon alone, its
  name in the tooltip and the menu), the account, the model with its
  effort, the context and Send. What gives way in a narrow box asks its
  own width (`@container/box`), never whom it writes to; under 17.5rem
  the controls fold into the one ⋯ (#4538).
  The context's ring, from half full on, opens a menu that says it whole
  and has Compact now and Clear (`composer/ContextUsed.tsx`, #5769): the
  one place of the context, an Arc's too.
- **While an Arc's machine is away or stopped** its head says since when,
  and one line under its chat how many messages wait for it (#3889;
  `thread/ArcAway.tsx`).
- **The Tasks an Arc leads are a tab beside its chat** (#2742, row 69;
  `thread/led.ts`, `thread/LedPane.tsx`, `agents.led`): a Pane like any
  other, so its place, its width, its × and its keys are the Tiling's. It
  has the Tasks its Agent started (`Listed.parent`, read by `useStarted`,
  which gives no App every Item), of every Project and machine the window
  lists, as Waiting on you, Working, Done and Open, by
  where their engine says they stand. It asks no engine and keeps nothing,
  and names a machine that does not answer. A click opens the Task beside
  the Arc (`pane.beside`). In the new window it opens by itself once an Arc
  leads a Task, as a Crew's Pane does, and closed it stays closed: the
  button at the Arc's head, which says how many it leads, brings it back.
- **In the new window a Question stands in the chat** (ADR 0199), where it
  was asked, and is answered there; a sub-agent's too. A message that
  tells its Agent the answer names the Question (`question`, `asks::told`)
  where the answer is all it says, as for `ask` and a no to `ask_switch`,
  so the window can show it once (#3439; the window does not yet). One
  that says what came of the answer, or that its Person changed while it
  waited, names none. One line over the composer goes straight to a
  lone Question. For several it shows the count and first title, and
  opens a list above it. A row goes to its Question in the chat
  (ADR 0210, `pane/src/asking/AskBar.tsx`). Enter and Esc answer only one in sight
  (`asking/in-view.ts`), and that one alone shows its keys. Another
  Task's Question an entry points at counts there too, after the
  Thread's own, each once: its card says to its Thread that it waits
  (`InChat.tsx`'s `Points`), and the keys answer it by the card's own
  door (#4099). One pointed at before the first page the chat holds no
  card says: `agents.pointing` names the latest 20 pointers before it
  whose Question waits, each read where it is asked, but a Question an
  entry the chat holds points at too, and the line counts them first
  (`asking/early.ts`, #4102), read as the chat opens, as the window comes
  to the front and every 30 s while one counts. One of
  another machine counts as it was last read (#4096); one of a machine
  away is left out, with the others of its Project.
- **New is one page** for a Task and an Arc (ADR 0231, #5770;
  `thread/Start.tsx`): the switch over the message box changes
  `ThreadArgs.arc` alone (`asArc`), and the box, which stands still, says
  in its row the Project and the machine it starts on
  (`composer/NewThread.tsx`; what each menu offers is `composer/where.ts`,
  pure). The machine's control shows only beside a second machine. A pick
  of another Project or machine draws the draft anew there; what its
  message has of its old Project, its pictures and dropped files, is kept
  in the new one first (`composer/carry.ts`), by the unlisted action
  `agents.draft.carry`, as each engine is the one the Window's directory
  gives. One that cannot go is named over the box, and the draft stays
  where it was, whole (#5772). An account chosen that the new machine
  lacks is named there too (`ThreadArgs.wanted`). Under the box stand
  "Connect an Agent", a beginner's line and examples and the Window's other
  Panes. The line says what an Arc or a Task is, until one piece of work is
  finished on any machine the window reads (`useNothingDone`), and a Task's
  examples stand as long; an Arc's stand for the first Arc. While there is
  no Project at all, the row has "Add a Project", which opens what the
  menu's line opens (#5896). What either adds is put into that draft, as by a
  pick: the two give `project.add` the draft's key, the Window answers with
  `place.draft@1` (`agents.draft.place`) in place of a new Task, and the page
  whose draft it is hears it as it hears how its files went.
  Sent, the box goes to the foot in one move (`thread/to-foot.ts`).
- **A Person makes an Arc in two ways** (#3842). New Arc
  (`agents.arc.new`, which answers `new.arc@1`) opens New with
  Arc on: `ThreadArgs.arc` marks the draft, and `useNewArc`
  (`thread/new-arc.ts`) says what its first message asks besides, the one
  Project it hears and lives in, and its name, "banda arc". In no
  Project it names nothing to hear, so it hears every one, and lives in a
  folder of its own (ADR 0231, decision 4). Make this Arc…
  (`agents.arc.make`, which answers `make.arc@1`) asks `agents.make_arc` of a Task, and turns an Arc
  back; the Window draws its rows (`client/web/src/titles/MakeArc.tsx`).
  Both say whether an Arc of the Person's is listed already (`others`), as
  the engine knows only its own machine's (`useNoArcYet`). Who may, and
  where, is the engine's.
- **The Person puts an Arc where they want it** (ADR 0227, decision 6):
  the sidebar works out its place and asks `agents.place-arc`, which marks
  it on its host as a pin is (`list/sent.ts`): it shows at once, and goes
  back where the host refuses.
- **An Arc that goes asks what becomes of its work** (ADR 0227, decision
  8; `list/leaving.ts`). Archive and Turn back have one road each
  (`agents.archive-task`, `agents.arc.make`), so every door asks: where the
  Arc leads Tasks, or alone hears of all it hears of, `LeavingArc.tsx` says
  what is lost and offers the Person's other Arcs in reach. What and in
  which words is `@banda/ui/lib/arc-leaving`'s, from the lists of every
  machine; the Window's `DeleteDialog` has the same part
  (`ArcLeaving`) and gives `agents.delete-task` the Arc picked, `to`. The
  work goes first, each Task on its own machine (`handWork`), and where any
  is refused the Arc stays, the Person is told which, and the Arc picked is
  told only of what it leads now, not of every Task. Undo brings back
  the Arc alone. An archive for its reader alone asks nothing (#5370).
- **A Person's first Arc is made by their first message to it** (#3892).
  With no Arc listed but in the Archive, New Arc and New's switch make the
  first Arc's draft (`ThreadArgs.first`), New Arc in this machine's
  No Project; a first run's card shows it at once, with three things to
  ask of it. Its first message, or a Pane
  opened beside it before, places it: in the Project "Arc" that
  `projects.create` makes, trusted, by one command, the Person's own ID
  there (`draftsProject`), so their next first draft finds it again from any
  device (#5495). It takes no Project by its name, which may be one of
  the Person's own; where another folder "Arc" is there already, it starts
  in No Project. Then `agents.send` asks an Arc named "Arc" that names
  nothing to hear, so it hears every Project.
- **A Question is one module** (`questions.rs`): asking it, its answer and
  its close, with their rules, writes and facts; `live.rs` holds the
  Harness's wait for the answer and a form's secrets.
- **A tool call shows what it did:** a file change as its diff, and what
  a command printed, with how it ended. Codex sends output as it prints;
  Claude Code sends it once the command is done. The Thread keeps it all,
  up to 4 MB for one command's output, text or diff, which only a runaway
  command reaches; a diff past it says so instead.
- **A Visual is a page the Agent shows** (ADR 0037): `show_visual` keeps
  its HTML in the Project's data, `projects/<id>/visuals/`, and the Agent's
  turn that runs gets an item, `visual.shown`, which no fold hides. Its
  engine serves it whole (P1-3, #2855): as the frame comes near showing,
  the Pane's session asks the engine of the machine that keeps it for a
  token for the page (`agents.visual_link`, an hour's, given to no Agent),
  and `/p/<token>` answers the page dressed in Banda's sheet and the
  script that speaks the frame's words, under `sandbox allow-scripts
  allow-forms`. The frame loads the device's address for it, on the
  desktop `app://preview/[<machine>/]<token>`, which main relays to that
  engine; the frame passes it the look's colours as T3 Code's variables.
  The dress is written once, in `sdk/contract/src/visual.ts`, whose test
  keeps the copy the engine includes (`sdk/contract/visual-dress.html`);
  the engine dresses a page as it lays it out too.
- **A Visual's page is laid out before it shows** (ADR 0037, decision 3;
  ADR 0132, decision 7): `preview_visual` answers its height, its
  console and a picture in each scheme, dark and light unless one is
  asked, and `show_visual` asks its heights at the widths a Thread may
  be. The engine part asks the machine's browser
  (`engine/src/laying.rs`), whose driver lays the page out in a
  Chromium with no profile, in this machine's look, with every window
  closed. No window lays a page out. A check starts that browser, and
  the fetch of its Chromium where it is not here; where the system
  wants the Person's leave first, the browser asks in the Agent's Task.
  The Agent retries once it is ready. If the Person declines or the
  browser is unavailable, the Agent may show the Visual unchecked.
  The heights are a hint where the Agent gave a height: where the
  browser is not set up, the frame takes the Agent's, and nothing
  starts. With no height of the Agent's, the frame takes the heights'
  at the reply's width, or the lowest, and grows as the page loads.
- **A Task has a Plan** (ADR 0163): the short list of the steps of its
  work across its turns, each to do, doing now, done, or waiting for the
  Person with what they are to do. Its Agent keeps it with the tool
  `plan` (`agents.plan`, `plans.rs`): the whole list each call, none to
  read it, an empty one to clear it; only the Task's own Agent does. It
  is a column of the Task's row, so it outlives a turn, a restart and a
  change of account, and moves with the Task; `thread.planned` says each
  change, and the Task's view and the list's row carry it. It calls no
  one and wakes nothing, yet a step that waits holds its Task in Your
  turn once seen, where `agents.toml`'s `waits-in-inbox` says so, as by
  default (`Calls::Held`; `engine/src/counted.json` has the
  cases): of a Plan with steps not done that the last
  turn ended without, the Agent reads a line before the next message it
  gets, once (`plans::reminder`, the row's `plan_turn`). The Pane draws it as the details card's first
  section (`thread/TaskPlan.tsx`), where a step is a button that goes to
  the item it last changed at, which the engine keeps with it (`at`;
  `thread/place.ts`); where the card is not beside the messages,
  its button says the count (`thread/plan.ts`), and so does the Task's
  row in the sidebar, before its time (`list/rows.ts`, the card's `plan`
  slot). The card stands beside the messages in a Pane from 1084 px
  wide (`DETAILS_BESIDE`). The messages, the start of a new Task and the
  composer centre between the Pane's left edge and the card. The messages
  keep their width. A Harness's own list of
  one turn is Steps, below.
- **Moving through a Task.** The button to the end stays centred on
  the composer when the Plan shifts the column. From three messages of
  the Person's, their marks stand on the left edge of a Thread 40rem
  wide or more without a hover, so they are found without knowing where
  to look. In a narrower Thread they fold away: a handle of three
  strokes shows there whenever the scrollbar shows, for the Person's
  scroll and for a jump as a sent message's, though not while the
  Thread follows a reply by itself, and the pointer at that edge or
  keyboard focus unfolds them. A mark
  says its message under the pointer or keyboard focus, and under a
  finger none show. The scrollbar on the right fades after scrolling
  and takes no room from the text.
- **A Task's row, said whole (P4-5).** The same listener says each row
  that changed by `thread.listed`, after `thread.stands` and in the same
  write: the row `listing::listed` reads, the one `agents.tasks` answers,
  with only what is the Task's (`ListedThread::shared`). Every follower
  of the Project hears a fact, so a row carries nothing that is one
  reader's own: their marks, how it reaches them, an Arc's unread count
  and what it hears, where it stands for them and what they may do, a
  wait's words. The last row said is kept with what `thread.stands` said
  (`agents_threads.stands`, `row`); a Task kept before rows were said is
  kept with no word. Where the Task itself moved, by what is in that row
  alone (it began or ended a turn, asks, waits), the fact names whom
  `thread.stands` was said for (`moved_for`, #3425): a list of any other
  reads its row again, and none does for a Person's own mark.
  `agents.tasks` says `rows: true`, and a list of it,
  the window's and the phone's, does what `heardRow` in the contract
  says: it puts a row in place with the reader's own parts kept (which
  they are, a test beside `shared` writes for the contract:
  `WHOSE`, #4858), puts
  the reader's own `thread.stands` in the row, and reads one row
  (`{task}`) for the rest. A list of an engine before, which says no
  `rows`, folds each fact as it did (`applyThreads`), until no engine
  the window takes is older (ADR 0183's `min`).
- **Where a Task stands.** Its Person's turn, open, at work, put off
  until Later or archived, and why when it is their turn: it asks, it
  failed, it is done, it woke, a step of its Plan waits (ADR 0169). One
  module says it, `standing.rs`: `stands` is pure, the Task as listed,
  the time and `agents.toml`'s `waits-in-inbox` in. The bar's counts
  read it (`counts.rs`), a listed Task carries it (`stands`), and the
  engine says each change by `thread.stands`: a listener (`watch`) hears
  the facts that may move a Task and, once that change is kept, says
  the Tasks it was about that stand elsewhere than the row's `stands`,
  what it said last. After the change and not in it, so a command's own
  facts stay its last, as a window that sent a mark waits for them; a
  change of several facts says the Task once. It follows the folder of
  `agents.toml` by the engine's one watcher, reads the setting as the
  file changes, and looks at every Task as it starts and as that
  setting changes. A Task none was ever said of is open; a
  moved Task carries no `stands`, and is said again where it comes. One
  put off says what it does all the same (`Stands.does`, working or
  asking), as a Later outranks both. A turn its Person opened that waits
  and starts by itself is on its way (`store::on_its_way`, #5322):
  between their answer and the turn that takes it, a step of the
  Plan that waits does not call them again. The end of a turn they have
  not seen calls as ever. What calls says which it is
  (`Stands.by`), the Question asked first or the latest turn, and since
  when (`Stands.since`): since that was asked, or since the Task came to
  rest after that turn, with the sub-agents and Crews that worked on and
  the wait it went into, and no earlier than a wake by itself. It comes of what is
  kept, so it stays as it was after the Archive, a mark unread and a
  move, where another machine's clock wrote it: the notifications tell an
  old call from a new one by it (#3715). And after a mark of its Person's
  the window draws ahead (seen, unseen, archived, unarchived, Later) the Task is
  said even where it stood, so the word always answers the mark. The
  window keeps the answer in its list, makes the Task's mark of it
  (`markSaid` in `client/ui/src/status.ts`) and reads where it stands
  (`standOf`): at work, asking, done, failed, held by its Plan, woken,
  put off, archived or open, by the settings and the clock of the
  machine the Task is on. It keeps no rule of its own for a Task. A mark
  of the Person's that alone says where the Task goes, archived, put
  off, back out of the archive, or seen of the turn that called, draws
  the row ahead on its way and as it is heard (`sent.ts`, `ahead` in
  `list.ts`), so the row moves under the click, and the engine's word
  wins a moment later (decision 4). Marked unread, it calls
  again for what its latest turn tells (`tells`); its waking seen, it
  waits for that word. A Task its engine says nothing of,
  as one older than the word, rests and is open.
- **Each Person's own marks** (#3425). What a Person saw of a Task,
  their Later, their pin and when they last took a mark off by hand are
  theirs: a row of `agents_views (thread, person, seen, later,
  cleared_at, pinned)`, keyed by both. `marks.rs` is its one writer
  (`laters.rs` writes a Later through it; the architecture test holds
  that, and that no other file names the old columns of
  `agents_threads`). The four commands only a Person may use to mark
  what they saw (`read`, `unread`, `see_woke`, `import_marks`) and their
  check live together in `marks.rs`.
  Whose row a call reads and writes is one rule,
  `starters::whose`: the Person who calls, as this machine names them
  (`Call::person`); for an Agent or no caller, the Person the Task acts
  for, else the machine's owner. A list reads its reader's row with each
  Task's (`starters::Reader`): a Person's, their own; an Agent's, its own
  Person's, while the kernel says no other wrote in its Task or that it
  stands as an admin still (`Call::own`); after that, or where who wrote
  was not read in time, no one's: it reads no mark, and no Task waits for
  it (`Ring::Nothing`). Only the engine, to say where each Task stands
  (`thread.stands`), reads each by its own Person's marks, and there the
  owner's pins decide which Tasks past the limit are kept. What wakes a Later (`heard`, `waited`, its
  time, an archive) walks every Person's, but a message wakes only its
  writer's and those an Agent set. The archive stays the Task's, shared
  by everyone in it: a window's archive moved to the host takes no Task
  any Person took a mark off. As an archive ends every Later of the
  Task, an Agent of a trusted Project archives none a Person put off
  Someday or to go on by itself (`rules::later::may_end`). A Person may
  also archive a Task for themselves alone (`agents.archive` with
  `mine`, #3425): `hidden` in their own row of `agents_views`, which
  ends only their own Laters, takes only their own pin and says
  `thread.archived` with their `person`; the Task's `archived` stays
  as it was for the others, and every reader of the Task's own archive
  (Arcs, wakes, waits, limits) is untouched. Both hold by the one rule,
  of the later of the two (`rules::archive::holds`, `latest`). What
  happens in the Task after takes it out of both, by the one door to its
  time (`writer::touched`, #3197): everyone's with `thread.unarchived`,
  each Person's own as their list tells by its time. So an archive is
  kept only of one in Archive, and a read asks for no more than that.
  A Person closes a Task two Persons wrote in (`rings::shared`) for
  everyone (`agents.archive` with `close`, #3425): its `archived` says
  `by`, the Person who closed it, and it is closed for each reader
  whatever their own archive (`latest`). Nothing new takes it out
  (`holds`, `marks::back`). A message sent into it is refused at the one
  door (`sending::may_take`), but an answer to what its Agent asked. None
  waits in it for a yes: `held::hold` asks the same, and one that holds a
  message is closed once its Person answered. `marks::open` refuses a
  Later, a retry, its Person's Go on, a move, a side chat and an Edit
  (`agents.may_rewind`, before its files go back), and refuses a side chat
  of it too, as that would run its session
  (`marks::shut`); what a side chat already runs or holds, with what its
  Harness goes on with by itself, and a fork, stay its own. Their turns
  offer no Retry, Edit nor steer (`queue::answer`): the turn rules know
  them closed (`TurnFacts::closed`) and refuse them in the doors' words,
  and a close or a reopen says the Task's turns and its side chats'
  again (`queue::say_with_sides`); an ordinary Archive leaves that to
  the message that brings the Task back (#5150). Its session goes as it
  is closed (`agents.archive`), and with it what its Harness would go on
  with by itself; its queue is held (`writer::known`): an answer, or
  what an Agent told it, waits there, and its Agent opens no turn of its
  own (`between::open`). What a wait brings, its own or a side chat's,
  is a line its Agent reads once it is reopened, no turn
  (`waits::tell_both`); a time that comes again says nothing meanwhile
  (`waits::came`). It is reopened by
  `agents.unarchive`, which takes `Manage`: its Person's, or a trusted
  Agent's (ADR 0162); what waited then starts (`writer::reopened`).
  `TaskCan.close` says it may be closed, `TaskCan.reopen` that it is.
  A Close keeps its command ID (`archived.close_id`). Undo asks
  `agents.unarchive` for that Close alone (`undo_close`, #5081).
  In the same transaction, before either mark changes, it refuses a
  Close that no longer holds or never wrote. An ordinary Unarchive
  uses `only_plain` to require a current archive without a closer.
  This protects a later Close even when the Window last saw one writer.
  Reopen without either condition works as before.
  A deleted Task's rows go with it
  (`store::delete_thread`).
  The mark facts (`thread.seen`, `unseen`, `pinned`, `later`, `woke`,
  `woke_seen`) name whose they are (`person`); an older one names none.
  So does `thread.stands`, whose marks it was worked out with, and a
  list says whose it read (`reader`, `starters::Reader`). The pane's
  list folds only its reader's marks, and reads a Task's row again
  (`agents.tasks {task}`) after its reader's own mark or where it
  stands for another Person: where it stands for the reader is the
  engine's word (slice 1b).
  The rows travel with a moved Task, as `store::THREAD_TABLES` names
  the table; to another machine they become one row, its Person's there
  (`ThreadRows::persons_as`). The marks `agents_threads` kept before
  move, in the engine's first write as it opens a Project
  (`marks::moved_in`), to the row of the Person each Task acts for, else
  the owner's, and the old columns are emptied.
  When Undo restores a Later that was to try a failed turn again,
  `agents.later` takes that turn's ID in `resume_turn` (#5101). Only
  the Person can ask, as with `resume`. If a different turn failed
  since or this one went again, the call leaves the marks alone.
- **Whom a Task calls** (#3425, slice 2). One module says it,
  `rings.rs`: `rung` gives each Person who wrote in a Task (its
  messages, answers and edits, by their indexes, an edit at its message's
  time; another Task's Agent's as that Task's Person's, but an answer
  this Task's Agent asked it for, and its own Agent's replies, as none)
  `Rings` or `Unread`, by `agents.toml`'s
  `rings`: `last-writer` (the default) calls the one who wrote last,
  `every-writer` each of them, `never` none. A Task no one known wrote
  in is the owner's. A list says how a Task reaches its reader
  (`rung`: left out where it calls them, `unread`, or `nothing`), and
  `standing::stands` makes what it asks, its turn's end and a step that
  waits a writer's turn as ever, Done's or Failed's mark and all, but
  `quiet` for one it does not call: unread in their list, with no call
  (#4574), as the bar's counts (`standing::calling`), an Arc's wake and a
  list of what waits (`counts::for_person`) leave it out. One who never
  wrote sees no call and no mark,
  its latest turn read as seen, unless they marked it unread by hand. A
  list asks it only of a Task that asks, ended unseen or has a step that
  waits. The
  bar's counts, the window's teller and the phone's push, which reads
  the owner's line, follow it. One Person alone wrote last, and is
  called as ever. An Arc's wake still goes to the Person the Task acts
  for, and only when the Task calls them.
- **A pin.** The Person pins a Task, or an Agent of a Project they
  trust does (`agents.pin`, the right `Manage`; #3205): its row and its
  card say since when (`pinned`, the host's time), and the new window
  keeps it in Pinned in that order. It moves no Task and is no stand:
  a pinned Task stands where it stands. Pinned again, it keeps its
  moment; archived, it loses every Person's pin as the archive is
  written (`marks::archive`), or only its Person's when archived for
  them alone, as what is put away is not kept at hand,
  and one in Archive is refused a pin (`rules::archive::may_pin`); put
  off, it keeps it. Only `marks.rs` pins (held by the architecture
  test) and says `thread.pinned`; the pin moves with the Task's rows.
  The Window sends it as it sends a mark (`sent.ts`, `agents.pin-task`).
- **What a Task at work shows.** A usage limit that holds it, that it
  said nothing for three minutes, that its Harness compacts, or what
  its turn does: the first that holds, said once, in `doing.rs`
  (`shows`, pure: what the turn does and the time in; ADR 0169,
  decisions 1 and 3). `agents.doing` and a listed Task carry it
  (`shows`), and the clock is the engine's: the turn's own loop wakes
  as its silence comes to three minutes and says it stuck
  (`Doings::tire`), so a window keeps no clock for it. The window
  draws it (`doesOf` in `client/ui/src/status.ts`).
  `BANDA_TEST_STUCK=<ms>` shortens the three minutes, for the
  end-to-end tests.
- **An Agent's Steps** for its turn are one entry whose steps follow the
  Harness: each plan it sends replaces the steps, and an empty one clears
  them. A new turn's plan is a new entry. Codex in plan mode writes its
  plan as a message instead.
- **What the Agent has used**, its context and what it cost when the
  Harness says, belongs to the Thread (`thread.used`) and shows under the
  message box. What it says between turns reaches the Thread at once.
- **Messages on the Task card** (#2743, ADR 0188). The transcript
  sets the summary of work close to its reply and leaves more room
  before the next request. While the Agent works, the current step
  and elapsed turn time share one line. A long step fades before the
  clock. Open the line to see the calls and thoughts behind it.
  Hovering it shows the stop key while the key can stop the turn.
  On every message the actions and time appear together on hover or
  keyboard focus and stay visible on touch screens. Another Task's name
  opens it from inside its message.
- **A message the Harness names anew** (ACP's `messageId`) starts a new
  entry.
- **Slash commands** come from the Harness with what it offers the
  Thread (`thread.offered`). A message that starts with `/` and one's name
  is sent as it is, and the Harness runs it. Claude Code says them just
  after a session opens: the session keeps them, and the turn writes them
  as it starts or ends. A session that has not said them yet leaves the
  Thread's. A list said between turns reaches the Thread at once, like
  what the Agent has used, and a new Thread's message box offers what the
  Project's Threads on its Harness last learned. The window suggests them as a
  message starts with `/`, and adds `/plan` and `/default`, as T3 Code
  does: they switch plan mode and send nothing.
- **A message can carry images**, as in T3 Code: PNG, JPEG, GIF or
  WebP, at most 10 MB each, 100 per message and 80 MB together. The window
  makes a PNG or JPEG with a side longer than 2000 pixels smaller first.
  Each image goes to the engine as the Person adds it (`agents.attach`),
  in a call of its own, since one WebSocket message holds at most 32 MiB;
  the message then names them. A window may send the bytes beside the API
  instead: `agents.upload {use, size}` gives it a token for a picture
  within the image limit or a dropped file of its declared size
  ([Bytes](../../platform/bytes/README.md)). The bytes go up by `PUT /u/<token>`
  (`platform/bytes`), and `attach` or `keep` takes them by `bytes` in
  place of base64 `data` (P4-2). An Agent sends base64, as the route is
  outside the fence. The engine keeps the bytes as a file in
  the Project, and the window reads them back with `agents.image`, in
  base64 or, with `token`, by a token for `GET /b/<token>` for an hour
  (`Bytes::file`); an Agent reads them in base64. An image
  no message took within a day goes when the next one is added. A Harness
  that takes no images (ACP's `promptCapabilities.image`) says so in what
  it offers, and the window offers no images; a message with images gets
  the text alone, with a notice, and one of images alone fails its turn.
- **An image is looked at whole in Quick Look, and kept as a Pane** (ADR
  0193). A message's, an attachment's once the engine keeps it, and a
  tool's are the Pane `agents.image` (its id, name and kind), which the action
  `agents.image.show` peeks over the desk, or opens beside with `keep`. It
  is drawn by the window's picture previewer, Files', which fits, zooms
  at the pointer and pans; with none, the picture fitted. A reply's
  picture by a whole path is a file, shown through `show.file@1` the same
  two ways, its buttons above it; the chat draws no viewer of its own.
  Until a message is sent, Quick Look counts and steps through its
  attachments separately. Once sent, the pictures join the Thread's blocks.
- **A reply's table shows about ten rows in the Thread** (ADR 0193,
  decision 1; `MarkdownTable` of `@banda/ui`): it scrolls inside, its
  header and first column kept, Copy above it (TSV and HTML), and under a
  longer one its size and Expand all rows, which grows it in place.
  Streamdown's own table controls are off. Larger, its Quick Look and
  Open as Pane above it are the Pane `agents.table` (its Task, message and
  which table of it), which the action `agents.table.show` peeks or keeps:
  it reads the message with `agents.task`, finds the table again in its
  Markdown (`tableOf`) by the order of the body tables after HTML parsing
  and sanitizing, and draws its rows as CSV with the window's CSV
  previewer, Files' table.
  A proposed plan and a Question use the same action. In a Question
  `part` names the Markdown containing the table, such as `about` or
  the preview of a choice. A pointer to a Question is read through
  `agents.pointed` on the pointing entry.
- **A diagram and a Visual open larger the same two ways** (ADR 0193;
  #3636), their buttons above them, always shown (`LookButtons` of
  `@banda/ui`). A diagram, a reply's or one of any Pane's Markdown
  (`PaneLinks`, Files' markdown), asks `show.diagram@1` by its source, at
  most 50 000 characters, Mermaid's own bound; `agents.diagram.show`
  answers with the Pane `agents.diagram`, which draws it with the
  Thread's Mermaid in its strict mode and shows the SVG as a picture with
  Files' image previewer, to zoom and pan; one it cannot draw says why. A
  Visual's Quick Look is its own Pane, `agents.visual`, peeked through
  `agents.visual.show`, which zooms on its keys. Streamdown's fullscreen
  and the Visual's own Dialog are gone.
- **One function moves a turn** (`rules::next`, ADR 0018): given what the
  engine knows of a turn and what happened (queued, opened by the Agent,
  started, stopped, changed, taken back, steered, tried again, ended,
  cut short by a restart), it says the turn's next state, how it ended,
  whether the queue is held and what the outbox does next, or refuses, a
  late event too, such as a Harness ending a turn that ended. The rules
  the commands ask are questions to it. **One writer applies it**
  (`writer.rs`): the commands, the outbox's effects and the listener
  between turns make and move turns only through `writer::make` and
  `writer::apply`, which write the step in the caller's transaction. The
  I/O only runs effects and says what happened: `effects.rs` runs START,
  STOP and STEER on the Harness and `questions.rs` runs REPLY;
  `transcript.rs` writes what the Harness says, and `between.rs` turns
  what it says between turns into events. Both kinds of turn run through
  one `drive` (`drive.rs`). Memory holds a turn as a `TurnRun` from
  `Live::open`, and lets go of it and its Questions when the run is
  dropped, however its task ended. Whether a turn was asked to stop is its own state
  (`agents_turns.stopping`), which the rules read: a Harness that cancels
  a turn nobody stopped failed it, and the Agent's own turn ends stopped
  once a stop was asked, however its Harness ended it; `live.rs` keeps
  only whether the Harness was told. A restart is one event, `cut short`,
  given by the outbox to the turns its effects ran and by `opened` to
  every turn still running, which a module's `opened` sees before any
  effect runs. A Thread runs one turn at a time (a unique index on its running turn):
  what the Agent does by itself opens its turn once the turn that ran is
  written as ended, and a turn the outbox starts takes the Agent's own
  over. Nothing waits by reading again: what waits on memory (a turn's
  prompt going out, a Question's answer) is told by `Live` when that
  changes, and what waits for a turn to be written as ended follows the
  module's committed `turn.ended` facts about the Thread (the kernel's
  `ModuleProject::committed`). A turn keeps who opened it
  (`agents_turns.opener`): a Person's message, a retry, a message its turn
  could not take, the Agent by itself, or another Thread's Agent that
  asked or answered (`from_thread` names that Thread); "by itself" is read
  from it.
- **The window reads a Task in pages** (`agents.task`; `pages.rs`; P4-1,
  #3273). Asked with `latest`, it answers a page of the Task's last entries,
  from a turn's first and at most 1 MiB, with `earlier`, the entry the page
  before ends before; with `before` too, that page, its entries and edits:
  the Task's sub-agents and Crews came with the latest (#5307). Asked
  with neither, it answers the whole Task, as an older window, Copy as
  Markdown and the list's acts ask. With `joins`, by which the window says
  that it joins pages, the latest names every sub-agent but leaves out the
  brief and the report of one that ended in a turn before the page; the page
  with that turn brings them, and `withPage` joins them in. With
  `joins_turns` a page's turns are its own: those of its entries and
  messages, those whose sub-agent or Crew worked on after, and in the latest
  those that wait or run, the Task's first (which fork and rewind ask for)
  and last, the last that began, the last that ended and the first on each
  account; `withPage` puts the rest in by their IDs, which sort as they were
  made, and takes no page read before one of them changed (`missed`). A window from before
  says nothing of either and gets them all with the latest. The window
  reads its latest 200 entries, the page before as the Thread's top comes
  into view, every page as it finds, and an engine from before pages whole.
  Each page goes into the view followed (`useLive`'s `change`), so every
  event reaches it; a rewind to before what it holds reads a paged Thread
  again. Read again, one
  whose Person had read pages before goes back to the first entry it held,
  at most a page further than that; another reads its latest page alone. The
  1 MiB is the entries' alone: the edits of its sub-agents come on top, and
  the latest page's turns and sub-agents. A message that waits for its turn
  has no place among the entries yet (`store::starts_last`): the latest page
  ends with all that wait, and no page ends before one. A page carries an
  ended tool's output and texts over 32 KiB by their head, and says `more`;
  asked with `entry`, `agents.task` answers that entry whole and no list,
  which the window reads while the call shows (P4-1a-2). A running tool
  comes whole: what it prints next is added to its end.
- **An Agent reads a Task in few words** (`agents.entries`, its tool
  `read`; `entries.rs`; #331). `agents.task` answers the Task as the
  window draws it, and one long Task filled its reader's context. An
  Agent gets the latest page of its entries, 24 000 characters at most:
  a message with its text, a long one's start and end, and whose it is
  (its Person's, its own Agent's, another Task's Agent's); a call by its
  title, how it stands and how many characters it holds; a sub-agent and
  a Crew by their names and how they stand; no thought; and how the turns
  of those entries stand. `earlier` says more came before, and `before`
  reads it; `entry` reads one entry whole, its texts shortened to 40 000
  characters together. The handoff's own choice of entries for a Harness
  (`handoff.rs`) is another rule, by bytes and for one prompt.
  An Arc reads a Task of another Project it hears the same way, with
  `project` (ADR 0207, decision 1): `entries::across` asks that Project
  `agents.entries_for` with no receipt, on any of its Person's machines
  (`ModuleProject::ask`), and `entries::for_arc` answers there. Both
  Projects trusted, neither named out by the other's Person (#3518), the
  Arc hearing that Project as its row keeps it now (`starters::hears_project`,
  not the wakes' cache), no Task that carries an Arc's conversation, and
  an entry whole only for a message or a reply. It writes nothing there.
  Such a Task, an Arc's or one forked from it or beside it
  (`store/arc_talk.rs`), is not waited on, nor its Questions shown, to
  another Project's Agent either, nor the card of a fork or side chat of
  it, nor its title where another Task waits on it, and its news wakes
  only its own Project's Arcs. The Arc's own card stays there, to be sent
  to, and says only what finds it, no line of its Plan
  (`Cards::only_to_find`, #5083). An engine from before refuses
  `entries_for`, and the road says that machine's Banda is older.
  Its `search` with `project` goes the same road (#4898): `search::across`
  asks `agents.search_for`, which `search::for_arc` answers by the same
  rule (`entries::may_read`), with no hit in an Arc's Task.
- **Agents talk by writing to each other's Threads** (ADR 0019, decision
  4). One module is the door, `talk.rs`: an Agent's tell and its ask of
  another Project's Task (`talk::write`), its wait (`talk::wait`) and the
  answer that goes back as a turn ends (`talk::answer_back`). A `tell`
  with `quiet` opens no turn (#3447): `talk::noted` posts one line, of
  299 characters at most and with no break in it, as a notice the other
  Agent reads before its next message (`notices::post`). The line names
  its sender by title and ID, and by its Project's name from another
  Project. It counts toward no bound of turns; its own is a hundred
  lines no message took yet. To another Project the same `Asked`
  carries `quiet` through the same door, and an older Banda there opens
  a turn as before. Whether the
  other Task is of this Project or of another is a branch in it, and
  `send` is told how another Task's Agent writes by one value,
  `talk::By`, which says whether it may (`By::may_write`), for a Task of
  another Project by the chain it brought. Only `talk.rs` sends over the
  road between Projects, starts a wait on a Task and asks the rules of
  who may write: the engine's architecture test holds those calls. The
  Agent of Thread A calls `send` (the `agents.send` tool,
  with only `task` or `harness`, and `text`); B gets a message by A's Agent and a
  turn opened as asked, which waits in B's queue as a Person's would, but
  never lets a held queue go on nor joins the turn that runs. Into a held
  queue it waits, with no start of its own until that queue is let go
  (#5448). `send` and `tell` answer `paused` with the words for it, so
  the Agent that wrote knows its message waits for that Task's Person.
  The Harness
  reads a first line naming A's title and ID and that it is not its
  Person's word; the Thread keeps the plain text. When that turn ends,
  however it ends (the writer, in the same transaction), its last reply,
  or how it ended and why, goes back into A as a message by B's Agent, in
  a turn opened as answered, which answers nothing back; a Person's retry
  of an asked turn still answers. An Agent writes only from its own
  Thread. Three rules, in `rules::to_thread::may_write`: no circle (an
  Agent cannot write to its own Thread, nor to one up the chain of asked
  turns still going that waits for its answer), not over a Person's
  Question (a Thread with an open Question), and only its own Project (the
  kernel's wall), but by the road below. A message's author is
  the other Thread's Agent, which the Thread list names (`agent`); an
  answer says so (`answers`). The Thread Pane shows that Thread's Harness
  and title over the message, in the queue too ("Asked by …" or
  "Answered by …"), and a click opens it beside; the message itself is a
  bubble on the left, as the Person's is on the right and this Thread's
  own Agent writes with none. A Task of another
  Project is in no list of this one, so the message itself says whose it
  is (`from`: its Project and Task, and their name and title as they
  were): the Pane says "Asked by … in <Project>" and opens it there, and
  `read` gives an Agent the same. One of another machine says that
  machine too, as its asker or answerer named it (`from.machine`): "in
  <Project> on <machine>", and opens there, where the window reaches that
  machine (`Act.names`, #4904).
- **What was sent, in the sender's Task** (ADR 0166, decision 11,
  `sent.rs`): an Agent's `send` or `tell` to another Task puts Banda's
  entry (`Body::Sent`) in its own turn: to whom (`SentTo`: the Task's
  title, and its Project and machine as that Project names them), what,
  and how it stands (`SentState`). Banda moves it on in place, never
  back, by the fact `message.sent` given again: waits for the machine,
  held, delivered, then answered, refused or not delivered, with why
  in Banda's words (`why`). The entry is written before the message
  goes, so an answer however soon finds it. Its ID goes
  with the message: for a Task of this Project the asked turn keeps it
  (`agents_sent`); to another Project it travels in `Asker.sent`, so
  the answer (`Answered.answerer.sent`), Banda's word of a refusal or a
  let-in (`Noticed.stands`) and the outbox's delivery name it, and the
  Project that takes it says the Task's name in `Sent.to`: its title
  only once it is let in, so a Project not trusted learns no more than
  the ID its Agent was given. One sent
  while no turn ran shows nowhere. Whose it is, theirs whose turn sent it
  or whom the Agent worked for, is kept as it goes (`agents_asked`,
  `sent/whose.rs`), so its answer and Banda's word of it are theirs
  whoever's turn ran since. Of one sent before that was kept, in a Task
  several Persons worked in, they open no turn: the Agent reads them before
  its next message.
  The Thread Pane draws it as a card where the call was, and leaves out the `send` and `tell` calls of its
  turn that went well; Banda's words to the Agent stay.
- **To a Task of another Project** (ADR 0166, `elsewhere.rs`): `send`
  with `project` beside `task`, words only, into a Task there is; an Arc
  starts one there with `harness` in place of `task` (#4670,
  `talk::start_in`): its ID is made here and goes with the first
  message in one `asked` (`Asked.start`), so there the Task is written
  with it or not at all, its row the Person's that `Call::own` names, the
  Arc's Task its parent; that Project's door, trust and Harness are asked
  there, and a machine away or an older Banda, which finds no such Task,
  starts none and queues nothing. The
  engine carries it there at once (`ModuleProject::deliver` to
  `agents.asked`), so a refusal is the Agent's answer. A Project on
  another machine of the Person's network is reached the same: the
  kernel brings the message there by the machine's road (ADR 0164,
  decision 6), and that Project takes the sending machine's word that
  the sender's Project is trusted. A machine away does not refuse it:
  the message waits in the outbox (`ask-elsewhere`, replayed after a
  restart) for ten minutes at most, `send` answers `paused`, and the
  Agent is told in its Task, as Banda's word, once it was delivered or
  could not be. A Task that moved meanwhile, to another Project or
  machine, gets that word where it went (`sent::after_it`, #3461),
  tried for a day (`elsewhere::CARRIED_WITHIN`), as no one hears of one given up:
  its card moves, and its Agent hears of one refused or not delivered (a
  Banda from before #3960 says not delivered for both), unless
  the Banda there is from before (it does not know the reason). An answer
  follows its Task too, to any machine: the Project its Task left
  queues it on (`answer-on`, keyed as the answer), named for the
  machine that gave it, eight times at most (#3960). A machine whose
  Banda is older than the message holds
  it (ADR 0183, decision 5): `paused` says which Banda to update and
  that it goes then, so the Agent does not send it twice; it waits,
  with no deadline, until that machine says another version, and is
  not delivered once that machine leaves the network. The sent card
  stands as Waits meanwhile (#3028). While one waits so, the next
  message of that Task to the same Task takes no road of its own: it
  goes behind it, under the same outbox key, `ask:<from>:<Project>:<to>`
  (`queued.rs`, which holds the queued message whole: `keep`, `carry`,
  `settle`), `paused` says it goes after the earlier one, and the
  outbox carries them in the order they were written (#3048). Which
  wait is `agents_queued`, a row by the message's command with its
  outbox key, written as one is queued and cleared as it is carried or
  comes to nothing, with what was queued under its key before it, by
  `queued.rs` alone: one on
  the road, or whose card stayed Waits with nothing queued, holds
  nothing back, nor does a message to another Task or another Task's.
  A message held for an older Banda holds back no other effect of its
  key (ADR 0183, decision 5), so the one behind it asks to wait as it
  does: `carry` answers `Outcome::Behind` at its first try while an
  earlier row of its key is in `agents_queued`, and carries nothing.
  It wakes with the held one and goes after it, and is not delivered
  with it once that machine leaves the network. In a Project restored or
  moved from its file, one that was queued as the file was made is not
  delivered there: the kernel settles it as abandoned once, as the
  Project lands (#3555), and its Agent is told it was not sent from
  here and to send it again if it still matters: whether the Project it
  came from sent it is not known there (#3653). Two limits: the order
  is of messages sent one after another, as two sent at once take the
  road together; and a message goes by itself where the engine
  restarted in the moment it asked, or the held one woke in that moment
  and was held again, as each counts a try.
  One
  from a Project its Person has not trusted is
  held (decision 3): the Task asks its Person, as an App asks
  (`asks::write`, the Question's `app` is `agents`), in its turn that
  runs or its latest, with who wrote and the start of what, and the
  machine it came from when that is another (`Asker.machine`, the name
  the sending machine gave, kept only of a message brought from one); the message
  is kept in `agents_held` by that Question, and `send` answers `held`.
  The Question says why it is held (`held::asks`, #3098): a Project not
  trusted; the Person's own word of that Project, trusted or not ("You
  set this Project's messages to wait for you."); or an engine that
  does not say whether its Project is trusted.
  The counts say it of the Task (`CountedThread.held_message`), so the
  menu bar's row and a push say Held, as its card does.
  Their answer (`agents.answer`, `held::decided`; the hold is `held.rs`) lets it into the
  queue by the rules as they stand then, or refuses it, and the sender's
  Agent is told a refusal from the outbox (`said-elsewhere` to
  `agents.said`, or taken where it is once the Task that held it moved
  to the sender's Project, `sent::take_said`), as Banda's word in its
  Task. No word of the Project that refused goes with it (#3035): `said` carries how the entry
  stands and a closed `reason` (`sent::Reason`: by its Person, no answer
  in a day, its Task went on, let in and not taken, not delivered, perhaps not), and the sender's
  Project words the line itself, by that Task's ID (`sent::line`), and
  the entry's `why`: one not delivered whose entry says Refused, it
  says refused, and why stays on the entry (#3960). For an engine from before, which tells what `says`
  holds, the line is written there too as it is carried, and no engine
  since reads it (`Noticed.says`); from one, which sends words and no
  reason, the Agent reads only that it came to nothing and that Banda
  there is older, and the entry keeps its `why`, cut short. A Task deleted refuses
  what it held, and so does one whose Person took back the entries its
  Question was among. A Task that moves takes what it holds along, its
  answers taken once too (`agents_held` and `agents_answers` are in
  `store::THREAD_TABLES`), and its Person decides it where it is. Who
  asked its turns goes along so too (`agents_askers`): one tried again
  there answers them, and one who is of that Project is answered as by
  any Task of it (`elsewhere/answers.rs`). A machine whose engine keeps
  a Task another way refuses the move, so nothing held is dropped; come
  from another machine, each other Task its rows name (the sender of a
  word held, who asked a turn, what it sent and who wrote to it) names
  its machine as this one says it (`ThreadRows::seen_from`, #3960). A fork's copy of the Question lets
  nothing in: what it asks for is held in the Task it came from. A Task
  holds three messages at most,
  one of each Task that writes, and one that has had no turn yet holds
  none: those are refused at once. A held message's Question is not its
  Agent's (`store::asks`), so it stops no other message. The Project
  says what it does with such messages (`agents_inbound`, read by
  `agents.inbound`, set by `agents.set_inbound`, which only who manages
  the Project calls): `hold`, as when nothing is set, `accept` or
  `refuse`, for every Project not trusted, or for one, whose word goes
  first and holds once that Project is trusted too. A `send` to a
  Project this one refuses by name is refused as it is sent
  (`elsewhere::write_to`): its answer could not come back, so the Task
  there is not put to work; a `tell` goes. Only the word by name is
  read there: whether a Project is trusted, its own engine says with
  the answer, and one that waited for a machine away is not asked of
  again as it goes. A Project's page in
  Settings shows and sets both (`pane/src/settings/Inbound.tsx`, in the
  Window's `project.settings` Slot). The Question's
  third answer, "Let it in, and always from …", sets `accept` for the
  sender's Project, and trusts nothing. A message held for a day with
  no answer is let go (`held::let_go`, by the clock that wakes a
  put-off Task, `time_comes.rs`): its Question closes, and its sender is
  told, but for one whose Project this one accepts by then, which goes
  in. The asked turn
  keeps its asker in `agents_askers`: the asking Task, its Project's
  name, and the chain of Tasks that wait for it here and in other
  Projects, so no circle closes across Projects either. The Harness reads
  the other Project's name and ID. As the turn ends, its answer goes from
  the outbox (`answer-elsewhere`, replayed after a restart, arriving
  once by its receipt) to `agents.answered` there. It waits a day for a
  machine away (`elsewhere::CARRIED_WITHIN`, #4860), and is keyed by the
  Project it goes to as well as the Task, so one for a machine the Task
  left holds back none for it where it is now. The answer meets the
  rule a message meets, at the same door (`elsewhere::come_in`, decision
  3 as amended 2026-12-11), and one function judges what crosses, for a
  message, an answer, a wait's news and a watch (`elsewhere::door`: in,
  held, or refused; #3035). The answering engine says whether its
  Project is trusted (`Answered.trusted`; one from before says nothing,
  and is held unless a rule lets it in), and an answer from a Project
  not trusted is held by the same Question, "Let in the answer of …",
  counted with the messages held. Where the engine said nothing, the
  Question says that, and what to update (ADR 0183, decision 3): "Banda
  on arc is older and does not say whether its Project is trusted:
  update it.", the title cut first so it fits a title, never the
  machine (`held::asks`). It is held so also where the Person refuses
  every Project not trusted, as its Project is not known to be one
  (#3097); what they said of that Project by name stands. Let in, it
  opens its turn as an answer; refused, by the Person, the rule, the day
  or the count, the asking Task's Agent is told once, as Banda's word,
  which names that Task by its ID and not by its title, its Project's
  word; its entry says Refused, and the answering Task hears nothing. One held for a Task that is deleted, or
  whose Question its Person took back, is let go of with no word. An
  answer is taken once by the turn it answers (`agents_answers`,
  `store::keep_answer`), held or refused too, so one carried twice asks
  once. An Agent finds the
  Task with `tasks(scope: person)`: the other Projects' Tasks as short
  cards (title, Project, Harness, where it stands as the bar counts it (`stands`), the Plan's
  line), the latest 50 and every pinned one, those archived left out
  (#3279; `waits` keeps its own cut): each Project makes its
  own (`agents.cards`), read there at once, those of the Person's other
  machines too (`read_everywhere`), whose cards say their machine
  (`TaskCard.machine`); a machine away, or a Project slow to answer,
  gives none, and `away` names such a machine. With `waits`, only the
  Tasks that wait for their Person (`Stand::Turn`, as the bar counts
  them), all of them, not the latest 50: what Arc answers "what waits
  for me?" with (#3071, `cards.rs`). Each Project says it sorted them
  out (`WaitingCards`); a machine whose Banda is older sends its latest
  50, which are sorted here, and `partly` names it, since one that
  waits there may be missing. An Agent of a Project its
  Person has not trusted gets no cards, as it is told of no turn of
  theirs, and `withheld` says so, so none reads as "nothing waits": it
  writes to a Task whose ID its Person gave it. An Agent whose Task's
  beginner Banda does not know gets this machine's cards alone, and
  `withheld` says that too. Another machine judges the Persons a Task
  is for by its own members (ADR 0166, decision 6, amended 2026-12-22):
  one where any of them is no member gives no card. Between two Projects
  where either Person holds or refuses the other's words by name
  (`elsewhere::named_out`, #3518), no card goes, whoever asks: the one
  asked refuses (`elsewhere::reads_cards`), and so gave nothing, and
  with `waits` `partly` names its machine; the one asking lets none in,
  as its Person's word and no gap. The Person reads that Project in
  it. Asked for the latest, a Project with no Task but archived ones
  says its ID and name in place of no card (`CardsOf::named`,
  `WaitingCards.empty`, a field a window of before reads past), No
  Project not, so it is found too, in `empty` by name, the first 50
  (#4670): by the same road and rules as its cards.
  A machine whose Banda is older answers its bare list, and names none
  of its Projects empty. With `short`,
  `tasks` says this Project's Tasks as the same cards, in `cards`, and
  none whole; with `limit`, at most so many in each list and every
  pinned one, read no further than those. A card says where its Task's
  work stands with no report from it (#3447): its Plan's `now`, `next`
  and what it `needs` of its Person (`plans.rs`, the Plan's one reader),
  what it waits on (`waits_on`), a line each with how long and, in its
  App's words, how that stands ("#595, 4 h: every check passed", #5776;
  the App's fact `{ stands }`, kept on the wait's row), `quiet` once Banda opens
  it no turn more for news (`LatestTurn::quiet`, read with `into_wait`
  by `waits::of_latest`), and `parent`, the Task whose Agent
  started it. `tasks` answers for few: `task` with `short` is that
  Task's card, wherever it is with `scope: person`, and `started` the
  cards of the Tasks the asking Agent's Task started. Each Project
  keeps only those before the latest are cut and says so (`chosen`
  beside `waits` in `WaitingCards`), none archived;
  an older Banda's latest 50 are sorted here, and `partly` names its
  machine.
- **`tell`: a message with no reply asked** (ADR 0166, decision 5), to a
  Task of this Project or of another, by the same roads as `send`. Its
  turn's opener is `tell`: nothing goes back as it ends, the Task that
  told waits for nothing and is in no chain, so the circle rule does not
  apply, and it joins the queue of a Task with an open Question; only
  its own Task is refused. Banda bounds it (ADR 0166, decision 7): after
  a hundred turns in a row that tells opened, with nothing else between
  (`rules::to_thread::IN_A_ROW`), the next tell is refused. A fuse
  against two Tasks that tell each other with no end, not a limit on a
  Task's work: any other turn starts the count anew, the Person's word,
  an ask, Banda's news. The message's
  body says `tells`, and the Pane shows "Told by …" over it.
- **`wait`: an Agent waits for another Task's turn to end** (ADR 0166,
  decision 5), on the road a Task waits on a pull request by (ADR 0159,
  `waits.rs`): the wait is kept in `agents_waits` under the source
  `agents`, by that Task's ID, and said as `wait.set`. As a turn of that
  Task ends, the writer tells each Task that waits (`waits::turn_ended`):
  Banda's line with how it ended and its last reply, a turn of its own,
  and `wait.ended`, once. A message taken back or stopped before its
  turn began ends no turn; the Task that asked for the turn gets its
  answer by itself, and only its wait ends. One deleted or moved tells
  its waiters so, in Banda's line and a turn, and lets them go, each
  said by `wait.ended` (`waits::tasks_gone`): such a wait does not move
  with a Task, and the line names the Project it moved to. A waiter its
  Person archived only waits no longer. With `project`, the Agent waits
  on a Task in another Project on this machine or another. The waiting
  Project keeps the wait and gives each new request a number before
  sending it (`waits::remote`, `agents_remote_waits`, ADR 0212). A
  request whose answer was never kept, as its caller went away or the
  engine restarted, is sent again under its number from the outbox
  (`waits::finish`, #4952), with when it was asked, and for another
  machine, whose clock is its own, how long ago (#5389): where the
  other Project had not taken it and a turn ended since, that turn is
  its news, but for the last one it was told of (`agents_watchers.told`).
  Refused then, the wait ends and its Agent reads why. Restored under its
  own ID, a Project asks each of these anew, under its new series; its
  copy asks none.
  `elsewhere/watches.rs` carries the request and news between Projects.
  The watched Project refuses a request from a Project its Person does
  not trust or whose messages they hold or refuse by name (`door`,
  #3035). It checks again as the news leaves. A Project named since
  hears only that the watch ended. A Task that carries an Arc's
  conversation refuses new watches from other Projects (#3418).
  Banda checks this both when it queues a reply and on each attempt
  to send it. Withholding the reply leaves its watch number intact.
  The watched Project echoes the number and keeps the highest for the
  pair even after sending the news (`agents.watched`, `agents_watchers`).
  The first numbered request and a restore under the same Project ID
  each start a new series. A watched Task remembers the series it has
  seen from each Project until it leaves (`agents_watch_series`). A wait
  kept in a backup still takes the reply to its original request.
  When the watched Task moves into the waiting Project, news of the move
  ends its remote wait even if a local turn finished first. An explicit
  local wait has already dropped the remote request.
  Only a matching refusal or end closes the wait and clears its numbers.
  While the Task still waits, its Agent hears an earlier reply once,
  without the current goal or any change to the deadline. When an Arc
  also follows an answer (#4673), one message carries both `follows` and
  `watch`. The Arc hears it once. An older engine that returns no number
  still matches by Task alone.
  When a turn ends or the Task leaves, the watched Project's outbox
  carries the news to `agents.ended` here. It retries `ended-elsewhere`
  for up to a day, including after a restart. If the Person no longer
  trusts the waiting Project, only the wait ends. The news says what
  that Task replied, so it meets the same rule (`Ended.trusted`, `door`): from
  a Project this one does not accept, Banda says only that the watch
  ended, and asks no one. One whose engine said nothing of its trust
  reads as not trusted, and where it would be held, or refused with
  every Project not trusted, Banda says that Task's machine has an
  older Banda to update, not what the Person said: the engine has no
  name for that machine. A watched Project removed tells no one
  (#2374). Each word a method carried from another Project takes is
  listed with its door, by a check that fails on a new one
  (`agents-carried-words`, `tests/architecture.rs`).
- **`wait` on a time: an Agent's turn at a moment** (#3300), on the same
  road (`waits.rs`, `times.rs`): `at` a moment (`09:00`, the next one;
  `2026-12-14 09:00`; or RFC 3339 with its zone), `after` a while, and
  `every` so long again. A time with no zone is the machine's local one,
  a moment is up to a year away, and a period of whole days steps on the
  local calendar. The wait is kept in `agents_waits` under the source
  `agents.time`, which no module can be called, by its words (`at
  09:00`, `every 1d at 09:00`), so the same words asked again keep one
  wait, from its new moment; it is labelled by its moment or its words,
  with its next moment as `until` and its period as `lasts`. As the
  moment comes, the clock that ends a wait a day overdue tells it
  instead (`waits::overdue`, `came`): Banda's line and a turn of the
  Agent's. One that comes once ends; one that comes again moves to its
  first moment after now, so the moments missed while the machine slept
  open one turn, and its line says how late; one whose moment comes
  while a turn Banda opened still waits only moves on. `every` has no
  floor of Banda's (a period of 0 is refused), and the fuse of a
  hundred turns in a row within a day (`IN_A_ROW`) holds. `off` ends the
  Task's times. The turn a time opens keeps its label as news, as an App's does
  (`agents_turns.news`), so an Arc it wakes says which time, and the
  time's words (`agents_turns.times`, #4153), so its Person's Stop of
  that turn ends that time and no other of its label
  (`waits::stopped`): not the Stop of their own turn, nor of one other
  news opened. In Archive one that comes once ends with no
  turn, and a deleted Task's waits go with it. `later` puts a Task off
  its Person's list and starts no turn; `wait` with a time starts one.
- **Stop waiting** (#3323): its Person ends every wait of a Task at once,
  of a fact and of a time (`agents.stop_waiting`, `waits::stop_waiting`,
  right Manage, so an Agent of a trusted Project does as they do), or one
  alone, named by its `source` and `subject` (#5626). Banda's
  line tells its Agent, with no turn, and the card leaves Waits on; a Task
  that waits on nothing, or not on the one named, is refused in words.
  A wait says in the list what its row keeps of its moments
  (`WaitsOn::timed`), each optional: `next` and `every` of a time and of a
  call, and of a call its `app`, when it answered last (`looked`), when
  that was last another thing (`changed`) and since when it gives no
  answer (`silent_since`); never what it answered. A look that changes
  nothing writes its row alone, so these are as fresh as the list's last
  read, and no fact is written to keep them so. The window has one item
  action, "Stop waiting", whose row shows only while the Task waits: the
  Task's menu, the card's menu after Later…, the Pane menu and Banda's.
- **A turn says what a Person may do with it** (`can`, ADR 0014): stop
  it, try it again, change, take back or send its message now, or send a
  message into it. `rules::can` asks `next` what it accepts, and the
  window shows only what it allows.
- **Recovery after a restart.** Banda closes the open Questions and says
  in the Task that it went on. Cut again before sustained work, it ends
  interrupted,
  "A restart cut this turn twice in a row.", with Try again, and the
  queue is held. A message sent into a turn that never got it waits for
  a turn of its own.
- Its methods and their rights are the `methods!` table in
  `apps/agents/engine/src/lib.rs`, and its facts in `model/fact.rs`.
  `lib.rs` keeps the table and the dispatch; each command lives in its
  owner's module (P5-3, #4595).

## Harnesses

Threads, turns, tool calls and Questions are Banda's model. The agents
module reaches a Harness through an adapter:

- **ACP** is the first and default adapter. It covers any agent in the ACP
  Registry.
- **Claude Code and Codex go through ACP too**, through their official
  adapters (ADR 0003). A native adapter is added only where ACP blocks
  something users need; a native Codex adapter comes later, for its rate
  limits.
- **The ACP adapter** is the agents module's `acp.rs` (a Harness's
  sessions, on a process `banda-harnesses` starts, agrees on ACP with
  and asks who is signed in) with a file per concept under `acp/`:
  opening a session, a session, what the Harness says, its options and
  modes, failures, and what it asks. A turn holds a `Session`, its process and session as
  one handle (`prompt`, `steer`, `cancel`, `settle`, `running`); what
  listens between turns holds it weakly, so a process let go stops.
  `acp/routes.rs` alone says where what a session says goes: to the turn
  whose prompt it answers, or to whoever hears it between turns. A
  turn's route ends as its prompt's answer is dispatched, before any
  later frame of that connection is routed, and what listens between
  turns starts before the prompt goes, so what the Harness says right
  after its answer is between turns. A sub-agent is mapped only as a
  session someone hears announces it, to the Thread's session it is of,
  its root: what its child session says, and what it asks, go to the
  root's lanes channel, and its start also goes in place on the root's
  route, or on its parent lane's for a nested one. A load's replay, or an
  aside's session, maps none. A child stays mapped after it ends, as late
  frames and a resumed child still come on it, until its root's session
  closes.
- **Capabilities.** The engine declares what the window can show (notices,
  options that are on or off, forms, and a command's output as it comes),
  and the adapter reads what the
  Harness declares (sessions that resume or load, their options, and
  steering, which each message sent into a turn opts into). The
  rest of the engine reads those capabilities and never the Harness's
  name. A failure's class comes from ACP's error codes
  and the data the adapters attach to an error.
- **The accounts are drawn by the harnesses module** (P5-4, #4702):
  Settings → Agents' cards, a sign-in on a turn or in the composer, and
  "Connect an Agent". The agents Pane draws its places for them, the
  slots `settings.accounts`, `task.signin`, `task.signin_elsewhere` and
  `task.connect`, each read in one file, and hands them what is its own:
  how much each account is used (`pane/src/settings/uses.ts`, from
  `agents.accounts`), and the `agents.retry` of the turn that needed a
  sign-in. It fills the account page's `account.starts` with what a new
  Task on it starts with (`pane/src/settings/StartsWith.tsx`). Of the
  module's methods it calls only those its architecture test lists.
- **Modes.** Each mode becomes the Harness's own where it has Claude
  Code's or Codex's modes, told by their two strictest values when the
  session opens; never freer than the one chosen when the Harness lacks
  it; the Harness then decides when to ask. Plan is Claude Code's
  plan mode and Codex's collaboration mode. Any other Harness's modes are
  options like the rest. The table is in `acp/options.rs`.

## Links in a Thread

An HTTP(S) Markdown link opens in Banda through `browser.open`, in the
source Thread's Project (ADR 0051). Ctrl+click uses the existing desktop
route to the system browser. The Thread supplies the opener to the UI's
Markdown renderer; it names no browser module. A Thread in its own window
relays the action through the existing window bridge. Named links show
their destination's host; bare URLs are ellipsized visually, keeping the
full text and `href` for copying. Local-file links are a separate contract.

## Media in a Thread

Markdown in a Thread shows local images, video and audio (ADR 0037,
step 6). The agents Pane supplies the markdown renderer a resolver for
the folder its Task works in, its Copy's or its Project's. It asks its
session, the engine of the machine that has the Project, for a token for
that path there (`bytes.issue`, `media`), which the
engine gives only for a picture, a video or a sound: a reply's paths are
an Agent's to write. The URL is made as every byte URL is (`fileMint`),
so an arc Thread's pictures are arc's (ADR 0106, step 4c). Nothing plays
automatically. Images open larger on a
click; a missing or unsupported file stays a link.

Mermaid code fences render as SVG through `@streamdown/mermaid`, with
copy, zoom and fullscreen controls and the look's light or dark scheme.
The plugin keeps Mermaid's strict security mode. KaTeX renders inline
`$…$` and block `$$…$$` math through `@streamdown/math`; its CSS and fonts
ship with the app. Both plugins use Streamdown's streaming parser and
error handling, alongside the existing code and media renderers.
Two `$` of shell text or of prices, as `$HOME and $PATH`,
are no formula (`@banda/ui`'s `lib/markdown-dollars.ts`). Another Task's
message keeps its lines, as the Person's does; a reply's fold.

Tool results keep their images as `ToolContent::Image` metadata. The ACP
adapter passes image payloads only to the transcript, which validates
and writes their bytes through the existing image store before committing
the item and its fact. For Codex ACP, which sends MCP images in
`rawOutput.result.content`, the adapter reads that known image envelope
when standard display content is absent. Invalid images become text beside the other
result parts. The tool line fetches images through the Thread's shared
image reader only when expanded and opens the same preview as message
images. Sweeps retain images still referenced by a fork after a rewind.

The bytes behind those URLs are in
[`platform/bytes/README.md`](../../platform/bytes/README.md).

## Checks

- **The engine's borders** (`engine/tests/architecture.rs`): only
  `acp.rs` and `acp/` name the ACP crate, and only `talk.rs` calls what
  an Agent's ask, tell and wait are made of. `store.rs`, `model.rs` and
  the files each is split into call no rule: what the list of Tasks reads
  is put together with the rules in `listing.rs`, above the store (P5-1,
  #2565). Only `arcs.rs` sets a Task's kind, through
  `store::set_kind`. A context keeps its own rows (P5-2, #3118): a
  Task's rows for a move are `moving/rows.rs`'s, and no file outside
  `moving` names them; the store's own are split by owner, a Task's own
  row, its Copies, what its session was told and the Tasks that left in
  `store/threads.rs`, the turns' in
  `store/turns.rs`, the latest that began apart, in `store/latest.rs`, the
  waits' in `store/waits.rs`, the Questions' in
  `store/questions.rs`, between Projects' (askers, answers, what comes
  in, watchers) in `store/elsewhere.rs`, a
  Person's own marks, read by Task or Person, in `store/views.rs` (the
  list's queries join them through its `marks_at`), what a fork copies
  in `store/forks.rs` (ADR 0027) and the rows of sub-agents and Crews in
  `store/lanes.rs` (ADR 0103); no file of `store/` calls the
  search index. A turn's row is the store's: no file outside it puts
  `agents_turns` in its SQL, but the few `agents-turns-sql` counts, a
  list that falls. A turn's state is named by its variants only in the
  turn core, the files `agents-turn-state-files` lists (#3189): any other
  asks it (`TurnState::done`, `queued`…) or the store. And the module's
  contexts (a Task's turns, the adapter, Questions, sub-agents and Crews,
  Visuals, moving, going back in a Task, between Projects, the Plan, Arcs,
  standing, waits, Later and marks, the live view, search, issues) reach each other only as the list
  `agents-context-edges` says, which only falls. Each word a method
  carried from another Project takes (`FROM_PROJECTS`), a string of no
  closed set in its schema, is in the list `agents-carried-words` with
  the door it goes through, which only falls too (#3035): a new one
  fails by its name. It reads what a method takes, not what it answers.
- **The tests through the kernel's interface** (`engine/tests/agents/`)
  are one binary with a file for each subject: `waits.rs`,
  `side_chats.rs`, `moves.rs`. A new test goes in its subject's file.
  What more than one subject uses is in `main.rs` (`World`), `road.rs`
  (two machines), `lanes.rs` or `clis.rs`; what one uses stays with it.
  No file passes 3,000 lines (#2924).
- **Adapter tests** run the real engine. Only the Harness's transport is
  replayed: the fake agent plays a recorded conversation
  (`FAKE_AGENT_REPLAY`).
  - A test has a Harness entry `record` what it and Banda say to each
    other, one ACP frame per line. A Harness list cannot ask for it: a
    recording holds everything said, a secret typed into a form too.
  - Each frame the engine sends takes the next recorded one of its
    method, or the answer with its ID, and must say the same, `initialize`
    aside. The Harness's frames after it follow. A frame that differs
    fails the replay, so a wrong answer to a Question fails its test.
  - Real Claude Code and Codex conversations live in
    `apps/agents/engine/tests/recordings/`. An ignored test records
    them again, a paid run on the Person's own sign-in, when an adapter
    changes.
  - A recording leaves out who is signed in, the Person's home folder,
    and the skills, plugins and agents a Harness lists as its own.
  - T3 Code's Claude and Codex fixtures record other protocols (Claude's
    SDK messages, Codex's app server), so they do not replay here.
