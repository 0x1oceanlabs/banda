# Git

`apps/git`, an App. The Project's folder as git sees it: its branch, its
changes, and the diff against a base, the last commit or the index; it
stages, unstages and reverts them, commits, pushes and pulls, and switches
and makes branches.

A link to a commit or a compare of two commits on github.com opens the
Diff in that scope (ADR 0154, decisions 4 and 7): the module claims those
addresses (`pane/src/code.ts`) of a repository one of the folder's
remotes is (`git.repos`), and leaves another's to the browser. A commit
the folder lacks is fetched from that remote, as Banda's own git and not
the Person's (`Repo::commits_from`), but for one who only reads, whose
reads fetch nothing. A pull request's Code tab is such a
compare. A SHA written bare in a reply, short or whole, is such a link
where the folder has that commit and a remote on github.com
(`git.named`, the claim's `names`; ADR 0154, decision 1). A commit not
pushed yet has that address too: it opens in the Diff here, and on
GitHub only once it is there.

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its contract.
- **`pane/`**, its part in the page: one `defineModule` in
  `pane/src/index.ts`, with its Panes, actions and widgets.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## One who only reads

`Repo::find_for` says how much of the repository a call reads: the whole,
or for one who only reads, the Project's folder, where the repository is
larger. `git.status`, `git.watch`, `git.diff` and `git.contents` go by it,
and fetch nothing for them.

## A staged commit

The Changes row opens Next commit in the Diff. It reads Staged and
Unstaged together, including whitespace. Each file shows both patches
in index line order. A checkbox stages or unstages through the same calls
as those scopes. `pane/src/selection.ts` pairs each checkbox with its
request and each preview with its hunk. A partial file's control stages
what remains. The index owns the selection. The message can be left to
the Thread's Harness.

A full Staged `git.diff` with changes gives the selection a name (ADR
0201). Pass `files: { staged }` to both `git.prompt` and `git.act`.
They compare the index with HEAD again and refuse a different selection.
The Diff reads a snapshot of the index. The commit checks and uses a
fresh snapshot, leaving changes staged by another Git process intact. An array still takes whole paths and
omitting `files` still takes the whole work tree.

## A Project's Copies

`engine/src/copy.rs` is git as what makes a Project's Copies (ADR 0145,
decision 8): `Worktrees`, the kernel's `Copier`, which the engine gives
it.

- **Grouping.** For a repository root the adapter reads the fetch URL of
  `origin` locally. Its key is a digest of host, nonstandard port and
  repository path, omitting HTTP credentials and the usual `.git`
  suffix. GitHub owner and repository names fold case. Hosted Git SSH
  and HTTPS addresses can match. Personal SSH accounts keep the user
  and distinguish home-relative paths from absolute paths. Local paths,
  loopback hosts and an implicit user's relative paths give no key.
  Ambiguous SSH paths, including home aliases and scp paths with
  `..`, are left separate.
  The adapter names the local inputs to watch, including a linked
  worktree's shared config. The paths come from the worktree's own
  metadata even when the config is temporarily unreadable. Changing
  or removing `origin` refreshes the open Projects without a fetch.
- **Making one.** A worktree in the folder the kernel names, on a new
  branch `banda/<name>`, from the tip of the default branch on its
  primary remote: fetched first, as the Person's own git fetches, for 20
  seconds at most, and as it is here when the remote is out of reach;
  with no remote, from `HEAD`. The branch follows the remote's one, as
  `git worktree add -b` from it sets, so a diff from its upstream is the
  Copy's own work. `git.status` says no upstream for it, and `git.pull`
  that it is pushed nowhere yet, until a push gives it one under its own
  name (`Repo::follows_own`, the
  one rule the push follows too). `git.watch` fetches that base all the
  same, by the branch's config, so it moves on with the remote (#2292). A bare `git push` there stops, as git
  says, where `push.default` is `simple`. When git fails, neither the folder nor
  the branch stays, so the name can be tried again; a worktree made whole
  whose checkout's hook failed is a Copy. A branch of its name there
  already, as one a Copy removed by hand or a Task moved away leaves with
  its commits, is never the Copy's: the Copy is refused before git runs,
  and that branch stays. A Task that comes back in a Copy takes a name
  whose branch is free (`folder.rs`, `free_name`).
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
- **Making one again.** A Copy whose folder was removed by hand is made
  again in the same place (`Repo::copy_again`), on the branch git last
  saw checked out there, as one an Agent renamed, else the one it was
  made with: git forgets the folders that are gone (`worktree prune`)
  and checks that branch out there, with its ignored files. What was
  committed comes back; with no such branch, it is refused. When git
  fails only what it made goes, and a folder put back meanwhile stays.
- Making and removing run as the Person's own git, hooks and filters and
  all; reading what would be lost is Banda's own bookkeeping.
- A Project whose folder is no repository's top, or whose repository has
  no commit, or a machine with no Git, gets none, and is told why:
  `Worktrees::takes` says so before anyone asks for one, as `invalid`,
  which a new Task's start shows (`projects.may_copy`).

