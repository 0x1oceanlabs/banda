---
status: accepted
date: 2026-12-10
---

# Two Bandas of different versions agree, or say which to update

_It serves [what we build](../what-we-build.md), principle 5 (a network
with no centre) and story 1 (one Banda on every machine): the Person's
machines update at different times, and still work together. It is step
P4-3 of [the refactoring plan](../research/2026-12-07-deep-refactor-plan.md),
track `client` (#2571). It adds to ADR 0014 (the contract) and ADR 0124
(the door), and changes ADR 0171, decision 4 (who calls strictly)._

Banda has one `PROTOCOL`, 1, unmoved since the first commit, and four
places check it by three rules: the engine's own API wants it equal
(`kernel/src/api.rs`), the door takes a range but offers `[1, 1]`
(`kernel/src/devices.rs`), `banda --host` asks whether its own is in the
range (`engine/src/client.rs`), and the window wants it equal
(`client/desktop/src/routes.ts`).

Tried on 2026-12-10 with the two released binaries, Stable 0.2554 and
Dev 0.2680, each in folders of its own, an engine of one and a client of
the other, both ways:

- They agree at `hello` and at the door: both say protocol 1.
- They differ by method, and say nothing of why. Dev has 11 methods
  Stable lacks (`members.*`, `network.quiet`, `workspaces.stood`, …). A
  Dev client asking Stable for one hears
  `invalid: There is no method "members.list".`, with no word of which
  side is older or what to update. Between machines, Dev's carried
  `workspaces.stood` hears the same from Stable, and is sent again for
  seven days.
- No field became required between them: of the 307 methods both have,
  56 differ, 52 only by the right they name and 4 by a new optional
  field.
- Stable lets in a `hello` with new fields beside `protocol: 1`; without
  `protocol` it refuses `forbidden`; with `protocol: 2` it refuses
  `protocol`, "Update Banda", saying neither side. Its `welcome` says its
  version already: `"engine": "banda 0.2554.0"`.

Roma chose, on 2026-12-10: **a new Banda understands the previous Stable
and no older**; **when the Person's own machine is the older one, Banda
says so and offers Update, and does not update by itself**; **the
contract of each Stable is kept as Stable is made, by the release
itself**; and, asked whether an engine refuses a field it does not know
that the window sends, as a role in an invitation, or drops it and runs
the rest as now: **"Отказывать"** (refuse).

## Decision

1. **One range, one rule.** `PROTOCOLS { min, max }` is one constant in
   the kernel, and every end of a connection follows one rule: the newest
   protocol both speak, or none. The engine's API, the door, `banda
   --host` and the window take that rule from the contract, never a rule
   of their own. Apps' own `api` versions are not part of this step.

2. **`hello` says the range and the version, beside the old field.** A
   client says `protocols` and its Banda's version (`banda`) as optional
   fields, and keeps `protocol`, set to its `min`, while it speaks an
   engine that wants it equal: an engine before this decision lets the
   new fields pass and reads `protocol` alone. `welcome` says the
   protocol picked and the engine's version, as it does now.

3. **No common protocol: a refusal that says which to update.** The
   engine refuses with `protocol`, and its words name both versions and
   the older side: _"Banda on arc is 0.2554, older than this window's
   0.2700: update Banda on arc."_ Where the older side is the Person's own
   machine, the window offers Update there (`updates.take`); elsewhere it
   says only the words.

4. **A call the older side does not know is said by the newer side.** A
   method or a parameter an engine does not take is refused `invalid`, as
   now, and from this decision on with `unknown`, the method or the
   parameter by name, beside `code` and `message`; an older client reads
   past it. No new code: an older client could not read one. A client
   that knows from `welcome` that the engine is older, and is refused so,
   says what decision 3 says, with Update where decision 3 gives it. An
   engine from before this decision says no `unknown`; for it, and only
   while it is the previous Stable, the client reads its words
   `There is no method`.

5. **What waits for an older machine holds until it is newer.** A word
   carried to another machine and refused there as decision 4 says is not
   sent again on a timer. It holds until that machine says another
   version at its next `welcome`, and the Person sees it held, with the
   words of decision 3 where they see what is held. _Added 2026-12-15
   (#3048):_ a word held holds back no other. A later one of the same
   key may ask to wait behind it: then it holds as that one does, wakes
   with it and goes after it, and ends as not delivered with it once
   that machine is in the network no more. The kernel holds back none
   that does not ask.

6. **When `PROTOCOL` moves.** `max` rises when a frame on the wire
   changes, or a method, a field or a meaning that a client of the range
   uses is taken away or changed. A new method, or a new optional field,
   moves nothing: decision 4 says it. `min` rises only past the previous
   Stable's `max`.

7. **The previous Stable's contract is kept, and checked.** As a Stable
   is made, the release opens a PR that keeps that Stable's contract, its
   methods and what each takes, as `banda methods --json` says them, and
   lets go of the one before it. The contract's test refuses a change
   that takes away a method of that Stable, makes a field required, or
   changes a type, unless `min` rose past it.

8. **The two binaries are tried together before a Stable.** After each
   release, a workflow that gates no merge runs the previous Stable's
   binary against the new engine and the new binary against the previous
   Stable's engine: they connect, call, and a new method gets the words
   of decision 4. Making a Stable (`scripts/promote.mjs`) refuses a Dev
   whose run is red or missing.

9. **The window calls strictly too.** It says `strict` in its `hello`,
   as `banda call` does: a parameter a method does not take is refused,
   never dropped, and the window says it with decision 4's words. This
   changes ADR 0171, decision 4, where the window alone did not. Tried:
   a session that did not call strictly sent Stable 0.2554
   `network.invite` with a role, and it made a plain invitation, which on
   that version is one for a device of the caller's own, with every
   right; called strictly, it was refused. Stable 0.2554 reads `strict`
   already, so this holds against it from the window's next release, and
   the first Stable that carries roles carries this.

## What it leaves

- Typed facts with a version (P4-4) and one `PersonId` (P3-9) are steps
  of their own.

## Built in

0. Decision 9: the window's `strict`, and its words, before any Stable
   carries roles (#2927).
1. Decision 4 and 5: the `unknown` field, the newer side's words, and
   the carried word that holds.
2. Decisions 1 to 3: the range, `hello`, and the refusal with Update.
3. Decisions 7 and 8: the kept contract, the workflow and the
   promotion's refusal (the release's parts are the `ground` track's),
   and the test of two binaries.
