---
status: accepted
date: 2026-12-21
---

# A wait on another Project's Task has a number

This serves [what we build](../what-we-build.md), principles 3 and 5.
It specifies how a wait under [ADR 0166](0166-an-agent-writes-to-any-task-of-its-person-by-one-road-on-every-machine.md),
decision 5, works when the two engines can hear each other late. Roma
chose these rules on 2026-12-21 for [#4875](https://github.com/0x1oceanlabs/banda/issues/4875).

## Context

A Task may ask to wait again before the news of the last turn arrives.
The two Task IDs are the same. The time shown as “since” is kept across
renewals. Command IDs distinguish retries but give no order. The
machines' clocks need not agree.

## Decision

1. The waiting Project gives each new request a strictly increasing
   number in the transaction that sets the wait. Redelivery of that
   command and editing the Agent's words leave the number alone. The
   watched Project remembers the greatest number for that pair, even
   after the turn ends, so an earlier registration cannot replace or
   revive a watch. The number belongs to its issuing Project.
   Restoring a backup under the same Project ID (ADR 0184, decision 6)
   can rewind the counter. A request carries its series ID alongside its
   number. The first request in a store starts a fresh series, as does a
   restore under the same Project ID. This covers a restore on an older
   engine followed by an upgrade. Each watched Task remembers the series
   of a peer in the order it first sees them on live registrations.
   Requests in the backup keep their original identity.
2. The registration, its acknowledgement and the news carry this identity
   as `watch`. Only a matching refusal or end may clear the wait. While a
   Task still waits, it hears a delayed reply to an earlier watch once,
   marked as earlier. This may open a turn. It leaves the current words
   and deadline alone. Ending the wait discards its outstanding numbers.
   The existing rules for trust and for a direct answer still apply.
3. The field is optional under ADR 0183. An existing wait still takes
   its queued news. An older peer that cannot echo a number keeps the
   former behaviour. Between such peers successive waits can still be
   confused. News without a number cannot end a wait agreed by number.
   The Agent's `wait` and the rows a Task carries when it moves stay as
   they are.
