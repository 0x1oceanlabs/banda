---
status: accepted
date: 2026-12-27
---

# A Task waits on a change in what an App answers

This serves [what we build](../what-we-build.md), principle 3 (everything
is an App) and story 2 (an Agent writes an App). On 2026-12-27 Roma was
asked whether an Arc's watching by a small program, which wakes the Agent
only on a change, comes before 1.0 or after, and answered **«До 1.0»**
(before 1.0). That decides when. The Question drew it as a shell's line in
`wait`; this page says why it is an App's method instead. Asked the same
day «Принять ADR 0225: Arc следит через маленькую App?» (accept ADR 0225,
this page's number then: an Arc watches through a small App?), with that change, what it costs and
both rises of the kernel's lists named, Roma answered **«Принять»**
(accept).

## Context

A Task is woken by a time (#3300) and by what is said to it: a pull
request, another Task, a fact an App publishes
([ADR 0217](0217-a-task-waits-on-what-an-installed-app-publishes.md)).
Much of what a Person wants watched says nothing: a price on a page, a
server's answer, a release of a program. An Agent can only wake by the
clock and look, a turn each time, mostly for nothing, and after a hundred
turns in a row that Banda opened its Task is woken no more.

A program can look for nothing. What it lacks is who runs it: what an
Agent starts in the background ends with its Harness, and an App runs only
as it is called.

## Decision

1. **`wait` takes `call` beside `every`: a `call` method of an installed
   App, and its `params`.**
   `wait { every: "10m", call: "prices.now", params: { item: "…" }, to: "…" }`.
   Banda calls it at each moment and wakes the Task only when the answer is
   not the one before. The same answer is silence: no turn, no line in the
   chat.
2. **The first call is made as the wait is asked,** and its answer is given
   back: the Agent sees at once that it works and what it compares with. A
   first call that is refused sets no wait.
3. **It reads, by the Agent's own right.** Only a method of kind `call`, of
   an App installed from a folder and on in the Task's Project, called as
   the Task's Agent, its right checked each time. Not a command, not a
   method of Banda's own parts: those say facts.
4. **Changed is the JSON being another.** Banda reads no field of it. The
   answer is 2,000 characters at most, so the App answers only what is
   worth waking for; a longer one is refused, which says so. The Agent
   reads the answer before and the one now, quoted, as the App's and as no
   request.
5. **A failed call is no change.** Three in a row are told once, with why;
   Banda goes on calling, and says nothing more of it until one answers.
6. **It is a wait like any other.** It is kept with the others and
   outlives a restart; moments missed are one call; the next call does not
   start before the last one ended; `every` is a minute at least here. It
   ends by `off`, by its Person's Stop, with the Task, and as the App goes
   or has the method no more, which its Agent is told. In Archive nothing
   is called. The bound on turns Banda opens holds as it is.

## Why no shell's line

`wait { run: "./price.sh" }` is shorter to write. It would have Banda run
an Agent's program, hours later, past the mode its Person chose for the
Task: in Supervised the Agent asks before each command, and here it would
not. The kernel refuses that right to every Agent (`Right::Run`: "An Agent
runs programs through its Harness"), after
[ADR 0083](0083-banda-keeps-its-own-state-out-of-an-agents-reach-and-only-the-persons-gesture-acts-as-the-person.md).
An App has a road already: the Agent writes and installs it through its
Harness, under that mode, and its Person sees it by name in Installed Apps
and can remove it.

What it costs the Agent is a folder in place of a file: a dozen lines of
code and as many of `methods.json`. One App may watch many things, by its
params.

## What the kernel gains

A part asks an installed App's `call` method, by name, for an Agent, in
its own Project. Only the kernel can: it knows the Apps that are on and
judges the Agent's right.

| List | Now | At most |
|---|---|---|
| `kernel-module-project-methods` | 50 | 51 |
| `kernel-pub-items`, `kernel/src/project` | 115 | 116 |

It is one more exception to
[ADR 0082](0082-parts-talk-in-four-kinds-of-message-and-every-hop-checks-access.md)
(decision 2: a part names what it calls), of the kind ADR 0217 made. Only
`agents` uses it, which a test holds. Roma's acceptance is the word for these
two rises, and for no more.

## Consequences

- An App's code now runs with nobody at the machine, as its author wrote
  it. No wall is around it, as at every other call of it.
- An answer with a time or a counter in it changes each time and wakes
  each time. The first answer shows it, and the skill says it.
- A change that came and went between two calls is not seen.
- Nothing is called while the machine sleeps.

## Not chosen

- **An App's own clock,** a method that says `every` and publishes a fact.
  It would run in every Project the App is on in, with no Task that asked
  and nobody to stop it.
- **Any method of Banda's.** Its parts say facts, and one that does not
  yet should.
