# Pull requests

`apps/pulls`, an App. The GitHub pull requests linked to a Project's Threads
(ADR 0076): Create PR's, an Agent's own `gh pr create`, its tools' and the
Person's. It reads them through `gh`, one reader for the Project while
something follows it, and works out what each needs and whose turn it is.
A pull request's own Pane, `pulls.pull`, shows one read whole
(`pulls.page`), its Summary and its checks one by one in tabs, and a link to one in a reply opens it beside the Task
(ADR 0154): the module claims the address in its `links`, and the window
names no App for it. Under the pointer the link has a card, the claim's
`Card`: its state, checks and review, read as it opens and kept a minute
(`pane/src/reads.ts`). Its foot says the one next step and why, which
the engine works out (`engine/src/steps.rs`, `Page.next`), with the
merge's other ways and the rest under `⋯`; a step, a comment too, is
`pulls.act`, the Person's alone, through their own `gh` or token.

As it keeps a read it says what changed since the last, once, as its
facts (ADR 0159, decision 3; `engine/src/news.rs`): `checks.failed`,
`checks.passed`, `conflict.found`, `pull.merged`, `pull.closed`, each
with its words in `notice`. A pull request's first read says nothing. One
watched for its Task, `auto_fix`, as one its Agent or Create PR made is
from the start, names that Task as the fact's subject and `thread`, and
is read while it is open with no window open too.

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its contract.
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
