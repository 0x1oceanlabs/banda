---
status: accepted
date: 2026-12-07
---

# The CLI is drawn from the methods table, and speaks with one voice

_It serves [what we build](../what-we-build.md), principle 2 (text is the
common language: what the window does with a button, the CLI and an Agent
do with the same call). It widens ADR 0108, decision 3, to all of `banda`,
and adds to ADR 0002, decision 8, and ADR 0014._

Roma, on 2026-12-07, asked for a review of the CLI as an Agent uses it,
and accepted what it proposed: the CLI is to grow with the code by itself,
and to be one deep module. The plan and its steps are in #2412.

## What is wrong today

Measured on Stable 0.2169.0, under an Agent's pass:

- **A method's parameters cannot be learned.** `banda modules` prints 145
  KB and says of a method only what it is about. A schema exists for the
  55 methods marked `tool`, of 269, and only `banda mcp` shows it.
- **A mistyped parameter passes.** `banda call agents.tasks
  '{"scpe":"person"}'` exits 0 and answers for the default scope.
- **Three shapes of output.** `{"ok": …}` from `call`, bare JSON lines
  from `account list`, tabs from `keys` and `machine`. A refusal goes to
  stdout, but to stderr for `account`, `secret` and `harness`: ADR 0108
  left the rest "as its own change". Printing is in 13 files.
- **Exit codes say little.** 1 for every refusal; 2 for a wrong argument
  and for an engine that does not answer.
- **Named commands type the contract again.** `thread`, `tasks`, `ask`,
  `tell`, `wait` and `project add` build a method's parameters by hand,
  field by field. A tool reaches `banda mcp` by its mark; it reaches the
  CLI by name only when someone writes the command.

A command takes 6 to 10 ms whole, and odd input is answered in plain
words: that stays.

## Decisions

1. **One table.** The `methods!` table is the only source of what Banda
   can be asked. `banda call`, the MCP tools, `banda methods` and the
   named commands are drawn from it: a new method reaches each with no
   line written for the CLI.

2. **The table says what a method takes.** It keeps a schema of every
   method's parameters, as it does for a tool's today. `banda methods`
   lists the methods, a line each; `banda methods <name>` prints what one
   is about, its schema and an example. A method with no schema does not
   compile.
   _As step 3b was built:_ the schema is of the type the method reads,
   by `schemars`, so it says the fields and their kinds, not every rule
   a handler holds; an App from a folder has one for its tools alone.

3. **A named command is a tool's.** `banda <tool>` is made from the tool's
   line of the table, its flags from the schema. No command builds a
   method's parameters by hand; a check holds it, and its list only falls.
   What starts, stops and reaches the engine stays written by hand:
   `serve`, `start`, `stop`, `status`, `pair`, `mcp`; so does what runs
   with no engine: `settings`, `keys`, `look`, `skill`, `modules`.
   _As step 5 was built:_ the hand-written `tasks`, `ask`, `tell`, `wait`
   and `thread` went; `ask` is `send`. The other commands that name a
   method by hand, as `account`, `devices`, `update` and `project add`,
   which makes a path whole first, stay as they were, counted by file in
   a list that only falls. A tool's command answers bare, with no
   `{"ok": …}`. A Person names its Project with `--project`: their
   terminal's is not taken, as a machine's tool takes none.

4. **A caller a hand wrote asks strictly.** `banda call`, a named command
   and `banda mcp` say so with their call, and the engine then refuses a
   parameter the method does not take, naming it and the ones it takes.
   The window does not say so, and is read as before: an older engine
   still takes a newer window's call (ADR 0002, decision 8).
   _As step 1 was built:_ they say it once, as `strict` in their
   session's hello, and the refusal names the parameter; the ones the
   method takes are said once the table keeps its schema (decision 2).

5. **Every command is a filter** (ADR 0108, decision 3, for all of
   `banda`). stdout holds only the result; a refusal goes to stderr, as
   `{"error": {"code", "message"}}`. A list is one JSON object a line. A
   command prints JSON, or has `--json`. `banda call` keeps `{"ok": …}`:
   it is the raw door, and prints the engine's answer as it came. One
   module of the CLI prints a result and a refusal; nothing else does.

   _As step 2 was built:_ `banda start`, `status`, `stop` and `devices`
   keep their refusal on stdout, with exit 1, and 2 for no engine. Another
   machine's window, and its `banda pair`, run them over ssh and read the
   line and the code, and may be of an older build: they are a wire
   between machines, and change only with what reads them. So does the
   `{"ok": …}` of `devices add` and `devices list`. 69 is for an engine
   that does not run or answer here; one that could not be started, and
   another machine out of reach, stay 2.

6. **The exit code says why.**

   | Code | When |
   | --- | --- |
   | 0 | done |
   | 1 | refused, by a code not named below |
   | 2 | the command line is wrong, or this program could not do its part |
   | 3, 75 | as they are (ADR 0086; ADR 0124, decision 9) |
   | 4 | `not_found` |
   | 5 | `forbidden` |
   | 6 | `conflict` |
   | 7 | `may_have_run`: look before asking again |
   | 69 | no engine answers (sysexits' `EX_UNAVAILABLE`) |

   A caller reads the exit code or the refusal's `code`, never its words.

7. **A refusal names the next step.** An unknown method says the nearest
   names and `banda methods`; parameters that do not fit say `banda
   methods <name>`.
   _As step 4 was built:_ the kernel's strict read says the fields the
   method takes with `banda methods <name>`, so only a caller that asked
   strictly hears it; the nearest names are `banda call`'s, which has
   the tables, added to the kernel's words that a name is no method.
   It knows those words by `methods::is_none`, the kernel's own, as a
   refusal has no code for it: the one place a caller reads the words.

## What it costs

- A script that read a refusal on stdout reads it on stderr; one that
  took exit 2 for a dead engine takes 69. Banda's own scripts change in
  the same PR.
- `JsonSchema` on the parameters of the methods that are no tool, some
  210 types.

## Not decided here

`--dry-run`; one writer of the settings files, which the CLI writes
itself where no pass is; `banda export` under an Agent's pass. Each is
its own call (#2412).
