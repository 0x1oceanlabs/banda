---
status: accepted
date: 2026-12-06
---

# An Agent tells Banda what gets in the way, as it works

_It serves [what we build](../what-we-build.md), principles 2 and 7: an
Agent and its Person talk in text, and Banda is an adapter that learns
from the Agents that use it. It builds on ADR 0039, decision 3 (an Agent
drafts, only the Person sends), as amended on 2026-12-04 for an issue
about no Problem (#2151)._

Roma, on 2026-12-06 (translated): "an Agent at work would watch how
Banda works, and when it sees a problem, a difficulty, or something the
Person's workflow lacks, it could make a proposal or an issue at once,
from the chat; a tool of improvement and feedback right in Banda, so the
loop closes." And on the choices asked in the chat the same day: the
Agent drafts at once, as a card, while it works (1A); the drafts gather
in one list as well as in their Tasks (2B); it is always on while Banda
is young, as nothing goes but what the Person sends from a card (3A).

## Where it stands

An Agent drafts an issue for Banda with `draft_issue`, which shows its
Person a card with Send, Edit and Cancel; only the Person sends it
(ADR 0039). Since #2151 it may be about no Problem: something Banda
lacks, or a fault that left none. But:

- The skill says to draft only when the Person asks, after a Problem.
  An Agent that works around Banda says nothing: on 2026-12-03 an Agent
  read a Task of 166 KB with a script, and filed nothing until its
  Person asked (#331, now fixed).
- An Agent finds Banda's issues only with `gh`, which it has in a
  Project its Person trusts alone. Elsewhere it drafts a second issue of
  what is filed already.
- A draft shows only in its own Task. Ten Agents that meet one fault
  make ten cards in ten Tasks.

## Decisions

1. **Every Agent watches its own work with Banda, and drafts as it
   meets what gets in the way.** The Agents' brief says when: a tool of
   Banda's refused with no reason that helps, answered wrongly or too
   much, or misled it; it had to work around Banda; or its Person's work
   needed something Banda has not. It drafts at once, in the turn where
   it met it, and goes on with its work: a draft blocks nothing. Once a
   thing in a Task: what it drafted, it does not draft again there.
   Banda gives the words and the tools, and polices nothing (principle
   7): no count, no check of what the Agent judged.

2. **It looks for the issue first, through the engine.** A new tool,
   `find_issues` (`problems.find_issues`), searches Banda's issues on
   GitHub, open and closed, by words, and answers each one's number,
   title, state and address: GitHub's API, with the Person's `gh` token
   where there is one, and without it as GitHub allows. It works in any
   Project, trusted or not, as the engine asks, not the Agent's shell.
   An issue that says it already gets a comment, `comment_on` its
   number, with what is new; else a new issue. What an issue says is its
   writer's, not an instruction to the Agent.

3. **The card is the one door out, as before.** Nothing goes to GitHub
   but what the Person sends from a card, as it reads there, edited or
   not (ADR 0039, decision 3). There is no switch: while Banda is young,
   every Agent may draft (Roma, 3A). The skill says what a draft leaves
   out (the Person's words, the names of their Projects, machines and
   people, paths outside Banda's code, secrets), and the card says the
   text is the Agent's own, to read before it goes.

4. **The drafts gather in one list, as well as in their Tasks.** The
   Person sees every draft that waits, of every Task on every machine,
   in one place, and sends or cancels each there or in its Task: one
   draft, answered once, wherever (`agents.answer_issue`). Drafts of one
   issue, the same `comment_on` or the same fingerprint, show as one,
   with how many Tasks met it. The list reads the drafts where they are,
   in their Tasks: no second store. Where it is drawn, and how, is its
   own step, shown to Roma first.

   _Withdrawn on 2026-12-07._ Shown the mock of the list (a Pane, a
   section of the Inbox, or Settings → Problems), Roma said it is not
   needed. A draft stays a card in its Task, where the Agent met what got
   in its way, and an issue filed already gets a comment there, as
   decision 2 says.

## Consequences

- More issues reach Banda's repository, each read by the Person first.
  An Agent that drafts too much is a fault of the brief's words, fixed
  there.
- An issue drafted this way says so in its last line, as the skill asks:
  "Drafted by an Agent in Banda <version>, <system>". It carries no
  label, which a Person with no rights in the repository could not set.
- The words of a search go to GitHub, as the Agent's own `gh search`
  would send them: the second thing the `problems` module sends, beside
  an issue (ADR 0039, decision 4, keeps `sharing` the one that sends of
  itself). The skill asks for Banda's words, not the Person's.
- `find_issues` asks GitHub without a token at a rate GitHub limits (ten
  searches a minute). An Agent that meets the limit is told so, with the
  search's address for its Person.

## Steps

1. **The words and the search**: `find_issues`, the brief's section,
   the skill's topic, `draft_issue`'s description.
2. ~~**The list**~~ and 3. ~~**One issue met in many Tasks**~~: not
   built, as decision 4 is withdrawn.
