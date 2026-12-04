---
status: accepted
date: 2026-12-04
---

# A moved Task's room goes along: its Copy, the Panes beside it, its Harness's session

_Proposed on 2026-12-04, and accepted by Roma the same day with the
four calls below. It is slice SE13 of story 1, "one Banda on every
machine" ([what we build](../what-we-build.md), principle 9), the last of
the move. Code is cited from main at `576ebff`. The code says Thread
where the glossary says Task. The mock is
`~/Banda/artifacts/task-room/room.html`._

The story: "He starts with an Agent on the Mac and moves the session to
devbox, where the Agent keeps going." What the Person takes for the
session is the Task with the room it works in: its folder, the Panes
beside it, what its Agent remembers.

**Where it stands.**

- **The engines carry a move** (ADR 0125): the conversation, and the
  folder's work as a git snapshot when both folders are one repository
  (ADR 0116, decision 8).
- **A folder there with changes of its own refuses the move**: "commit
  or stash them there, then move the Task" (`engine/src/reach.rs`,
  `apps/git/engine/src/folder.rs`). Someone has to tidy the other
  machine first.
- **A Task in a Copy does not move at all** (ADR 0145, decision 9;
  `apps/agents/engine/src/to_project.rs`, `leaving`). The banda
  repository's own Tasks start in Copies, so most of them cannot move.
- **Only the Task's own Pane follows it**, and only in a window that was
  open as it moved (`apps/agents/pane/src/list/moving.tsx`, `follow`).
  The Files, Changes and terminal Panes of its Group stay, on the
  Project it left. A Pane on a Task that left shows "There is no such
  Task."
- **An arrangement is its device's**, kept by that device's own engine
  (ADR 0127, decision 3). The machine a Task leaves, and the one it
  arrives on, hold none of it. A Pane names its Project, and its machine
  is found from that.
- **Claude Code's session moves** with the Task, as it is kept in the
  Project's data. **Codex's does not**: it is kept in the account's
  home, so a Codex Task that moves is handed its history as text, and
  loses its reasoning at every move
  (`apps/agents/engine/src/to_machine.rs`, `settled`).
- **The Task's line names where it came from** and whether the folder's
  work came (`apps/agents/engine/src/rules/to_project.rs`). It says
  nothing of what the Task left running.

## Decision

1. **A folder with changes of its own takes the Task into a Copy.** The
   other machine makes a Copy for it (ADR 0145), and the folder's work
   is unpacked there. The Project's own folder is not touched. A clean
   folder takes the Task as before, unless that Project starts its Tasks
   in Copies, and then it arrives in one too. The Copy's branch is the
   branch that came; where another folder there has it checked out, the
   Copy takes `banda/<name>` at the same commit.
2. **A Task in a Copy moves, with its Copy's work, into a Copy.** Its
   engine packs the Copy, not the Project's folder. On the other machine
   it works in a Copy, whatever that Project's setting is: it had a
   folder of its own, and keeps one.
3. **The Copy it left is removed once the Task arrived with its work.**
   All of it went along but ignored files, and those are what a Copy is
   made with anew (`.worktreeinclude`). Where the Task moved alone, as
   to a folder that is no repository, its Copy stays, and the Task's
   line says where it is.
4. **Within one machine a Task in a Copy still does not move.** Its Copy
   is a worktree of its Project's repository, and another Project is
   another repository. It says so, as now.
5. **The other machine makes the Copy as it unpacks**, in the step a
   guest already takes there: a guest gets no new method, and names no
   Copy of its own choice.
6. **The Panes beside the Task follow it, in every window.** The Task's
   Group is put again on the Project it arrived in:
   - Files and Changes show the folder there, or the Task's Copy there.
   - An idle terminal is replaced by a fresh one in that folder.
   - A terminal where a program runs stays where it is, and its header
     names its machine. A move stops nothing that runs.
   - A browser Pane keeps the device's own tabs. A tab the Agent opened
     on the machine it left closes: that browser is that machine's.
