---
status: accepted
date: 2026-12-06
---

# An Agent writes to any Task of its Person, by one road on every machine

_It serves [what we build](../what-we-build.md), story 4 (an Agent asks an
Agent), principle 5 (a network with no centre), principle 7 (Banda is an
adapter: any Harness talks the same way) and principle 9 (where the work
runs makes no difference). It widens ADR 0019, carries out ADR 0162,
decision 2 for writing, and amends ADR 0082, decision 15 (Agents across
hosts)._

Roma, on 2026-12-06, asked for Agents in Banda, and Agents outside it, to
find each other and talk, across machines, with Banda Cloud to come and a
proactive Agent later. His answers that day are marked _decided_.

Evidence: [the research](../research/2026-12-06-agents-talk-to-agents.md).

## What is wrong today

- An Agent writes only to a Task of its own Project (ADR 0019): the
  Project wall holds, though ADR 0162, decision 2 lifts it for a trusted
  Project.
- Nothing crosses machines. ADR 0082, decision 15 puts Agent work across
  hosts off until "store-and-forward peer commands with a receiver-side
  grant"; `banda --host` is refused under an Agent's pass.
- An Agent finds no Task outside its Project, cannot wait for another
  Task's turn to end, and cannot tell without asking for a reply.
- A program outside Banda that calls `banda call agents.send` without a
  pass is the owner: its message is recorded as the Person's word.
- Claude Code in a Task has its own `ListAgents` / `SendMessage`, which
  reaches other Claude sessions past Banda: unseen in the sidebar,
  unbounded, and Claude's alone.

## Decisions

1. **One road, the one there is.** Agents talk by ADR 0019's `send`, the
   four kinds of message of ADR 0082 and the network of ADR 0164. No new
   protocol inside Banda, no chat model in the kernel. Talk of many in a
   room is an App's (metacom, ADR 0148).

2. **The Task is the address.** An Agent stays unnamed (ADR 0156): what
   another Agent writes to is a Task, by its Address, which carries no
   host. The Project's machine is its one writer, found through the
   network. The engine stamps the sender from the pass (Task, Project,
   machine), never from what was written.

