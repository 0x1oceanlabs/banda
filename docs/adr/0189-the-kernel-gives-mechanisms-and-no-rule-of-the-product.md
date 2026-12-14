---
status: accepted
date: 2026-12-14
---

# The kernel gives mechanisms, and no rule of the product

_It serves [what we build](../what-we-build.md), principle 3 (Apps with
no special rights: "today Threads still has places of its own in the
kernel; this principle is where it is going") and principle 4 (the
engine is the operating system). It adds to ADR 0001 (a small kernel and
modules) and ADR 0062 (a kernel, a platform and Apps): it says what
"small" means, and names the layer under the kernel._

A reading of the kernel on 2026-12-14, on `origin/main` 1517d3d47 with
nothing run, sorted its 27,000 lines by file. Its numbers are counts of
lines by file, tests within, and its sorting is one reader's. Some 19,000 are mechanisms every module needs.
Some 4,200 are utilities that talk to the operating system and know
nothing of Banda: the PATH, `gh`'s sign-in, one HTTPS client, the watcher
of folders. Some 4,100 are rules of the product that settled there: a
Project's sign, Copies, the words Thread and Harness in a pass. The
kernel's own page says it "holds only what every module needs, and names
no module", and a test holds the second half by the modules' folders. No
check holds the first half, and each slice that writes into the kernel
may add a little more of the product.

Roma chose on 2026-12-14, in the central Task, to put the border right
in parts, starting now, in place of all of it after 1.0, and accepted the
concept below as drawn there. He asked for the vocabulary to be part of
it: each module by a name of its own, and one language for everyone who
works on Banda, a Person or an Agent.

## Decisions

1. **The kernel gives mechanisms, and no rule of the product**
   (_decided_). A mechanism is what no module can write, read, ask a
   right or be called without. A rule says what the product does with
   it: what a Task is, when a Copy is made, which programs an Agent
   runs. A rule lives in a module, the platform's or an App's. The
   kernel does not know what a Task, an Agent or a browser is.

2. **Three layers, and a part depends only on those below it**
   (_decided_).
   - **Modules**, the platform's and the Apps', hold the rules.
   - **The kernel** holds the mechanisms.
   - **The system layer** is under the kernel: files, processes, the
     PATH, the network, the watching of folders. It knows nothing of
     Banda, and a module reaches it only by what the kernel hands it.

   The layer under the kernel is not called "host": a host is a machine
   ([`GLOSSARY.md`](../../GLOSSARY.md)). The transport, the WebSocket
   API and the door by a key, stands beside the kernel: the kernel does
   not care by which wire a call came.

3. **The kernel has six subsystems, each with one owner and its own
   part of the kernel's page** (_decided_).

   | Subsystem | What it gives a module |
   | --- | --- |
   | Store and log | one writer, facts, receipts, listeners |
   | Access | a role, an Agent's pass, the Project wall, the guard of paths |
   | Calls | methods, the route, queues, a session |
   | Effects | an act on the world outside, with its retry and its wait |
   | Projects and registry | a Project opened, a module taken in |
   | Between machines | the port to another machine, a Project handed over |

4. **Three questions for code that asks to live in the kernel**
   (_decided_). A slice's note answers them where it adds to the kernel.
   - Does every module need it? If not, it is a module's.
   - Does it name a word of the product (Thread, Task, Harness, Copy,
     Pane, browser, a Harness's own name)? If so, it is a module's.
   - Does it talk to the operating system itself (a file, a process, the
     network)? If so, it is the system layer's, and the kernel gives the
     module a handle.

5. **A module has one name, its id** (_decided_). Its folder, the `id`
   of its `app.toml`, the prefix of its methods and of its tables, the
   author of its facts and its track's label are that one id. What the
   Person calls it is the `name` beside it. `GLOSSARY.md` keeps one
   table of the modules: the id, the Person's name, and in a line what
   it owns. Where the id and the Person's name tell of different things
   today, the slice that builds the table lists it; a rename the Person
   sees is Roma's.

6. **One word for one thing, and the glossary is where it is said**
   (_decided_). A new method, field, fact or sentence uses the
   glossary's word. Where the code keeps an older word than the Person
   reads (a `thread` that is a Task, a `host` that is a machine), the
   glossary says the pair once, in one table, and no new name is made
   from the older word. A word two parts use in two senses is a finding:
   an issue, or a few lines in the files a slice is changing anyway.

7. **Checks hold it, not this page** (_decided_). Each comes with the
   slice that builds its part.
   - The words of the product in the kernel's files, counted by file, in
     a list that only falls (`kernel-product-words`), beside the test
     that the kernel names no module's folder.
   - The kernel's dependencies (`kernel-dependencies`) fall as the
     system layer leaves.
   - Cargo holds the layers: the system layer's crate cannot import the
     kernel.
   - The glossary's table of modules against the modules on disk, and
     each module's id against its folder, its `app.toml` and its
     methods' prefix.

8. **The order** (_decided_).
   1. This ADR, the check of product words and the glossary's table of
      modules: now.
   2. The system layer into a crate of its own, in one quiet PR before
      1.0. Files move whole and behave as before.
   3. A rule of the product leaves the kernel where a planned slice
      already opens its file: the kernel's own `projects.*` become a
      module on the write path with receipts (with P3-4 of the server
      track), and the word Thread leaves the pass with the first slice
      that changes that port, if it does not double the slice.
   4. The rest after 1.0: a narrower interface for a module's author,
      and an App's capabilities given by its manifest alone.

## What does not change

The write path, `methods!` and the listeners: the reading found the
store the best module of the kernel. The line ceilings stay a signal and
no budget ([AGENTS.md](../../AGENTS.md#borders-are-held-by-checks)). No
code is moved for a count.

## Not built yet

All of it but this page and the glossary's entry for the system layer.
Steps 1 to 3 of the order are slices of the tracks; each says in its PR
what it moved and what it left.
