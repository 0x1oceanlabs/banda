# Settings

`platform/settings`, a module of the platform. Banda's settings files, each
described once (ADR 0016, decision 4): a file's keys are Rust structs with
a doc comment on each, and they derive the file's parser and its JSON
Schema. The settings Pane draws its rows from the schema, the skill shows
it, and an editor completes and checks the file with it. The crate knows
no App: the engine hands it each part's files and window part, from its
one list of Apps (ADR 0062), as `Settings`.

## Where things are

- **`engine/`**, its part in the engine, the crate `banda-settings`. Its
  `methods!` table, in `engine/src/module.rs`, is its contract.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).
- **`engine/src/lib.rs`**, `Settings`: every file the engine reads (`files`), the
  look resolved over them (`look`, `look_with`), and the schemas written
  for editors.
- **`engine/src/get.rs`**, what a file says now, key by key and where each value
  comes from (ADR 0149, decision 5): `banda settings get` and an Agent's
  `settings_get`. It resolves the one file it prints.
- **`engine/src/write.rs`**, the one writer of the files (ADR 0016, decision 5):
  it changes one key and leaves every other line, comment and blank as it
  was, and writes nothing the file's own check would refuse.
- **`engine/src/person.rs`**, what only the Person changes (ADR 0083). Each file
  says which of its keys (`SettingsFile::only_the_person`), and the writer
  refuses an Agent with the file's reason.
- **`engine/src/accounts.rs`**, the writer's door for Accounts: it reads
  `harnesses.toml` or `agents.toml` and sets or resets a key of it, and
  names no key of an Account. Which keys an entry holds, and their policy,
  is `banda_harnesses::accounts`'s (ADR 0186, decision 3).

A file is a `SettingsFile` of `banda_look`: its name, its schema, whose
copy it is (`x-class`: the device's, the machine's or every device's, ADR
0101) and, for a file read as a whole, its resolver (`OneFile`). A key a
Person changes is marked `x-person` and is a row in Settings; the rest of
the file is found by the search and counted in the section's foot (ADR
0149).

## Its methods

`settings.set`, `settings.reset` and `settings.rename` change a key through
the one writer, for the settings Pane, `banda settings` and an Agent, whose
files are read-only behind the fence; what only the Person changes is
refused an Agent with the file's reason (ADR 0083), and a change the Person
makes is told to what follows it, as the mode for a Harness's new Threads.
Who changes a key is said by its class (ADR 0101, decision 3), for a
Person and an Agent alike (`may_change_class`, #4198). The machine's
own keys ask `Administer`: an owner or an admin, and their Agent where
they trust its Project. The owner's own, their copy (`shared`) and the
machine's window's (`device`), are the owner's alone, as the kernel's
`Call::as_owner` says: an admin is refused them as a member is, and so
is an Agent in a Task another Person wrote to. A viewer changes
nothing. The machine's own window's keys are changed from that window
or a program on the machine, never from another device at its door, as
a tab shows the machine's look (ADR 0146, decision 4). The keys
module's `bind`, `free`, `reset` and `set_mod` ask the same of
keys.toml's `binds` and `mod`. `settings.read`'s `refused` is said of
the machine's part, which is what it reads.
`settings.may` says it of a file before a change: for each class, the
words its change is refused with for the caller, from the same rule
(`may_change_key`), so a window offers no change it would refuse; an
engine from before it answers it not, and a window then offers the
change and shows the refusal. A key only the Person changes (ADR 0083)
is refused an Agent by `set` in its own words, which `may` does not say.
The three are commands (#3093): sent again with their ID after a broken
connection, they are answered as they were and write nothing again, and
each keeps a fact in the machine's own log (`set`, `reset`, `renamed`)
with the file, the key and who, never the value, as a setting may hold an
address or a key. A client of a build from before sends them as calls and
is refused in the Person's words: update Banda on this device. An engine
stopped between the write and its fact leaves the file changed with no
receipt, so a resend runs again: a set or a reset to the same end, a
rename refused, as its key is gone.
`settings.get` says what a file says now, key by key and from where, as
`banda settings get` does (ADR 0149). `settings.read` and `settings.changed`
read a machine's own part of each file, and say as it changes, for a
window of another device (`engine/src/read.rs`, ADR 0106); `settings.read`
says too why the caller may not change the file, in the words a change of
it is refused with, so a window offers no change it would refuse (ADR
0179). An Agent has
them as `settings_set`, `settings_get` and the rest, seldom (ADR 0173).

They were the keys module's, `keys.settings_set` for `settings.set`, and
answer by those names too (`was-methods` in `app.toml`), so a window or a
CLI of another build still finds them. What asks another build than its
own still asks by them: the window and `banda settings`. The commands by
the tools' names (`banda settings_set`) ask by the new ones, as every
command of a tool does.

## Checks

- `src/lib.rs`'s tests: the schemas in the contract are the Rust ones,
  every key has its doc comment and its class, every key has a value and
  where it comes from, and the look carries each part's file.
- `client/web/src/settings/sections.test.ts`: every key of every schema is
  in some section's rows, the rest or what it finds, a key is drawn in one
  section, and every key a section names is a real key.
- `sdk/contract/src/look.test.ts`: the TypeScript defaults of the files
  the window reads before the look comes are the Rust ones.
- `engine/src/module.rs`'s and `engine/tests/methods.rs`'s tests: what
  only the Person changes is refused for an Agent, file by file, the
  Person's changes are told, and a machine's part is read and followed,
  by the old names too.

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0016](../../docs/adr/0016-settings-is-a-window-that-edits-the-files.md): Settings is a Pane that edits the files
- [ADR 0083](../../docs/adr/0083-banda-keeps-its-own-state-out-of-an-agents-reach-and-only-the-persons-gesture-acts-as-the-person.md): Banda keeps its own state out of an Agent's reach, and only the Person's gesture acts as the Person
- [ADR 0101](../../docs/adr/0101-machines-are-peers-and-there-is-no-home-host.md): Machines are peers, and there is no home host
- [ADR 0106](../../docs/adr/0106-another-machine-s-panes-run-on-its-engine-and-this-device-only-draws-them.md): Another machine's Panes run on its engine, and this device only draws them
- [ADR 0149](../../docs/adr/0149-settings-show-what-a-person-changes-and-the-files-keep-the-rest.md): Settings show what a Person changes, and the files keep the rest

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