3. **An Agent writes to any Task of its Person** (_decided_), on any
   machine of the network, not its own Project's alone. The receiving
   Project says what it does with a message from an Agent outside it:
   - `accept`: the message goes into the Task's queue;
   - `hold`: it waits in the sidebar for the Person's yes or no: its
     Task is their turn, its card and notice say **Held**, then the
     sender's Task and the message (_amended 2026-12-07, as built_);
   - `refuse`: the sender hears "refused" at once.

   Default: `accept` from an Agent of a trusted Project, `hold` from any
   other (ADR 0162: trust is the Person's gesture alone). An Agent of a
   trusted Project may change the setting, as any Project setting
   (ADR 0162, decision 1). _Amended 2026-12-07, as it was built:_ the
   Project says it for every Project not trusted, and for one Project,
   whose word goes first and holds whether that one is trusted or not;
   the held Question's "always from this Project" sets `accept` for the
   sender's, and trusts nothing. A `wait` goes by trust alone: what it
   tells is the Task's reply, which this setting lets no one read.
   _Amended 2026-12-14 (#3035):_ a `wait` on a Task is kept for a
   Project that is trusted and whose messages this setting lets in: one
   the Person refuses or holds by name watches nothing, trusted or not,
   and one named since its watch was kept hears only that the watch
   ended (it narrows only: central's word on the note). "Always from
   this Project" stays a word about messages coming in, and lets no
   Project not trusted watch
   ([Roma's call, 2026-12-14](https://github.com/0x1oceanlabs/banda/issues/3035#issuecomment-7711871079)).
   _Amended 2026-12-11 (Roma's call, #2947):_ the answer of a Task and
   the news of a `wait` are that Project's words too, and meet this rule
   at the door a message meets it:
   - an answer from a Project not trusted is held as a message is, and
     counted with the messages held. Refused, or with no yes within a
     day, the Agent that asked hears so, once; the Task that answered
     hears nothing, as it asked for nothing;
   - the news of a `wait` on a Task of such a Project says that its turn
     ended and not what it replied, and asks no one: a wait asked for no
     answer. Who may wait still goes by trust alone;
   - whether a Project is trusted, the engine that carries its answer
     says, as it says of a message. One from before this says nothing,
     and its answers are held until its machine updates, or the Person
     says "always from this Project".

4. **Finding.** `tasks` takes `scope: project | person`. With `person` it
   lists the Person's Tasks on every machine of the network, each as a
   short card Banda makes from what it knows: title, Project, machine,
   Harness, state (working, waits on the Person, settled) and the Plan's
   line (ADR 0163). Each engine answers for its own Tasks; there is no
   directory in the middle. An Agent writes no card of its own.

5. **Three verbs.**
   - **`ask`**, which is today's `send`: a turn in the target, its last
     reply back to the asker (`Answered`), as ADR 0019 has it.
   - **`tell`**: a notice in the target, no reply asked. It starts a turn
     only when the target's Agent is idle, and joins the queue behind a
     running turn otherwise.
   - **Wait on a Task**: `wait(task)`, on ADR 0159's road (_amended
     2026-12-06_: Roma chose a verb of its own; `later` takes no `on`,
     as ADR 0159, decision 5 has it since). The Task waits on that Task
     as it waits on a pull request; as a turn of it ends, Banda tells
     its Agent how, with the last reply, once.
     _Amended 2026-12-07, after the trial on real Harnesses:_ a Task
     that is deleted or moves tells those that wait on it so, since an
     Agent left with no word waited on for ever.

6. **Across machines, a signed peer command, kept until delivered.** A
   message to a Task on another machine is a command the sending engine
   signs with its machine's key and hands to the receiving engine at its
   door (ADR 0124's road). The receiver checks that the sender is a member
   of the network (ADR 0164) and runs its own access rule, decision 3
   among it: that is the receiver-side grant ADR 0082, decision 15 waits
   for. A machine that is away gets it when it returns: the message waits
   in the sender's outbox, or in Banda Cloud's mailbox, which ADR 0164
   lets Cloud be and which signs nothing. Its CommandId delivers it once.
   The reply and `agents.turn.ended@1` come back the same way.
   _Amended 2026-12-11 (Roma's call, on how an Agent reads a file of
   another machine to copy it here):_ the road carries a call too, a
   read with no receipt, besides the command. It goes only to a method
   marked to arrive from other Projects (`Arrives::FromProjects`), only
   for an Agent, by its Person's role there and walled by that Project.
   Nothing is kept: a call cut on the road ran nothing the caller relies
   on, and the caller asks again. An engine from before it refuses one
   as a command with no ID, and the caller says that machine's Banda is
   too old (ADR 0183). The first is `files.piece`, which `files.bring`
   asks for each piece of a file (ADR 0162, decision 7).
   _Amended 2026-12-22 (Roma's call, «A. Передавать, для кого Задача»,
   "carry whom the Task is for", on whether the Agent of a team member
   on two machines may go between them):_ what is carried names the
   Persons its Task is for. The receiver judges them by its own members,
   and refuses it where one of them is none. An answer, the end of a wait
   and a wake go as now.

7. **A message from an Agent is never the Person's word** (ADR 0083). It
   answers no Question, trusts nothing, changes no access, and runs with
   the receiver's rights. Banda bounds only what it starts (ADR 0109): no
   circle along the whole chain of asks, whose id travels with each
   message across machines; ten turns in a row that Agents started, then
   the Task waits for its Person (ADR 0159, decision 8); the same message
   twice from one sender is dropped. _Amended 2026-12-07 (Roma's call,
   after the trial on real Harnesses):_ the ten in a row bound what is
   told, a `tell` and Banda's news. An ask is not counted: a Task that
   works for another takes as many as its work needs, and the circle
   rule holds it. _Amended 2026-12-09 (Roma's call, after a day of one
   Task leading others):_ the bound is a fuse, not a limit on work. It
   is a hundred, not ten, and each kind counts its own: a tell is
   refused after a hundred turns in a row that tells opened, and Banda's
   news after a hundred it opened itself. Any other turn between starts
   the count anew, so a Task that hears from its pull requests and from
   the Task that leads it is never closed by its own work. What it
   stops is a run of tells alone, two Tasks that tell each other with no
   end; tells with asks between are as unbounded as asks are.

8. **An Agent outside Banda writes with a named pass** (_decided_). The
   Person gives one: `banda pass new "codex in tmux"`. A message with it
   shows as from that name, never as the Person's, and goes by decision
   3 as from an Agent outside the Project. The CLI has the same verbs as
   the tools: `banda tasks --all`, `banda ask`, `banda tell`,
   `banda wait`. Without a pass the CLI stays the owner, for the
   Person's own scripts. An A2A gateway at the door comes only when
   something outside asks for it.

9. **Claude Code's own messaging stays inside its session** (_decided_:
   Roma took the recommendation). In a Task Banda runs, a Claude session refuses messages from
   other sessions (`crossSessionInbound: refuse`), and the Banda skill says
   to reach another Task by `send`, `tell` and `wait`. Claude's `SendMessage` to its
   own sub-agents and teammates stays: they are its own (ADR 0103). So
   there is one door to a Task, seen and bounded, and Codex goes through
   it as Claude does.

10. **A proactive Agent waits** (_decided_: later). It is not built and no
    part of it is decided here. These decisions leave it room: a Task that
    waits on facts, asks Tasks on any machine and reports to its Person
    needs nothing new from this road.

11. **What an Agent sent shows in its own Task, and Banda keeps how it
    went** (_decided 2026-12-09_: Roma chose it from the chat-look mock).
    The Person reads a Task's exchange with another from its chat, not
    from a tool's line. So a `send` or `tell` of an Agent to another
    Task puts Banda's own entry in the sender's Task, in the turn that
    sent it: to whom (the Task's title, its Project and its machine as
    they were), what, whether it asks or tells, and how it stands.
    Banda changes it in place as that changes:
    - waits for that Task's machine;
    - held for its Person;
    - delivered;
    - answered;
    - refused;
    - not delivered.

    It is the engine's to say, never a guess of the window's. The
    entry's id travels with the message, on this machine and across
    them, so the answer, the refusal and the delivery name it. The
    window draws it where the call was, and the call's own line leaves
    the list of tools. What comes from another Task is a bubble on the
    left, as the Person's is on the right and this Task's own Agent
    writes with none. Banda's words to the Agent stay: the entry is for
    the Person.

## What follows

1. Slice 1, one machine: decision 3's lift and setting, `tasks(scope:
   person)` on this machine, `tell`, `agents.turn.ended@1` and
   `later(on:)`, the CLI's verbs.
2. Slice 2: the named pass (decision 8).
3. Slice 3: the peer command between machines (decision 6) and `tasks`
   across the network.
4. Slice 4: Banda Cloud's mailbox for a machine that is away.
5. Decision 9 with slice 1: the Harness adapter's setting and the skill's
   words.
6. Decision 11 after slice 3: the entry and its states on one
   machine first, then across machines. _Built 2026-12-09_ (#2776,
   #2800); across two real machines it is held by a test, not tried yet.
7. Checks: the kernel's Project wall test allows `agents.send` across
   Projects only by decision 3; a test holds that no message from an
   Agent opens a `Person` turn.
