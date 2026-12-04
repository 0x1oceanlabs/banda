---
status: accepted
date: 2026-11-09
---

# In the row and solo, a Project has its own workspace, and free workspaces hold the rest

Roma, on 2026-11-09: "how grouping by Project works in the tiling is a
mess." Roma wants every window grouped by Project in the row and in solo.

Here is how the window places Panes today (ADR 0065, decision 9; ADR
0079):

- Only a Thread knows its Project's workspace (`PaneKind.home`). A
  terminal, a browser, Files, Git or Settings that the Person opens goes
  right of the Pane in front, on whatever workspace is on screen. A
  terminal of Project B lands on Project A's workspace.
- A workspace becomes a Project's when a Thread of that Project opens.
  The Thread goes to the first workspace that already shows a Pane of the
  Project and belongs to no other, so a mixed workspace gets claimed by
  whichever Project opens a Thread there first.
- A pick goes to wherever the Thread stands. If the Person moved it to
  another Project's workspace, it stays there.
- Solo fills only a Group with an Agent, and only on a Project's
  workspace. A focused terminal fills nothing, so solo seems to work at
  random.

Roma went through mockups `desks-v1.html` and `desks-v2.html` (brand
workspace, `artifacts/project-desks/`) and chose these rules the same
day.

## Decision

1. **In the row and solo there are two kinds of workspace: a Project's
   and a free one.**
   - A Project's workspace holds only that Project's Panes. The one
     exception is a Pane in an Agent's Group (decision 3).
   - A free workspace holds anything, as the Flow `free` does: Panes of
     any Project, and Panes of no Project. A new Pane there opens right
     of the Pane in front.
   - There can be any number of free workspaces. The empty workspace at
     the bottom becomes free when a Pane is put on it. A free workspace
     lasts while it holds a Pane.
   - A Thread of no Project (ADR 0046) opens on the first free
     workspace. With none, the bottom workspace becomes one.
   - In the Flow `free`, nothing changes: every workspace is free, as
     now.

