---
status: accepted
date: 2026-12-14
---

# A Person signs in by Google, Apple or a passkey, and a device already in lets a new one in

_It serves [what we build](../what-we-build.md), principle 5 (order
comes from access rights, not from a main server) and principle 6 (Banda
is whole on the Person's own machines, and Banda Cloud is a service
beside them). It changes ADR 0178, decisions 1, 3, 4, 6 and 7, and what
its part "Beside ADR 0081's decision 3" says guards a machine. Roma
decided each point on 2026-12-14, in a Task on the account's server
(#2569). It is row 2 of the security line for 1.0 (#3511)._

## Context

A device let into a machine holds an Agent with a terminal there. Roma,
on 2026-12-14: this is no address and no list of purchases, it is a
Person's computer, so the bar is Tailscale's.

ADR 0178 let a device in **at once** when it showed a token of the
account, and signed a Person in by a code sent to their e-mail. A device
paired at one machine is then in the network's log, and so is let in at
every machine of that Person (ADR 0164, decision 7). Read together,
whoever held any one of these could let a device of their own into a
Person's machines:

- the Person's mailbox, or the mail service that carries the code;
- the account's database: a code kept there, or an address changed on an
  account;
- the account's server, or whoever deploys it;
- the DNS of the issuer's name, as a machine fetches the issuer's keys
  again for a `kid` it does not know.

ADR 0178 said so of the server ("whoever runs `auth` can add a device"),
and offered a confirmation as a setting a team may turn on. Nothing of
the account is built, so the change costs no code.

## Decision

1. **A device already in lets a new one in, by default.** A device that
   comes to a bound machine's door with the account's token is not
   paired at once. The door checks the token as ADR 0178, decision 4
   says, and then asks a device already in to confirm. The account says
   who asks; the machine lets in on its Person's word.
   - ADR 0178's setting stays, and its default turns: a machine asks
     unless it was set not to.
   - Who confirms is as ADR 0178 says: a device of the same member that
     is already in, and with none left, an admin. A machine's own window
     is a device already in (ADR 0164, decision 7), so a Person at their
     machine can always confirm.
   - A confirmation ends in one signed `add` in the network's log, as
     every way in does (ADR 0164, decision 7). So it is given once for a
     Person's network, and the machines carry it to each other. A
     machine of another network, as a team's, asks for itself.

2. **A Person signs in by Google, by Apple, or by a passkey.** Three
   doors on one page, in the system's browser, where each of them works.
   Roma: sign-in as Tailscale's is. The account takes the word of a
   provider that guards its own sign-in, or of a key the Person holds.
   - No password, and **no code signs a Person in**.
   - Apple's door opens once Banda has its Apple Developer account. Until
     then the doors are Google and a passkey.
   - A machine learns nothing of this. It trusts Banda's issuer and
     Banda's own ID of the account, as ADR 0178, decision 2 and ADR 0180,
     decision 2 say. Google and Apple are ways to sign in inside `auth`,
     so one is added or dropped with no Bind again.

3. **A code proves an address, and nothing else.** An account made by a
   passkey gives an e-mail, proves it by a code, and makes its passkey at
   once. An account that comes by Google or Apple brings an address
   already proved, and gets no code.

4. **A lost passkey is given back by a machine bound to the account.** In
   the machine's window, or by `banda` over SSH, the Person gets a
   one-time link to add a passkey. The machine asks `api` for it, signed
   by its host key, as it does at Bind. It is one more reason a bound
   machine talks to `api` (ADR 0178, decision 3).
   - A recovery by e-mail is not built: it would make the mailbox a way
     in again.
   - An account that signs in by Google or Apple recovers there.

## What this changes

| Where | What it said | What holds now |
| --- | --- | --- |
| ADR 0178, 1 | Sign-in by an e-mail code and passkeys; no social sign-in now | Google, Apple or a passkey; a code only proves an address (decisions 2, 3) |
| ADR 0178, 3 | A machine talks to `api` at Bind, at Unbind, when its relay changes, and for a backup's link (ADR 0184) | Also for a link to add a passkey (decision 4) |
| ADR 0178, 4 | A device with a token is paired at once, by default | It is confirmed by a device already in, by default (decision 1) |
| ADR 0178, 6 | The Person invited makes an account by an e-mail and a code | By any of the three doors (decision 2) |
| ADR 0178, 7 | `auth` keeps a Person's e-mail, passkeys' public keys and sessions | Also the ID Google or Apple gives the account. Google or Apple sees that a Person signs in to Banda, and when |
| ADR 0178, "Beside ADR 0081's decision 3" | Whoever runs `auth` can add a device to a bound machine | Only to a machine set to let in at once. On every other, a taken mailbox, database, server or DNS sends its Person a request, and opens nothing |

In the same PR: a note at each of those decisions in ADR 0178, and its
row in the index.

## What it costs

- One more step for a new device, once for a Person's network.
- Sign-in leaves the window for the system's browser, so the "Banda
  account" card Roma chose on 2026-12-10, with its e-mail and code
  fields, is drawn again and shown to him first.
- A Linux desktop with no password manager, security key or phone has no
  passkey. Google's door is the way in there.
- Google or Apple learns that a Person uses Banda. A passkey is the door
  for whoever will not have that.
- The mail service stays, for the code of decision 3 and for an
  invitation by e-mail.

## Not decided here

Each is the account's slice to design, and Roma's word where it is a
right:

- what the request to confirm says of the device that asks, so it is not
  allowed unread;
- one address that comes through two doors: one account, and joined only
  where the provider says the address is proved;
- an invitation by e-mail taken by an account whose address differs, as
  with Apple's hidden address;
- every passkey and every machine lost: whether a reset by e-mail gives
  an empty account under a new ID, which no machine knows;
- whether a machine keeps the issuer's signing key at Bind and takes a
  new one only where the one before signed it, so the DNS alone gives no
  key;
- whether a device's key has an end by itself (#3511, row 5).

## Not tried

Nothing here was run. Better Auth's passkey plugin registers a passkey
with no session (`registration.requireSession: false`, read in its
documents on 2026-12-14). That a code of the sign-in kind is refused by
a setting alone, Google's and Apple's doors beside the OAuth provider,
the confirmation at a door and the link of decision 4 are untried. Roma
has run Better Auth's passkeys and its e-mail in another project (his
word, 2026-12-14).
