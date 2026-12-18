---
name: projects
description: Before you point your Person at Add Project or a Project's settings - its three ways and their routes, trust, a missing folder, and a backup and its restore.
---

# Projects

A Project is the Person's: to add, name, trust, back up and restore. You
open the window where they do it and tell them what to type.

## Adding a Project

`banda menu project.add` opens "Add Project" at its ways, each with its
route: `project.add.new` at a new Project's name, `project.add.folder` at
a folder's path field, `project.add.file` at a Project's `.banda` file to
restore. `project.add@<host>` opens it on that machine.

When they ask for a folder to become a Project, `banda menu
project.add.folder` opens "Add Project" at its path field for them, and
you tell them the path. In their own terminal,
`banda project add <path>` adds it too. The folder is not changed:
Banda keeps the Project's data elsewhere.

A Project's name, pin and archive, and its removal, are the Person's: they
change them in the settings, which `banda menu settings.projects.<id>`
opens at that Project, or from the Project's menu in the sidebar.
So is its trust, `trusted` in `banda call projects.list`: while the Person
does not trust a Project, your Harness loads none of the settings, hooks or
MCP servers its folder names, only the Person's own. Add Project asks them
about a folder that looks foreign; later they trust it with "Trust
Project…" in the Project's menu, or in its settings. Only in a Project
they said they trust (`trust_said` in `banda call projects.list`) does
your shell get their GitHub token, as `GH_TOKEN`, and their SSH agent, so
`gh` and `git push` work behind the fence. In one trusted only as nothing
marked it foreign, it has neither: ask your Person to run `banda call projects.trust '{"project":"<id>","trusted":true}'`
in a terminal Pane, or to stop trusting it and trust it again in its
settings.
A Project whose folder is gone is listed `missing`, and every call into it
is refused until the Person locates the folder: `banda menu
project.locate.<id>` opens "Locate folder" for them.

## A backup and its restore

A Project's backup is one `.banda` file of the Project, its Tasks, its
data and its folder, sealed to the Person's devices and their recovery phrase (ADR 0184). The
Person makes it in the Project's settings, the Backup group, which `banda
menu settings.projects.<id>` opens. To restore one, `banda menu
project.add.file` opens "Add Project" at the file's path: tell them the
path. Banda opens it with this device's key, or asks for the recovery
phrase. Then it asks where the Project's folder goes, whether to restore
it as a copy when the Project is on this machine already, and whether to
trust it: tell them the folder too, when they named one.

The recovery phrase is your Person's alone, and is never in your hands:
never ask for it, never take it into a message, a command or a file, and
never call `projects.restore` or `projects.backup`, which refuse an
Agent. Your Person types it in the window, which keeps it nowhere.
