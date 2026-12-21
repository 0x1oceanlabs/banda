---
name: sidebar
description: Arrange Banda's sidebar - group by Project or not, a card's lines, the Inbox's order and parts - in ~/.config/banda/sidebar.toml.
---

# The sidebar

`~/.config/banda/sidebar.toml` arranges the sidebar, the Person's inbox
of their Agents' work (ADR 0098): how the list is grouped, how many
lines a card has, and what the Inbox shows. Its keys lie over Banda's
defaults.

The view menu in the sidebar's foot writes the keys of the view below
into this file, one at a time, and keeps everything else. If the file is
not there yet, it starts as this template:

<!-- include ../sidebar.toml -->

## The view

- `group`: `"none"`, one list, the Inbox (the default); or
  `"project"`, each Project under its header.
- `card`: how many lines a card has. `"section"` (the default): in the
  new window's sections, two in Your turn and one elsewhere; the old
  window draws it as 3. Or the same everywhere, the small inbox too:
  `3`, its mark and title, what it says, its Project, machine and
  Harness, which the new window draws as 2; `2`, the first two, the
  machine's icon on line 1; or `1`, line 1 alone.
- `[inbox]`: `order` is Your turn's, `"oldest"` first (the default, so
  no one waits forever) or `"newest"`. Alt+U walks the oldest first
  whatever it says. `open = false` leaves Open out of the Inbox, and
  `working = false` its Working shelf.

## Keys no longer used

ADR 0098 put these out of use: `preset`, `[group]` and its keys
(`by`, `states`, `bottom`, `folded`, `limit`, `empty`), `[row]` and its
keys (`lines`, `hide`, `line1`–`line3`), `[projects]` `list` and
`new-thread`; `group = "machine"`, which reads as `"none"`; and
`card = "auto"`, which reads as `"section"`. A file
that still says one is told so at its line; the key is left out and the
rest of the file holds. Take the line out, and write `group` or
`card` instead where one says the same.

## Machines

With another machine in `hosts.toml` (ADR 0095), the window names it by
the name and icon it gives itself: on its cards, before the account's
emblem, on a label over its Projects, grouped by Project, and in its
Panes' headers, always.
`[machines]` `rows` says how its cards show it: `"named"`, its icon and
name (the default), `"icon"` alone, or `"off"`, on no card at all.
This machine is not named, unless `this-too = true`. With one machine
nothing is named, and these keys change nothing.

## Arcs

`[arcs]` `tasks = false` takes the Tasks an Arc leads out of the new
window's sections: each is then found in its Arc's Tasks tab. A pinned
one stays, and an archived one stays in the Archive. One that asks the
Person is still counted by the bar, and keeps inbox zero away.

## Asked for, and what to set

- "Group my Tasks by Project": `group = "project"`.
- "Smaller cards" or "one line each": `card = 2` or `card = 1`.
- "Cards as they were": `card = "section"`, or take the line out.
- "The newest call first": `[inbox]` `order = "newest"`.
- "Only what is my turn in the Inbox": `[inbox]` `open = false` and
  `working = false`.
- "Only the other machine's icon on its rows": `[machines]` `rows = "icon"`.
- "No icon of another machine on its Tasks": `[machines]` `rows = "off"`.
- "Show this machine too": `[machines]` `this-too = true`.
- "Keep my Arcs' Tasks out of the sidebar": `[arcs]` `tasks = false`.
- "The Later picker offers half an hour and Friday afternoon": `[later]`
  `presets = ["30m", "fri 14"]`. Each is said as the picker's field reads
  it: a while (`45m`, `2h`), a time (`18:00`), or a day and its time
  (`tomorrow 9:00`, `mon 9:00`, `next week`). Eight at most; one it cannot
  read is named as a problem and left out.
