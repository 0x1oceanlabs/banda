---
status: accepted
date: 2026-12-03
---

# A device with no machine of its own shows the look of the machine that serves it

_It amends ADR 0100 (decision 1: where the web works a theme out) and
ADR 0101 (decision 2: what is left of E5, the web page's look). Code is
cited from main at `6ad4ece4`._

ADR 0100 left one thing open: "Where the web works a theme out is decided
with the web." The web is here (SE5, SE6), and it has no look at all.

**Where it stands.**

- The desktop window gets its look from a child of Electron main,
  `banda look --follow --with-parent` (`client/desktop/src/look.ts`),
  which reads its machine's `look.toml` and theme folders and prints the
  whole `Look`. Main hands it to the page over the bridge.
- A browser tab and the phone have no main and no files. The engine
  serves no look, and `keys.settings_read` refuses `look.toml`. So they
  draw Banda's defaults, and the keys, the Sidebar's arrangement and each
  module's file, which ride in `Look`, are defaults there too.
- The window's plan and the roadmap gave WS11 this try: "a theme picked
  in a browser tab is the one the desktop window shows". That makes the
  pick shared, while `docs/window.md`, rule 5, ADR 0100, decision 1, and
  ADR 0101, decision 3, say which theme, the mode and the glass are the
  device's.

Roma, 2026-12-03: the pick is each device's own, and a device with no
pick shows its machine's theme and follows it.

## Decision

1. **Which theme, the mode and the glass stay the device's.** Nothing in
   ADR 0100 or ADR 0101 changes there. A theme picked on one device never
   changes what another device with a pick of its own shows. The plan's
   and the roadmap's try for WS11 is reworded.

2. **A machine's engine serves its machine's look.**
   - `look.read` answers with the `Look` as that machine works it out:
     its own `look.toml`, its theme folders and what its system says of
     itself. It takes no parameters. The engine says a fact when the look
     changes, and `look.themes` lists the themes that machine has.
   - The engine is the one that watches those files on a machine. `banda
     look` stays the same command and prints the same text.
   - The `Look` still carries both schemes when the mode follows the
     system, so light or dark is picked where the screen is.

3. **A device with a machine of its own follows its own machine's
   engine.** The desktop window asks the engine of the machine it runs
   on, also while it shows another machine's Tasks. The `banda look`
   child of main and `--with-parent` go. What only the device knows it
   still names itself: the system's accent and contrast (`device.json`),
   and on Hyprland the compositor's socket, which a machine's service
   does not have.

4. **A device with no machine of its own has no pick.** A browser tab and
   the phone show the look of the machine that serves them the page, and
   follow it as it changes.
   - Light or dark is the device's: the page reads the system's
     (`prefers-color-scheme`) and takes that scheme of the `Look`.
   - There is no desk under a browser tab, so it draws the solid colours,
     never the glass.
   - The Person's settings that ride in `Look` (the keys, the Sidebar,
     each module's file) reach the tab and the phone by the same road,
     until ADR 0101's sync gives them one of their own.
   - As built, 2026-12-18 (#4198): the engine holds it. A change of a
     key that is the machine's own window's (ADR 0101, decision 3, the
     `device` class) from another device at its door is refused, in
     words that say where to change it.

5. **The theme is worked out on a machine, never in the page.** No
   resolver is built for the browser. This settles ADR 0100, decision 1,
   last point: of its two roads, the host works it out.

## Its limits

- A tab or a phone cannot pick a theme of its own. When a Person asks for
  that, the pick is kept with that device's record on the machine, and
  `look.read` takes it as a parameter; neither is built now.
- A tab does not take its device's accent or font: it shows the serving
  machine's.
- A tab that reaches a second machine's Tasks through the first keeps the
  first machine's look.

## Consequences

- `platform/look` gains `look.read`, `look.themes` and the fact; the
  generated contract carries them.
- `client/web`'s browser device answers `look.current()` and
  `look.listen()` from the engine; the desktop's keeps the bridge.
- `client/desktop/src/look.ts` loses the child once main follows the
  engine; `banda look --with-parent` is removed with it.
- The plan is in [#2050](https://github.com/0x1oceanlabs/banda/issues/2050).