2. **A Project's workspace keeps its place.**
   - Workspaces stand in the order they were first opened. The Person
     reorders them in the overview, as now (ADR 0025).
   - A Project's workspace lasts while the Project has a Thread, even
     after its last Pane closes. Then `Alt+N` keeps leading to the same
     workspace. It goes only when the Person closes it, or when the
     Project has no Threads left.
   - The bar shows a Project's workspace by its Sign alone, and a free
     one by its number (changed in #1127: no call dot, no Group map).
     _Changed on 2026-11-12:_ emptied, a Project's that keeps its place
     shows its Sign faint, with no dashed frame. A Project the window does
     not know, archived or removed, keeps no place: its emptied workspace
     goes as a free one does, and while it holds Panes the bar shows its
     number. Before, it stayed for good, a dashed number no rule named.
   _Built_ after the UX review: emptied, a Project's workspace that keeps
   its place says whose it is and that it keeps its place until the
   Person closes it. "Close the workspace", under those words, in the
   Banda menu and as a cross on its row in the overview, lets it go, and
   the Project's next Thread makes it again at the end. One whose Project
   has no Threads says only that it is empty, as a free one does. In the
   Flow `free`, an emptied one goes once the Person leaves it, a
   Project's too. On one that holds Panes, or on the empty one at the
   bottom, "Close the workspace" says in a toast why it stays. An
   archived Thread at rest counts as none: a Project with only those has
   no Threads left, and if one comes back, its next Pane makes the
   workspace again at the end.

3. **Where a Pane opens, in this order:**
   1. A Pane an Agent opens goes into the Agent's Group, even when it is
      another Project's (ADR 0065, decision 7). Its tab bears that
      Project's Sign.
   2. A Pane opened from inside a Group joins that Group. A terminal
      opened at an Agent's Thread is most likely for that Agent's
      worktree.
   3. Any other Pane of a Project goes into the Project's own Group, at
      the start of its workspace, and the window goes there. That covers
      a Pane opened from the sidebar, the Banda menu, or from another
      workspace.
   4. A Thread of a Project opens as a Group of its own on its Project's
      workspace, as now.
   5. A Pane of no Project goes to the Sheet (decision 5).

   _Built_ in step 1: a Pane opened on a free workspace stays there,
   right of the Pane in front (decision 1); step 2 put the rest into the
   Project's own Group. A Pane that joins a Group from inside it goes
   last into the Deck right of the Pane it is opened from, as what an
   Agent opens does. A Pane of no Project other than a Thread opens right
   of the Pane in front until the Sheet comes. After the UX review: a
   Pane opened from the Banda menu goes where the focus is, as by its
   key, so from inside a Group into it (3.2); the own Group gathers a
   Project's Panes opened from another workspace or from a loose column.
   A Pane of no Project opened from its Thread's Group joins that Group,
   as a Project's does. A Thread of no Project, a draft in the machine's
   own ID too, opens on the top free workspace, and so does a browser its
   Agent opens with the Thread not shown. No workspace is ever no
   Project's; one owned so before goes once emptied and left. A New
   Thread moved to another Project by its picker, or to No Project, goes
   where a new Thread of that Project opens, and the window follows it;
   on a free workspace, or in the drawer, it changes Project where it
   stands, and its first message never moves it.

4. **The Project's own Group.** _Gone with ADR 0134, decision 3: a Pane
   the Person opens for a Project opens first on its workspace, in no
   Group._
   - It holds the Panes the Person opened for the Project and not for an
     Agent: a terminal, a dev server, Files, Git. It stands first on the
     Project's workspace, so a pick that brings an Agent to the left
     slides it out of view without moving it.
   - It exists only while it holds a Pane. The first Pane makes it.
   - Its plate is neutral, as a Group with no Agent's (ADR 0065,
     decision 6), with the Project's name as its tag.
   _Built_ in step 2: the engine's `own` place puts a Pane last into the
   workspace's `own` Group, made first on the Project's workspace when it
   is gone; the Group's handle says the Project's name. A Pane opened from
   inside the own Group goes last into it. Moved off the Project's
   workspace, the own Group is a Group like any other, and the next Pane
   starts a new one. What an Agent opens while its Thread is not shown
   goes last on its Project's workspace. After the UX review: so does a
   Thread an Agent opens, and the window and the engine's `open_pane`
   agree on this while the Project owns a workspace, even emptied. The
   engine does not know the Flow: a workspace owned from the row, or by
   Arrange, still takes what `open_pane` opens in the Flow `free`, where
   the window's browser goes right of the Pane in front. With none owned,
   of no Project too, `open_pane` puts it beside the Project's Panes,
   else on the empty workspace at the bottom, while the window's browser
   makes the Project's workspace there, or, of no Project, goes to the
   top free workspace: the two differ there yet. `Alt+Shift+N` and the
   Pane menu move a Pane of the own Group alone; a drag of its handle
   still takes it whole. The tag stays on the own Group while the handle
   is off, and a first Pane started from the buttons of an emptied
   Project's workspace goes where the keys put it, so a terminal makes
   the own Group there.

