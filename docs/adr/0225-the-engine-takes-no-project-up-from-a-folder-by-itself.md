---
status: accepted
date: 2026-12-27
---

# The engine takes no Project up from a folder by itself

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
every act names who did it). It replaces
[ADR 0026](0026-a-space-is-added-from-any-folder-as-a-project-is-in-t3-code.md),
decision 2. The rest of ADR 0026 stands._

## Context

Before ADR 0026 a Project kept its data in its own folder, in `.banda/`.
Decision 2 of that ADR moves such a Project's data out by itself: at each
start the engine looks for `~/Banda/*/.banda/`, and makes a Project of each
one it does not know.

That move has done its work. It was written on 2026-11-02, for the machines
there were then. The first tagged Banda, `v0.1.0-dev.6` of that day, already
kept the data apart, so no released Banda ever wrote a `.banda/` with a
Project's data. What the engine may still find there came with the folder's
files, and nobody asked for a Project.

## Decision

1. **The engine makes no Project of what it finds in a folder.** A Project
   comes to a machine by an act that names who did it: it is added or made,
   restored from a file, or moved here from another machine.
2. **A `.banda/` in a folder is a folder like any other.** The engine does
   not read it, move it or delete it.

## What it costs

A Person who last ran a Banda from before 2026-11-02, and starts this one
over its folders, does not find those Projects in the list. Their files
and their old `.banda/` stay as they were. They add the folder again, as a
new Project. None is known: neither of Roma's two machines looked at (arc
and devbox) has such a folder.
