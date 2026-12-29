# Pull requests

`apps/pulls`, an App. The GitHub pull requests linked to a Project's Threads
(ADR 0076): Create PR's, an Agent's own `gh pr create`, its tools' and the
Person's. It reads them through `gh`, one reader for the Project while
something follows it, and works out what each needs and whose turn it is.
The Listener commits each change of who waits on a pull request before
`watch.rs` wakes the reader, even after a failed write (#4012).
A pull request's own Pane, `pulls.pull`, shows one read whole
(`pulls.page`), its Summary and its checks one by one in tabs, and a link to one in a reply opens it beside the Task
(ADR 0154): the module claims the address in its `links`, and the window
names no App for it. Under the pointer the link has a card, the claim's
`Card`: its state, checks and review, read as it opens and kept a minute
(`pane/src/reads.ts`). Its foot says the one next step and why, which
the engine works out (`engine/src/steps.rs`, `Page.next`), with the
merge's other ways and the rest under `⋯`; a step, a comment too, is
`pulls.act`, the Person's alone, through their own `gh` or token. Its Code tab names the
address of a compare of its base and head, which git's Diff claims: it
draws no diff of its own. Where
the next thing is an Agent's work (a check failed, a conflict, changes
asked for), `Next.agent` holds the engine's words for it, and its button
("Fix with the Agent"…) asks Banda's verb `draft.message@1` to write them
into the composer of the Task that works on it (`Page.task`), else of a
New Task: the Person sends them, and the App names no other. Where
GitHub lets it merge past a check its branch does not require, `⋯` holds
"Merge anyway…", whose question names what failed.

One who only reads opens the pull requests of the Project's own
repository and those its Tasks link; another's the engine refuses, and it
opens on GitHub.

An issue of the Project's own repository has a Pane too, `pulls.issue`
(ADR 0154, decision 6; `engine/src/issues.rs`, `pane/src/IssuePane.tsx`):
its words, its conversation and the comment field, read whole
(`pulls.issue`) and never kept. At its foot the Person closes it or opens
it again (`pulls.act_issue`, theirs alone), and "Start a Task on it" asks
`draft.message@1` to write the engine's words (`IssuePage.work`) into a
New Task's composer. A link to one opens it once the engine has read it;
another repository's issue the engine refuses, and it opens as a page.
An Agent opens either Pane, which only shows. A number written bare in
a reply, as `#42`, is a link to the pull request or the issue it is in
the Project's repository, as GitHub says which (`pulls.named`, the
claim's `names`; ADR 0154, decision 1).

A read says which of the three errors `banda_system::gh` distinguishes
it met (#4396): the Person is signed out, their keyring is locked, or
Banda cannot read the sign-in on this machine. It goes in the engine's
log the first time.

In the new window a Task that links pull requests has them in its details
too, the section Pull requests (`pane/src/PullsDetails.tsx`, in Threads'
Slot `thread.details`): one line per pull request. A mark shows its checks
or how it landed. A blocker or a review gets a few words beside the
title. Only the title can shrink. The number stays visible and a click
opens its Pane. Folded, the section keeps the single number and status
or counts open pull requests and those with failing checks. One merged
or closed leaves it after a day, as it leaves the list. The section and
the sidebar read the same Task item, so GitHub is asked nothing more.
That item comes in the machine's one stream (`calls.inbox`, #5294), as
the engine hands it what `pulls.watch` says (`HeardPulls`): each
Project's list whole, after its Tasks', and GitHub is read while a
window holds that stream. An engine whose inbox does not carry them has
the window follow `pulls.watch` in each Project (`PullsWatch.tsx`),
until #4968.
`pane/src/items.ts` groups the links by Task. `pane/src/details.ts` gives
the head and each row their words. A folded section builds only its head.

As it keeps a read it says what changed since the last, once, as its
facts (ADR 0159, decision 3; `engine/src/news.rs`): `checks.failed`,
`checks.ended`, `checks.passed`, `checks.missing`, `queue.left`, `conflict.found`, `comment.added`, `review.added`,
`pull.merged`, `pull.closed`, each
with its words in `notice`, about the pull request: the fact's subject
is its URL, and it names no Task. Where a check is red from the start, as
one that waits for the Person, `checks.ended` says that the others have
ended, and what is still red (#5775); where the last to end is one that
failed, `checks.failed` says so in its own words. The same end is said
once a head, though a check runs again (`Snapshot.end_said`).
The checks have ended once none runs and no workflow of theirs goes on
(`Snapshot.to_come`), which `checks.passed` waits for too. `queue.left` says that it fell out of
the merge queue or was taken out, why, and which checks failed on the
queue's own commit, which its head never shows (`Snapshot.left_queue`,
#5781); GitHub calls a merge a leaving too, which is none here. Of two between two reads the last is
said. A comment or a review is news when
someone else than the Person's account wrote it, whose own Agents write
as it, and a bot's comment is none: the last of what is new, by whom and how (`Snapshot.spoke`). No check is
missed 15 minutes after Banda first read a new head, where the head
before had some (`Snapshot.checks_due`), so a repository with no checks
says nothing. A
pull request's first read says nothing. While a Task waits on it, `pull.stands` says in a few words how it stands
(`engine/src/stands.rs`), as they change: the Tasks keep them for the
card its Arc reads (#5776). Who waits on a pull request the Tasks keep (`agents`, ADR 0159,
decision 4): this asks them that a Task wait on one its Agent or Create
PR made (`watch.asked`, with its number as the wait's label, "#595": ADR
0168), and that it wait no more once it is let go of,
merged or closed (`watch.ended`). What they then say (`wait.set`,
`wait.ended`, which a Task deleted or moved away says too, #2297) it
keeps as `auto_fix`, a copy for two things only: such a
pull request is read while it is open with no window open too, and what
it needs is its Agent's turn. All of that is one file,
`engine/src/watch.rs`: the asking, the hearing and the copy. The Person's
switch is there too: `pulls.tell` asks that the Task that works on a
pull request wait on it, or that none does, and its Pane's head says
which (`Page.told`, "Agent is told"), where a Task links it.

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its contract.
  Every fact it writes is declared once, in `engine/src/fact.rs`'s
  `facts!`, with what each says, which the contract carries.
- **`pane/`**, its part in the page: one `defineModule` in
  `pane/src/index.ts`, with its Panes, actions and widgets.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0076](../../docs/adr/0076-a-thread-s-pull-requests-are-watched-and-the-bar-shows-whose-turn-it-is.md): A Thread's pull requests are watched, and the bar shows whose turn it is
- [ADR 0154](../../docs/adr/0154-a-pr-an-issue-or-a-commit-of-the-project-opens-in-banda.md): A PR, an issue or a commit of the Project opens in Banda
- [ADR 0159](../../docs/adr/0159-a-task-waits-on-a-fact-and-banda-tells-its-agent.md): A Task waits on a fact, and Banda tells its Agent

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
