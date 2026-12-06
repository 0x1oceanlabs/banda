---
status: accepted
date: 2026-12-07
---

# A Person always reaches the Agent, and the engine says what a message does

_It serves [what we build](../what-we-build.md), principle 4 (the engine
is the operating system, the client is the browser), and
[the window's](../window.md) rule 2 (the window shows and asks; the engine
decides). It amends ADR 0014, decision 3, and adds to ADR 0003,
decision 8._

Roma, on 2026-12-06, saw "Send now" gone from a Task's waiting messages,
and the queue behave in a way he could not read. Asked, he said: a Person
must always be able to send the Agent a message out of the queue; Enter
does what the Person chose in the settings, and Ctrl+Enter the other; and
the code of the queue must not be spread over many places. He agreed to
the four rules of decision 1 and to decision 2. His answers are marked
_decided_.

## What is wrong today

- What a message does depends on who opened the turn that runs: a
  Person, the Agent by itself, Banda with news of a pull request (ADR
  0159). The Person does not see which, and each had its own answer. In a
  turn Banda opened a message waited for the turn's end, with no "Send
  now" (#2377 mends that case).
- The rule is written twice. `rules::can` in the agents engine says what
  a Person may do with a turn, and `withCan` in the agents Pane works the
  same out again after each fact, from what the window can see. It
  cannot see who opened a turn, so it reads "the turn's message is a
  notice", and the engine's rule was bent to that guess. ADR 0014,
  decision 2, says the Pane keeps no rule of its own; decision 3 let it
  keep this one, checked by checkpoints.
- When a message cannot go now, nothing says why: it sits in the queue
  as any other.
- The queue's commands have no one owner: they are in `lib.rs`,
  `effects.rs` and `writer.rs` of the agents engine, and in `state.ts`,
  `session.ts`, `Queue.tsx` and the composer of the Pane (#2376).

## Decisions

1. **A Person's four rules of sending** (_decided_). While the Agent
   works, whoever opened its turn:
   - A message is sent now, to the Agent as it works, or queued, to go
     once the Agent is done. Enter does the one the Person chose
     (`enter` in `agents.toml`, sent now unless they chose the queue),
     and Ctrl+Enter the other.
   - A message sent now always reaches the Agent now, in the way its
     turn can take it: into the turn; in a turn of its own that takes
     over what the Agent does by itself; or after a stop, where the
     Harness cannot take a message as it works.
   - Each waiting message has Send now, Edit and Remove, and Send now
     always does something.
   - A message that cannot go now says why, in a line with it: the Agent
     asks a Question first, the turn is stopping, the queue is held.

2. **The engine says it, by a fact at each change** (_decided_). For a
   Task, the engine says what a Person may do with each of its turns,
   what a message sent now would do, and for each waiting message why it
   waits. A Task as read carries the answer, and a fact says it again
   whenever it changes, whatever changed it: a turn, the hold, a
   Question, a sub-agent. One function of the agents engine's rules
   decides it, the one its commands ask before they act (ADR 0014,
   decision 2).

3. **The window keeps no rule of it.** The Pane's `withCan` goes: it
   applies the fact as it applies any other. The checkpoints stay, and
   check that the Pane ends with the engine's answer. The composer and
   the queue read one answer: its words, its buttons and what Enter does
   follow it.

4. **An engine that does not say it yet is still served.** While any of
   the Person's machines runs an engine older than this, the window
   keeps its own rule for that machine's Tasks. That rule goes in the
   last step, as in ADR 0169, decision 7.

5. **The queue has one owner on each side.** In the agents engine one
   module holds its commands: send, send now, change, take back,
   continue, and a message put back to wait. In the Pane one module
   holds what waits, what may be done with it and the calls. This ADR
   does not name them: #2376 holds the plan.

## What it amends

- **ADR 0014, decision 3:** the Pane no longer works `can` out after a
  fact. The engine says it, and the checkpoints check the Pane applied
  it.
- **ADR 0003, decision 8:** steering and the queue work as in T3 Code,
  and by decision 1's rules where T3 Code has no answer: a turn Banda
  opened, a turn of the Agent's own, a message that cannot go now.

## Consequences

- A new kind of turn, or a new reason for a message to wait, is one
  change in the engine's rules, with one test.
- The engine says one more fact for a Task whose turns change. It is
  small, and said only when the answer changed.
- The contract grows: an older window ignores the new fact and field; a
  newer window with an older engine falls back (decision 4).
- What the Person sees changes in three places, each shown to Roma
  before it is built: the line that says why a message waits, a message
  sent into a turn that ended before the Agent read it going back to
  the queue, and the Send button's words.

## Steps

1. **This ADR**, and #2377: a turn Banda opened takes a message.
2. **The answer and the fact**: the engine says what a message sent now
   does and why a waiting one waits, in the Task as read and by a fact.
   The window does not read it yet; the checkpoints carry it.
3. **The window reads it**, with its own rule only for an engine that
   says none.
4. **One module of the queue in the engine**, then **one in the Pane**
   (#2376).
5. **What the Person sees**: the three changes above, a mock first.
6. **The window's rule goes**, once every machine of Roma's runs an
   engine of step 2.

## Not tried

Nothing of decisions 2 to 5 is built. Whether one fact for a Task or one
for each turn reads better over a slow link to another machine is found
in step 2.
