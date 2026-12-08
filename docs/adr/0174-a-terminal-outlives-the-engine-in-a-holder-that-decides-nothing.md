---
status: accepted
date: 2026-12-08
---

# A terminal outlives the engine, in a holder that decides nothing

_It serves [what we build](../what-we-build.md), principle 4 (the engine
is the operating system): an operating system's update does not end the
programs it runs; and principle 9 (where the work runs makes no
difference), since a terminal on arc must hold while its engine updates
with no one at it. It amends ADR 0086, decision 6 ("a restart ends the
Terminals") and decision 3 (what Quit stops). It is step 6 of the
terminal's plan, issue #1833, and closes the decision issue #462._

Roma, on 2026-12-04, chose what this ADR does (row 6 of #1833's plan): a
holder that owns the PTYs and decides nothing; the terminals move into
it; a planned restart hands over exactly; a crash rebuilds from the
tail, marked inexact; the holder's own update drains; the Pane says when
a shell is new; Linux first, then macOS, Windows last. On 2026-12-07 he
left the rest to this ADR's author ("заканчивай все шаги… я тебе не
нужен"). How it is built follows herdr-core's holder
([research](../research/2026-11-01-herdr-core.md), section 1, "What
survives what" and "Upgrade").

## Where it stands

- Every terminal is the engine's child. `Terminal::start`
  (`apps/terminal/engine/src/terminal.rs`) asks its Project's
  environment for a PTY (`Environment::pty`, `kernel/src/environment.rs`;
  the real one in `platform/environments/src/pty.rs`), reads it in a
  task of the engine, keeps the last 2 MiB of output (`history.rs`), and
  reaps it (`Started`, `kernel/src/started.rs`).
- When the engine stops, its PTY masters close and every shell hears
  the hangup; systemd kills what is left of the unit (`KillMode=mixed`,
  `engine/src/service.rs`). On macOS `children.json` kills leftovers
  after a crash (`engine/src/children.rs`).
- So an update restart waits while a terminal is open
  (`platform/updates/engine/src/restart.rs`, `InHand.terminals`), and
  Banda Dev's updates, which restart the engine often, end every shell,
  ssh session and long build the Person did not close.
- After it, the Pane keeps what it drew and says "Ended: Banda
  restarted" (`TerminalPane.tsx`, `restarted`), or starts a new shell
  without saying it is new.

## Decisions

1. **A holder owns the terminals' PTYs, and decides nothing.** It is
   `banda hold`, the engine's own binary, one per engine (per state
   folder). It does five things: start a program on a PTY as the engine
   asks, pump its bytes, resize it, signal its session, and reap it. It
   keeps the last 1 MiB of each terminal's raw output, its tail. It
   parses nothing, keeps no Project, no marks, no calls and no settings:
   all that stays in the terminal App, in the engine. Only terminals go
   there; a Harness and its sign-in's PTY stay the engine's children.

2. **It stands behind the port the terminal already uses.** The holder
   is an `Environment::pty` for `Whose::Terminal`: the terminal App asks
   for a PTY as it does now and gets one whose bytes, size and stop go
   to the holder. `Terminal`, `History`, the marks and the watch do not
   change. Where no holder can start, as in a test, or on an OS not yet
   built, the PTY is the engine's own, as today, and a restart ends it.

3. **The holder lives apart from the engine.** On Linux it runs in a
   `systemd-run --user` unit of its own, `<folder>-hold`, with
   `KillMode=process` and `OOMPolicy=continue`, as the updater's unit
   does (`platform/updates`), so the engine's unit stopping does not stop
   it. With no user manager, as behind the fence or in a trial, it is
   started in a session of its own (`setsid`). macOS (a launchd job) and
   Windows (ConPTY in a detached process) follow, in that order.

4. **The engine and the holder speak a private, versioned protocol** on
   a Unix socket in the engine's runtime folder, made 0700: a frame is
   `[kind u8][terminal u32][len u32][payload]`, with a version in its
   hello. The newest engine to say hello owns the holder; an older one is
   told it no longer does. It is no contract of Banda's: only the engine
   speaks it, and it is not in `sdk/contract`.

5. **A planned restart hands over exactly.** An update's restart, a
   Restart now, and a SIGTERM from systemd are planned. The engine writes
   each terminal's record (its ID, Project, size, the history it keeps,
   where its marks stand, and how many bytes of the holder's it has read)
   to its state folder, tells the holder `handover`, and exits. The new
   engine adopts the holder **before it listens**, reads the records,
   and takes from each tail only the bytes after those it had read. A
   window that watched a terminal goes on from what it drew
   (`terminal.watch {after}`), as after a reconnect: nothing is drawn
   again.

6. **After a crash, a terminal is rebuilt from its tail, marked
   inexact.** An engine that ended with no handover leaves no records the
   new one trusts. It adopts the holder's terminals, builds each history
   from its tail, and says it is inexact: the Pane draws the screen anew
   and says "Drawn again from the last 1 MiB". A full-screen program is
   sent its size again, so it draws itself. Queries in the tail are not
   answered: an answer typed then would be garbage.

7. **An update of the holder drains.** A new engine that meets a holder
   of another build adopts its terminals and tells it to drain: it takes
   no new terminal, and exits when its last one ends. New terminals go
   to a new holder. Two holders may live at once; each is adopted.

8. **The Pane says when a shell is new (#1477).** A terminal whose
   holder is gone (a reboot, a killed holder, a holder never started on
   an OS not yet built) ends with "Its shell ended with Banda". A Pane
   restored over it starts a new shell only when the Person asks, and
   says so: never a new shell in an old screen without a word.

9. **Quit still ends every terminal** (ADR 0086, decision 3): the
   Person's Quit, `banda stop`, and removing a Project end their
   terminals through the holder, HUP, then TERM, then KILL to each
   session, as a close does (#464). Only a restart keeps them. Quit's
   question counts running terminals as it counts working Agents.

10. **An update no longer waits for the terminals.** Once a machine's
    terminals are in a holder, `InHand.terminals` holds no restart back:
    the update says nothing of them. Where they are not (an OS not yet
    built), it waits as today.

## Consequences

- The terminal App's engine code does not move; it gains a PTY that
  outlives it. The holder is a new part of `apps/terminal` (its
  `engine/src/hold/`), the terminal's own, and the kernel's PTY port
  stays the one door a module opens a PTY by.
- A shell started before this ships still ends at the first restart
  after it: only terminals started in a holder outlive one.
- The tail costs up to 1 MiB of memory a terminal in the holder, beside
  the engine's 2 MiB history.
- `engine/src/children.rs` keeps killing leftovers on macOS until the
  holder is built there; a terminal in a holder is no leftover.

## Steps

1. Linux: `banda hold` with spawn, pump, resize, signal, reap and the
   tail; its unit; the PTY port behind it for terminals (decisions 1–3).
2. Handover on a planned restart, and adopt before listen (4, 5).
3. Crash: rebuild from the tail, inexact (6); the Pane's words (8).
4. Drain on the holder's update (7); Quit and the update's wait (9, 10).
5. macOS, then Windows.
