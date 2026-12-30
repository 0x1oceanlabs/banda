# CI

`.github/workflows/ci.yml` runs `scripts/check.sh`'s parts side by side
(`rust` and `ts` apart, `ts` writing itself the checkpoints and the
engine it reads of the Rust; a `build` job building `banda` and
`banda-fake-agent` once as `linux-bins` for the `window`, `door`,
`same-path` and `server` jobs so those seventeen runners install no Rust
and compile nothing (P0-3, #2563); and `window` in eleven shards: six for most of its specs, five for those
that start arc, a second engine, whose tests are slow) on GitHub's own `ubuntu-24.04` runners, free for
a public repository. Each shard takes its tests by their times, which
`ci/window-times.tsv` keeps: Playwright's own shards count tests, and one
took twice another's time. A new test counts 5 seconds until
`ci/window-times.sh <run>` writes the file again from a green run. `door`
runs the specs `client/desktop/playwright.config.ts` lists in
`AT_THE_DOOR` once more, the page at the door of an engine no window
started, in `BANDA_CHROMIUM`'s browser: a second client shows the same.
It has three shards, shared out by the window's times of the same tests,
which stand in for the door's.
One status, `ci`, sums them up. A PR that changes only Markdown at the
repository's top or in `docs/`, or banda.so's own files, passes it
without running them. Any other Markdown runs them: a build or a test
reads a part's `README.md` and the skill's pages (#344). Of the
Markdown it skips, what a test reads is code all the same (`READ`, as
`docs/sharing.md`), and `scripts/skipped.mjs` fails, in `what changed`,
on a read of one that `READ` does not name (#3344). The ruleset requires `ci` and
`not waiting for Roma` (`waits.yml`, which says why).

`site`, `scripts/check.sh site`, checks banda.so (ADR 0128): the format
and lints of `site/`, its types, and its build, with no Rust and no
Electron. It runs when a PR changes the site or what it is built of
(`client/ui`, the tokens, the Mark's kit, the lockfile; the list is
`vercel.json`'s), and on every push to main. A PR that changes only
`site/`, `vercel.json` and docs runs it alone: the other parts skip.

Each job is a VM of its own, 4 CPUs and 16 GB, which GitHub throws away
after it. What a run builds on is only the caches main's runs save
(below): main's `rust` saves the dependencies every Linux part reads,
and each part keeps pnpm's store and Electron's download by the
lockfile. The Ubuntu packages a part needs, `ci/apt.sh` installs: only
those the runner's image lacks (the window's libraries it has), and,
when Ubuntu's mirrors fail, bubblewrap from Debian's archive by a pinned
hash. The window's parts fetch the Chromium a machine runs its Agents'
pages in (`ci/chromium.sh`, by `apps/browser/engine/chromium.json`'s
pin and hash, kept by the pin), and name it in `BANDA_CHROMIUM`: the
specs that need the machine's browser are skipped where none is named.
`ci/Dockerfile` still pins the Node the jobs install. `release.yml`
packs and publishes Banda Dev on the same runners, so nothing runs on
devbox any more (below).

`reviewed` reads a PR's description and its files
(`scripts/reviewed.mjs`): one that changes what Banda does, all but
documents, mocks and tests, says `Review: <level>, …` and
`Simplify: done` (AGENTS.md, "Workflow"), at the level the script asks
of its files; and a slice's PR, a `track:` label and `Closes #n`, says
`Design: #n`, the issue its design note is in; and one that changes what
Banda does says what was tried and what was not, in lines `Tried: …` and
`Not tried: …` (AGENTS.md, "What is in play"). In Claude Code the
repository's `.claude/settings.json` holds more, by the same script and
its list of paths (Roma's choice, #3022): after `/code-review` or
`/simplify` ran as a Skill call, a hook writes the record itself, in the
checkout's git folder (`banda/reviewed.jsonl`); before `gh pr create`,
or `gh pr merge` of the branch's own PR, a hook refuses the call with no
record of a review at its level and of a simplify after it. The script's
head says the hook's limits: a Harness with no such hook, as Codex, is
held by the lines alone, and a record says the skill ran, not that what
it found was fixed. It holds that the
steps are claimed, not that they ran. It reads the description as it is
when it runs: a description put right takes `gh run rerun <run>
--failed` once the run has ended, which runs it and `ci` again, and
nothing else. The skill's topics, `skill/*.md` and `SKILL.md`, are no
documents: Agents are told them. Renovate's
PRs and a fork's skip it.

How long it took, on devbox and here, is in
`docs/research/2026-11-11-ci-devbox-to-github.md`.

## The merge queue

Main has a merge queue since 2026-12-13 (#2797). Before it, two PRs green
apart could merge red together.

- **The queue tests a group.** A PR armed as before
  (`gh pr merge --auto --rebase`) joins it once green. The queue makes
  the group's commit: main with the PRs ahead and this one on top. `ci`
  runs there the parts that what the group changed asks for, as a PR's
  run does. `not waiting for Roma` reads the PR again there, as its
  group's run starts: one labelled `waits-roma` before that fails its
  group. One labelled later is taken out of the queue by hand, on its
  page.
- **While it waits,** `gh pr view` says the PR is queued, and
  `gh run list --event merge_group` shows the groups' runs.
- **If the group fails,** the queue takes the PR out, and it is its
  author's: read the group's run, fix it or wait out a flake, and arm it
  again.
- **The queue's rule is in the ruleset.** It builds five groups at once
  (two until 2026-12-14, when GitHub's runners stopped being the limit):
  a group that fails makes those behind it build again. The central
  session lowers that number, or turns the queue off, if flakes stall it.

## Windows

`ci`'s `windows` part, `scripts/check.sh windows`, lints the workspace for
Windows and builds its tests (ADR 0090, decision 9). It runs on GitHub's
`windows-2025` runner, free for a public repository, whose Visual Studio
has Microsoft's CRT and SDK, with `Swatinem/rust-cache` keeping the
dependencies main's runs built. It runs when a PR changes Rust or what
builds it, and on every push to main; `ci` waits for it.

- It gates merges once it has passed on main: main's green run leaves an
  artifact, `windows-passed-on-main`, kept 90 days, and from then on a
  failure fails the part, and so `ci`. Until then a failure only warns
  and the part stays green, so neither a PR nor main's Dev build
  (`release.yml`) is held up by what main has not passed yet. Each green
  run on main leaves a new one.
- With no cache, as on a PR before main has saved one, `check.sh windows`
  took 4 to 5.5 minutes on `windows-2025`, and the whole job 4.5 to 6
  (2026-11-07). `ci` waits for the slower of it and the other parts. Only
  main's runs save the cache, so a warm run's time shows after main's
  first.
- From Linux, cargo-xwin builds the same (`scripts/check.sh windows`); it
  fetches Microsoft's CRT and SDK on its first run, 1.2 GB. On a laptop's
  20 threads it took 3 minutes with an empty `target/`, 65 s after a
  change to the kernel and 26 s with nothing changed (2026-11-07).
- `.github/workflows/windows.yml` runs the tests on `windows-2025`, on each
  push to main, on PRs that touch Windows code, and by hand
  (`gh workflow run windows --ref <branch>`). It is not a merge gate, and
  each run keeps the `banda.exe` it built. With no cache its tests took
  6.5 minutes (2026-11-07). Each test binary has ten minutes, so a test
  that hangs fails its own binary and the rest still run.
- `.github/workflows/release-windows.yml` packs Banda Dev's installer on
  `windows-2025` (ADR 0090, step 5), by hand
  (`gh workflow run release-windows --ref <branch>`) and on PRs that change
  how it is packed. It installs it, installs it again over a program
  running from its folder, and uninstalls it, then keeps the installer for
  14 days. It starts the app too, which runs its engine from a copy and
  removes old copies, and writes how long the run took to its summary. It
  publishes nothing and is not a merge gate.

## The fence's tests

The fence's tests (`platform/fence`, `engine/tests/fence.rs`) make user,
mount and PID namespaces, which Ubuntu keeps off behind AppArmor: in
`check` they skip, each saying why. `ci`'s `fence` part runs them on
GitHub's `ubuntu-24.04` runner, a VM of the job's own, free for a public
repository. Ubuntu keeps unprivileged user namespaces off there behind
AppArmor, so the job turns them on for itself, installs bubblewrap, and
runs the tests with `BANDA_FENCE_TESTS=all`: every test runs, and one that
would skip fails the part. As `windows`, it runs when a PR changes Rust or
what builds it, and on every push to main; `ci` waits for it. With no
cache the job took about 2 minutes (2026-11-07).

## The server test

`ci`'s `server` part, `ci/server.sh target/debug`, starts `banda serve`
in a plain container, `ci/Dockerfile`'s Ubuntu as it is: no D-Bus,
display, keyring, systemd or window, no git and no Node, and a user with
no login (P2-1, #2568). It drives it by the protocol as a script does:
`projects.create`, `agents.send` to the fake agent, `follow` until the
turn ends, the Task's reply, and `banda stop`. The job's summary lists
what the engine logged there as warnings and errors, so what a server
lacks is seen on every run; the parts of a server that come later
(a profile of modules, the door from outside the container) prove
themselves here. It is the ground of
[`docs/team-server.md`](../docs/team-server.md), how a team puts Banda
on its own server. It runs when a PR changes Rust or what builds it, and
on every push to main; `ci` waits for it. The Ubuntu comes by its digest
from Amazon's or Google's copy of Docker's official images, and from
Docker Hub only where neither gives it. Where docker has no daemon it
runs with podman; `BANDA_SERVER_IMAGE` names another image, for
programs built against a newer glibc than that Ubuntu's, as
`docker.io/library/archlinux` on an Arch machine.

The part then runs the Node a release carries (`scripts/node.mjs`) in the
same bare Ubuntu, with `scripts/bare.sh`: a pin that needs a library Ubuntu
does not bring fails there (#5387).

## The same-path test

`client/desktop/e2e/same-path.spec.ts` checks that what the window does
for another machine's Project ends at that machine's files (ADR 0106, law
3). Its fake machine "arc" (`e2e/arc.ts`) runs everything of its own in a
mount namespace, with bwrap, where arc's own home is mounted over a
throwaway home in the test's folder that stands in for this machine's:
one path names arc's `who.txt`, which says "arc", for arc, and this
machine's, which says "mac", for the window, as `~/code/banda` does on
two machines. A window that reads its own file for arc's then reads "mac"
and fails. Its link is 40 ms away a round trip, and can go into a black
hole, which drops what it carries with no reset.

`check` leaves user namespaces off, so there the window shards
run the spec with arc's files only in arc's own folders: a window that
asks this machine's engine for them finds nothing, but a whole path read
from this machine's disk still finds arc's file. `ci`'s `same-path` part
runs it with the namespace on GitHub's `ubuntu-24.04` runner, which turns
unprivileged user namespaces on as `fence` does, and with
`BANDA_SAME_PATH=require`, which fails the part where bwrap makes no
namespace. It builds only the engine and the fake agent, and the window,
and runs when a PR changes any code, and on every push to main; `ci`
waits for it. More of the window's tests move to it slice by slice, a
spec of `e2e/remote-*.spec.ts` each, which the part names as its step
turns its road on: `remote-panes.spec.ts`, arc's Panes, a new tile on
arc and an act arc does not run (step 1a), and arc's Thread restored as
the window starts again while arc is away (step 1a″);
`remote-terminal.spec.ts`, arc's terminal: keys, its size, a link, and a
shell found again once arc is back (step 1b), Ended as Banda restarts on
arc, and a program there that holds no update here (step 1d), and a path
it prints opening arc's file (step 3c);
`remote-run.spec.ts`, a reply's Run and a sign-in on arc, and Run
refused while arc is away (step 1c);
`remote-git.spec.ts`, arc's Diff, its card, a refused Commit and a push
cut off (step 2a);
`remote-bytes.spec.ts`, this machine's pictures, PDFs, videos and pages
through the relay to its engine, beside arc's at the same path (step 4b);
`remote-files.spec.ts`, arc's Files: its tree, an edit saved to arc, the
Trash and Undo, a refused drag, a held arc (step 3b), and a reply's
paths and links (step 3c).
Here,
outside CI, the spec requires the namespace where `unshare -Ur true`
works, as the fence's tests do; `BANDA_SAME_PATH=off` runs it as
`check`'s shards do.

## The themes' shots

`client/desktop/e2e/themes.spec.ts` shoots each built-in theme in all
four, light and dark, solid and over glass, and compares each shot with
the one kept in `client/desktop/e2e/shots/` (ADR 0100, decision 4). The
glass is made of `e2e/backdrop.png`, white, mid grey and black side by
side, not a real wallpaper. In Banda's own theme, solid, light and dark,
it shoots two pages more: `@banda/ui`'s elements in rows
(`client/ui/src/testing/elements.tsx`, drawn for this picture alone and
in no Banda), and the window at work: a Task that asks, one that works,
a Question and the details beside it. Fonts and their rendering differ
machine to machine, so the shots are the window shards' own: only in CI
does the spec compare, and elsewhere it puts each look in
`test-results/themes/` for eyes.

A change that means to show fails the spec, and its shard uploads what
it shot. `scripts/bless-shots.sh <run id>` keeps those shots in
`e2e/shots/`; look at them before you commit them. The pull request then
shows each picture before and after under *Files changed*. A new look,
with no shot yet, goes the same way.

## macOS

`.github/workflows/macos.yml` runs the Rust tests on GitHub's `macos-15`
runner, free for a public repository. It is not a merge gate.

- A PR's run tests the crates with code of their own for macOS
  (`git grep -l 'target_os = "macos"'`) and the kernel, whose file
  watching is FSEvents there. It runs when one of them, the adapters the
  engine's tests start, the workspace's manifests or the toolchain
  changes. A crate that gains macOS code goes into both its path filter
  and its `-p` list.
- On main, a push that changes Rust tests the whole workspace. A
  started run finishes, and a newer push waits as the one pending run,
  taking the place of any pending before it. So main has one macOS run
  at a time, under the five macOS jobs GitHub runs at once for the
  organization (#3193).
- By hand: `gh workflow run macos.yml --ref <branch>`, the whole
  workspace.

## The last Stable, both ways

`.github/workflows/two-way.yml` runs `ci/two-way.sh` (ADR 0183, decision
8): the last Stable's `banda`, from its release, serves and this commit's
calls it, then the other way. No method of the Stable's may be gone;
each way a session opens and a Project's Tasks are listed; and a method
the Stable's engine lacks is refused with words that say which Banda to
update. It runs on
each push to main and on a PR that changes the kernel, the engine, an
App, the platform or the generated contract. It is not a merge gate:
`scripts/promote.mjs` refuses a Dev whose run is not green at its
commit, and `scripts/due.mjs` proposes none.

- A Dev from before the workflow, or one whose run is missing, gets its
  run by hand: `gh workflow run two-way.yml --ref v<version>`, which
  promote counts at that commit alone.
- A run says the Stable it tried against; promote does not yet check it
  is today's, so a Stable promoted since a Dev's run is no check of it
  against that Dev: run it again by hand.
- By hand, with both `banda`s, the new one built with `BANDA_VERSION`
  above the old: `ci/two-way.sh <folder of the new> <folder of the old>`.

## Flaky tests

A test that fails now and then on the same code is no reason to run a
job again: that hides what must be fixed (#2563).

- **The quarantine.** `ci/quarantine.txt` lists the flaky tests, each with
  its issue labelled `flaky`. Every part of `scripts/check.sh` leaves them
  out; `scripts/check.sh quarantine` runs them alone, and so does the
  `check (quarantine)` job on every PR and push, which gates no merge.
  When only quarantined tests failed, the job stays green and says how
  many in a warning, `ci`'s summary naming them; it is red only when
  something else broke, a build or a setup, and that reaches no `ci`
  either. The list only falls: `what changed` refuses a
  PR that lengthens it, as it does any list marked `list: <name>`
  ([`scripts/lists.mjs`](../scripts/lists.mjs)), but by a commit's
  trailer `List-Raise: quarantine, <Roma's word>`. A fix takes its test
  off the list and closes its issue.
- **Rust's tests** run with `--no-fail-fast`, and those that failed by
  name run once more. One that passes then is a flake: the run says so in
  a warning, `A flaky test`, and stays green. A crash, a doctest or a test
  that fails twice fails the part.
- **The window's tests** keep Playwright's one retry on CI
  (`client/desktop/playwright.config.ts`); the report names a test that
  passed on it as flaky.
- **Which tests.** Each part of `check` writes the tests that failed or
  passed only on their retry (`scripts/check.sh`'s `BANDA_REPORT`; the
  window's from Playwright's JSON report, `ci/playwright-report.mjs`), and
  `ci`'s summary lists them with file and line: the failed ones, the
  flaky ones, from which the next flakes are found, and the quarantine's
  red ones, which gate no merge.
  A failed test is an error annotation on its line too.
- **What a check keeps** (traces, numbers, that list) is no part of its
  result: where GitHub's storage breaks off, the step is red and the check
  stays as its tests left it (`scripts/artifacts.test.mjs`).

## The watch

`.github/workflows/watch.yml` runs `ci/watch.sh` every half hour, for
what GitHub leaves undone (#2563):

- An armed PR that is red, conflicting, or green and still unmerged for
  over an hour gets one comment that says so, and Banda wakes its Task.
  Green and unmerged is GitHub's own miss, which arming it again mends;
  the watch does not arm it itself, as a merge by the workflow's token
  starts no workflow on main.
- A run that failed to start in the last three hours starts again, once.
- While `main` is red, one open issue, "main is red", names the tests
  that failed there; it closes once `main` is green.
- On Mondays, the lists raised on `main` in the week before, by their
  commits' `List-Raise:` trailers, go to Roma in one issue labelled
  `waits-roma`.
- While the relay's certificate is under 20 days from its end, one open
  issue on `track:cloud` says so.
- While `https://relay.banda.so/healthz` does not answer, one open issue
  on `track:cloud` says so; it closes once the relay answers.

`ci/watch.sh --dry-run` says what it would do, and does nothing.

## Caches

GitHub keeps 50 GB of Actions caches for the repository (10 GB until
2026-12-14; the limit is set on the enterprise, the organization and the
repository, and what is kept above 10 GB is paid for by the GB), and past
that deletes those used least lately, main's too. The tests'
`Swatinem/rust-cache` entries (`macos-test`, `windows-test`,
`windows-check`, and `linux`, which `check`'s `rust` saves and every
Linux part reads) are saved only from main (`save-if`), and a PR's run
reads main's. `release-linux` is the release build's, saved only by a
Dev's own pack, which a PR's pack reads. pnpm's store and Electron's download are one entry per
lockfile (`pnpm-…`), which the first run on a new lock saves.

`.github/workflows/cache-prune.yml` runs each day and keeps, of each
family of keys, the newest entry main saved; it deletes the rest, main's
older entries and every PR's or branch's. A family is a key without its
hashes, commits and run ids (every `-` part of 8 or more hex digits), so
a job that saves a cache names it for itself (`shared-key`). To see what
it would delete, and delete nothing:
`gh workflow run cache-prune.yml -f dry_run=true`.

## A fork's PR

A PR whose branch is in a fork is not checked at all (ADR 0038, decision 4):
Roma decides what comes in, and reads it before any of it runs here.

- `ci.yml` skips every check on it, and its `ci` fails, so it cannot be
  merged as it is. `release.yml` packs no fork's PR.
- To take it, Roma reads it, pushes its commits to a branch here
  (`gh pr checkout <n>`, then `git push origin HEAD:<kind>/<slug>`) and opens
  a PR of that branch. CI runs there, and the commits keep their author.
  Roma merges that PR by hand: no agent arms auto-merge on someone else's
  commits.
- A fork's PR runs its own copy of the workflows and could undo all that.
  On GitHub's runners it gets what GitHub gives every fork: a VM of its
  own, a read-only token, no secrets, and no cache it could leave for
  main's runs.

## A tag

Nothing in `release.yml` starts on a tag, and a run by hand publishes
nothing, so a tag pushed by hand ships nothing (ADR 0092, step 2).

## Both apps in a release

Each run of `release.yml` packs Banda Dev and Banda from the one commit,
at the one version, in pack jobs side by side (ADR 0092, decision 8 and
step 5b): six packs, each app in `client/desktop/dist/<channel>/`. Banda
Dev's Linux files make the release, in `publish (Linux)`. Only the
publish jobs may write: a pack runs the packed commit's own scripts, a
PR's too, with a token that reads (#348). Then `publish (Banda)` adds
Banda's files of all three systems once every pack has passed. A release
then holds `banda-dev-<version>-…` with `dev-linux.yml`, `dev-mac.yml`,
`dev.yml` and `dev-engine-<os>.yml`, and `banda-<version>-…` with
`latest-linux.yml`, `latest-mac.yml`, `latest.yml` and
`latest-engine-<os>.yml`. Each app reads only its own update file, which
must name only its own files, and Banda takes no prerelease, so neither
takes the other's. Banda's pack that fails reddens the run and leaves the
release without Banda's files; the Dev's own files are out all the same.

The Linux pack also runs what it packed in the server test's bare Ubuntu
(`scripts/bare.sh`), before it is published: the engine bundle's Node and
the AppImage's, each with Claude Code's adapter.

Each publish job first has GitHub attest its files (ADR 0092, step 5d),
so a file that could not be attested is not published. The attestation
names the workflow, its run and main's head as the run began, which may
be past the packed commit: that one is in the run's `which Banda`.

## A Stable

Banda is a Dev promoted each morning by `due.yml` (ADR 0194, below), or
at once on Roma's word (ADR 0141): `node scripts/promote.mjs 1781`, with `--dry-run` to check
all of it and see what it would do. It builds nothing and moves no tag.
It refuses a Dev that is not out, one below the Stable that is out or the
`banda` cask, one from before Banda told a Stable by its tag (1781), one
that lacks any of Banda's update files or a file one names, one whose
Mac zip is not the one its update file names, and one with a file that no
attestation by `release.yml` on main names, so any from before 5779.
Then the release is titled
`Banda 1781 · 2 Dec`, loses its prerelease mark and is marked Latest,
which is how Banda finds it, its notes name the PRs since the Stable
before, and the `banda` cask in the tap takes its zip. The release stays
a Dev for Banda Dev, which takes every release. Promoting the Stable that
is out again finishes a run that stopped.

Before it changes anything, it says what `tests (Windows)` and `macos`
said at the Dev's commit, with each run's address: neither is a merge
gate, so a Dev can be out with one red. Where a newer push cancelled
the run there, it names the first that finished on a later commit,
within a day; where none ran there, as `macos` runs only when its paths
change, the newest that finished on an earlier one. Nor can it stop a
promotion: whether a red run holds is Roma's word (#2663).

`.github/workflows/due.yml` promotes one each morning by itself (ADR
0194, #3110): `scripts/due.mjs` takes the newest Dev out 12 hours or
more, above the Stable, with `ci`, `tests (Windows)`, `macos` and
`two-way` green at its commit and promote's dry run whole, and promotes
it with `--cask-to`; `ci/tap.sh` pushes that cask with `TAP_KEY`, as
`release.yml` pushes a Dev's. An open issue or PR labelled `hold-stable`
holds it, and none is promoted that day. `node scripts/due.mjs
--dry-run` names the Dev it would take and changes nothing. A release
run deletes the Devs past the last 20 only once they are 36 hours old, so
the morning finds one 12 hours out. Promote
prints the Stable's hand list before it changes anything: the `Not
tried:` lines of the PRs it takes, by track (`scripts/untried.mjs`,
#3455). The run writes what due.mjs printed into its summary. `node scripts/untried.mjs` reads what
the next Stable would take, from the Stable that is out up to the
newest Dev. The workflow's second
job, `fallbacks outlived`, runs `scripts/fallbacks.mjs`: code that reads
an older Stable's form is marked `fallback: Stable <version>`, and the
job is red once the Stable is above it, until the fallback goes (#3387).

`node scripts/withdraw.mjs 1781 "<why>"` takes a bad release back (ADR
0092, decision 10): it deletes that release and every one above it, on
Roma's yes, and keeps their tags. It puts Latest on the Stable before,
which GitHub does not do by itself; the casks stay, and an issue labelled
`hold-stable` and `hold-dev` says why: the morning's promotion reads
`hold-stable`, and no Dev's publish reads `hold-dev` yet, nor refuses a tag that has no release (ADR 0092, step 5a): the next merge is
a Dev all the same, and a withdrawn commit's release run is not run
again. Both scripts are tried in a scratch repository, with `--repo` and
`--tap`.

## devbox's runners

Nothing runs on devbox's runners any more: `ci.yml` moved to GitHub's
runners first, and `release.yml`'s `which Banda` and Linux pack after it,
before devbox was installed again (2026-11-11) without them. A Dev is
built from nothing each time; the dependencies come from the
`release-linux` cache.

What was the runners' is still here until it is removed: `ci/compose.yaml`,
`ci/devbox.sh`, `ci/entrypoint.sh`, `ci/job-started.sh` and `ci/target.sh`.
`ci/Dockerfile` stays while it pins the Node every job installs.

devbox's AppArmor profile that lets a checkout's Electron sandbox, which
the window's tests and trials need there, is written by devbox's own
setup: `setup/1-system.sh` in 0x1ocean/devbox-setup.
