# Settings

`platform/settings`, a part of the platform. Banda's settings files, each
described once (ADR 0016, decision 4): a file's keys are Rust structs with
a doc comment on each, and they derive the file's parser and its JSON
Schema. The settings Pane draws its rows from the schema, the skill shows
it, and an editor completes and checks the file with it. The crate knows
no App: the engine hands it each part's files and window part, from its
one list of Apps (ADR 0062), as `Settings`.

## Where things are

- **`src/lib.rs`**, `Settings`: every file the engine reads (`files`), the
  look resolved over them (`look`, `look_with`), and the schemas written
  for editors.
- **`src/get.rs`**, what a file says now, key by key and where each value
  comes from (ADR 0149, decision 5): `banda settings get` and an Agent's
  `settings_get`. It resolves the one file it prints.
- **`src/write.rs`**, the one writer of the files (ADR 0016, decision 5):
  it changes one key and leaves every other line, comment and blank as it
  was, and writes nothing the file's own check would refuse.
- **`src/person.rs`**, what only the Person changes (ADR 0083). Each file
  says which of its keys (`SettingsFile::only_the_person`), and the writer
  refuses an Agent with the file's reason.
- **`src/accounts.rs`**, the settings text that Accounts keep. Their policy
  is `banda_harnesses::accounts`'s.

A file is a `SettingsFile` of `banda_look`: its name, its schema, whose
copy it is (`x-class`: the device's, the machine's or every device's, ADR
0101) and, for a file read as a whole, its resolver (`OneFile`). A key a
Person changes is marked `x-person` and is a row in Settings; the rest of
the file is found by the search and counted in the section's foot (ADR
0149).

The calls that read and write the settings, `settings_get`, `settings_set`,
`settings_reset`, `settings_rename`, `settings_read` and
`settings_changed`, are the `keys` module's for now
([`platform/keys`](../keys/README.md)); they call this crate.

## Checks

- `src/lib.rs`'s tests: the schemas in the contract are the Rust ones,
  every key has its doc comment and its class, every key has a value and
  where it comes from, and the look carries each part's file.
- `client/web/src/settings/sections.test.ts`: every key of every schema is
  in some section's rows, the rest or what it finds, a key is drawn in one
  section, and every key a section names is a real key.
- `sdk/contract/src/look.test.ts`: the TypeScript defaults of the files
  the window reads before the look comes are the Rust ones.
- The keys module's tests: what only the Person changes is refused for an
  Agent, file by file.

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0016](../../docs/adr/0016-settings-is-a-window-that-edits-the-files.md): Settings is a Pane that edits the files
- [ADR 0083](../../docs/adr/0083-banda-keeps-its-own-state-out-of-an-agents-reach-and-only-the-persons-gesture-acts-as-the-person.md): Banda keeps its own state out of an Agent's reach, and only the Person's gesture acts as the Person
- [ADR 0101](../../docs/adr/0101-machines-are-peers-and-there-is-no-home-host.md): Machines are peers, and there is no home host
- [ADR 0149](../../docs/adr/0149-settings-show-what-a-person-changes-and-the-files-keep-the-rest.md): Settings show what a Person changes, and the files keep the rest

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
