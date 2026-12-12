---
status: accepted
date: 2026-12-12
---

# Arc is a kind of Task: one for each Person, made at once, and free as any trusted Agent

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
the Person, the Agent and the machine), principle 5 (a network with no
centre) and principle 8 (built for one Person first, in the shape of a
network), and story 1 (one Banda on every machine): a Person with many
Tasks on many machines has one Agent that keeps the whole in view and
tells them what waits. It is the Arc line of 1.0 (#2748, `track:arc`),
"Arc Main". It decides ADR 0166's decision 10 (a proactive Agent), left
open there._

The central session has led Roma's tracks for weeks as an ordinary Task
(#2682). What it lacked: a place the Person finds at once, a wake when a
Task anywhere comes to the Person's turn, and a list of what waits that is
not cut at the latest 50. Slice A gave the list (#3071, `tasks` with
`waits`, which names a machine that did not answer whole). This ADR
decides what an Arc is; the wake and the window are its slices.

Roma chose, by question cards in the central Task, on 2026-12-12 (each
written in #2748):

- **Who makes it (fork 1): the Person's gesture, "один предлагаю
  создавать сразу для человека по умолчанию".** One Arc is made for a
  Person at once; "Make this Arc" takes a Task that leads already.
- **How many (fork 2): one Arc Main per Person in 1.0, no channels.**
  Channels are decided later with the spaces of the window (#2742).
- **Where it lives (fork 3): a Project of its own, "Arc", on one
  machine,** trusted at birth, its memory as files in its folder.
- **A team (fork 9): each member has their own Arc Main.**
- **What it may do (the mandate): "давай не ограничивать там, где не
  нужно, потому что всё равно расширять; моё предложение — давать
  полную свободу, а ограничивает пусть человек настройками."** None of
  the three mandates offered (Watcher, Steward, Digest).

Forks 5, 6, 7 and 10 follow from these and are a step's design; the
central session took the agents lead's picks. Fork 8 (where the window and
the phone show Arc) goes to Roma with its mock and #2742, as an amendment
of this ADR; nothing below waits for it.

## Decision

1. **Arc is a kind of Task.** A Task's row in the agents module has a
   `kind`: `task` or `arc`. There is no value for a channel until
   channels are decided. The agents module is its one writer, through one
   method, `agents.make_arc`. The kernel learns nothing new: an Arc's
   rights are its Project's, as any Task's are. The card and the contract
   carry the kind, so the window, the CLI and an Agent read it alike.

2. **One Arc Main for each Person.** Not one per machine, and none for a
   team: in a team each member has their own, which speaks for that one
   Person, sees what their role lets them see (ADR 0179) and spends their
   account. `make_arc` refuses a second Main where another answers on any
   of the Person's machines. Two made apart, while a machine was away,
   both show when it comes back, and the Person keeps one: no machine
   decides alone (principle 5).

3. **It is made at once, with the Person's first machine.** The first run
   (ADR 0059) makes a Project "Arc" on that machine, trusted, and an Arc
   Main in it, with the Harness the first run made ready. Setting up one's
   own machine is the Person's gesture, and the trust is part of it: no
   Agent trusts a Project (ADR 0162, decision 3). The Person untrusts it,
   or deletes it, as any Project. A Person who deleted theirs makes one
   again by "New Arc".

4. **"Make this Arc" takes a Task that leads already.** It is the
   Person's gesture on a Task of a trusted Project, never an Agent's call.
   The Task keeps its history and its Project, and becomes the Main; the
   Main before it becomes an ordinary Task and is archived, not deleted,
   so the Person may undo it. The "Arc" Project stays: its folder keeps
   the memory, which the new Main reads and writes there, its reach being
   all its Person's Projects (ADR 0162, decision 2).

5. **It may do whatever an Agent of a trusted Project may,** and has no
   list of its own: it reads every card on every machine, tells and sends
   to any Task, starts, renames, moves and puts off Tasks (ADR 0162,
   decisions 1, 2, 6, 7; ADR 0166). What stays the Person's stays so for
   every Agent, not as a bound on Arc: answering a Question and trust
   (ADR 0162, decision 3), and a gesture where the Person's is needed
   (ADR 0083). It gets no right another trusted Agent lacks: Arc is a
   place and a wake, not a power.

6. **What is useful wakes it, by its kind.** The agents module, which
   alone knows the kind, opens Arc's turn when, on any of the Person's
   machines it reaches:
   - a Task comes to the Person's turn;
   - a turn fails;
   - a pull request a Task watches ends its checks, or is merged or
     closed;
   - a time Arc or the Person set comes.

   What comes while Arc's turn runs, or in one burst, is one turn: that is
   how a wake works, not a bound. No other Task gets a wake on another
   Project's facts by this decision.

7. **It has no bound of its own.** No "one turn in ten minutes", no
   number a day, no silence after silence. The bounds are the Person's
   settings, off until they set one: which of decision 6's facts wake it,
   how often at most, how many turns a day. The Person's Quiet (ADR 0181)
   and putting Arc off stop it as they stop any Task, and the guard every
   Task has against turns Banda opens in a row (`IN_A_ROW`) stays as it is.

8. **Away as any Task, and it catches up once.** Arc lives on its
   Project's machine. While that machine is off, Arc is away, as every
   Task there is, and its card says so. When the machine comes back, Arc
   reads once what gathered while it was away, from where it last read:
   one turn, not one for each fact. Arc moves to another machine only as
   its Project does, by the Person's move (ADR 0184): no rule of its own.

9. **Any Harness, the Person's choice.** As for any Task: Arc spends its
   own account, and what it spent is shown with it (the window's part
   comes with fork 8).

## What is not decided here

- **Where the window and the phone show Arc** (fork 8): with its mock and
  #2742, as an amendment of this ADR. Until then Arc Main shows as any
  Task's card, with its kind.
- **Channels**: later, with #2742. The working assumption is a relation
  on the led Task (`led_by`, #2748), not one channel per Project and not
  a list a channel keeps.
- **An Agent that makes an Arc** (fork 1b): after the Person's gesture has
  run.

## Slices

1. **The kind**: `kind`, `agents.make_arc`, the "Arc" Project made at the
   first run, one Main per Person, "Make this Arc". Its note is a
   sub-issue of #2748, first.
2. **The wake and its settings** (decisions 6, 7, 8): a note in a
   sub-issue first. Before `waits` is what wakes Arc, `partly` says why a
   machine answered in part, and a reader not let to look is told so,
   never given an empty list (#2748, the review of slice A).
3. **The window and the phone**, after fork 8's mock.

## Checks that hold it

- A test that only `agents.make_arc` writes the kind.
- A test that `make_arc` refuses a second Main among the machines that
  answer, and that two made apart both show.
- A test that the wake opens one turn for a burst, and none when the
  Person's setting, Quiet or putting Arc off says not to.
