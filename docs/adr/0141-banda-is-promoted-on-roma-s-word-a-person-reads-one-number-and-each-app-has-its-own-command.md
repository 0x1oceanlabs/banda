---
status: accepted
date: 2026-12-01
---

# Banda is promoted on Roma's word, a Person reads one number, and each app has its own command

_It replaces ADR 0092's decision 7 (Banda is promoted once a day), amends
its decisions 5 and 9 and its plan's step 6, and adds the commands' names
to ADR 0033's decision 1. It serves
[what we build](../what-we-build.md): Roma builds Banda in Banda, so the
Banda he works in must not break with the last merge._

Roma, on 2026-12-01 (translated): "I want to move to working in Banda and
develop there. Banda for work and Dev for tests", then, of ADR 0092:
"maybe I was hasty. It needs something short and elegant, clear to
machines and to people", and, taking the recommendations below: "one more
thing for the CLI: `banda` and `banda-dev` in the terminal, so as not to
mix them up."

## Where it stands

- ADR 0092's steps 2 and 3 are in: a pushed tag ships nothing, and each
  app reads its own update source. Its steps 4 to 8 are not. No Stable has
  shipped, and `scripts/promote.mjs` refuses. A Dev is `0.1.0-dev.969`.
- ADR 0092 promotes the newest Dev that is 12 hours old every morning. A
  merge of the evening would be in the Banda Roma works in the next day:
  Banda would be Banda Dev, a night late.
- Its version, `0.1751.0` today, is right for machines: one commit has one
  number in both apps, kept nowhere, and it sorts in every place that
  compares versions. To a Person its `0.` and its `.0` say nothing, and
  the number does not say how old the release is.
- Banda, Banda Dev and a build from a checkout keep their own folders and
  engines (ADR 0033, decision 1). No app puts a command on the Person's
  `PATH`: on Roma's machines `banda-dev` is a script written by hand, and
  `banda` a link to it.

## Decisions

1. **The version is as ADR 0092 says, and a Person reads its number.**
   `MAJOR.N.PATCH` stays what a release, a tag, an updater, a Problem and
   `banda --version` carry. Where a Person reads which Banda this is (the
   bar's popover, Settings, a release's title, the notes), it is written
   without what never changes, with the day of its commit beside it:

   | The version | A Person reads |
   | --- | --- |
   | `0.1751.0` | Banda 1751 · 1 Dec |
   | `0.1763.0` | Banda Dev 1763 · today |
   | `1.123.0`, after the launch | Banda 1.123 · 4 Mar |
   | `1.123.1` | Banda 1.123.1 · 4 Mar |

   One function writes it, from the version and `BANDA_DATE`, and one
   reads it back: a Person may say "1751" to an Agent or to
   `promote.mjs`, and it means `0.1751.0` while MAJOR is 0.

2. **Banda is promoted on Roma's word.** No schedule promotes. Roma works
   a Dev for as long as he likes, then says which one becomes Banda:
   `node scripts/promote.mjs 1751`, run by him or by an Agent he told.
   With no number it refuses and lists the Devs that could be promoted.
   - **Which Dev may be:** one that is published, above the line, not
     withdrawn, with every file attested by a build of main (ADR 0092,
     decisions 8 and 10). Its age is Roma's to judge.
   - **Promoting builds nothing,** as ADR 0092 says: the release becomes
     Banda's, marked Latest, its text gains the PRs merged since the last
     Stable, and the `banda` cask and `banda-bin` take its files.
   - **Not built now:** the morning's run and its second run, `every`,
     and the 12 hours. `.github/release.toml` keeps `major` and `from`.
   - **When people other than Roma install Banda,** a schedule comes back
     by its own decision: the newest Dev that is some days old and past
     every hold. Until then a promotion is a choice, not a clock.

3. **A hold is for the schedule, so it waits with it.** `hold-stable` on
   an issue or a PR (ADR 0092, decision 9) is not built now: with no
   schedule, nothing would read it. `hold-dev` and `withdraw.mjs` (its
   decision 10) are built as written, since a bad Dev is still published
   by every merge.

4. **Each app has its own command, and neither answers to the other's
   name.** In a Person's terminal `banda` is Banda's and `banda-dev` is
   Banda Dev's, each the newest engine copy its own app keeps, acting on
   its own folders. A build from a checkout has no command on `PATH`: a
   trial's is the `banda` in its own folder.
   - **The app puts it there** as it is installed and as it updates: on
     Linux a file in `~/.local/bin`; on a Mac the cask's `binary`; on
     Windows the installer, on the Person's `PATH`. It never writes over a
     file it did not make, and says so in Settings where it could not.
   - **Inside Banda, `banda` is the Banda one is in.** In a Pane's shell
     and an Agent's shell, of any of the three, `banda` reaches the engine
     that runs it, as the Banda skill and every Agent's instructions
     write it (ADR 0012). In Banda Dev's Panes `banda-dev` is there too,
     and is the same program.
   - **`banda --version` names its app first:** `Banda Dev 0.1763.0 (…)`,
     so one line says which of the two answered.

5. **Which Banda it is shows wherever a Person or an Agent meets it.**
   The two already differ in what was checked on 2026-12-01: their names
   (Banda, Banda Dev), folders (`banda`, `banda-dev`), app ids, icons
   (black, orange), engines' services (`banda-engine`,
   `banda-dev-engine`), doors' ports (22632, 22633), release files and
   casks. Four places do not tell them apart yet, and each gets the
   channel's own sign:
   - **The window and its Panes' own windows** are titled "Banda" in
     every channel: the title is the app's name.
   - **The tray and the menu bar** draw one icon for all three: Banda
     Dev's and a checkout's carry a mark in the channel's colour.
   - **A browser and a phone** get one page, named "Banda" with the black
     icon, from every engine: the page's name, its icon and its theme
     colour are the engine's channel's, so two on one home screen differ.
   - **A build from a checkout** wears Banda Dev's orange icon: it gets
     its own, so a trial is never taken for the Dev one works in.

   An Agent learns it the same way a Person does: `banda status` and
   `banda --version` name the app, and the Banda skill says which command
   reaches which Banda.

## Plan

It is ADR 0092's plan from step 4, changed in two places. Each step is
its own PR.

- **Step 4, plain numbers,** as written, with decision 1's two functions
  and the popover's mock.
- **Step 5, every release holds both apps,** as written (5a to 5d).
- **Step 6, the first Stable:** `promote.mjs` as decision 2 says,
  `withdraw.mjs`, the Stable's notes, the `banda` cask and `banda-bin`.
  Tried in a scratch repository first, as ADR 0092 asks. No schedule, no
  `every`, no `hold-stable`.
- **The commands** (decision 4), a step of its own that waits for none:
  Linux first, then the cask, then Windows.
- **The signs** (decision 5), small PRs, the icons shown to Roma first.
- Steps 7 and 8 as written.

## What it costs

- Banda moves only when Roma remembers to move it. The bar of Banda Dev
  may say how far Banda is behind; that is a look, decided with step 4's
  mock.
- A Person who types `banda` in a Pane of Banda Dev reaches Banda Dev.
  The line `banda --version` prints, and the Pane's own header, say so.
