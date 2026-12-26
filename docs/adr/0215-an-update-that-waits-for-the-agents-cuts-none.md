---
status: accepted
date: 2026-12-23
---

# An Update that waits for the Agents cuts none

This serves [what we build](../what-we-build.md), principle 4: all work
lives in the engine, and nothing of it is lost or stops by a button that
said it would wait. Roma chose it on 2026-12-23. It amends
[ADR 0086](0086-the-engine-is-the-machine-s-and-outlives-the-window.md),
decision 6, as amended on 2026-12-10, in one point: what the Person's
held Update does when its drain is over. The rest of that decision stands.

_Amended 2026-12-26 by
[ADR 0222](0222-an-update-stops-holding-turns-where-the-agents-never-pause.md):
after three drains that ended none of the turns, no more open._

## Context

While Agents work, the Person's Update offers two answers: "Stop them and
update", and "Update when they finish". The second drained for at most 10
minutes and then cut the turns that still ran. The dialog did not say so,
and turns of an hour are common. The time showed only after the click.

## Decision

1. **An Update held for the Agents never cuts a turn.** It drains at once
   for at most 10 minutes, as before: no new turn starts, and those that
   run end. If one still runs then, the drain closes with no restart, the
   queues go on, and the Update stays held.
2. **While it is held, the engine moves at the first moment no turn
   runs,** drain or none, and drains again an hour after the last drain
   closed. Open terminals and keys do not hold it, as for any Update of
   the Person's.
3. **Only two things cut a turn for an update:** "Stop them and update",
   and "Restart now" on the row of an Update that is held, which stays
   there as long as Agents work.
4. `updates.later` drops it, as before.

## Consequences

- A machine whose Agents never pause may run its old version for long.
  The row says for how many Agents it waits, and Restart now is on it.
- An older engine still cuts after its 10 minutes, until it updates.
