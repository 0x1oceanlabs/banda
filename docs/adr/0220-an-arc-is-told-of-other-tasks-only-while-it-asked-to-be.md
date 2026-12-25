---
status: accepted
date: 2026-12-25
---

# An Arc is told of other Tasks only while it asked to be

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
the Person, the Agent and the machine) and principle 8 (built for one
Person first), and the Arc line of 1.0 (#2748). It amends
[ADR 0185](0185-arc-is-a-kind-of-task-one-made-at-once-more-by-the-persons-gesture-free-as-any-trusted-agent.md),
decision 7 and slice 2,
[ADR 0187](0187-a-person-has-one-main-arc-and-the-arcs-under-it-are-one-folder-of-chats.md),
decision 3, and makes one exception to
[ADR 0168](0168-a-task-whose-agent-waits-on-a-fact-waits-on-it-apart-from-the-persons-turn.md),
decision 1._

Roma's words, on 2026-12-23. He was asked who gets the news of other
Tasks, and offered "the main Arc alone" and "a setting for each Arc". He
chose neither:

> «Но мы же обсудили, что мы же делаем Unix систему, чтобы агент мог
> подписываться» (but we agreed that we build a Unix system, so that an
> Agent can subscribe).

He accepted this page on 2026-12-25, asked «Принять правило: Arc узнаёт о
чужих задачах, только если сам подписался?» (accept the rule: an Arc
learns of other Tasks only if it subscribed itself?):

> Offered: «Принять», «Принять, но никому не отключать», «Пока не
> принимать» (accept; accept, but turn it off for no one; not yet).
>
> Answered: **«Принять»**.

The Question said what becomes of the Arcs there are at the update
(decision 4), and what it costs: a new Arc is silent until it subscribes,
"Stop waiting" on the main Arc ends its news of Tasks too, and no Arc
speaks for one whose machine is off. How it was weighed is on
[#5372](https://github.com/0x1oceanlabs/banda/issues/5372).

## Context

A second Arc, made in the Project where the main Arc's work is, names that
Project by itself, as "New Arc" does. By ADR 0185, decision 7, a fact goes
first to the Arcs that name its Project, and to those that hear every
Project only where none does. So each Task there that asks, or waits on a
step of its Plan, opens a turn of the second Arc, which has nothing to do
with it, and none of the main Arc, which leads those Tasks. No Agent asked
for that news, and none can turn it off. `[arc] tells` is one key for a
whole machine, so it cannot quiet one Arc.

For all else an Agent hears of, it asks: a pull request, a time, one Task,
what an App publishes. It asks with one verb, `wait`, and one record keeps
who waits on what (`agents_waits`).

## Decision

1. **An Arc's turn opens on the news of other Tasks only while it
   subscribed to them.** Its Agent does so with `wait`, by one of three
   words, and takes that one off with the same word and `off`:

   | `tasks` | It is told of |
   |---|---|
   | `started` | the Tasks its own Agent started, in any Project |
   | `project` | every Task of its Person's in its Project, or in the one `project` names |
   | `person` | every Task of its Person's, in every Project it hears |

   A subscription stands until it is taken off, and through a start of the
   engine. It is a row of the one record there is, with no setting and no
   table beside it. `off` alone ends an Agent's times, as today, and never
   a subscription. An Arc alone may subscribe: another Task waits on one
   Task at a time, as today.

2. **Every Arc that subscribed is told, and no rule picks one among
   them.** Two Arcs that asked for the same are both told, and who speaks
   to the Person is theirs to agree on by message. None is told in the
   place of one that is away: that one reads what gathered as it is back.
   An Arc with two subscriptions that cover one Task is told of it once.

3. **The main Arc has `person` from the start; any other Arc begins with
   none.** Banda gives it as an Arc becomes main, and takes it away, with a
   quiet line, from one that is main no more, as when two that were elected
   apart meet. The main Arc may take it off as any other, and Banda does not
   give it again while it stays main.

4. **At the update** the main Arc there is gets `person`, and every other
   Arc none, one whose Person narrowed what it hears by hand too, with one
   quiet line: that other Tasks open its turn no more by themselves, and
   how to ask.

5. **The news that an account nears its limit goes with `person` alone.**
   An Arc that asked for the Tasks it started asked nothing about accounts,
   and several Arcs would each tell the Person of one limit.

6. **What an Arc hears says what it may read, and wakes it no more.**
   `hears` stays as ADR 0207, decision 1 has it, and a Project outside it
   may not be subscribed to. `[arc] tells` still says which news passes, for
   the Arcs that subscribed, and under `asked` none does.

7. **An Arc with subscriptions alone does not stand as Waits on.** A
   subscription is no end that a turn waits for. So the Arc stands Open, and
   a turn that ends calls its Person as if it had none. This is the
   exception to ADR 0168, decision 1; for every other wait that decision
   stands. The Person still sees a subscription among what the Arc waits
   on, and "Stop waiting" ends it with the rest.

## What it amends

- **ADR 0185, decision 7**: "a fact of a Project wakes the Arcs that name
  that Project; only when none names it does it wake those that hear every
  Project" gives way to decisions 1 and 2 here. Its first half, that what an
  Arc hears is every Project or those it names, stays, as what it may read.
- **ADR 0185, slice 2**: "when the machine of an Arc that names a Project
  does not answer, those that hear every Project wake for it" goes.
- **ADR 0187, decision 3**: whom a fact wakes, and that an Arc that is away
  has its facts go to others, go the same way. That the main Arc hears every
  Project stays, and so does what a wake says of the news a turn was on.

## Consequences

- An Arc made for one line of work hears nothing of it until its Agent
  subscribes. So the Arc's skill says it first: what it hears is what it
  may read, `wait` with `tasks` is what wakes it, and at its first turn it
  subscribes to what its Person made it for, or asks. A check with a real
  Harness holds that: an Arc told to lead some Tasks subscribes by itself.
- The main Arc hears more than before: what a second Arc took from it.
- With the main Arc's machine off, no Arc tells the Person of a Task in its
  place, unless one subscribed. The Task still stands at their turn in the
  list, and its notices come as they do.
- "Stop waiting" ends all an Arc waits on, its times and pull requests too,
  and on the main Arc the news of every Task, until its Person tells it in
  words to subscribe again. Until each can be ended alone in the window,
  they ask the Arc in words to take one off.
- **An older Banda** says no subscriptions of its Arcs, and picks among
  those it knows by its own rule. A fact on such a machine reaches an Arc on
  a new one only where that rule picks it, so until the machine is updated
  the main Arc may miss what a second Arc took from it there, as today.

## Not chosen

- **The main Arc alone is told**, and **a setting for each Arc**: Roma was
  offered both, and said it is the Agent that subscribes.
- **An Arc narrowed by hand keeps its news at the update.** "New Arc" names
  the Project by itself, and nothing on disk says which of the two did it,
  so Banda would guess, and the Arcs that are flooded today would stay so.
- **A verb of its own.** `wait` is how an Agent asks for every other news.

## What is not decided here

- **News of Apps** in other Projects and on other machines: #5318.
- **Subscribing for a Task that is no Arc**: nobody asked.

## Checks that hold it

- An agents test: a Task that asks opens a turn of each Arc that subscribed
  to it and of no other, for each of the three words; the same after the
  engine starts again; none once it is taken off.
- An agents test that `off` alone leaves a subscription, and that an Arc
  with two that cover one Task is told once.
- An agents test that an Arc with a subscription alone stands Open, and
  that a turn Banda opened in it still calls its Person.
- An agents test that a limit's news reaches `person` and no other word.
- A test of the update: the main Arc has one, any other none and its line.
