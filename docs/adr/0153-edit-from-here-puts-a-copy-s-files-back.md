---
status: accepted
date: 2026-12-04
---

# Edit from here puts a Copy's files back

"Edit from here" takes a Task back to before a message, and leaves the
files its Agent changed since as they are (ADR 0027, decision 1): a
Project's folder is shared by its Person and other Tasks, and Banda kept
no picture of it. Both have changed for a Task in a Copy. Its folder is
its own (ADR 0145), and git keeps the work tree as each turn began, as a
commit under `refs/banda/checkpoints/<thread>/<turn>/before`, taken in
the Copy (ADR 0034, decision 2; `apps/git/engine/src/checkpoint.rs`).
T3 Code reverts files in the same case only: a worktree of the thread's
own ([the research](../research/2026-12-03-a-folder-of-its-own-for-a-task.md)).

On 2026-12-04 Roma chose where undo starts, a Task in a Copy only, its
place, in "Edit from here", and the dialog's shape, a checkbox, from
[the mock](../research/2026-12-03-a-folder-of-its-own-for-a-task/mocks/02-edit-from-here.html)'s
variant A, and accepted this ADR with it.
It serves [what we build](../what-we-build.md)'s principle 7, "Banda is
an adapter": one undo for every Harness, with no Harness's own rewind of
files.

**Decision.**

1. **"Edit from here" may put the files back, for a Task in a Copy of
   its own.** The dialog has one more line, "Revert files too", off as
   it opens. With it on, the Copy's files go back to how they were
   before that message, and then the Task does, as now. Off, nothing
   changes from ADR 0027.
   - A Task in its Project's folder has no such line: the dialog is as
     it was.
   - The line says how many files will change. Where the turn has no
     checkpoint it shows, cannot be turned on and says why.
2. **git puts them back, since git keeps the checkpoints.** Two methods
   of the git App, called in the Copy (`copy` in the call):
   - `git.rewindable { thread, turn }`, a read: how many files differ from
     the turn's `before` checkpoint, or none where there is no
     checkpoint.
   - `git.rewind { thread, turn }`, a command: makes the Copy's work
     tree what the checkpoint holds.
   `git.revert` is taken: it puts a file back as the index has it.
   Both refuse a call that names no Copy, and a Thread that did not
   start in that Copy (its `thread.started` names it). The agents App
   calls no git: the window calls `git.rewind`, then `agents.rewind`,
   and `banda call` does the same two.
   - The files first, since the rewind's fact lets the checkpoints go.
     Before them, the window asks whether the Thread may go back
     (`agents.may_rewind`, a read): one that may
     not leaves its files as they are, and the Pane says why.
   - A revert that fails leaves the Task as it was, and the Pane says
     why. A rewind that fails after the files went back leaves the
     conversation whole: the Pane says so, and the Person may ask again.
3. **Back means the files, not the history.**
   - Every file the checkpoint holds is as it was. A file made since is
     removed, unless git ignores it.
   - What a checkpoint does not hold stays as it is: ignored files, and
     files a filter driver cleans, as Git LFS's.
   - `HEAD`, the branch and the index are not touched. Commits the
     Agent made since stay on the Copy's branch, and the work tree then
     differs from them: the Diff shows it.
4. **Not while a turn runs** in the Copy, the Task's or a fork's that
   works there too, as the rewind (ADR 0027, decision 4).

**Not now.**

- A Task in its Project's folder, and a plain folder with no git: each
  needs its own answer to whose changes a revert may take.
- A way back from a revert. The files as they were just before it are
  not kept.
- A fork works in its source's Copy (ADR 0145), so a revert in either
  takes the other's changes since too. The line's count has them; no
  word says whose they are.

**Consequences.**

- ADR 0027, decision 1, "Files are not put back", holds for a Task in
  its Project's folder only.
- ADR 0145's undo "before a Copy" for plain folders is still to come;
  this is the undo inside a Copy.

**Plan.** One PR each: (1) `git.rewindable` and `git.rewind`, tried with
`banda call --copy`; (2) the dialog's line, tried in a trial.
