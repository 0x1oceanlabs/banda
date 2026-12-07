---
status: accepted
date: 2026-12-06
---

# The engine says where a Task stands and how its Mark looks

_It serves [what we build](../what-we-build.md), principle 4 (the engine
is the operating system, the client is the browser), and
[the window's](../window.md) rule 2 (the window shows and asks; the engine
decides). It amends ADR 0005, decision 8, ADR 0098, decision 26, ADR
0099, decision 2, ADR 0163, decision 6 and ADR 0168, decision 8._

Roma, on 2026-12-06, after the Task's Plan was made one module (#2370):
the rule that says where a Task stands is still written twice. Asked
whether to leave it, he chose to move it into the engine, whole, with the
Mark's look, said by a fact at each change, and agreed to decisions 3,
5, 7 and 8 as written. His answers are marked _decided_.

## What is wrong today

- The engine gives the window a Task as it is kept: its latest turn, its
  Questions, what its Person saw, its Later, its Plan. The window works
  out the rest: the mark (`markOf` in the agents Pane), where it stands
  (`standOf` in `client/ui/src/status.ts`), what the Mark shows
  (`lookOf`, `doesOf`) and what calls (`callsOf`).
- The engine works out the same for those with no window: `banda status`,
  the macOS menu bar, the push to a device, another Project's cards
  (`counted` in `apps/agents/engine/src/counts.rs`).
- Only a list of cases holds the two equal (`apps/agents/counted.json`).
  Each new reason to stand somewhere is written twice and tested twice:
  the hold of a Plan (ADR 0163) was, and Waits on (ADR 0168) is next.
- An Agent or a CLI that asks for the Tasks gets no answer to "whose turn
  is it": it must know the window's rule.

## Decisions

1. **One module of the engine says it** (_decided_). For each Task, at a
   time and under the Person's settings, it says:
   - where it stands: Your turn, Open, Working, Later, Archive, and Waits
     on once ADR 0168 is built;
   - what calls its Person, if anything, and in which words: it asks, it
     failed, it is done, it woke, a step of its Plan waits;
   - how its Mark looks, and for one at work what its Agent does: also
     that a usage limit holds it, that it compacts, and that it said
     nothing for three minutes (ADR 0099, decision 2).

   It is pure: the Task as kept, the time and the settings in, the answer
   out. Nothing else in the engine or the window works any of it out.

2. **The window is told by a fact at each change** (_decided_). A Task as
   listed and as read carries the answer, and the engine says
   `thread.stands` whenever it changes, whatever changed it: a turn, a
   Question, a look by the Person, a Later, the Plan, a setting.

3. **What only time changes, the engine's clock says** (_decided_). A Later whose
   time comes, a Task that said nothing for three minutes, a limit that
   ends: the engine keeps the next such moment and says the fact then.
   The window keeps no clock for where a Task stands or how it looks.

4. **The window draws.** What stays there is motion alone: how each look
   moves, and that a Mark shows what its Agent does for at least a second
   and a half before the next (ADR 0099, decision 2). It may draw ahead
   of the answer, as on a click that marks a Task seen, and the answer
   wins.

5. **A machine out of reach is the one thing the window says**
   (_decided_). An engine that cannot be reached says nothing: the
   window draws its Tasks as last heard, asleep (ADR 0098, decision 18).

6. **Those with no window read the same answer.** `banda status`, the
   menu bar, the push and the cards take it from the module of decision
   1, and what they count is said there once.

7. **An engine that does not say it yet is still drawn** (_decided_). While any of
   the Person's machines runs an engine older than this, the window keeps
   its own rule for that machine's Tasks. That rule and
   `apps/agents/counted.json` go only in the last step.

8. **Only Tasks, for now** (_decided_). A terminal, a pull request and
   whatever else an App lists keep saying their mark as they do, and the
   kit's rule for them stays. Banda's own Apps may follow later, each
   one's engine saying it the same way: that is not this work.

## What it amends

- **ADR 0005, decision 8:** what a Task's state means to its Person,
  such as "needs you", was the window's to say. For a Task it is the
  engine's now.
- **ADR 0098, decision 26:** where a Thread stands is said once, in the
  engine, not in the window's `status.ts`.
- **ADR 0099, decision 2:** the clock that finds a Task stuck is the
  engine's.
- **ADR 0163, decision 6:** the hold of a Plan is one rule, not one in
  the engine and one in the window.
- **ADR 0168, decision 8:** Waits on is written once, in the module of
  decision 1. Whichever of the two is built first, the other builds on it.

## Consequences

- A new reason to stand somewhere is one change with one test.
- The engine says more facts: one for each change of a Task's standing,
  and one as a quiet Task turns stuck.
- The contract grows: an older window ignores the new field and fact; a
  newer window with an older engine falls back (decision 7).
- The window's sidebar, bar, `Alt+U` and notices become thinner, and the
  work touches all of them: it goes in steps, each tried in the window.

## Steps

1. **This ADR.**
2. **The module and its answer**: the engine works out where a Task
   stands and what calls, a listed Task carries it, and `counted` reads
   it. The window does not read it yet; a test holds the two equal.
3. **The fact and the clock**: `thread.stands` at each change, and at
   the moments only time brings.
4. **The window reads where a Task stands**, with its own rule only for
   an engine that says none.
5. **The look**: what the Mark shows and what the Agent does, stuck and
   limit with them, said by the engine and drawn by the window.
6. **The window's rule goes**, with `counted.json`, once every machine of
   Roma's runs an engine of step 5. Built: the cases stay as the engine's
   own test table (`apps/agents/engine/src/counted.json`), and a Task of
   an engine that says nothing rests, open.

## Not tried

Nothing is built. How many facts a busy Task says, and whether a slow
link to another machine shows in the Mark, is found in steps 3 and 5.
