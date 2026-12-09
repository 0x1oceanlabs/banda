# Better Auth as Banda's account, tried

The spike ADR 0081 (decision 7) asked for before the account is built
(#2688, track `cloud` #2569), 2026-12-09. Roma's picture of the account,
and his answers of the same day, are in #2569: a Person signs in on a
device and is connected to their own machines and to those of the
organisations that invited them; an invitation is one thing with two
carriers, a link or the account (ADR 0177, decision 5); roles live on the
team's machine; a new device signed in is let in at once, unless the
machine asks for a confirmation from a device already in. The account is
built after the milestone "a machine is reached with no tailnet". It serves
principle 6 of `docs/what-we-build.md`: a team can run all of it itself.

## What was run

`better-auth` 1.7.30 and `@better-auth/oauth-provider` 1.7.30 (both
`latest` on npm, MIT; 1.8.0 is in beta), Postgres 17 in Podman, Node 24,
on arc, on loopback, with e-mail and password and the e-mails written to
the console. Every check below was a script; the tokens were checked by a
separate script with `jose` 6.3.0 alone, which stands for the engine
checking a token by itself. The scripts are outside the repository.

## What it showed

**The OIDC issuer works, and the engine can check its tokens alone.** The
issuer is `@better-auth/oauth-provider` (its docs: "OAuth 2.1 Provider");
the older `oidcProvider` of the core package is no longer in 1.7.30. A
script ran the code flow with PKCE (S256, required) from sign-in to
token. The checker fetched the discovery document and the JWKS and
verified signature, issuer, audience, expiry and type of the access token
and the ID token, and refused a wrong audience and a changed payload.

- Keys are **Ed25519** (EdDSA) by default, as Banda's host and device
  keys are.
- An access token is a JWT (`at+jwt`, RFC 9068) **only when the request
  names a configured `resource`**; without one it is opaque, and no
  engine can check it alone. Banda's clients always name one.
- A loopback redirect needs the client registered as `native`.

**The device's key rides in the token by DPoP.** The client sends the
thumbprint of its Ed25519 key at authorize (`dpop_jkt`) and a DPoP proof
at the token endpoint; the token comes back as `DPoP` with
`cnf: { jkt }`, the thumbprint of that key, and is refused without the
proof. So a token says which device key it belongs to, and the engine
checks a proof against it. A claim of our own also works
(`customAccessTokenClaims`), but only per registered client, not per
request. An arbitrary key sent by the client is not copied into the token.

**`banda login` over SSH works with the device grant of the OAuth
plugin.** `oauthDeviceAuthorization()` gave a user code, answered
`authorization_pending` while waiting, and after the Person approved it
in a signed-in session gave an EdDSA JWT access token, an ID token and a
refresh token, which the checker verified by the JWKS. The core
`deviceAuthorization()` gives an opaque session token instead, which only
Better Auth can check: not that one.

**Organisations, roles of our own and invitations work.** Two
organisations; a role `viewer` of our own beside owner, admin and member
(`createAccessControl`); a Person invited by e-mail to one as viewer and
to the other as member accepted both; the lists of a Person's
organisations and an organisation's members, with roles, were right; a
viewer's permission check answered as set. **An invitation carries fields
of our own:** `hostKey` and `relayUrl` were stored with it, answered with
it, and handed to the e-mail's sender. Better Auth writes no invitation
link itself: the e-mail's text is ours.

**Maturity.** None of the three plugins' pages says beta. The project moves
fast: 28 releases since 2026-11-01; the OAuth provider package first came
out on 2025-12-22 and follows the core's version. Open issues naming them,
roughly: the OAuth provider 128, organisation 97, device authorization 10,
DPoP 8. MIT; nothing run needed a paid service or Better Auth's network.
Its telemetry package is off unless turned on (read in its source, not
watched on the wire).

## What an account's ADR would say

A proposal, from this spike and Roma's answers; it is written as an ADR
only with Roma's decisions in it.

- **`auth`**: Better Auth with Postgres, Banda's at `auth.banda.so`, a
  team's own in its place. Sign-in by e-mail and passkeys (ADR 0081,
  decision 7); the OAuth 2.1 provider with JWT access tokens for one resource,
  the engine; DPoP binds each token to the device key; the OAuth device
  grant for `banda login`; organisations with invitations whose fields
  carry the machine's host key, its relay and the role offered.
- **`api`** (the directory): which machines a Person or an organisation
  has, by host key and relay; it brokers a new device's pairing by asking
  the machine for a one-time bootstrap bound to the device's key (ADR
  0081, decision 3). It never holds a key that opens an engine.
- **The engine**: trusts one issuer, a setting (Banda's by default, a
  team's own); checks the token by the JWKS it caches, its audience, and
  the DPoP proof against the device key that signs at the door; then
  pairs the device at once, or asks a device already in, by the machine's
  setting. Roles are the machine's; the token says who, not what they may.

## Limits

- One run each, on loopback, with consent pages skipped and no real
  e-mail; refresh rotation, introspection, dynamic client registration,
  e-mail verification, passkeys and the 1.8 beta were not tried.
- The two device-grant plugins were run one at a time, not together.
- Reading an accepted invitation back answered `INVITATION_NOT_FOUND`; not
  looked into.
- The engine's check was `jose` in Node, not Rust.

## Sources

- better-auth 1.7.30 and @better-auth/oauth-provider 1.7.30, their source
  and <https://www.better-auth.com/docs>, read 2026-12-09.
- RFC 9068 (JWT access tokens), RFC 9449 (DPoP), RFC 8628 (device grant).
- ADR 0081, decisions 3, 7, 9, 15; ADR 0177; #2569.
