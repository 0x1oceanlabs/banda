---
status: accepted
date: 2026-12-07
---

# An issue reaches Banda without a GitHub account

_It serves [what we build](../what-we-build.md), principle 2 and "Code
and work": Banda is for people who do not write code too, and what their
Agents find must still reach Banda. It amends ADR 0039, decisions 3 and
4, and builds on ADR 0160._

Roma, on 2026-12-07 (translated): "issues are sent in the course of the
conversation, and it is great: an Agent found something, saw it, and sent
it at once. One thing: if the Person is not on GitHub, they will not open
an issue. Maybe it can go through PostHog." Asked in the chat the same
day: a triage Agent files what comes that way on GitHub (A); Send needs
no sharing turned on (yes); the Person learns no issue's number (no).

## Where it stands

An Agent drafts an issue; its Person reads the card and presses Send
(ADR 0039, decision 3; ADR 0160). `problems.send_issue` files it with
the Person's `gh`, or GitHub's API with their token; without either it
answers GitHub's page for the browser, filled in. A Person with no GitHub
account stops there, and the draft is lost.

## Decisions

1. **Without GitHub, Send gives the issue to Banda's team, through
   PostHog.** When neither `gh` nor the token files it, the problems
   module says so in a fact, `issue.handed`, with the title, the body,
   the fingerprint and the issue it comments on; the `sharing` module
   hears it, keeps it, and sends it as an event, `issue`, as it sends
   `$exception` (ADR 0039, decision 8). The card then says it went to
   Banda's team. A Banda that never sends (a checkout, CI, the tests,
   `BANDA_SHARING=0`) answers GitHub's page as before.

2. **Send is the yes.** An `issue` goes whether "Send problem reports"
   or "Send usage counts" is on or not: the Person read it and pressed
   Send. It goes with a random ID of its own, never the one sharing
   keeps, and PostHog keeps no profile of a person, as for every event.
   "Sent by Banda" shows it, as it shows every event.

3. **A triage Agent files it on GitHub.** An Agent of Banda's team reads
   the `issue` events that came, looks for each among Banda's issues
   (`find_issues`), and comments on the one that says it already or
   files a new one, leaving out what is spam. PostHog's token is public:
   anyone can send an `issue`, so nothing goes to the repository
   unread.

4. **The Person learns no number.** With no account they could not
   follow it; the card says it went to Banda's team, and the issue is
   Banda's to file. A number may come back later, with Banda Cloud's
   sign-in.

## Consequences

- `sharing` sends a third event, `issue`, and `docs/sharing.md` lists
  it; it is the first that goes with nothing turned on, as the Person
  pressed Send for it.
- What the Person sends this way is read by Banda's team before it is
  public, and filed in its own words where it was the Agent's.
- A Person with `gh` signed in files the issue as before, under their
  own name.

## Steps

1. **The road**: `issue.handed`, the `issue` event, the card's word.
2. **The triage Agent**: how it reads the events, and when it runs.
