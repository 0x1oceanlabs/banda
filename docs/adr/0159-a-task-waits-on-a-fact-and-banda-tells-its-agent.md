---
status: accepted
date: 2026-12-06
---

# A Task waits on a fact, and Banda tells its Agent

_It serves [what we build](../what-we-build.md), principle 7 (Banda is an
adapter, not a Harness): Banda waits, so that any Harness's Agent goes on
when its work changes, with no tokens spent on waiting. It carries out
ADR 0074, decision 11 (Later on an event) and ADR 0076, decision 4
(Auto-fix), and amends ADR 0076's tool and ADR 0074, decision 10._

Roma, on 2026-12-06, after the fix #2245 sat a night with a failed test
because nothing woke its Task. His six answers that day are marked
_decided_.

Evidence: [the research](../research/2026-12-06-a-task-that-wakes-on-an-event.md).

## What is wrong today

- An Agent that opened a pull request and ended its turn never hears of
  its checks, reviews or conflicts. It either keeps the turn open and
  polls, which spends tokens on waiting, or misses them.
- A watcher the Agent starts in its session dies with the session, in 30
  minutes to 2 hours, and does not come back on a resume.
- `pulls` reads a pull request only while a window looks at its Project,
  and publishes no fact of a change.
- Later puts a Task away until a time or until its turn ends. It cannot
  wait for an event, and an Agent's Later never starts a turn.

## Decisions

1. **One mechanism, for any fact** (_decided_). A Task waits on a
   published fact (ADR 0082) by its kind and its subject: "a pull
   request's checks settled, #595". `agents` matches the kind and the
   subject's address and names no field of the App that published it.
   `pulls` is the first source. The same road later takes "Task B's turn
   ended", "a terminal's command ended", "a Dev release came out" and an
   App's facts, with no new mechanism.

2. **Waiting on a fact is a Later** (_decided_, one ADR for the three).
   It is a third kind of Later's `until`, beside a time and "until its
   turn ends": `on = { fact, subject }`, with a deadline, 24 hours unless
   it names one. `agents` keeps it beside the Task's Later and its queue.
   It does one of two things when the fact comes:
   - **wake**: the Task comes back to the Person's list, with a line
     "Woke: #595 merged". It is the Person's.
   - **tell**: Banda's message goes into the Task's queue, behind the
     turn that runs, and starts the Agent's turn. News that comes before
     that turn starts joins the same message.

3. **`pulls` publishes the changes of a pull request.** Its reader
   compares the new read with the last and publishes, in the transaction
   that keeps the read:
   - `pulls.checks.failed@1`: a check newly failed on the head;
   - `pulls.checks.passed@1`: every required check of the head settled
     and passed, once per head;
   - `pulls.review.added@1`, `pulls.comment.added@1`: by someone else
     than the Person's account;
   - `pulls.conflict.found@1`;
   - `pulls.pull.merged@1`, `pulls.pull.closed@1`;
   - `pulls.checks.missing@1`: no check 15 minutes after a new head.
     _Built on 2026-12-07:_ only where the head before had checks, so a
     repository with none says nothing, and from when Banda first read
     the new head.

   The first read of a pull request is its baseline: what was red before
   does not wake. A new head starts its checks again. The reader runs
   while any Later waits on a pull request of the Project, not only while
   a window looks; after the machine slept it reads again, and each fact
   is published once.

