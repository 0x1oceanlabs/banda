# Why the window lags while Agents work, and how to make it snappy

2026-12-07. Evidence for the plan in #2448. It serves story 1 of
[what we build](../what-we-build.md): the window is where the Person
works with many Tasks at once, and it must answer at once however long
they are. It builds on
[ADR 0088](../adr/0088-motion-runs-on-the-compositor-and-content-takes-its-size-once.md)
(a Tile draws by its state) and
[ADR 0117](../adr/0117-what-loops-forever-steps-twelve-times-a-second.md)
(what loops forever steps 12 times a second).

This page was first written from a Task of 701 short turns, which no
Person has, and said the Thread's own drawing was the cost. Measured
again the same day on Tasks shaped as the Person's are, it is not: the
cost is the page's style, worked out whole at every row. What follows is
the second measure.

## Why

On Stable 0.2239.0 the Person feels every click and key a few frames
late, "as if memory were short". Memory is not short: 18 GB free of 30,
no swap used. The window's page is busy.

## What was measured

### The Person's machine (arc, Stable 0.2239.0, 90 minutes up)

| What                             | Number                                                                                                    |
| -------------------------------- | --------------------------------------------------------------------------------------------------------- |
| The page's process (renderer)    | 1.2–1.8 GB, 35 min of CPU in 90, 40–52 % of a core while Agents write                                     |
| Its GPU process                  | 8 min of CPU, 22 % in the same moments                                                                    |
| The engine                       | 7 % of a core on average, 50 % in bursts                                                                  |
| Open                             | 17 Task Panes in two workspaces; ten of them hold 30 MB of entries, the largest 2 127 entries in 32 turns |
| `git` started by the two engines | a `status` and a `diff-index` every 2–4 s each, 100 % of a core for a moment                              |

The page of a running Stable takes no profiler, so the rest was measured
in a trial.

### The bench (`scripts/bench.mjs`, a hidden trial, the fake agent)

Eight Tasks, each of 2 430 entries in 30 turns of 60 tool calls, open
side by side; then a turn works in each at once, its events 50 ms apart.
`scripts/drive.mjs profile` reads the time between frames, how long the
main thread is blocked (a beat every 4 ms: what a click would wait), and
the script, style and layout time over CDP. On `main` at `88258afdf`, two
runs:

| The Tasks      | A frame, p90 / p99 | Thread blocked, p99 | Style           | All tasks       |
| -------------- | ------------------ | ------------------- | --------------- | --------------- |
| at rest        | 18 / 24–70 ms      | 4 ms                | 0.1 s of 5      | 0.9 s of 5      |
| Agents working | 19–21 / 95–99 ms   | **57–69 ms**        | 1.3–1.9 s of 12 | 4.3–5.4 s of 12 |

And one row more in a Thread, added and read back at once: **37–42 ms**
of style. An Agent at work adds a row at each call, so every call of
every Agent stops the page for two frames and more: the "micro delay".

### Where the style goes

A trace (`devtools.timeline` with its invalidation tracking) of six
seconds of the bench: 32 style passes over more than 500 elements took
1.7 s, each some 8 000–9 000 elements and 50 ms; the other 250 passes
took 0.14 s together. Each big pass follows a row leaving or joining a
Thread, and is scheduled on every ancestor up to `<html>` for the reason
"Affected by :has()", by an invalidation set that "invalidates subtree".

Turning the page's 116 rules with `:has` off one after another, in the
live page, and timing a row each time, names them. A rule that styles
**another element by what an element has** makes Chromium work the whole
page's style out again at any row added or taken out anywhere:

| The rule's shape                                            | A row costs |
| ----------------------------------------------------------- | ----------- |
| no rule with `:has`                                         | 0.1 ms      |
| `.a:has(.b)`, the element that has is the one styled        | 0.1–0.4 ms  |
| `.a:not(:has(~ .b))`, the same with a sibling               | 0.4 ms      |
| `.a:has(> .b) > .c`, a child of the one that has            | 4.7–21 ms   |
| `.c:is(:where(.group):has(.b) *)`, Tailwind's `group-has-*` | 32–37 ms    |
| `:is(.x) > :has(> .b)`, any element may be the one that has | 6 ms        |

