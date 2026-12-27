---
status: accepted
date: 2026-12-22
---

# An invitation lets a new device reach a machine through the relay

_This serves [what we build](../what-we-build.md), principles 5 and 6.
It extends [ADR 0177](0177-a-machine-is-dialled-by-its-host-key-through-a-relay.md),
decisions 4, 5 and 6, for the time before the account.
On 2026-12-21 Roma chose to list a new phone by hand for now, then
build first pairing by invitation (#3041, #4960). He accepted this ADR
on 2026-12-22: "Да, принять." ("Yes, accept.")_

## Context

A machine tells Banda's relay which devices belong to its network.
A new device gets on that list by asking at the machine's door. Where
the relay is its only way there, the device needs to reach the door
before it belongs to the network.

## Decision

1. **The link stays the same.** The machine and the device each make
   a temporary key, the pass, from the secret already in the invitation
   (ADR 0152, decision 3). The machine tells the relay the pass's public
   key and when the invitation expires. The relay receives no secret.
   The engine's [rule and test](../../platform/network/engine/src/vouched.rs)
   give every client the same key for the same secret.

2. **The pass gets the device to a door as a stranger.** The relay
   admits an endpoint before it knows which machine it will dial.
   A pass can reach another door as a stranger too. Only the inviting
   door accepts the invitation. The device checks that door against
   the host key in the link and proves its own device key as usual.
   One invitation pairs one device.

   The pass is the dialler's iroh key for first pairing. If the
   answer gets lost, the same device may ask again by that pass
   while it lasts. Once it gets the answer the device dials by its
   own key. The pass never enters the network's log.

3. **The answer must get back.** Once the machine adds the device,
   it tells the relay the device's key too. It leaves the pass in
   place for the answer until the device comes in by its own key
   or the invitation expires, whichever comes first. Devices already
   paired have priority. An open invitation needs room for both keys.

4. **The machine lists passes apart from ordinary keys.** Only the
   ordinary keys survive a restart of the relay. A pass in the separate
   list expires at the original deadline, at most five minutes away, even
   if its machine goes offline. Cancelling an invitation ends its
   use at the door at once and the machine withdraws the pass.
   A machine that can still answer tells the relay its open passes
   again when it reconnects.

   The first engine that sent passes (#5036) put them among the
   ordinary keys. A relay cannot tell them apart in such a list.
   Before relying on expiry, upgrade those senders and have each
   replace its old list or clear that list.

5. **An older relay still hears of removals.** Where it cannot read
   the list with passes, the machine sends the ordinary list alone,
   with no pass added to it. A device the relay already knows can
   still dial by its own key.
   First pairing with no pass available needs a door the device can
   reach directly or a key already on the relay's list.

## Where it stands

Decisions 1 to 5 are built: the engine's part in #5036 and #5068, the
window's in #5065, and the relay's in Banda's relay program. The phone
dials by the pass in `platform/link` (#4960). `relay.banda.so` still runs the
stock relay with a list kept by hand, so no invitation lets a new
device in there yet.

## Limits

This is for the owner's devices. A member's device stays outside
the network's log (#4970). Its invitation gets no pass. The first
machine still goes on the relay's list by hand. Opening the relay
beyond Roma's own machines still waits for the reviews in #3192.
The account's rules in ADR 0178 and ADR 0195 stand.

_Amended 2026-12-22 (#5168; Roma, "Да, пускать через relay." ("Yes, let
it in through the relay.")):_ an invitation for a member, or a member's
for a device of their own, gets a pass by the same rules as the owner's.
In the relay's room for one machine's list the network's own devices come
first, then a place for open invitations, then members' devices.
