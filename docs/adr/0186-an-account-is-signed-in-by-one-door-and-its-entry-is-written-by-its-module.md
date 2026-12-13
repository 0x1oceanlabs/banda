---
status: accepted
date: 2026-12-12
---

# An Account is signed in by one door, and its entry's keys are its module's

_It serves [what we build](../what-we-build.md), "One thing, one place,
one owner" of [the working rules](../../AGENTS.md), and builds on ADR 0167
(one module answers for Accounts). It amends ADR 0108, decision 5 (the
ways to sign in), as below._

Roma asked on 2026-12-11 whether all that manages the Harnesses' Accounts
is one deep module. The harnesses module answers for them, and the window
shows what it says. Five edges were not the module's. Two were fixed
without a decision, in #2999: Omarchy's adoption ran in the engine's start,
and the window made a gateway's ID itself. These are the other three.
Roma took the three answers below on 2026-12-12, as proposed.

## Decisions

1. **One door to sign in with a Harness's own program** (_decided_). A
   Task's sign-in opens a terminal Pane, the Person signs in there, and
   the window then calls `harnesses.sign_in`. Settings asks the engine to
   run the same program in its own terminal (`login_account`, then
   `login_status`, `login_input`, `login_cancel` and `login_finish`). The
   two run one program by two roads, and each knows when it ended in its
   own way.
   - A sign-in by the Harness's program runs in the engine, by
     `login_account` and the calls after it, wherever it is asked: a Task,
     Settings, the CLI, an Agent. The window shows it in the Task as it
     does in Settings.
   - `sign_in` is left for a way the Harness signs in by itself, over ACP,
     with no terminal. A terminal's way of a Harness whose sign-in the
     engine runs, Claude's or Codex's, is no longer `sign_in`'s; another
     Harness's, as OpenCode's, keeps it until the engine runs its sign-in.
   - Another machine's window offers the ways that work from another
     computer, which `account_status` marks: Claude's each, its link and
     pasted code; Codex's device code alone (ADR 0120, decision 3).
   - The Task's sign-in is a change Roma sees, so its mock comes first.
   - _Amended on 2026-12-13:_ step 1 left another machine's window on
     ADR 0120's ways briefly, until `account_status` marked the ways
     that work from another computer (#3225); Roma agreed.

2. **Two reads of who is signed in stay** (_decided_). `account` answers
   the window, with the Harness's program and its ways. `account_status`
   answers an Agent and the CLI, with neither. They are one answer for two
   passes, not two answers.

3. **An entry's keys are the harnesses module's** (_decided_). Today the
   harnesses module decides, and `platform/settings` writes
   `harnesses.toml` and `agents.toml` through `AccountStore`, which knows
   the keys: `login`, `env`, `named_at`, `[start]` and `[models]`.
   - `AccountStore` becomes the settings writer's own door: read and write
     a key of a settings file, kept as the writer keeps it.
   - Which keys an entry has, and what each holds, is said in the
     harnesses module alone.
   - The settings writer stays the one writer of the files (ADR 0016) and
     knows nothing of Accounts.

## The plan

Each step is one PR.

1. A Task's sign-in by `login_account`: mock first, then the window, then
   `sign_in` without terminal ways.
2. `AccountStore` as a writer of keys; the keys move into the harnesses
   module.

## Consequences

- One sign-in behaves alike wherever it is asked, and the engine knows
  when it ended.
- A new key of an entry is written in one crate.
- An old window that calls `sign_in` for a terminal's way of Claude or
  Codex is refused. It is told to sign in again from the Task or Settings.
