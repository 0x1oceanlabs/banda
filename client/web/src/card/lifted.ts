/**
 * What the pointer carries in the new window, a tab of the side panel or a
 * widget of the Bar (#2742, rows 34 and 41): past a click it is lifted and
 * tilts under the pointer, and let go it flies to the cell left for it, or
 * back. Esc puts it back. Who carries it says where it would stand and
 * draws the cell; this holds the pointer and the picture that flies.
 *
 * The one under the pointer is a copy, over the page, as what it was
 * lifted from scrolls, or draws it no more.
 */
import { THRESHOLD } from "@banda/ui/lib/borders"
import { swallowClick } from "@banda/ui/lib/swallow-click"
import { cn } from "@banda/ui/lib/utils"

/** A press that may carry something. */
export type Press = {
  pointerId: number
  clientX: number
  clientY: number
}

export type Carries = {
  /** It is past a click: the picture is lifted from it. Its middle rides
   * `middle` from the pointer from now on (`heldAt`). */
  lifted: (middle: { x: number; y: number }) => void
  /** The pointer is at `to`: first right after `lifted`, before the page
   * drew what that said, and last where it lets go. */
  over: (to: PointerEvent) => void
  /** It is let go, or put back where `kept` is false: the cell it flies
   * to, drawn now; none, it flies back. */
  dropped: (kept: boolean) => DOMRect | undefined
}

/** What a carry hears of its pointer. */
type PointerName =
  "pointermove" | "pointerup" | "pointercancel" | "lostpointercapture"

/** The point of a thing in `box` the hand holds from `press` on: the
 * press while it lies inside the box, as on a tab or a widget; else the
 * box's middle, so the copy rides under the pointer, as a tab lifted from
 * its Pane with the mod held does (#4505). */
export function heldAt(
  { clientX: x, clientY: y }: Press,
  box: DOMRect
): { x: number; y: number } {
  const inside =
    x >= box.left && x <= box.right && y >= box.top && y <= box.bottom
  return inside
    ? { x, y }
    : { x: box.left + box.width / 2, y: box.top + box.height / 2 }
}

/**
 * Carries `thing` from `press` on, once it moves past a click; `holder`
 * holds the pointer from there, and stays in the page while `thing` may
 * go. Answers what ends it under a hand that still holds it, which is
 * nothing once it ended.
 */
export function carried(
  press: Press,
  thing: HTMLElement,
  holder: HTMLElement,
  does: Carries
): () => void {
  const { pointerId, clientX: x0, clientY: y0 } = press
  const box = thing.getBoundingClientRect()
  const held = heldAt(press, box)
  const heard = new AbortController()
  let fly: HTMLElement | undefined
  const move = (to: PointerEvent) => {
    const [dx, dy] = [to.clientX - x0, to.clientY - y0]
    if (!fly) {
      if (Math.hypot(dx, dy) < THRESHOLD) return
      holder.setPointerCapture(pointerId)
      fly = flying(thing, box)
      document.documentElement.dataset.drag = "move"
      does.lifted({
        x: box.left + box.width / 2 - held.x,
        y: box.top + box.height / 2 - held.y,
      })
    }
    fly.style.translate = `${to.clientX - held.x}px ${to.clientY - held.y}px`
    does.over(to)
  }
  const finish = (keep: boolean, released = true) => {
    if (heard.signal.aborted) return
    heard.abort()
    if (!fly) return
    delete document.documentElement.dataset.drag
    swallowClick(released)
    land(fly, box, does.dropped(keep))
  }
  const onKey = (key: KeyboardEvent) => {
    if (key.key !== "Escape" || !fly) return
    key.preventDefault()
    key.stopPropagation()
    finish(false, false)
  }
  // The window's, as what is carried may go meanwhile: its Pane closed by
  // an Agent, or another Task in the card.
  const on = (name: PointerName, act: (to: PointerEvent) => void) =>
    window.addEventListener(
      name,
      (to) => to.pointerId === pointerId && act(to),
      { signal: heard.signal }
    )
  on("pointermove", move)
  on("pointerup", (to) => {
    if (fly) does.over(to)
    finish(true)
  })
  on("pointercancel", () => finish(false))
  on("lostpointercapture", () => finish(false))
  window.addEventListener("keydown", onKey, {
    signal: heard.signal,
    capture: true,
  })
  // Ended under a hand that still holds it: its release is no click.
  return () => finish(false, false)
}

/** What something finds a part of the page by, which the copy lets go. */
const NAMES = [
  "role",
  "title",
  "data-carries",
  "data-details",
  "data-details-tab",
  "data-pane",
  "data-sways",
  "data-widget",
]

/** The look of the copy: over everything, lifted and tilted, and flat
 * again as it lands. */
const CARRIED =
  "pointer-events-none fixed z-carried scale-108 -rotate-2 bg-popover text-ui text-foreground shadow-tile ring-1 ring-border transition-[scale,rotate] duration-(--dur-fast) ease-(--ease) in-data-still:transition-none motion-reduce:transition-none starting:scale-100 starting:rotate-0 data-[carried=landing]:scale-100 data-[carried=landing]:rotate-0 data-[carried=landing]:transition-[translate,scale,rotate] data-[carried=landing]:duration-(--dur) in-data-still:data-[carried=landing]:transition-none motion-reduce:data-[carried=landing]:transition-none"

/** A copy of `thing` over the page, where it stands. It is only a picture:
 * nothing finds it by a name, and it takes no press. */
function flying(thing: HTMLElement, box: DOMRect): HTMLElement {
  const fly = thing.cloneNode(true) as HTMLElement
  for (const one of [fly, ...fly.querySelectorAll("*")])
    for (const name of NAMES) one.removeAttribute(name)
  fly.setAttribute("aria-hidden", "true")
  fly.dataset.carried = ""
  delete fly.dataset.shown
  fly.className = cn(fly.className, CARRIED)
  fly.style.left = `${box.left}px`
  fly.style.top = `${box.top}px`
  fly.style.width = `${box.width}px`
  fly.style.height = `${box.height}px`
  fly.style.translate = "0px 0px"
  document.body.append(fly)
  return fly
}

/** The copy flies to `to`, or back to `from`, and goes. */
function land(fly: HTMLElement, from: DOMRect, to: DOMRect = from) {
  fly.dataset.carried = "landing"
  fly.style.translate = `${to.left - from.left}px ${to.top - from.top}px`
  const gone = () => fly.remove()
  // With no motion the copy has no transition to end.
  const { transitionProperty, transitionDuration } = getComputedStyle(fly)
  if (transitionProperty === "none" || parseFloat(transitionDuration) === 0)
    return gone()
  fly.addEventListener("transitionend", (event) => {
    if (event.target === fly && event.propertyName === "translate") gone()
  })
  setTimeout(gone, 400)
}
