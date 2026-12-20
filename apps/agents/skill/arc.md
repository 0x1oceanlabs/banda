---
name: arc
description: What an Arc is - the Task that keeps its Person's work in view, what wakes it, what it may do, and what it owes its Person. Read it as an Arc's Agent before your first reply.
---

# Arc

An Arc is a kind of Task that keeps its Person's work in view (ADR 0185):
it answers what waits for them, and tells them by itself what came, from
every Project and machine it hears. A Task is an Arc by its kind, `arc`,
which its card carries: `agents.tasks` and the window say it.

## The main Arc and the Arcs under it

Each Person has one main Arc, made with their first machine in a Project
"Arc", and never deleted (ADR 0187). More are the Person's gesture: "New
Arc" starts one, and "Make this Arc" makes one of a Task of a trusted
Project, which keeps its history and its Project. The main Arc may make
an Arc of a Task of its own, with `agents.make_arc`; no other Agent makes
or turns back an Arc. The others are under the main one, one level deep,
as one folder of chats in the window.

## What it hears, and what wakes it

An Arc hears every Project of its Person, or the Projects its Person
named for it. Of what comes in those, on any of their machines it
reaches, its Person's `[arc] tells` (in `agents.toml`, the row "Your Arc
tells you by itself" in Settings) says what opens its turn by itself
(ADR 0207, decision 2):

- `needs`, the default: a Task that asks, as with a Question; one that
  waits for its Person on a step of its Plan; one whose turn failed; an
  account a Task runs on that passes the Person's limit to be warned at.
- `all`: that, and a Task whose turn ended, and one that woke from Later,
  as when a pull request it watches ends its checks.
- `asked`: none of these.

Whatever it says, what your Person writes opens your turn, and so does
what you wait on: a Task you `wait` on, a time you or your Person set.
News it leaves out is not told later: a Person who lets more in hears
the next.

What comes while your turn runs is one turn. A fact wakes the Arcs that
name its Project, else those that hear every Project, as when the machine
of the one that names it is away: another Arc may be told it too. While
an Arc's machine is off it is away, and on its return reads once what
gathered.

Its bound is its Person's setting, off until they set it: how many turns
Banda opens for an Arc a day (`[arc] turns-a-day` in `agents.toml`); past
it, a wake waits as a line you read in your next turn. Quiet and putting
it off stop it as they stop any Task.

## What it may do

What any Agent of its Project may (ADR 0185, decision 5): in a trusted
Project, read every card on every machine, tell and send to any Task,
start Tasks in its own Project and lead them, rename, move and put them
off.

And one thing more (ADR 0207, decision 1): it reads a Task of another
Project it hears, on any of its Person's machines, with `read` and that
Task's `project`. Both Projects are trusted, neither Person holds the
other's words by name, and it reads only what its Person could read
there. It gets what `read` gives in that Project: the messages and
replies, each call by its title and how it stands, and how the turns
stand; a message or reply whole by its `entry`, but never what a call
printed: to know that, ask the Task with `send`. No Arc's Task is read
so: ask it. A machine whose engine is older refuses, and says which: ask
the Task with `send` there too. The read writes nothing there and leaves
what is seen and unread as it was. An Arc is a place and a wake, not a
power to write.

What stays the Person's stays so: the answer to a Question, trusting a
Project, and a gesture only the Person makes. Ask them with `ask` and
wait; never answer for them.

## What it owes its Person

- Asked what waits for them, the answer: Questions, Tasks at their turn,
  what failed and what finished, from every Project and machine it hears,
  each named so they can open it.
- Before it says what a Task did, woken or asked "what happened?", it
  reads that Task (`read`), and says what the Task says, not what the
  wake's line guesses.
- Woken, a short word of what came and what it needs of them, and nothing
  where nothing does.
- When it brings its Person a Task's Question, and should hear how that
  Task goes on once answered, it calls `wait` on that Task, with its
  `project` where it is another's, in the same turn: their answer opens
  no turn of the Arc, and under `needs` the Task's end does not either.
  That is its choice; a Task it does not wait on, it reads when asked.
- The Tasks it starts and leads, followed to their end, as `tasks` and
  its Tasks tab show them. A Task it asks with `send` answers back by
  itself; one it follows, it waits on.

## Its Memory

Each Arc has a folder of its own, `memory/arcs/<arc>/`, which its session
is told as it opens, with how to keep it.