7. **Each device puts its own arrangement again, from a fact.** The
   machine the Task left says where it went (`thread.left` names the
   Project and the machine already). A window that shows the Task acts
   on it when it sees it: at once if it is open, and as it next opens
   else. It asks its own engine, where its arrangement is kept, and that
   engine puts the Group again by the one placing rule (ADR 0110). No
   machine writes another device's arrangement.
8. **A Pane says how it is put again on another Project.** Its App
   answers, for its kind, the description it has there, or that it stays
   or closes: Files from the folder's top, Changes with its scope, a
   terminal as decision 6 says. A kind that says nothing stays as it is.
9. **Codex's session goes with the Task**, as Claude Code's does: its
   journal is carried into the account's home on the other machine, and
   the Task goes on with it there. A Harness that keeps no session file
   is handed the history, as now.
10. **The Task's line names its Copy, and what was left listening.**
    "Its Agent works in a Copy of Work on devbox from now on." And the
    servers an Agent had started in the Project it left, by port and
    program: "On arc it left a server listening on port 5173 (pnpm
    dev): it does not run here." The Agent reads the line too, and
    starts what it needs. Nothing there is stopped.

## What it amends

- **ADR 0116, decision 8.** A folder with changes of its own no longer
  refuses: decision 1. A folder that shares no commit, or is no
  repository, still takes the Task alone.
- **ADR 0145, decision 9.** "A Task with a Copy is not moved to another
  Project or machine yet" holds for another Project of its machine only:
  decisions 2 to 4. A Task that had no Copy may get one as it arrives:
  decision 1. It still never changes where it works while it stays.
- **ADR 0125, step 3.** The window that asked showed the Task where it
  went. Every window does now, from the fact: decision 7.

## Not in this ADR

- **Running programs do not move.** A terminal's shell and a server stay
  on their machine. The line names them, and the Agent starts them
  again.
- **A Copy of a folder that is no git repository** (ADR 0145, "Not
  now").
- **A Task in a Copy moved within its machine** (decision 4).
- **Which Task started a server.** A Project's servers are known by who
  started them, a terminal or an Agent, not by Task
  (`platform/harnesses/engine/src/serving.rs`). The line names the
  Project's.
- **Ignored files.** They stay, as before. A build is made again.

## Consequences

- A move no longer depends on the state of the folder it goes to.
- Tasks that start in Copies, as this repository's do, move.
- The other machine gets Copies it did not ask for: one for each Task
  that arrived into a busy folder. They are removed as any Copy is, with
  the Task, or in Settings → Projects.
- A Copy removed after a move takes its ignored files with it: a local
  database kept only there is gone. `.worktreeinclude` is where a
  Project says what a Copy must have.
- A window opened days after a move puts the Task's Group again then.
  Until it does, its Panes show the Project the Task left.
- Codex's journal is copied between machines, as Claude Code's is.

## Steps

Each is a PR that merges alone.

1. **The folder.** A Task in a Copy moves, and a busy folder takes it
   into a Copy (decisions 1 to 5), with the dialog's and the line's
   words.
2. **The Panes.** The fact, the placing, and each kind's answer
   (decisions 6 to 8). It touches `platform/workspaces` and
   `platform/tiling`, which the window's track holds: it goes through a
   note to that track, and Roma.
3. **Codex's session, and what was left listening** (decisions 9 and
   10).

## Roma's calls (2026-12-04)

Asked with the mock, and answered "as you recommend":

1. **A busy folder there**: the Task arrives in a Copy (decision 1). The
   other choice was to refuse, as before.
2. **The Copy a Task left**: removed once it arrived with its work
   (decision 3). The other choice kept it until the Person removes it.
3. **A terminal where a program runs**: it stays on its machine
   (decision 6). The other choice closed every terminal of the Group.
4. **What was left listening**: named in the Task's line (decision 10).
   The other choice said nothing of it.
