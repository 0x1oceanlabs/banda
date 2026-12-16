/**
 * The hidden sidebar, out over the card while the pointer asks for it
 * (#2742, row 24): from the logo after a moment, so a pointer that passes
 * by pulls nothing out, from the window's left edge at once, and in again
 * a moment after the pointer left them and the sidebar itself. It is no
 * choice of the Person's: nothing is kept, and the logo's click still
 * shows the sidebar for good.
 */
import { Store } from "@banda/core/react"

/** How long the pointer rests on the logo first. */
export const RESTS = 300
/** How long after the pointer left it goes. */
export const STAYS = 250
/** How long it is drawn still, going: as long as it slides (`--dur`). */
export const GOES = 200

/** Not drawn; out; or on its way in again. */
export type Slid = "in" | "out" | "going"

/** What is out now, and what the pointer says of it. */
export function newSlide() {
  const slid = new Store<Slid>("in")
  let timer: ReturnType<typeof setTimeout> | undefined
  const after = (wait: number, then: () => void) => {
    clearTimeout(timer)
    timer = setTimeout(then, wait)
  }
  return {
    slid,
    /** The pointer came on the logo. */
    logo: () => {
      if (slid.get() === "in") after(RESTS, () => slid.set("out"))
      else {
        clearTimeout(timer)
        slid.set("out")
      }
    },
    /** It came on the window's edge, or on the sidebar. */
    over: () => {
      clearTimeout(timer)
      slid.set("out")
    },
    /** It left what it was on. */
    left: () => {
      if (slid.get() === "in") return clearTimeout(timer)
      after(STAYS, () => {
        slid.set("going")
        after(GOES, () => slid.set("in"))
      })
    },
    /** Nothing more comes of what it was on. */
    stop: () => clearTimeout(timer),
  }
}
