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
it. A Copy is a worktree in the folder the kernel names, on a new branch
`banda/<name>`, from the tip of the default branch as its primary remote
has it here, else from `HEAD`; it fetches nothing. What removing one
would lose is its files changed or new and not committed, ignored ones
left out, and its commits on no other branch and no remote. Removing
takes the folder, and its branch when no commit is only there. Making
and removing run as the Person's own git, hooks and filters and all;
reading what would be lost is Banda's own bookkeeping. A Project whose
folder is no repository's top, or whose repository has no commit, gets
none, and is told why.

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0034](../../docs/adr/0034-development-is-modules-in-panes-beside-the-thread-as-in-t3-code.md): Development is modules in Panes beside the Thread, as in T3 Code
- [ADR 0116](../../docs/adr/0116-a-thread-moves-to-a-project-on-another-machine-and-the-device-carries-it.md): A Thread moves to a Project on another machine, and the device carries it

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
