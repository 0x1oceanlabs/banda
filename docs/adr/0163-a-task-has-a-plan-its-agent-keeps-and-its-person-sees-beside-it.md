---
status: accepted
date: 2026-12-06
---

# A Task has a Plan its Agent keeps, and its Person sees beside it

_It serves [what we build](../what-we-build.md), principle 7 (Banda is an
adapter, not a Harness): the Plan is Banda's, the same for any Harness's
Agent, and principle 2 (text is the common language): the Agent keeps it
by one call._

Roma, on 2026-12-06: he works with many Agents on long work of several
steps and switches between Tasks. To see where one stands he scrolls its
chat. He wants to see at a glance what is done, what is done now, what
comes next and what is needed of him. His answers that day, on the mock
in `~/Banda/artifacts/task-plan`, are marked _decided_.

## What is wrong today

- The steps of long work live only as text in the chat. They scroll away.
- A Harness's own list (Claude's TodoWrite, Codex's `update_plan`) is of
  one turn: small steps, cleared with the turn, each Harness's its own.
  Banda draws it in the chat as a card named Plan.
- Nothing says, outside the chat, that a step waits for the Person.

## Decisions

1. **A Plan is the Task's** (_decided_). It is the short list of the
   steps of its work, across turns: three to seven as a rule. Each step
   is one line and is to do, doing now, done, or waits for the Person. A
   step that waits says in one line what the Person is to do.
   - The word Plan is the Task's from now. A Harness's list of one turn
     is **Steps**: the chat's card says so. Its names on the wire and on
     disk (`Body::Plan`, `plan_made`) stay as they are.
   - It is no Plan mode, and needs none: it comes as the work does.

2. **The Agent keeps it, by Banda's tool `plan`** (_decided_). Each call
   gives the whole list, as the Harnesses' own lists do, and answers what
   is kept; an empty list clears it; a call with no list reads it. An
   Agent keeps its own Task's Plan only. It is a method of `agents`, so
   the CLI calls it the same way.

3. **Only the Agent changes it** (_decided_). The Person changes it by
   saying so in the Task. The window has no checkbox and no editor.

4. **The engine keeps it on the Task.** It outlives a turn, a restart,
   a change of account or Harness, and goes with the Task to another
   Project or machine. A rewind leaves it: it says where the work
   stands, not what was said.

5. **The Person sees it beside the Task, not in it** (_decided_):
   - the first section of the Task's details card, above its branch and
     pull requests, the whole list;
   - where the Pane is too narrow for the card, the card's button in the
     header says how far it is, "2/5";
   - the Task's row in the sidebar says the same count.

   _Amended 2026-12-29 (Roma, #5769): the card is called Details, a Task's
   and an Arc's, and has one order: For you, the Plan, the work, Goals,
   Keeping an eye on, and what it hears. An Arc's Plan stands folded, with
   the step now under its head, until its Person opens it._

   A step done and a step to do are quiet. The step done now turns only
   while the Task works. Colour is only on a step that waits for the
   Person and on the count while one does: the attention's colour, as a
   row's time takes it (ADR 0098, decision 8).

   A step goes to where it last changed (Roma, 2026-12-06): the whole
   line is a button that shows the Task's messages there, marked for a
   moment. The engine keeps the place with the step, the Task's last
   item as the Agent began it, ended it or set it to wait; a step only
   to do has none. At rest the card looks as before.

6. **The Plan calls no one.** A step that waits changes neither the
   Task's state, nor its Mark, nor what notifies: those are the turn's
   and the Question's. The Plan is where the Person looks, not what
   calls them.

   One thing it does change, by a setting (Roma, 2026-12-06, amending
   this decision and ADR 0098's decision 26): a Task whose Plan has a
   step that waits stays in Your turn after its Person saw it, with the
   look of one that asks, until its Agent says the step waits no more.
   It still calls no one: no sound, no notice, no push. At work it
   stands in Working, and unseen its turn's end says it, as before.
   `waits-in-inbox` in `agents.toml` says it, on by default; off, a
   Task goes to Open once seen, as any other. `banda status` counts it
   among those that wait.

   Nor does Banda start a turn to have it kept (Roma, 2026-12-06). A
   Plan with steps not done, which the last turn ended without, may say
   what is no longer so: its Agent reads a line of that before the next
   message it gets, once, until it keeps the Plan again.

7. **The tool's words and the Banda skill say when.** For work of
   several steps that outlasts a turn, agreed with the Person or plain
   from what they asked. Not for every Task, and not in place of the
   Harness's own list. The steps are in the Person's language, short,
   and say outcomes, not commands. The Agent updates it as a step
   starts, ends or comes to wait, and says it is for the Person: so they
   see how long work moves without reading the chat.
   - _Changed on 2026-12-06, on the first pass on real work._ "Outlasts
     a turn" kept a Plan out of the commonest long work, one turn of
     many minutes: an Agent told so kept none there. The words say
     "long work of several steps, in a turn or many" now, and a quick
     Task still needs none.

## Consequences

- A Person who comes back to a Task reads four things in the card: what
  is done, what is done now, what is next, what is theirs.
- `agents` keeps one more thing of a Task and has one more tool.
- The glossary's Plan changes its meaning; the chat's card its title.

## Steps

1. **This ADR.**
2. **The engine, the tool and the card's section**, with the header's
   count and the skill's words.
3. **The count in the sidebar's row.**
4. **A pass on real work**, on Claude and Codex: whether Agents keep it
   unasked, how the words read, what gets in the way.
