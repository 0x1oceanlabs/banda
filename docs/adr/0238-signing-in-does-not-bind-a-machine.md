---
status: accepted
date: 2027-01-01
---

# Signing in does not bind a machine

_Accepted by Roma on 2027-01-01 for the personal Cloud alpha (#2569).
This serves [what we build](../what-we-build.md), principles 4, 5 and 6
and story 1. It amends ADR 0178 (2–4, 7), ADR 0195 (1–2) and ADR 0164
(3, 5, 7, 10). It clarifies ADR 0179 (9, 14–15)._

## Context

A Person signs in on arc so they can open a Task from a new Mac. The Mac
can stay a client. Making its own files and terminal reachable would be
a second decision. Equally, a new machine list says nothing about the
history of an existing network.

## Decision

1. **The account identifies the Person.** Use the issuer and its stable
   account ID. Never join accounts by name or email. Keep Google, Apple
   when available and a verified passkey as sign-in methods (ADR 0195).
   A mail code only verifies an address. The Person can require a verified
   passkey for every fresh sign-in, including after a provider signs them
   in. This starts off. Enabling it ends weaker account sessions. Recovery
   can register a replacement key under 0195 (4), then sign-in still
   requires the key. A passkey and approval of a device are independent.

2. **Only the machine's owner binds a personal machine.** After sign-in,
   offer Bind once if the directory confirms the account has no machines
   and the Person owns this machine. A failed lookup or an offline machine
   cannot establish that. Declining keeps the Person signed in. They can
   choose Bind later. With an existing list, show the machines and
   their reachability first.

   Bind requires a Person's gesture with local administrative rights.
   Confirm the account and machine together. The machine signs the
   binding. Neither an Agent, a browser callback nor a change to a setting
   can create it. Trust the issuer only for the current binding. Unbind
   ends that trust locally even offline. Tell the directory which binding
   ended until it acknowledges it. A later Bind survives a delayed Unbind.

3. **The door pairs a device.** For pairing through the account, use
   the device's signed request (`ask`). Verify proof of the device key
   and the device-bound account token. Check the issuer, current binding
   and eligibility with Cloud. Apply local identity and admission rules
   before recording the pairing. A token opens no session. A paired
   device proves its own key at each session.

   Independent routes such as LAN, SSH and a tailnet still allow both
   initial personal pairing and reconnection without Cloud.

4. **Only a verified first personal Bind defaults to letting in a fresh
   owner device without confirmation.** This includes an existing local
   network only if every machine and the directory establish that the
   network has never bound and no approval requirement exists. Uncertain
   history requires approval. Without a directory answer Bind cannot
   complete. Updates, restores, later bindings and joins never silently
   turn approval off. A removed key needs fresh consent.

   An owner on a device already in can require approval for the network.
   Only the machines sign their log. Record the policy and distinguish
   automatic admission from explicit approval, including across joins.
   A concurrent requirement wins. The directory can report a stricter
   requirement. It cannot relax one. Recheck before admitting. If the
   policy cannot be established, wait or require confirmation. Tell the
   owner's devices about automatic admissions, including on return from
   sleep. Show which machines have yet to apply a stricter policy.

5. **A member's device belongs to that member on that machine.** On
   a shared personal machine, approval for an existing member's new
   device starts on. Only a machine admin can change that policy. When
   required, one of the member's admitted devices confirms, or a machine
   admin if none remains. A sleeping device still counts. Confirming
   never gives the requester the approver's role. Only the owner's
   devices join the personal network log. An organization server follows
   [ADR 0240](0240-an-organization-assigns-access-and-the-server-enforces-it.md).

## Consequences and checks

With approval off, control of the account or issuer can give a new key
the owner's existing rights, including a terminal. Removing a device
alone cannot contain an account compromise. Signing out ends account
renewal. Removing a device closes its sessions as each machine learns
of the removal. For a lost device do both and report each result.

This is the design for the alpha. Check a declined first Bind, a new
Mac remaining a client, a concurrent stricter policy, a removed key and
an offline direct reconnect. Check transport separately under
[ADR 0239](0239-a-managed-relay-grant-only-carries-traffic.md).
