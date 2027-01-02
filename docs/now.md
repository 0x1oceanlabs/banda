# Now

One page: what is built now, what is not, and what waits for Roma. It
holds no detail of its own; it says where each answer is kept. A PR that
starts, ends or freezes a track changes this page.

## In play

Since 2026-12-12 the tracks serve version 1.0, which is six things Roma
named on 2026-12-11. A track is still a label, `track:<name>`, and one
plan issue; a slice is a sub-issue of its plan, and that issue says where
the slice stands. A PR names its track and closes its slice.

| 1.0 needs | Built by | It is done when |
| --- | --- | --- |
| 1. A green `main`, and builds a Person installs on Linux, macOS and Windows | `ground` | a red `main` is seen the hour it goes red, and a Stable comes out on the three systems, signed on macOS; Linux asks no signature of its AppImage, and Windows' signing comes after 1.0, by Roma's word of 2026-12-13 ([#3095](https://github.com/0x1oceanlabs/banda/issues/3095#issuecomment-7664074264)) |
| 2. Banda Cloud: the relay, joining and reaching machines, then the account | `cloud` | a laptop on another network opens a machine by invitation alone on the existing relay ([0214](adr/0214-an-invitation-lets-a-new-device-reach-a-machine-through-the-relay.md)), and Roma's walk of it finds nothing |
| 3. The window redesigned, with its spaces | `client`, then `ux` | a browser at a door does what the desktop does, and the redesign's mocks are chosen and built |
| 4. The kernel and a team: Tasks, the move, the backup, members and rights | `server`, `agents` | two people work in one Project on a company's computer, and a Project packed on one machine opens on another |
| 5. A phone, over the relay and the redesign | `phone` | its plan says |
| 6. Arc: one central session that helps lead the rest | `arc`, on `agents` | the Person asks one Task what waits for them and hears it by itself, from every Project and machine, and it has its place in the window |

How much of each runs, by Roma's choice of 2026-12-12 ("four at full
strength"), and of 2026-12-13 for `ux`, the fifth:

| Track | Now | Its plan |
| --- | --- | --- |
| **`ground`** | full strength | [#2563](https://github.com/0x1oceanlabs/banda/issues/2563) |
| **`quality`** | across all six goals, check that everyday work survives an update on Linux, macOS and Windows | [#5720](https://github.com/0x1oceanlabs/banda/issues/5720) |
| **`cloud`** | full strength. The personal alpha uses [account sign-in](adr/0238-signing-in-does-not-bind-a-machine.md) and [managed transport](adr/0239-a-managed-relay-grant-only-carries-traffic.md). [Organization servers](adr/0240-an-organization-assigns-access-and-the-server-enforces-it.md) follow later. | [#2569](https://github.com/0x1oceanlabs/banda/issues/2569) |
| **`client`** | full strength: what `ux` and `phone` stand on comes first | [#2571](https://github.com/0x1oceanlabs/banda/issues/2571) |
| **`server`**, **`agents`** | full strength, to finish and mend what is built: no new line of work starts | [#2567](https://github.com/0x1oceanlabs/banda/issues/2567), [#2565](https://github.com/0x1oceanlabs/banda/issues/2565) |
| **`ux`** | The Task card is the Window's layout ([ADR 0188](adr/0188-the-new-window-is-built-beside-the-old-one-behind-a-switch-and-the-old-one-goes-after.md), #5010). Roma tried it in daily work and approved the move on 2026-12-21. The [interface review](https://github.com/0x1oceanlabs/banda/issues/4085) and all five changes are complete. New designs still start with mocks. | [#2742](https://github.com/0x1oceanlabs/banda/issues/2742) |
| **`web`** | P0 only, alongside 1.0 (Roma, 2026-12-31). Try a browser through a test relay under [ADR 0232](adr/0232-banda-web-installs-and-updates-without-an-app-store.md) | [#5866](https://github.com/0x1oceanlabs/banda/issues/5866) |
| **`phone`** | the frame is built, by Roma's choice of 2026-12-18, as [ADR 0202](adr/0202-the-phone-is-a-native-frame-and-a-pane-in-it-is-the-page.md) says: one slice at a time, each tried on an Android phone and an iPhone; the first pairs with a machine, lists its Tasks and shows one Task as the page, on `client`'s ports ([#4282](https://github.com/0x1oceanlabs/banda/issues/4282)) and its one Pane with no shell ([#4283](https://github.com/0x1oceanlabs/banda/issues/4283)) | [#2993](https://github.com/0x1oceanlabs/banda/issues/2993) |
| **`arc`** | Arc Main, by Roma's choice of 2026-12-12, in three slices: it answers what waits, then it hears, then its place in the window; each with its note first, the second with its ADR, the third with its mock | [#2748](https://github.com/0x1oceanlabs/banda/issues/2748) |
| **`browser`** | beside 1.0: one slice at a time, bugs first | [#2573](https://github.com/0x1oceanlabs/banda/issues/2573) |
| **`terminal`** | no code, put off until 1.0 by Roma on 2026-12-14: it has no lead, and a breakage that cannot wait is the `client` track's | [#3007](https://github.com/0x1oceanlabs/banda/issues/3007) |

- In a track at full strength a slice is closed once it was tried, on two
  machines where it crosses them.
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

- A track's code where the table above says "no code", and a second
  slice at once in `browser`.
- What is not in 1.0: Agents of other makers (A2A), one place for access
  to MCP servers and accounts, traces by OpenTelemetry, shipping a browser's
  tab through the relay, hosting in Banda Cloud. Only the Web trial
  above starts before 1.0.
- New work on the App SDK waits until 1.0 is out, but for three slices
  Roma asked for on 2026-12-23: 0, 1 and 2 of
  [#5313](https://github.com/0x1oceanlabs/banda/issues/5313), an App's
  facts wake a Task, on the `arc` track. Its slices 3 to 6 wait.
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
