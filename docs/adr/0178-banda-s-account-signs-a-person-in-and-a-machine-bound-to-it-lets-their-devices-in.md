---
status: accepted
date: 2026-12-09
---

# Banda's account signs a Person in, and a machine bound to it lets their devices in

_It serves [what we build](../what-we-build.md), principle 6 (whatever
Banda Cloud does, a team can run itself), and makes ADR 0081's decisions
3, 7 and 9 exact for the account, with the spike of Better Auth
([research](../research/2026-12-09-better-auth-as-banda-s-account.md),
#2688), Roma's answers of 2026-12-09 (#2569, its last three comments),
and his line of the same day: without an account Banda uses only what is
the Person's own (SSH, a tailnet, the local network); machines found and
reached with no network set up come through the account and Banda Cloud,
Banda's relay included.
It is built after the milestone "a machine is reached with no tailnet",
and after ADR 0177, which it does not change._

## Context

A Person signs in to their Banda account on a device, a laptop or a
phone, and is connected to their own machines and to the machines of the
teams that invited them. Today a device joins a machine only by asking at
its door or by an invitation link (ADR 0152), and a machine is reached
only by its key through a relay (ADR 0177) or on a tailnet. The spike ran
Better Auth with Postgres and showed by script: an OAuth 2.1 issuer whose
EdDSA tokens an engine can check alone by the JWKS; DPoP that binds a
token to a device's key; the device grant for `banda login`;
organisations with roles of our own and invitations that carry fields of
ours. We build for a team of up to ten people: few settings, a sensible
default where a behaviour could go two ways.

## Decision

1. **The account is Better Auth, run as `auth`.** Banda's at
   `auth.banda.so`, a team's own in its place: the same container, with
   Postgres its only state (ADR 0081, decision 15).

   _Amended 2026-12-09 by
   [ADR 0180](0180-banda-s-code-is-open-and-banda-cloud-is-banda-s-own-with-one-account.md),
   decision 2: `auth.banda.so` alone. A team runs no `auth`, and "a
   team's own `auth`" below no longer guards a machine: a team that will
   not trust Banda's issuer does not bind its machines._

   - Sign-in by **an e-mail code and passkeys**. No passwords, no social
     sign-in now (Roma, 2026-12-09).

     _Amended 2026-12-14 by
     [ADR 0195](0195-a-person-signs-in-by-google-apple-or-a-passkey-and-a-device-already-in-lets-a-new-one-in.md),
     decisions 2 to 4: a Person signs in by Google, Apple or a passkey,
     in the system's browser. A code signs no one in: it proves the
     address of an account made by a passkey. A lost passkey is given
     back by a bound machine._
   - It is an OAuth 2.1 and OIDC issuer (`@better-auth/oauth-provider`
     with the `jwt` plugin): access tokens are JWTs (`at+jwt`) signed with
     Ed25519, for one resource, `banda:machine`, the same for every
     machine (decision 4 says why that is enough). A token lives 10
     minutes, and pairing takes no refresh token: a token pairs once.
   - **Every token is bound to the device's key by DPoP** (RFC 9449): the
     token carries the thumbprint of the device key, the key the device
     already signs with at the door (ADR 0124). A token taken from a
     device pairs nothing without that key.
   - `banda login` on a machine reached over SSH takes a token by the
     OAuth device grant (`oauthDeviceAuthorization`), approved in a
     signed-in browser.
   - A team is an organisation in `auth`: it knows who is in, and carries
     invitations.

2. **A machine trusts one issuer, and only once its Person bound it.**
   The issuer's address is a setting of the machine, `auth` in
   `machine.toml`, `https://auth.banda.so` by default. Until the machine
   is bound (decision 3) it trusts no issuer: it takes no token, asks no
   service of ours, and depends on none, as Banda's relay is on for it
   only while it is bound (ADR 0177, decision 3). One issuer for a machine; several at once are
   not built until a team asks.

3. **Binding a machine to an account turns on Banda Cloud for it, and
   Unbind turns it off.** One gesture turns on the trust of the issuer,
   the directory's entry and Banda's relay together (ADR 0177, decision
   3), and Unbind turns the three off.
   - **The gesture:** Settings → this machine → Bind to an account. The
     window signs the Person in to the issuer on this device, and the
     machine makes the binding. On a Person's own machine, its Person
     binds it; on a team's machine, an admin, by the machine's own right
     (the seventh right of the `server` track's members ADR, #2567).
   - **What the machine records**, in `machine.toml`: the issuer, and the
     account or organisation it is bound to, by their IDs at the issuer.
   - **What it tells the directory** (`api`), signed by its host key: its
     host key and its relay's URL, for that account or organisation.
     Nothing else: no name of a Project, no member, no device. It talks
     to `api` only at Bind, at Unbind and when its relay's URL changes:
     no standing connection and no heartbeat, so the directory knows a
     list, never which machine is on; a device learns that by dialling.
     _Amended by ADR 0184 (decision 8) on 2026-12-11, by Roma's word: a
     bound machine also asks `api`, signed so, for a one-time link to put
     a Project's sealed file into Banda Cloud's storage; the bytes go past
     `api`._
     _Amended 2026-12-14 by ADR 0195, decision 4: and for a one-time link
     by which its Person adds a passkey to the account._
     _Amended 2026-12-21 by Roma's word (#3041): a machine that names
     Banda's relay also tells the relay's access check, not `api`, the
     keys of its network, as they change (ADR 0177, decision 6). The
     directory still hears of no device._
   - **How it is undone:** Unbind, in the same place, by the same right.
     The machine forgets the issuer at once, takes no token from then on,
     asks the directory to drop its entry, and leaves Banda's relay.
     Devices already paired stay paired, as they were let in by their own
     keys, and reach it from then on by what is the Person's own: SSH, a
     tailnet, the local network. Removed from the directory on the
     account's side, the machine is only no longer listed; it still trusts
     the issuer until unbound on the machine.
   - **A team's own relay is not Banda Cloud's** (Roma, 2026-12-09; ADR
     0177, decision 3): set in `relay` by an admin, it works with no
     account and stays on through Unbind, as it is the team's. _Not
     chosen:_ a machine uses only the relay of the issuer it is bound to,
     and Unbind leaves every relay.

4. **A token pairs a device once; it never opens a session.** A device
   signed in to the account comes to the door of a machine the
   directory lists for it, by the relay or any route, and offers its
   token in its `hello`. Each of a Person's devices comes by its own
   token; none is let in for another.
   - **The proof is the door's own handshake.** The `hello` is already
     signed by the device key over the door's fresh nonce and this
     machine's host key (ADR 0124), so it names the machine it is made
     for and cannot be replayed. No second, HTTP-shaped DPoP proof is
     made at the door, so there is no `htu` to name for a machine
     dialled by its key; DPoP is used where it is HTTP, at `auth`'s token
     endpoint, to bind the token.
   - **What the door checks**, in order, before it pairs: the token's
     signature by the bound issuer's JWKS (cached, fetched again for an
     unknown `kid`); `iss` is the bound issuer; `aud` holds
     `banda:machine`; `typ` is `at+jwt`; `exp` not passed and `iat` not in
     the future, with a minute's leeway; `cnf.jkt` equals the RFC 7638
     thumbprint of the device key that signed the `hello`; the `hello`'s
     signature itself; and `sub` (or the organisation's member it names)
     is an account the machine has as a member: its Person's own account
     on a Person's machine; on a team's machine, a member who joined by
     an invitation. Membership of the organisation alone lets no one in.
   - **Why one audience is enough.** A token is worth something only with
     its device key. A machine that saw a token cannot use it at another:
     it cannot sign a `hello` by that key, and a `hello` it saw names its
     own nonce and host key. Were it shown elsewhere anyway, it would
     pair only that key, which the machine does not hold. A resource per
     machine would add nothing and is untried.
   - Then the device's key is paired, as by an invitation (ADR 0152), and
     from then on only that key opens a session at the door; the token is
     not kept. The machine hands the device a ticket for Banda's relay,
     signed by its host key and renewed in each session at its door, so a
     paired device keeps reaching it through the relay while `auth` and
     `api` are down (ADR 0177, decision 6).
   - **At once, by default.** A machine has a setting to ask a device
     already in to confirm a new one first (Roma, 2026-12-09); a team's
     machine may turn it on. Who confirms: a device of the same member
     that is already in, since a Person vouches for their own devices; if
     they have none left, an admin, a member who holds the machine's own
     right (the seventh right of the `server` track's members ADR,
     #2567).

     _Amended 2026-12-14 by
     [ADR 0195](0195-a-person-signs-in-by-google-apple-or-a-passkey-and-a-device-already-in-lets-a-new-one-in.md),
     decision 1: the default turns. A device with a token is confirmed by
     a device already in unless the machine was set to let in at once.
     The confirmation is one signed `add` in the network's log (ADR 0164,
     decision 7), so it is given once for a Person's network._

5. **Roles live on the machine.** The token says who a Person is, never
   what they may do. An invitation through the account carries the role
   it offers, as the link does; the machine records it when the
   invitation is taken, and changes it there. The organisation in `auth`
   knows who is in; it decides nothing on a machine.

6. **An invitation has two carriers** (ADR 0177, decision 5): the link an
   admin hands over, and the account, which brings it by e-mail. Both
   carry the same: the machine's host key, its relay's URL, the secret,
   and the role offered (stored as the invitation's own fields in
   `auth`). Taken through the account, the invitation also records the
   account on the machine's member, so the Person's other devices are
   let in by their tokens (decision 4).
   - **Through Banda's relay, the Person invited makes an account** (an
     e-mail and a code): the relay lets in only what the account knows.
     A link taken with no account stays for a tailnet's door and SSH.
     _Amended 2026-12-14 by ADR 0195, decision 2: the account is made by
     Google, Apple or a passkey._

7. **What each service sees and holds.**

   | | Keeps | Sees in passing | Never has |
   |---|---|---|---|
   | `auth` | A Person's e-mail, passkeys' public keys, sessions; organisations, who is in, invitations (the machine's host key, its relay, the role offered, the secret until taken); its own signing key | The device key's thumbprint in each token it signs; when a Person signs in | A key that opens an engine; a session at a door; anything a machine holds |
   | `api` (the directory) | For each account or organisation, its machines' host keys and relays' URLs, signed by each machine | Which device asks for the list; the relay fetching the list of bound machines | Members' roles; content; a device's key; any key but machines' public ones |
   | Banda's relay | The host keys of bound machines, fetched from `api` and kept on its disk | Which keys connect and talk to which, when, and how many bytes; the tokens and tickets it checks as an endpoint connects | What they say; a key that opens a session; the members and roles of a machine |

   _Amended 2026-12-21 (#3041): Banda's relay also keeps, for each
   machine it lets in, the public keys of that machine's network, its
   machines' and its devices', as the machine last said them. So it knows
   which keys are one Person's before they meet; it still never has a
   name, a private key, or what they say._

   _Amended 2026-12-14 by ADR 0195: `auth` also keeps the ID Google or
   Apple gives an account that signs in by them, and each of those two
   sees that a Person signs in to Banda, and when._

## Beside ADR 0081's decision 3

Decision 3 says a cloud token never opens an engine, and that the cloud
only brokers a pairing by a one-time bootstrap the machine mints, bound
to the device's key. This ADR **amends** it, and says so: the token is
minted by the issuer, not by the machine, and on a bound machine it
pairs a device once. It still opens no session; only the device's key
does, as the decision wants.

So a machine that pairs by token trusts its issuer: **whoever runs `auth`
can add a device to such a machine**, by minting a token for an account
the machine has. DPoP guards a stolen token, not a broken or dishonest
`auth`. What guards that:

- the machine's setting to ask a device already in, which a team's
  machine may turn on;
- a team's own `auth`, in place of Banda's;
- a machine trusts no issuer until its Person bound it, and Unbind ends
  that trust at once.

_Amended 2026-12-14 by
[ADR 0195](0195-a-person-signs-in-by-google-apple-or-a-passkey-and-a-device-already-in-lets-a-new-one-in.md),
decision 1: the first guard is the default. Whoever runs `auth` adds a
device only to a machine set to let in at once; on every other, a token
they mint sends the machine's Person a request to confirm, and opens
nothing._

## What this ADR does not do

- Push to a device (ADR 0081, decision 6; P4-11): its own decision.
- Several issuers on one machine, SAML, SCIM, audit and limits: until a
  team asks.
- The members, roles and rights on a machine: the `server` track's
  members ADR (#2567); this ADR only records an account on a member.

## Not tried

The spike did not try passkeys, real e-mail, refresh rotation, or the
engine's check in Rust (it checked by `jose` in Node), or a token carried
in a door's `hello`.
