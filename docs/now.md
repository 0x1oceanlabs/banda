# Now

One page: what is built now, what is not, and what waits for Roma. It
holds no detail of its own; it says where each answer is kept. A PR that
starts, ends or freezes a track changes this page.

## In play

Six tracks since 2026-12-08, and `terminal` since 2026-12-11. Each is a
label, `track:<name>`, and one plan issue; a slice is a sub-issue of its
plan, and that issue says where the slice stands. A PR names its track
and closes its slice.

| Track | It builds | It is done when | Its plan |
| --- | --- | --- | --- |
| **`ground`** | CI that checks `main`, the checks that hold the shape, order on GitHub | a red `main` is seen the hour it goes red, and a PR that raises a list is refused | [#2563](https://github.com/0x1oceanlabs/banda/issues/2563) |
| **`agents`** | an Agent's work, Agents writing to each other and what wakes a Task, as deep modules | an engine restarts and every Agent goes on | [#2565](https://github.com/0x1oceanlabs/banda/issues/2565) |
| **`server`** | the engine on a server, many machines on one computer, members and roles | each Person has a machine on a company's computer, and two people work in one Project | [#2567](https://github.com/0x1oceanlabs/banda/issues/2567) |
| **`cloud`** | a machine reached with no tailnet, then the account, the directory of machines and push | a laptop on another network opens a machine by an invitation alone | [#2569](https://github.com/0x1oceanlabs/banda/issues/2569) |
| **`client`** | the engine works alone; a thin client on a weak link | a browser at a door does what the desktop does | [#2571](https://github.com/0x1oceanlabs/banda/issues/2571) |
| **`browser`** | the browser's Pane and its tools, put in order | its review's plan is in | [#2573](https://github.com/0x1oceanlabs/banda/issues/2573) |
| **`terminal`** | the terminal for a day's work: what was never tried, its bugs, Windows, as one deep module | a day in a terminal on Linux, the Mac and Windows loses nothing across updates, restarts and crashes | [#3007](https://github.com/0x1oceanlabs/banda/issues/3007) |

- Why these, their steps and what depends on what:
  [the refactoring plan](research/2026-12-07-deep-refactor-plan.md).
  A step of refactoring is taken with the slice that needs it, not ahead.
- Where each track stands, at a glance:
  [the Project](https://github.com/orgs/0x1oceanlabs/projects/1), a view
  over these issues that keeps no list of its own.
- What Roma tries by hand, one for each goal:
  [the milestones](https://github.com/0x1oceanlabs/banda/milestones).
- What a track merged last: `git log --grep "track:server" -5`.
- Before them ran the three tracks of 2026-11-13: story 1, story 2 (done
  on 2026-12-02) and the window
  ([the three tracks](research/2026-11-13-three-tracks.md)). Roma closes
  what is left of them; a line is closed when it stands on a slice that
  works, its PRs are merged or closed, and its tail is an issue with a
  track's label.

## Not now

Everything else. No session starts it without Roma's word.

- Three tracks that wait, each a label with no plan yet: `phone` (the
  shell, the input, the list) and `ux` (how windows are arranged) after
  `client`; `arc` (a proactive Agent, dictation and a voice) after
  `agents`.
- What the tracks put off, what Roma set aside, and parked ideas: the
  issues with the label
  [`backlog`](https://github.com/0x1oceanlabs/banda/issues?q=is%3Aopen+label%3Abacklog),
  and [the backlog of 2026-11-13](research/2026-11-13-backlog.md).
- Isolating Agents waits
  ([ADR 0123](adr/0123-the-door-comes-with-the-session-that-follows-the-person-and-isolating-agents-waits.md)).
- A finding that blocks no slice is an issue with its track's label, not
  a step.

## Waits for Roma

- **Pull requests and issues:** those with the label
  [`waits-roma`](https://github.com/0x1oceanlabs/banda/issues?q=is%3Aopen+label%3Awaits-roma).
  A session that opens a PR for Roma's look, choice or answer gives it the
  label and says in the PR's first line what it waits for:
  `gh pr edit <n> --add-label waits-roma`. It takes the label off once
  Roma has answered.
- **Decisions that hold a slice:** each track's plan says its own, and
  [the refactoring plan's list](research/2026-12-07-deep-refactor-plan.md#92-what-roma-decides)
  has them all.
