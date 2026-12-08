---
status: accepted
date: 2026-12-08
---

# A machine says its logins in the network's log

_It serves [what we build](../what-we-build.md), "Any Agent" and story 1
(every machine from every device). It decides what ADR 0167 left open,
what carries a login between machines, and adds an entry to ADR 0164's
log. It keeps ADR 0104: no credential travels._

Roma, on 2026-12-08, asked in the chat: a Task's picker names the logins
of the Person's other machines (ADR 0167, decision 2), and an App's Pane
may not reach other machines' engines (the window's border, #1041). The
logins go in the network's log, which the machines share already (ADR
0164, step 2).

## Decision

1. **A machine says its logins.** An entry `logins` says every login
   signed in on its signer, each with its Harness, the login's ID and
   address, and the name and emblem it has there: all of them, so what
   it said before holds no more, as `doors` does. No token, no folder,
   no end: what a sign-in is stays on its machine.

2. **The harnesses module says them.** It writes the entry as its
   sign-ins or their names change, only when they differ from what the
   log says of it, and only while the log is under half full, as doors
   are. The devices module keeps the entry and knows nothing of what a
   login is but its fields.

3. **The engine answers the others' logins.** `harnesses.accounts` says,
   beside this machine's Accounts, the logins its network's other
   machines say and this machine has not signed in, of a Harness it
   runs, each with those machines' names. A window reads them from the
   machine whose Task it shows, and from no other.

4. **Stable and Dev.** Each says its logins in its own network (ADR
   0164, decision 9). Two channels on one machine that share a list of
   Accounts (ADR 0158, decision 4) say the same logins twice, which
   nothing reads as a conflict.

## Not decided here

- A login's name and emblem going to the machines that have it (ADR
  0167, decision 1, step 7): the entry carries them, and the rule for
  two machines that name one login apart comes with that step.

## Consequences

- The picker and Settings read one answer, of one machine, for every
  machine's logins.
- The network's log grows by an entry each time a machine's logins
  change: sign-ins that renew change nothing.
- A machine that is not in the network yet, reached over ssh only, says
  no logins until it joins.

The work is step 6 of #2363.
