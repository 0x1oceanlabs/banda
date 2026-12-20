# Notifications

`platform/notifications`, a part of the platform. Tells you of what calls,
by toasts and the desktop's notifications; the last notices fill the
Bar's bell, under Quiet (the Window's Slot `bar.bell`,
`pane/src/BellCard.tsx`; #4436).

## Who is told

Each machine tells of its own Tasks, each Person of what calls them ([ADR
0196](../../docs/adr/0196-who-is-told-of-a-call-and-on-which-device-is-decided-on-the-machine.md)):

- While a Person looks at Banda on a device of theirs (`network.front`),
  its window tells them and the machine pushes nothing to them.
- While they look at none, it pushes to each of their devices that takes
  pushes, unless their Quiet holds. A call held so is told of no more.
- A Task that begins to call is told of if that call began since the last
  reading of its Person's Tasks, by what calls and the time the agents
  module says (`Stands.by`, `Stands.since`). So an old one is told of no more as its Task comes out
  of the archive or is marked unread, or as its Project comes back or comes
  here from another machine; a new Project's first call is.
- Each Question of a Task is told of as it is asked, also while another
  waits (ADR 0198): the engine names each (`Tell.by`), and each has a push, a
  toast and a notice of its own, which the window takes back as that one is
  answered (`eachOf`). A phone's notice goes with the Task's next push,
  which says what of the Task calls by then and when that was
  (`Pushed.calls`, `Pushed.at`; `client/web/public/sw.js`): the phone shows
  only what is pushed to it, so one answered meanwhile stays until then.
  Its row and its count stay one. A turn that failed
  behind a Question is told of once that is answered.
- Where another Person of the machine looks, and their Quiet, change none
  of it.

The engine part decides this in one place (`Pushes::now`), which the
pusher asks before each push and `banda call notifications.pushes` answers
its caller. It names no App: what calls a Person, since when, is handed to it
(`tell.rs`'s `Teller`, by `engine/src/calling.rs`, from the agents module's
counts), and the facts of their devices are the network module's. Each
Person's Tasks, the owner's and a member's alike, are read in the engine's
own process, as them, by two reads and nothing that acts.

A window hears the same decision for its own device, on the stream
`notifications.tells` (`windows.rs`): first, once, what calls its Person
already; then each Task that begins to call them, for this device to tell
of. From that first word on this machine decides for its Tasks. The window
keeps the how: toast, sound, notice, bell, its `[notify]`, the desktop's Do
Not Disturb, and that a thing looked at is not told of. A word and the call
it is about come to it by two roads, so a word waits for its call up to
10 s (`pane/src/words.ts`).

In a browser the notice is the push alone: the page's worker shows it
(`client/web/public/sw.js`) as the machine pushes while the Person looks
at no device, and the window toasts. No page code shows a notice of its
own, which would tell twice of one call (the web's architecture test;
#4596).

What no machine says, the window decides by itself, all in
`pane/src/itself.ts`: a terminal's calls, a browser's tab that waits for
its Person, every call of a machine of an older build or not heard now,
and what called already as the machine's first word came.
Of these it tells of nothing in a Project's first list of Tasks
(`#ofFirstList`): that called before it looked, as all that a device finds
which opens Banda for the first time. In Quiet the window tells of nothing,
whatever a machine says.

## Where things are

- **`engine/`**, its part in the engine: `lib.rs` says where a Person's
  calls go now, `tell.rs` what is news and what a push says, `windows.rs`
  the windows that hear it.
- **`pane/`**, its part in the page: one `defineModule` in
  `pane/src/index.ts`, with its actions and what fills the bell's card.
- **`desktop/`**, its part in Electron's main process.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## Quiet

The Person's Quiet holds every call, on every machine of their network
(ADR 0181): the engine keeps it in the network's log, and the window
reads it (`client/web/src/calls/quiet.ts`). The module tells nothing while
it holds. The desktop's Do Not Disturb is the device's alone, apart from
it: the module reads it as `[notify]` says (`pane/src/system.ts`).

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0048](../../docs/adr/0048-the-toasts-are-sonner-s-and-a-bell-shows-the-last-ones-again.md): The toasts are Sonner's, and a bell shows the last ones again
- [ADR 0056](../../docs/adr/0056-the-notifications-module-tells-the-person.md): The notifications module tells the Person
- [ADR 0196](../../docs/adr/0196-who-is-told-of-a-call-and-on-which-device-is-decided-on-the-machine.md): Who is told of a call, and on which device, is decided on the machine; it amends 0056, decision 1

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
