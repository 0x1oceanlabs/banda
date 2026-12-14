/**
 * The top row's tabs where they do not all fit (#291): each keeps a
 * width that shows its title, the row scrolls sideways with the wheel,
 * and `+N` lists the tabs that are not wholly in view. The shown tab is
 * always in view.
 */
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { GlobeIcon } from "lucide-react"
import { type RefObject, useEffect, useState } from "react"
import { pageAt } from "./pages"
import { type Tab, titleOf } from "./tabs"

/** A tab of the top row: some 7 letters of its title at the least, about
 * 112 px, and the shown one as many beside its close button. */
export const TOP_TAB = "h-7 w-44 min-w-28 shrink aria-selected:min-w-36"

/** How far the row fades at an edge it can scroll past, in px: its
 * class `scroll-fade-4`. A tab under the fade is not wholly in view. */
const FADE = 16

/**
 * The places of the tabs in `row` (its children) that are not wholly in
 * its view, but the shown one at `shown`, measured again as it scrolls,
 * changes size or its `count` of tabs changes. The wheel scrolls it
 * sideways, and the shown tab comes into view as it changes or the row
 * takes another width, in the row alone. Nothing while it is not `on`.
 */
export function useOutOfView(
  row: RefObject<HTMLElement | null>,
  on: boolean,
  count: number,
  shown: number
): readonly number[] {
  const [out, setOut] = useState<readonly number[]>([])
  useEffect(() => {
    const strip = row.current
    if (!strip || !on) return
    const measure = () => {
      const [left, right] = view(strip)
      const next = [...strip.children].flatMap((tab, at) => {
        const of = tab.getBoundingClientRect()
        const whole = of.left >= left - 1 && of.right <= right + 1
        return whole || at === shown ? [] : [at]
      })
      setOut((was) =>
        was.length === next.length && was.every((at, i) => at === next[i])
          ? was
          : next
      )
    }
    measure()
    // A row given its room back, as the address leaves it, shows the
    // shown tab again; one only measured keeps where it was scrolled to.
    let width = strip.clientWidth
    const sized = new ResizeObserver(() => {
      if (strip.clientWidth !== width) bringIn(strip, shown)
      width = strip.clientWidth
      measure()
    })
    sized.observe(strip)
    // The larger of the two ways, so a swipe that drifts still scrolls;
    // none of it goes on to what holds the row.
    const wheel = (event: WheelEvent) => {
      const by =
        Math.abs(event.deltaX) > Math.abs(event.deltaY)
          ? event.deltaX
          : event.deltaY
      if (strip.scrollWidth <= strip.clientWidth || !by) return
      event.preventDefault()
      strip.scrollBy({ left: by })
    }
    strip.addEventListener("scroll", measure, { passive: true })
    strip.addEventListener("wheel", wheel, { passive: false })
    return () => {
      sized.disconnect()
      strip.removeEventListener("scroll", measure)
      strip.removeEventListener("wheel", wheel)
    }
  }, [row, on, count, shown])
  useEffect(() => {
    if (row.current && on) bringIn(row.current, shown)
  }, [row, on, shown])
  return out
}

/** Scrolls `strip` until its tab at `at` is wholly in view: not with
 * `scrollIntoView`, which would scroll the tiles' strip too. */
function bringIn(strip: HTMLElement, at: number): void {
  const tab = strip.children[at]
  if (!tab) return
  const [left, right] = view(strip)
  const now = tab.getBoundingClientRect()
  if (now.left < left) strip.scrollBy({ left: now.left - left })
  else if (now.right > right) strip.scrollBy({ left: now.right - right })
}

/** Where `strip` shows its tabs whole: its box, but the fade at an edge
 * it can scroll past. */
function view(strip: HTMLElement): [number, number] {
  const { left, right } = strip.getBoundingClientRect()
  const { scrollLeft, scrollWidth, clientWidth } = strip
  return [
    left + (scrollLeft > 0 ? FADE : 0),
    right - (scrollLeft + clientWidth < scrollWidth - 1 ? FADE : 0),
  ]
}

/** `+N`, the tabs of `tabs` at the places `out`, which shows the one
 * picked; nothing while every tab is in view. */
export function MoreTabs({
  tabs,
  out,
  onShow,
}: {
  tabs: readonly Tab[]
  out: readonly number[]
  onShow: (at: number) => void
}) {
  if (out.length === 0) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="xs"
            aria-label={`${out.length} more tabs`}
            title="More tabs"
            className="shrink-0 px-1.5 text-muted-foreground tabular-nums"
          />
        }
      >
        +{out.length}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-64">
        {out.map((at) => {
          const tab = tabs[at]
          return (
            tab && (
              <DropdownMenuItem key={tab.id} onClick={() => onShow(at)}>
                <GlobeIcon />
                <span className="truncate">
                  {pageAt(tab.id)?.state?.title || titleOf(tab)}
                </span>
              </DropdownMenuItem>
            )
          )
        })}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