5. **Settings, Usage and the notifications come as a Sheet over the
   workspace.**
   - The Sheet comes in from the right edge, over the tiles. The row
     does not move, and the Person stays where they were. A change to
     the look shows on the tiles behind it at once.
   - `Esc` or a click outside takes it away. There is one Sheet at a
     time, in the top layer (glossary, Top layer).
   - The Drawer stays the quick Thread from the top (ADR 0025,
     decision 8). The Sheet is its own thing.
   _Amended 2026-12-02, by Roma, who found it poor at the side:_ the
   Sheet stands in the centre of the middle, over the tiles, as the Top
   layer's parts do (ADR 0087, decision 2), and no longer comes in from
   the right edge. It is 60rem by 44rem where the middle has the room,
   and the middle less its outer gap where it has not, so Settings show
   their sections as a list with names. A scrim dims the tiles under it,
   not the sidebar beside them: a click on it takes the Sheet away and
   reaches no tile, and while the Sheet shows the middle is its own. In
   a narrow window the sidebar lies over the tiles, and the Sheet over
   it, as before. The rest of this decision stands.
   _Amended 2026-12-04, by Roma, who found the scrim faint and its edge
   beside the sidebar wrong:_ the scrim lies over the whole window, the
   bar and the sidebar too, and blurs what it dims, as under a dialog.
   The bar and the sidebar stay in use under it, and a click over the
   tiles takes the Sheet away, as before. _The same day, by Roma:_ the
   Sheet stands in the centre of the window, not of the middle beside
   the sidebar, over the sidebar where it reaches it, and is 68rem by
   48rem where the window has the room.
   _Built_ in step 5: a Pane kind says `sheet` (`PaneKind.sheet`), as
   Settings and Usage do, and opens as the Sheet wherever it is asked
   for, in every Flow. A press on the tiles takes it away; the sidebar
   and the bar do not, so their gear goes to it where it is. The
   notifications stay the bell's list (ADR 0048), and a Pane of no
   Project other than these opens as before. After the UX review: it has
   the keys while it shows. `Alt+W` and `Esc` take it away wherever the
   focus is (a search with words clears first), and so do a pick, even
   of the Pane in focus, and the focus going to a Pane or the overview.
   That is any Pane that takes the focus, as the neighbour of one closed
   behind the Sheet does, the dropped drawer's and a browser's page too.
   Opened while the drawer is dropped, it stands over it. As it goes,
   keys nothing took go back to the Pane they came from, or to the
   overview while it is open, else to the focused one. The launcher and
   an empty workspace offer no kind that comes as the Sheet, and such a
   tile kept from before step 5 closes once.

6. **Moving a Pane between workspaces.**
   - A Project's Pane, or a whole Group, moves freely between its
     Project's workspace and any free workspace, by `Alt+Shift+N` or by
     a drag, as now.
   - It never goes onto another Project's workspace. During a drag, that
     workspace dims in the bar and the overview and takes no drop. The
     hint under the Pane says where it can go. `Alt+Shift+N` towards it
     does nothing and says why in a toast.
   - On a free workspace, a Pane's header bears its Project's Sign, so
     its owner shows.
   - A Thread the Person moved to a free workspace stays there. A pick
     goes to it, and its sidebar row has a small mark saying that it is
     away from its Project's workspace.
   _Built_ in step 3: the window refuses the move, by keys and by the
   mouse, in the row and solo; a Group moves as its Agent's Thread's
   Project, else as its first Pane's. During a drag the note under the
   Pane's name says why. The Sign shows in the header of every Pane on a
   free workspace, as on a workspace of mixed Projects. After the UX
   review: the toast and the note say whose the workspace is
   ("Workspace 2 is Brand's") and where the Pane can go
   ("To free workspace 3"); the Banda menu's Open beside refuses as the
   keys do, and the Pane menu shows a Project's workspace by its Sign and
   greys out those the keys refuse. The sidebar's mark is a small diamond
   after the row's left parts, where its Later clock never covers it, and
   shows only once the Thread's Project has a workspace, so going from
   the Flow `free` to the row marks nothing.

7. **A Thread of no Project that becomes a Project's goes to that
   Project's workspace,** by the row's rules, with its Group. The
   workspace is made at the end, if the Project has none.

8. **Solo fills the width with whatever has the focus, on any
   workspace.**
   - A Group fills it, as now, and so do the Project's own Group and a
     column in no Group. This changes ADR 0079, decision 2, which filled
     only a Group with an Agent on a Project's workspace.
   - `Alt+←` and `Alt+→` past an edge go to the next one, which fills
     the screen. The Strip slides, so where it went shows by the way it
     moved.
   _Built_ in step 4: solo draws every Group, and every column in none,
   the screen wide, on every workspace that holds a Pane; the workspace
   `Alt+M` shows as the row stays as it is. After the UX review: the Flow
   menu, Settings and the title of `Alt+Shift+M` say so. A focus that
   goes into a Group shows it whole from its first column, as a pick
   does, by keys (and at a swipe's end, until 2026-11-14: Roma had
   the swipe scroll freely, in solo too, as ADR 0025 says as amended). The width keys do nothing on a
   column that fills the screen alone, so the row never gets a width the
   Person did not see, and on a column of a Group each press steps the
   share it shows on. A Group `Alt+M` filled in the row does the same.

