---
status: accepted
date: 2026-12-06
---

# A login is the Person's on every machine, and one module answers for Accounts

_It serves [what we build](../what-we-build.md), "Any Agent" and
principle 7 (Banda is an adapter, not a Harness), and story 1: a Task on
another machine works as one here. It builds on ADR 0158 (an Account is
a login) and amends its decision 5. It keeps ADR 0104 (no credential is
copied) and ADR 0108 (an Account has one door, on its own machine)._

Roma, on 2026-12-06 (translated): "I cannot switch to another Claude
Account on the server from the chat", and then: "let us make a sound
architecture and structure the code so that it is not smeared across the
project". His three answers that day are marked _decided_.

## Where it stands

- The picker of a Task on another machine lists that machine's Accounts,
  and a click moves the Task (`hosts.spec.ts` holds it). What failed was
  what the lists held: Banda on devbox had only the Harness's own
  Account, Banda Dev there had two more, and "C2" named three logins on
  two machines.
- A name is an entry's, on one machine in one channel. A Task that moves
  is matched to an Account there by its id (`entry_here`), whatever
  login that id holds.
- `accounts/` in the harnesses engine is most of an Account, yet not all
  of it: the entry's Account keys, its mark and colour and Omarchy's
  merge are in `list.rs`; `[start]` of `agents.toml` is read in three
  places; default and fallback are worked out in four; the window groups
  by Harness in five and names a Harness's title in four. The plan,
  #2363, lists them.

## Decision

1. **A login is the Person's, and its name is one** (_decided_). A
   login's name and emblem are the same on every machine it is signed in
   on. An Account is that login on one machine: its folder, its state
   and its `ends`, as ADR 0158 has it. A name is no longer an entry's
   alone.

2. **A picker names the logins, and says where one is missing**
   (_decided_). In a Task, the picker offers the logins signed in on the
   Task's machine, as now. Below them, quietly, it names each login the
   Person has on another machine and not on this one, with "Sign in on
   <machine>". It amends ADR 0158, decision 5, which grouped by login in
   Settings only. No credential travels: the sign-in is a new one on
   that machine (ADR 0104).

3. **One module answers for Accounts, built before what is new**
   (_decided_). `accounts` in the harnesses engine answers one question:
   which logins the Person has on this machine, each one's Account,
   state, role and look. What is an Account's leaves `list.rs`, which
   keeps what a Harness is and how it starts.
   - Roles (default, fallback) and `[start]` are read in one place. The
     agents engine, the CLI and the window ask; none works them out.
   - The window has one place too, `@banda/ui`'s `use-harnesses`: roles,
     groups by Harness, a Harness's title, a free id.
   - A check holds each border, in the PR that draws it.
   - The move comes first and changes nothing Banda does. ADR 0158's
     step 4 and what follows are built on it.

4. **Across machines an Account is matched by its login.** A Task that
   moves, and a row that groups machines, take the Account with the same
   login; with none, one of the same Harness, said as it is taken. Never
   by an id alone.

5. **The engine decides the fallback.** Which Account a new Task starts
   on when the default is out is the engine's answer. The window's own
   rule (`use-starts-on.ts`) goes.

## Not decided here

- **What carries a login's name between machines.** Proposed: an entry of
  the network's log (ADR 0164), which each machine applies to its
  Accounts of that login. ADR 0164 has Banda and Banda Dev as two
  networks, and ADR 0158 gives both one list, so the rule for two logs
  writing one list is decided with that step, once the log is shared.
  Until then a rename holds on its own machine.
- How "Sign in on <machine>" looks, and where it opens: shown first.

## Consequences

- One answer to "which logins have I, and where", in the picker,
  Settings, the limits and `banda account`.
- `list.rs` shrinks to the Harness; an Account's rule has one place to
  change.
- A Task moved to a machine can no longer land on another login that
  happens to share an id.
- A rename on one machine is not yet a rename everywhere: decision 1
  waits for its carrier.

The work goes in slices, each to try: its plan is #2363.
