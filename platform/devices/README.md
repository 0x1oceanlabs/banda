# Devices

`platform/devices`, a part of the platform. The devices this machine lets in
at its door, and the host key it proves itself to them by (ADR 0124): a
desktop's window, a browser, a phone or a CLI on another machine, each by a
key of its own that never leaves it. Only the Person pairs or removes one,
and a device removed loses its sessions at once. The machine's log says
the removal, `removed` with the device for its subject: the part's one
fact, which the workspaces hear to let go of that device's arrangement.

A device this machine has not paired asks at its door, and the Person
allows it by its code; or they make an invitation first
(`devices.invite`, ADR 0152), a secret for one device and five minutes,
and the device that proves it holds it is paired with no one asked.

Where `serve-door` in machine.toml says so, the module serves this
machine's door on the tailnet with `tailscale serve`, on its channel's
port (`served_port`, ADR 0152, decision 4): only on a port that is free
or goes to its door already, and it takes down only what it served, as
`served-door.json` in the state says. `devices.serving` streams how it
stands: wanted, asking, where, or why not (`engine/src/served.rs`).

`devices.nearby` lists the other computers of the tailnet whose door, on
that same port, answers with a Banda engine's line: each one's name, door
and host key, a suggestion and never a trust (ADR 0152, decision 5;
`engine/src/nearby.rs`). Add a machine shows them; a click asks at that
door.

Another of the Person's machines that brings a Task here is a guest (ADR
0125): `devices.expect` lets its host key in for one move into one Project,
a day at most, and the kernel holds it to the methods a move needs.

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its contract.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0124](../../docs/adr/0124-every-client-reaches-every-machine-by-one-road-at-its-door-by-its-own-key.md): Every client reaches every machine by one road: at its door, by its own key
- [ADR 0125](../../docs/adr/0125-the-engines-carry-a-task-s-move-and-the-window-may-close.md): The engines carry a Task's move, and the window may close
- [ADR 0152](../../docs/adr/0152-a-device-joins-a-machine-by-asking-at-its-door-and-an-invitation-carries-the-door.md): A device joins a machine by asking at its door, and an invitation carries the door

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
