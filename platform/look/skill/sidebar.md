---
name: sidebar
description: Arrange Banda's sidebar - group by Project, choose card lines and order Your turn - in ~/.config/banda/sidebar.toml.
---

# The sidebar

`~/.config/banda/sidebar.toml` controls the list on this machine. The
sidebar's View menu writes one key at a time and keeps the others. If
there is no file yet, it starts with this template.

<!-- include ../sidebar.toml -->

## The view

- `group = "none"` shows the Inbox by section. This is the default.
  `group = "project"` shows the same cards under their Projects. In
  Projects, `[projects]` `origin = true` groups copies with the same
  Git origin across machines. Set it to `false` to list them separately.
- `card = 1` shows one line. `card = 2` adds the question, result or work.
  Both apply to the sidebar and the small inbox under the Bar’s counts.
  The default `"section"` and a saved `3` give two lines in the sidebar
  and three in the small inbox. Write `1` or `2` for a new choice.
- Under `[inbox]`, `order = "oldest"` puts the oldest call first in Your
  turn. This is the default. `"newest"` reverses the order. Alt+U still
  goes to the oldest call first.
- In the Inbox, click a section heading to fold or unfold its cards.
  The older `[inbox]` keys `open` and `working` have no effect on the
  section list.

## Earlier settings

The Window ignores `[sort]` `by` and `[projects]` `order`. They remain
readable for compatibility.

Banda reports retired keys at their lines and applies the rest of the
file. Remove `preset`, the old `[group]` and `[row]` tables, and `list`
and `new-thread` under `[projects]`. Replace `group = "machine"` with
`group = "none"` and `card = "auto"` with `card = 1` or `card = 2`.

## Machines

With more than one machine, `[machines]` `rows` controls how cards
identify another machine. The default `"named"` includes the name where
the layout has room, such as a two-line card under a Project. In the
Inbox a two-line card shows just the icon. Choose `"icon"` to leave out
the name everywhere, or `"off"` to leave out both. Set `this-too = true`
to include this machine.

## Arcs

`[arcs]` `tasks = false` keeps an Arc's Tasks in its Tasks tab and
takes them out of the sidebar. Pinned Tasks stay in Pinned and archived
ones stay in the Archive. The Bar still counts a Task that asks the
Person.

## Common requests

| Request | Table | Setting |
| --- | --- | --- |
| Group my Tasks by Project | Top level | `group = "project"` |
| Keep clones separate | `[projects]` | `origin = false` |
| One line per card | Top level | `card = 1` |
| Two lines in both lists | Top level | `card = 2` |
| Newest call first | `[inbox]` | `order = "newest"` |
| Identify a machine by its icon alone | `[machines]` | `rows = "icon"` |
| Hide machine icons and names on cards | `[machines]` | `rows = "off"` |
| Show this machine too | `[machines]` | `this-too = true` |
| Keep my Arcs' Tasks out of the list | `[arcs]` | `tasks = false` |
| Offer half an hour and Friday afternoon in Later | `[later]` | `presets = ["30m", "fri 14"]` |

Later accepts up to eight presets. Use a duration (`45m`, `2h`), a time
(`18:00`) or a day with an optional time (`tomorrow 9:00`, `mon 9:00`,
`next week`). Banda reports and skips any preset it cannot read.
