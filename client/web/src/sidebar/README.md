# The sidebar

A program in the page with a border of its own
([ADR 0143](../../../../docs/adr/0143-the-sidebar-is-one-list-of-tasks-and-panes-and-holds-search-and-plus.md),
decision 4): it draws the rows its sources give it, and on a gesture it
runs an action by its id. It names no App and decides nothing: a Task's
row is its App's, and where a Task stands is its machine's to say. What
it lists and how the Person arranges it is ADR 0098's, as ADR 0143 amends
it; `client/web/README.md` says what it shows.

## Its parts

| Folder       | What it holds                                                                                                                                                     |
| ------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `index.ts`   | The one door: what the rest of the page takes of it                                                                                                               |
| `sources.ts` | What its rows are made of, read from the Window's stores in this one place                                                                                        |
| `model/`     | Pure: the rows (`rows.ts`), their places (`inbox.ts`), what is drawn (`sidebarOf` in `drawn.ts`), the one order of what calls (`order.ts`), its keys and settings |
| `list/`      | The list at the Window's left: the sections, a row's pick, keys, menu and the View control                                                                        |
| `cards/`     | One row model (`model.ts`) and its card, for the list and the small inbox                                                                                         |
| `bar/`       | The counts on the Bar and the small inbox they open                                                                                                               |

## How a row gets drawn

1. `sources.ts` reads what every module lists (`Lists`), the Later clock,
   the other machines and the trust put off; and, for the list at the
   Window's left alone, the open Panes of this device's arrangement
   (`useOpenPanes`).
2. `sidebarOf` (`model/drawn.ts`), pure, says what is drawn of them as the
   Person's settings and view have it: each tab's rows and counts, and the
   one order Alt+U walks. In Your turn the card's age and place both
   count from the engine's `stands.since` when given. A steer leaves an
   unanswered Question in place.
3. `list/` draws that, and keeps of its own only the order under the
   pointer (`model/still.ts`).
4. A click, a key or a menu's row runs an action by its id (`pane.pick`,
   `menu.open`, an Item's verb through `itemActionOf`): the sidebar does
   nothing itself.

## The list in sections

