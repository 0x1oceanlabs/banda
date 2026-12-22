/**
 * How what an action opens goes, by where it was asked (ADR 0134): by a
 * click in a tile, into the Group of the Thread that tile is or stands
 * with (decision 1); else by a key, the Banda menu, the sidebar or
 * `banda act`, which the new window's card opens as its + does (#3956).
 */
import type { Shell } from "./actions"

/** `shell` as a click in the tile `from` runs an action: what the action
 * opens goes as that click asks, into the Group of the Thread `from` is
 * or stands with (ADR 0134, decision 1). */
function clickedIn(shell: Shell, from: string): Shell {
  return {
    ...shell,
    open: (pane, project, how) =>
      shell.open(pane, project, { from, via: "click", ...how }),
    // Kept from Quick Look, it opens as from this tile too.
    peek: (pane, project, how) => shell.peek(pane, project, { from, ...how }),
    // An action it runs in turn, as `file.attach` a Task's, runs so too.
    run: (action, args, by, ...then) =>
      shell.run(action, args, by ?? from, ...then),
  }
}

/** `shell` as a key, the Banda menu, the sidebar or `banda act` runs an
 * action: what it opens says so (`via: "key"`), and in the new window's
 * card goes as the card's + does (#3956). */
function keyed(shell: Shell): Shell {
  return {
    ...shell,
    open: (pane, project, how) =>
      shell.open(pane, project, { via: "key", ...how }),
  }
}

/** `shell` as an action runs it, asked `from` a tile or not. */
export const askedFrom = (shell: Shell, from?: string): Shell =>
  from === undefined ? keyed(shell) : clickedIn(shell, from)
