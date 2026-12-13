---
status: accepted
date: 2026-12-13
---

# A Person has one main Arc, and the Arcs under it are one folder of chats

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
the Person, the Agent and the machine) and principle 8 (built for one
Person first, in the shape of a network), and the Arc line of 1.0 (#2748).
It amends ADR 0185: decision 2 (no Arc above another), decision 3 (the
first Arc deleted as any Task), decision 4 (never an Agent's call) and
what it left open, fork 8 (how the window and the phone show Arcs) and
fork 1b (an Agent that makes an Arc)._

ADR 0185 left fork 8 to #2742, the window-space redesign, with its mock.
Roma chose there, by question cards and in its chat, from 2026-12-12 to
2026-12-13; each choice is a row of
`~/Banda/artifacts/window-space/decisions.md` (rows 66–81), with the
prototype's file that shows it. Two choices change what ADR 0185 decided,
not only how it looks:

- **"Арк есть главный и под ним другие"** (row 76): one Arc stands above
  the others. ADR 0185, decision 2, had "no Arc stands above another".
- **The main Arc makes an Arc itself** (row 76): ADR 0185, decision 4, had
  "never an Agent's call", and left an Agent that makes one open (fork 1b).

What an Arc is stays ADR 0185's: a kind of Task, free as any trusted Agent,
woken by what is useful, with no bound of its own. Routing stays decision
7's: Roma kept it ("Можно несколько", "Берёт главный").

## Decision

1. **One main Arc for each Person, the others under it.** The Arc made at
   once with the first machine (ADR 0185, decision 3) is the Person's main
   Arc. Every Arc made after is under it, one level deep: no Arc is under
   one that is under the main Arc. The agents module writes which Arc is
   main, as it writes the kind, and the card carries it, so the window, the
   CLI and an Agent read it alike. A team member's main Arc is their own,
   as ADR 0185 has it.

   Two machines apart may each elect a main. Once they meet, the Arc with
   the lower ID stays main on both, whichever was main longer, and the
   other is an Arc under it with all it held. So a machine that elected
   alone may bring the main with it: that is chosen, not a bug (central,
   #3206, for 1.0).

2. **The main Arc is never deleted, nor turned back into a Task.** The
   Person untrusts its Project as any Project; it is then an Arc that does
   nothing until trusted again, and stays main. An Arc under it is deleted,
   archived or turned back into a Task as any Arc is.

3. **What an Arc hears, and whom a fact wakes, stay ADR 0185's decision
   7.** An Arc under the main one hears its Project, the Projects it names,
   or every Project, and several may hear every Project. The main Arc hears
   every Project. A fact wakes the Arcs that name its Project, and only
   when none does, those that hear every Project, the main Arc among them.
   An Arc under it that is away is as one that does not answer (ADR 0185,
   slice 2): its Project's facts go to those that hear every Project. Only
   what is written to that Arc itself waits for it.

   A wake says which news a Task's turn was on when Banda opened it on an
   App's news: the turn keeps that wait's label, in the App's word and
   none of the Task's (`agents_turns.news`), and the wake carries it as
   `told`: not for a Task woken from Later, nor from a Project not
   trusted, and an older engine leaves it out (_added_ on 2026-12-13 by
   central's word on #3300).

4. **What an Arc hands up reaches the main Arc.** An Arc under the main one
   tells it what is the Person's to see, by ADR 0166's one road, as one Task
   tells another. Nothing new is carried; it is a use of the road.

5. **The main Arc may make an Arc under it** (fork 1b decided). The Person
   makes one by "New Arc" or "Make this Arc…" (ADR 0185, decision 4); the
   main Arc by `agents.make_arc` too, through the same method. What it made
   is a card in its chat. Only the main Arc may; an Arc under it may not,
   so no tree grows deeper than one level.

6. **The window shows Arcs as one folder of chats, at the sidebar's top**
   (fork 8, rows 66–78). The main Arc's line is the folder's head; the Arcs
   under it are lines below it, then "New Arc". Each line is an orb, the
   name (the main Arc's bold) and the count of the Person's unread messages
   in it; an Arc whose machine is away is dim. Folded, the head counts the
   whole folder, and the Arc open now stays in sight. A line opens its Arc
   as a Task's card: a messenger's chat with replies and reactions, and a
   side panel with the Tasks it leads and its Details. "Make this Arc…" is
   in a Task's menu.

7. **The phone opens on the sidebar's list** (fork 8, row 79): the Arcs'
   folder at the top, then the Tasks, as a messenger opens on its chats. An
   Arc's chat opens whole, and its Tasks are behind a button in its head.

8. **The engine counts and keeps what the window shows.** What the window
   draws comes from the cards, never from the window's own count (the
   window's rule 2, the engine decides):
   - each Arc's count of unread messages, and its folder's sum: the
     engine of each machine counts its own Arcs, and each Project's list
     says its Arcs' sum (`arcs`); the window adds the lists' sums as it
     joins their lists, and says the sum is partial where a machine did
     not answer (central, 2026-12-13: who adds across machines, not who
     counts);
   - which Tasks an Arc leads (`led_by`, which ADR 0185 left for a
     hierarchy; the side panel's Tasks need it);
   - a message's reply, what it quotes, and its reactions;
   - how many messages wait for an Arc that is away.

9. **A reaction reaches the Arc and wakes nothing** (row 81). It is a short
   answer the Arc reads with what comes next: 👍 is "go on". It opens no
   turn.

## What it amends

- **ADR 0185, decision 2**: "no Arc stands above another" gives way to one
  main Arc (decisions 1, 5 here). "As many as the Person makes" stays.
- **ADR 0185, decision 3**: the first Arc is the main one and is never
  deleted (decision 2 here); its Project is untrusted as any.
- **ADR 0185, decision 4**: "never an Agent's call" stays for every Agent
  but the main Arc (decision 5 here).
- **ADR 0185, what is not decided**: fork 8 and fork 1b are decided here;
  `led_by` comes (decision 8 here).

## What is not decided here

- **Where reactions and replies are kept** on disk, and how they cross
  machines: the note of the slice that builds them.
- **An Arc's look** (its orb and sign): a mock of its own, after #2742.
- **The phone app**: later (Roma, 2026-12-13).
- **Whether the Person may name another Arc main**: nobody asked yet.

## Slices

Roma chose on 2026-12-13 what is built first and what waits until after
1.0.

1. **Main and under** (decisions 1–5): the field, `agents.make_arc` from the
   main Arc, the deletion refused. ADR 0185's slice 2 (#3161) stands as
   built: whom a fact wakes does not change.
2. **What the window counts** (decision 8): each Arc's unread count and its
   folder's sum, the away count, then `led_by`. A note in a sub-issue of
   #2748 first.
3. **The window** (decision 6): the Arcs' folder with its counts comes
   with the new window's first slice (#2742); the Tasks an Arc leads after
   `led_by`.
4. **After 1.0**: a reply with its quote and reactions (decisions 8 and
   9, and their part of decision 6), and the phone (decision 7) with the
   phone app.

## Checks that hold it

- A test that only `agents.make_arc` writes which Arc is main, that a
  Person has one, and that deleting it or turning it back is refused.
- A test that an Arc under the main one may not make an Arc.
- A test that a reaction opens no turn.
- A test that the window's unread counts come from the cards: the window
  counts nothing itself.
