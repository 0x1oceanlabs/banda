---
status: accepted
date: 2026-12-05
---

# Memory is the Person's, in files, and the Agent stays unnamed

_It serves [what we build](../what-we-build.md), principles 1, 2, 3 and
7: every record names who made it, what is kept is in files a Person
and an Agent can both read, everything is an App, and Banda is an
adapter, not a Harness. It keeps ADR 0006, decision 4 (an Agent has no
name or settings of its own) and says what carries over instead. It
touches ADR 0046 (a Task in No Project), ADR 0032 (what an Agent sees
of other Projects) and ADR 0078 (a Task moves between Harnesses)._

Roma, on 2026-12-05 (translated), of what Banda is for here: "memory is
portable and exportable and not tied to a vendor." And of this ADR,
read in Russian the same day: "I accept it, with the explicit questions
we have not decided yet; that does not keep us from building." The
decisions below are accepted. The questions under "Not decided here"
stay open, and each needs its own word before its part is built.

Evidence: [the research](../research/2026-12-05-memory-that-is-the-persons.md).

## Where it stands

- A Person who had talked with one assistant for four months asked Roma
  how not to lose it. All it is made of is in a vendor's account: the
  chats, the memory, the instructions, the voice.
- In Banda a Task in No Project remembers nothing: its Harness keys
  memory to the Task's own dated folder (ADR 0046). A Task moved to
  another Project keeps its talk and not that Project's memory. A
  repository moved to a new path leaves its memory under the old one.
- Each Harness's memory is read by that Harness alone. Claude Code
  keeps a folder per repository, written by the Agent; Codex keeps one
  per machine, written by a background job. A Task moved to another
  Harness (ADR 0078) keeps its history and loses what the first one
  learned.
- No workspace over other Agents keeps a memory (T3 Code, Herdr,
  Conductor). A memory that outlives the Harness can only be kept above
  it.
- Banda keeps no memory, and its instructions (`platform/skill/BRIEF.md`)
  say nothing of one, nor where the Task is (issue #2202).

Two ways were weighed:

- **The named Agent comes back**: an entity with a name, a manner and a
  memory of its own. It is what that Person asked for. It also brings
  back what ADR 0006 took out, something to create and configure before
  any work, tied in practice to the Harness that holds it.
- **What carries over is the Person's, in files.** The Agent stays the
  AI at work in one Task. What it should know next time is text the
  Person owns, and any Agent on any Harness reads it.

The second. What that Person fears to lose is then a folder of theirs,
and the Harness under it can change.

## Decisions

1. **Memory is files of the Person's.** Markdown with a short
   frontmatter, read without Banda (principle 2). Taking it out is
   copying a folder. There is no format made for carrying it: the one
   that was, Letta's `.af`, its maker withdrew. "Memory" goes into the
   glossary; _avoid_: knowledge base, context, notes (a note is on a
   path, ADR 0063).

2. **The Agent stays unnamed.** ADR 0006's decision 4 stands. What goes
   from Task to Task is Memory, not an Agent.

3. **Memory is not keyed to a path.** A Project's is keyed to the
   Project's id, the Person's to the Person. Moving a folder, moving a
   Task to another Project, a Copy (ADR 0145) or another Harness loses
   none of it.

4. **Two reaches, and a wall between them.**
   - A Task in a Project reads that Project's Memory.
   - It reads the Person's Memory only where the Person allowed it, as
     with other Projects' Panes (ADR 0032). The default is no: a
     Project may one day be shared (principle 8), and leaks across
     contexts grow as memory grows.
   - A Task in No Project reads the Person's.

5. **At a Task's start an Agent gets an index, not the Memory.** A few
   lines: what there is and where to look; it reads the rest when the
   work calls for it. The same text says where the Task is. It goes by
   the MCP server's instructions, as `BRIEF.md` does today, or by ACP's
   `systemPrompt` in append mode where the Harness takes it.

6. **Every record says who wrote it and from what.** The author, a
   Person or an Agent with its Task (principle 1), and the source: the
   Person's words, a file, a web page. What an Agent wrote down after
   reading the web must not read as what the Person said: that is how
   the known poisonings of memory worked.

7. **Banda leaves a Harness's own memory alone** (principle 7). It does
   not read, sync or switch it off; its instructions say where a thing
   meant to last should go. Reading a Harness's memory in is a later
   decision, a converter a Harness.

8. **Memory is an App, `memory`.** Its actions are the same for an
   Agent, the Person and `banda call` (principle 3), and its data is
   durable as any App's (ADR 0085).

9. **A manner is a file in Memory that a Task may start with.** How to
   speak and work with this Person: rules, shared words, and examples
   of real exchanges. Unlike the index it is given whole, since it must
   hold from the first word. The file has a name; the Agent has none.
   It carries what was said and agreed. It does not carry a model's
   character or a voice, which are the vendor's.

## Consequences

- A change of Harness or vendor does not erase what an Agent knew of
  the Person and the Project.
- Two memories stand side by side in a Project, the Harness's and
  Banda's, and the same thing may be written twice. Decision 7 accepts
  that rather than police a Harness.
- Memory can be stale or poisoned, and an Agent will act on it. The
  Person sees what an Agent read from Memory in a Task, as they see a
  tool call.
- The Person's Memory crosses the wall between Projects that ADR 0046
  and ADR 0032 keep. Decision 4's default leaves the wall where it is
  until the Person opens it.
- A named Agent does not come back. If Rooms come (ADR 0001, decision
  10), this is the place to start from.

## Not decided here

- How the Person's Memory reaches their other machines (principles 5
  and 9).
- Who prunes what is stale, and when. A safe shape is known: a pass in
  a copy, a diff the Person reads, a fact marked as no longer true and
  not deleted. OceanDB's Dreamer is of this kind.
- The frontmatter of a record, beyond author, source and date.

## Steps

1. **The words at the start.** `BRIEF.md` says where the Task is, and,
   until `memory` exists, that a Task in No Project keeps nothing.
2. **The road.** Whether Banda's adapters pass ACP's `systemPrompt`.
3. **`memory`, a Project's reach:** the files, the actions, the index.
4. **The Person's reach,** and the Person's switch for a Task in a
   Project (decision 4).
5. **A manner** (decision 9), with a mock of how a Task starts with
   one.
