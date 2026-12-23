---
status: accepted
date: 2026-12-23
---

# A Task waits on what an installed App publishes

This serves [what we build](../what-we-build.md), principle 3 (everything
is an App) and story 2 (an Agent writes an App). Roma answered a Question
on 2026-12-23:

> **Какие Apps могут будить твои Tasks своими событиями?** (Which Apps may
> wake your Tasks by their events?)
>
> Offered: «Любая установленная App», «Только те, что я разрешил», «Пока
> никакие» (any installed App; only those I allowed; none yet).
>
> Answered: **«Любая установленная App»**, under which stood: «При
> установке видно, о чём она сообщает агентам. Лишних вопросов нет» (an
> install shows what it tells Agents; no further question).

That decides who may be heard, and neither how nor which of the kernel's
lists rise. Those are this page's, and Roma accepted it the same day, asked
«Принять ADR 0217: как событие App будит Task и что видно при установке?»
(accept ADR 0217: how an App's event wakes a Task, and what an install
shows?), with both rises and their numbers named, and two pictures of the
install: **«Принять, при установке A»** (accept, with A at the install).

It makes one exception to
[ADR 0082](0082-parts-talk-in-four-kinds-of-message-and-every-hop-checks-access.md),
decisions 2 and 5: a part names in its manifest each fact it hears. The
rest of both stands. How it was weighed is on
[#5316](https://github.com/0x1oceanlabs/banda/issues/5316).

## Context

A Task waits on a pull request, a time or another Task, and is told as
news comes. An App made today cannot tell it anything: `agents` would
have to name the App and its facts in a manifest written before the App
was. So an Agent looks by the clock, a turn each time, mostly for nothing.

An App says already which of its facts are published (`"published": true`
in its `methods.json`), and an install may not take a field away from one
under the same major (#5315). Nothing hears one.

## Decision

1. **A listener may hear what installed Apps publish, naming none.** Its
   manifest says `published = true`, with no `from` and no `kinds`. It is
   given a fact only if the App that wrote it was installed from a folder,
   is on in that Project, and publishes that kind at the version the fact
   was written with. The kernel checks this as it gives the fact, by what
   the App says of itself and not by its process: one whose process is
   down, or starts again, is on. An update puts the new version in the
   old one's place in one step, with no moment between. Banda's own parts
   are heard by name alone, as before. Such a listener hears its
   Project's log and never the machine's, which holds every Person's
   facts: there it is refused.
2. **Only `agents` declares such a listener.** A test holds the list of
   who may, and the list only falls.
3. **An installed App says what it publishes in its manifest,** as the
   kernel reads it, made from the names, majors and `about` of the
   published facts in its `methods.json`, and from nothing else: no words
   of an App's can declare more. The log keeps no mark of it, so this can
   be taken back with no change to what is on disk.
4. **A Task is woken only where its Agent asked.** The Agent waits on a
   fact of an App by its published name, `basket.wanted@1`, and on one
   subject or any. No App wakes a Task by itself. The wait is refused for
   a fact that is not published, and passes over what was said before it
   began, by another App of the same id too. It ends as the App goes, is
   turned off in the Project, is not there as the engine starts, stops
   publishing the fact or changes its major. Its Agent is told so, and
   the place in the log after which to read what it was not told.
5. **What the App wrote is data.** The Agent reads the payload quoted, as
   the App's and as no request. No field of it is read by Banda, so none
   sets a wait or names a Task. The turn stands for whom the Task stood
   for before, whoever's call made the App say the fact; the notice names
   who that was.
6. **An install shows what the App will tell Agents:** each published fact
   by what it says of itself (`about`), where a Person sees the App
   installed, and in what the install answers. No question is asked for
   it. As Roma chose (A), the dialog that asks to install it lists them
   under a line of their own, and the App's row in Installed Apps names
   the first.

## What the kernel gains

| List | Now | At most | What it is |
|---|---|---|---|
| `kernel-module-project-methods` | 49 | 50 | a part asks its Project which facts an App here publishes |
| `kernel-pub-items`, `kernel/src/listens` | 3 | 5 | that method, and `published` in what a listener declares |

Both are the kernel's, and no rule of `agents`:

- **The first,** as only the kernel knows which Apps run in a Project.
  `agents` asks it to refuse a wait that could never end, and to say what
  the App does publish. It answers each published name with its `about`,
  and needs no type of its own.
- **The second** is the same method, counted by its file too, and the word
  a manifest says. The kernel checks it, as only the kernel knows, at the
  moment it gives a fact, which App runs here and what it publishes.

`kernel-module-methods`, what every part must be able to answer, stays.
Roma's acceptance is the word for these two rises, and for no more.

## Consequences

- Who hears whom is still read in the manifests, but for this one line,
  which says "any installed App" and no name.
- The Person trusts an App as they install it. One that says a thousand
  facts a minute costs the Agent that waits on it turns: the bounds of
  every wait hold, and many facts are told in one turn.
- A fact comes of what the App does. A file of its changed by hand, past
  the App, writes none, so no Agent may promise its Person that a list
  "is watched": only that the App says so.
- A fact said just before the engine stops is given after it starts. One
  said just before its App went, or came up no more after an update, and
  not given by then, wakes no one: it stays in the log, and the word that
  the wait ended says from where to read. Only an App put right again
  before `agents` looked would leave such a fact untold with the wait
  standing.
- A fact stays in the log for good. An App puts a lasting ID and what
  happened in the payload, and words only where they may stay.
- A wait is on an App of the same Project, on the machine it runs on.

## Not chosen

- **Only Apps the Person allowed for it.** One more question for each App,
  and a Task that cannot watch until they are there.
- **A mark in the log beside each fact.** A format kept for good, read by
  every window and machine, for the same check.
- **The apps part passing facts on as its own.** Every fact twice in the
  log, and the same exception one part further.