Banda had some twenty such rules: Tailwind's `group-has-*` in `@banda/ui`'s
checkbox, radio, field, item, message and input group (shadcn's own
classes) and in the sub-agent's line, `has-[…]:[&>…]` in the field and
the input group, and three rules of `globals.css` (the sidebar's group
header, Streamdown's code and table actions). None is in a Thread's hot
path by what it styles; each costs by being in the page.

### What else the profiles show

- Each `<Markdown>` asks the page its style at every draw
  (`getComputedStyle` in `diagram-look.ts`): 30 % of the busy time in one
  profile. It is the same cost seen from another side: asking forces the
  style pass a row made due. Read once, the pass moves to the next thing
  that asks (the scroller's `scrollHeight`).
- The scroller (`@shadcn/react` `message-scroller`) reads the box of
  every row at each resize of the content: 4–8 %.
- `loops.ts`: `getAnimations` at each `animationstart`, and a step 12
  times a second: 4–7 %.
- The Thread's own drawing (`timeline`, `fold`, the lines) is under 2 %
  on a Task of 30 turns. On one of 701 turns it is the most of it: `fold`
  walks every line for every turn. No Person's Task has that shape yet.

### Read in the code, not measured

- A hidden Tile stays mounted and draws once a second (`use-live.ts`).
- `agents.task` answers the Task whole, with every tool's content; each
  Pane parses and keeps it.
- The sidebar builds and deep-compares every Project's list on each
  `agents.doing` update, about one a second for each working Task.
- `git.watch` (`apps/git/engine/src/watch.rs:31`) reads the status every
  3 s for each subscription, 6–9 `git` processes a read, with no loop
  shared and no file watcher.
- An engine with no Task and no window traffic still wakes some 800
  times a second (a trial's, 24 % of a core in a debug build). Not found
  yet: it needs `perf`, which the machine lacks.

## Limits

- A hidden window composites in software, and the bench shows three of
  its eight Tiles: on a screen with a GPU the paint costs less, and with
  17 Panes a style pass covers more elements than here.
- The fake agent, not a real Harness; a debug engine.
- The Person's page itself was not profiled.
- The bench varies between runs by a quarter: a step's numbers are read
  from two runs each side, and the row's cost, which does not vary, is
  the one to trust.

## What would make it snappy

The aim, for the bench: a row more costs under 2 ms, the main thread is
never blocked for more than 16 ms at p99 while Agents work, and a Task in
a hidden Tile costs nothing. Each step runs the bench before and after,
and its PR says both.

| #   | Step                                                                                                                        | Takes away                                          | Size                    |
| --- | --------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------- | ----------------------- |
| 0   | The bench in the repository: the fake agent's `toil`, `scripts/drive.mjs profile`, `scripts/bench.mjs`                      | the guess                                           | small                   |
| 1   | No rule styles another element by what one has: each rewritten, a check that refuses the next; the diagram look read once | 40 ms a row, and the blocked 60 ms                  | small                   |
| 2   | Loops without `getAnimations`; a hidden Tile's loops stop                                                                   | 4–7 %                                               | small                   |
| 3   | The scroller follows the end without reading every row's box                                                                | 4–8 %                                               | small, wrapper or patch |
| 4   | A draw yields to input: live draws as transitions; a hidden Tile draws when shown, not once a second                        | the wait of a click behind many Panes               | small                   |
| 5   | A Thread mounts what is near the screen (find, the Plan's steps and ADR 0094's places must still reach every entry)         | the nodes a style pass covers; `fold` on many turns | large, an ADR           |
| 6   | `agents.task` by pages, the end first; the Panes share one Task list                                                        | 1.8 GB to a few hundred MB; a Task opens at once    | large, the contract     |
| 7   | The sidebar draws the row that changed                                                                                      | a list rebuilt a second per working Task            | small                   |
| 8   | `git.watch`: one loop a repository, read when a file changes or a Pane shows, slower when nothing looks                     | 12–18 `git` processes every 3 s                     | medium                  |
| 9   | The bench in `ci`, with a bound on a row's cost                                                                             | the next regression                                 | small                   |

## Sources

- `scripts/bench.mjs` and `scripts/drive.mjs profile`, in this
  repository.
- The first profiles and the scripts that took them:
  `~/Banda/artifacts/window-speed/` on arc.
- The Person's machine: `ps`, `top -H`, `/proc/<pid>/io`, the Project's
  database read for counts only.
- Code read at `4b5e61ba2` and `88258afdf`.
