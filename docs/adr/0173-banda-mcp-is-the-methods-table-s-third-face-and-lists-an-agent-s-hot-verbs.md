---
status: accepted
date: 2026-12-07
---

# `banda mcp` is the methods table's third face, and lists an Agent's hot verbs

_It serves [what we build](../what-we-build.md), principle 2 (text is the
common language: what the window does with a button, the CLI and an Agent
do with the same call). It builds on ADR 0171, adds to ADR 0019, decisions
1 and 3, and to ADR 0165, decision 4, and names one more key of ADR 0083's
that only the Person changes._

Roma, on 2026-12-07, asked for a review of `banda mcp` as an Agent uses
it, beside the CLI's, and chose among what it proposed. The plan and its
steps are in #2418.

## What is wrong today

Measured on Stable 0.2169.0, under a Task's pass:

- **Calls are answered one at a time.** Eight `tasks` sent at once end at
  94, 206, … 738 ms, and a `ping` waits behind a slow call. A
  `browser_wait_for` holds every call of its session, its sub-agents' too,
  for up to 60 s.
- **No tool says that it only reads.** None of the 56 carries a hint.
  Claude Code and Codex run read-only tools together, and Codex asks its
  Person for the rest in one of its modes.
- **Definitions and answers cost many tokens.** 44.8 KB of definitions;
  20 of the tools, 11.5 KB, are accounts and sign-in, keys and settings,
  which `banda` has as commands. `keys_list` answers 37 KB, `read` up to
  25 KB, the skill's core 22.7 KB.
- **A new method reaches MCP by its author's memory.** In five weeks the
  `tool` mark changed in 37 commits and the methods' lines in 150. No
  check asks whether a method is an Agent's.
- **An Agent may write the Person's words.** `agents.toml`'s
  `instructions`, which every Agent of every Project reads as its
  Person's, is not among the keys only the Person changes (#2413).

The pipe is some 330 lines, a tool is one mark in its module's
`methods!`, most tools answer in under a millisecond, and a refusal says
what was wrong and that nothing was done: that stays.

## Decisions

1. **MCP is the table's third face.** After `banda call` and the named
   commands (ADR 0171, decision 1), `banda mcp` draws all it says of a
   tool from its method's line: its name, its words, its schema and its
   hints. Nothing about one tool is written in `banda mcp`.

2. **A tool's hints come from the table.** A method that reads is
   `readOnlyHint`; a command, which keeps a receipt, is `idempotentHint`
   (ADR 0082, decision 4). The table gets no new word for them. A hint is
   what a client may plan by, never a right: the kernel decides what a
   pass may do, as before.

3. **Calls are answered as they come.** `banda mcp` runs each `tools/call`
   by itself, and answers `initialize`, `ping` and `tools/list` at once.
   `notifications/cancelled` lets a call go: its Agent waits no more, and
   what the engine began is not undone.

4. **MCP lists an Agent's hot verbs, and the CLI has the rest** (Roma's
   call: not all 56 kept, nor sets by a flag). A tool is what needs a
   picture, a wait or the Person in the turn, or what an Agent does many
   times a Task. What an Agent does seldom and `banda` has as a command
   (accounts and sign-in, keys, settings) leaves MCP, once every tool has
   its named command (ADR 0171, decision 3) and `banda` is on an Agent's
   PATH on every system (#485). A call by a name that left says which
   command does it now.

5. **A tool's answer has a budget.** By default it is short, and its
   parameters narrow or page it: a list has a limit, a long text a part.
   The size of the definitions is measured by a test, and its most only
   falls.

6. **A tool's words are written for the Agent.** They name no ADR and no
   method of the code: an Agent in another Project can read neither. A
   test holds it.

7. **Every method that acts says whether it is an Agent's verb** (Roma's
   call). It is a tool, or a line of one list with why it is not: the
   Person's alone, the window's own, or reached by `banda call`. A test
   holds it, so a new method passes with neither. The list is of
   decisions, not of exceptions: a new line is one, written with its
   reason. A mark in `methods!` by which the kernel itself refuses an
   Agent, in place of the checks each handler writes by hand, is the next
   step, and its own ADR.

8. **The Person's words are the Person's to write.** `agents.toml`'s
   `instructions` (ADR 0165, decision 4) joins what only the Person
   changes (ADR 0083): one Agent misled by a page or a file would
   otherwise speak to every later Agent in its Person's voice.

## What it costs

- A session that called `keys_bind`, `settings_set` or `login_account` as
  a tool runs `banda keys bind`, `banda settings set` or `banda account
  login` in its shell, where its Harness asks as for any command.
- `banda mcp` holds more than one call at a time: its connection to the
  engine matches answers by their IDs.
- An Agent that kept its Person's words for them gives the line instead.

## Not decided here

What `panes`, `open_pane` and `act` answer when the Person's window is on
another machine (ADR 0101, decision 6); names in place of UUIDs and time
not in milliseconds, which are the window's contract too; `outputSchema`
and `structuredContent`. Each is its own call (#2418).
