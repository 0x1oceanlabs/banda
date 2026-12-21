# Machines

`platform/machines`, a part of the platform. What this machine is called and
drawn by, the same in every window that shows it: a name of up to 16
characters and an icon, any of Lucide's by its name, as its own
machine.toml says, else as Banda finds them from its hostname and what it
is (ADR 0095). The engine says them in its welcome and on the stream
machine.named as they change. Only the Person changes them. The ten
original icons keep their names on the wire. For any other drawing,
`icon` is `desktop` and `lucide` carries the name from machine.toml. Older
windows read the fallback, including when adding a machine over SSH.

The engine also keeps the machine from idle sleep while its
Agents work, while on power if the Person says so, and by the Person's hand
until a time or until turned off (`awake-until`), as machine.toml says,
and says its battery and why it is awake on the stream machine.power, read
only while a window hears it (ADR 0097). Its machine.toml also says
whether Banda serves the door on the tailnet, `serve-door`, which the
network part does (ADR 0152, decision 4), and the relay it is reached
through by its host key, `relay`, none by default (ADR 0177, decision 3).
And `machines.at_work` says what Quit ends on this machine: how many of
its Agents' Turns run, as the kernel counts them for a restart too, and
its terminals where a command runs in front of the shell, as the terminal
App tells the kernel (ADR 0175, decision 9).

An Agent's pass reads all of this, as its Person does, and changes none of
it (#843): the welcome and both streams say it to a pass, `machines.get`
answers one, and the settings' `set` refuses a pass for machine.toml.

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its contract.
- Its settings: `~/.config/banda/machine.toml`.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0081](../../docs/adr/0081-banda-runs-on-several-machines-and-banda-cloud-only-connects-them.md): Banda runs on several machines, and Banda Cloud only connects them
- [ADR 0086](../../docs/adr/0086-the-engine-is-the-machine-s-and-outlives-the-window.md): The engine is the machine's, and outlives the window
- [ADR 0095](../../docs/adr/0095-a-machine-names-itself-a-name-and-an-icon-and-no-colour.md): A machine names itself: a name and an icon, and no colour
- [ADR 0097](../../docs/adr/0097-a-machine-stays-awake-while-its-agents-work-and-says-its-battery.md): A machine stays awake while its Agents work, and says its battery
- [ADR 0119](../../docs/adr/0119-each-machine-updates-its-own-banda-in-one-updates-module.md): Each machine updates its own Banda, in one `updates` module
- [ADR 0175](../../docs/adr/0175-a-terminal-outlives-the-engine-in-a-holder-that-decides-nothing.md): A terminal outlives the engine, in a holder that decides nothing

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
