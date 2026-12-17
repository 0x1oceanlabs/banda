---
status: accepted
date: 2026-12-10
---

# A machine says a word of its own on the road between machines, by its proved key

_It serves [what we build](../what-we-build.md), story 1 (a day's work
across the Person's machines and devices) and rule 2 of
[the window](../window.md) (the engine decides). It amends ADR 0166,
decision 6, and ADR 0106, decision 4 (a Pane closed while its machine is
away). It is step P1-8b of
[the refactoring plan](../research/2026-12-07-deep-refactor-plan.md),
track `client` (#2571, #2751)._

The road between machines carries only an Agent's command (ADR 0166,
decision 6): `ModuleProject::deliver` gives `Machines::bring` a
`Carried { from, author }`, and the receiving kernel runs it as that
Agent. A Pane of another machine's Project standing or leaving here
(`pane.shown`, `pane.left`) is no Agent's word. It is this machine's
word for a Person's gesture. So the page carries the leaving today
(`client/core/src/left.ts`, `keptAway` in `client/web/src/registry.tsx`),
and a terminal there stops when any one of its Panes on two machines
closes (#2447).

Roma, on 2026-12-10, chose **A** of #2751's three: _"A machine may say a
word to another machine in its own name, by the host key the door
proved. Only for methods a module marked as 'comes from a machine', and
without a Person's rights."_ His reason: the receiver records the
holder of a Pane by the proved host key, not by what the message says,
so a machine can let go only of what is its own.

## Decision

1. **A carried word names who says it.** `Carried`'s author is an Agent,
   as now, or the sending machine itself. The machine is never named in
   the word: it is the host key the door proved as the machine came in
   (ADR 0164, decision 6). A machine speaks for no other machine.

2. **Only a method marked so.** A module marks the methods a machine's
   word may run where it marks those that arrive from another Project:
   `Module::arrives` says `Arrives::FromMachines` of it, and of no
   method both. The kernel refuses a machine's word to any other
   method before its module hears it, and an Agent's to one so marked. The
   first, and for now the only one, is `workspaces.stood`: it says
   `pane.shown` or `pane.left` there for the sending machine's Pane and
   does nothing else.

   _Amended 2026-12-17 (#2897), once Roma accepts it: the workspaces keep
   which Panes a machine said stand here until that machine is removed
   from the network, and then say `pane.left` for each. What a machine may
   do does not change: no new right, no new method, and nothing of
   another machine's or of this one's is touched._

3. **No Person's rights.** The receiving call stands as the machine,
   `Participant::Machine`. No role and no trust names a machine, so it
   stands as no Person and takes none of their rights. The access rule
   lets a machine run the methods marked for it and nothing else: the
   mark is its whole right. What it writes names the machine as its
   author.

4. **Holders by the proved key.** The terminal keeps the holders of a
   shell by (machine, device, Pane). On the receiving machine, the
   machine is taken from the proved host key (`Call::delivered_from_machine`),
   never from the word. So a `pane.left` lets go only of what the
   sending machine holds itself, never another machine's or a local
   device's.

5. **While the other machine is away.** The engine that keeps the
   arrangement carries the word, kept in its outbox while that machine
   is away and sent once it is back, the last word per Pane. It is kept
   7 days, as ADR 0106, decision 4 says. Its rule to drop a close once
   the machine's `boot` changed goes: a shell outlives its engine in its
   holder (ADR 0175), so the close still has a shell to end. The page's
   queue, `left.ts` and `keptAway` go with it.

## Not chosen

- **B, a second door beside `network.meet`** for what a machine says.
  It would be a second road for one job, with a check of its own.
- **C, the page carries it**, as now. The window decides nothing (rule
  2), and a tab at a machine's door holds no queue that outlives it.

## Consequences

- `pane.shown` and `pane.left` of another machine's Pane reach the
  engine that runs the Pane's terminal, so a shell drawn on two machines
  stops only once neither draws it (#2447).
- A method a later step wants a machine to say, as `network.meet` and
  `network.leave` for a member machine, takes the same mark and the
  same rule. It is never a second road.
- The away pill no longer counts a close that waits: the engine keeps
  it, not the page. Its toast, "Closes on arc once it is back", stays.
