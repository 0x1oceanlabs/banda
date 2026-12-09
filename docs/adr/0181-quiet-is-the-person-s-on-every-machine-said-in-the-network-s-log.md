---
status: accepted
date: 2026-12-09
---

# Quiet is the Person's on every machine, said in the network's log

_It serves [what we build](../what-we-build.md), story 1 (a day's work
across the Person's machines and devices) and rule 2 of
[the window](../window.md) (the engine decides). It adds one entry to
ADR 0164's log, as ADR 0174 did. It is step P1-6 of
[the refactoring plan](../research/2026-12-07-deep-refactor-plan.md)
(§5.2), track `client` (#2571, #2745)._

Quiet (ADR 0098, decision 21; ADR 0099, decision 7) holds every call:
no sound, no toast, no notice on the desktop. Today it is a window's
alone, kept in the device's storage (`client/web/src/calls/quiet.ts`).
So a Person who silences Banda on one machine is still called by the
Tasks of another, and a tab at a machine's door knows nothing of it.
P1-6 moves the decision of who is told into the engine (#2745), and the
engine must know Quiet for that.

Roma, on 2026-12-09, asked on #2745's question card: **one Quiet for the
Person across all their machines**, carried in the network's log, with
a short ADR. He chose it over each machine keeping its own Quiet.

## Decision

1. **The entry.** An entry `quiet { person, until, at }` says the
   Person's Quiet from `at` on. `until` is when it ends, in ms; `null`
   means until it is turned off. Turning it off is the same entry with
   `until` at or before `at`, so nothing is ahead. `person` is the
   Person's one PersonId (ADR 0164, decision 2; ADR 0179, decision 8):
   no second id.

2. **The last by `at` holds, across the network.** Of the entries of
   one Person, the one with the latest `at` is that Person's Quiet on
   every machine that reads it. Two said apart, before either machine
   heard the other, keep the one of the clock that says later, as
   `logins`' names do (ADR 0174, decision 5). The entry is said only
   when it differs from what the log says already.

3. **One writer, and others read.** The `network` module alone writes
   the log. The Quiet a window or the CLI sets goes through one call
   that writes the entry; nothing else writes it. `notifications` only
   reads the Person's Quiet, through a call of `network`, as harnesses
   read the logins. A machine with no network yet keeps its Quiet in
   its own state until its log begins, and then says it there.

4. **An engine that does not know it skips it.** Each entry's body is
   kept as the text that was signed. An engine that cannot read an
   entry keeps it, orders it among the others and skips it
   (`platform/network/engine/src/log.rs`; the test
   `an_entry_this_banda_does_not_know_keeps_its_place_and_hides_none_after_it`).
   Stable 2437 does this already. So a machine on an older build meets
   the others as before, and calls its Person in Quiet as it did, until
   it is updated.

5. **Whose it is, with more than one Person.** A network is one
   Person's (ADR 0164, decision 1), so today `person` is always its
   Person. The entry names its Person anyway, so that once the `server`
   track's S3 (#2771) lets a team's machine hold more than one Person,
   a Quiet says whom it silences: a Person's Quiet silences the calls
   to that Person alone, never another member's.

6. **The log's room.** The log keeps at most 4096 entries, and nothing
   leaves it yet. A machine says `quiet` only while the log is under
   half full, as `doors` and `logins` are said (`SAID_UNTIL`). At four
   changes a day, that is more than a year of Quiet. Past half full,
   Quiet still holds on the machine it was set on, and on the devices
   that reach it, and the bell says "Quiet on this machine only: the
   network's log is full". A log that fills needs its own decision on
   compaction, which this one does not make.

7. **The hole that stays.** A machine that was away while Quiet
   changed, and has met no machine of the network since, keeps the
   Quiet it knew, and calls or holds as that says. It learns the new
   one as it next meets any machine of the network (ADR 0164, decision
   6). PR 2 of #2745 says how long that window is, in a number, from a
   trial on two machines.

   _Said 2026-12-10, from the code (`platform/network/engine/src/meeting.rs`),
   not yet from a trial on two machines: a machine in reach learns a
   change some 2 s after it is made, when the machine that made it
   meets the others. A machine that was away learns it as its engine
   starts, or at most 10 minutes after it is back in reach, when every
   machine is met again whether or not anything changed: one with no
   door served too, as it goes to the others' doors itself._

## Consequences

- The Person sets Quiet once, from any window, tab or CLI, and every
  machine of the network holds the calls of its Tasks.
- The desktop's Do Not Disturb stays the device's, apart from Banda's
  Quiet: it hides what a device shows, while the engine counts the call
  as told. The bell stays the device's.
- The network's log grows by one entry each time the Person changes
  Quiet; one that ends by its time writes nothing.
- A machine on a build before this one does not hold its calls in the
  Person's Quiet.

The work is P1-6 of #2571: the entry and its read call in PR 1, the
window in PR 2 (#2745).
