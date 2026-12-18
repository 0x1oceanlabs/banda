---
status: accepted
date: 2026-12-14
---

# Banda is promoted by itself each morning, from the newest Dev that held

_It amends ADR 0141's decision 2 (its "No schedule promotes" and "Not
built now: the morning's run" go), replaces its decision 3, and amends
ADR 0092's decision 9. It serves [what we build](../what-we-build.md): Roma builds Banda in
Banda, and the Banda he works in should come to him fresh without his
asking, while it still never breaks with the last merge._

Roma, on 2026-12-14 (translated): "I work on Stable and click Dev
[…] either move the work to Dev, or make my Stable update once a day and
the Stable by hand?" Of the three roads put to him (work in Dev, a Stable
promoted by itself each day, three channels), he took the second.

## Where it stands

- A Stable comes only when Roma remembers to ask for one: 13 promotions in
  ten days, each by an Agent of the Task he writes to, each the same
  steps.
- Those steps are mechanical, and the scheduled `stable due`
  (`.github/workflows/due.yml`, #3110) already does all but the last: it
  names the newest Dev out a day or more with `ci`, `tests (Windows)`,
  `macos` and `two-way` green at its commit and promote's dry run whole,
  and opens an issue for Roma's yes.
- Banda Dev takes every merge, some sixty a day; working in it means an
  engine restart many times an hour.
- Roma is Banda's one Person for now.

## Decisions

1. **The scheduled run promotes.** Each night (`17 2 * * *` UTC; `41 6` until 2026-12-18)
   `scripts/due.mjs` promotes, by `scripts/promote.mjs`, the newest Dev
   that is out, above the Stable, published 12 hours ago or more, with
   `ci`, `tests (Windows)`, `macos` and `two-way` green at its commit
   (as `saidAt` reads them) and promote's dry run whole. With none, there
   is no Stable that day. The 12 hours put the day's merges until the
   evening in the next morning's Stable.
2. **A hold stops it.** An open issue or PR labelled `hold-stable` holds
   every scheduled promotion until it closes (ADR 0092, decision 9, now
   read). `withdraw.mjs` opens one, as it did.
3. **Roma's word still promotes.** `node scripts/promote.mjs <number>`, by
   Roma or an Agent he told, promotes any Dev that may be, at any hour, as
   ADR 0141 says, and the morning run then goes on from it.
4. **One way into the tap.** The run's token writes only this
   repository, so promote writes the cask into a file (`--cask-to`) and
   `ci/tap.sh` pushes it with the tap's deploy key, `TAP_KEY`, as
   `release.yml` pushes a Dev's. It never writes a cask below the one
   there. A morning that finds the `banda` cask below the Stable writes
   the Stable's again first, so a push that failed is finished the next
   day, or at once by running the workflow again.
5. **A Stable for others waits for them.** When people other than Roma
   install Banda, how they take a Stable (the same each morning, or one
   promoted by hand) is a decision of its own: a setting of the one app,
   not a third one.

## What it costs

- A Dev that is green yet bad reaches Roma the next morning, unless he
  holds it: `hold-stable` on an issue, or `withdraw.mjs` once it is out.
- The issue `stable-due` and its yes go.
