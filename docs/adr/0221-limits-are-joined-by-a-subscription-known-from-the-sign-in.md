---
status: accepted
date: 2026-12-26
---

# Limits are joined by a subscription known from the sign-in, never by an address

_It serves [what we build](../what-we-build.md), principle 7 (Banda is an
adapter, not a Harness) and "Any Agent": a Person brings several
subscriptions, and a new Task goes to one with room. It changes
[ADR 0213](0213-usage-counts-across-machines.md), decision 2, and
[ADR 0120](0120-what-stage-2-left-for-another-machine-goes-by-the-roads-it-built.md),
decision 5, where a Harness and an address give one reading. That rule
came with [ADR 0055](0055-the-limits-widget-has-looks-and-usage-counts-by-account.md),
decision 1. It keeps [ADR 0203](0203-settings-groups-machines-by-agent.md),
decision 3._

Roma accepted this page on 2026-12-26, asked «Принять ADR 0221 о том, как
Banda объединяет лимиты подписок?» (accept ADR 0221, on how Banda joins the
limits of subscriptions?). Offered: «Принять ADR 0221», «Вернуть на
доработку» (accept; send back for more work). Answered: **«Принять ADR
0221»**.

Amended on 2026-12-28, in decision 1's row of Claude Code. On Roma's
machines no sign-in of Claude Code named an organization, so none had a
key: his four subscriptions took seven rows. Asked «Считать ли входы в один
счёт Claude одной подпиской, если организация неизвестна?» (count sign-ins
to one Claude account as one subscription, where the organization is not
known?), he answered **«Да, склеивать по счёту»** (yes, join by the
account).

## Context

Two entries signed in to one subscription have one set of Limits, so they
are listed once. Banda takes them for one when their addresses are the
same. An address does not name a subscription:

- Claude Code keeps its token in one file and the address in another. A
  sign-in moved between folders leaves the old address behind, so the
  limits of one account stand under the address of another.
- One address can be in several organizations or workspaces.

Joined wrongly, a spent default hides the room of its fallback, and a new
Task starts on the spent one
([#1202](https://github.com/0x1oceanlabs/banda/issues/1202), with the cases
made again on made-up sign-ins). The entry listed first also gives its
reading, though it failed and another's of the same subscription did not
([#5555](https://github.com/0x1oceanlabs/banda/issues/5555)).

## Decision

1. **A reading of Limits says the subscription it is of, when that is
   known.** `Limits.subscription` is an opaque key the engine makes from
   which Harness it is and what that Harness's own sign-in says, so two
   Harnesses never share one:

   | Harness | Made from, beside the Harness |
   |---|---|
   | Claude Code | the account's ID and the organization's, both beside the token that asks for the limits, in one read of one file. Where no organization is there, the account's ID alone, which is a key of its own: it joins only others that name none |
   | Codex | the workspace's ID and the address, both from one read of its sign-in, and only where its app-server says that same address for the reading |
   | Antigravity | nothing, so it has no key: its CLI says an address alone |

   Any other part that is missing or not confirmed, or parts that disagree,
   make it **not known**: an app-server that says no address confirms none.
   So does a sign-in that changed while its limits were read: that reading
   is dropped.

2. **Readings are joined by this key and by nothing else**, on one machine
   and across machines. An account of an API key has none, whatever its
   folder is signed in to. One with no key stands alone, with the windows
   its own entry read, and a new Task's start counts it by them as any
   other. A subscription listed twice costs a row; two listed as one hide
   room.

3. **Of one subscription, the reading shown is the last that worked,
   whole.** The entry listed first keeps its place, its name and what an
   action on it does. Percentages never add (ADR 0213).

4. **A failed read keeps the windows there were only for the same known
   subscription.** For another, or one not known, they go, and the limits
   are not known.

5. **An address is only a label.** It is given with the limits only where
   it is the token's account's. One that names another account is dropped.

6. **The key is for Limits alone**: their list, the start of a new Task
   that reads it, and the warning that one nears its end. It proves no
   right, no sign-in and no copy of one, and joins no journals: Tokens and
   Cost count by their records, as ADR 0213, decision 3 says. The IDs it is
   made from are not said with it, and one who only reads the machine does
   not get it, as they get no address.

## Consequences

- Organizations of one account are kept apart **as a precaution**. This
  page does not say how Anthropic counts its limits. If they were one, the
  cost is a second row.
- Two sign-ins of Claude Code to one account in two organizations, neither
  of which is named, are listed as one, and the one with room may be
  hidden, also where their plans differ: a plan is not in the key, as a
  sign-in may name none or the one it had before. For the same reason a
  failed read just after a sign-in to the other one keeps the windows till
  the next that works. One that names its organization and one that does not stand
  apart, though they may be one: that costs a row.
- An engine from before this says no key, so its readings are not joined
  with other machines' until it is updated.
- After the update, entries of one subscription stand apart until each was
  read once. A limit already warned of may be warned of once more, as the
  warning's ID is made with the key.
- An entry with no key is never joined: every one of Antigravity's, a
  Codex whose sign-in is in the keyring or whose address was not
  confirmed, an older sign-in of Claude Code's. A read that worked shows
  its limits as before. A failed one leaves it with none shown.
- Antigravity's accounts are listed by entry and machine, those of one
  address too, and each is warned of for itself, till its CLI says which
  subscription it is.

## Not chosen

- **Joining by address where there is no key.** It is the mistake this page
  ends, and would stay longest where it is hardest to see.
- **The account's ID alone, always.** `sign_ins` says it, and it tells apart
  the accounts, but not the organizations of one that are named.
- **The organization `.claude.json` names, where the sign-in names none.** It
  may be left from a sign-in before, and is missing or another's on some
  machines, so one subscription would get two keys.
- **Comparing the readings.** Two subscriptions can stand at one share, and
  two readings of one differ by the minute.

## Checks that hold it

Tests of the engine, with made-up sign-ins and a stand-in for the vendor:

- an old address of another account joins nothing, and the Task starts on
  the fallback that has room; the same with default and fallback swapped;
- two entries of one subscription are both out when it is spent, whichever
  is the default;
- two organizations of one account, and a sign-in with no account, stand
  apart;
- an account of an API key in the folder of a subscription is joined with
  none;
- two sign-ins of one account that name no organization are one, and apart
  from one that names its own;
- two entries of Antigravity with one address stand apart, and each is
  still a default or a fallback by its own reading;
- a Codex whose app-server says another address, or none, gets no key;
- the same IDs under two Harnesses make two keys;
- the later reading of another entry is shown under the first's name;
- a failed read after another sign-in, or one not known, shows no windows;
- a sign-in changed during a read leaves no reading of it;
- one who only reads the machine gets no key.

Tests of the window: machines are joined by the key, and one that says none
stands alone, as Antigravity with one address on two machines.
