---
status: accepted
date: 2026-12-06
---

# A Task whose Agent waits on a fact waits on it apart from the Person's turn

_It serves [what we build](../what-we-build.md), principle 1 (three
actors: what is the Agent's is not put on the Person) and principle 7
(Banda is an adapter: Banda waits, any Harness's Agent goes on). It amends
ADR 0159, decisions 2, 4 and 5, ADR 0166, decision 5 and ADR 0098,
decision 26._

Roma, on 2026-12-06, on a Task whose Agent ended its turn with "when #2365
merges, Banda wakes me": it is neither at work nor his turn, yet it sits in
Your turn, and he opens it for nothing. His answers that day are marked
_decided_.

## What is wrong today

- A turn that ends calls the Person, even when its Agent only waits on a
  fact Banda watches for it: a pull request's checks, another Task's turn.
  ADR 0159, decision 4, as amended while it was built, keeps it so on
  purpose: "the Person still sees the turn that made the pull request end".
- The Person cannot tell such a Task from one that needs them without
  reading it. Each turn of a chain of waits calls again, and each report
  is half of the story.
- An Agent that wants to stay off the list puts its Task off by time
  (`later`), a guess of how long the wait takes. It is a second road to
  the same thing, and the Task hides in Later, out of sight.
- ADR 0159 names `later(on: …)` as the Agent's door to a fact, and ADR
  0166 names it for waiting on a Task. It was never built: Banda keeps what
  a Task waits on in one place, `agents_waits` (`waits.rs`), apart from
  Later.

## Decisions

1. **A fifth place: Waits on** (_decided_). A Task stands **Waits on**
   when all of these hold:
   - no turn of it runs, and no sub-agent or Crew of it works;
   - nothing calls its Person: no Question, its latest turn did not fail,
     no step of its Plan waits for them (ADR 0163), it did not wake from a
     Later by itself;
   - it waits on at least one fact (ADR 0159), kept in `agents_waits`.

   A Later the Person or the Agent put on it, and the Archive, come first,
   as today. Its turn that ended calls no one: no sound, no notice, no
   push, no count, and its Seen does not move. When the last wait ends
   and the Agent ends its turn with nothing more to wait on, that turn is
   Done as any other, and calls.

   A turn that ended is silent only when it went into the wait: a turn
   the Person did not open (Banda's news, another Agent's message, the
   Task by itself), or one during which a wait was set. A turn the Person
   opened in a Task that waited already, or wrote into while it ran, is
   their own exchange: it calls as Done, and once they have seen it the
   Task stands Waits on again. Until decision 6 is built, the last of
   ADR 0159's ten turns in a row that Banda opened calls as Done too, so
   a chain that does not end still reaches the Person (_added as step 2
   was built_: the engine says it of a turn, as `latest.into_wait` on the
   list entry and on the turn's end).

2. **The word is "Waits on"** (_decided_), always with what it waits on:
   "Waits on #2365", "Waits on Accounts, step 1". "Waiting" keeps its one
   meaning, Your turn (ADR 0098, decision 26): the bar's count of what
   waits for the Person leaves Waits on out, and so does `banda status`'s
   `waiting`, which lists it apart.

3. **A pull request Banda watches for the Task waits too** (_decided_).
   ADR 0159, decision 4's watch on a pull request the Agent opened is a
   wait like any other: the turn that opened it calls no one, unless it
   asks something of the Person. The Person sees the pull request on the
   Task's row and finds the Task under Waits on.

4. **One verb for the Agent: `wait`** (_decided_). An Agent waits on a
   fact; it does not put its Task off.
   - `wait(task)` waits for that Task's turn to end (ADR 0166). A pull
     request is waited on by linking it to the Task, as today (ADR 0159,
     decision 4; ADR 0154): no second door to the same watch.
   - `later(on: …)` of ADR 0159, decisions 2 and 5, and of ADR 0166,
     decision 5, is not built. Later is a time, or the end of the turn
     that runs, or Someday: the Person's, or the Agent's for something slow
     that no fact says the end of.
   - The tools' words and the Banda skill say: while you wait on a fact,
     do not put your Task off.

5. **What it waits on is shown, in the App's words.** The App that asks
   for a wait gives a short label with it ("#2365"), and `agents` keeps
   it beside the wait. A wait on a Task takes that Task's title. The row
   says the label, and the waits are on the Task's list entry, so a
   window, `banda status` and another machine read the same. `agents`
   names no other field of the App's.

6. **A wait ends, and then the Person hears of it.** Each wait has a
   deadline: 24 hours from when it was set, unless the one who asks names
   another (ADR 0159, decision 2's default, which the waits built lack).
   At the deadline, or after ADR 0159's ten turns in a row that Banda
   opened, the wait ends. If the Task then waits on nothing, it comes to
   Your turn with the word **Woke** and why: "Waited 24 h on #2365: no
   news". A wait whose subject is gone, a pull request merged or closed or
   a Task deleted, ends after its last news is told.

7. **The Agent reports the chain once.** While it still waits, the Agent
   ends a turn with a line or two of where things stand. When nothing more
   waits, its last reply reports the whole chain since its Person last
   looked: what was done, what was tried, what was not. The words Banda
   gives with news (`waits.rs`) and the Banda skill say so. What only the
   Person can do is a step of the Plan that waits for them, with its
   `needs` (ADR 0163), or a question: those call at once, wait or not.

8. **One rule, in the engine and in the window.** `counted` in
   `counts.rs` and `standOf` in the window's `status.ts` both take Waits
   on, as each place's rule is kept today, and `apps/agents/counted.json`
   holds its cases. The window draws the waits it is given and decides
   nothing of its own.

## What it amends

- **ADR 0159, decision 4**: the watch on a pull request the Agent opened
  puts the Task in Waits on; the turn that opened it no longer calls.
- **ADR 0159, decisions 2 and 5; ADR 0166, decision 5**: a wait on a fact
  is no Later, and the Agent's door is `wait`, not `later(on: …)`.
- **ADR 0098, decision 26**: a Thread stands `turn`, `open`, `working`,
  `waits_on`, `later` or `archived`.

## Consequences

- A Task that only waits leaves Your turn, and the Person opens it once,
  when the chain ends or gets stuck.
- What a Task waits on, and since when, is in one record, `agents_waits`,
  with its label and deadline, and one module owns it, `waits.rs`.
- The Agent's `later` is no longer how it hides from the list while it
  waits.

## Steps

1. **This ADR.**
2. **The engine** (_built_): the label on a wait, the waits on the
   Task's list entry, Waits on in `counted` and `banda status`, its cases
   in `counted.json`; the watch's turn no longer calls. `wait(task)` is
   built on this road by ADR 0166's work.
3. **A mock** of the sidebar's Waits on, then **the window** (_built_).
   Roma's choice, 2026-12-06: it stands on the Working shelf, after what
   works, with Later's sleeping Mark; where the card's time is, it says
   what it waits on, and a card of more lines says "Waits on #2365" on
   its second. Roma, 2026-12-07: it is Working's whole, under its
   heading and in its count; Later stays for what waits for the Person
   and they put off.
4. **The end of a wait**: the deadline of decision 6, the "Woke" line and
   why; the skill's and the news' words of decision 7.
