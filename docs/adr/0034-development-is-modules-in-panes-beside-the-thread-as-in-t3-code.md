---
status: accepted
date: 2026-11-02
---

# Development is modules in Panes beside the Thread, as in T3 Code

T3 Code puts development beside the chat: a Diff, the Files, a pull
request and the ones linked to a thread, a side chat, and a panel with
the branch and Commit / Push / Create PR. Banda has only one turn's
changes (`agents.diff`, ADR 0010, decision 3). Earlier ADRs promised the
rest: worktrees "later" (ADR 0005), the sidebar parts `branch`, `pr` and
`diff` (ADR 0008), "the git modules, each a Pane of its own, come with
their ADR" (ADR 0024, decision 5). On 2026-11-02 Roma asked for them,
first to be discussed. This is that ADR.

**What T3 Code does** is in
`docs/research/2026-11-02-t3-code-development.md` (its source at
`ac8dce0`, 2026-11-02). In short:

- One right panel with tabs: Diff, Files, a file, a PR, the linked PRs, a
  side chat, a terminal, a browser. A thread details panel holds the
  branch, the worktree, the git actions and the changes.
- The Diff compares what the Person picks: "Changes" (the branch against
  a base), "Uncommitted", a turn, a commit. A comment on lines goes to the
  Agent as a chip in the composer, not to a server.
- A PR has Summary, Code and Timeline tabs, and merge, auto-merge, ready
  and draft. A thread keeps the PRs linked to it; the Agent links and
  watches them with tools; a watch wakes the Agent; a thread whose PR
  merged settles.
- A side chat is a hidden fork of the thread, `/side` or `/btw`, and
  "Bring back" hands its end to the main thread.
- A path in a reply opens the file at its line; a PR URL opens the PR.

**What Banda has.** Panes are placed by the workspaces engine
(`workspaces.open`, ADR 0025); an Agent opens a Pane with `open_pane`,
only of the kinds on `AGENT_KINDS` (ADR 0032, decision 3). The engine
knows no git but `git ls-files` for `@` (`agents.files`); a Space does
not know whether its folder is a repository; nothing calls `gh`; nothing
watches files. A Thread forks (ADR 0027), and the sidebar has Working and
Settled (ADR 0008).

**Decision.** Roma decided the points marked _decided_ on 2026-11-02;
the rest are our defaults, as T3 Code does, and stay Roma's to change.

1. **One ADR, built in steps, module by module** (_decided_). Each part is
   a module of its own, with its engine part, its Panes and its
   `module.toml` (ADR 0022), and each Pane opens in the Strip beside the
   Thread, as Banda has no panels inside a Pane:

   | Module | Panes | What it holds |
   | --- | --- | --- |
   | `git` | `git.diff`, rows in Thread details | status, refs, diffs, commit, push |
   | `files` | `files.tree`, `files.file` | the Space's files |
   | `pulls` | `pulls.pull`, `pulls.linked` | pull requests, through `gh` |
   | `agents` | `agents.thread`, as a side chat | the fork it is |

   The first is `git` (_decided_): the Diff is what comments, a PR's Code
   tab and a worktree later stand on, and it is nearest to what Banda has.

