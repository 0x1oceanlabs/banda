---
status: accepted
date: 2027-01-01
---

# A managed relay grant only carries traffic

_Accepted by Roma on 2027-01-01 for Banda Cloud (#2569). This serves
[what we build](../what-we-build.md), principles 5, 6 and 9. It amends
ADR 0081 (14), ADR 0177 (3, 5–6), ADR 0178 (1, 3–4, 7) and ADR 0180 (1).
On the managed relay it changes the first dial in ADR 0214 (1–3) and
ADR 0232 (3)._

## Context

[ADR 0214](0214-an-invitation-lets-a-new-device-reach-a-machine-through-the-relay.md)
lets a new device reach a machine before it has an account. A relay
that accepts a temporary invitation key can do that. On Banda's managed
relay each endpoint needs permission to use the service, including on
its first connection. Only the machine can admit a device.

## Decision

1. **The same machine keeps the same host key across routes.** Keep
   the door of ADR 0124 and the route owners of ADRs 0164 and 0232.
   Match the key the door proves. An SSH alias, a local address and
   a Cloud listing can all lead to one machine. Changing a route never
   changes rights. A different key at a familiar address cannot inherit
   the old pairing. Verify it separately.

   Show saved methods, Cloud binding and the actual live route separately.
   A machine listed in Cloud can be away or connected directly. Report LAN
   or managed relay only when the route owner can tell.

2. **Every Person using the managed relay needs their own eligible
   Banda account.** An invitee needs one too (ADR 0178, decision 6).
   Each device proves its own key from the first dial. A bound machine
   proves its host key and binding. Check current service eligibility
   and the right to reach this machine on every issue and renewal.
   A link, a pairing or another Person's account alone cannot get a grant.
   An invitation can identify which machine to reach. It carries no grant.

   A device session can renew relay credentials. Keep that authority
   separate from the proof for pairing a new device at the door
   ([ADR 0238](0238-signing-in-does-not-bind-a-machine.md)). Neither
   credential substitutes for the other. The same rule applies to a
   browser. Keep its non-extractable device key (ADR 0124, decision 5).

3. **A grant has a limited lifetime.** With no current answer, issue
   nothing. Delisting a binding stops new grants for it. A request
   already authorized may finish. An existing grant can outlast sign-out
   and an established connection can outlast its grant. Enforce device
   removal at the machine regardless of transport. Do not promise that
   ending account access closes an open connection.

4. **Cloud supplies discovery and transport.** Keep Better Auth and
   one issuer. Use Convex for the account and directory, with grant
   issuance in a separate Convex project, and Iroh Pro Shared for
   managed relay. This replaces the VM and Postgres requirements for
   these services and the plan to operate the managed relay ourselves.
   The service code, operations and deployment stay private (ADR 0180).
   The authority to deploy does not change.

   The directory can keep the machine's chosen name, public host key,
   relay, binding and network policy history needed for discovery and
   admission. It learns of eligibility checks. The relay can observe
   endpoints, timing and volume. These services need no Task content,
   Project files, machine roles or key that opens an engine session.

## Scope and checks

The managed path is unbuilt. The current relay and its invitation flow
continue under ADR 0214. Keep independently configured routes, including
a manually configured relay, usable without a Banda account. Only Roma
can grant or withdraw access to the closed alpha. No public registration,
price, quota or production rollout follows from this decision.

Check that an invitation alone still works on the existing path and
cannot obtain managed transport. Test an eligible invitee, a grant
presented without a pairing, a changed host key and renewal during a
Cloud outage. The wire format, compatibility checks and proof on the
Web client still need work.
