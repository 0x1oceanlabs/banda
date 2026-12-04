---
status: proposed
date: 2026-12-04
---

# An Agent sees the screen of its machine

_It serves [what we build](../what-we-build.md), principles 3 and 7:
everything is an App, and Banda is an adapter that holds no Agent back by
itself. It follows ADR 0061 (a tab's picture) from a tab to the whole
screen, and keeps ADR 0115: the fence is off, and this does not lean on
that._

Roma, on 2026-12-04 (translated): "let's do both steps, because the tool
is needed", of an Agent that sees the screen as the Person does.

## Where it stands

An Agent sees a tab of Banda's browser (`browser_screenshot`, ADR 0061)
and reads an App's screen as text (`<app>_screen`, ADR 0139). It does not
see the machine's screen: a program's window, the dock, a dialog of the
system, what the Person points at.

On arc an Agent took a picture of the screen with `grim`, which worked
only by chance: the fence is off, so its shell reaches the session's
socket, and it named `WAYLAND_DISPLAY` itself, which the engine had not
given it (the engine's own fix is in its PR, not here). With the fence
on, its shell sees no display at all (ADR 0083). And the road is not the
same on any two systems: `grim` on Hyprland and sway, a portal that asks
on GNOME and KDE, `screencapture` on macOS, another API on Windows.

## Decisions

1. **The screen is an App of the engine's, `screen`**, as the clock and
   the devices are. Its method `screen.shot` is an Agent's tool,
   `screen_shot`, and `banda call screen.shot` gives a Person and a
   script the same. An Agent learns one tool, not each system's program.

2. **It is the screen of the machine the Task runs on**, the session the
   engine's Person is signed in to there: where the work runs, as its
   shell, its files and its tabs (principle 9). A machine with no one
   signed in to a screen, as a server, answers so, in words, and takes
   no picture.

3. **It answers one picture and what it is of**: one image, as
   `browser_screenshot` answers (the kernel's `Picture`, MCP's image
   content), within 1920 × 1920 px and 2 MiB, and in text the screen's
   size, which part it is and when. With `{output}` it is one output of
   several; with `{window}` one window, where the system names windows;
   with `{file}` it writes a PNG there too, for a picture to send or
   keep.

4. **The engine takes it, not the Agent's shell.** So it works the same
   with the fence on, and the shell keeps no road to the display for it.
   The engine takes it with what the system has: on Linux the
   compositor's own way where there is one (wlroots' screencopy, as
   `grim`), else the desktop portal, else X11; on macOS
   ScreenCaptureKit; on Windows its capture API. A system where it
   cannot says why, as "GNOME asks the Person first: allow Banda once in
   the dialog on the screen".

5. **Who may, and what the Person sees** — Roma chooses:
   - **A (picked):** every Agent may, as it may read the Person's files
     today. Each picture is said in its Task as a line, "looked at the
     screen", with the picture under it, so the Person sees what the
     Agent saw. Settings → Agents has a switch to turn it off for all.
   - **B:** off until the Person turns it on in Settings, as tab
     pictures are today (ADR 0061, `screenshots = false`).
   - **C:** an Agent asks the first time in each Task, and the Person
     answers once for that Task.

   A is principle 7: Banda adds no permission of its own, and the
   Person sees everything an Agent does. B and C are each a gate Banda
   adds.

6. **macOS and Windows ask their own permission.** macOS asks the
   Person once to let Banda record the screen; until they do, the tool
   answers where to allow it. That is the system's and not Banda's, and
   Banda asks it only when an Agent first calls.

## Not decided here

- **Acting on the screen**: a click, a key, a drag in a program's
  window. It is the next ADR, once seeing is tried; `cua-driver`, already
  on arc, is one road to read there.
- The screen of a device, as the phone or the Mac whose window shows a
  Task that runs on arc. Today the tool sees the machine's, as
  decision 2 says.
- A video, or pictures one after another.

## Plan

1. The engine gives what it starts the session's display (its own PR,
   a bug of `engine/src/service.rs`: an engine that starts before the
   graphical session gives no Agent the display).
2. `screen.shot` on Linux, with Hyprland and sway first (arc, devbox),
   then the portal; the tool and the topic of the Banda skill; the line
   in the Task (a mock first).
3. macOS (the Mac), with its permission.
4. Windows (superasus).
5. The try: a real Agent asked "what is in the dock now", with no
   other hint, on each system.

## Consequences

- An Agent checks a change in any program's window by looking, as a
  Person does, and not only in Banda's browser.
- Everything on the screen is in the picture: a message, a password on
  the screen of another program. With A, the Person sees each picture
  in the Task, and turns the tool off in one place.
- **How it is checked.** A test of `screen.shot`'s answer on a fake
  compositor (its size, its bounds, the refusal without a screen); on
  arc a picture of a real screen in a trial; on the Mac and Windows by
  hand, listed for Roma.
