# A folder of its own for a Task

Research, 2026-12-03, for Roma's question: how do Claude Code, T3 Code and
the others give parallel Agents their own files, and what of it fits
Banda, whose People are not all developers and often work on plain
folders of documents. It serves [what we build](../what-we-build.md)'s
principle 7 ("Banda is an adapter") and the roadmap's "a worktree per
Thread: later" (ADR 0034, decision 11; ADR 0026, decision 8). It decides
nothing: an ADR does, after Roma chooses.

Evidence comes in three kinds, each marked:

- **Code**: a path in this repository at `6b86b5b2`, or in T3 Code's
  repository (`main`, read 2026-12-03).
- **Run**: a command run on 2026-12-03 on devbox (Ubuntu 26.04, ext4).
- **Source**: a page on the web, accessed 2026-12-03.

Two Agents gathered the outside facts from the pages and the source named
here. What they could not check is under [Not checked](#7-not-checked).
Nothing ran on macOS or Windows.

## 1. Where Banda stands

- **A Task works in its Project's folder.** A session opens on
  `project.folder()` (Code: `apps/agents/engine/src/live.rs:341`,
  `acp/opening.rs:163`), and a Harness's process starts there
  (`platform/harnesses/engine/src/list.rs:351`). Every Task of a Project
  shares that folder, and so do the Panes beside it: Diff, git, Files, a
  terminal.
- **A Task has no worktree of its own**, said in code twice (Code:
  `apps/agents/engine/src/deleting.rs:8`, `to_project.rs:14`), and
  deleting one removes no folder. The delete dialog says otherwise: "Its
  messages and its worktree go" (`client/web/src/sidebar/list/CardMenu.tsx:399`).
- **Agents make worktrees themselves**, by this repository's `AGENTS.md`
  (`../banda-worktrees/<slug>`). Banda does not know of them. The Diff's
  Turn tab still shows their changes, from the turn's tool calls (ADR
  0034, decision 3, 2026-11-05); "Changes" and "Uncommitted" compare in
  the Project's folder.
- **Editing from a message does not revert files** (ADR 0027): that waits
  for checkpoints "in a worktree of the Thread's own".
- **Run:** a worktree of Banda takes 0.3 s and 51 MB (`git worktree add
  --detach`, 189 MB checkout without `target` and `node_modules`). The
  build folders are what costs: `target` and `node_modules` are made again
  in each.
- **Run:** devbox's disks are ext4, where a copy-on-write clone is
  refused (`cp --reflink=always`: "Operation not supported").

## 2. Claude Code and Codex

Both isolate with git worktrees only, and both leave it to the Person to
ask for one.

| | Claude Code | Codex app |
|---|---|---|
| Asked for | `--worktree`, a toggle under the desktop's prompt box; off by default | Local or Worktree, per chat |
| Where | `<repo>/.claude/worktrees/<name>` | `$CODEX_HOME/worktrees`, outside the repo |
| Branch | a new `worktree-<name>` | none: detached HEAD, a branch on request |
| Base | the remote's default branch, fetched; or local HEAD | the branch the Person picks; the current one brings its uncommitted changes |
| Ignored files | `.worktreeinclude` at the repo's root copies those it names | the same file, and setup scripts in `.codex/` |
| Work comes back | a branch, a PR | Handoff moves the chat and its code between Local and Worktree; or a branch, a PR |
| Cleanup | asks on exit; removes by itself only what is clean | keeps the 15 latest, and snapshots one before removing it |
| No git | an error, unless a `WorktreeCreate` hook makes the folder | works in the folder itself |
| Undo | a checkpoint per prompt of files its edit tools changed, with no git; not what Bash changed | per-turn undo removed; the review pane reverts hunks |

- Claude Code blocks Edit and Write to the main checkout from a worktree
  session; a `cp` there is not caught.
- Its sub-agents take `isolation: worktree`, in the same place; nothing
  merges back by itself.
- Its `WorktreeCreate` and `WorktreeRemove` hooks replace git whole: the
  hook prints the folder it made.
- Cowork, for people who do not code: the Person connects folders, the
  Agent edits them in place, and nothing is versioned.

Source: code.claude.com/docs/en/worktrees, /hooks, /desktop,
/checkpointing; support.claude.com/en/articles/13345190;
learn.chatgpt.com/docs/environments/git-worktrees;
github.com/openai/codex `codex-rs/features/src/lib.rs`.

## 3. T3 Code

Code, `pingdotgg/t3code`:

- **A choice per thread:** the project's checkout ("local") or a new
  worktree; the default is a setting, by project, then environment, then
  `t3.json` (`packages/shared/src/projectSettings.ts`).
- **Where:** `<T3 data>/worktrees/<repo>/<branch>-<hash>`, outside the
  repo (`apps/server/src/vcs/GitVcsDriverCore.ts`, `createWorktree`).
- **Branch:** a temporary `t3/<8 hex>` at once, renamed to a name a model
  writes meanwhile (`ThreadLaunchService.ts`).
- **Base:** picked per thread, fetched from its remote first.
- **Setup:** `t3.json` scripts with `runOnWorktreeCreate`; the Agent
  starts at once or waits for them. No copy of ignored files was found.
  A macOS beta clones new worktrees copy-on-write from a local cache.
