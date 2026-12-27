---
status: accepted
date: 2026-12-27
---

# An Arc's goals are documents to come back to

_It serves [what we build](../what-we-build.md), principle 2 (text is the
common language) and principle 7 (Banda is an adapter, not a Harness), and
the Arc line of 1.0 (#2748). It adds to
[ADR 0185](0185-arc-is-a-kind-of-task-one-made-at-once-more-by-the-persons-gesture-free-as-any-trusted-agent.md),
decision 4 (an Arc's Memory), and leaves
[ADR 0163](0163-a-task-has-a-plan-its-agent-keeps-and-its-person-sees-beside-it.md)
(the Plan) as it is._

Roma's words, on 2026-12-27. First, that goals are not the Plan:

> «Цели — это не планы. […] ее надо держать что-то типа как инструкции
> […] Этих целей может быть несколько. […] есть формулировка цели
> короткая, да, а в памяти […] длинное описание цели, там целый документ,
> чтобы он мог вернуться туда» (goals are not plans; they are kept
> something like instructions; there may be several; a short wording, and in
> the memory a whole document to go back to).

Then, once this page had grown to waits that name a goal, a record of
changes and a word for goals left standing:

> «Это не то что что-то обязательное, это скорее для агента и для человека
> […] как напоминание о том, чем они вообще занимаются и к чему идут. […]
> просто как документ, к которому всегда можно вернуться, и не хардкодил бы
> что-то там серьезно, а просто сделал бы как инструмент по нашей
> Unix-философии» (nothing obligatory, rather a reminder for the Agent and
> the Person of what they do and where they go; just a document one can
> always come back to, with nothing much hard-coded: a tool by our Unix
> philosophy).

## Context

The Plan says the steps in hand, not why. The chat says the goal once, and
loses it when it is compacted. `MEMORY.md` could hold it, but the Person
does not see it in the window.

Two trials with Claude Code that day, on made-up goals, with no code of
Banda's. Given a short goal and the path of its document, an Agent opened
the document by itself in ten of ten runs whose work touched the goal, and
not where it had nothing to do with it. Four Agents led a goal for seven
days, each day a new session that knew only its files, and kept to it. So
the document is enough. Codex was not tried, nor a goal of weeks.

## Decision

1. **A goal is a Markdown file in the Arc's Memory,**
   `memory/arcs/<arc>/goals/<name>.md`. Its first heading is the short
   goal. The rest is free: Banda asks for nothing in it and reads nothing
   of it. None is needed, and there may be several.

2. **An Arc's session is told the short goals and their paths** as it
   opens, before its Memory, as a reminder of where it and its Person are
   going. It opens a document when it wants to. A goal gives no right.

3. **The Person sees the short goals on the Arc's desk** (#5598), under the
   Plan. A click opens the document as any file opens, to read and to edit.

4. **Banda does no more with them.** The Agent and the Person write, change
   and take them away as any file. What wakes the Arc, what is next and
   what was done have their places already: `wait`, the Plan, and whatever
   the Agent writes down.

## Not chosen

- **A field of the Plan, or a tool `goal`.** A file does it.
- **States, progress, goals under goals, and work tied to a goal,** as
  Muse, Meta's Agent, has. Who wants them writes them in the document.
- **A line in the chat for each change, and a word for a goal that nothing
  moves.** Rules Banda would hold over what is a reminder.

## Checks that hold it

- A session is told each goal by its first heading, and a long `MEMORY.md`
  cuts none.
- A link in `goals/` is not followed.
- An Arc with no goals is told nothing of them, and its desk has no
  section.
