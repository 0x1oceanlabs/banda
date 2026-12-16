---
status: accepted
date: 2026-12-03
---

# A new Task starts in Auto where the fence does not hold

Where the fence does not hold whole, a new Thread nobody chose a mode for
started Supervised (ADR 0083, decision 1 as F0-3a built it; ADR 0115,
decision 3). The fence is off everywhere (ADR 0115), so every new Task
asked before each change, and called its Person each time. On 2026-12-03
Roma asked for Auto as the default.

**Decision.**

1. **Where the fence does not hold whole, a new Thread nobody chose a
   mode for starts in Auto** on a Harness with modes of its own: Claude
   Code and Codex, and their accounts, on the adapters Banda carries. The
   Harness then decides itself what to ask about.
2. **On any other Harness it starts Supervised, as before.** There the
   engine answers what the Harness asks by the Thread's mode (ADR 0003,
   decision 9), and its Auto never asks: as free as Full access, which no
   one chose.
3. **Full access is as ADR 0083 has it**: a new Thread's default only
   where the fence holds whole, and elsewhere the Person's choice alone.

This changes ADR 0083, decision 1, in what a new Thread starts with
where the fence does not hold, and ADR 0115, decision 3.

**Its limits.**

- A Thread keeps its mode as its Person moves it to another Harness
  (`agents.switch`, Go on with the fallback). An Auto no one chose, moved
  to a Harness with no modes of its own, never asks there.
- `mode = "auto"` written into `agents.toml` for such a Harness, by hand
  or by anything else, goes as written: only Full access is kept as the
  Person chose it (ADR 0083, F0-3).
- A model of Claude Code's that has no Auto runs in Auto-accept edits,
  and its Thread says so. _Changed by ADR 0200: that is Auto there, and
  nothing is said._

**Consequences.**

- `full_access::unchosen` takes whether the Harness has modes of its own
  (`Harness::own_modes`); `agents.defaults` and a new Thread read it.
- Settings → General's Fence row, `docs/fence.md`, the glossary and the
  Banda skill say Auto.
