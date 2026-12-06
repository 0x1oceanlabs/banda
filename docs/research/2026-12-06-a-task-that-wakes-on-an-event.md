# A Task that wakes on an event: how others do it

2026-12-06. Evidence for [ADR 0159](../adr/0159-a-task-waits-on-a-fact-and-banda-tells-its-agent.md).
It follows the parked proposal #1075 (2026-11-09) and ADR 0076, decision
4 (Auto-fix, not built).

## Why

An Agent ends its turn when it thinks the work is done: it opens a pull
request, arms auto-merge and stops. What CI does next it never sees. On
2026-12-05 the fix #2245 sat a night with a failed test, because nothing
woke its Task. Keeping the turn open instead (`gh pr checks --watch`,
sleep loops) spends tokens on waiting: ADR 0076's research counted $285 in
9.5 days on one draft PR.

## How others do it

Sources: two research reports of 2026-12-06 (in the Task that made this
page) and T3 Code's source.

| Product | Where events come from | Who subscribes | What wakes | Against loops | Local? |
|---|---|---|---|---|---|
| T3 Code | polls every 2 min, compares states | the Agent, with `watch_pull_request` | the same Thread, a new turn | 10 wakes in a row for comments alone; its own comments and bot acks filtered; 15 min with no checks is "no-checks" | yes |
| Claude Code Auto-fix | GitHub App webhooks | the Person, a switch on the PR | the same cloud session | no cap; conflicts not seen | cloud only |
| Claude PR Steward | webhooks: checks, conflicts, reviews | every PR, by itself | a cloud session per PR | skips bots, forks, drafts; a spend cap; stops after N days with no human; a label or `@claude stop` | cloud only |
| Cursor | CI failed on the agent's own PR | by itself | the same agent | stops after 10 CI fixes; skips when a human pushed or wrote; skips when the base is red already | cloud only |
| Devin | comments and CI on its own PRs | by itself, opt-out per PR | the sleeping session wakes | bots ignored by default; 50 runs an hour; a spend cap | cloud |
| Copilot agent | failed workflows, conflicts | per PR or by default | not described | CI on the agent's pushes waits for a human | cloud |
| Codex | a timer only; `@codex` from a human | a human | a new task (context lost) | none | timer locally |
| Claude Code locally | Monitor, background commands, `/loop` | the Agent | the same session | live 30 min to 2 h, and only while the session is open | yes, short-lived |

## What it shows

1. **No vendor wakes an idle local session on a GitHub event.** All do it
   in their cloud, through their GitHub App's webhooks. Locally only T3
   Code does, by polling. For Banda it is the same for Claude, Codex and
   any Harness.
2. **The shape is one:** a reader of a source, normalised kinds of change,
   a session's subscription with its own cursor, and a message that starts
   a turn. Duplicates are dropped by comparing with what that session was
   told already, not by event IDs.
3. **"CI finished" is not an event GitHub sends.** It sends one per check
   suite. The reader must work out "every check of this commit settled"
   and wake once. Cursor's users were burnt by this.
4. **Wake the same session, with short words.** A new session per event
   (routines, `@codex`) loses the context: the main complaint in
   openai/codex#19112.
5. **The first read is the baseline.** What was red before the
   subscription does not wake (T3). A new head resets the checks' state.
6. **Loops are real.** Two bots answer each other (Devin warns of it); 9
   review rounds and about 1.5 M tokens on a 700-line PR; in T3's evals
   Agents set the watch again on every wake and slide into `gh pr checks;
   sleep 30` sixty times unless the wake's words forbid it.
7. **The subscription lives with the host, not in the session.** A
   session's own background watchers die within 30 min to 2 h and do not
   come back on a resume. That is what happened on 2026-12-05.
8. **GitHub's Event Streams (`gh event listen`, since 2026-11-18)** send
   five kinds of PR event over SSE with no public address and no GitHub
   App. But: a preview behind a waiting list (`gh` hints it may be off for
   this account), a subscription lives 24 h, nothing from before it
   connected is replayed, duplicates happen, and an event only says that
   something changed, not what. It is a doorbell over polling, not a
   replacement.

## What Banda had on 2026-12-06

- **Published facts and listeners** (ADR 0082): `tx.emit`,
  `[needs.listens.*]` in `app.toml`, a durable listener with an ack.
  `pulls` listens to `agents` and `git` this way.
- **`apps/pulls`** (ADR 0076): pull requests linked to a Task (the
  Agent's `gh pr create` too), one reader per Project over `gh api
  graphql` once a minute, which works out checks, reviews, conflicts,
  merges and whose turn it is. It reads only while a window watches the
  Project (`pulls.watch`), and publishes no fact of a change: only
  `pull.linked` and `pull.unlinked`.
- **`later` and `wake`** (ADR 0074): an Agent puts its own Task away for a
  while. It does not wake the Agent: no turn starts.
- **A turn that goes on by itself at a time** is the Person's alone
  (`time_comes.rs`).
- **A message from Banda in a Task**, queued behind the turn that runs
  (`send`, the queue, `between.rs`).

Three links were missing: facts of a pull request's changes, a Task's
subscription to a fact, and the act of telling the Agent.

## Limits

The vendors' behaviour is from their documentation and public issues as
of 2026-12-06, not from trying each. Event Streams were not tried: the
preview may not be open to this account.
