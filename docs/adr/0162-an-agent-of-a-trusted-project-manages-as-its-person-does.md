---
status: accepted
date: 2026-12-06
---

# An Agent of a trusted Project manages as its Person does

_It serves [what we build](../what-we-build.md), principle 2: whatever
the Person does with a button, an Agent does with the same call. It
changes ADR 0083, decisions 2 and 3, for a trusted Project, and the
kernel's rule in `kernel/src/access.rs`._

Roma, on 2026-12-06 (translated): "if I trust the Agent, it must be able
to change the settings. I am against the Person leaving the chat to go
into some settings and dig through menus. I want everything to work
through Agents." He said it after an Agent asked him twice, in one Task,
to do by hand what it could not: switch Settings → Projects → banda →
New Tasks → Copy, and delete a Task it had started for a test.

## Where it stands

`access::decide` gives an Agent the rights `Read` and `Write` of its
Project's work, and refuses it `Manage` ("An Agent may not change the
Project itself"), `Decide` and `Run`. Its pass is walled to its own
Project (ADR 0083, decision 2). So an Agent can change Banda's own
settings through the engine (`settings_set`, `keys_bind`), yet not its
Project's settings, a Task's deletion, a Copy, or another Project.

A Project is trusted or not, by the Person's gesture alone (ADR 0083,
decision 5). Trust today says only what a Harness loads from the
Project's folder, and that its Agents get the Person's GitHub token.

## Decision

Roma's choices of 2026-12-06, asked in the chat:

1. **In a trusted Project, an Agent has `Manage`.** It changes what the
   Person changes: the Project's settings (what new Tasks start in,
   its name), its Tasks (archive, delete, move), its Copies, its
   Agents. A Project not trusted stays as today: its Agents read and
   write its work, and manage nothing.
2. **Its reach is all the Person's Projects.** An Agent of a trusted
   Project may make, change and remove any Project of its Person, as
   the Person may. Its pass names its own Project still: what it does
   with no Project named acts there, and a call names another to reach
   it. This lifts decision 2's wall, for an Agent of a trusted Project
   only.
3. **Trust stays the Person's, and so does answering a Question.**
   Making a Project trusted or not trusted is a gesture on one of the
   Person's devices, never an Agent's call: the one thing that widens an
   Agent's rights is not the Agent's to do. A Question an Agent asked the
   Person, the Person answers (`Decide`; Roma, 2026-12-06, the same
   chat: "no, a Question is answered by the Person").
4. **What an Agent changes names it.** A change it makes is recorded as
   its, with its Agent and Task, as every record is (principle 1). The
   window shows a setting an Agent changed as it shows the Person's,
   with no prompt.

### Roma's word on the Quiet, 2026-12-10

An Agent's pass could not reach its Person's Quiet (ADR 0181): it is
the machine's, past the wall, so an Agent asked to hush the bell sent
its Person to a menu. Roma said yes to the road (#2771):

5. **An Agent sets its Person's Quiet, as they do with the bell.** It
   reads theirs from any Project, and sets it (`network.quiet`,
   `Manage`) where they trust its Project; never another Person's: the
   kernel says whose (`Call::own`), the Person who started its Task.
   Their Quiet then goes where it goes when they set it themselves: the
   network's log for the owner, this machine and the team's machines
   their own engine carries it to for a member (ADR 0181, decision 5).
   _Amended 2026-12-18 (accepted by Roma, 2026-12-18):_ it sets it only from a
   Task none but that Person wrote to; one another Person wrote to
   reads it and is refused the change (`Members::own_to`).

### Roma's word on names and moves, 2026-12-10

An Agent asked to mark the Tasks it leads with a sign in their titles
was refused ("Only a Person renames a Task", ADR 0077, decision 2): it
wrote a script, and Roma pressed Run on it, the detour this ADR was
written against (#2929). Asked which of the things only a Person does
an Agent of a trusted Project may do too, Roma answered, verbatim:
«Имя и перенос» ("The name and the move").

6. **An Agent of a trusted Project renames a Task.** It names any Task
   of its Person as they do, recorded as its change (decision 4); the
   window shows the name as it always does, with no prompt. Not
   trusted, it renames none.
7. **An Agent of a trusted Project moves a Task.** It moves one to
   another Project, on this machine or another, cancels such a move, and
   copies a file from another machine, as the Person does. Moving a
   Task to another account stays the Person's: the Agent asks them for
   it (`ask_switch`, #2866). _Amended 2026-12-11 (Roma's call, "put it
   off", by the lead's card):_ an Agent moves a Task to another Project
   of **this** machine. A move to another machine is put off: the Agent
   is refused and asks its Person in words. On today's roads the other
   machine expects only a guest the Person's device asked for, the
   move's carrier stands there as the machine's owner, and a carried
   command takes no trust, so `Manage` is refused to it (#2929).
8. **The method's right says it, and nothing else does.** Each of these
   methods needs `Manage`, so the kernel's one rule (`access::decide`)
   lets an Agent of a trusted Project call it and refuses one of a
   Project not trusted, in its one sentence. No handler asks whether
   its caller is an Agent. _Amended 2026-12-11:_ but for the steps of a
   move to another machine (`to_machine.rs`, `moving.rs` and the git
   App's `folder.rs`), which still ask whether it is a Person, and go
   with the move that is put off (decision 7). The list
   `agent-asked-by-hand` in `kernel/tests/architecture.rs` names each
   handler that still asks, and only falls. The rest of what only a Person does stays
   so: what they saw of a Task, how freely an Agent acts, trust,
   membership and answering a Question. Someday, and a Later that goes
   on by itself, are not decided here: they are a turn by time (#2748).

## Not decided here

- **Proposals** (ADR 0083, decision 3): what an Agent writes into the
  Person's data, as a key line or an MCP server of the host's, still
  reaches the Person as a Call to accept, until Roma says otherwise.
- **`Run`**: an Agent runs programs through its Harness, as now.

## Plan

1. `access::decide` takes whether the caller's Project is trusted:
   `Manage` for an Agent there. Its test lists each right for an Agent
   in a trusted Project and in one not trusted.
2. The pass of an Agent of a trusted Project may name another Project
   in a call; the kernel's Project wall test says so.
3. Each `Manage` method an Agent needs has its tool or its `banda call`
   (a Project's settings, deleting a Task), and the Banda skill says
   that the Agent does it, and never sends its Person to a menu.
