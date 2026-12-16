---
status: accepted
date: 2026-12-12
---

# Arc is a kind of Task: one made at once, more by the Person's gesture, free as any trusted Agent

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
the Person, the Agent and the machine), principle 5 (a network with no
centre) and principle 8 (built for one Person first, in the shape of a
network), and story 1 (one Banda on every machine): a Person with many
Tasks on many machines has an Agent that keeps the whole in view and tells
them what waits. It is the Arc line of 1.0 (#2748, `track:arc`). It
decides ADR 0166's decision 10 (a proactive Agent), left open there._

The central session has led Roma's tracks for weeks as an ordinary Task
(#2682). What it lacked: a place the Person finds at once, a wake when a
Task anywhere comes to the Person's turn, and a list of what waits that is
not cut at the latest 50. Slice A gave the list (#3071, `tasks` with
`waits`, which names a machine that did not answer whole). This ADR
decides what an Arc is; the wake and the window are its slices.

Roma chose, by question cards in the central Task and in its chat, on
2026-12-12 (each written in #2748):

- **Who makes one (fork 1): the Person's gesture, "один предлагаю
  создавать сразу для человека по умолчанию".** One Arc is made for a
  Person at once; "Make this Arc" takes a Task that leads already.
- **How many (fork 2), first: one Arc Main for each Person in 1.0, and
  no channels.**
- **Fork 2 changed the same day, in his words: "я бы несколько Arc сразу
  делал, потому что по сути это тоже Task с доп. функциями и особым видом
  визуально".** As many as the Person makes.
- **Where the first lives (fork 3): a Project of its own, "Arc", on one
  machine,** trusted at birth, its memory as files in its folder.
- **A team (fork 9): each member has their own.**
- **What it may do (the mandate): "давай не ограничивать там, где не
  нужно, потому что всё равно расширять; моё предложение — давать
  полную свободу, а ограничивает пусть человек настройками."** None of
  the three mandates offered (Watcher, Steward, Digest).

Forks 5, 6, 7 and 10 follow from these and are a step's design; the
central session took the agents lead's picks. Fork 8 (how the window and
the phone show Arcs) goes to Roma with its mock and #2742, as an amendment
of this ADR; nothing below waits for it.

## Decision

1. **Arc is a kind of Task.** A Task's row in the agents module has a
   `kind`: `task` or `arc`. An Arc is a Task with more to it: its wake
   (decision 6) and, with fork 8, its place and look in the window.
   Nothing else differs. The agents module is the kind's one writer,
   through one method, `agents.make_arc`. The kernel learns nothing new:
   an Arc's rights are its Project's, as any Task's are. The card and the
   contract carry the kind, so the window, the CLI and an Agent read it
   alike.

   _Made exact 2026-12-17 (central, on #3299's note): a new Arc is a Task
   started with `agents.send { arc }`, an Arc from its first message in one
   write. The kind keeps its one writer, `arcs.rs`, which both methods
   call; only `agents.make_arc` changes the kind of a Task there is._

2. **As many as the Person makes.** No count is held, on a machine or
   across them, and no Arc stands above another: several Arcs are what
   channels were to be, with no kind of their own. In a team each member
   makes their own; an Arc speaks for one Person, sees what their role
   lets them see (ADR 0179) and spends their account.

   _Amended 2026-12-13 by [ADR 0187](0187-a-person-has-one-main-arc-and-the-arcs-under-it-are-one-folder-of-chats.md): one Arc is the Person's main
   Arc, and the others are under it, one level deep._

3. **One is made at once, with the Person's first machine.** The first
   run (ADR 0059) makes a Project "Arc" on that machine, trusted, and an
   Arc in it, with the Harness the first run made ready. Setting up one's
   own machine is the Person's gesture, and the trust is part of it: no
   Agent trusts a Project (ADR 0162, decision 3). The Person untrusts it,
   or deletes it, as any Project.

   _Amended 2026-12-13 by [ADR 0187](0187-a-person-has-one-main-arc-and-the-arcs-under-it-are-one-folder-of-chats.md): this Arc is the main one, and
   it is never deleted._

4. **More are the Person's gesture.** "New Arc" in any Project starts an
   Arc there. "Make this Arc" turns any Task of a trusted Project into
   one, a lead's among them: the Task stays in its Project with its
   history and gets the kind `arc`; nothing is archived, and every Arc
   made before stays an Arc. Both are a gesture on one of the Person's
   devices, never an Agent's call (fork 1b, below). The same method turns
   an Arc back into an ordinary Task. An Arc lives in the Project it was
   made in, and keeps its memory as files in that Project's folder (ADR
   0156); this ADR gives Arcs no memory they share.

   _Amended 2026-12-13 by [ADR 0187](0187-a-person-has-one-main-arc-and-the-arcs-under-it-are-one-folder-of-chats.md): the main Arc may make an Arc
   under it, by the same method (fork 1b)._

   _Made exact 2026-12-15 (Roma, on a card in the central Task, after the
   table of three layouts, #2748): "that Project's folder" is its Memory,
   `memory/`, kept in the Project's data in Banda by the Project's id (ADR
   0156, decision 3), not in its working folder, where it would land in the
   repository and differ in each Copy. Each Arc has a folder of its own
   there, `memory/arcs/<arc>/`: its `MEMORY.md`, an index given whole at
   each of its turns; its log by day, `log/<date>.md`, appended as its
   turns end, so the Person reads what it did; and its topic files. The
   Project's own `memory/MEMORY.md` stays above them, for every Task. One
   Arc reads another's index and writes none of it: they talk by messages
   (ADR 0166). Not chosen: one Memory shared with the Project's Tasks, and
   an Arc's folder as a git repository with a commit per turn, which can
   come later over this layout without moving a file._

5. **It may do whatever an Agent of its Project may,** and has no list of
   its own. In a trusted Project that is all an Agent of one may (ADR 0162,
   decisions 1, 2, 6, 7; ADR 0166): read every card on every machine, tell
   and send to any Task, start, rename, move and put off Tasks. What stays
   the Person's stays so for every Agent, not as a bound on Arc: answering
   a Question and trust (ADR 0162, decision 3), and a gesture where the
   Person's is needed (ADR 0083). It gets no right another Agent of its
   Project lacks: Arc is a place and a wake, not a power.

6. **What is useful wakes it, by its kind.** The agents module, which
   alone knows the kind, opens an Arc's turn when, on any of the Person's
   machines it reaches:
   - a Task comes to the Person's turn;
   - a turn fails;
   - a pull request a Task watches ends its checks, or is merged or
     closed;
   - a time the Arc or the Person set comes;
   - an account a Task runs on passes the Person's `[limits] warn`, once
     for a window (_added_ on 2026-12-16, #3449; until limits are read
     with no window open, only while one is, ADR 0043, decision 4).

   What comes while the Arc's turn runs, or in one burst, is one turn:
   that is how a wake works, not a bound. No other Task gets a wake on
   another Project's facts by this decision.

7. **What an Arc hears is its own setting, and a fact wakes one voice.**
   An Arc hears either every Project of its Person, or the Projects it
   names; by default every Project. A fact of a Project wakes the Arcs
   that name that Project; only when none names it does it wake those
   that hear every Project. So several Arcs do not tell the Person the
   same thing of one fact. The setting is the Person's, and the card
   carries it, so the rule is read from the cards on every machine and no
   machine decides.

8. **It has no bound of its own.** No "one turn in ten minutes", no
   number a day, no silence after silence. The bounds are the Person's
   settings, off until they set one: which of decision 6's facts wake it,
   how often at most, how many turns a day. The Person's Quiet (ADR 0181)
   and putting an Arc off stop it as they stop any Task, and the guard
   every Task has against turns Banda opens in a row (`IN_A_ROW`) stays
   as it is. How many turns a day is `[arc] turns-a-day` in the Arc's
   machine's `agents.toml`, counted from midnight on its clock: past it,
   a wake's line waits for the Arc's next turn. News the Arc waits on
   counts but still opens its turn, as it asked for it, and a Person's
   message is never counted (_added_ on 2026-12-13, #3300).

9. **Away as any Task, and it catches up once.** An Arc lives on its
   Project's machine. While that machine is off, it is away, as every Task
   there is, and its card says so. When the machine comes back, it reads
   once what gathered while it was away, from where it last read: one
   turn, not one for each fact. It moves to another machine only as its
   Project or its Task does, by the Person's move (ADR 0116, ADR 0184): no
   rule of its own.

10. **Any Harness, the Person's choice.** As for any Task: an Arc spends
    its own account, and what it spent is shown with it (the window's part
    comes with fork 8).

## What is not decided here

- **How the window and the phone show Arcs** (fork 8), and how the window
  lays out several: with its mock and #2742, as an amendment of this ADR. Until then an Arc
  shows as any Task's card, with its kind.
- **An Agent that makes an Arc** (fork 1b): after the Person's gesture has
  run.
- **Channels** are no kind of their own: several Arcs take their place.
  A Task led by an Arc (`led_by`, #2748) comes only if a hierarchy is
  needed.

_Amended 2026-12-13 by [ADR 0187](0187-a-person-has-one-main-arc-and-the-arcs-under-it-are-one-folder-of-chats.md): fork 8 (the window and the
phone) and fork 1b are decided there, and `led_by` comes._

## Slices

1. **The kind**: `kind`, `agents.make_arc` either way, the "Arc"
   Project made at the first run, "New Arc" and "Make this Arc". Its note
   is a sub-issue of #2748, first.
2. **The wake and its settings** (decisions 6 to 9): a note in a sub-issue
   first. Before `waits` is what wakes an Arc, `partly` says why a machine
   answered in part, and a reader not let to look is told so, never given
   an empty list (#2748, the review of slice A). When the machine of an Arc
   that names a Project does not answer, those that hear every Project
   wake for it: two voices are better than none.
3. **The window and the phone**, after fork 8's mock.

## Checks that hold it

- A test that only `arcs.rs` writes the kind, for `agents.make_arc`, a new
  Arc's `agents.send` and the election of a main Arc (ADR 0187).
- A test that a fact wakes the Arcs that name its Project and not those
  that hear every Project; those when none names it, or when the machine
  of the one that names it does not answer.
- A test that the wake opens one turn for a burst, and none when the
  Arc's setting, the Person's Quiet or putting it off says not to.
