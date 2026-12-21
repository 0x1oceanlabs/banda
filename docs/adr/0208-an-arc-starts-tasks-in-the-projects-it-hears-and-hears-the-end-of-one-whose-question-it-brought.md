---
status: accepted
date: 2026-12-21
---

# An Arc starts Tasks in the Projects it hears, and hears the end of one whose Question it brought

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
the Person, the Agent and the machine) and principle 5 (a network with no
centre), and story 1 (one Banda on every machine). It is the Arc line of
1.0 (#2748, `track:arc`). It amends
[ADR 0207](0207-an-arc-reads-what-its-tasks-do-and-tells-by-itself-only-what-its-person-chose.md),
decision 3, and, beside its decision 1,
[ADR 0185](0185-arc-is-a-kind-of-task-one-made-at-once-more-by-the-persons-gesture-free-as-any-trusted-agent.md),
decision 5._

On 2026-12-20 a Person asked their main Arc to start a Task in a Project on
their other machine. It could not: `send` starts a Task only in the caller's
own Project (#4670). In the same run an Arc brought a Task's Question, its
Person answered it there, and the Arc never heard how the Task ended. It had
not called `wait`, and nothing but its skill's words told it to (#4673).

Roma answered a Question on each, on 2026-12-21:

- Who may start a new Task in another of his Projects: **«Только Arc»**.
  The answers he did not take: any Agent of a trusted Project, and no one.
- Whether an Arc should learn by itself how a Task ended after he answered
  its Question: **«Да, Banda следит сама»**. He was told what it costs: one
  more turn of the Arc for each Question it brings, and perhaps a line in
  its chat.

The Arc lead chose the rest below, and each such choice says so.

## Decision

1. **An Arc may start a Task in another Project it hears.** No other Agent
   may. It holds where the read of ADR 0207, decision 1 holds, on any of
   its Person's machines:
   - **Which Projects:** those the Arc hears, both trusted by the Person,
     and neither holding or refusing the other's words by name.
   - **As whom:** as the Person the Arc works for. Where they may not start
     a Task, on a machine they share with others, their Arc may not.
   - **What it says** (the Arc lead's choice): a first message, in words
     alone, and the Harness, one that machine has. The rest is that
     Project's own: how its Agents ask before they act, and whether a new
     Task works in a Copy. An Arc widens none of it.
   - **What it makes:** an ordinary Task, never an Arc: only the Person
     starts one (ADR 0187). It says which Arc asked for it, and its answer
     goes back to that Arc by itself, as any Task's it asked (ADR 0166).
   - **A machine not reached** (the Arc lead's choice): the start is
     refused at once, and the Arc says so. It does not wait in the outbox
     as a message does, for a Task that begins hours later, unasked again,
     is a surprise. One whose engine is older refuses too.
   - **No bound of Banda's.** It sets no number of Tasks, as ADR 0109 and
     ADR 0185 have it.

2. **Banda follows a Task whose Question an Arc brought.** An Arc points
   at another Task's Question (ADR 0191, decision 4). As its Person answers
   it, from the Arc or in that Task, the engine sets the Arc's wait on that
   Task. The Arc need not ask for it. This takes the place of the end of
   ADR 0207, decision 3, "That is the Arc's choice, not a guarantee."
   - **Set as it is answered, not as it is pointed at** (the Arc lead's
     choice). The turn that asked may still run as the Arc points, and its
     end says nothing of what came of the answer. And a Question may stand
     open for days, while a wait lasts one (ADR 0168, decision 6): so its
     day counts from the answer.
   - **What it hears:** how the turn that took the answer ended, once, with
     the start of its last reply, as any wait tells it. The end of the turn
     that asked is never taken for it.
   - **A Question closed with no answer** sets no wait: nothing came of it.
   - **Never twice:** a Task the Arc waits on already keeps that wait and
     the words the Arc gave it. A Task the Arc itself asked answers it as
     before, with no second word beside it.
   - **Under every value of `[arc] tells`**, `asked` too: the Arc brings a
     Question there only because its Person asked, and what it waits on
     opens its turn already (ADR 0207, decision 2).
   - **An Arc alone.** Another Task that points at a Question calls `wait`
     as it does today.

## What is not decided here

- **How each is carried and kept**, across Projects and machines, and how
  the engine tells the turn that asked from the one that took the answer:
  the slices' notes, on #4670 and #4673.
- **Starting a Task in another Project for any trusted Agent.** Not chosen.
  It would be one widening of the same road, by a later ADR.
- **What a Task the Arc did not bring a Question of does.** ADR 0207,
  decision 2 stands: what the Arc hears of it is `[arc] tells`.

## Checks that hold it

- An agents test for a Task started across, on one machine and on two, with
  its answer back at the Arc.
- An agents test for each refusal of decision 1: an Agent that is no Arc, a
  Project not heard, not trusted or named out, a Person who may not start
  there, an Arc asked for, a machine not reached.
- An agents test for decision 2: an Arc points, the turn that asked ends,
  and the Arc is not told; its Person answers, the next turn ends, and it
  is told once; on another machine too. A Question closed with no answer,
  and a Task that is no Arc, set no wait.
