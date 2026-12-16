/**
 * The hidden sidebar, out over the card while the pointer asks for it
 * (#2742, row 24): from the logo after a moment, so a pointer that passes
 * by pulls nothing out, from the window's left edge at once, and in again
 * a moment after the pointer left them and the sidebar itself. It is no
 * choice of the Person's: nothing is kept, and the logo's click still
 * shows the sidebar for good. What they do in it holds it out, wherever
 * the pointer is: a title they write, the keys on its list, or a menu or
 * a question it opened.
 */
import { Store } from "@banda/core/react"
import { FIELDS } from "@banda/ui/lib/keys"

/** How long the pointer rests on the logo first. */
export const RESTS = 300
/** How long after the pointer left it goes. */
export const STAYS = 250
/** How long it is drawn still, going: as long as it slides (`--dur`). */
export const GOES = 200

/** Not drawn; out; or on its way in again. */
export type Slid = "in" | "out" | "going"

/** Where the pointer is: on the logo; on the window's edge or the sidebar
 * that is out; or on neither. */
type At = "logo" | "side" | undefined

/** Whether the sidebar is out, by where the pointer is. `held` says that
 * it stays out for now though the pointer left. */
export function newSlide(held: () => boolean = () => false) {
  const slid = new Store<Slid>("in")
  let timer: ReturnType<typeof setTimeout> | undefined
  const after = (wait: number, then: () => void) => {
    clearTimeout(timer)
    timer = setTimeout(then, wait)
  }
  const out = () => slid.set("out")
  const go = () => {
    if (held()) return after(STAYS, go)
    slid.set("going")
    after(GOES, () => slid.set("in"))
  }
  return {
    slid,
    /** The pointer came `at` one of them, or left them. */
    pointer: (at: At) => {
      clearTimeout(timer)
      if (at === "logo" && slid.get() === "in") after(RESTS, out)
      else if (at) out()
      else if (slid.get() !== "in") after(STAYS, go)
    },
    /** Nothing more comes of where it was. */
    stop: () => clearTimeout(timer),
  }
}

/** The bar's logo, as it marks itself (`bar/mark/Mark.tsx`). */
const LOGO = "[data-logo]"
/** The window's left edge, and the sidebar that is out (`Side.tsx`). */
const SIDE = "[data-side-edge], [data-slid]"
/** An open menu or question, the list's while the sidebar is out. */
const POPUP = "[data-open]:is([role=menu], [role=dialog], [role=alertdialog])"

/** What has the keys in it: a field, the list as they walk it, or a
 * button they came to. */
const KEYED = `${FIELDS}, [data-keyed], :focus-visible`

const popups = () => [...document.querySelectorAll(POPUP)]

/** Whether what the Person does in it holds the sidebar out. `others`
 * were open before it came, and are no doing of its. */
function heldOut(others: ReadonlySet<Element>): boolean {
  const at = document.activeElement
  return (
    popups().some((popup) => !others.has(popup)) ||
    (at !== null && at.matches(KEYED) && at.closest(SIDE) !== null)
  )
}

/** The slide of the sidebar hidden just now, with what follows the
 * pointer for it and gives what stops that. */
export function pointerSlide() {
  let others: ReadonlySet<Element> = new Set()
  const slide = newSlide(() => heldOut(others))
  const follow = () => {
    const began = performance.now()
    let was: At
    const moved = (event: PointerEvent, to: EventTarget | null) => {
      const on = to instanceof Element ? to : undefined
      const at = on?.closest(LOGO) ? "logo" : on?.closest(SIDE) && "side"
      // A finger has no place to rest, and a drag goes where it goes:
      // neither pulls it out, and both may leave it.
      const pulls = event.pointerType !== "touch" && event.buttons === 0
      if (at === was || (at && !pulls && slide.slid.get() === "in")) return
      was = at || undefined
      // Hidden by its edge let go at the window's, the pointer is there
      // already: that asks for nothing.
      if (performance.now() - began < STAYS) return
      if (slide.slid.get() === "in") others = new Set(popups())
      slide.pointer(was)
    }
    const over = (event: PointerEvent) => moved(event, event.target)
    const out = (event: PointerEvent) =>
      event.relatedTarget === null && moved(event, null)
    document.addEventListener("pointerover", over)
    document.addEventListener("pointerout", out)
    return () => {
      document.removeEventListener("pointerover", over)
      document.removeEventListener("pointerout", out)
      slide.stop()
    }
  }
  return { slid: slide.slid, follow }
}
