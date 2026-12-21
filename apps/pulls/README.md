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

The Person's answer to a Question on a pull request's or an issue's page
goes there as their comment (#4297; `engine/src/posts.rs`): pulls hears
`question.posting` from the Tasks, only from a Person, and posts its
words as they are with the Person's own sign-in, `addComment` on the
page's node. The listener posts one answer at a time (#4397). It keeps
the request's sequence in `pulls_posts` in the same write as its ack.
The Listener retries that local write before the GitHub call (#4012).
It clears the slot in the write that says `answer.posted` with the
address, or `answer.unposted` with why and whether the outcome is
uncertain. Both name the attempt. A failed write retries only that
write. On reopening, an occupied slot means the comment may already
be there. On first opening an older Project, `posts/recovery.rs` checks
requests without a result against the listener's cursor. Its scan stops
at the log position read with the slot, so a request arriving during
recovery goes only to the listener. Queued requests go once. Those
already acked count as uncertain. Only a new request from the Person
ever sends again.

A read and a post each have their own words for the three errors
`banda_system::gh` distinguishes (#4396). The Person may be signed
out, their keyring locked, or Banda unable to read the sign-in on this
machine. For a locked keyring the card asks them to unlock it. A read
error goes in the engine's log the first time. A page of another repository
than the Project's is posted on too: the Person sees it on the card
before they answer. The same listener hears `question.asked` with a page,
reads whether its repository is private once a repository while the
Project is open, its name in any case, and says `page.read`, for the
card's mark. It reads beside the listener's loop, so a GitHub slow to
answer holds no turn and no post; a read holds ten minutes, so a
repository made public since is read again. One it cannot read it says
nothing of, and one heard before the engine stopped is not read again.

In the new window a Task that links pull requests has them in its details
too, the section Pull requests (`pane/src/PullsDetails.tsx`, in Threads'
Slot `thread.details`): one line per pull request. A mark shows its checks
or how it landed. A blocker or a review gets a few words beside the
title. Only the title can shrink. The number stays visible and a click
opens its Pane. Folded, the section keeps the single number and status
or counts open pull requests and those with failing checks. One merged
or closed leaves it after a day, as it leaves the list. The section and
the sidebar read the same Task item, so GitHub is asked nothing more.
`pane/src/items.ts` groups the links by Task. `pane/src/details.ts` gives
the head and each row their words. A folded section builds only its head.

As it keeps a read it says what changed since the last, once, as its
facts (ADR 0159, decision 3; `engine/src/news.rs`): `checks.failed`,
`checks.passed`, `checks.missing`, `conflict.found`, `comment.added`, `review.added`,
`pull.merged`, `pull.closed`, each
with its words in `notice`, about the pull request: the fact's subject
is its URL, and it names no Task. A comment or a review is news when
someone else than the Person's account wrote it, whose own Agents write
as it, and a bot's comment is none: the last of what is new, by whom and how (`Snapshot.spoke`). No check is
missed 15 minutes after Banda first read a new head, where the head
before had some (`Snapshot.checks_due`), so a repository with no checks
says nothing. A
pull request's first read says nothing. Who waits on a pull request the Tasks keep (`agents`, ADR 0159,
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
