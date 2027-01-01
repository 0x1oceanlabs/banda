---
status: accepted
date: 2026-12-02
---

# The sidebar is one list of Tasks and Panes, and holds Search and +

_It amends [ADR 0098](0098-the-sidebar-is-the-persons-inbox-of-their-agents-work.md),
decisions 17 and 19 as amended on 2026-11-12 ("no header", "the sidebar
starts none"), and decision 27 (a card's one row model), and
[ADR 0127](0127-the-window-shows-and-asks-and-each-thing-has-one-place.md),
decision 5 ("the Sidebar is a list"). It serves principles 2 and 3 of
[what we build](../what-we-build.md), and rules 1 to 4 of
[the window](../window.md): one door for each function, the engine
decides, an action with a name, and a window that knows no App._

Roma, on 2026-12-02, with Banda in daily use by him and two more people
and a company to follow: "the sidebar lost its search and making an
Agent", and people ask for "not only Agents but the browser's tabs, the
terminal and files in the sidebar, to move around the workspace". The
mock, its variants and Roma's picks are in
[`research/2026-12-02-sidebar-navigator/`](../research/2026-12-02-sidebar-navigator/mock.html);
the stages of the work are issue #2036.

## Where it stands

- The sidebar's top is its tabs. On 2026-11-12 its search and its ✎ went
  (#1630), because each was a second copy: a search beside the Banda
  menu's, a way to start a Thread beside the New Thread Pane. What went
  with them is any sign in the sidebar that one can search or start: a
  Person who does not know `Alt+Space` and `Alt+Enter` finds neither.
- The sidebar lists Tasks alone. A terminal, a browser tab or Files is
  found only by scrolling the Strip or through the Overview.
- A new Pane has two start screens: an empty workspace shows a row of
  buttons on the desk, and `Alt+N` a tile that asks "What should this
  tile show?".
- The sidebar is some 12 000 lines inside `client/web`, with no border of
  its own. It knows Tasks by name and works out by itself where each
  stands.

## Decisions

1. **The sidebar has a head: Search and +.** Each is a button of an
   action there is. Search runs `menu.open`, as `Alt+Space` does; + runs
   `pane.new`, as `Alt+N` does. The sidebar has no search of its own and
   starts nothing by itself, so rule 1 of the window holds: the Banda
   menu is the one search, and a Task starts in its own Pane.
2. **One start screen.** What + opens and what an empty workspace shows
   are the same screen: New Task's, the message box ready, with one row
   under its phrase, "or open", of the other kinds a Pane may start as.
   The kinds come from what the Apps declare, as the launcher's do today.
   Each names its own key, as the letters are the message's there.

   _Amended 2026-12-29 by
   [ADR 0231](0231-new-is-one-page-and-says-what-starts-in-which-project-and-on-which-machine.md):
   there is no phrase and no "or open"; the kinds stand under the box, for
   an Arc too._

3. **The sidebar is one list, and each thing stands in it once.** It
   lists the Person's Tasks, as ADR 0098 has them, and the open Panes:
   - a Pane of a Task's Group stands under that Task's card: as rows for
     the Task in focus, as its kinds' icons on the card for any other;
   - every other open Pane stands in a last section, "Panes", in the
     order of the workspaces and of each Strip, with its Project's Sign;
   - nothing is grouped by Project, and a Task has no second row as a
     Pane.

   Which Panes are a Group's is
   [ADR 0134](0134-a-thread-s-group-holds-what-its-thread-opens-and-the-person-s-keys-open-beside-it.md)'s
   to say: what the Task's Agent opens and what the Person opens from
   inside it. What the Person opens by a key, the Banda menu or + stands
   in "Panes".

   _Amended 2027-01-01 (#5896, its direction approved by Roma on a mock):
   a New with nothing in it has no row, and at most one is open. It has its
   row with its first words, a file, or a Project or machine picked for it,
   and is then never closed but by the Person._

   A Pane's row is one line: its kind's icon, its name as its header says
   it, and Close under the pointer. A click brings it to the front, on
   its workspace.
4. **The sidebar is a program with a border.** It has a folder, a README
   and a border test of its own. It draws rows that sources give it, and
   on a gesture it runs an action by its id. It names no App and decides
   nothing:
   - the Tasks' rows are the agents App's, and where a Task stands is its
     machine's to say (the window's plan, "who calls the Person");
   - the Panes' rows are the Tiling's, from this device's arrangement;
   - one mechanism serves every row: the keys, the pick, the menu and the
     order that holds still under the pointer (ADR 0098, decision 6).
5. **A Pane's name and icon come from where every client can read them.**
   Today the page works them out by the Pane's kind. For the list, the
   bar and a phone to say the same, they are a Pane's own, kept beside
   its kind and args.

## What it amends

- ADR 0098, decision 19 as amended ("there is no header: the tabs are
  the sidebar's top"; "the sidebar starts none"): the head is back, with
  buttons of two actions (decision 1). ✎'s own menu, the group header's
  + and "New Thread here" stay gone.
- ADR 0098, decision 17 as amended: unchanged in what it says, that the
  Banda menu is the one search. The button is a way to it.
- ADR 0098, decision 27 (one row model, `card.ts`): a row may be a Pane's
  as well as a Task's (decision 3).
- ADR 0127, decision 5: the sidebar is still a list, of Tasks and Panes.

## Not decided here

- The machines in the foot. Roma keeps the green dot of a live machine;
  how they are drawn has a mock of its own (#2036, stage 6).
- Whether the section "Panes" keeps to the sidebar's foot while the
  Inbox is long.
