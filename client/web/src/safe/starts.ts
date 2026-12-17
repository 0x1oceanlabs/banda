/**
 * Whether the window's starts break (ADR 0039, decision 2). A start that
 * does not draw its workspaces and stay up a few seconds broke; after two
 * in a row, the window offers to open without the workspaces. Kept in the
 * window's own storage, as its view is: the starts that did not go well.
 */

import type { Device } from "@banda/core"

const STARTS = "banda.starts"

/** How long a start stays up, its workspaces drawn, to have gone well. */
const WELL = 5000

/** Starts in a row that broke, before the window offers to open without
 * the workspaces. */
export const OFFER_AFTER = 2

/** Whether this page's start began, and neither went well nor ended as the
 * page itself asked. */
let begun = false
/** How many things the page waits for before its window is drawn. */
let waiting = 0
/** Whether the page was left, or is out of sight. */
let left = false
/** Whether this start is among those kept as broken. */
let counted = false

/** Keeps this start as broken from its beginning until it went well, but
 * not while the page is left as it waits: that says nothing of the window.
 * One that ends in sight, as a tab its window's drawing takes down, is
 * kept. Gives back how many were kept before. Storage that cannot be read
 * or written says none: the window opens as usual. */
function keep(): number {
  const counts = begun && !(left && waiting > 0)
  try {
    const broken = Number(localStorage.getItem(STARTS)) || 0
    if (counts !== counted) {
      const now = broken + (counts ? 1 : -1)
      if (now > 0) localStorage.setItem(STARTS, String(now))
      else localStorage.removeItem(STARTS)
      counted = counts
    }
    return broken
  } catch {
    return 0
  }
}

/** A start begins: how many starts in a row broke before it, as each
 * that began and did not go well. */
export function starting(): number {
  begun = true
  return keep()
}

/** This start ends as the page itself asks, to be served again: it did
 * not break. */
export function servedAgain(): void {
  begun = false
  keep()
  location.reload()
}

const seen = (event?: Event) => {
  left = event?.type === "pagehide" || document.hidden
  keep()
}

/** The page waits for the window's code, or for its machine to let it in:
 * left meanwhile, its start did not break. A phone may end a page out of
 * sight with no word, so that counts as left until it is back. Gives back
 * what ends this wait, as an effect does. */
export function waits(): () => void {
  waiting++
  // Heard once however many wait: the same listener is added once.
  for (const on of ["pagehide", "pageshow"]) addEventListener(on, seen)
  document.addEventListener("visibilitychange", seen)
  seen()
  return () => {
    waiting--
    keep()
  }
}

/** This start went well. */
function wentWell(): void {
  begun = counted = false
  try {
    localStorage.removeItem(STARTS)
  } catch {
    // Storage that cannot be written counts no starts either.
  }
}

/** This start went well once it stands `WELL` ms, be it on a card that
 * says why no window is shown. Gives back what stops that wait, as an
 * effect does. */
export function stands(): () => void {
  const well = setTimeout(wentWell, WELL)
  return () => clearTimeout(well)
}

let told = false

/** This start drew its workspaces: `device` is told how long after the
 * page began, once a page, and the start goes well as it `stands`. Gives
 * back what stops that wait. */
export function drew(device: Pick<Device, "problems">): () => void {
  if (!told) {
    told = true
    device.problems.started(performance.now())
  }
  return stands()
}
