---
status: accepted
date: 2026-12-26
---

# An Update stops holding turns where the Agents never pause

This serves [what we build](../what-we-build.md), principle 4: all work
lives in the engine, and nothing of it stops for Banda's own sake. Roma
chose it on 2026-12-26. It amends
[ADR 0086](0086-the-engine-is-the-machine-s-and-outlives-the-window.md),
decision 6, and
[ADR 0215](0215-an-update-that-waits-for-the-agents-cuts-none.md),
decision 2, in how often a drain opens.

## Context

A copy in place waits for a moment with no turn. After an hour with none
the engine drains: for at most 10 minutes no new turn starts, so those
that run may end. It cuts none (ADR 0215), and tried again each hour, for
as long as it took.

On 2026-12-25 six to eight Agents worked on one machine all day. It
drained eight times and moved in none of them. Each time new turns waited
up to 10 minutes for nothing, and the widget said only that it waits.

## Decision

1. **After three drains in a row that closed with turns that still ran, no
   more open.** One that a key in a terminal closed counts too. That holds for the engine's own and for the Person's held
   Update.
2. **It still moves by itself at the first moment nothing runs,** and it
   still cuts no turn.
3. **The widget says so and asks:** "They don't pause · stop them to
   update", with the dot of what waits for the Person on the bar's clock.
   The button is the one that is there already, "Stop them and update",
   and it is for those machines alone.
4. **The count starts anew** once no turn runs, or as an Update of
   the Person's is held anew, after `updates.later`. A newer version does not start it: what never pauses is
   the machine's Agents, not the version. The engine's restart does.

## Consequences

- A machine that is never idle holds new turns for 30 minutes at most,
  in its first four hours or so, and then waits for the Person.
- An engine older than this drains each hour until it updates.
