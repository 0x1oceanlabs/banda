# Keys

`platform/keys`, a part of the platform. Banda's keys (ADR 0071): every
action with its keys in force, and the lines of keys.toml that bind them,
written as `banda settings set` writes after the look's checks. `banda keys`
is its command; an Agent has `act` as a tool, and the rest as commands by
their tools' names, which it does seldom (`seldom`; ADR 0173, decision 4).
Only the Person binds a key that acts as them (ADR 0083). Who changes
keys.toml is the settings module's rule (`may_change_key`): its mod is
the machine's own window's, set from that window or a program on the
machine, never another device at its door. The rest of
Banda's settings are the settings module's
([`platform/settings`](../settings/README.md)).

The list reports the keys the Window receives. Commands available only
by ID have no key. The look's `key_target` resolves an old binding for
the card when checking or naming it. An explicit `banda act` keeps the
operation the caller named (#5050).

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its contract.
- **`skill/`**, its topics of the Banda skill.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0068](../../docs/adr/0068-the-mod-is-the-person-s-and-every-key-shows-as-it-is-pressed.md): The mod is the Person's, and every key shows as it is pressed
- [ADR 0071](../../docs/adr/0071-every-key-is-an-action-s-and-the-person-an-agent-and-an-app-bind-it-alike.md): Every key is an action's, and the Person, an Agent and an App bind it alike
- [ADR 0083](../../docs/adr/0083-banda-keeps-its-own-state-out-of-an-agents-reach-and-only-the-persons-gesture-acts-as-the-person.md): Banda keeps its own state out of an Agent's reach, and only the Person's gesture acts as the Person
- [ADR 0087](../../docs/adr/0087-the-window-holds-the-areas-the-tiling-the-panes-and-here-is-their-context.md): The Window holds the areas, the Tiling the Panes, Apps fill them, and Here is their context
- [ADR 0127](../../docs/adr/0127-the-window-shows-and-asks-and-each-thing-has-one-place.md): The window shows and asks, and each thing has one place

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
