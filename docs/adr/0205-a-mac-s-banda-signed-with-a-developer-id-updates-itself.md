---
status: accepted
date: 2026-12-20
---

# A Mac's Banda signed with a Developer ID updates itself

_Accepted by Roma on 2026-12-20 ("Принять", on the card of this ADR). It
builds what Roma chose on 2026-11-12, "way 2",
an Apple Developer ID, which ADR 0121 kept for later ("With a Developer
ID, CI signs and notarizes the Mac's app, and it updates itself as the
AppImage does; this goes, and the cask stays for installing"). It is the
new ADR that ADR 0033, decision 6, asks for. It serves
[what we build](../what-we-build.md), principle 1 (the Person is no
developer: no command to type) and 1.0's item 1 (a signed Stable on
macOS, `docs/now.md`)._

## Where it stands

- `release.yml` signs the Mac's app with the Developer ID and notarizes it
  where the environment `release` gives the certificate and the App Store
  Connect key (#4442). It has none yet, so every Mac build is still signed
  ad hoc, as ADR 0033 says.
- Each Mac release already publishes what Electron's updater reads: the
  zip, and `dev-mac.yml` or `latest-mac.yml` beside it.
- The app updates itself through brew (ADR 0121); the cask takes the
  quarantine off the app, since it is not notarized.

## Decision

1. **A signed app updates itself, as the AppImage does.** Banda packed with
   the Developer ID and notarized takes its new version with Electron's
   updater: it downloads the zip that `<feed>-mac.yml` names while Banda
   runs, and Squirrel.Mac swaps the app as Banda quits for Restart.
   Squirrel takes only an app signed as the one that runs. What to take,
   when, and what the Person is told stay `updates`' own, the same on
   each system (ADR 0137), the unseen restart with no window shown too
   (ADR 0121, decision 3).
2. **The app knows how it was signed.** The pack writes into the app
   whether it was signed with the Developer ID, and the updater reads it
   there, not from the system: a signed app takes Squirrel's way, one
   signed ad hoc keeps brew's (ADR 0121). The move is one version: the
   last app signed ad hoc goes to the first signed one by brew, and that
   one updates itself from then on.
3. **The cask stays, for installing.** Once a release is notarized, its
   cask says the app updates itself (`auto_updates true`), so
   `brew upgrade` leaves it to the app, and it takes the quarantine off
   no more: Gatekeeper lets a notarized app open. A release signed ad hoc
   keeps today's cask.
4. **The engine is as it is.** Each machine's engine updates itself
   (ADR 0119). Its bundle takes `banda` and `banda-update` from the packed
   app (`scripts/engine.mjs`), so on a Mac they carry the app's signature.
5. **Until the account signs, nothing changes.** Without the environment's
   secrets every Mac build is signed ad hoc and updates through brew, as
   today. ADR 0121 goes once a signed Stable has updated a Mac by itself.

## Consequences

- A Mac's Banda follows its channel with no brew in the way, as Linux's
  and Windows' do, and macOS keeps what it allowed it: the signature's
  team is the same from one version to the next.
- brew is needed only to install. A Mac whose Banda came from the zip,
  not from brew, updates itself too.
- The Electron the engine runs as Node for some Harnesses' adapters is
  swapped as Banda quits, as on Linux: an Agent that starts in those
  seconds fails to start, and the ones running go on.
- Notarizing adds minutes, sometimes many, to each Mac pack (#4442 gives
  a publishing pack 90).

## How it is tried

- Before the account: the wiring with a throwaway certificate on GitHub's
  macOS runner (#4438), done; Squirrel's swap between two builds signed
  with one throwaway certificate, on `m1pro`.
- With the account: the first signed Dev installed on `m1pro` by brew,
  then its next Dev taken by itself; `spctl --assess` and the "Updated
  from" line say it. The first signed Stable the same way.
