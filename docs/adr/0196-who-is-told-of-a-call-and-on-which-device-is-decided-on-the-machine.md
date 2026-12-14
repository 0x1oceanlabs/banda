---
status: proposed
date: 2026-12-15
---

# Who is told of a call, and on which device, is decided on the machine

**What the Person sees stays as it is today:**

- **While they look at Banda on a device**, meaning its window or tab is
  in front and in focus, that device tells them of a Task that calls: a
  toast, unless they look at that very Task. Their other devices stay
  silent, and no push goes.
- **While they look at Banda on no device**, each machine pushes its
  Tasks' calls to every device that takes pushes. Each open window also
  shows the desktop's notice, where its `[notify]` says so.
- **In Quiet** nothing tells, on any machine: no toast, no sound, no
  notice, no push. A call made in Quiet is not told when Quiet ends.
- **The desktop's Do Not Disturb** hides what that one device shows, and
  nothing else.

What changes is where this is decided. Today it is decided twice: once
on each machine, which pushes, and once in each window, which shows the
toast. After this ADR it is decided once, on the machine. Where today's
behaviour is unclear, this ADR asks Roma, below, and decides nothing.

_It serves [what we build](../what-we-build.md), story 1 (a day's work
across the Person's machines and devices), and rule 2 of
[the window](../window.md) (the engine decides). It amends ADR 0056,
decision 1, and ADR 0124, decision 10. It is P1-6 of
[the refactoring plan](../research/2026-12-07-deep-refactor-plan.md),
track `client` (#2571, #2745). Central accepted its shape on #2745 on
2026-12-15._

## Context

Whether a Task calls its Person is worked out in three places today:

- **`engine/src/status.rs`** folds each Project's Tasks for
  `banda status --follow`.
- **`engine/src/tell.rs`**, the machine's pusher, reads that fold. It
  writes the push's words itself and names the agents module's Pane
  kind.
- **The window** works out its calls a second time, from the sidebar's
  lists (`callsOf` in `@banda/ui/status`).

Whom to tell is decided in two places:

- **The pusher** pushes while no device holds `network.front`, and not
  in Quiet (ADR 0181).
- **Each window** decides again (`placeOf` in
  `platform/notifications/pane/src/tell.ts`). It stays silent while the
  Person looks at the thing, in Quiet, in the desktop's Do Not Disturb,
  or while it is away and another device is in front
  (`network.elsewhere`).

ADR 0124, decision 10, said that "the decision of whom to tell moves onto
the machine", and did not say how.

## Decision

1. **What calls is said once, by the agents module.** On each machine,
   the agents module says which Tasks call their Person, how they call
   (asks, failed, done), the words of the call, and where a tap on it
   goes. `banda status`, the pusher, Arc (#3109) and the window read
   that. None of them works it out again, and `engine/src` names no Pane
   kind.
2. **Who is told, on which device, is decided on the machine.** The
   engine part of the `notifications` module decides it, once for each
   device: a toast in that device's window, a push to it, or nothing. It
   decides from three things: the device in front (`network.front`),
   the Person's Quiet (ADR 0181), and the news, meaning a Task that
   begins to call. Its rules are the ones listed at the top of this
   page; it makes no new one.
3. **The window keeps the "how".** It draws the toast, plays the sound,
   shows the desktop's notice and keeps the bell. It also keeps what
   only the device knows: its `[notify]` and `[sound]`, and the desktop's
   Do Not Disturb. A window no longer decides whether a call is news, or
   whether it is the one to tell of it.
4. **An older machine tells as before.** A machine on a build before
   this one keeps telling as today, until it is updated. A window that
   reaches such a machine tells of that machine's calls as today.

## Questions for Roma

Until Roma answers one of these, today's behaviour stays as it is. Each
answer is written into this page before it is built.

1. **No device in front.** Each open window shows its desktop notice,
   and every device that takes pushes gets a push. A Person with two
   desktops and a phone is told three times. Keep it so, or tell only
   one device? And if one, which?
2. **Two devices in front at once**, for example two screens side by
   side, each with Banda in focus. Both windows show the toast. Keep it
   so, or tell only one of them?
3. **More than one Person on a machine** (#2771, #3375). `network.front`
   belongs to the machine, not to a Person. So while Ann looks at Banda,
   no push goes to Bob either. Should "in front" be each Person's own,
   as Quiet is (ADR 0181, decision 5)?
4. **The calls of Panes beside Tasks**, such as a terminal's (ADR 0161).
   Today only the window tells of them, and the machine never pushes
   them. Keep them the window's, or have the machine decide them too?

## Consequences

- ADR 0056, decision 1: the agents module says what calls, and no longer
  the window. The `notifications` module's engine part decides who is
  told, and its window part tells how.
- ADR 0124, decision 10: "the decision of whom to tell moves onto the
  machine" now says how. The decision is made once for each device, by
  the `notifications` engine part.
- The work comes in three PRs, each in its end shape:
  1. **(a)** The agents module says each Task's call once. `status.rs`
     and the pusher read it, and nothing changes that the Person sees.
     It needs no word from Roma, since it changes no behaviour.
  2. **(b)** The `notifications` engine part decides for each device,
     and `tell.rs` moves into it.
  3. **(c)** The window takes the "whether" from the engine part and
     keeps the "how". It is tried in a trial with two devices before it
     merges.

  (b) and (c) wait for Roma to accept this page.
- **The checks:**
  - An architecture test holds that `engine/src` names no Pane kind
    outside its tests.
  - A test of the engine part, from recorded stands, holds the rules:
    the device in front gets the toast; with none in front, a push goes;
    in Quiet, nothing.
  - A test holds that `banda status` and the pusher give the same list
    for the same recorded stands, before (a) and after it.
  - The window's tests hold that it tells only what the engine part
    said is its to tell.
