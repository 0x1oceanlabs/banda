---
name: keys
description: Banda's keys, shortcuts and keybindings - bind, free or reset a key with `banda keys`, move the mod, say how to undo it; and run an action by its id with act.
---

# Keys

Every key Banda or an App answers is an action's, and the Person's own
keys are lines of `keys.toml` over Banda's (ADR 0071). Change them with
`banda keys` in your shell, under your own pass: it writes the file as
the Person's editor would, and refuses a line Banda would not take,
saying why. They are commands and no tools of `banda mcp`: an Agent binds
a key seldom.

Only the Person binds a key that acts as them, one that sends words to an
Agent or runs or opens something outside Banda, as `task.new` with
`ask`: write no such line in `keys.toml`, by a command or an edit,
and give them the line instead (ADR 0083).

## When the Person asks for a key

"Give the focused side the whole card on Alt+M", "a new terminal on
Ctrl+Alt+Return", "my Alt is AeroSpace's, move Banda to Ctrl+Alt":

1. Find the action by words of its title, as
   `banda keys_list --find "panel whole card"`. Never guess an id. With no
   `--find` it lists every action, which is long.
2. Bind it, as `banda keys bind Alt+M column.maximize`: with the args it
   takes, and in its scope's table for an action of a scope
   (`banda keys bind --help` says how; the topic `modules` lists each
   module's scopes). In a scope's table a key may be held with no mod;
   in a field's scope, as the composer's, not one the field would type.
3. Tell the Person what changed, as the command said it, and that
   `banda keys reset` with the same key undoes it. Ctrl+Alt+Shift+K brings
   Banda's own keys back until keys.toml changes.

When it refuses, say why, and offer what would work: the action's right
id, the args it takes, another key. When it refuses a key as only the
Person's to bind, give them the line, for them to add to `keys.toml`
themselves.

## Running an action yourself

What a key does, you do with the `act` tool, or `banda act <id>
[--args JSON]` in a terminal: it runs one of Banda's actions in your
Person's window by its id, as its key does. "Put a terminal beside you"
is `act` with `terminal.new`; `overview.toggle` shows the Overview;
`column.maximize` gives the Agent or the side panel the whole card when
both are visible. Run it again to see both.

1. Find the action by words of its title with `banda keys_list --find`,
   with what it takes and its scope; never guess an id.
2. Run it. It acts where your Person is now: on the Pane in focus, in
   their Project. An action of a scope, as `browser.reload`, runs only
   while the Pane in focus is of that scope, and says so otherwise.
3. It goes through the engine, so it works behind the fence. With no
   window open it says so: nothing ran.

It moves what your Person looks at, so run what they asked for, and say
what you did. What acts as them is theirs alone: an action that sends
words to an Agent, or runs or opens something outside Banda, as
`task.new` with `ask`, Paste, and what is written and sent in a field,
as the Composer's Send, are refused; tell them what to do in the window
instead (ADR 0083).

## A key the desktop may hold

Banda's keys hold the mod, Alt unless `keys.toml` moved it. A system's
tiling may take Alt or Super first (AeroSpace, i3, Hyprland, Rectangle),
and then the key never reaches Banda. When the Person names such a
desktop, or a key bound does nothing, say so, and offer another key or
the mod: `banda keys mod Ctrl+Alt` moves every Banda key, and the
Person's lines with it.
