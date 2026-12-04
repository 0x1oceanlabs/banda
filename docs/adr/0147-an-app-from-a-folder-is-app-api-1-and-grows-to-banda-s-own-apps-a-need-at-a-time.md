---
status: accepted
date: 2026-12-03
---

# An App from a folder is App API 1, and it grows to Banda's own Apps a need at a time

_It accepts [ADR 0126](0126-an-app-an-agent-writes-is-a-folder-and-a-worker-runs-it.md)
as built, and says how an App from a folder reaches what
[ADR 0062](0062-banda-is-a-kernel-a-platform-and-apps-built-on-one-sdk.md),
[ADR 0082](0082-parts-talk-in-four-kinds-of-message-and-every-hop-checks-access.md) and
[ADR 0085](0085-apps-are-disposable-and-their-data-is-durable.md) gave
every App. It serves principle 3 of [what we build](../what-we-build.md),
everything is an App._

Roma, on 2026-12-03, after a real Agent wrote a deals App from the skill
alone: what Apps will be asked for is not known yet, so the ground is
made ready, for building on without breaking what was written.

Roma accepted it on 2026-12-04, with variant A in decisions 3 and 4.

## Where it stands

There are two ways an App is made, and they share a manifest and little
else.

| | Banda's own App (`apps/`) | An App from a folder (ADR 0126) |
| --- | --- | --- |
| Its logic | Rust, built into `banda` | a worker, added while the engine runs |
| Its data | tables in a Project's store, or the machine's (`Scope`) | tables in a Project's store |
| Its writes | a closure over SQLite | data the engine writes |
| Its facts | heard by others that declare it (`[needs.listens]`) | emitted, by any name, heard by none |
| Effects, streams | the outbox, `stream` | none |
| Files, programs, the network | as any Rust does | none: `[needs]` is refused |
| In the window | Panes of React, actions with keys, bar widgets, sources, slots, previewers | one Pane, `apps.view`, that draws a Tree |
| Read by an Agent | its tools | its tools, and its screen as text (ADR 0139) |

What Banda's own seven use, counted in `apps/*/window.json` and their
engine parts on 2026-12-03: every one with an engine part spawns
programs and reads files; six open streams; five queue effects; four
hear another App's facts; together they declare 96 actions, 9 Pane
kinds and 2 bar widgets. `clock`, the smallest, has no engine part at
all: it is one bar widget, and an App from a folder has no way to be
that.

What is ready already, and stays:

- `app.toml` carries `api = 1`, and `[needs]` is read and refused by
  name until a need is built.
- An unknown key in `app.toml` or `methods.json` is refused, and so is
  an unknown node or property of a Tree. So an App that asks for more
  than a Banda has is told so, and nothing is half understood.
- The engine does the writing, under the App's authorizer, so a wall, a
  worker in another language or on another machine changes no App.
- What an App kept reads without it (`apps.export`).

## Decisions

1. **ADR 0126 is accepted as built, and what it wrote is App API 1.**
   That is: `app.toml`'s keys, `methods.json`, the steps in
   `migrations/`, the lines between the engine and a worker, and the
   Tree's catalogue.
   - Within `api = 1` Banda only adds: a key, a need, a kind of method,
     a node, a property. It takes none away and changes no meaning.
   - A break is `api = 2`, and a Banda that runs 2 runs 1 beside it.
   - **A check holds it.** The folders of the module's tests
     (`platform/apps/engine/tests/folders/`) are API 1's goldens: they
     install and answer as they are. A change to one of them that makes
     a test pass is a break, and the PR says so.

2. **There is one App API, and Banda's own Apps are ahead of it, not
   beside it.** What they take that an App from a folder cannot is the
   list of what the API lacks, in the table above. Each line is built
   when an App asks for it, in the shape ADRs 0062 and 0082 gave it,
   never as a second road for folders.
   - None of Banda's own Apps is rewritten as a worker for its own
     sake. One moves when the API can carry it and the move pays: it
     updates without a new Banda, or a Person changes it.
   - A line is built with the App that asked for it as its first user
     and its test.

