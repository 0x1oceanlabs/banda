# Why the window lags while Agents work, and how to make it snappy

2026-12-07. Evidence for the plan in #2448. It
serves story 1 of [what we build](../what-we-build.md): the window is
where the Person works with many Tasks at once, and it must answer at
once however long they are. It builds on
[ADR 0088](../adr/0088-motion-runs-on-the-compositor-and-content-takes-its-size-once.md)
(a Tile draws by its state) and
[ADR 0117](../adr/0117-what-loops-forever-steps-twelve-times-a-second.md)
(what loops forever steps 12 times a second).

## Why

On Stable 0.2239.0 the Person feels every click and key a few frames
late, "as if memory were short". Memory is not short: 18 GB free of 30,
no swap used. The window's page is busy.

## What was measured

### The Person's machine (arc, Stable 0.2239.0, 90 minutes up)

| What | Number |
|---|---|
| The page's process (renderer) | 1.2–1.8 GB, 35 min of CPU in 90, 40–52 % of a core while Agents write |
| Its GPU process | 8 min of CPU, 22 % in the same moments |
| The engine | 7 % of a core on average, 50 % in bursts |
| Open | 17 Task Panes in two workspaces; ten of them hold 30 MB of entries, the largest 2 127 entries in 32 turns |
| `git` started by the two engines | a `status` and a `diff-index` every 2–4 s each, 100 % of a core for a moment |

The page of a running Stable takes no profiler, so the rest was measured
in a trial.

### A trial (`scripts/try.sh --hidden`, this tree, the fake agent)

One Task of 2 083 entries in 701 turns (1.1 MB as `agents.task` answers
it), open in one Pane: 43 000 DOM nodes, 124 MB of JS heap at rest.
Profiled over CDP (`Profiler`, `Performance.getMetrics`, a 4 ms heartbeat
for how long the main thread is blocked, the time between frames).

| The Task | Frames | Main thread blocked | Script | Style | Heap |
|---|---|---|---|---|---|
| at rest | 60 a second | 4 ms, 9 ms at p99 | 0.4 s of 10 | 0.03 s | 124 MB |
| a reply streams (20 pieces a second) | 7 a second (141 ms each, 508 at p90) | **484 ms at p50**, 1 050 at p90 | 8.1 s of 12 | 4.3 s in 370 passes | 307 MB |
| turns with tool calls run | 3 a second | 1 138 ms at p90, 3 271 at worst | 6.9 s of 10 | 4.6 s | 269 MB |

So a long Task costs nothing while it rests and the whole main thread
while its Agent writes: a click then waits half a second.

Where the 12.8 busy seconds of the streaming profile went, by source
(self or inclusive time, resolved through the source maps):

| Share | Where | What it does |
|---|---|---|
| 21 % | the browser itself | style, layout and paint: each of 370 style passes takes 11 ms over 43 000 nodes |
| 13 % | `@shadcn/react` `message-scroller` | on each resize of the content it reads the box of every row (`getBoundingClientRect`, 7 % alone) |
| 11 % | `client/ui/src/lib/loops.ts` | `getAnimations` on each `animationstart` (8 %) and `onCancel` (3 %): each makes the page work its style out |
| 8 % | `timeline` in `Transcript.tsx:123` | the whole Thread is laid out again on each draw; `fold` (`timeline.ts:274`) walks every line for every turn (7 %) |
| 5 % | `Meta` in `Messages.tsx:398` | two `Intl.DateTimeFormat` made for each message on each draw (`fullDate`, `clock`) |
| ~25 % | React | every line is drawn again: `LineOf` and `FoldLine` are not memoized, `fold` makes new line objects, so collapsibles, buttons and icons render for the whole history |
| 4 % | garbage collection | of the objects the above makes |

### Read in the code, not measured

- A hidden Tile stays mounted and draws once a second
  (`use-live.ts`, `HELD.hidden`): 17 Panes do the above 17 times.
- No draw is a transition: all Panes' draws run in one synchronous
  React render in the frame, before any input.