The Window (ADR 0188) shows Inbox or Projects with the same cards.
Inbox shows Pinned, Your turn, Open, Working, open Panes, Later and the
Archive. Each nonempty section has a heading that folds it. `sidebarOf`
gives `list/Sections.tsx` the sections. This view and the Bar's small
inbox share cards, the pick, keys and actions. A section's fold is kept
where a group's fold is, in the list's view, as what the Person turned
from how it first shows: Later and the Archive first show folded, and
are put in order only while unfolded. The Archive's section shows its
last three, then "All in the archive", which shows in place the rest, and is cut again once folded. A tab asked for
(`sidebar.show {tab}`, inbox zero's "N someday ›") is its section
unfolded, its head at the list's top (`SidebarView.show`). A click on a
card gives the focus to its chat. Alt+L (`sidebar.focus`) shows the sidebar and scrolls the open Task's card
into view as the list takes focus (`askList` in `list/showing.ts`,
#4225). Esc and Enter on the current card return to the Pane, closing
the sidebar if it covered the Pane. In a narrow window, where the list
stands in the card's place, it has the card's keys, however it came
(`under` in `window/top/stack.ts`, #4823). The small inbox and Later
ask that same stack where to give the keys back (`useKeyReturn`, #5043).
A press outside keeps them where they went.
The frame is handed no verb: which card is the open one it reads from
Here (`useCurrent` in `sources.ts`), and `sidebar.toml`'s look comes in
as data. `next/Side.tsx` places it.

What the Person pinned stands in Pinned, above Your turn and under the
Arcs (#3773): drawn while something is pinned, the first pinned
first, with no number at its head but, folded, how many in it call. A
pinned Task is drawn there alone,
even while it calls, with the look of the place it stands in, and the
other sections hold and count the rest. A pin moves a card and changes
nothing it says: the tabs' and the bar's counts, inbox zero and Alt+U
are as with no pin. The host keeps it (`Listed.pinned`) until the Task
is archived, and Undo pins it again; Pin and Unpin are in a card's menu
in this list alone. There another machine's card has the menu too, with
what its host does.

Archive from a card, Alt+S or the Banda menu offers the same Undo once
the host confirms it wrote a mark. A second window making the same
request gets no Undo. Archives made while Undo shows share one toast.
A Task brought back manually leaves the toast. The order follows the
Person's actions, even when hosts reply out of order (#5159). An
archive after Undo, dismissal or timeout starts a new group. A late
dismissal of the first group's toast leaves the next one alone (#5111).

Where the Task's host offers `can.close`, Archive (S) takes the Task out
of the reader's own list. Close for everyone is a separate menu item with
no key (#3425). Undo remembers whose archive to take back, even for
several cards at once. Undo of Close names its command ID. On a
host with Close, Undo of an ordinary archive asks for that kind even
if the card has since gained a personal mark. For every kind, the
Window waits for the host to accept Undo before restoring the card,
its pin or its Later (#5081). After the hosts reply, the cards that
were in front open in reverse order of removal. The first is in front
again even if another machine answered last. Restoring Later keeps the
card open and offers no second Undo. A scheduled retry names only
the failed turn the Person chose (#5101). A host without that parameter
refuses the retry. The Window reports it and never retries a different
turn (ADR 0183, decision 9). A refused Undo restores nothing for
that Task and leaves the other cards alone.

A closed Task opens from Archive for reading. Only Reopen in its Thread
brings it back, so its row offers no Unarchive. Move to Project is
available again after Reopen.

The section "Arcs" stands first there (ADR 0227, decision 6), under New
and Search, which do not scroll: a line an Arc, an `arc` block each, none
above another, with its face and its name (`model/arcs.ts`,
`list/ArcRow.tsx`), which speak as a Task's row does (Roma, 2026-12-29):
the face by the one table (`lookOf`), the name at 500, a calling Task's
title (`CardTitle`), while the Arc calls the Person. It calls where the bar
counts it (`jumpFor`), and while its Agent, at work again, wrote what they
have not seen. No number, no dot: the face's tip and a screen reader have
the word. An Arc whose machine is away is dim, as a card. The head folds
the section as any does, open at first; folded, it shows the face of the
loudest of all under it that call, and a click on it opens that Arc.
"+" at its end is "New Arc", which asks for one by its verb, `new.arc@1`:
a stop of the pick after the head. With no Arc there is no section, and
New's switch makes the first (ADR 0231).

The Arcs stand in the order the Person gave them. Each Arc's row has its
place, a text its own engine keeps (`agents.place_arc`), and they stand by
it on every machine; one of an engine from before by when its Task was
made. The Person drags a line to its place (`list/useArcDrag.ts`, with the
hand of a tab, `@banda/ui/lib/lifted`, but straight and at its own size),
and the window works out a text between the two it was dropped between
(`model/place.ts`), so no other Arc's changes. Under the pointer the list keeps its order, but the Arcs'
(`model/still.ts`). One of an older Banda, which keeps no place, goes back,
and a toast says to update it. A finger scrolls, and no key moves one (#5761).

A right click on a line, or Shift+F10 on the pick, opens the cards' menu
with what fits an Arc (#3924; `entriesOf` of `list/CardMenu.tsx`): no Pin,
Later, Fork nor Move; Rename… opens the field in the line. As one goes, its
App, or for Delete… `DeleteDialog`, asks what becomes of its work
(`useLeaves`; the agents' README). A line is a
stop of the pick, and Enter opens it as a click does. A new Arc's draft is
a row of "Panes" once something is in it, as a new Task's is, and has its
line once it is sent.

Another member's Arcs (#5370; `ownArc`) stand after the Person's own
under one more line, "Other members' · 6", folded at first (its fold is a
section's, `others`), each with its member's name, as its machine's
`members.list` has it. Where one calls the Person, who wrote in it, the
folded line has its face, and the folded head has it among the Person's
own. The bar's count goes to it through both folds. While the list hides what Arcs lead (`[arcs] tasks`), it keeps what
another's leads, as no line of the Person's own would show that it asks.
With one member there is no such line.

An Arc is in this section and in no other: Your turn's count and Alt+U
hold Tasks alone, an Arc archived is put away as a Task is, and an Arc's
open Panes stand in "Panes", as the lines hold no row under them. The Tasks
it leads, on whatever machine they are (ADR 0227, decision 8; `parentOf` of
`model/inbox.ts`), call from their own rows, and no Arc for them; one the
list hides
(`[arcs] tasks`) its Arc's line calls for, with the loudest look, so
whatever the bar counts calls in the list too. The sidebar counts no
message: a line reads its card's `arc.unread`, its engine's count. The list
of tabs has no such section, and an Arc stands there as the Task it is.

The View menu switches between Inbox and Projects. Projects folds Your
turn, Open and Working into groups by name, No Project last. Pinned,
Panes, Later and Archive keep their places. The header counts everything
in the group and, when folded, shows separate Marks and counts for
failures, questions, results and live work, omitting zeros. A machine
out of reach keeps its last rows. Its workers stay out of the live
counts. Settings → Sidebar can turn off grouping by Git origin. With it
on, a shared source key from the engine groups rows across machines.

A shared header takes its name and Sign from registered folders, this
machine first, then by machine key and Project ID. It stays put when a
Task is pinned or put off. Its menu lists each folder by machine and
path, marks offline machines, and offers the first Task where there is
one and Copy folder path. Only a local folder has Project actions. The
bar, folded counts and folder menu all use the same destinations from
`model/groups.ts`. They reveal the Task through folded groups, Pinned
or a cut family without changing the order Alt+U walks. If the bar
counts work hidden by `[arcs] tasks = false` and there is no matching
card, it picks the Arc. A shared header keeps room for its name. When
the counts cannot fit beside it, they wrap together underneath.

Card lines offers one or two lines in both the sidebar and the small
inbox. The default `"section"` and a saved `3` give two lines in the
sidebar and three in the small inbox. In the small inbox, line three
shows the Project or parent. On shorter cards the machine icon moves
to line one. The list and the small inbox both show machines on the
cards themselves, as `[machines]` specifies. The machines popover in
the footer offers Start for a stopped machine.

In the sidebar, the first line holds the Mark, Project Sign, title and
time. Under a Project heading the Sign is already in the heading.
Line two starts just past the Mark (ADRs 0098, 0206 and 0211). Working uses
Open's title and time contrast. The Mark stays blue, and Tasks waiting
on a fact stay dimmer. Line two gives
the question, result, work or wait directly. It ends with Plan mode or
step progress and the machine icon where enabled. A screen reader also
hears details left off a short row, including who leads it.
The Task in focus is the open one there, and stands with its Panes as one
block (#2742, row 8; `inBlock` in `model/flat.ts`): one fill with a
card's corners, the Panes' rows at once under its card, before its
children at work, its title never grey. A click on the card, its Agent in
focus, folds the Panes and the next shows them, kept by the Task's key in
the list's view (`blockKey`), as ← and → do on the card picked; from a
Pane beside its Agent, and over the card in a narrow window, it opens the
Task as any card does. The block's rows go with its card, under the
pointer too. A card put off or archived leaves at once. Even with
Later or Archive unfolded it joins that section only when the pointer
leaves, like any new card (ADR 0098, decision 6).
Under the pointer only a card's time gives way to its acts on both
sizes. The Sign keeps its tooltip and its menu
(#2742, row 83).

## The open Panes

Each thing stands in the list once (ADR 0143, decision 3; `model/panes.ts`).
A Pane that shows a Task is that Task's row.

A Pane of a Task's Group stands with that Task's card, where the tab
draws it: as rows under the card for the Task in focus, the one whose
Pane or whose Group's has the focus; as its kind's icon on line 3 of any
other's card, the first four and how many more (`PaneIcons`). Which Task
a Group is the Tiling says, by the Group's owner (`Naming.tasks`, from
`ownersOf`): what the Task's Agent opened and what the Person opened from
inside it (ADR 0134), never what a key opened beside it.

Every other open Pane stands in the Panes section, in workspace and
column order. Its row shows its kind's icon, current name, detail and
Project's Sign (`list/PaneRow.tsx`).

A New with nothing in it has no row (#5795): a Pane says so by its kind and
args (`PaneKind.empty`, `Naming.empty`). A New's first letter or file keeps
its draft's key there (`ThreadArgs.draft`), and a Project, machine, account or
model picked for it, a file on its way or a first message being sent marks it
too (`kept`). One in a Group with other Panes keeps its row. While an
empty one has the focus, the button "New" is drawn as the current row, and at
most one is open: as another opens, the Window closes the rest
(`window/one-new.ts`), and never one with something in it.

A click on a row or an icon, or Enter on a row picked, goes to the Pane
by its id (`pane.pick` with `entry`), as one that shows no one thing, a
terminal, would open again by its kind and args. Under the pointer a ×
takes the place of its detail and Sign, as a card's acts take its time's,
and closes it (`pane.close` with `entry`); a right click, or Shift+F10 on
a row picked, opens the Pane's own menu, its header's rows, which the
Window gives (`PaneMenus` in `tiling/kept.ts`) and runs once the Pane has
the focus on its workspace. In the new window it moves nothing the card
does not draw: Zoom and In its own window, as the card's doors, its Item's
rows and Close, and no width, column or workspace (#2742, walk 3).
What a Pane is called is
the Window's to say (`Naming` in `tiling/kept.ts`): what the Pane says it
shows here, else what the engine keeps of what it said (ADR 0143,
decision 5), else its kind's name. Its row alone is drawn again as it
changes. The counts and the small inbox list no Pane.
Under the pointer no row comes in under a card: a Task that comes into
focus there keeps its Panes as icons until the pointer leaves
(`model/still.ts`).

A new kind of row comes in as a source in `sources.ts` and a piece of
`model/flat.ts`, through the same pick and keys.

## Checks

| What holds                                                                                                                                  | Where                     |
| ------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------- |
| What the sidebar takes of the rest of the page, by file; its rows come in by `sources.ts` alone; it names no App                            | `border.test.ts`          |
| Outside it, its code is taken only through `index.ts`; what its components take as code; no Project's or Thread's verb; its frame's ceiling | `../architecture.test.ts` |

Both lists of `border.test.ts` only fall: a new road out of the sidebar
takes another first, as an action by its id, a source, or `@banda/ui`.
