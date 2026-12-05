---
status: accepted
date: 2026-12-04
---

# The engines carry a Task's move, and the window may close

_Proposed on 2026-12-03, accepted by Roma on 2026-12-04 with the
three calls below. It is slice SE11 of story 1, "one
Banda on every machine" ([what we build](../what-we-build.md), principle
9), and the ADR that ADR 0124 named for it. Code is cited from main at
`fd26ef9`. The code says Thread where the glossary says Task._

Roma, on 2026-11-11 (translated): "on the laptop I can throw a Thread
over to the server and close the laptop, and the task goes on."

**Where it stands.**

- **The window carries a move** (ADR 0116, decision 4;
  `apps/agents/pane/src/list/carry.ts`). It packs the Task on its
  machine, reads the artefact in pieces of base64 through its page, and
  writes each to the other machine. "No engine talks to another"
  (`apps/agents/engine/src/to_machine.rs`).
- **The window holds the wait too.** A Task at work moves when its turn
  ends, while the window that was asked stays open
  (`apps/agents/pane/src/list/moving.tsx`). Closed before, nothing moves.
  So Roma's sentence holds only for a Task at rest.
- **Two builds learn that they differ at the very end**: the other
  machine refuses as it unpacks, after everything was carried.
- **A machine has a door, and a key** (ADR 0124). Each engine proves its
  host key at its door, and lets in the devices paired with it, each by a
  key of its own. A machine says where its door is reached
  (`platform/devices/engine/src/served.rs`).
- **The CLI already reaches another machine's door from Rust**, as a
  device, through the tailnet or `ssh -W` (`engine/src/there.rs`,
  `engine/src/client.rs`).
- **Within one machine** a Task moves to another Project at once, and
  only at rest (`agents.move_thread`): a third behaviour.

## Decision

1. **A move is a job of the Task's engine.** The Person asks once, in any
   window or on any device, and that device has no more to do: it may
   close, sleep or lose its link. The engine of the Task's machine packs,
   carries, has the other machine unpack, and lets the Task leave. The
   steps and their order are ADR 0116's, decision 4, with what it carries
   and what it refuses. Only the carrier changes.

2. **The job waits for the Task's rest, and the engine holds that
   wait.**
   - A Task at work moves when its turn ends, with every window closed.
   - "Stop and move now" stops the turn first, as Stop does, then moves.
   - A message that waits behind that turn goes with the Task, and gets
     its turn where the Task went, before the words written for the move
     (Roma, 2026-12-05). It arrives behind a held queue, which is let go
     once the Task left where it was: if that word is lost, its Person
     lets it go there. A queue they had stopped stays held.
   - The job is kept on disk. An engine that restarts goes on with it:
     it waits again, or carries again from the start, as ADR 0116 lets a
     move that was cut short be moved again.
   - One job for a Task at a time. The Person cancels it until the other
     machine unpacks; from then on it goes through, as now.
   - A job that cannot go on says why in the Task, as its line, and
     ends: the Task stays where it was, whole.

3. **Within a machine it is the same job.** A move to another Project of
   the same machine waits for rest in the engine too, and "Stop and move
   now" is offered there too. `agents.move_thread` stays as the step the
   job takes when both Projects are this engine's.

4. **The Task's engine comes to the other machine's door as a guest,
   for this one move.** No secret travels, and no machine is paired with
   another for good.
   - The device the Person asks from tells the other machine to expect
     the move: `devices.expect {key, project}`, with the host key of the
     Task's machine, which that device has pinned. It needs the Person
     there, as pairing does. The answer says the device the guest is
     there, where that machine's door is reached, and its host key.
   - The door then lets that key in as a **guest**: it says `hello` as
     any device does, as the device that answer named, and proves the key (ADR 0124's handshake,
     unchanged). A guest's session acts as the Person who expected it,
     and may call only what a move needs, in that one Project: take a
     piece, unpack the folder's work, unpack the Task, give it back,
     send the Person's message along, and say that it leaves. A module
     marks those lines `guest` in its table of methods, and the kernel
     refuses a guest every other, every stream and every log.
   - A guest is let in until its move ended, and a day at most. It is
     kept in the machine's state, so a Task that works for hours still
     arrives. `banda devices list` shows it, and the Person removes it as
     a device.
   - The Task's engine checks the other machine's host key at that
     door, as every client does. A door that proves another key is
     refused, and nothing is sent.

