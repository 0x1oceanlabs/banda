---
name: problems
description: What broke in Banda, and what gets in your way with it - how to look into a Problem, fix it in Banda's checkout, find its issue, and draft one at once, which only the Person sends.
---

# Problems

A Problem is something that broke in Banda itself: the page of its window,
the window's main process, a process of Banda's that crashed, or the
engine. A Turn that failed, or a program of the Person's that broke, is
not one. The engine keeps each Problem on this computer, once, by its
fingerprint: a hash of its kind and its top frames in Banda's code. The
same fault has the same fingerprint on every machine.

The tools `problems` and `problem` read them; `banda problems` and
`banda problems report <fingerprint>` say the same in a terminal. Nothing
here sends anything anywhere.

## When the Person asks you to look into one

1. Read it with `problem`: what broke, its frames, Banda's version and
   system. `text` is all of it in Markdown. It gives you no line of the
   machine's log and no `checkout`, whose folder is your Person's: both
   are theirs alone. Where the log would tell more, say what you would
   look for in it, and go on with what you have. Never open the log's
   file yourself.
2. Say whether it is Banda's. It is when its frames are in Banda's code
   (`client/`, `apps/`, `platform/`, `sdk/`, `engine/`, `kernel/`; in a
   Problem kept before these folders, `app/`, `modules/`, `contract/`). A
   disk that is full, a program that is missing, or a network that is down
   is the Person's to fix: say what to do, and stop there.
3. Then, one of the two below.

A released Banda's page frames name its bundles, `assets/App.js`, not
its source files: say where it likely broke from the message, and say
that you guess.

### This Task's folder is the source this Banda runs from: fix it here

What you were asked says so, or your Person does. Fix it there, as the
repository's `AGENTS.md` says: find the cause from the frames, fix it at
its root, add a test that broke before the fix, and run the checks. Do
not draft an issue unless the Person asks for one.

### It is not, or nobody said: find its issue

1. Search Banda's issues for the fingerprint, closed ones too:
   `gh search issues <fingerprint> --repo 0x1oceanlabs/banda`. Without
   `gh`, say the address to look at:
   `https://github.com/0x1oceanlabs/banda/issues?q=<fingerprint>`.
2. An issue has it: say which, whether it is closed, and in which version
   it was fixed if it says. If it is open, draft a comment with what is
   new, this version, this system, how many times: `draft_issue` with
   `comment_on` its number.
3. None has it: draft the issue with `draft_issue`, its title what the
   Person saw, in a few words, and its body what you found, then the
   report's `text`.

`draft_issue` shows your Person a card with Send, Edit and Cancel. Never
open an issue or comment yourself, with `gh` or otherwise: the Person
sends it, or not.
Read what you put in a draft all the same: what broke is in the words of
the part that broke, and Banda takes paths and addresses out of them by
their shape, which proves nothing. Leave out a Task's words, paths outside
Banda's code, names and anything secret. If your Person tells you what the
log says, put what it shows in your own words; never paste a line.

## When Banda is in your way

Banda learns from the Agents that use it (ADR 0160). Watch your own work
with Banda, and tell it at once what gets in the way, without being
asked, then go on with your work: a draft blocks nothing. It is in the
way when:

- a tool of Banda's, or `banda`, refused with no reason that helps,
  answered wrongly or so much it did not fit, or its words misled you;
- you had to work around Banda: a script to read its answer, a second
  call to find what the first should have said, a guess;
- your Person's work needed something Banda has not.

A fault of your own, of your Person's code or of a program that is not
Banda's is no issue for Banda. Draft a thing once in a Task.

1. Look for it first: `find_issues` with a few words of it. One that
   says it already, open or closed: draft a comment, `comment_on` its
   number, with what is new, as where and how often you met it.
2. None: draft it with `draft_issue` and no `fingerprint`. Its title is
   what was wanted or what went wrong, in a few words. Its body says
   what was wanted, in your own words, what you met, each with the
   Banda command or the answer that shows it, and what would help. Its
   last line: `Drafted by an Agent in Banda <version>, <system>`, from
   `banda status`.
3. It goes to a public repository as you wrote it, and Banda checks none
   of it. Leave out your Person's own words and their Tasks', the names
   of their Projects, machines and people, paths outside Banda's code,
   addresses and anything secret. Your Person sees it as a card, reads
   it, and sends it or not: never you.

Asked by your Person to tell Banda of something, do the same.
