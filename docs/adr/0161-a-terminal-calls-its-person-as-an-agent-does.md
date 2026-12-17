---
status: accepted
date: 2026-12-06
---

# A terminal calls its Person as an Agent does

_It serves [what we build](../what-we-build.md), principle 3 (everything
is an App): a terminal calls the Person by the road every App's work
does, with no road of its own; and principle 7 (Banda is an adapter): any
program in a terminal, an Agent among them, calls through the standards
terminals already speak. It amends ADR 0143, decision 3, ADR 0099,
decisions 1 and 9, and ADR 0048, decision 4. It is step 4b of the
terminal's plan, issue #1833._

Roma, on 2026-12-06, chose from
[the mock](../research/2026-12-06-terminal-calls/mock.html) ("вариант А
твой выбор хороший"): each pick of the mock is his, marked _decided_.

## Where it stands

- Since #2218 the engine reads the marks bash, zsh and fish print
  (OSC 133): where a prompt stands, when a command ran and ended, and its
  status (`apps/terminal/engine/src/marks.rs`). Nothing in the window
  shows them.
- Only an Agent's Task calls the Person: its Mark, the sound, a toast or
  a system notification (ADR 0011, ADR 0056). A `cargo build` that ended
  in a terminal out of sight, a bell, or an Agent run in a terminal that
  waits for an answer says nothing until the Person looks.
- A terminal's row in the sidebar's "Panes" is its kind's icon, its name
  and its folder (ADR 0143, decision 3).

## Decisions

1. **A terminal says what calls; the window says how, as for a Task.**
   The terminal App's engine says, for each terminal, whether it calls:
   `done`, `failed` or `asking`, a few words, and since when. It reports
   it as every App reports what calls (ADR 0011, decision 6): today
   by `terminal.calls`, a stream of the Project's terminals that call,
   which its Watch reads and lists as items that name their Pane and are
   no Task, and the window says `terminal.seen` as the Person sees one;
   later through `item@1` and `call@1` (ADR 0082, decision 9). From
   there all is as for an Agent, with no exception of the terminal's:
   - the Person looks at the terminal: nothing, and the call is seen;
   - its Pane is on screen: the sound, and the Mark;
   - its Pane is elsewhere: the sound and a toast at the window's top
     right;
   - another window is in front: a system notification;
   - Do Not Disturb, Quiet and `[notify]` in `look.toml` hold as they do.

   A call goes once the Person sees the terminal (ADR 0011, ADR 0096), and
   a new one replaces it.

2. **A long command calls as it ends** (_decided_: done and failed both
   call). A command calls when it ran longer than `notify-after` in
   `terminal.toml`, a number of seconds as `seen-after` is, 10 by
   default; 0 turns it off. Status 0 is
   `done`, any other `failed`, but for 130 (Ctrl+C) and 141 (a broken
   pipe), which the Person ended and which call no one. Its words are its
   status and how long it ran: "exit 101 · ran 2m 14s". Over ssh, in tmux
   or in a container the local shell sees one long command: its end calls
   as any, and inside there are marks only if a shell there prints them.

3. **The bell and a program's notice call as asking** (_decided_: both).
   A bell (BEL) and a notice a program sends (OSC 9, OSC 777, OSC 99), as
   Codex and Claude Code do, call `asking`. A notice's text is the call's
   words; a bell's are "rang the bell". A bell in a terminal the Person
   looks at is seen as it rings, so a shell's bell at a Tab with nothing
   to complete calls no one.

4. **A program may say its own state, by OSC 7501** (_decided_: the row
   stays one line). The Program Status Protocol, which herdr reads too:
   `state` idle, working, done, blocked, error or clear, with `kind`,
   `progress`, `app`, `title` and `msg`. `blocked` calls `asking`,
   `error` `failed`, `done` `done`; `working` shows the working Mark, and
   `progress` shows as a number on the row's right. `msg` is the call's
   words, in its toast and the row's tooltip. A new prompt (OSC 133 A),
   or the program's end, takes back `working` and `blocked`. Every field
   is a stranger's: a sequence over 4096 bytes is dropped, `msg` is cut
   at 2048 characters, control characters are cut, and nothing in them is read as
   markup. Banda writes no hook that makes a Harness speak it.

5. **A terminal's row shows the Mark only while it calls** (_decided_:
   variant B). In its row and its Pane's header, the Mark stands in the
   kind's icon's place while the terminal calls, with the call's time on
   the right in its colour, and the icon comes back once it is seen.
   While a command runs and calls no one, the row shows how long it has
   run, with no motion: a server may run for a week. While it calls, the
   row and the header keep the name of the command that called, not the
   shell's that is back in front.

6. **The bar's Mark shows a terminal's call too** (_decided_). It shows
   the loudest of all that calls (ADR 0099, decision 9), a terminal's as
   a Task's.
   _Amended 2026-12-17, accepted by Roma (#3898):_ a Project of this
   machine that waits in Your turn is among them: one to trust asks, one
   that is missing or did not open failed, as its card says. The Mark's
   count stays the Tasks', and a Project makes no notice and no sound.

7. **Keys go from prompt to prompt** (_decided_: Ghostty's keys, no
   marks beside the prompts). `Ctrl+Shift+PageUp` and `PageDown`, `⌘↑`
   and `⌘↓` on a Mac, scroll to the prompt before or after, which shows
   lit for a moment. They are actions of the terminal's scope, so Keys
   changes them. The terminal draws no mark beside a prompt.

## What it amends

- ADR 0143, decision 3: a Pane's row may show its Mark in its icon's
  place, and a time, while it calls.
- ADR 0099, decisions 1 and 9: the Mark says what a terminal calls for
  too, as the GLOSSARY's Item already has a Mark; the bar's shows the
  loudest of both.
- ADR 0048, decision 4: a terminal toasts, as Agents and Problems do,
  decided with Roma as that decision asks.

## Not decided here

- A terminal in a Task's Group that calls, on that Task's card when the
  Task is not in focus: its row under the card shows the Mark as in
  "Panes"; whether the card shows more waits until it is used.
- The order of the work, each step its own PR: the engine's calls and
  their report (decisions 1–4), then the row, the header and the bar
  (5, 6), then the keys (7).
