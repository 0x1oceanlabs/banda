# The agents module's Panes

The Thread Pane, the sub-agent Pane, the Visual Pane, the Threads' list
for the sidebar, and the module's settings. How the Thread is built is ADR 0091; how it looks
is ADR 0058.

`thread/chat-layout.ts` keeps the column of the log, composer and end
button together. `Meta` in `entries/parts/Messages.tsx` draws both writers'
reactions and controls. A reply gets its controls when the Agent finishes
writing it. A long request keeps its toggle available even at rest.

`thread/MessageDock.tsx` puts Reopen where the message box was while a
Task is closed for everyone (#3425). The Task's own row gives the closer
and time. Its reader's `can.reopen` alone offers the button. The main
chat and its side chats follow that same row when another Person closes
or reopens the Task. Drafts and queued messages stay put. Try again and
Continue return when the Task reopens. Work still running in a side
chat keeps its Stop button while the Task is closed. When the row says
the Task is open, `withCan` in `thread/turns.ts` also restores Edit from
here, even if the chat was read while closed. The `thread.can` fact
leaves rewind out.
`list/sent.ts` sends the reader's archive with `mine`, Close with `close`,
and Reopen with neither. An ordinary Unarchive uses `only_plain` when
the host includes `can.close`, even when false. An older host offers
neither Close nor Reopen and keeps its original Unarchive. Only a
command that changed the archive lets Undo restore a card or its pin.
Another window or a new message can already have brought it back.

An Arc's header and the first line of its latest run share one look
with its sidebar Mark (#5230). The arch keeps its eyes while idle.
Earlier replies and drafts use the same still face without an animator.

## Where things live

| Folder | What |
|---|---|
| `ThreadPane.tsx` | The Thread as a Pane: its kind, and what it gives the Thread. |
| `thread/` | The Thread: `Thread.tsx` (transcript, dock and message box), `Transcript.tsx`, `context.tsx` (`useThreadAround`), its state (`state.ts`), its timeline (`timeline.ts`), the session, find, the queue, the details card (`Details.tsx`: beside the messages, in the place its frame gives it, the kit's `Aside`, or in a popover where it gives none; its one switch `useDetailsSwitch` keeps whether it shows, the Pane's arg `details`, wherever it stands, and asks that place in front; in the new window each part is the kit's `DetailsSection`, a head with its sum, drawn by `sections.tsx`: which are folded is kept for the device, and their order and the hidden ones are `[details]` in `agents.toml`, which `⋯`, a drag and Edit details write by one action, `arrange.ts`). Its sub-agents (ADR 0103): `subagents.ts` (what a row and a group say), `live-lane.ts` (an opened row's work, read and followed), `SubagentPane.tsx` (one opened beside its Thread, as a Pane in its Group: read only, drawn by `Transcript.tsx`), `beside.ts` (what that Pane's args name and its header, brief and status bar say), `shown-beside.ts` (which row the Thread lights while the Pane shows it), `ask-about.ts` (its status bar's Ask Claude about it, which the Thread's composer takes as a chip), `screens.ts` (where the Thread's Pane is alone, a sub-agent opens over it as a screen: the stack, back, and what Open reads), `SubagentScreen.tsx` (those screens, drawn with `SubagentPane.tsx`'s view); A Task's side chat (ADR 0209) is `SidePane.tsx`, the Task's Pane under a kind of its own, opened by the action `side.ts` names. A side tab follows its Task between Projects when the list reports that Thread’s departure, even though no row lists it. An open receipt from the old Project leaves the moved tab and its current Question alone. Side chat on the card names the waiting Question in that action, even during the first turn. `SideQuestion.tsx` keeps its title above the discussion. Its details fold at the first new turn. `topicOf` gives it the card’s public options and first paragraph. Go to question reveals the Task and uses the same jump as the line over its composer. When switching Questions, the Person can keep unsent words with the original Question or take them along. The phone owns its drafts, so a change of Question in a reused tab always asks there. Only creating a side chat writes a fact. A permission stays on its card and cannot take a draft. If two Questions open the same tab, only the last choice stands even when the calls return out of order. A draft needs a reply to a turn sent for this selection. Send names the turn in its receipt. For Send when back, `Outcome.tsx` follows only `message.posted` from the last read before queuing. It matches the command ID even if the tab was closed when the message went. A cancellation or a return ends that wait. Once the Task sees the Question close, later messages in the same tab leave out that reference. A pending draft stays in the side chat. `Outcome.tsx` asks the side chat for a draft by `agents.send.draft`. The request shows as a line with a pencil (`entries/message.tsx`), even after reopening. If the request was edited in the queue, the reply stays here. Otherwise the window passes only that turn’s reply to the same field of the live form (plain text or the Person’s own words on a choice), or to the main composer when opened without a Question. Before filling a field it checks the Task’s waiting Questions once with `agents.tasks { task }`, since another window may already have answered. The field grows to show the draft. Undo restores the previous text and pick until the form is edited. Only the Person submits. In a narrow card the focused side tab reveals the Task after delivery (`pane.pick`) and goes to that card. `side.ts` opens the same Thread from the window and from a phone. A phone uses its own box for `/side` and returns to the Task after an insertion. `facts.ts` is how a fact starts or changes an entry, which the Thread's state, a sub-agent's and what the Pane heard of each share. In an Arc's chat in the new window, `Reply.tsx` holds the message the next one answers: its line over the composer with ×, and the quote over a reply's words. The context's `react` sets a reaction (#4146). |
| `entries/` | One file per kind of entry, `index.tsx` the table that picks one, `kinds.ts` the timeline's rules for each kind (one call is apart: a picture the Agent took of the screen stays out of its turn's fold, `shows` in `thread/timeline.ts`; ADR 0155; `staysOut` there lists the others that stay out by what they hold), `types.ts` what a view is given. `parts/` holds what the views share: messages with their Reply and React buttons and their reactions' chips (`Reactions.tsx`), tool calls, cards, diffs, the proposed plan, a line of work folded (`WorkFold.tsx`), the line a sub-agent's row and their group open by (`RowTrigger.tsx`). `subagent.tsx` is a sub-agent's row, opened in place, and its Open beside, or Open where its Thread's Pane is alone; `messaged.tsx` what was written to a sub-agent after its brief, a row where it was sent and a bubble in its own Pane, drawn as its brief is (`parts/Brief.tsx`). |
| `lines/` | One file per kind of line the timeline adds, `index.tsx` the table and the lines' keys, `types.ts` what a view is given. `parts/` holds the changes card. `subagents.tsx` is the group of sub-agents one message started. |
| `composer/` | The message box: its one button and the words of its empty field (`SendButton.tsx`, `placeholder.ts`), its menus, attachments, drafts, history, slash commands and the model picker. Effort buttons wrap in the Harness's order when one row is too short. |
| `asking/` | Questions: the card, its form and its keys, docked on the composer, or in the new window in the chat (`InChat.tsx`, `in-view.ts`) with the line that counts them (`AskBar.tsx`); `useThreadAsks.tsx` is all of it as the Thread calls it. Once answered, a Question is its line, what was asked over what was decided, opened in place (`AnsweredLine.tsx`, read by `answeredOf` in `asking.ts`), and the timeline leaves out the Person's message that names it (`answeredOnce` in `thread/timeline.ts`, #3439). Which wait, and who asks, is `thread/asks.ts`. A Question on a page links it (`Decides` in `Questions.tsx`). |
| `table/` | `TablePane.tsx` reads a table from the entry by its position among the body tables, including HTML. Quick Look and the Pane use the same CSV. |
| `visual/` | `Frame.tsx` (a page apart from Banda, ADR 0062 d7), the Visual in its Thread, its preview, and its Pane. |
| `list/` | The Threads as the sidebar and the bar see them: rows, marks, seen. |
| `settings/` | The module's settings and a Thread's own. A Thread's mode menu draws the Agent's own modes where its engine sends them, each by its shield's icon (ADR 0200); "Starts with" in Settings keeps Banda's, which the defaults hold. |

The Visual's Frame waits for its own page to report its height. A 404
also fires `load` but sends no height, so the Frame asks for one fresh
link if the report is still missing after load. A second miss shows the
same message as a refused link. A successful page can recover again
at the next renewal.

On a Task card, `roomAfter` in `thread/Transcript.tsx` adjusts the gap
between two rows on the earlier row alone. The actions under a message
occupy their own height, including the larger buttons on a phone.

On return, `thread/ScrollPlace.tsx` keeps the start of the first unseen
reply in view as it grows. Scrolling or choosing the end releases that
hold (ADR 0094, #4924).

`thread/place.ts` holds the words selected or found in the chat when a
reader changes their size. After scrolling up it otherwise holds a
focused control or the text at the centre of the column. At the end,
the scroller keeps following the reply as it grows. A size that held its
words off the end counts as scrolled up until the scroller says so, so
a second size right after holds them too (#4567).

The transcript lets a row paint into the chat gutter so its rounded Plan
highlight cannot cut off a letter or a focus ring. Quote and the button
to the end paint their floating surface through the border. Quote follows
the moving end of the selection as the Pane resizes. It sits beside a
paragraph’s last words when there is room. With more words on that line
it sits just below, on the side where the drag ended. It can go above
to clear a backwards selection across lines or the bottom of the Pane.

On an open Task, Side chat shares Quote's pill. Both take the Markdown
of one reply. The pill hides while the selection menu is open.
Ask in side chat in that menu and the side chat
key (Ctrl+Shift+S, ⌘⇧S on Mac) use the same action. Without a selection
the key opens the tab. `thread/side.ts` hands the quote to
`thread/ask-about.ts` only when the chosen tab opens. Its editor takes
it once, as Quote does, with the caret below it. An existing draft stays
in the box. The phone's own box takes it through `writes` (#5336).

Opening Side chat from a Question holds Send until the chat knows its
Task (`thread/side.ts`). An early send key leaves the draft in the box.
`Composer` says it did not go and, once ready, shows the current send key
(#5402). It needs a fresh press. Editing the message or switching Questions
clears the hint. Nothing is queued on load.

A Question that fits in the chat takes the Pane's answer keys only
when the whole card is in view. For one taller than the chat its foot
and at least half the view suffice. Enter in an empty Message box with
none in sight shows the first. Answering takes a separate press.
Holding Enter to show a Question or Esc to close Quick Look cannot
answer the Question on a repeat.
While a turn runs beside a Question asked through Banda, Esc stops the
turn and the card leaves Esc off Skip.

The tables of a Question and of a proposed plan have the same controls
as a reply's. Each part of a Question has its own first table. The
buttons and the Pane use the same names for the parts (`table/parts.ts`),
independent of which choice is showing or was answered.

Under a reply, the name in Edited files opens the current file on the
Project's machine, in the Task's Copy when it has one. Changes opens
that file in the turn's Diff, even when the file has since gone.
Review opens the whole turn's Diff.

`image/look.tsx` gives a draft and a sent image the same Quick Look
button. The list in `composer/Attachments.tsx` marks its own group with
`data-quick-look-group` so stepping through a reply skips unsent pictures.

Each waiting message keeps its own unsaved edit in the Pane while
another is open. Its bubble shows what will go until Save succeeds.
Cancel drops its edit, as does leaving the queue. Up in the empty
Message box opens the last edit and takes the focus back on Enter or
Escape if it stayed in that field.

The Task card shows the first line of messages between Tasks. Open the
line to read the whole message in place, or the Task name to visit it
when available. The delivery state and any reason stay visible. Find
opens messages with matching text while searching, keeping manually
opened ones. A match in the destination alone leaves the message folded.
Find sits above the transcript so the first result stays in sight.
A phrase can cross inline formatting within a paragraph. The message
with the current match opens until the Person moves on or closes Find.
After the Find shortcut, Escape returns focus to the control it left.
In the Message box the editor restores the selection before the next key.

The Thread decides whether Escape stops the turn. The composer marks
its editor with `data-esc-stops` while a suggestion list leaves the key
free. The working line shows the hint on hover while that editor has focus.

On the phone, a new Task takes the frame's first message once its machine
has named the Account it starts on. If the Account changes while the
Task is open, Send waits for the updated choice too. The page keeps the
message for that Task alone, under the same time limit as while the Thread loads.
If the machine has no Account on, the message stays in the box with why.

While the machine chooses the Account of a draft, a model picked there has
its say (`src/thread/drafted.ts`): the draft may move to another Account
with room for it, and goes back as another model is picked. What was chosen
goes along to every Account of that Harness that offers it, and nothing else:
the rest, its mode too, is each Account's own. An Account without the picked
model comes after those with it. A message sent before the machine answered
waits for that answer. Where it moves the Task to another Account, the message
stays in the box with why, and goes with the next Send, once its Person saw
that one. Where the frame writes, as on the phone, it goes by the rule above:
Send waits for the choice, and then goes there.

## A new entry

When a Thread is to show something new:

1. Add its kind to the body in the engine's Rust (`Body`); the contract's
   TypeScript is generated from it. List it in `BODY_KINDS`
   (`sdk/contract/src/agents.ts`), as a window leaves out an entry of a
   kind it does not know (ADR 0103, decision 10), and decide in the
   engine's `handoff.rs` whether it goes to another Harness. Neither
   compiles without it.
2. Add `entries/<kind>.tsx`. Its view takes `EntryProps<"<kind>">`: the
   entry and what the Thread knows of it, as data. It draws from
   `@banda/ui`'s components with the look's values only (ADR 0058, ADR
   0080), and adds no radius, size or colour of its own.
3. Add its row to `VIEWS` in `entries/index.tsx`, and to `ENTRY_KINDS`
   in `entries/kinds.ts`: whether it is work, which folds into the work
   line, and whether it stays out of its turn's fold. Neither table
   compiles without it.
4. If it asks for something (to open a Pane, to answer), add the act to
   `ThreadActs` in `thread/context.tsx` once, named for what it asks, and
   give it in `thread/Thread.tsx`. A view calls it with
   `useThreadAround().acts`.

## A new line

A line is what the timeline adds between entries. Add its kind to `Line`
in `thread/timeline.ts` and where the timeline makes it, then
`lines/<kind>.tsx` taking `LineProps<"<kind>">`, and its row and key in
`lines/index.tsx`. Those do not compile without it. These do, and say
nothing of it until it is there:

- `turnOf` in `thread/timeline.ts`: the turn it belongs to, and
  `staysOut` when it stays out of its turn's fold;
- `workDetails` in `thread/timeline.ts` gives an open panel its lines
  or a single running command. `lines/folded.tsx` owns opening a line of
  work or a fold, and `room()` the space around each line inside it;
- `holds` in `thread/findIn.ts`: the words Find matches in it, and
  `folds`, the words it keeps folded under its own line, as a call's
  output, which open it.

## Borders

`architecture.test.ts` holds them: a Pane imports only the API,
`@banda/ui` and React; `entries/` and `lines/` import no Pane API, no
`ThreadPane` or `thread/Thread`, and read no `window.banda`.
