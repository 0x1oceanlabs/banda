# Git

`apps/git`, an App. The Project's folder as git sees it: its branch, its
changes, and the diff against a base, the last commit or the index; it
stages, unstages and reverts them, commits, pushes and pulls, and switches
and makes branches.

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its contract.
- **`pane/`**, its part in the page: one `defineModule` in
  `pane/src/index.ts`, with its Panes, actions and widgets.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## A Project's Copies

`engine/src/copy.rs` is git as what makes a Project's Copies (ADR 0145,
decision 8): `Worktrees`, the kernel's `Copier`, which the engine gives
it.

- **Making one.** A worktree in the folder the kernel names, on a new
  branch `banda/<name>`, from the tip of the default branch on its
  primary remote: fetched first, as the Person's own git fetches, for 20
  seconds at most, and as it is here when the remote is out of reach;
  with no remote, from `HEAD`. When git fails, neither the folder nor the
  branch stays, so the name can be tried again; a worktree made whole
  whose checkout's hook failed is a Copy.
- **Its ignored files.** What git ignores is in no checkout, so a new
  Copy takes from the repository's own folder the files
  `.worktreeinclude` at its top names (ADR 0145, decision 4): the file
  Claude Code, Codex and Conductor read, in `.gitignore`'s syntax, as
  `.env*`. Only a file that matches it and that git ignores, in the
  repository's folder and in the Copy, goes: one the Copy's own checkout
  does not ignore would read as work there. Nothing in the Copy is
  written over, a link is passed by and none is written through, a file
  over 16 MiB stays, and at most 1000 files go, the nearest the top
  first.
- **What removing one would lose.** Its files changed or new and not
  committed, ignored ones left out; and the commits of what it has
  checked out, and of the branch made with it, that are on no other
  branch and no remote. A folder that is there and no git's any more
  cannot be told, and that is refused.
- **Removing one.** Without `all`, git itself refuses a folder with
  changes. The branch made with it goes when no commit is only on it,
  and with `all` whatever is on it. No other branch is touched: one the
  Copy was switched or renamed to stays. A Copy whose link to its
  repository broke goes only with `all`.
- Making and removing run as the Person's own git, hooks and filters and
  all; reading what would be lost is Banda's own bookkeeping.
- A Project whose folder is no repository's top, or whose repository has
  no commit, gets none, and is told why: `Worktrees::takes` says so
  before anyone asks for one, as `invalid`, which a new Task's start
  shows (`projects.may_copy`).

A turn's checkpoints are of the folder its Thread works in: its Copy,
when its start names one (`checkpoint.rs`, which hears `thread.started`
for it); their refs are the repository's, which every Copy of it shares.
A Diff whose args name a Copy asks all it asks in that Copy
(`Engine.in`), as the one a Task in a Copy opens beside itself.

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0034](../../docs/adr/0034-development-is-modules-in-panes-beside-the-thread-as-in-t3-code.md): Development is modules in Panes beside the Thread, as in T3 Code
- [ADR 0116](../../docs/adr/0116-a-thread-moves-to-a-project-on-another-machine-and-the-device-carries-it.md): A Thread moves to a Project on another machine, and the device carries it

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
