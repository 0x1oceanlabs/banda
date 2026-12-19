---
status: accepted
date: 2026-12-19
---

# A phone is told through a gateway that is a push service

_Decided by Roma on 2026-12-19 in the `phone` track's Task, on the options
of #4462: "A, сначала Android" (the gateway is a push service, Android
first). It serves [what we build](../what-we-build.md), story 1 (one
Banda on every machine) and principle 6 (everything can run on the
Person's own machines; Banda Cloud is a convenience). It makes ADR 0081,
decision 6, exact for a native phone, and adds a device's kind to what
ADR 0124 built as SE7. Tried on a server only, against a stand-in for
Google's service: no notice has reached a phone yet._

## Context

A machine tells its Person on a device that is not looking: who is told
and in which words is the machine's (ADR 0056, ADR 0196), and the push is
Web Push straight from the machine, sealed to keys the device made (RFC
8291) and signed with a push key the device made (RFC 8292). A browser
has a push service to take it. A native phone has none: the system
delivers only what comes through Apple's or Google's service, under keys
of the app's maker, and the phone's app holds no link while it is behind
(ADR 0202, decision 7).

ADR 0081 decided that a native app is pushed to through Banda Cloud's
gateway, which holds those keys and sees a sealed payload. It did not say
what the gateway speaks. The keys cannot be on the machines: Banda's code
is open (ADR 0180), and whoever has them pushes as the app.

## Decision

1. **The gateway is a push service.** It speaks what a machine speaks
   already: a `POST` of an `aes128gcm` body with `TTL` and a VAPID
   signature (RFC 8030, 8291, 8292), to an address it gave the phone. It
   turns each into one message of the system's service. To a machine a
   native phone is one more device with a subscription: the engine's
   push and the rule of who is told do not change.

2. **The gateway sees a token and a blob.** It keeps, for an address, the
   system's token of the phone and the public half of the phone's push
   key, and takes a push for that address only under that key's
   signature. It keeps no payload and logs neither the token nor the
   payload. Nothing of the Person's work is readable outside their
   machines and devices.

3. **The phone opens the message itself.** It makes its push keys and
   keeps them as it keeps its secret, gets its address from the gateway
   and gives it back when it wants no more notices, and hands the
   subscription to each machine it reaches by
   `network.push_to`, as a browser does. A notice shows the machine's own
   words; where the phone cannot open a message it says "A Task needs
   you". Opening a sealed message is the link crate's (`platform/link`),
   one code for both systems. A tap opens the Task and nothing else (the
   phone's decision of 2026-12-14).

4. **The gateway answers as a push service does.** Taken, the device
   gone (the machine then forgets the subscription), too large, too
   many. Its size bound is the system's services', smaller than a
   browser's push service has: the engine bounds what it seals for every
   device to fit (#4477).

5. **Android first, by FCM.** An Android data message is opened by the
   app, with no extension. iOS comes with the Apple Developer account: it
   needs a notification service extension, and without the account an
   app has no push entitlement to try it with.

6. **The gateway's code is the cloud's, in the private repository** (ADR
   0180), and Banda's own gateway is not offered for others to run. What
   the app asks of a gateway is public: it is Web Push, and the calls by
   which a phone gets its address and gives it back. Any push service
   that speaks them serves a build of the app that names it: the address
   is a setting of the build, as the relay's is.

7. **With no gateway, a phone is told nothing while its app is behind.**
   A build with no gateway's address, or a phone whose Person did not
   turn notices on, hands no subscription to a machine: the machine
   pushes to its other devices as before, and the Task's call waits in
   the phone's list for when the app is opened. Nothing else of the
   phone depends on the gateway.

## What is not decided here

- Whose the Firebase project is and where a trial gateway runs: Roma's,
  asked in the track's Task.
- A later push taking an earlier one's place (`Topic`), and a notice
  taken back: the app does both from the opened message when they are
  built.
- Android with no Google (a UnifiedPush distributor takes Web Push as it
  is): a later road beside this one.
- A way to turn notices on after "Not now", in the phone's settings.

## Consequences

- The app's maker's keys are in one place, the gateway, and a machine
  needs none.
- A gateway that is down delays a notice and loses nothing else: the
  Task's call stays in the list.
- The gateway learns when a device is told, how large the message is,
  and the network address the push came from. It does not learn of
  what, or in which words.
- An address no push or phone has used for a long time is let go: a
  phone that comes back after it subscribes again.
- A phone whose id changes stops being told until it subscribes again
  (#3712).
