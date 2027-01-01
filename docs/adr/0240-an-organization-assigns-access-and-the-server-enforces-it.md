---
status: accepted
date: 2027-01-01
---

# An organization assigns access and the server enforces it

_Accepted by Roma on 2027-01-01 for servers bound to an organization
after the personal alpha (#2569). This serves [what we build](../what-we-build.md),
principles 1, 5, 6 and 8. It changes ADR 0192 (3–5), ADR 0178 (3–7),
ADR 0179 (1, 9–10, 14–15, 22) and ADR 0195 (1) for these servers.
It qualifies ADR 0124 (2–4, 6–7), ADR 0152 (1, 3) and ADR 0164 (7–8).
ADR 0180 (3) still holds for a team running its own unbound server._

## Context

Anna invites Mikhail to the organization once. Everyone can request
access to the documentation server. Engineering can request access to
the build server. If Mikhail leaves Engineering, he keeps his access to
documentation. The build server may still have a live session with his
laptop while it cannot reach Cloud.

## Decision

1. **Cloud keeps the roster and assignments.** An organization has
   members and optional teams. When binding a server, an organization
   admin chooses everyone, teams or individual members. A server admin
   confirms the binding locally. It belongs to the organization and
   survives the departure of either admin. Personal machines stay private.

   Require current membership and at least one current assignment to
   this server for listing, visitor grants and admission. Recompute
   eligibility on each change. An invitation to the organization alone
   grants nothing. Losing the last assignment ends this period of access.
   Leaving the organization ends all its assignments.

2. **The server keeps local roles and blocks.** Neither membership nor
   an organization role grants a machine role by itself. Map the issuer
   and stable account ID to one local Person. Link an existing member
   from an authorized session on that machine. Never merge by email or
   display name.

   A server admin confirms a new member's first device on each server.
   Show the Person, machine, key and proposed role. Compare a code with
   the Person over an independent channel. Until isolation of members'
   programs is verified, no setting, invitation, rejoining or account
   recovery may bypass this approval. Only then may an admin be offered
   a way to turn it off.

   For a further device, an admitted device of the same Person confirms,
   or a server admin if none remains. A local block covers all the
   Person's devices, survives restart and wins over Cloud permission.

3. **Each new organization session needs a fresh Cloud decision.**
   This includes a previously approved device, even on LAN or SSH.
   Apply the same rule before expanding rights through that session,
   including invitations, promotion, new devices and recovery access.
   A live session may keep working without a timeout while Cloud is
   unavailable. An admin can still block access locally.

   Each new `hello` starts a separate attempt. Check after device proof
   and before `welcome`. After waiting for approval, ask Cloud again.
   Recheck local blocks and known revocations under the same lock that
   protects final admission and revocation. Allow retry on timeout.
   Only report revocation when confirmed. Older clients must never fall
   back to personal entry or mistake an outage for revocation.

   A live `network.hold` cannot admit a page or another window. Keep a
   working connection until its replacement is admitted. A change of
   route within the same uninterrupted session needs no new check.
   Restart ends all sessions.

4. **Apply a revocation as soon as it arrives.** Record the change in
   Cloud and track delivery per server. The server blocks further use,
   ends every affected session and subscription, invalidates file links,
   invitations, pending approvals and delegated rights, and cancels queued
   actions and restarts. Stop that member's managed Agents and builds
   under the revoked authority. Keep Task history. A colleague continues
   under their own rights. Leave unrelated work alone.

   Distinguish removal recorded in Cloud, access closed on the server
   and confirmed process exit. Until the server hears, a live session
   can continue indefinitely. Even an entry approved just before removal
   may finish in that interval. A known revocation must always defeat a
   late approval. Rejoining never restores old devices, roles or passes.

5. **Only designated recovery admins have independent local Banda
   access.** Keep it separate from role, pairing and organization access.
   A revoked organization session ends even for a recovery admin. They
   must sign in locally in a separate session. Review and revoke that
   designation separately. Neither automatic local pairing nor an SSH
   route can restore organization rights. Operating system logins remain
   under the operator's control.

6. **Keep one owner.** The owner normally hands the machine to an
   existing machine member. If unavailable, the infrastructure operator
   can confirm that transfer at the server's system console. No Cloud
   role, recovery designation, in-app terminal or Agent can do so. Record
   one transfer and keep the binding. The former owner retains the admin
   role under ADR 0192 (3). Review that role and any recovery designation
   separately. Do not delay revocation for a handover. The role alone
   cannot open a session.

## Before implementation

Organizations are unbuilt. A per-server roster would repeat membership
changes on every machine. Expiring all sessions during an outage would
interrupt work. The chosen rule trades a fresh check at entry for an
unbounded delay when a revocation cannot reach a server.

- Tie decisions to one attempt, device, account, organization, membership,
  server, binding, period of access and revision. Test delayed replies,
  duplicate delivery, gaps, lost acknowledgments and removal followed
  by a return during sleep.
- Record the basis of access for each member, device, session and
  delegated action. Check it again at execution. Confirm closure only
  after durable enforcement. Report an unconfirmed stop. A duplicate
  stop cannot kill a colleague's run.
- Resolve existing local access before binding. Unbind ends access
  under that binding when applied. A new binding inherits nothing.
  Reconcile restored state before new organization entry or delegated
  restarts. A local block survives reconciliation. Keep emergency
  transfer disabled until the system console can be distinguished
  from an in-app terminal.
- Until programs are isolated, members able to run them must trust
  one another. Stopping managed work cannot undo an SSH key or an
  unmanaged process someone left behind.
