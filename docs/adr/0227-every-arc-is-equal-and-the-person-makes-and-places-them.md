---
status: accepted
date: 2026-12-28
---

# Every Arc is equal, and the Person makes and places them

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
the Person, the Agent and the machine) and principle 5 (a network with no
centre), and the Arc line of 1.0 (#2748). It amends
[ADR 0187](0187-a-person-has-one-main-arc-and-the-arcs-under-it-are-one-folder-of-chats.md),
decisions 1 to 8, and
[ADR 0220](0220-an-arc-is-told-of-other-tasks-only-while-it-asked-to-be.md),
decisions 3 and 4, and brings back
[ADR 0185](0185-arc-is-a-kind-of-task-one-made-at-once-more-by-the-persons-gesture-free-as-any-trusted-agent.md),
decisions 2 to 4, as they were first written._

Roma's words, on 2026-12-28, on the Arcs in the sidebar:

> «вот эта вот идея с одним главным арком и вложенными в нем, она плохая. Я
> думаю, что надо просто, чтобы человек мог создавать, ну, арки, какие ему
> нужны, и гнать их там, где ему удобно, нужно.» (the idea of one main Arc
> with others nested in it is a bad one; a person should simply make the
> Arcs they need, and run them where it suits them.)

Asked the same day where Arcs stand with no main one, among what the Person
pinned or in a section of their own, Roma chose **«Свой раздел»** (a section
of their own).

The first draft of this page Roma did not accept: «Пока не принимаем, потому
что надо продумать до конца, как это должно работать» (not yet: how it is to
work has to be thought through to the end). So it now follows an Arc from
its making to its deletion. Asked who writes to the Person where two Arcs
know of one Task, the one that leads it, every one that subscribed, or one
the Person picked, Roma chose **«Все, кто подписан»** (every one that
subscribed), which is ADR 0220, decision 2, as it stands.

Roma accepted this page the same day, asked «Арки целиком, от создания до
удаления: берём это решение?» (Arcs as a whole, from making to deletion: do
we take this decision?). Offered: «Берём», «Берём, строить позже», «Ещё
думаем». Answered: **«Берём, строить позже»** (we take it, build it later):
the code comes after Banda UI is approved.

## Context

ADR 0187 set one Arc above the others for two reasons: someone had to take
the news no other Arc took, and someone had to be the one voice to the
Person. ADR 0220 took the first reason away: an Arc is told of other Tasks
because it subscribed, and no rule picks one among them. What is left of
"main" is a mark with a cost:

- machines elect it, read each other every ten minutes to hold it, and turn
  one of two back when they meet;
- the Person may not delete or archive that one Arc, nor turn it back into
  a Task, though they made it;
- the window nests every other Arc in it, whatever they are for.

## Decision

1. **No Arc stands above another.** A Person has as many as they make, none
   among them. There is no main Arc, no election, and no Arc under another.
   What one Arc tells another it tells by message, as any Task does (ADR
   0166).

2. **Any Arc is archived, deleted or turned back into a Task.** Nothing is
   refused because it is the first, or the last. A Person with no Arc has
   none: Banda makes none in its place. Before it is deleted, the Person is
   told what goes with it: the Tasks it leads, what it waits on, its goals.
   They hand its Tasks to another Arc (decision 8) or leave them led by
   none. No Task is deleted with it, and its goals and its Memory stay as
   files. Archived or turned back, they are asked the same where anything is
   lost (decision 8).

3. **The Person alone makes an Arc**, by "New Arc" or "Make this Arc…". No
   Agent does, an Arc's neither: it may offer it, by a Question or in words.

4. **The first Arc is told of every Task from its start; any other begins
   with no subscription.** An Arc started while its Person has none listed
   starts with `person` (ADR 0220, decision 1), asked for in the same write
   as its first message. From then on it is a subscription as any: its Agent
   takes it off, "Stop waiting" ends it, and Banda never gives it again: only
   the Person does, as an Arc that has it goes (decision 8).
   Two first Arcs, made on two machines that could not see each other, are
   both told. Where several Arcs know of one Task, every one that
   subscribed is told and may write to the Person; who speaks is theirs to
   agree on by message (ADR 0220, decision 2).

5. **What an Arc hears is what its Person chose for it**, every Project or
   those it names (ADR 0207, decision 1), the first one's too. No Arc hears
   every Project because of what it is.

6. **The window shows them in a section of their own, "Arcs", first in the
   sidebar's list.** One line each: its face, its name, and what of it waits
   for the Person. The Person drags a line where they want it among the
   Arcs, and the order is theirs on every machine. "+" at the section's head
   is "New Arc". The section folds as any, and folded it says what waits in
   all of them. An Arc stands nowhere else in the list, so it is not pinned.
   With no Arc there is no section: "New" makes the first. The phone's list
   opens the same way.

   _What a line says was settled on 2026-12-29: Roma saw it built with a
   number and a dot, didn't see what they mean, and chose **«А. Только лицо
   и жирное имя, вливать»** (only the face and a bold name, merge it). A
   line speaks as a Task's row does. Its face says the state, and its name
   is at 500 while the Arc calls the Person: something waits for them, or
   its Agent wrote what they haven't seen. There is no number and no dot.
   Folded, the head shows the face of the loudest Arc that calls. A Task the
   Arc leads calls from its own row, and only where the list hides it does
   the Arc's line call for it._

7. **At the update** the Arc that was main keeps its name, its chat and its
   subscriptions, and goes on hearing every Project, now as its own setting.
   It loses only the mark. Nothing is told to anyone: nothing they do
   changes.

8. **A Task's lead is handed from one Arc to another.** The Arc that leads a
   Task may hand it on, and so may the Person, of any Arc's. From then the
   other leads it: it stands among that one's Tasks, and that one's
   `started` covers it. The Task goes on as it was, and a line in it says
   who leads it now. An Agent hands on only what its own Arc leads, and
   takes none.

   _What is handed on as an Arc goes was settled on 2026-12-29. Asked
   «Спрашивать, кому передать Задачи, когда убираешь Arc?» (Do we ask whom
   to hand the Tasks to, when you put an Arc away?), with a picture of the
   question, Roma chose **«Берём, передавать всё»** (we take it, hand on
   everything). An Arc's work is the Tasks it leads and being told of every
   Task, as one choice: the Arc picked leads the ones and is told of the
   others, of the Projects it hears. The question says what is lost, opens
   on "No one", and stands before an archive and a turning back only where
   something is, before a delete always._

9. **An Arc runs where its Person puts it.** "New Arc" asks its Project and
   its machine, and says where the machine sleeps that the Arc sleeps with
   it. The Arc's menu has Move to Project and Later, as a Task's has: moved,
   it takes its Memory, its goals and its subscriptions along (ADR 0116,
   ADR 0184); put off, it is stopped as any Task is (ADR 0185, decision 8).
   _Corrected 2026-12-30 (#5807): an ordinary Task put off is not stopped:
   what it waits on still opens its turn. An Arc its Person put off is: no
   news of a Task, nothing it waits on and no time of its own opens its turn,
   and as it wakes it is told of all that waited, in one. A message to it
   goes through. One its own Agent put off is woken by what it waits on, as
   before._

   _Added 2026-12-29: the machine in "New Arc" comes with
   [ADR 0231](0231-new-is-one-page-and-says-what-starts-in-which-project-and-on-which-machine.md)._

## What it amends

- **ADR 0187**: decisions 1, 2, 4 and 5 go, with the election. Of decision 3
  goes what ADR 0220 had left: that the main Arc hears every Project.
  Decisions 6 and 7 give way to decision 6 here. Of decision 8 the folder's
  sum is the section's; the rest stands, but that who leads a Task may
  change (decision 8 here). Decision 9 stands.
- **ADR 0220**: decision 3 gives way to decision 4 here. What decision 4 did
  at its update stays done. The rest stands: `person` alone brings an
  account's limit, whichever Arc has it.
- **ADR 0185**: decisions 2, 3 and 4 bind again as first written, without
  the notes ADR 0187 added to them.

## Consequences

- An Arc's code gets smaller: the election, its reads between machines and
  the refusals for the main Arc go.
- A Person who deletes the one Arc told of every Task is told by none until
  another subscribes. The Tasks still stand at their turn in the list, and
  notices come as they do.
- An Arc whose machine is off is only away. None takes its place, as since
  ADR 0220.
- **An older Banda** may still elect one of its own Arcs and call it main
  until it is updated. A newer one says no Arc is main, writes none, and
  takes no part. The field `main` stays in the contract, never said, until
  no Banda that reads it is supported.

## Not chosen

- **Arcs among what is pinned**, each where the Person puts it in the whole
  list: Roma was shown both in the mock and chose the section.
- **A main Arc the Person names.** It keeps the mark and all it costs, for a
  choice a subscription makes already.
- **The Arc that leads a Task alone is told of it**, and **one Arc the
  Person picked writes for all**: Roma was offered both, and kept that every
  one that subscribed is told.
- **Any Arc may make an Arc.** With none above another there is no bound on
  how many they make, and an Arc is woken unasked and spends its Person's
  account. An Agent that needs hands starts a Task.

## What is not decided here

- **Where the order is kept**, and how it crosses machines: the slice's
  note.
- **How a Task is handed on in words**: the method, and what of it the
  window offers beside the delete's question, are its slice's note.

## Slices

1. **The engine**: the mark, the election and its refusals go; a first
   Arc starts with `person`; the glossary, the skill's topic `arc` and the
   agents README say it.
2. **The window**: the section, its order, "+" and its fold, in place of
   the folder.
3. **Where it runs**: the machine in "New Arc", and Move and Later in an
   Arc's menu.
4. **Handing on**: a Task's lead, then the question before an Arc is
   deleted.

## Checks that hold it

- An agents test that only a Person makes an Arc, and an Arc's Agent is
  refused.
- An agents test that the first Arc is deleted, archived and turned back as
  any, and none is made in its place.
- An agents test that an Arc started with none listed has `person`, the
  second has none, and one taken off does not come back at the engine's
  start.
- A test of the update: the Arc that was main keeps its subscriptions, and
  another machine that still calls one main changes nothing here.
- An agents test that a Task handed on wakes the Arc it went to by its
  `started`, and the one it left no more; and that an Agent hands on no
  Task another Arc leads.
- An agents test that an Arc deleted takes no Task with it.
- A window test that every Arc stands in the section once, in the order its
  Person put them.
