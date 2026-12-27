---
status: accepted
date: 2026-12-27
---

# A machine's log lines are for a Person who administers it

_It serves [what we build](../what-we-build.md), principle 1 (rights belong
to the actor, and an Agent cannot pass as its Person). It amends
[ADR 0039](0039-banda-keeps-its-problems-and-shares-them-only-when-asked.md),
decisions 1 and 3, and holds what
[ADR 0160](0160-an-agent-tells-banda-what-gets-in-the-way-as-it-works.md),
decision 3, asks a draft to leave out._

Roma, on 2026-12-27, of the choices put to them: "A. A report without the
logs, with no button."

## Context

ADR 0039 ends a Problem's report with the last lines of the logs. The log
is the whole machine's: it says what the engine did in every Project, for
every Person. A report is asked for in one Project, read by whoever works
there, copied and drafted into issues. So the two have different readers,
and a report is the wrong place for the log.

Banda takes out of a line what looks like a path, an address or a key. It
goes by shape, which proves nothing. Who may read a line has to be right
without it.

## Decision

1. **An Agent gets no log line and no path of Banda's checkout from a
   report,** whatever its rights are and whether its Project is trusted. It
   gets the rest: what broke, where, the version, the system, how often.
   An Agent of an admin's in a trusted Project administers the machine
   ([ADR 0179](0179-a-machine-has-members-and-a-role-says-what-each-may-do.md)), and
   gets no line all the same: this asks who it is, not only what it may do.
2. **Only a Person who administers the machine gets log lines,** and only
   cleaned ones. A member and a viewer get none. A member still gets the
   checkout's path, which the window needs for decision 5.
3. **The report's text never holds a log line,** for anyone. So what "Copy
   report" copies, what an Agent reads and what a draft for GitHub is made
   from carry none.
4. **An admin sees the lines apart from the report:** after it in
   `banda problems report`, under a heading that says they are not for an
   issue. The window shows none and gets no button for them. "Open logs
   folder" stays as it is, on the machine the window runs on: it opens the
   files themselves, which are that user's own.
5. **"Look into it" opens Banda's checkout as before.** The window finds
   the Project by the path, as the Person. Only when one matches, what it
   asks the Agent says that this Banda runs from the source in that
   Project's folder. In No Project, where it opens otherwise, it says
   nothing of the source. The path itself is never said.

## How it is held

- One place decides, `problems.problem`, which stays a method of `Read`:
  the rest of a report is for all who read the machine. Two parts of the
  answer ask for more, each on its own: `logs` for a Person and
  `Administer`, `checkout` for a Person and `Write`. For anyone else `logs`
  is empty and `checkout` null. `logs` stays in the contract, as a field
  gone would break an older reader.
- Tests on made-up data, with a checkout that is really there: an admin's
  Agent in a trusted Project, a member and a viewer get an empty `logs`,
  and a machine's own call is refused; an Agent and a viewer get no
  `checkout`, a member does; `text` is the same for all of them and holds
  no line, for an admin too. A made-up line is in what an admin's CLI
  prints once, after the text, and never in what "Copy report" copies.
- `banda problems report`, run by an Agent, calls with the Agent's pass, so
  it prints what the Agent may read.

## What it costs

- An Agent that looks into a Problem works without the log. It says what it
  would look for, and its Person may answer in their own words.
- A member who is no admin loses the lines they see today.
- No line of `window.log` is given to anyone, an admin neither. Once each
  of its writers was gone through, it may be looked at again for the
  admin's lines of decision 4 alone, never for the text.

## Between versions

A window shows machines of other versions, so each pair is said:

| Who asks | An engine from before this | An engine with it |
| --- | --- | --- |
| A window or CLI from before | As it was: the lines, in the text too, for whoever works there | The text alone. An admin's CLI prints no lines until it is updated |
| A window or CLI with this | The window copies the text without its lines. The CLI prints them once, apart, as from a new one | As decided here |
| An Agent there | As it was: it reads the lines | None |

So the rule holds on a machine once its engine is updated. The window's
word that a report holds no log lines is true of what it copies from any
engine, and not of what an Agent reads on a machine not updated yet.

## What it does not do

It says who is given a line, not who can open the file. A member runs
programs as the machine's user, and an Agent outside the fence
([ADR 0083](0083-banda-keeps-its-own-state-out-of-an-agents-reach-and-only-the-persons-gesture-acts-as-the-person.md))
can read what that user can. What must never be read should not be logged:
that is each writer's to keep.