5. **It takes the route it has.** The Task's engine tries the doors the
   other machine said (the tailnet's), then its own ssh to that machine,
   where its `hosts.toml` names it, as the CLI's `--host` does. With
   neither, the move is refused before anything is packed, in words that
   name both machines and what to set up. The device that asked is never
   a route: it may be gone.

6. **The two machines agree before anything is packed.** The Task's
   engine asks the other machine's shape at its door as the job starts,
   and compares it with its own. One that differs refuses then, and names the machine to
   update. The check at unpack stays, as the last guard.

7. **The Person's message goes with the job.** "Move and go on" hands
   the message to the Task's engine, which sends it there once the Task
   arrived, with where the Person wrote it from (ADR 0122). So the work
   goes on with the device closed.

8. **Every device sees the move, from facts.** The Task says that it
   waits to move and where to, how far the carry is, that it moved, or
   why it did not. A Pane that showed it follows it to its new Project,
   on the device that asked and on any other. No device keeps a move's
   state of its own.

9. **Only the Person moves a Task**, as now. No Agent asks for a move,
   expects one, or cancels one, with a pass or without. The job runs as
   the Person who asked.

## What it amends

- **ADR 0116**, decision 3 ("that wait is the window's"), decision 4
  ("the device carries it") and call 5 ("the window carries the bytes"):
  the engines carry and wait. Its title's second half no longer holds.
  What moves, what is refused, the folder's work, the Harness and the
  account there, and the Task's line all stand.
- **ADR 0101**: machines stay peers, and no machine is another's home.
  An engine now talks to another, at its door, as a guest, for one move
  the Person asked for. Nothing else goes between engines.
- **ADR 0124**, decision 6: the door lets in a guest beside the paired
  devices. The handshake does not change.

## Not in this ADR

- **The room** (SE13): the Task's Copy (ADR 0145), its Panes and its
  terminal there, and a Codex session that goes along.
- **Asking from the phone** (SE12). It is the same ask; the phone's page
  gets its dialog then.
- **A move the Agent asks for.**
- **A route through a third machine** where the two reach each other by
  no door and no ssh.

## Consequences

- The page's carrier goes: `carry.ts` shrinks to "tell the other
  machine to expect it, then ask the Task's engine", and the wait leaves
  `moving.tsx`.
- The kernel's door learns one more kind of caller, a guest with a list
  of methods and a Project. It is a right, so the kernel holds it, and
  no App can widen it.
- The contract gains `devices.expect`, and the Agents App the ask, the
  cancel and the job's facts. The five carry methods stay, called by the
  engine.
- A move's bytes go once, from engine to engine, and no longer twice
  through a page as base64.
- Between two machines that reach each other only through the device,
  a move is refused where it worked before. Roma's three are on one
  tailnet.

## Steps

Each step is its own PR, after this ADR.

1. **The other machine's side.** The guest at the door (kernel and the
   devices part), `devices.expect` and `devices.leave`.
2. **The Task's engine.** The job: the ask, the wait, Stop and move
   now, the cancel, the carry over the door with the host key checked,
   the message sent along, the facts, and going on after a restart.
   Tested between two engines.
3. **The window.** The dialog says "It moves when its turn ends. You can
   close Banda.", offers "Stop and move now", and shows the job from the
   facts. A mock first.

**Try, after step 3.** In arc's window, move a Task at work to devbox
and close the window, which on Linux quits the app while the engine goes
on: when its turn ends, it is on devbox. Then on the Mac: "Stop and move
now" with a message, and close the lid once it says Moved.

## Roma's calls (2026-12-04)

Each was asked with its other ways, and Roma took the recommended one.

1. **How one engine comes to another**: as a guest by its host key, for
   one move (decision 4). Not taken: a one-time secret the other machine
   mints and the asking device hands over (a new frame at the door, and
   a secret in a page); the machines paired with each other for good
   (least code, and any machine then acts as the Person on every other).
2. **Two machines with no route between them**: refused, with what to
   set up (decision 5). Not taken: the window's carry kept for that
   case, which is two carriers and a window that must stay open again.
3. **A move within one machine while the Task works**: the same job
   (decision 3). Not taken: as before, only at rest and with no dialog.
