---
status: accepted
date: 2026-12-09
---

# Banda's code is open, and Banda Cloud is Banda's own, with one account

_It serves [what we build](../what-we-build.md), principle 6, and changes
that principle's words in the same PR, which is Roma's call: he made it
on 2026-12-09, in the chat. His words of that day: Banda is an open
source project, not a charity; people sign in through Banda, as with
Tailscale, or connect by hand over SSH or a tailnet; nothing paid is
built now. It changes ADR 0081, decisions 7, 9, 14 and 15, ADR 0177,
decisions 3 and 6, and ADR 0178, decision 1._

## Context

Three documents promised that whatever Banda Cloud does, a team can run
itself:

- principle 6: "whatever Banda Cloud does (finding machines, relaying,
  hosting), the Person can run themselves";
- ADR 0081: each service "can be one's own" (9), deployed "from `infra/`
  in this repository, so anyone can run their own Banda Cloud the same
  way" (14), and "what Banda Cloud runs, a company can run too" (15);
- from those, ADR 0178 (a team's own `auth` in place of Banda's) and ADR
  0177 (a team's own relay, described beside ours).

The promise costs twice. Every service is built to be run by a stranger:
a second issuer on every path of the account, a page and support for
another's relay. And it gives away what Banda can sell. Tailscale is the
other shape: an open client, one account, and a coordination service of
its own.

None of the cloud's services is written yet. `infra/relay` holds n0's
container and a config, with no code of ours. So the change costs no
code.

## Decision

1. **Banda's code is open; the code of Banda Cloud's services is not.**
   Banda, which is the window, the engine, the CLI, the SDK and the Apps,
   stays under Apache-2.0 in this repository (ADR 0038, unchanged). What
   we write for Banda Cloud (`auth`, `api`, the relay's access check, the
   push gateway, what makes a host) lives in a private repository of
   `0x1oceanlabs` from its first commit, with how it is deployed.
   - To open a repository takes one gesture on any day; what was
     published cannot be closed (ADR 0038, decision 6).
   - `infra/relay` stays here: n0's image and a config. The access check
     of ADR 0177's decision 6, once written, is the cloud's code.
   - How a service is built does not change: a container, set by env and
     one file, with Postgres its only state. It is how we run it, and no
     promise that others can.

2. **One account, Banda's, and a team runs no `auth`.** A machine binds
   to one issuer, `auth.banda.so`. ADR 0178 stays as it is but for "a
   team's own in its place".
   - Of what guards a machine from a broken or dishonest `auth` (ADR
     0178), two stay: the machine's setting to ask a device already in,
     and Unbind. A team that will not trust Banda's issuer does not bind
     its machines, and uses decision 3.
   - A company's own identity provider, when one asks, signs its people
     in to Banda's account. It is never an issuer a machine binds to. Not
     built, and not designed here.

3. **Without the account, Banda is whole on what is the Person's own.**
   SSH, a tailnet and the local network reach every machine, for one
   Person or for a team: members, roles and rights are the engine's (ADR
   0179), in the open code, and need no account. Banda Cloud adds what
   takes a service: one sign-in on every device, machines found and
   reached with no network set up, an invitation by e-mail, and later
   push and hosts.

4. **The cloud's addresses are plain settings, and Banda offers only its
   own.** A machine's `relay` and the issuer Bind writes take any URL.
   The open code refuses none:
   - a refusal in open code is one fork from gone;
   - our own tests and a staging stack need other addresses;
   - principle 6's check, that nothing in the open code needs our server,
     would mean nothing beside it.

   What changes is what Banda offers. The window, the CLI's words, the
   documents and our support name Banda's relay and Banda's account, and
   no other. A relay that is not Banda's is the stock `iroh-relay`,
   which whoever runs it found by themselves: it is not Banda Cloud, and
   no page of ours says how to run it. What Unbind does to a `relay` set
   by hand does not change (ADR 0178, decision 3).

5. **Nothing paid is built now.** No billing, plans, counted seats or
   limits; `api`'s billing (ADR 0081, decision 9) waits for a decision
   of its own. What is free and what is paid is not decided here. Banda
   Cloud is what Banda sells (what we build, "The business"), and
   decisions 1 to 4 keep that open at no cost today.

## What this changes

| Where | What it said | What holds now |
| --- | --- | --- |
| What we build, principle 6 | Whatever Banda Cloud does, the Person can run themselves | Banda is whole on the Person's own machines; Banda Cloud is Banda's own service, its code closed. The check stays |
| ADR 0081, 7 | A company's own provider works the same | One issuer, Banda's (decision 2) |
| ADR 0081, 9 | Each service can be one's own | Each is a choice, and what stands in its place is the Person's own network, as the table's last column says (decision 3) |
| ADR 0081, 14 | Deployed from `infra/` here, so anyone can run their own Banda Cloud | The cloud's code and deployment are in a private repository (decision 1) |
| ADR 0081, 15 | What Banda Cloud runs, a company can run too; its own IdP in place of `auth` | Not offered (decisions 1, 2). How a service is built stays |
| ADR 0177, 3 and 6 | A team's own relay works with no account, from `infra/relay` | `relay` stays a plain setting; Banda offers and describes only its own (decision 4) |
| ADR 0178, 1 | `auth.banda.so`, a team's own in its place | `auth.banda.so` alone (decision 2) |

In the same PR: principle 6 and "The business" in what we build; the
note at each decision above; `infra/relay`'s page and config, which no
longer say how a team runs its own; the `relay` setting's words in
`machine.toml`.

## Not decided here

- What is free and what is paid, and any price.
- Whether Banda Cloud is ever run for one company apart, or by it: a
  contract and a decision of its own, if a company asks.
- A company's identity provider behind Banda's account (decision 2).