4. **A pull request the Agent opened in its Task is watched from the
   start** (_decided_), as ADR 0076, decision 4 said: a Later on it that
   tells, made as the pull request is linked to the Task. Its row and the
   settings turn it off. Another pull request is watched when the Agent
   or the Person asks.
   - _Changed on 2026-12-06, as it was built._ This watch is no Later:
     it puts nothing away, so the Person still sees the turn that made
     the pull request end. It is `pulls`' own `auto_fix` on the link (ADR
     0076), and a fact of a pull request so watched names its Task as
     its subject and `thread`; `agents` tells that Task. A Later on a
     fact (decision 2) is what `later(on: …)` makes, and puts the Task
     away too.
   - _Changed again on 2026-12-06_ (Roma, the same day: "one owner of
     who waits"). Who waits on what is kept in one place, by `agents`,
     as decision 1 said, and no longer by `pulls`:
     - A fact of `pulls` is about the pull request, its subject by its
       URL. It names no Task.
     - `agents` keeps each wait: the Task, the App and the subject. News
       about a subject is told every Task that waits on it. It says each
       wait as its facts `wait.set` and `wait.ended`.
     - An App asks for a wait and for its end as facts on the same road
       as its news, so they come in order: `pulls` asks as an Agent or
       Create PR makes a pull request, and ends it as the pull request is
       let go of, merged or closed, after that news.
     - `pulls` hears `agents`' two facts, and keeps a copy only to know
       which pull request to read with no window open, and whose turn
       its Pane shows. It writes that copy from nothing else.
     - `later(on: …)` (decision 5) keeps its wait in the same place.
   - _Built on 2026-12-07:_ the Person's switch is in the head of the
     pull request's Pane, "Agent is told" or "Agent is not told", where
     a Task links it and while it is open (`pulls.tell`). Off, each Task
     that waits on it is asked to wait no more; on, the Task that works
     on it is asked to wait. A row in the Task's details and a setting
     are not built.

5. **The Agent's door is `later`** (_decided_). `later` takes `on`:
   `later(on: { pull: "#595", until: "checks" | "merged" | "news" })`,
   and tells the Agent itself. It replaces ADR 0076's tool
   `watch_pull_request`, which is never built: one door to one function.
   - ADR 0074, decision 10 said an Agent's Later never starts a turn. A
     Later on a fact the Agent asked for may: the turn is the Agent's
     own, about its own work. A Later on a time stays as it was.
   - The tool's words and the Banda skill say: when you wait on CI or a
     review, put your Task off until the event and end your turn; never
     poll GitHub, never keep `gh pr checks --watch` open.
   - _Changed on 2026-12-06_ (Roma: "no need to make it harder"). `later`
     takes no `on`. What it was for, the roads there are do already:
     - To wait on a pull request it did not open, an Agent links it to
       its Task (`link_pull_request`), and `pulls` asks for the wait as
       for its own (decision 4).
     - To leave its Person's list meanwhile, it puts its Task off with
       `later` as ever. News still opens its turn in the Task put off.
     - As the last thing a Task waits on ends, a Task its Agent put off
       comes back to its Person's list, where its Agent's last words
       say what became of it. One its Person put off sleeps on
       (decision 8).
     - There is no "only on a merge": the Agent hears each piece of news
       and says that nothing is needed. A filter is added when one asks.
       _Amended 2026-12-27 (Roma's call, #5644; #5390):_ it may leave
       its Person no word instead, by one agreed word as its whole reply,
       and such a turn calls no one.
     - _Amended 2026-12-27 (Roma's call, #5609):_ a turn of news that a
       usage limit stopped goes on once as the limit resets, or at once on
       an account its Person picks (ADR 0074, decision 8). Else the next
       news says that it was stopped.
     - So `agents` reads no pull request's address and no kind of
       `pulls`' facts, and all of a wait is in one module, `waits.rs`.

6. **It wakes on every outcome** (_decided_). "Until checks finish"
   wakes on red too; "until merged" wakes on a close without a merge,
   saying "closed without merge".

7. **The words that wake say what changed, and what not to do.** What
   changed, on which commit, that the watch stays on and need not be set
   again, and that it is no decision to merge: "Update on #2245: 1 check
   failed on 4fb04e1: check (window, rest, 2/6). Your watch stays on."

8. **Banda bounds what it starts itself.** These bound Banda's own acts,
   how often it starts a turn, not what an Agent may do (principle 7):
   - Anything that calls the Person (a question, a failure, their
     message) wakes the Task at once. A Person's Later is stronger than
     an Agent's.
   - At its deadline a Later comes back to the Person, not the Agent:
     "#595: no checks for 24 h".
   - At most 10 turns in a row for comments alone (ADR 0076), and 10
     turns on one Later; then it comes back to the Person. _Amended
     2026-12-09 (Roma's call; ADR 0166, decision 7):_ a hundred, as a
     fuse far above what a Task's work comes to. _Amended 2026-12-27
     (Roma's call, #5616):_ a hundred within a day, since a loop is fast
     and patience is slow. The Person is called as it stops, and the
     news is told again once the first of them is a day old.
   - The Person's own comments, and a merge or close the Agent made, do
     not wake.
   - Who put the Task off is seen: "Put off by its Agent until #595's
     checks finish". The Person wakes it at any time and turns the watch
     off in the pull request's row.
   - An Agent puts off only its own Task, on its own Project's facts
     (ADR 0083).
   - A Later on a pull request ends at its merge or close, with a line
     in the Task.

9. **GitHub is polled, as today.** GitHub's Event Streams come later as a
   doorbell, which asks the reader to read now; webhooks through Banda
   Cloud later still.

## Consequences

- An Agent goes on when its pull request changes, on any Harness, and
  spends nothing while it waits.
- `pulls` reads with no window open, for the Projects that wait on it.
- `agents` keeps a third kind of Later and a listener on published facts.
- ADR 0076's Auto-fix is built on this road; its `watch_pull_request`
  is gone before it was built.

## Steps

1. **This ADR and its research.**
2. **`pulls`** publishes the changes of decision 3, with the baseline,
   and reads while a Later waits on it.
3. **`agents`**: the Later on a fact, its listener, `tell`, the bounds of
   decision 8; a watch on the Agent's own pull requests; `later(on: …)`
   and the skill's words. Tried: a real pull request with a failed check
   wakes its Task at night. Steps 2 and 3 are the first slice, with the
   "Woke" line (_decided_).
4. **The window**, a mock first: the "Woke" line's look, the pull
   request's mark in the sidebar, the picker's "Until #595 merges", the
   switch in the pull request's row.
5. **Other sources**: a Task's turn ended, a terminal's command, an App's
   facts.
6. **Event Streams** as a doorbell, once the preview is open.
