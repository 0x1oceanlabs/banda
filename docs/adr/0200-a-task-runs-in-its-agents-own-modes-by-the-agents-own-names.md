---
status: accepted
date: 2026-12-17
---

# A Task runs in its Agent's own modes, by the Agent's own names

_Accepted by Roma, 2026-12-17, in the agents track's Task (#3818). It
serves [what we build](../what-we-build.md), principle 7 (Banda is an
adapter, not a Harness). It changes ADR 0003, decisions 9 and 10, and
ADR 0144, decision 1. Its design note is on #3818._

By ADR 0003, decision 9, a Task has one of Banda's four modes:
Supervised, Auto-accept edits, Auto and Full access. For Claude Code,
Codex and Antigravity the engine turns Banda's mode into the Agent's own
and hides the Agent's own list. Every other Agent already shows its own
modes as an ordinary option. The four words do not match what the Agents
offer. Claude Code has six modes, and its Auto is not Codex's. A Person
also could not pick a mode that Banda had no word for.

On 2026-12-17 Roma chose B from the three roads central drew (#3818).
The menu shows the modes the Agent itself has, by the Agent's own names.
Banda does not fold them into shared ones, and it takes none away.

**Decision.**

1. **The menu lists the Agent's own modes, in the Agent's order.** Each
   one has its id, its name and its one line as the Agent gives them, and
   a shield the engine sets. The shield is one of four shapes: `asks`
   (asks before any change), `edits` (edits files without asking),
   `decides` (decides itself when to ask) and `full` (asks nothing). Only
   the shield reaches the window's own words. A mode that cannot be
   picked now says why, in words, as Full access where the fence does not
   hold (ADR 0141).
2. **A mode Banda does not know has no shield.** The window gives it a
   plain mark that claims nothing. Its `mode`, which the fence and an
   older window read, stays the word the Task had before, as today, and
   Banda never answers a Question for it.
3. **A Task keeps the id of its Agent's mode** (`own_mode` in a Task's
   settings, in its log and in `agents.toml`). Beside it, `mode` keeps the
   shield as Banda's word, so the fence, an older window and an older
   engine read one of the four they know. A Task has one mode in force,
   and a change the Agent makes itself is heard as one. An old value, a
   `mode` with no `own_mode`, runs as the Agent's mode of that shield, as
   today. No log is rewritten.
4. **A new Task starts by shield.** Where the fence does not hold, ADR
   0144 stands with "Auto" read as the shield `decides`. A Task whose
   mode the Agent does not offer, as on a model without it, runs in the
   freest one below it and says so. It goes back to its own once the
   Agent offers it again. On a move to another Agent, the Task takes the
   mode of the same shield, or the next stricter one.
5. **The mode is picked through `agents.configure`,** the one door to a
   Task's settings. The pick is refused, in words, where it cannot be
   applied. Only the Person picks it, as before (ADR 0083).
6. **Banda gives a row it can do itself where the Agent has none.**
   - An Agent with no modes of its own has three rows of Banda's: "Ask
     me" (`asks`), "Accept edits" (`edits`) and "Never ask" (`full`).
     Banda answers its Questions by them, as ADR 0003, decision 9, says.
     A Task in Auto-accept edits is in Accept edits. One in Auto reads as
     Never ask, which is what it does today.
   - An Agent Banda knows that has no mode that never asks ends its menu
     with Banda's "Never ask", as Antigravity's Full access is today.
   - Nobody's Task loses a freedom by this change.
7. **Plan stays Banda's toggle on every Agent.** Planning is a question
   apart from how freely an Agent acts. An Agent's own plan mode, where
   the toggle sets it, is left out of the menu.

ADR 0003, decision 9, keeps its point that the Harness enforces its own
mode, and its point on what a Question shows. Its four modes become the
four shields. Decision 10 gains the Agent's mode option among the
options that come from the Harness: the mode option is the one shown
in the menu, not among the composer's options.

**Its limits.**

- `modes-chosen.json` still keeps only a Full access the Person chose,
  now by shield (ADR 0083, F0-3).
- A newer window beside an older engine shows the old four-word menu,
  until every machine runs this. The contract has no version: the window
  knows an older engine by a Task's view with no `modes`.

**Consequences.**

- `acp/options.rs` keeps `MODES` as a table that gives each known id its
  shield, tested. It no longer turns Banda's word into the Agent's.
- `Settings` gains `own_mode`. A Task's view gains its Agent's `modes`.
  The window's `Mode` menu and its `MODES` go. How each shield is drawn
  stays.
- The menu is drawn anew in both windows. The old window, frozen by
  ADR 0188, takes this one change.
- Settings → Agents' "Starts with" lists the Agent's own modes.
- Where the window names a Task's mode, as the divider of a change of
  it does (#3536), it says the Agent's own name.
