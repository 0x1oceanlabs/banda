# Personal software in Banda

**Work in progress · 2026-12-21.** A concept for stories 1, 2 and 7 of
[what we build](../what-we-build.md). The choices below are open. This
note makes no decisions about the SDK or the release plan.

A Person asks an Agent for a shopping list. They start it on a laptop,
tick off groceries on a phone and ask a week later for a way to attach
receipts. A year later they replace the laptop. They still have the list,
the receipts, the source and a way to change the App.

Getting the first version running is only the first part of that promise.
The harder test is whether the next Agent can change it without losing a
single purchase, and whether the Person can take it all with them.

## What we have to build on

At `7e322d0b7`, [Apps](../../platform/apps/README.md) install from a folder
or Git on a machine. Each Project keeps its own data. A view answers a Tree
that an Agent can read as text. The [Pane](../../platform/apps/pane/src/ViewPane.tsx)
can already reach a Project on another machine. The
[phone](../../client/phone/README.md) currently opens a Task in its page.
Opening any App there is still work to do.

The distinction that matters for this proposal is between **the program**
and **the thing the Person keeps**. A single release of a list App can
serve both groceries and a packing list. Opening groceries on a second
computer should never give the Person a fresh, empty list.

## My Apps

Imagine opening Banda on a second computer. Once the device joins the
[network](../../platform/network/README.md), it asks the machines it can
reach for the Apps the Person has added to Projects they can access.
My Apps gathers those answers. Installing a package on one machine would
not by itself add an entry for every Project there.

A first entry could name a Project, an App and optionally a view with its
arguments. Resolve the Project to its current machine when opening it.
The name can change and the Project can move without breaking a link.
Seeing an entry grants no rights to the Person or an Agent.

| What the Person asks | What Banda would do |
| --- | --- |
| Open groceries here | Draw the screen here and send commands to the machine keeping the list. Other screens follow its events. |
| Make a packing list like this | Reuse the program with independent data. |
| Keep groceries available when I close the laptop | Move the Project to a machine that stays on, preparing the right release there first. |
| Give someone my list App | Share a template with empty data and no connections. Working on the same list instead requires access to the Project. |

For a standalone personal App, try giving it an ordinary Project of its
own. That gives it a folder, rights, backup and a unit of transfer. An App
over existing work belongs in that work's Project. Moving it would then
move the rest of the Project too. Try both before deciding whether a
Project per App makes the Person's list of Projects too busy.

## Where it runs

Start on the machine at hand. An always-on machine of the Person's or a
managed machine in Banda Cloud could run many Apps through one engine.
The open product must work on the Person's own machines. Managed hosting,
backup and recovery are possible services to sell. Test the way out too,
by moving the Project back to a machine the Person runs.

Each Project has one writer. If the laptop keeping groceries sleeps, a
phone with a cached list can say when it last saw it. It cannot promise
a saved change. A new device with no cache cannot discover that list until
it reaches the owner or another source of catalogue entries. How much of
the catalogue should travel ahead of the Person, and how should a device
forget entries after access is revoked?

Running the same program over local Projects on several machines is a
separate use for a declaration of desired installs and pinned releases.
[ADR 0101](../adr/0101-machines-are-peers-and-there-is-no-home-host.md)
keeps the machines peers.

## What an Agent should get from the SDK

- **A screen.** Use the catalogue for ordinary controls. A checkbox beside
  a list item could send the same command an older client offers as a
  button. For custom interaction, try a packaged React page with editable
  shadcn/ui source in an isolated Frame through MCP Apps. Keep a usable
  Tree of the same view for Agents and older clients. Test how a Frame
  can request a write as the App without claiming to be the Person.
  [ADR 0062](../adr/0062-banda-is-a-kernel-a-platform-and-apps-built-on-one-sdk.md)
  describes both paths. Isolating a page leaves the worker's trust problem open.
- **Storage.** Keep a simple list in `TASKS.md`. Detect competing edits by
  file revision. Use the Project's SQLite tables for an expense ledger
  and files for receipts. Keep each kind of record under one owner.
- **Connections.** Let a Person bind a named need such as reading paid
  invoices to a restricted Postgres view or a service account. Keep the
  credential with the connection. Check the caller, Project, App and
  operation on each request. What happens to that binding after a move?
- **Work across Apps.** A new contact could trigger a follow-up task
  through a published event and a permitted command. The contact App
  owns its tables. A reminder needs a durable schedule and safe retries
  even with every window closed. External writes need their own way to
  reconcile an uncertain result.

## Change with an Agent

An App should lead back to its editable source. Let an Agent try the
change on a copy, show the result and explain any new access or migration
before replacing the working release. Today one App ID has one installed
release on a machine. Changing it can affect several Projects. How should
a Person fork just one of them and carry its data along?

Keep the source, the exact runnable release and a compatible backup of
the data recoverable independently of the original computer. Reverting
code alone may leave a newer schema behind. A move can hand off the
writer while the source is alive. A lost machine needs an independent
backup. Test both against [ADR 0085](../adr/0085-apps-are-disposable-and-their-data-is-durable.md)
and [ADR 0184](../adr/0184-a-project-s-backup-and-its-move-are-one-file-sealed-by-the-person-s-keys.md).

## First experiment

Create one Markdown list on an always-on machine. Find it from a second
computer without installing the worker there. Tick one item and check
the file, the first screen and the Agent's answer. Disconnect the owner,
then reconnect. Repeat on a phone when it can open the Pane.

If that works, add receipts after the list has real history. Restore it
on a clean machine without the original Git remote. Ask another Agent to
change it again. That last step tests whether the Person still owns a
program they can shape.
