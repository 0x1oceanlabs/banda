---
status: accepted
date: 2026-12-05
---

# An Account is a login Banda knows, in a folder Banda keeps

_It serves [what we build](../what-we-build.md), principle 7 (Banda is
an adapter, not a Harness) and "Any Agent": the Person brings several
subscriptions of several vendors, and Banda keeps them usable without
being any vendor's. It amends ADR 0176 (Omarchy's Harnesses and Accounts
are discovered), decisions 1, 2 and 5, and ADR 0141's rule that Banda and
Banda Dev share no folder. It keeps ADR 0104 (Banda copies no
credential) and ADR 0108 (an Account is one machine's)._

Roma, on 2026-12-05, after the sign-ins of four Accounts kept dropping on
two machines: the task is "convenient management of Accounts", on one
machine and across the machines, because "not depending on a vendor is
one of Banda's main features". His four answers that day are marked
_decided_.

Evidence: [the research](../research/2026-12-05-accounts-and-sign-ins-that-last.md).

## What is wrong today

- A folder is taken for an Account. Another program moved a sign-in
  between folders, and Banda ran one login under another's name.
- One sign-in copied into two folders dies at its first refresh. Banda
  sees neither the copy nor the death until a Turn fails.
- A sign-in ends about 30 days after it was made. Banda does not know
  the day.
- Banda and Banda Dev each keep their own Accounts, so one machine has
  every sign-in twice, or one of them dead.

## Decisions

1. **An Account is a login.** The engine keeps who an Account was signed
   in as, the vendor's account ID and its address, in the Account's
   entry in `harnesses.toml` as `login = { id, email }`, written when a
   sign-in ends well.
   - Each time it reads the Account it reads who is in the folder now,
     from the Harness's own files and with no network.
   - A folder that holds another login is said, on the Account and where
     it is chosen: "C2 was roma@…, and is now senishin@…". The Person
     signs in again, or keeps the new login as the Account's.
   - Banda does not stop the Account: it says what is true (principle
     7).

2. **A sign-in lives in one folder, and Banda keeps the folder**
   (_decided_). This amends ADR 0176, decisions 1, 2 and 5.
   - A new Account's folder is Banda's, as ADR 0078 says.
   - An Account another program keeps (Omarchy's) is no longer used in
     place. Add account offers it as "Sign in to Banda as roma@…": a
     new sign-in, in Banda's folder, with the address filled in.
   - An `omarchy-<harness>-<account>` entry on a machine today keeps its
     ID. It says it is another program's, and its next sign-in goes to
     Banda's folder.
   - The Harness's own default folder (`~/.claude`, `~/.codex`) stays
     the built-in Harness's Account, shared with the terminal. Decision
     1 guards it.
   - A folder the Person connects by hand stays taken as it is
     (ADR 0104).
   - The engine knows a copy: two folders on its machine with the same
     sign-in. It says so on both, and why one of them will drop. It
     compares in memory and keeps nothing.
   - A sign-in starts with the Account's address filled in, where the
     Harness takes one. One that ends as another login is said at once,
     by decision 1.

3. **The end of a sign-in is known ahead.**
   - The engine reads the day a sign-in ends from the Harness, with no
     network, and gives it with the Account: `ends`.
   - The Account shows the day. Five days before it, and on it, the
     Person is told once (ADR 0048).
   - "Renew sign-ins" is one job: it takes the Accounts that end soon or
     have ended, one after another, on every machine that answers, each
     through its own machine's sign-in (ADR 0108, decision 5).

4. **Accounts are the machine's, not the app's** (_decided_). This
   amends ADR 0141: Banda and Banda Dev on one machine read and write one
   `harnesses.toml`, one `accounts/` and one name in the keyring, those
   of Banda (`banda`). A build from a checkout keeps its own.
   - One writer at a time: the settings writer takes the file's lock.
   - A key `harnesses.toml` gains must be read by the Banda that is out,
     or ignored by it with no loss.

5. **Across machines, one view and separate sign-ins.** ADR 0108,
   decision 2 stays: one login on two machines is two Accounts, and no
   credential travels. Copying one would break it (the refresh token
   works once), and it is not Banda's to carry.
   - The window groups Accounts of every machine by login: one row, the
     machines under it, each with its state and its `ends`.
   - Limits are one login's, so they show once.

6. **A machine nobody sits at has two ways, and the Person chooses**
   (_decided_).
   - **Sign in again when it ends**, with decision 3's word ahead. It is
     the default, and nothing is lost.
   - **A long sign-in**, where the Harness has one. Claude Code's is
     `claude setup-token`: a year, never refreshed. The engine runs it,
     takes the token from its pipe and keeps it in the machine's
     `secrets`, as a gateway's key (ADR 0078, decision 1). The Account's
     process gets it in its environment, as Claude Code reads it
     nowhere else. The Account keeps the day it was made and shows its
     end.
   - The way says what it cannot do before the Person takes it. For
     Claude Code: no Remote Control and no claude.ai connectors; what
     else, the first try says.
   - The token is made by the Person, in the vendor's own flow, and
     never leaves their machine.
   - _Put off_ (2026-12-08, after the try by hand, #2363): Claude Code's
     token is for inference only. Banda reads from it neither the
     Account's limits nor who it is (`/api/oauth/usage` and `profile`
     answer 403, scope `user:profile`), so decision 1 has no login to
     know. It also has no Remote Control, no claude.ai connectors, and
     only the week's limit in `/usage`. A machine nobody sits at signs in
     again when the word ahead says.

7. **What differs by vendor is one table.** A Harness kind's row
   (`kinds.rs`) gains: how to read who is signed in, how to read the
   end, how a sign-in takes an address, and its long way. A new kind is
   a row.

## Not in this

- Accounts for OpenCode, Oh My Pi and the rest: decision 7's rows, as
  each is asked for.
- Moving to another Account by itself when limits run out: ADR 0093's
  fallback stays as it is.
- Asking Omarchy for a mark "kept by another program".

## The plan

Each step is one PR; a step the Person sees is shown first.

1. The engine reads `login` and `ends`; the Account's answer and
   `banda account` carry them. Shown only.
2. Another login in the folder, and a copy: said in the window. A
   sign-in with the address filled in.
3. The word ahead, and "Renew sign-ins".
4. One list for Banda and Banda Dev.
5. The view across machines.
6. The long sign-in, after one try by hand of what it loses: tried,
   and put off (decision 6).
7. Omarchy's Accounts offered as a sign-in, not used in place.

## Consequences

- A login used in the terminal through Omarchy and in Banda is signed
  in twice on that machine. They are separate sign-ins and do not
  disturb each other.
- `harnesses.toml` holds an address. It is the Person's file on their
  machine, and the limits already read the address from the Harness.
- Banda Dev can no longer try a format of `harnesses.toml` that Banda
  cannot read.
