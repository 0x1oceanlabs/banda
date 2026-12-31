/**
 * A row's tabs keep their widths while the mouse closes them (#5851), as a
 * browser's do: the next tab's × comes under the pointer, and they take
 * the room there is once it leaves the row. What is kept is how wide the
 * row may be, so the tabs share it as they share any room, and a window
 * made narrower narrows them still.
 */
import { type MouseEvent, useState } from "react"

/** How wide the row may be once a tab of it is closed: narrower by what
 * the tab took, `step`, so none of the others widens. The last tab takes
 * nothing along: the others share its room, and the one before it ends
 * where it did. */
export const roomAfter = (
  row: { shown: number; whole: number },
  step: number
) => Math.min(row.shown, row.whole - step)

/** Which tabs a row has, in any order: the details' may move as one goes. */
const named = (tabs: readonly string[]) => [...tabs].sort().join()

/** The room of a row while its tabs are those a press of the mouse left. */
export function useKeptWidths(tabs: readonly string[]) {
  // By which tabs the row has: those a press found, and those it leaves,
  // as its tab goes only once the close is done.
  const [kept, setKept] = useState<Readonly<
    Record<string, number | undefined>
  > | null>(null)
  const now = named(tabs)
  // A tab came or went another way: they take what room there is.
  if (kept && !(now in kept)) setKept(null)
  return {
    room: kept?.[now],
    /** The mouse closes `id`, one of the row's tabs; a finger or a key has
     * no pointer to keep them for. */
    closing: ({ nativeEvent, currentTarget }: MouseEvent, id: string) => {
      if (
        !(nativeEvent instanceof PointerEvent) ||
        nativeEvent.pointerType !== "mouse"
      )
        return
      const tab = currentTarget.closest("[data-shown]")
      const row = tab?.closest("[data-tabs]")
      if (!tab || !row) return
      const left = (element: Element) => element.getBoundingClientRect().left
      const next = tab.nextElementSibling
      const shown = row.getBoundingClientRect().width
      const room = roomAfter(
        { shown, whole: Math.max(shown, row.scrollWidth) },
        next ? left(next) - left(tab) : 0
      )
      const rest = named(tabs.filter((other) => other !== id))
      setKept({ ...kept, [now]: kept?.[now], [rest]: room })
    },
    letGo: () => setKept(null),
  }
}
