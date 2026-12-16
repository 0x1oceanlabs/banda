# Notifications

`platform/notifications`, a part of the platform. Tells you of what calls,
by toasts and the desktop's notifications; the bell on the bar shows the
last toasts again.

## Who is told

Each machine tells of its own Tasks, each Person of what calls them ([ADR
0196](../../docs/adr/0196-who-is-told-of-a-call-and-on-which-device-is-decided-on-the-machine.md)):

- While a Person looks at Banda on a device of theirs (`network.front`),
  its window tells them and the machine pushes nothing to them.
- While they look at none, it pushes to each of their devices that takes
  pushes, unless their Quiet holds. A call held so is told of no more.
- What calls in a Project as it comes back, from the archive or with its
  folder, is pushed no more; a new Project's first call is.
- Where another Person of the machine looks, and their Quiet, change none
  of it.

The engine part decides this in one place (`Pushes::now`), which the
pusher asks before each push and `banda call notifications.pushes` answers
its caller. It names no App: how a Person's Tasks stand is handed to it
(`tell.rs`'s `Teller`, by `engine/src/calling.rs`, from the agents module's
counts), and the facts of their devices are the network module's. Each
Person's Tasks, the owner's and a member's alike, are read in the engine's
own process, as them, by two reads and nothing that acts.

A window still works out for itself what is news to it: that comes from
the engine part next (ADR 0196, decision 3).

## Where things are

- **`engine/`**, its part in the engine: `lib.rs` says where a Person's
  calls go now, `tell.rs` what is news and what a push says.
- **`pane/`**, its part in the page: one `defineModule` in
  `pane/src/index.ts`, with its Panes, actions and widgets.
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
