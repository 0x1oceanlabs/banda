---
status: accepted
date: 2026-12-23
---

# The update widget has one line and one button for every machine

This serves [what we build](../what-we-build.md)'s story 1, one Banda on
every machine, kept on the same version without the Person's care. It
amends [ADR 0131](0131-updates-are-one-quiet-list-and-banda-update-is-a-program-of-its-own.md),
decision 1, and [ADR 0137](0137-a-machine-s-update-is-one-state-and-one-update-the-app-s-with-the-engine-s.md),
decision 3, in what the popover shows and asks.

Roma, on 2026-12-23 (translated): "make it pleasant, laconic and clear
for a person, without complications and anything extra, and make it
beautiful". Of three mocks Roma chose B, the answer and the machines.

## Context

The popover said "up to date" once in its title and again for each
machine, named PRs, and had an Update a machine. While Agents worked,
Update opened a dialog, since waiting could still cut their turns;
[ADR 0215](0215-an-update-that-waits-for-the-agents-cuts-none.md) ended
that.

## Decision

1. **One line, a mark a machine, one button.** The line says what is so
   over every machine, a quiet one under it what helps. A machine's row
   is its name and a sign; a machine alone has no row. The button is
   always one and in one place: Update, Stop them and update, Try again,
   Copy command or Check now. A bar stands there while it downloads or
   installs. No PRs, and the program's own words of a failure are in the
   line's hover.
2. **Update takes every machine that asks for it, and stops no Agent.**
   It is `updates.restart` with `wait` on each. Where Agents work the
   line says so before the click, and there is no dialog. This window
   waits for no one where its restart stops none, and the line says that
   too. Opened from "Update arc", it is arc's alone.
3. **Stopping Agents is a second click of its own:** "Stop them and
   update" stands where the machines wait for Agents, those that update
   by themselves too. It takes no click in its first second, as it
   comes where Update was, and says which terminals it closes.
4. **One that failed keeps no Update from the others.** What is ready
   comes first in the line; the failed one's row says it, and it takes
   the line once nothing is ready.
5. One machine alone is updated in Settings → Machines, by the same
   calls.

## Consequences

- An engine older than ADR 0215 still cuts its turns 10 minutes after
  the Person's Update, until it updates.
- The bar's icon is a clock whenever a machine waits for Agents, not
  only while it drains for them.
