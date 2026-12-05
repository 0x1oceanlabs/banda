# Screen

`platform/screen`, a part of the platform. The screen of this machine as
its Person sees it, for an Agent that works on it (ADR 0155): `screen.shot`
answers one picture of it, and is the tool `screen_shot`; `banda call
screen.shot` gives a Person and a script the same.

- **The engine takes the picture**, not the Agent's shell, so an Agent
  learns one tool and not each system's program. On Linux it runs `grim`,
  where the compositor has wlroots' screencopy, as Hyprland and sway do,
  on the display of the session, taken whole from one place: the engine's
  own where its sockets answer, else the one the user manager says now
  (the engine's `service::session_now`), where the engine started before
  the graphical session or the desktop started again. Where `grim` is not
  there, or the compositor has no screencopy, as GNOME and KDE, the whole
  screen comes from the desktop's portal (`portal.rs`):
  `org.freedesktop.portal.Screenshot` on the session's bus, with no
  program started. The desktop asks the Person the first time, in its own
  dialog; Banda waits 60 s for it and then closes the request, and
  deletes the portal's file once read. No one signed in to a screen, an X11 session, a Person who did not
  allow it, neither `grim` nor a portal: each is answered in words, with
  no picture. macOS and Windows are not built yet, and say so.
- **One picture, and what it is of.** The picture is within 1920 pixels a
  side and 2 MiB, a PNG, or a JPEG where a PNG would be heavier; with it
  the screen's size, which part it is and when. `output` takes one output
  of several, `window` one window. `file` also writes the picture as it
  was taken to a `.png`:
  an Agent's inside its Project's folder.
- **The windows, as the compositor names them.** `screen.windows` (the
  tool `screen_windows`) lists each window's id, class, title and
  workspace, whether it is shown and has the focus; `screen.shot
  {window}` finds one by its id, class or title and has `grim` take its
  place on the screen (`-g`), as it is seen. The engine asks Hyprland
  (`j/clients`, `j/monitors`) and sway (`GET_TREE`) on their own sockets,
  as `hyprctl` and `swaymsg` do (Hyprland's client is `banda-theme`'s),
  and starts no program for it. A window on a
  workspace not shown, and another desktop, are answered in words.
- **Every Agent may look.** Banda adds no permission of its own.
  `screen.toml`'s `[agents] enabled` turns the tool off for all Agents on
  this machine, and only the Person changes it.

It is a part of the platform, beside the machines and the devices: the
screen is the machine's, in no Project, and its settings file is one the
Agents section of Settings names, as it names the Harnesses'.

Not built yet: one output or window through the portal, X11, macOS and
Windows.

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its
  contract. `desktop.rs` finds the session on the screen, `take.rs` takes
  the picture, `portal.rs` asks the desktop's portal for it, `windows.rs`
  asks the compositor for its windows, `picture.rs` holds it within its
  bounds, `settings.rs` reads `screen.toml`.
- **`engine/tests/compositor/`**, the tests' compositor: what `grim` is
  there.
- **`skill/`**, its topic of the Banda skill.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0155](../../docs/adr/0155-an-agent-sees-the-screen-of-its-machine.md): An Agent sees the screen of its machine

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
