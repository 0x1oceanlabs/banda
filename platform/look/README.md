# Look

`platform/look`, a part of the platform. How Banda looks on a machine
(ADR 0007): the theme, which `platform/theme` finds and turns into tokens,
under the Person's `look.toml`, resolved into CSS variables. The sidebar's
arrangement (`sidebar.toml`), the keys (`keys.toml`) and each part's
settings file come with it, as one `Look`.

`banda look` prints it with no engine, and `banda look --follow` again on
each change, for a script or a bar. The machine's engine serves the same
look to every client: the desktop window on that machine, and a device
with no files of its own, as a browser tab and the phone (ADR 0146,
decisions 2 and 3):

- `look.read` answers the `Look` as `banda look` prints it on this machine.
  It takes no parameters. It carries both schemes when the mode follows
  the system, so light or dark is picked where the screen is.
- `look.themes` lists the themes this machine has, as `banda look themes`.
- `look.changed` is a stream of the look's `rev`: first as it is, then
  again each time `look.read` answers otherwise. A client reads again on
  each, and asks on no timer.

In `sidebar.toml`, `group` selects Inbox or Projects. Under `[projects]`,
`origin` defaults to true. Projects with the same Git origin can share a
heading across machines. Their folders stay where they are. Set `card`
to `1` or `2` for that many lines in both the sidebar and the small inbox.
The default `"section"` and a saved `3` give two lines in the sidebar
and three in the small inbox. Clicking a heading folds its section.

Under `[bar]` in `look.toml`, the clock starts in the Edit bar tray.
The engine respects an explicit `off` list, including `[]`. Without one,
placing `clock.now` in a part keeps it on the Bar. The Window ignores the
retired `workspaces.list` and `window.flow` entries in saved lists.

One follower in the engine reads the look for every client. The engine's
one watcher tells it of a change in the folders its files are in; it then
reads again only when those files hold something else. A file that does
not read keeps the last good look, with what is wrong in `problems`, as
`--follow` does.

`look.read` answers the files as they are when it is asked, not as the
watcher last told: it wakes the follower, which checks whether its files
hold something else and reads them again if so, and answers once a check
that started after the ask is done. So a window that writes `device.json`
as it starts and asks at once has what it wrote in its first look. Asks
that come together share one check, and one that finds nothing changed
reads a few small files and resolves nothing. With the follower gone, as
when the engine's watcher has stopped, it answers the look that was kept.

**Saved shortcuts.** When a `keys.toml` line names a retired window
action in its old scope (#5010), the key stays free. The look reports
which line to update. This keeps a default such as Alt+W from closing a
Pane after an upgrade. A scoped binding marked `retired` also keeps the
window's key from taking over while the focus is in that scope. A line
freeing a retired default is still valid. No file is rewritten.

The look resolves earlier bindings of `pane.next-height` to
`column.previous-width`, and both `pane.focus-…-or-workspace` bindings
to the card's arrows (#5050). An operation kept for `banda act` alone
has `formerKeys` in its manifest. The look recognizes a line freeing one
of those keys and reports a line trying to bind the operation itself.
`engine/src/keys/actions.rs` holds the declarations, the two lookups
and the check on arguments shared by a key and an act.

**On Hyprland** a machine's service has no session, so no compositor's
socket of its own. The desktop window names the folder of Hyprland's
sockets in `device.json`, beside what the system says of itself (ADR 0146,
decision 3), and the engine's look asks Hyprland through it, so `look.read`
has the compositor's corners, border and gaps, as `banda look` in a
terminal there. The follower hears Hyprland reload its config through it
too, which changes no file. With none named, as before a window ran there,
or its socket gone, `look.read` answers without them.

**The corners** are five levels (ADR 0080, decision 6), resolved in
`corners`: the window's and a control's as the layers say them, a tile's
the window's less the outer gap, a card's the tile's less 8 but never
below a control's, a chip's 0.6 of a control's but never above it. A
theme says a card's or a chip's outright with `[shape] card` and `small`,
as `banda` and Banda macOS do (card 14, control 11, small 8; ADR 0100,
decision 11, amended 2026-12-17). A layer that says its own window, tile
or control, a theme over the one it extends, Hyprland's or the Person's
`look.toml`, works its card and chip out of them unless it says them too
(`Settings::over`).

**The desktop's names** are the session's too (`XDG_CURRENT_DESKTOP`),
and they say which reader finds the desktop's wallpaper for Banda's glass.
The desktop window writes them in `device.json` on Linux, and the look
takes them from there where its own environment names none, as in the
machine's service; where the environment names a desktop, as in a
terminal, that one holds. The rule is in one place, the wallpaper's
(`platform/theme/src/wallpaper.rs`). With none named either way, the desk
is solid, as before a window ran there.

**Who reads it.** The desktop window, which follows the engine of the
machine it runs on, also while it shows another machine's Tasks
(`client/desktop/src/look.ts`; ADR 0146, decision 3): Electron main asks
`look.read` on each new `rev` and hands the page each look, and it writes
`device.json` before it asks. And a browser tab and the phone, which
follow the look of the machine that served them the page (`machineLook`
in `client/web/src/boot/browser.ts`; decision 4): solid, as there is no
desk under a tab, and in their own system's light or dark.

## Where things are

- **`engine/`**, the crate `banda-look`: the look and how it is resolved
  (`src/lib.rs`, whose head says the layers), its CSS variables and five
  corners (`src/vars.rs`), reading and checking settings files
  (`src/problem.rs`), following files on disk (`src/follow.rs`), the
  settings files it describes, and its part in the engine (`src/module.rs`),
  whose `methods!` table is its contract.
- **`look.toml`**, **`sidebar.toml`**, **`keys.toml`**: what each file can
  say, every key with its default. **`later-words.json`**: the words of a
  time the Rust and the window's field both read.
- **`skill/`**, its topics of the Banda skill.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0007](../../docs/adr/0007-the-look-a-palette-from-omarchy-and-the-tiles-in-one-file.md): The look: a palette from Omarchy, and the tiles' gaps, borders and motion in one file
- [ADR 0016](../../docs/adr/0016-settings-is-a-window-that-edits-the-files.md): Settings is a Pane that edits the files
- [ADR 0100](../../docs/adr/0100-the-look-splits-in-three-and-each-platform-has-a-banda-theme-that-follows-it.md): The look splits in three, and each platform has a Banda theme that follows it
- [ADR 0101](../../docs/adr/0101-machines-are-peers-and-there-is-no-home-host.md): Machines are peers, and there is no home host
- [ADR 0146](../../docs/adr/0146-a-device-with-no-machine-of-its-own-shows-the-look-of-the-machine-that-serves-it.md): A device with no machine of its own shows the look of the machine that serves it

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