- **Delete:** nothing goes by default. "Delete worktrees with deleted
  threads" is a setting; rules by age, merged PR or no commits are another,
  and neither removes one that is shared or has uncommitted work.
- **Checkpoints:** hidden refs per turn. "Revert files too" is offered
  only in a worktree no other thread shares.
- **No git:** it works in the folder, with no checkpoints, diff or
  branch. A thread with no project gets a scratch folder.

## 4. The others

| Tool | Unit | On by default | Work comes back | No git |
|---|---|---|---|---|
| Conductor | worktree and branch | yes | PR; "Spotlight" checks it out in the repo's root to try | not found |
| Crystal (ended 2026-02) | worktree and branch | yes | rebase and merge, or squash | ran `git init` for the Person |
| Vibe Kanban | worktree and branch | yes | PR | needs git |
| Cursor | worktree; a cloud VM | no | `/apply-worktree` into the main checkout; PR | not found |
| Zed | worktree, detached | no | plain git | not found |
| Sculptor | a container with a clone | yes | "Pairing Mode" syncs to the local repo | not found |
| Jules | a cloud VM | yes | a branch or a PR | needs GitHub |
| Claude Squad | worktree and branch | yes | push | refuses |
| Emdash | worktree and branch | yes, can be off | PR | not found |

Source: conductor.build/docs; github.com/stravu/crystal;
vibekanban.com/docs; zed.dev/docs/ai/parallel-agents;
imbue.com/blog/containers; jules.google/docs; emdash.com/docs.

**No product found isolates parallel Agents on a plain folder.** The
nearest run `git init` for the Person (Crystal, Paradev) or give a scratch
folder (T3 Code).

## 5. Without git

| Way | Gives | Limits | Used by |
|---|---|---|---|
| Copy-on-write clone of the folder | a copy of its own that shares its blocks | one volume; APFS, btrfs and XFS have it, ext4 and NTFS do not, Windows only on ReFS and Dev Drive; nothing brings the changes back | uv, bun, pnpm; T3's fast checkout |
| Overlay filesystem | a base read-only, the changes apart | Linux only; the base must not change meanwhile | AgentFS |
| Filesystem snapshot | undo | a whole volume, not a folder | none found |
| jj workspaces | a copy of its own | needs a jj repository | small tools |
| A git repository kept outside the folder | undo | slow and large on big folders (Cline: about 90 s a turn reported; Roo: 40 GB reported) | Cline, Roo, Gemini CLI, opencode |
| A history of each edit | undo | only what the edit tools changed | Claude Code, Cursor |

Source: man 2 clonefile; man 2 ioctl_ficlonerange;
learn.microsoft.com/windows/dev-drive; docs.kernel.org/filesystems/overlayfs.html;
docs.cline.bot/features/checkpoints; github.com/cline/cline issue 13131.

## 6. What people complain of

- **Ignored files are missing** (`.env`): `.worktreeinclude` (Claude Code,
  Codex, Conductor) or a list of files to copy (Vibe Kanban, Emdash).
- **Dependencies are installed again** in each: setup scripts; T3 can hold
  the Agent until they end.
- **Ports clash** between dev servers: only Conductor and Emdash hand a
  port out.
- **Disk:** 140 GB over 22 worktrees reported for Cursor, 9.4 GB a
  worktree for Claude Code. Answered by a cap (Codex, Cursor) or rules
  (T3).
- **Stale worktrees and branches pile up** (anthropics/claude-code#26725,
  openai/codex#54891).
- **A branch cannot be checked out twice:** Codex and Zed work detached.
- **Trying it where the Person works:** Conductor's Spotlight, Codex's
  Handoff, Cursor's `/apply-worktree`, Sculptor's Pairing Mode.
- **What is shared beyond files** stays shared: a database, Docker's
  names.

## 7. Not checked

- T3 Code: its built-in default mode, what becomes of a branch as its
  thread is deleted.
- Cursor: its documentation now redirects to another site; its path and
  cap come from second-hand pages.
- Sculptor's details; whether Cline's and Gemini CLI's checkpoints work
  with no `.git`.
- How long a copy-on-write clone of a large folder takes: no measure
  found, and none run, as ext4 has none.
- macOS and Windows: nothing ran there.
- Whether Claude Code keeps a session that starts in a folder Banda made
  as it keeps one in the Project's: to try before an ADR's first step.

## 8. What follows for Banda

Not decisions: what the evidence allows.

1. **Banda can give any Harness a folder.** It already says where a
   session opens. It needs no Harness's own worktree flag, so one rule
   serves Claude Code, Codex and any ACP agent.
2. **One question, two answers, as everywhere:** a Task works in the
   Project's folder, or in a copy of its own. Half of the products make
   the copy by default, half on request; those built for many parallel
   Agents make it by default.
3. **Git is the only way that also brings work back**: a branch, a diff,
   a merge, a PR. For a plain folder nothing found does it: a clone gives
   the copy, and Banda would have to compare and apply the changes
   itself.
4. **Undo is a separate thing from a copy.** People who work on documents
   ask first for "put it back as it was"; T3 Code and Conductor keep a
   snapshot per turn in git, Claude Code a history of edits with no git.
5. **`.worktreeinclude` is shared by Claude Code, Codex and Conductor**:
   a name to take, not to invent again.
6. **Cleanup needs a rule from the first day**: every product that left
   it out has an issue about disks.
