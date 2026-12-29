---
status: accepted
date: 2026-12-14
---

# A Question says what it is about, outlives its turn, and is shown by reference

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
what is the Person's to decide reaches the Person whole), principle 2 (text
is the common language: one record, read alike by the window, the CLI and
an Agent) and principle 7 (Banda is an adapter: the same on every
Harness), and story 1. It is the ground of what an Arc does with a
Question (ADR 0185, #2748). It adds to ADR 0058, decision 6 (a Question
docks on the message box)._

A Question was shaped as a permission: "Most often it asks for permission
to run an action" (the glossary). For that, the command is all there is to
know. What Agents ask Roma now is mostly a decision of the product, and he
is asked to choose with nothing to choose by (#2361). It is worst when one
Task retells another's question: the Task that leads asks in its own
words, and what the asker knew is lost on the way (#2682).

Three facts of the code bound the answer:

- **The Harness writes its question.** Claude Code's `AskUserQuestion` has
  a question, answers and a preview for each answer, and no place for what
  it is about; Banda cannot add a parameter to a Harness's tool. Codex
  offers its question tool only in a plan.
- **A Harness's question lives as long as its turn.** `Live` holds the
  Harness's wait, and the Question closes when the turn ends, the process
  goes or the engine restarts. A decision waits for hours and is answered
  from another device.
- **Banda keeps Questions of its own already.** An App asks through
  `asks.rs`, and an Agent's `ask_switch` goes the same road: the Question
  stays open past its turn, and its answer is told to the Agent as the
  Person's message.

Roma chose on 2026-12-14, by question cards in the Task that builds it
(#3409): the scheme below; an Arc that shows another Task's Question and
advises, and does not answer; and what a Question is about folded to two
lines in its card.

_Amended with the main screen (#5716): it is folded to two lines still, and
has no box of its own in the card, where an edge means "press to answer".
Opened, it reads as a reply does, with "Hide context" at its end._

## Decision

1. **Who knows, writes.** The Agent of the Task that has the fork writes
   its Question whole, with Banda's tool `ask` (`agents.ask`): a title,
   what it is about, the answers, its own pick first. Nobody writes it
   again: a Task that leads another, an Arc among them, points at the
   Question and never asks it anew in its own words.

2. **It reads alone.** What it is about is required, and is written for a
   Person who has read nothing else of the Task. It is markdown, as a reply
   is: a table, a picture by its path, a diagram, a formula. One field of
   the Question's record, `about`, kept with it.

3. **It outlives the turn.** A Question asked with `ask` is the engine's
   to keep, as an App's is (`asks.rs`): the Agent ends its turn to wait,
   and the end of the turn, a restart of the engine and a move of the Task
   leave the Question open. A Harness's own questions and permissions stay
   as they are, held by its wait.

4. **Shown by reference.** The Question is one record, in the Thread of
   the Task that asked, written by `questions.rs` alone. Whatever shows it
   reads that record: the Task's own Pane, a toast, an Arc's chat, a phone.
   No copy of it is kept anywhere, and nothing shows it from a retelling.

5. **Only a Person answers, by one door.** `agents.answer`, from wherever
   they look, with the right it needs today (`Decide`). ADR 0185's
   decision 5 stands: an Arc answers no Question. Where the answer is in a
   plan the Person approved, the Arc tells the asker, and the asker takes
   its own Question back; nothing is recorded as the Person's answer that
   the Person did not give.

6. **The answer goes to the asker, as the Person's word.** It starts the
   asking Agent's next turn as their message. Whoever else showed the
   Question hears the fact that it was answered, and is opened no turn by
   it.

## What is not decided here

- **A Harness's own question that takes the reply before it as what it is
  about**: a later slice may fill the same field so.
- **How an Arc's chat shows a Question by reference** and how its reply
  names one: with the Arc's window (ADR 0187, #2742).
  *Decided 2026-12-17 (#3493, central's word on its note):* the reply
  names it with the tool `point`, an entry of the Agent's turn that keeps
  the Question's Project, Task and entry alone (`Body::Message`'s
  `points`, so a window from before reads a line in its place); the
  window reads the Question in its Task and draws it there, answered by
  `agents.answer`.
- **A Question for someone else than the Person**, as a Task that asks the
  Arc that leads it: `send` carries that today (ADR 0166). The record does
  not stand in its way, and nobody asked yet.
- **A Visual inside what a Question is about**, and the Question on a
  phone.

## Slices

1. **The record and the tool** (#3409): `about`, `agents.ask` with its
   tool, the card that shows it folded to two lines with the Agent's pick
   marked, and the skill's words.
2. **An Arc reads a Question whole** (`read`, `tasks`), the asker takes its
   own back, and the skill tells a Task that leads to point and not to
   retell.
3. **A Question in an Arc's chat by reference**, answered there.
4. **A Visual in it, the toast, the phone.**

## Checks that hold it

- The tool's schema requires `about`, and the method refuses an empty one.
- A test that only `questions.rs` and `asks.rs` write a Question's entry.
- The agents engine's architecture test: the new asker is in the
  `questions` context, with no new edge.
- Decision 1's second half, that a Task which leads does not retell, is
  held by the skill's words only: an Agent's prose cannot be checked.
