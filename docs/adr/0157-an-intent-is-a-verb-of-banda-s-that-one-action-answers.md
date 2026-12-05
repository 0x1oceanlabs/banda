---
status: accepted
date: 2026-12-05
---

# An intent is a verb of Banda's that one action answers

_It serves [what we build](../what-we-build.md), principles 2 and 3: text
is the common language, and everything is an App. It carries out rule 4 of
[the window](../window.md) (the Window names no App), ADR 0062, decision
6, and ADR 0082, decision 7, for the acts the page asks of an App today.
It is B8 and B8c of ADR 0087, cut to what #1748 needs._

Roma, on 2026-12-05 (translated): "let's go by your recommendations",
of the four choices this ADR left to them: the engine knows the intents
(decision 4), the verb comes first in a name (decision 2), the Window's
`file.open` and `file.peek` go, and an App says what goes with a Project
(decision 7).

## Where it stands

What an intent is was decided twice and built never: a verb with a major
version and typed args, `verb@major`, asked for without naming who
handles it, with one handler for each in v1 and a second refused at
install (ADR 0062, decision 6; ADR 0082, decision 7).

The page still asks an App by name in ten places, each a line of
`APP_STRINGS` in `client/web/src/architecture.test.ts` (#1748):

- `task.new`, five times: the drawer, looking into a Problem (twice), the
  Banda menu's "New Task here" and its key.
- `terminal.run`: Settings' Machines, to sign in over ssh.
- `files.open`, `files.peek` and the read `files.stat`: the Window's own
  `file.open` and `file.peek`, which pass a path on to Files.
- `agents.tasks`: the Tasks a Project's removal counts.

What is there to build on:

- Every one of the eight acts is an **action** already: `task.new`,
  `terminal.run`, `files.open`, `files.peek`. An App declares its actions
  in its window part, the tests copy them into its `window.json`, and the
  engine reads them there.
- The engine checks an act before the window runs it (`keys.act`, since
  WS1): the action's id, its args against the schema the action declares,
  and what only the Person may run. `banda act` and an Agent's `act` tool
  go through it.
- The router weighs an action by its App: which machine runs it, and
  "Not on arc yet" where that machine lacks the App.

So nothing new has to carry an intent. It needs a name the Window may
say, and a way for an action to say it answers.

## Decisions

1. **An intent is a verb of Banda's, and an action answers it.**
   - Banda keeps one table of its verbs: each a name, `verb.noun@major`,
     the args it takes as a JSON Schema (as an action's, ADR 0071,
     decision 2), and a line of what it asks for. The table is in
     `@banda/ui`, which the Window and every App's window part read, and
     the Window's `window.json` carries it to the engine.
   - An action says the one verb it answers: `Action.answers`. It is a
     field as `usual` is, written into `window.json` with the rest.
   - Who asks says the verb where it would say an action's id:
     `run("new.task@1", args)`. The registry finds the action that
     answers and runs it as it runs any action. No second road: the same
     router, the same refusals, the same toast.
   - This is the first thing an intent binds to. ADR 0082 lets a verb
     bind late to any of the four kinds of message; a verb a method of
     an engine part answers comes when one is needed.

2. **The verbs are Banda's words, not an App's.** Three to start:

   | Verb | Args | Answered today by |
   |---|---|---|
   | `new.task@1` | `project`, `ask`, `harness`, `place` | `task.new` |
   | `run.command@1` | `line`, `project`, `copy` | `terminal.run` |
   | `show.file@1` | `file`, `project`, `line`, `peek` | `files.open` |

   - The names are a verb, then what it is done to, as ADR 0082 wrote
     `show.file@1` and `run.command@1`. Its `thread.new@1` is
     `new.task@1` here: a Thread is a Task since ADR 0138, and the verb
     comes first in every name. This amends the names in ADR 0082,
     decision 7, and nothing else of it.
   - `show.file@1` with `peek` shows the file in Quick Look, over the
     desk. One verb, since it is one outcome in two places; Files'
     `files.open` takes `peek` and its `files.peek` keeps its own key in
     a Files Pane.
   - A new verb is a line of the table, in the PR of the first action
     that answers it. No verb waits in the table with no answer.

3. **The major is in the name, and the answer takes the verb's args.**
   - An action that answers a verb declares the verb's args as its own,
     or none. None means what `terminal.run` means by it today: only a
     part of the window hands it args, and no line of `keys.toml`, no
     `banda act` and no Agent can (ADR 0071, decision 3). A test holds
     both cases.
   - A change that breaks who asks is a new major, `show.file@2`, a new
     line of the table. An action answers one of them. There is no
     negotiation in v1.

4. **The engine knows the intents, and checks one as it checks the
   action that answers it.**
   - `keys.act` takes a verb where it takes an action's id: `banda act
     new.task@1 '{"ask": "…"}'`, and an Agent's `act` tool the same. The
     engine finds the answering action in the manifests and goes on as
     for that action: its args, its `runsAsPerson`, its scope.
   - So an intent never raises rights (ADR 0082, decision 7). An Agent
     that asks `new.task@1` with `ask` is refused as `task.new` with
     `ask` is; `run.command@1` takes no line from an Agent, as
     `terminal.run` does not. An Agent opens a terminal with a line typed
     by the road it has (ADR 0151).
   - `banda modules` lists the verbs and who answers each.
   - `keys.toml` still binds a key to an action by its id. A key bound to
     a verb is not here.

5. **No answer, two answers, an answer that is off.**
   - **None.** `run` refuses with words, as it does an unknown action:
     "Nothing here answers show.file@1". The engine refuses the same.
     The page can ask the registry first whether a verb is answered, and
     draws no button for one that is not, as the Banda menu shows no
     "New Task here" then.
   - **Two.** Refused. Among Banda's own Apps a test refuses it, in the
     page's registry and in the engine's reading of the manifests. For an
     App from a folder it is refused at install, once such an App
     declares actions (ADR 0147, decision 6): the check comes with that
     step. The Person's defaults and a picker come when a second answer
     is wanted (ADR 0082, decision 7).
   - **Off.** An App whose engine part a machine lacks answers still: the
     router says "Not on arc yet: New Task", as for the action today.
     Nothing falls through to another App.

6. **A check holds the border.** In the page's own code a string of the
   shape `word.word@N` must be a verb of the table, and
   `architecture.test.ts` refuses any other. A verb starts with no word
   an App declares, so `APP_STRINGS` reads it as no App's name, with no
   case allowed for it.

7. **Not every line is an intent.** Each of the ten, and what takes it:

   | Line of `APP_STRINGS` | What takes it |
   |---|---|
   | `window/parts.ts: task.new` (the drawer) | `new.task@1` |
   | `window/parts.ts: task.new` (a Problem) | `new.task@1` |
   | `settings/ProblemsSettings.tsx: task.new` | `new.task@1` |
   | `window/menu.ts: task.new` | `new.task@1` |
   | `menu/BandaMenu.tsx: task.new` | no intent of its own: the key of the action that answers `new.task@1`, which the registry names |
   | `settings/MachinesSettings.tsx: terminal.run` | `run.command@1` |
   | `window/actions.ts: files.open` | `show.file@1` |
   | `window/actions.ts: files.peek` | `show.file@1` with `peek` |
   | `window/actions.ts: files.stat` | no intent: a read. The check that the file is there moves into Files, with its answer (#1441) |
   | `settings/RemoveProject.tsx: agents.tasks` | no intent: a declaration. An App says what of its own goes with a Project |

   - **The Window's `file.open` and `file.peek` go.** They only pass a
     path on to Files, which is what a verb is for. A Task's reply and a
     terminal's link ask `show.file@1` themselves. Their old ids stay
     names of the verb in `keys.toml` and `banda act`, as `thread.new`
     stayed a name of `task.new`.
   - **`files.stat`.** `file.attach` and `file.save-copy` ask it too,
     through the same check. Saving a copy needs none: the machine that
     gives the bytes says a file has gone. Adding a file to a message
     keeps the check until #1441 moves it, so this line may be the one
     that stays in #1748, with that reason.
   - **A Project's removal.** The dialog says how many Tasks go. An App's
     window part declares it: `Module.goesWith`, which answers words for
     a Project ("12 Tasks") from its own engine part, as `Module.settings`
     declares a section. The dialog joins what the Apps say. The line
     leaves `APP_METHODS` too.

## Not decided here

- **A verb a method answers**, for an App with no window part and for one
  engine part asking another's (ADR 0082's `calls`).
- **`show(verb, args)` that answers a Pane**, and `show.requested@1`
  (ADR 0127, decision 6): the Tiling's own matter.
- **`ItemAction.does`** (#862), the stand-in by which the Window finds a
  Task's rename or its Later. It can take `answers` after this; the
  menu's recents count by it, so it is a step of its own.
- **Where one App runs another's action by its id**, as the terminal's
  `browser.open`: the same road, App by App, after the page's ten.
- **The Person's defaults, a picker and namespaces**: with a second
  answer.

## Plan

Each step is one PR, and each takes its lines out of `APP_STRINGS` as it
lands.

1. The table, `Action.answers`, the registry's lookup, `run` by a verb,
   and the check of decision 6. `task.new` answers `new.task@1`; its five
   lines go.
2. The engine: `answers` and the table in `window.json`, `keys.act` by a
   verb, `banda modules`. No line goes; `banda act new.task@1` works.
3. `run.command@1`: one line.
4. `show.file@1`: Files checks its own file and takes `peek`; the
   Window's `file.open` and `file.peek` go; two or three lines.
5. `Module.goesWith`: the last line of `APP_STRINGS`, and one of
   `APP_METHODS`.

## Consequences

- The Window asks for an outcome and learns which App gave it from the
  registry alone. `APP_STRINGS` is empty, or holds one line with #1441's
  name on it.
- An Agent and `banda act` ask the same verbs as the page, and may do
  with one no more than with the action behind it.
- An App that takes over an outcome, as another editor for files, adds
  `answers` to one action. Nothing in the Window changes.
- A verb is a promise: its name and args are kept for as long as someone
  asks it. Three is few on purpose.
