---
status: accepted
date: 2026-12-03
---

# A Task works in its Project's folder, or in a copy of its own

Every Task of a Project works in the Project's one folder. Two Agents at
work there change the same files: one breaks the other's build, a commit
takes in another's changes, and nobody can tell whose a change is. In this
repository a rule in `AGENTS.md` answers it, each Agent making a git
worktree by itself; Banda does not know of those folders, so the Diff, the
git Pane, Files and a terminal beside the Task stay on the Project's.
Earlier ADRs left "a worktree per Thread" for later (ADR 0026, decision 8;
ADR 0034, decision 11), and editing from a message reverts no files until
there is one (ADR 0027).

The evidence is in
[the research of 2026-12-03](../research/2026-12-03-a-folder-of-its-own-for-a-task.md):
every product isolates with git worktrees, half of them by default and
half on request; none isolates on a plain folder; and each that left the
cleanup out has an issue about disks. Banda's People are not all
developers, and many work on plain folders of documents, where a change
is expected at once in the folder they know.

Roma accepted six calls on 2026-12-03, which decisions 1 to 6 are. He
first agreed to Copies kept in Banda's data, then, the same day, to the
Person's Banda folder as decision 3 has it, and to the kernel knowing a
Project's Copies (decisions 7 and 8). It
serves [what we build](../what-we-build.md)'s principle 7, "Banda is an
adapter": one rule for every Harness, with no Harness's own worktree flag.

**Decision.**

1. **A Task works in its Project's folder, or in a Copy of its own.** A
   **Copy** is a folder made from the Project's, for one Task to work in
   apart. The Person sees that one choice, whatever makes the Copy, and
   the same three things after: look at its changes, take them, drop them.
   - **The Project's folder is the default**, as today. A Project says
     what its new Tasks start in (its settings); this repository's says a
     Copy, and the worktree rule leaves `AGENTS.md` once that works.
   - A new Task's start says which, in one quiet line under its phrase
     ("Works in banda's folder"), and that line is the button that
     changes it for this Task before it starts: variant A of
     [the mocks](../research/2026-12-03-a-folder-of-its-own-for-a-task/mocks/01-where-a-task-works.html),
     Roma's choice of 2026-12-03. Once it started, a Task in a Copy names
     it in its Pane's header, and so do the Panes beside it.

   _Amended 2026-12-29 by
   [ADR 0231](0231-new-is-one-page-and-says-what-starts-in-which-project-and-on-which-machine.md),
   decision 2: the line is in the Project's menu, and the box's row says
   "copy"._

2. **It is chosen as the Task starts, and it stays**, as its Harness
   does. Moving a Task that runs between the folder and a Copy comes
   later, if asked for.
3. **A Copy lives outside the Project's folder**, in the Person's Banda
   folder beside the scratch Projects: `~/Banda/copies/<project>/<name>`.
   No Copy is made inside a repository, and none in Banda's own data,
   which the fence hides from an Agent and whose path has spaces on
   macOS. Where the root is becomes a setting when someone asks.
4. **`.worktreeinclude` is taken as it is**: the file Claude Code, Codex
   and Conductor read at a repository's root, naming the ignored files a
   new Copy gets (`.env`). Banda adds no file of its own for this.
5. **Deleting a Task removes its Copy when nothing would be lost**: no
   uncommitted change, and no commit that is on no other branch or
   remote. Otherwise the Person is asked, and the folder stays unless
   they say it goes. Archiving removes nothing. A Copy whose Task is gone
   is found at the engine's start and treated the same way. Banda never
   removes work by a count or an age.
6. **A plain folder comes second, and undo before a Copy.** In a Project
   that is no git repository a Task works in the folder, and the choice
   says a Copy needs git here, for now. Undo of a turn's files, then a
   Copy by a copy-on-write clone where the disk has one, are ADRs of
   their own.

What follows is how decisions 1 to 5 are built, for a git repository.

7. **The kernel knows a Project's Copies, and a call may name one.**
   - A Project keeps its Copies: each one's ID, name, folder, branch, the
     commit it was made from, and when. `projects.copies` lists them.
   - A call carries its Project, and now may carry a Copy of it. With
     one, `call.project().folder()` is the Copy's folder. So git, Files
     and a terminal act in a Task's Copy with no parameter of their own,
     and `banda call --copy` drives each of them there.
   - An Agent's pass names its Task's Copy: its own calls act in its
     Copy, and the Project wall holds it there. It may read the
     Project's folder too.
   - A Copy is the Project's in everything else: its data, its log, its
     Tasks, its trust.
8. **Making and removing a Copy is a port, with git's worktree as its
   first adapter**, as an Environment is (ADR 0084). `make`, `remove`,
   and `lost`, which says what removing would lose. The adapter is in
   `platform/`, on `git-cli`; a clone of a plain folder is a second one
   later.
   - **Its branch** is new: `banda/<name>`. Its Agent may rename it.
   - **Its base** is the tip of the remote's default branch, fetched
     first; with no remote, or none in reach, the Project's HEAD. A
     picker comes later.
   - **Its name** is the Task's first words and four characters of its
     ID: `quiet-sounds-3f2a`.
   - It is made before the Task's first turn starts; a Task that could
     not get its Copy does not start, and says why.
9. **A Task keeps its Copy as it keeps its Harness**: written once as it
   starts, said in `thread.started`. A fork works where its source does.
   A Task with a Copy is not moved to another Project or machine yet.
10. **A Pane beside a Task is in the Task's Copy.** A Pane has its
    Project, and now its Copy; one opened in a Task's Group takes the
    Task's. The Diff, the git Pane, Files and a terminal then show the
    Copy, and their headers name it.

**Not now.**

- Moving between the folder and a Copy, and trying a Copy's changes in
  the Project's folder (Codex's Handoff, Conductor's Spotlight).
- A base picker, setup scripts, a port handed to each Copy.
- A Copy for a Harness's own sub-agents: Claude Code's make theirs
  inside the Task's folder already.

**Consequences.**

- ADR 0026, decision 8, and ADR 0034, decision 11, are carried out for
  git; ADR 0027's "revert files" still waits for decision 6's undo.
- A Copy has no `target` and no `node_modules`: its first build costs
  what a clone's does.
- The delete dialog's "Its messages and its worktree go" becomes true or
  is said otherwise, with step 2.

**Plan.** Each step is tried through `banda call` or in the window.

1. The kernel's Copies, the port and git's adapter, `projects.copies`,
   and a call's Copy.
2. A Task starts in a Copy: the agents App, the session's folder, the
   pass, deleting. The choice in the message box, after its mock.
3. The Panes beside a Task follow its Copy.
4. The Project's setting; this repository takes it, and `AGENTS.md`
   loses the worktree rule.
5. `.worktreeinclude`.