9. **From the Flow `free` to the row, nothing jumps.**
   - Panes already open stay where they are, and new ones follow these
     rules.
   - "Arrange by Project", in the Banda menu, puts every Pane where
     these rules would have opened it, in one move that `Ctrl+Z` undoes.
     A Pane of no Project goes to a free workspace.
   _Built_ in step 6, with decision 7: the engine's `workspaces.arrange`
   moves every Group, and every column in none, that stands off its
   place, as its first Pane's Project says: last on that Project's
   workspace, or, of no Project, on the top free one; with `only`, that
   Project's alone, which the window sends when a Project of no Project
   is made a Project's. After the UX review: a Group goes as its Agent's
   Thread's Project says, else as its first Pane's, as a Group moves
   (decision 6). On the Project's workspace, one with no Agent's Thread
   and no Pane an Agent opened goes into the own Group, first, which it
   starts when there is none (decision 4); the Groups the Person made
   stand just after it, in the order they stood, and an Agent's goes
   last. A column in none already on its Project's workspace, with no
   Agent's Thread and no Pane an Agent opened, joins the own Group as
   well, so a Pane sent home from a free workspace is gathered too
   (#1311): the Person's Arrange, not the one `only` sends. A Group keeps its `Alt+M` fill. A Project counts as one as it
   does for a Pane that opens: another machine's too, and one whose
   folder is missing; a draft in this machine's own ID, as a new Thread
   in No Project starts, is of no Project. The sidebar's Flow menu
   offers it as well, in the row and solo. Then Undo: the Person's
   Arrange says so in a toast; its Undo, or `Ctrl+Z` while the toast
   shows and no field, program, page or Pane with an Undo of its own
   (as Files) has the key, puts the workspaces back as they stood, each
   Pane keeping the args it has now, and the Pane in front still in
   front (`workspaces.unarrange`). Once they changed since, the engine
   refuses Undo, and the window shows its words.

## Consequences

- ADR 0065, decision 9: a Project's workspace holds its Panes only, and
  it no longer claims a mixed workspace.
- ADR 0079, decision 2: solo fills any focused Group or column, on any
  workspace.
- ADR 0006, decision 2: a New Thread with no Project asked, by `Alt+Enter`,
  the sidebar's New Thread or the Banda menu's words, starts in the
  Project of the workspace in front, so it stays there. On a free
  workspace, as every one is in the Flow free, it starts in the focused
  Pane's Project, or in No Project beside a Pane of none; with no Pane
  on screen, or when the Project in front starts none (archived, or its
  folder missing), in the default Space.
- `PaneKind.home` gives way to the Pane's Project. Every Pane already
  names its Project, and decision 3 places it by that and by where it
  was opened from.
- A workspace says whether it is a Project's or free, in the engine's
  arrangement (ADR 0025), so every client places Panes the same way.
- The glossary gains **Free workspace**, **Project's own Group** and
  **Sheet**, and **Workspace** says that a Project's holds its Panes
  only.
- The work comes in PRs, in order:
  1. A Project's workspace and free workspaces in the engine: the kind,
     the place for a Pane by decision 3, no claiming, the place kept
     while the Project has Threads.
  2. The Project's own Group.
  3. Moving between workspaces: refused to another Project's, the dim
     target and the hint, the Sign in a Pane's header, the sidebar mark.
  4. Solo fills whatever has the focus.
  5. The Sheet for Settings, Usage and the notifications.
  6. A Thread of no Project that becomes a Project's goes to its
     workspace, and "Arrange by Project".
