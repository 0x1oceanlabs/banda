---
status: accepted
date: 2026-12-14
---

# Every record says where it came from

_It serves [what we build](../what-we-build.md), principle 1 (three
actors: "every act names who did it … and the machine it came from";
"any record says who made it") and principle 8 (built for one Person
first, in the shape of a network from the start). It adds to ADR 0002
(how the engine writes and keeps the work) and ADR 0014 (the contract is
written once): an event and a receipt gain a field. It is P3-3 of #2567._

A fact in a Project's log says its `author`: the Participant a module
named as it emitted it. It does not say through what the change came:
which device a Person sat at, which session, which Agent's pass and
whose standing it had. The kernel knows each of these as it answers a
call, in the call's `Caller`, and writes none of them down. The log is
never rewritten (`kernel_events` refuses UPDATE and DELETE), so each
week without a source adds records that will say nothing of it, forever.
With a second Person on a machine (ADR 0179), "who did this, from where"
is the question a team asks first.

Roma decided on 2026-12-14, in the central Task, that the source is built
now, before the first client, ahead of the rest of the server track. He
named what it holds: the device, the session, the member, and room for an
account.

## Decisions

1. **The kernel writes a source on every record** (_decided_). A record
   is a row of `kernel_events` (a fact) and of `kernel_receipts` (a
   command's receipt). The kernel sets the source as it opens the
   change's transaction, from what it knows of the change. No module
   names it:
   - `Tx::emit` keeps its signature;
   - `Source` has no constructor outside the kernel (`#[non_exhaustive]`), so the compiler holds that border.

   The `author` stays what it is: the module's word of whom the fact is
   by.

2. **What a source holds** (_decided_). It is `Source`, in the contract
   and generated for TypeScript. Each field is left out where it is
   empty:

   | Field | What it is |
   | --- | --- |
   | `by` | `call`: a call through the API or the door. `engine`: the engine's own change, an effect run from the outbox, a module's timer, the engine as it starts |
   | `member` | the `PersonId` the change acts for, never a name. A Person's call: that Person. An Agent's: whom the Agent stands as, as `access::Members` decides at the call (ADR 0179, decision 21; #3374). It is the standing, not the hand that typed: who wrote a message is that message's author (P3-14), not its source |
   | `device` | the device whose key opened the session at the door (`DeviceId`) |
   | `session` | the id the kernel gives an API session at its `hello`, a v7 UUID, one for each connection. It ties together what one session wrote |
   | `subject` | the id an Agent's pass names, as the kernel keeps it (`Caller.thread` today). For the agents module it is a Task |
   | `machine` | the machine of the Person's network that brought a carried or guest call (`DeviceId`) |
   | `command` | the command the change was part of, where it is a fact and not the receipt itself |

   Room for an account: no field now. A source is JSON, so the field an
   account needs comes later with no step of the store.

3. **The kernel's words** (_decided_, ADR 0189, decision 6). The source
   says `subject`, the word the kernel already uses for the id a pass
   names, and never `task` or `thread`.

   | In the kernel | What the Person reads |
   | --- | --- |
   | `subject` | the Task (the agents module's word) |
   | `member` | the Person, by their name, which the window looks up |
   | `machine`, `device` | the machine, the device, by their names |

4. **The format kept on disk** (_decided_). One step of the kernel's
   ledger adds `source TEXT` to `kernel_events` and to `kernel_receipts`:
   JSON, and NULL allowed. ADD COLUMN rewrites no row: on devbox it took
   0.00 s on a table of 4.3 GB (#3373's measurement). A row from before
   the step has NULL, read as no source, and a window or the CLI says it
   as "source unknown". The triggers that keep the log from being
   rewritten stay as they are: no old row is filled in.

5. **An older engine and a newer record** (_decided_).
   - **The store.** The column is a step of the kernel. An older kernel
     refuses a store a newer one stepped, as it does today ("opened by a
     newer Banda"). The copy beside the store from before the step is the
     way back (#3215; #3373 makes it automatic after a failed update).
   - **The wire.** `Event` gains `source: Option<Source>`, with
     `#[serde(default, skip_serializing_if = "Option::is_none")]`. An
     older engine or window that reads an event drops a field it does
     not know: `Event` has no `deny_unknown_fields`, and TypeScript reads
     an extra field as nothing.
   - **A newer engine and an older row.** NULL reads as `None`.

6. **A source is evidence, not a right** (_decided_). It is what the
   kernel saw as it wrote, kept for the Person and their team to read.
   Nothing decides access by reading a source: no method, module or check
   of the kernel's. Who may do what is decided at the call, by
   `access::Members` (ADR 0179), as before. A source names a device or a
   session, never a secret or a key.

7. **Checks hold it, not this page** (_decided_). They come with the
   slice that builds it:
   - a kernel test: a fact a call wrote has `by: call`, with its member,
     device, session and subject; one an effect wrote has `by: engine`;
     a row from before the step reads `None`;
   - a test that a receipt keeps its source;
   - the compiler: no module can build a `Source`.

## Not decided here

- **Where a source is shown.** No window shows one in this slice. The
  first that does is a slice of its own, with a mock first.
- **The roles' vocabulary**, the machine's owner, and the viewer role:
  an ADR of its own, by central.
- **Accounts.** What an account is, and which field names it.

## What it costs

- **Store size.** A source is a short JSON object on every event and
  receipt: some tens of bytes a row.
- **The kernel's surface.** `Source` and its fields are new names of
  the kernel's (`kernel-pub-items` rises for them, by Roma's word of
  2026-12-14).
- **The past stays dark.** Records from before the step stay without a
  source, for good: that is why it is built now.