- `agents.task` answers the Task whole, with every tool's content; each
  Pane parses and keeps it, and keeps a Task list of its own
  (`thread/writers.ts`).
- A reply's piece maps the whole `items` array (`thread/state.ts:483`),
  and every event, even one that changes nothing, makes a new state.
- The live message is parsed as markdown whole on each draw
  (streamdown); ended ones are memoized.
- The sidebar builds and deep-compares every Project's list on each
  `agents.doing` update, about one a second for each working Task.
- `git.watch` (`apps/git/engine/src/watch.rs:31`) reads the status every
  3 s for each subscription, 6–9 `git` processes a read, with no loop
  shared and no file watcher; with `GIT_OPTIONAL_LOCKS=0` and no
  fsmonitor each `status` scans the tree again.
- An engine with no Task and no window traffic still wakes some 800
  times a second (a trial's, 24 % of a core in a debug build). Not
  found yet: it needs `perf`, which the machine lacks.

## Limits

- The trial's Task has 701 short turns; the Person's largest has 32
  long ones. `fold` is O(turns × lines), so its 7 % is some twenty times
  smaller on the Person's Tasks. The other rows do not depend on turns.
- A hidden window composites in software: the browser's own 21 % is
  higher than on a GPU. The style passes are real either way.
- One Pane, not 17; the fake agent, not a real Harness; a debug engine.
- The Person's page itself was not profiled. One profile of it under
  real work would weigh the rows above against each other:
  `banda --remote-debugging-port=9333`, then
  `~/Banda/artifacts/window-speed/profile.mjs 9333 30 .`.

## What would make it snappy

The aim, for the trial's Task while a reply streams: a frame every
17 ms, the main thread never blocked for more than 50 ms, and a Task open
in a hidden Tile costing nothing. Each step is measured with the same
bench before and after, and its PR says both.

| # | Step | Takes away | Size |
|---|---|---|---|
| 0 | The bench in the repository: a fake-agent word that writes a long Task with many calls a turn, and `scripts/drive.mjs profile` that prints the table above | the guess | small |
| 1 | A draw redraws what changed: `LineOf` and `FoldLine` memoized on stable lines and `facts`, ended turns' lines kept between draws, `fold` in one pass, the dates' formatters made once | ~40 % (React, `timeline`, `Meta`) | small |
| 2 | Loops without `getAnimations`: an animation is held from its own event, and a hidden Tile's loops stop | ~11 %, and most style passes | small |
| 3 | The scroller follows the end without reading every row: the last row's box, or the content's height | ~13 % | small, in our wrapper or a patch of the library |
| 4 | A draw yields to input: live draws as transitions; a hidden Tile keeps its state and draws when shown, not once a second | the wait of a click behind 17 Panes | small |
| 5 | A Thread mounts what is near the screen: the last turns, older ones as the Person scrolls up (find, the Plan's steps and ADR 0094's places must still reach them) | 43 000 nodes to some 2 000; the style pass from 11 ms to under 1 | large, an ADR |
| 6 | `agents.task` by pages, the end first; the Panes share one Task list | 1.8 GB to a few hundred MB; a Task opens at once | large, the contract |
| 7 | The sidebar draws the row that changed | a list rebuilt a second per working Task | small |
| 8 | `git.watch`: one loop a repository, read when a file changes or a Pane shows, slower when nothing looks | 12–18 `git` processes every 3 s | medium |
| 9 | A check holds it: the bench in `ci` with a bound on the blocked time | the next regression | small, after 1–4 |

Steps 1–4 are small and change no behaviour; together they should bring
the streaming Task from 7 frames a second to the screen's rate in the
trial. Steps 5 and 6 are what keeps it so at any length, and need
decisions.

## Sources

- The profiles, the scripts that took them and their raw numbers:
  `~/Banda/artifacts/window-speed/` on arc (`profile.mjs`, `resolve.cjs`,
  `stream/`, `rest/`, `idle-open/`).
- The Person's machine: `ps`, `top -H`, `/proc/<pid>/io`, the Project's
  database read for counts only.
- Code read at `4b5e61ba2`.
