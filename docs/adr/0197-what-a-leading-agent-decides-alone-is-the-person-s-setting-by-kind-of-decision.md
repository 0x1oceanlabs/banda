---
status: proposed
date: 2026-12-15
---

# What a leading Agent decides alone is the Person's setting, by kind of decision

**What it sets, in plain words.** For each kind of decision, the Person
says what an Agent that works for them does: **ask first**, **tell
after**, or **decide alone**. With no setting, an Agent decides alone:
Banda holds nothing back by itself. The values Roma would set for
himself are below.

| Kind of decision | What it covers | Default, for every Person | Roma's own |
| --- | --- | --- | --- |
| What shows in the window | A new screen, a new behaviour, new words, or variants to choose from | decide alone | ask first |
| What is hard to undo | A format kept on disk, a protocol, a border, a release or promotion, deleting data | decide alone | ask first |
| What costs money | A paid service, a plan, a purchase | decide alone | ask first |
| A list's rise | A check's list or ceiling raised (`List-Raise`) | decide alone | ask first |
| The order of work | What comes first, inside a plan the Person approved | decide alone | tell after |
| New work | A feature or a track outside the approved plan | decide alone | ask first |
| What goes out | What people outside read: an issue or PR elsewhere, a message, a post | decide alone | ask first |

_It serves [what we build](../what-we-build.md), principle 1 (three
actors: the Person, the Agent and the machine; only the Person's gesture
acts as the Person) and story 1 (one Banda on every machine), through the
Arc line of 1.0 (#2748): rail 7 of #3444, issue #3450._

**Who chose.** These choices are central's, not Roma's. On 2026-12-15 the
central session asked Roma on a card, with this set as the first option.
He answered "а что лучше выбрать? хз" and gave no choice of his own, so
central took the Arc lead's picks. Roma decides by accepting this ADR,
or not.

## Context

Which decisions a leading Agent makes itself and which it brings to its
Person is today held in that Agent's notes and judgement. The central
session that led Roma's tracks on 2026-12-14 made some thirty such calls
in a day, by its own memory files (#3444, rail 7). No check reads them,
and another Agent in the same role would draw the line elsewhere.

Roma said twice that Banda sets no bounds of its own on an Agent: on
2026-11-11 (ADR 0109), and on 2026-12-12 for the Arc's mandate ("полную
свободу, а ограничивает пусть человек настройками", ADR 0185). So this is
not a bound Banda adds, and ADR 0109 stands as it is. It is the Person's own line, written once where every
Agent of theirs reads it.

## Decision

1. **Seven kinds of decision.** Those in the table above, each with a
   name a setting keys it by: `window`, `undo`, `money`, `lists`,
   `order`, `new-work`, `outward`. The card offered six; "work" is two
   kinds here, as Roma's own values for it differ: the order inside an
   approved plan, and new work outside it. A decision of two kinds takes
   the stricter value. A kind is added by amending this ADR.

2. **Three values.**
   - `ask` (ask first): the Agent brings the choice to its Person before
     it acts, with a question card (ADR 0191), or to the Agent that
     leads it, which brings it on.
   - `tell` (tell after): the Agent acts, and says what it did where its
     Person reads it.
   - `alone` (decide alone): the Agent acts.

   With no setting, every kind is `alone`. Banda holds nothing back by
   itself (ADR 0185, the mandate).

3. **The Person's, one for all their Projects.** It is a table
   `mandate` in `agents.toml`, beside the Person's own words
   (`instructions`, ADR 0165, decision 4), with a key per kind. Only the
   Person changes it: an Agent is refused with the file's reason (ADR
   0083; `person.rs`), even in a trusted Project, so no Agent widens its
   own mandate. It is drawn in Settings as a row per kind. A Project's
   own table, for a team's Project, is added when a team asks. The
   format leaves room for it: a table keyed by kind can stand in a
   Project's settings too, over the Person's.

4. **Told to an Agent as its session opens, and held by its words.**
   Banda's text for a session (ADR 0165, decision 3) says the Person's
   mandate, a line per kind that is not `alone`, after where the Task is.
   A Person with no setting is told nothing of it. It is told to every
   Agent of the Person's, as a lead is often an ordinary Task and not an
   Arc. A session that runs keeps what it was told; its next one is told
   the change.

   Banda does not enforce it: no call is refused for it. A Harness acts
   on its own tools, and Banda cannot tell from an act which kind of
   decision it is. What holds it is the Agent's words, as with the
   Person's `instructions`.

5. **A repository's checks keep their own marks.** The checks that ask
   for the Person's word in Banda's repository (`waits-roma`,
   `List-Raise`) read no setting: `ci` runs where no Person's settings
   are. They keep their trailers and labels. The Person's word they cite
   is a record once rail 2 of #3444 makes one.

## Consequences

- An Agent that works for Roma reads his line once, from Banda, not from
  a memory file of its own. Another Agent in the same role draws it the
  same.
- A new Person sees no change: every kind is `alone`, and their Agents
  are told nothing new.
- It is held by words alone. An Agent that ignores its mandate is not
  stopped. That is the same as the Person's `instructions` today, and it
  is why rail 2's record of the Person's word matters.
- `agents.toml` is a file of each machine (ADR 0101). The mandate goes to
  the Person's other machines the way `instructions` does, and no other
  way.

## Not built

Nothing. Its slices:

1. The `mandate` table in `agents.toml`, refused to an Agent, and its
   rows in Settings (a mock first).
2. Its lines in Banda's text for a session.
3. The central session's own notes on what goes to Roma replaced by it.
