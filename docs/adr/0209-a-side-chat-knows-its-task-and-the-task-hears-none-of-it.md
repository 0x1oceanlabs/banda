---
status: accepted
date: 2026-12-21
---

# A side chat knows its Task, and the Task hears none of it

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
the Person, the Agent and the machine): the Person decides, so they must
understand what they are asked. It amends
[ADR 0034](0034-development-is-modules-in-panes-beside-the-thread-as-in-t3-code.md),
decision 10, which named a side chat and was never built. Its plan is
#4909._

A Person asked by a Task often does not have its context at hand: the
Question comes hours later, among others. To ask back, they write into the
Task. That uses the turn that waits for the answer, and leaves the
explanation in the work's own conversation for good. An Agent that knows
the Task and is not at its work can explain it apart.

Roma chose on 2026-12-21, each by a Question:

- Where it is: **a tab beside the main chat** («Вкладка рядом с чатом»).
- Whether it may change files: **when he asks it to** («Да, когда я
  прошу»).
- What comes back to the Task: **an outcome, by a button** («Итог по
  кнопке»): it goes into his answer or his message, which he edits and
  sends.

## Decision

1. **A side chat is a fork of its Task's session** (ADR 0027) at the last
   ended turn, even while the next runs. During the first turn or just
   after a clear it starts with an empty session. The Person can discuss
   a live Question in either case. It reads the card's words without
   defaults, secret fields or answers. Only the Person can decide a permission.
   The conversation stays in the side chat. None of the Task's entries is
   copied, so nothing is found twice and no Question stands twice. The
   digest of ADR 0034 is not made: the session itself carries what the
   Task knows.

   When the Harness cannot fork, or there is no session or named reply to
   fork at, the side chat opens a new session (#5006). It takes the same
   bounded selection of entries as a move between Harnesses (ADR 0078),
   through the recorded turn. They are background for the conversation.
   Its Agent never resumes the Task's session.

2. **It is no Task of the Project's.** Its Thread names its Task
   (`side_of`), and by that one mark no list, count, card or Arc has it.
   What it asks its Person, as leave to run a command, stands with its
   Task's Questions, named "Side chat", so it never waits unseen behind a
   closed tab.

3. **One stays while its Task does.** Asked for again, the latest is
   opened while the Task went no further than it knows; after that a new
   one is made. A side chat has none of its own.

4. **Its Agent is told where it is with each message,** not by its system
   prompt: answer, read and search, do not go on with the Task's work,
   and change files only when the Person asks there. The system prompt
   stays the Task's, so the fork reads the prompt cache the Task wrote.
   These are words and no fence: its mode and its rights are the Task's.
   Banda sets no bound of its own (ADR 0109).

   As agreed with the outcome button on 2026-12-21 (#4909), a turn that
   changed files leaves **one notice** in the Task (#5003). The Agent
   reads it with the next message. It names the files changed by completed
   tool calls, or how many when their names do not fit.
   The notice starts no turn and answers no Question.

5. **It goes with its Task.** A Task is deleted with its side chats, once
   they rest. All its side chats travel with it to another Project
   (#5015) or machine (#5026). If a tab changes during the move, the
   original group stays. A copy that has gone on also stays. A tab still
   waiting to fork can go with the session its Task takes. When a session
   cannot travel, the tab uses the history in decision 1.

   Two machines must agree to carry the whole group before moving it
   (ADR 0125). One move has one acknowledgement, one Copy where the Task
   needs one, and one record of the landing for the whole group. Only the
   Task receives the Person's words for the move.

## What it costs

A fork reads the Task's whole history, as the Task's own next message
does: from the prompt cache while it is warm, and anew once it is cold.
Measured on 2026-12-21 with Claude Code 2.1.353 on a session of 79,000
tokens, by its CLI: 79,286 tokens read from the cache and 36 written, where
the Task's next message read 79,250 and wrote 37. Codex and a cold cache
were not measured.

## What was not taken

- **A Harness's own side question,** as Claude Code's `/btw`: it has no
  tools, so it cannot look a thing up, its adapter does not offer it, and
  Codex has another.
- **A copy of the Task with its entries,** as Fork makes: the Person reads
  the Task beside it, and each search and Question would come twice.
- **A generated digest** would need a separate model call. Where a fork
  is unavailable, the window can rely on the engine's existing selection
  of entries from the log.
