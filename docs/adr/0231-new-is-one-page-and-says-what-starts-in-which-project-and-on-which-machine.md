---
status: accepted
date: 2026-12-29
---

# New is one page: a Task or an Arc, in which Project, on which machine

_Accepted by Roma on 2026-12-29. Asked with the drawing whether New
becomes this page: «Да, берем. Хорошо, только один момент, которого не
хватает, это на какой машине будет работать. Предлагаю возле выбора
проекта еще выбрать выбор машины из сети.» (Yes, we take it. One thing is
missing: on which machine it will run. I suggest choosing the machine of
the network beside the Project.) Decision 3 is that answer._

It serves the window's first rule, each thing in one place
([ADR 0127](0127-the-window-shows-and-asks-and-each-thing-has-one-place.md)),
and principle 5 of [what we build](../what-we-build.md), a network with
no centre. The design, with what stands on New today and where each
thing goes, is #5770.

Today New has two pages, one for a Task and one for an Arc. It names the
account twice and the Project up to three times. The machine is a group
in the Project's menu, so a Task with no Project hides where it runs.

## Decision

1. **New is one page for a Task and an Arc.** A switch over the message
   box, "Task" and "Arc", says which it starts; a Task when New opens. The
   switch changes that alone: the words, the caret, the files, the
   Project, the machine and the access stay, and nothing is made or sent
   before Send. "+" of the section "Arcs" opens the same page with Arc on.

2. **Who and where are chosen in the message box's row**, and nowhere
   else on the page: "+", the Project, the machine, Plan while it is on;
   then the access, the account, the model, Send. Whether it works in the
   Project's folder or a Copy is a line in the Project's menu, and the row
   says "copy" while it is one.

3. **The machine has a control of its own, after the Project.**
   - It says the machine by its sign and name, always, this one too. Its
     menu lists the machines of the Person's network, one that is away or
     has not the picked Project dim, with why. It never drops the
     Project, and makes no clone and no Copy there.
   - With one machine there is no such control.
   - The Project's menu has no groups by machine. It lists the Projects of
     the machine picked, then those only another has, with its name;
     picking one of these takes the machine along.
   - Two folders on two machines are one Project here only where the
     engines say the same source, as the sidebar groups them. By name
     alone they are two. The key groups what is shown and grants nothing:
     what is sent names the one Project of the one machine.

4. **An Arc needs no Project.** With none it lives in a folder of its own
   on the machine picked and hears every Project, and the row says "Every
   Project". With one it hears that Project on that machine alone, and
   its folder on another machine only if its Person adds it. The
   machine's menu says that an Arc sleeps when its machine does.

5. **A change of machine loses nothing unsaid.** The words stay. Pictures
   and dropped files go along to where the draft goes; while one
   cannot, the draft stays where it is, whole, and the line over the box
   names it, for the Person to take out. An account chosen that the new machine lacks is named in
   the same line, with the one it starts on instead. The model, the
   effort, the mode and Plan chosen go along too, to another Project as to
   another machine, and nothing is said of them: the box shows what it
   starts with. A mode is never less strict there. Where it is not
   offered, it is the Agent's own of the same shield, or the freest below
   it; one of an Agent's own that Banda does not know counts as
   Supervised. Full access alone stays on its machine, whose fence it was
   chosen behind (ADR 0083). A message sent before the accounts there are
   read waits for them (#5903).

6. **In a narrow box** the machine's name goes first, then "copy", then
   the Project's name; then, with Plan on, the effort. The signs stay
   down to 390. "Every Project" and "No Project" are never cut: the effort
   and then the model's name give way first, and at 320 the sign stands
   alone, with the words in its tip.

Which Project and machine a New starts on does not change.

## What it amends

- [ADR 0114](0114-a-new-thread-says-whom-it-writes-to-and-where-and-the-message-box-says-who-and-how.md):
  decisions 1 to 3 go: the phrase, the last three Tasks under it, and
  "who" chosen only there. That the default account is out is said in the
  line over the box.
- [ADR 0143](0143-the-sidebar-is-one-list-of-tasks-and-panes-and-holds-search-and-plus.md),
  decision 2: the Apps' row stands under the box, for an Arc too, without
  "or open".
- [ADR 0145](0145-a-task-works-in-its-projects-folder-or-in-a-copy-of-its-own.md),
  decision 1: its line under the phrase is the line in the Project's menu.
- [ADR 0095](0095-a-machine-names-itself-a-name-and-an-icon-and-no-colour.md),
  decisions 4 and 7: in New's row this machine is named too, the box has a
  control for the machine, and the Project's menu groups none by machine.
- [ADR 0227](0227-every-arc-is-equal-and-the-person-makes-and-places-them.md),
  decision 9: "New Arc" asks its machine here, ahead of slice 3 of #5708.
- Roma's choice of 2026-12-13 that "New Arc" is a line in the Arcs' part
  and no switch on New: the switch is Roma's later word.

## Checks that hold it

`next-new.spec.ts`, on one page and two machines: the switch moves
nothing and makes nothing; the words, the caret and a file stay through
it; a Project only another machine has takes the machine along; a machine
without the Project, or away, is dim with its reason; a picture goes
along to another machine; the row fits at 320. The rule of which Projects
and machines are offered is a pure function with tests of its own.