2. **One Diff Pane, `git.diff`, with what it compares** (_decided_). The
   research for it is `docs/research/2026-11-02-t3-code-git.md`; Roma's
   calls of 2026-11-02 after it are marked _decided_ below.
   - Its scopes, as T3 Code's: **Changes** (the branch and the work tree
     against a base, the default), **Uncommitted** (the work tree against
     `HEAD`), **Unstaged** (the work tree against the index) and **Staged**
     (the index against `HEAD`), as the Codex app's, **Commit** (one of
     the branch's commits: "No commits on this branch.") and **Turn** (what
     a turn of a Thread changed, the latest first).
   - It is drawn with `@pierre/diffs` and its tree with `@pierre/trees`, as
     T3 Code's (_decided_): stacked or split, line numbers, Shiki colours,
     sticky file headers, expand context, find, virtualised. Its colours
     are Banda's `added` and `removed`, mixed into the tile as T3 Code
     mixes them.
   - A big diff stays fast as T3 Code's: every file's header and `+N −M`
     at once, from `--numstat`, and past 120 KB the patches load a few
     files at a time as one scrolls.
   - **Stage, unstage and revert**, as the Codex app's (_decided_): a hunk,
     a file or the whole diff, from its header and the file's; revert asks
     first. T3 Code has none of them. Roma's calls of 2026-11-03: Unstaged
     stages and reverts, Staged unstages, the other scopes only show; a
     hunk's buttons float at its top right while the pointer is on it;
     revert always asks, in a popover, as it cannot be undone. A hunk is
     the lines the Diff drew: the engine diffs the file again with no
     context, takes every change in those lines (whitespace too, though
     the Diff hid it) and applies only those (`git apply --unidiff-zero`,
     `--cached` for the index), and changes nothing when the file's objects
     are no longer the patch's. A file is `add --all`, `reset` or
     `checkout`; an untracked file reverted is deleted.
   - The base, for Changes, is "Automatic" (where the branch left the
     default branch) or a ref picked from a list with search.
   - Its toolbar, as T3 Code's: refresh, expand or collapse all files,
     stacked or split, wrap lines, hide whitespace changes, show or hide
     the file tree. The tree is off in a Pane narrower than a Thread that
     holds its details card beside the messages (1352 px), as at half a
     screen, until the Person shows it; their choice stays with the Pane
     (2026-11-05).
   - **Turn comes from checkpoints, as T3 Code's** (_decided_). Before and
     after each turn the git engine snapshots the Space's work tree as a
     commit made through a temporary index (`add -A`, `write-tree`,
     `commit-tree -p HEAD`), kept under
     `refs/banda/checkpoints/<thread>/<turn>/{before,after}`; the Person's
     index, `HEAD` and branch are never touched. Turn N is the diff of its
     two snapshots, or of the first and the work tree while it runs, so it
     shows what the shell changed too, and Edit from here can later put
     files back (decision 11). A Thread's refs go with it, and a turn's as
     the Thread is rewound past it. Git hears the agents module's
     `turn.started`, `turn.ended` and `thread.rewound` as the kernel gives a
     module another's events (`ModuleSpace::react`); a turn asks its
     Harness nothing until every module reacting to the log has handled
     its start (`ModuleSpace::reacted`, at most 5 seconds), so the first
     snapshot is taken before the Agent changes a file. In a Space that is
     no repository, or for a turn with no snapshot, Turn comes from the
     tool calls as before: the agents engine answers `agents.changes
     { thread, turn }` with each file's text before and after. A snapshot
     holds only the Space's folder, so the files a turn's tool calls
     changed outside it, as in a worktree beside it, come from them too,
     after the snapshots' diff (2026-11-05: Turn showed nothing for an
     Agent working in a worktree).
   - **`agents.diff` goes.** "Changed files" under a turn opens `git.diff`
     on Turn, beside the Thread. A Pane kept as `agents.diff` opens as
     `git.diff` on its turn.
   - The diff view itself (a file's lines, the line diff, the file list)
     moves from the agents Pane to `app/ui`, so `git.diff`, `files.file`
     and `pulls.pull` draw changes the same way.
   - In a folder that is no repository, the git scopes say so: "This
     Space's folder is not a git repository." Turn stays.

3. **The git engine runs `git`.** It runs the `git` program in the Space's
   folder, with a time limit, as T3 Code does, and no library of its own.
   - Every call sets `GIT_OPTIONAL_LOCKS=0`, so reading never takes
     `index.lock` from the Person's own git; untracked files are diffed
     through a copied index; a few git programs run at once at most; git's
     words are read into a short reason, not shown raw, as they can hold
     credentials.
   - Reads: `git.status` (branch, upstream, ahead and behind, the changed
     files with `+N −M`, each untracked file of its own with its lines as
     added, the ones the Diff takes in; one is read again only when it
     changed), `git.diff { scope }`, `git.refs`, `git.commits`.
   - Commands: `git.act { action, message?, files?, branch? }`, a stream
     that commits, pushes or pulls, each step after the one before
     succeeded, as T3 Code's stacked action: it says each step, each hook
     as it begins (from git's trace2 events) and each line it prints, its
     credentials taken out, then how it ended. `git.switch { name }`,
     `git.branch { name, from? }`, `git.stage`, `git.unstage`,
     `git.revert` (a file or a hunk), `git.init`. Each says in a line what
     went wrong; a hook or a remote that stopped it says its last line.
   - A message left empty is written by a Harness in one short run, as T3
     Code's text model writes it (_decided_): from the staged diff, in the
     repository's style; with "Commit on new branch" it names the branch
     too. `git.prompt` says what the commit would take, as the Diff reads
     the work tree against `HEAD`; `agents.write` runs it on the Thread's Harness
     and model, at the least effort the Harness offers for it, in a
     session of its own, planning, refused whatever it asks, that the
     Thread does not show; a new Thread's, on the Harness it starts on.
     It is a stream that says the reply once; let go, it cancels the
     run and closes its session, so Stop stops it. A stream only because
     the kernel cannot cancel a call yet. `git.written` reads
     the reply into a subject of at most 72 characters, a body with no
     line saying who wrote it (`Co-Authored-By: …`, `Generated with …`:
     Roma's call of 2026-11-05; the prompt says so too) and a branch no
     branch has (`feature/…`, then `-2`).
   - The status follows the folder: a stream `git.watch` reads it again
     every few seconds while a Pane follows it, and says only what
     changed. A watcher on the folder can replace the polling later.

4. **Thread details: a card in the Thread, as T3 Code's** (_decided_).
   Not a Pane of its own: a quiet card at the top right of the Thread
   Pane, shown and hidden from the Thread's header and with a key, its
   rows given by modules (git now, `pulls` after), as the Changes card of
   Claude Code's desktop app is.
   _Amended 2026-12-16 for the new window, by Roma's choices of 2026-12-10
   (#2742, rows 45, 47 and 48): what a module gives is a section with a
   name, its main fact and a fold, the same for every Task; git's is
   Changes. The card looks as the composer does, with no shadow, and goes
   down to its bottom line at most. The Person puts the sections in order
   and hides some, the same for every Task (row 50, #3835): `[details]` in
   `agents.toml`, which is theirs on each of their devices._
   - **Branch:** the branch, with search over local and remote ones,
     "Create branch …" and "Copy branch name"; ahead and behind.
   - **The main button** follows the state, as T3 Code's eleven rules:
     `Commit`, `Commit & push`, `Commit, push & PR`, `Push`, `Push & create
     PR`, `Create PR`, `Pull`, `Publish repository`, `Initialize Git`. It
     runs the whole chain at once, every file, the message written for it;
     in a new Thread, whose changes are none of its making, it is
     `Commit…` and opens the dialog first. Disabled, it says why on
     hover. Its progress is in the button: the step ("Claude is
     writing the message…", with Stop, which ends the run with nothing
     committed and no error), a hook's last line, a timer, then ✓ for
     ten seconds; an error stays in the card, above the button, till it
     is closed. A commit, push or pull that ends with no card of its
     Space in sight (hidden, in a closed popover, or its Thread off
     screen) is a toast too, through `notifications.tell`, which tells
     nothing while the card's Thread is on screen: how it went, or why
     it failed (2026-11-05). The Thread Pane says whose card is drawn
     (`showDetails`). A run
     is the Space's, not a card's: a card shown again finds it where it
     is, and as a command of git's ends, `git.watch` reads the status
     again at once.
   - **`▾`:** Commit (a dialog, "Commit to <branch>": each file with its
     checkbox and `+N −M`, the message, "Commit on new branch", and
     "Commit N files"), Push, Create PR. The dialog's message may be the
     Person's; left empty, the Harness writes it, for the files taken
     only, as its label says ("Message (optional) — Codex writes it").
     What cannot run says why: a menu item on hover, the dialog above
     its buttons. The branch picker searches the list it
     read as it opened, and asks git only when that list was full (100
     of here's or of remotes'); its keys move the choice, Enter takes it,
     and words no branch has make "Create branch …" the one Enter takes.
   - **On the default branch** Push and PR ask first, "You're on main":
     Cancel, "Push to main", or "New branch & push", the branch named for
     the change (2026-11-05, Roma's words for T3 Code's Abort and "Check
     out feature branch & continue"); commits made already have no change
     to name one for, so their Push asks only Cancel or "Push to main".
   - **Changes `· N files +N −M`**: what a commit would take, new files
     and their lines too, and it opens `git.diff` on Uncommitted; none
     when nothing is uncommitted. _Changed_ on 2026-11-05 from the
     branch's Changes, which left new files out of its count.
   - **The Agent hears what the card did.** The card names its Thread
     to `git.act`, `git.switch` and `git.branch`; as each step is done
     (a commit, then its push), git says what it changed in its fact
     `git.acted { thread, notice }`, so a commit whose push failed is
     told too. The agents module hears it and posts a notice in the
     Thread: a quiet line there, which the Agent reads before its next
     message, as `Committed 2 files on main: “Add multiply” (a1b2c3d).`
     It starts no turn; every turn of the message that took it sends it
     again, as one tried again, and a slash command the Harness runs
     leaves it for the next (2026-11-05: an Agent took a commit from the
     card for someone else's).
   - Roma's calls of 2026-11-03: the card is open when a Thread starts,
     as T3 Code's, and the header's button and its key hide it; an empty
     message is written by the Thread's own Harness, in a short run of its
     own that the Thread does not show; a setting for another model comes
     later, as T3 Code's "Source control writer".
   - Outside the card, as T3 Code: two keys, no git rows of the Banda
     menu's own (T3 Code's palette has none). Alt+D, as its Mod+D, shows
     the focused Pane's Space's Diff on Changes beside it, the one shown
     if there is, and on the Diff hides it. Alt+Shift+G, as its
     Mod+Shift+G, opens the branch picker of the focused Thread's card,
     the card shown first. As every action, both are in the Banda menu
     and its key sheet, under Git. _Changed_ on 2026-11-04 from Diff,
     Commit, Push and Switch branch rows in the menu: Roma's call, as T3
     Code.

   A module then needs a way to add rows to another module's Pane; it
   comes with this decision, and `pulls` uses it for the PR rows: a
   module's `threadDetails` (`@banda/ui/module`), each a component drawn
   in a section of the card, handed to the Thread Pane by its frame. The
   card's button goes in the header the frame draws (`InHeader`). It is at
   the top right when the Thread holds it beside the messages (768 px and
   280 px each side), else in a popover under its button.

5. **`files`: the tree and a file, read-only at first.**
   - `files.tree`: the Space's files, with search, refresh, expand and
     collapse; a file's menu has "Copy path" and "Add to chat" (as an `@`
     chip in the focused Thread's composer).
   - `files.file`: a file with its lines numbered and coloured (Shiki, as
     the composer's code), opened at a line; markdown and images rendered.
     Editing, with saving as one types, comes later.
   - `agents.files`' listing moves to `files`, and `@` asks it there.

6. **`pulls`: GitHub through `gh` at first.**
   - The engine runs `gh`, signed in as the Person is; other hosts later.
   - `pulls.pull`: Summary (description, reviewers, labels, checks,
     comments), Code (its diff by commit, in the shared view), Timeline.
     Its actions: merge (merge, squash or rebase, asked once more), enable
     or disable auto-merge, ready for review, convert to draft, close,
     reopen. Review (approve, request changes) and the Agent-written Guide
     come later.
   - `pulls.linked`: the PRs linked to a Thread, with where each came from
     ("Linked by you", "Created from this Thread", "Linked by the Agent"),
     and Watch / Stop watching, Unlink.
   - A Thread's links: the Person pastes a URL or `#42`; Create PR in
     Thread details links what it made; the Agent links with tools, as T3
     Code's: `link_pull_request`, `unlink_pull_request`,
     `list_thread_pull_requests`, `watch_pull_request`,
     `unwatch_pull_request`.
   - A watch reads a PR every two minutes and, when its checks fail or
     pass, a comment or review comes, or it conflicts, sends the Thread a
     message saying so, as T3 Code does. It ends on merge or close.
   - A Thread whose linked PRs all ended, the last merged, settles
     (ADR 0008), unless it is working or asks something.
   - A Thread's row in the sidebar shows its PR's number (`+N` for more):
     the sidebar part `pr` of ADR 0008. A module then needs a way to add
     a part to another module's rows; that comes with this step.

7. **Links in replies open Panes.** A path in a reply (`src/a.ts:12`)
   becomes a link that opens `files.file` at that line; a PR URL opens
   `pulls.pull`. With a modifier key they open outside Banda: the system
   browser, or the file in the Person's editor.

8. **One way to open, beside the Thread.** A link, the Banda menu, the
   CLI and an Agent all open through `workspaces.open`. A Pane a Thread
   opens goes in the column right of the Thread's Pane (ADR 0029,
   decision 4, built here for every kind). `git.diff`, `files.file` and
   `pulls.pull` join `AGENT_KINDS`: they show and run nothing. `pulls.linked`
   does not, as its buttons act as the Person.

9. **A comment on lines goes to the Agent.** In `git.diff`, `files.file`
   and a PR's Code tab, lines picked and "Add a comment…" put a chip in
   the Thread's composer (the path, the lines and the words), sent with
   the next message, as T3 Code's review comments are. Nothing is kept
   on a server.

10. **A side chat is a fork beside its Thread.** `/side [words]` or `/btw`
    forks the Thread at its latest reply (ADR 0027) into a Thread marked
    as its side chat: hidden from the sidebar's lists, opened beside it,
    in the same folder, asking before it changes files. Its first message
    carries a digest of the Thread. "Bring back" puts what it ended with
    into the Thread's next message.

    _2026-12-21, Roma, «Вкладка рядом с чатом», «Да, когда я прошу»,
    «Итог по кнопке» — see [ADR 0209](0209-a-side-chat-knows-its-task-and-the-task-hears-none-of-it.md)._

11. **Not now.**
    - A worktree per Thread (_decided_: later): it changes a Thread's
      folder and what deleting a Thread removes, and gets its own ADR.
    - Reverting files with Edit from here; it needs checkpoints of the
      files, as T3 Code's are, in a worktree of the Thread's own.
    - Panes that open by themselves after a turn or once a PR is linked
      (off by default in T3 Code).
    - Editing files, hosts other than GitHub, a PR's review and Guide, a
      terminal tied to a Thread.

## Steps

Each a PR, tried in the window, with `/simplify` before it:

1. **The Diff.** The `git` module and its runner; `git.status`, `git.diff`,
   `git.refs` and `git.commits`; `git.diff` on `@pierre/diffs` with
   Changes, Uncommitted, Staged and Commit, and Turn from `agents.changes`;
   "Changed files" opens `git.diff`; `agents.diff` goes.
2. **Turns from checkpoints.** The snapshots before and after each turn,
   Turn from them in a repository, the refs gone with their Thread.
3. **Stage, unstage and revert** in `git.diff`.
4. **Thread details and the main button**, in four PRs: (a) the git
   commands and `git.watch`; (b) the message a Harness writes; (c) the
   card, the way a module adds rows to it, the branch, the main button
   and its dialogs; (d) Alt+D and Alt+Shift+G, as T3 Code's keys.
5. **Files.** `files.tree`, `files.file`, paths in replies as links,
   `agents.files` moved.
6. **A pull request.** `pulls` on `gh`, `pulls.pull`, Create PR from
   Thread details, PR URLs in replies as links.
7. **A Thread's pull requests.** `pulls.linked`, the Agent's tools, the
   watch, settling on merge, the PR on the sidebar row.
8. **Comments to the Agent**, from the Diff, a file and a PR's Code tab.
9. **Side chat.**

## Consequences

- Banda gets three modules, and with them the first engine part that runs
  `git` and `gh` as the Person; their commands need the Write right, and
  an Agent reaches them only through the Panes and tools named here.
- `agents.diff` goes from the contract and from `AGENT_KINDS`; a Pane kept
  with it opens again as `git.diff`.
- The diff view leaves the agents Pane for `app/ui`, drawn by
  `@pierre/diffs`.
- A repository Space gets Banda's checkpoint refs under `refs/banda/`.
- The sidebar learns parts from another module (decision 6), which ADR
  0008's `branch` and `diff` can use after.
