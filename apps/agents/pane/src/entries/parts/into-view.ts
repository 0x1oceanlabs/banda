/** What opened in the chat comes into view with its line kept there: a tall
 * one shows from its line on. */
import { afterMoves, cancelFrame } from "@banda/ui/lib/frames"

const NEAREST = { inline: "nearest", container: "nearest" } as const

/** Shows `row`, just opened. One its chat went past the start of, as it does
 * where it follows its end meanwhile, shows from its line on: the nearest
 * place of one that fills the view is where it is. */
export function comeIntoView(row: HTMLElement) {
  const view = row.closest("[data-slot=message-scroller-viewport]")
  const past =
    !!view && row.getBoundingClientRect().top < view.getBoundingClientRect().top
  row.scrollIntoView({ block: past ? "start" : "nearest", ...NEAREST })
}

/** How long a row that opens may grow, in ms, over its motion's 200, and
 * the most of it one frame takes: a slow one, as what opened is drawn for
 * the first time, is not its growing. */
const GROWS = 400
const FRAME = 40

/** Shows `row` at each frame as it opens and grows; returns how to stop. */
export function growIntoView(row: HTMLElement) {
  let [frame, at, grew] = [0, performance.now(), 0]
  const grown = () => {
    comeIntoView(row)
    const now = performance.now()
    grew += Math.min(now - at, FRAME)
    at = now
    if (grew < GROWS) frame = afterMoves(grown)
  }
  grown()
  return () => cancelFrame(frame)
}
