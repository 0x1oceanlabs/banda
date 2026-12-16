---
status: accepted
date: 2026-12-16
---

# A Task runs in one of three modes, the same for every Agent

_It serves [what we build](../what-we-build.md), story 2 (one place for
every Agent). It changes ADR 0003, decision 9, and one limit of ADR 0144._

ADR 0003 took T3 Code's four modes: Supervised, Auto-accept edits, Auto and
Full access. Two of them are hard to tell apart by their names, and not
every Harness has both. Roma chose on 2026-12-12, of three variants (four
as now, three, or each Agent's own list): three
([#2742](https://github.com/0x1oceanlabs/banda/issues/2742), row 62;
[#3818](https://github.com/0x1oceanlabs/banda/issues/3818)).

## Decisions

1. **The modes are three** (_decided_), in every window:

   | Mode | What it says |
   | --- | --- |
   | Supervised | Asks before it changes anything |
   | Auto | Edits on its own, asks only when it needs your yes |
   | Full access | Never asks |

2. **Auto-accept edits goes into Auto** (_decided_), and a Task in it is in
   Auto. Its word, `accept_edits`, is read as Auto wherever it was
   written, a Task's log, `agents.toml` or a draft, by one alias in the
   engine and one in the page. No log is rewritten. The alias stays: a
   log's old events keep their words.

3. **Banda turns each mode into the Harness's own.** Auto is the Harness's
   own Auto first. Where the Harness, or the model it runs, has none, it is
   the mode that edits and asks before the rest:

   | | Supervised | Auto | else | Full access |
   | --- | --- | --- | --- | --- |
   | Claude Code | `default` | `auto` | `acceptEdits` | `bypassPermissions` |
   | Codex | `read-only` | `agent` | `workspace-write` | `agent-full-access` |
   | Antigravity | `default` | | `accept-edits` | |

   A Harness that has neither an Auto of its own nor a Full access, as
   Antigravity, runs Full access in that same mode, and Banda answers its
   Questions, as before.

## Consequences

- A Task moved from Auto-accept edits is freer on Claude Code and Codex:
  they decide themselves what to ask about, where they asked before each
  command.
- A plan accepted with Claude Code's own "Yes, auto-accept edits" leaves
  its Task in Auto. That turn asks before commands still; from the next
  one Claude Code's own Auto decides.
- A Task in Auto whose model has no Auto is told nothing, as it runs in
  Auto: ADR 0144 had its Task say that it ran in Auto-accept edits. Nor is
  a Task told when its Harness moves between the two by itself.
- On a Harness with no modes of its own Auto never asks, as before this
  ADR. A Task there that was in Auto-accept edits asked before a command.