A backup, a checkpoint and a diff with the untracked files each write
with an index of the engine's own, a copy of the Person's
(`index::own_index`). A copy of it that fails refuses with its step,
its path and the system's error; its `git rev-parse` or `git
update-index` that fails for no reason the App words, with git's stderr
whole (a reason it words keeps its words); and one that did not start,
with the system's error (#2607), but where there is no Git.
Elsewhere a git that did not start (`Reason::DidNotStart`) says the
App's words for any failure, and the system's error to the log alone.
One of Banda's own that did not start as the engine's machine has no
Git, or only macOS's stub (`Reason::NotInstalled`), says "No history:
Git is not installed.": `git.status` as a lasting problem with
`set_up`, which the window offers Agent setup for, and a Copy's start
as `invalid` (#3361).

A Project's file carries its folder as a git bundle (ADR 0184, decision
2; `backup.rs`, `Copier::bundle` and `unbundle`; its header says the
whole of it):

- `bundle` writes, with an index of its own, one commit on `HEAD` of the
  work tree as it is: files changed and new, those git ignores, as
  `.env`, and work under a `filter` as its bytes are. It and every stash
  have refs of their own under `refs/banda/backup/` while
  `git bundle --all` writes every ref, and only then: the Person's index,
  refs and files are left as they were, and a ref there a backup that
  died left is swept as the next begins. A folder git ignores whole, an
  ignored file over 100 MB (`TOO_BIG`), a repository inside, a submodule
  or not, and a committed file Git LFS keeps stay out, each named by its
  path in the answer. An LFS file whose bytes hash to the `oid` its
  pointer in `HEAD` names is unchanged and goes as that pointer, in the
  mode the work gave it: this engine runs no filter, and git, where its
  index entry is stale or racy, reads those bytes as a change. A file
  this engine cannot read is named too, and goes as `HEAD` has it, if it
  has it, and not as the index has it. An ignored
  file gone before it is added is passed over.
- `unbundle` makes a repository of the same object format in the folder
  the kernel names, and never in one around it; takes every ref by
  `git bundle unbundle`, as a Thread's move does, but a backup's own;
  adds the remotes and the stashes, checks the branch out and lays the
  snapshot on the work tree with no LFS smudge, leaving the index at
  `HEAD`: the work not committed is work not committed again.
- Each Copy goes too: `bundle` takes its work by the same snapshot, a
  Copy whose work it cannot take staying out. `unbundle` puts each one's
  snapshot on the branch `banda/<name>-restored-<its snapshot>`, so its
  work is there also where the engine ends before it is made.
  `unbundle_copy` adds its worktree in the folder the kernel names, on its
  branch or detached at its `HEAD`, lays its snapshot so and moves that
  branch to `banda/<name>-laid-<its snapshot>`. One not made leaves its
  folder as it was, and its work on that branch.
- Its Task's next turn makes such a Copy again on its branch
  (`Copier::again`), and `laid_again` lays that kept work on it and moves
  the branch so too: only in a folder made just then, unchanged, at the
  commit that work was on. Any other keeps the branch, the Person's to
  merge, and says so in the engine's log.
- A laid Copy's branch goes at an engine's start, as its Project opens
  (`sweep_laid`), once an earlier run laid it half an hour ago or more,
  by when its worktree was made: the time a system takes to write out
  what it holds back. Only where the Copy holds that work: each of its
  files as it was laid, held against the Copy by an index of its own, or
  changed half an hour after the lay or later, which no power cut then
  did. One left empty, cut short or not there since keeps its branch,
  said in the engine's log. So does a Copy removed, whose commits that
  branch may be the last to hold (#4897).

A turn's checkpoints are of the folder its Thread works in: its Copy,
when its start names one (`checkpoint.rs`, which hears `thread.started`
for it); their refs are the repository's, which every Copy of it shares.
A Diff whose args name a Copy asks all it asks in that Copy
(`Engine.in`), as the one a Task in a Copy opens beside itself, and the
one its Agent opens (`open_pane`), whose Copy the workspaces name. An
Agent's Diff names a scope the Diff knows, or `open_pane` refuses it
and says which it may give (`diff_opens`, #486), as one it could not
show broke for the Person while the Agent heard it opened.

A Copy's files go back to how they were as a turn of its Task began
(ADR 0153; `rewind.rs`), for "Edit from here" with its files:
`git.rewindable { thread, turn }` says how many files differ from the
turn's checkpoint "before", or none where there is no checkpoint, and
`git.rewind` makes the work tree what the checkpoint holds.

- Both are asked in the Copy (`copy` in the call), and refuse a call in
  none and a Thread that did not start in that Copy. `git.rewind`
  refuses while a turn runs in that Copy, of its Thread or of a fork
  that works there too, asked once it holds the repository.
- A file changed or removed since is written as it was, through an index
  of the engine's own; then each made since goes, with the folders it
  leaves empty, read again once the rules of what git ignores are back
  as they were. So a file ignored as the turn began, which no checkpoint
  holds, is not taken for one made since.
- `HEAD`, the branch and the Person's index stay, and so does what a
  checkpoint does not hold: the files git ignores, and those a filter
  driver cleans now, as Git LFS's. It cannot be undone.
- A file made since that cannot be removed refuses it: the rest went
  back, and it may be asked again. With more new files than a checkpoint
  takes in, both refuse and say so.
- The window asks `git.rewind` before `agents.rewind`, whose fact lets
  the checkpoints go.

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0034](../../docs/adr/0034-development-is-modules-in-panes-beside-the-thread-as-in-t3-code.md): Development is modules in Panes beside the Thread, as in T3 Code
- [ADR 0116](../../docs/adr/0116-a-thread-moves-to-a-project-on-another-machine-and-the-device-carries-it.md): A Thread moves to a Project on another machine, and the device carries it

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
