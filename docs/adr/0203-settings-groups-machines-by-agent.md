---
status: accepted
date: 2026-12-19
---

# Settings groups machines by Agent

Roma chose the Agent-first mock A on 2026-12-19 (#4432). This serves
[one Banda on every machine](../what-we-build.md), story 1. It amends
ADR 0093 decision 9 and ADR 0106 decision 7.

1. Settings groups Accounts by Agent across the machines the Window
   reaches. The Window supplies the targets to the section. Each row says
   where an action runs. A machine away has no active controls. The
   machine picker still scopes the single-machine settings, including
   the default and fallback for new Tasks.
2. The machine's harnesses module owns the list. An installed built-in
   can join a list using Banda's built-ins without editing the file.
   Entries in the file win, including disabled and retired Accounts.
   A custom-only list stays explicit. A missing built-in can be added
   from Settings. Nothing installs or signs in without the Person.
3. Each machine answers for its sign-in. Seeing the same program or
   email on two machines never establishes a shared subscription. ADR
   0174 still governs the login information that travels.