3. **A need is declared, never taken, and the Person's own Agents' Apps
   are granted it unasked.** The first of `files`, `net` and `run` an
   App from a folder gets goes in `[needs]`, by ADR 0062's table, and
   the worker gets nothing its manifest does not name.
   - _Variant A (picked):_ as Banda's own Apps are (ADR 0062, decision
     5), an App a Person's Agent wrote in the Person's Project is
     granted what it declares, with no question; the install says what
     it declared, in the Task and in `banda app list`. An App from
     someone else waits for the fence (ADR 0123).
   - _Variant B:_ the Person is asked for each need at the install. It
     puts a question in a road that has none today (ADR 0126, decision
     5), for code that already runs as the Person's user.

4. **A fact an App emits is declared in `methods.json`, with its
   major.** Today a worker emits any kind, version 1 unless it says
   another, and the log keeps it for good.
   - _Variant A (picked):_ `methods.json` lists the App's facts, each
     with `about` and what its payload holds, as its methods are
     listed. An emit of a kind not listed is refused as the command
     ends, and nothing of it is written. A fact is the App's own until
     it says `"published": true`, and only a published one may be
     heard by another App (ADR 0082, decision 5). Nothing is built for
     hearing yet.
   - _Variant B:_ leave it free until an App wants to hear another. The
     logs of every Project then hold kinds no manifest names, and the
     day one is heard its shape is whatever its author last wrote.

5. **An App's data is a Project's, and the manifest has the place for
   the machine's.** `scope` in `app.toml` is `"project"` when unsaid.
   `"machine"` is the kernel's `Scope::Machine`: tables once on this
   machine, methods that name no Project, as the workspaces are. It is
   refused by name, as a need is, until an App asks for it.
   - Data that follows a Person to every machine, and data several
     People share, are not this: they wait for story 3 and are not
     given a name here.
   - An App is one scope or the other. One that needs both is two
     Apps, or waits for a grant across Projects.

6. **In the window, an App from a folder gets Banda's places as data,
   never as code.** Its Pane draws a Tree. What `clock` shows is the
   next kind of place: a widget on the bar, answered by a view as a
   Pane's screen is. An action with a key (ADR 0071) and a row in the
   sidebar come the same way: declared in the manifest, answered by
   the App's methods, drawn by the window.
   - No App from a folder ships React, CSS or a script for the window.
     That is what keeps one look (ADR 0113), every client, and an Agent
     that reads the screen (ADR 0139).
   - A view the catalogue cannot draw is asked for as a node, in an
     issue, with the App that needs it.

## Not decided here

- The order of the lines in the table. The first App that asks sets it.
- Effects and streams for a worker: their lines on the wire.
- An App that follows the Person to another machine, and a catalogue to
  install from.
- Whether Banda's own Apps ever leave `banda`'s build.

## Plan

1. This page, and ADR 0126's row in the index says accepted.
2. The golden check of decision 1: a test that names the folders, and a
   line in the module's page.
3. Decision 4's facts in `methods.json`: read, checked by `banda app
   check`, held at the emit; the skill's `apps` topic and the tests'
   folders say them. This is the one change to API 1 made before it is
   frozen: an App installed today is installed again with its facts
   listed.
4. Decision 5's `scope`, read and refused.
5. The rest is built by what asks: [#2070](https://github.com/0x1oceanlabs/banda/issues/2070),
   [#2071](https://github.com/0x1oceanlabs/banda/issues/2071), then the
   first need.

## Consequences

- An Agent's App written today runs on every later Banda of API 1.
- What an App may not do yet is one table, in one place, and each line
  has a shape waiting for it.
- Step 3 breaks the Apps installed now, once: there are few, each on
  its author's machine, and installing again is one command.
- Banda's own Apps stay two steps ahead of the API they are the reason
  for. The gap is the table, and it only falls.
