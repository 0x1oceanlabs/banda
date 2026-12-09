---
status: proposed
date: 2026-12-09
---

# Banda's account signs a Person in, and a machine bound to it lets their devices in

_It serves [what we build](../what-we-build.md), principle 6 (whatever
Banda Cloud does, a team can run itself), and makes ADR 0081's decisions
3, 7 and 9 exact for the account, with the spike of Better Auth
([research](../research/2026-12-09-better-auth-as-banda-s-account.md),
#2688) and Roma's answers of 2026-12-09 (#2569, its last two comments).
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
   - Sign-in by **an e-mail code and passkeys**. No passwords, no social
     sign-in now (Roma, 2026-12-09).
   - It is an OAuth 2.1 and OIDC issuer (`@better-auth/oauth-provider`
     with the `jwt` plugin): access tokens are JWTs (`at+jwt`) signed with
     Ed25519, for one resource, a Banda machine, and short-lived.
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
   service of ours, and depends on none, as its relay is off until needed
   (ADR 0177, decision 3). One issuer for a machine; several at once are
   not built until a team asks.

3. **Binding a machine to an account.**
   - **The gesture:** Settings → this machine → Bind to an account. The
     window signs the Person in to the issuer on this device, and the
     machine makes the binding. On a Person's own machine, its Person
     binds it; on a team's machine, an admin, by the machine's own right
     (the seventh right of the `server` track's members ADR, #2567).
   - **What the machine records**, in `machine.toml`: the issuer, and the
     account or organisation it is bound to, by their IDs at the issuer.
   - **What it tells the directory** (`api`), signed by its host key: its
     host key and its relay's URL, for that account or organisation.
     Nothing else: no name of a Project, no member, no device.
   - **How it is undone:** Unbind, in the same place, by the same right.
     The machine forgets the issuer at once, takes no token from then on,
     and asks the directory to drop its entry. Devices already paired
     stay paired: they were let in by their own keys. Removed from the
     directory on the account's side, the machine is only no longer
     listed; it still trusts the issuer until unbound on the machine.

4. **A token pairs a device once; it never opens a session.** A device
   signed in to the account comes to the door of a machine the
   directory lists for it, by the relay or any route, and offers its
   token with a DPoP proof by its device key. The machine checks the
   token by the issuer's JWKS, which it caches: signature, issuer,
   audience, expiry, and the proof against the thumbprint. It lets the
   device in only if the token's account is one it has as a member: its
   Person's own account on a Person's machine; on a team's machine, a
   member who joined by an invitation. Membership of the organisation
   alone lets no one in. Then the device's key is paired, as by an
   invitation (ADR 0152), and from then on only that key opens a session
   at the door; the token is not kept.
   - **At once, by default.** A machine has a setting to ask a device
     already in to confirm a new one first (Roma, 2026-12-09); a team's
     machine may turn it on.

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

7. **What each service sees and holds.**

   | | Keeps | Sees in passing | Never has |
   |---|---|---|---|
   | `auth` | A Person's e-mail, passkeys' public keys, sessions; organisations, who is in, invitations (the machine's host key, its relay, the role offered, the secret until taken); its own signing key | The device key's thumbprint in each token it signs; when a Person signs in | A key that opens an engine; a session at a door; anything a machine holds |
   | `api` (the directory) | For each account or organisation, its machines' host keys and relays' URLs, signed by each machine | Which device asks for the list | Members' roles; content; any key but public ones |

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

## What this ADR does not do

- Push to a device (ADR 0081, decision 6; P4-11): its own decision.
- Several issuers on one machine, SAML, SCIM, audit and limits: until a
  team asks.
- The members, roles and rights on a machine: the `server` track's
  members ADR (#2567); this ADR only records an account on a member.

## Not tried

The spike did not try passkeys, real e-mail, refresh rotation, or the
engine's check in Rust (it checked by `jose` in Node). It did not try a
resource per machine either (questions below).

## Questions for Roma

1. **A token's audience.** Pick: one resource per machine
   (`banda:machine:<host key>`), so a token for one machine pairs at no
   other; untried, as Better Auth lists its resources in its config.
   Other: one resource for every machine, each machine checking only
   that the account is its member.
2. **When the machine talks to `api`.** Pick: only at Bind, Unbind and
   when its relay's URL changes; no standing connection. Other: a
   heartbeat, so the directory shows which machines are online (that is
   what a device learns at the door anyway).
3. **A token's life.** Pick: 10 minutes, no refresh token for pairing,
   as it pairs once; the device keeps its session in `auth` to list its
   machines. Other: Better Auth's hour.
4. **A Person's devices on a team's machine.** Pick: every device of a
   member's account is let in by its token, each asking the setting of
   decision 4. Other: only the device that took the invitation, others
   by an invitation each.
