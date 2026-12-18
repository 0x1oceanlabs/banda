/**
 * The tabs in a row, beside the address or under it, where they do not
 * all fit (#291): each keeps a width that shows its title, the row
 * scrolls sideways with the wheel, and `+N` lists the tabs that are not
 * wholly in view. The shown tab is always in view. And the switch that
 * moves the tabs.
 */
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { Spinner } from "@banda/ui/components/spinner"
import { pixels } from "@banda/ui/lib/swipe"
import { cn } from "@banda/ui/lib/utils"
import type { Tabs } from "@banda/contract/browser"
import { GlobeIcon, PanelLeftIcon, PanelTopIcon, Rows3Icon } from "lucide-react"
import { type RefObject, useEffect, useState } from "react"
import { browserHost } from "./host"
import { type PageState, pageAt } from "./pages"
import { type Tab, titleOf } from "./tabs"

/** The top row: it scrolls sideways with no bar, and fades 16 px at an
 * edge it can scroll past, at once (`FADE`), which a tab brought into
 * view keeps clear of. */
export const TOP_ROW =
  "scroll-fade-x scroll-fade-4 [--scroll-fade-reveal:1px] scroll-px-4 items-center overflow-x-auto [scrollbar-width:none]"

/** A tab of the top row: some 7 letters of its title at the least, about
 * 112 px, and the shown one as many beside its close button. */
export const TOP_TAB = "h-7 w-44 min-w-28 shrink aria-selected:min-w-36"

/** How far the row fades at an edge it can scroll past, in px: its
 * `scroll-fade-4` and `scroll-px-4`. A tab under the fade is not wholly
 * in view. */
const FADE = 16

/** What the row and its menu call a tab: its page's title, or else the
 * one kept. */
export function wordsOf(tab: Tab): string {
  return pageAt(tab.id)?.state?.title || titleOf(tab)
}

/** A tab's icon: a spinner while it loads, as a machine's tab before its
 * first frame (`getting`), its site's, or a globe. */
export function TabIcon({
  state,
  getting = false,
}: {
  state: PageState | undefined
  getting?: boolean | undefined
}) {
  if (state?.loading || getting) return <Spinner className="size-4 shrink-0" />
  return <PageIcon icon={state?.icon} />
}

/** A page's icon, a tab's of the window or a machine's (#4343), or a
 * globe where it has none. */
export function PageIcon({
  icon,
  className,
}: {
  icon: string | undefined
  className?: string
}) {
  const at = cn("size-4 shrink-0", className)
  return icon ? (
    <img src={icon} alt="" className={at} />
  ) : (
    <GlobeIcon className={at} />
  )
}

/**
 * The places of the tabs in `row` (its children) that are not wholly in
 * its view, but the shown one at `shown`, measured again as it scrolls,
 * changes size or its `count` of tabs changes. The wheel scrolls it
 * sideways, and the shown tab comes into view as it changes or the row
 * takes another width, in the row alone.
 */
function useOutOfView(
  row: RefObject<HTMLElement | null>,
  count: number,
  shown: number
): readonly number[] {
  const [out, setOut] = useState<readonly number[]>([])
  useEffect(() => {
    const strip = row.current
    if (!strip) return
    const measure = () => {
      const { left, right } = strip.getBoundingClientRect()
      const { scrollLeft, scrollWidth, clientWidth } = strip
      const from = left + (scrollLeft > 0 ? FADE : 0)
      const to = right - (scrollLeft + clientWidth < scrollWidth - 1 ? FADE : 0)
      const next = [...strip.children].flatMap((tab, at) => {
        const of = tab.getBoundingClientRect()
        const whole = of.left >= from - 1 && of.right <= to + 1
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
      const { x, y } = pixels(event)
      const by = Math.abs(x) > Math.abs(y) ? x : y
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
  }, [row, count, shown])
  useEffect(() => {
    if (row.current) bringIn(row.current, shown)
  }, [row, shown])
  return out
}

/** Scrolls `strip` until its tab at `at` is wholly in view, clear of the
 * fade: Chromium's `container`, so the tiles' strip does not scroll. */
function bringIn(strip: HTMLElement, at: number): void {
  strip.children[at]?.scrollIntoView({
    block: "nearest",
    inline: "nearest",
    container: "nearest",
  } as ScrollIntoViewOptions)
}

/** `+N`: the tabs of `tabs` not wholly in view in `row`, but the shown
 * one at `shown`; the one picked shows. Nothing while all are in view. */
export function MoreTabs({
  row,
  tabs,
  shown,
  onShow,
}: {
  row: RefObject<HTMLElement | null>
  tabs: readonly Tab[]
  shown: number
  onShow: (at: number) => void
}) {
  const out = useOutOfView(row, tabs.length, shown)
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
                <TabIcon state={pageAt(tab.id)?.state} />
                <span className="truncate">{wordsOf(tab)}</span>
              </DropdownMenuItem>
            )
          )
        })}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** Where the switch puts the tabs next, round the three, and how it says
 * so. */
const NEXT = {
  top: ["row", "Tabs in a row of their own", Rows3Icon],
  row: ["left", "Tabs on the left", PanelLeftIcon],
  left: ["top", "Tabs on top", PanelTopIcon],
} as const satisfies Record<Tabs, readonly [Tabs, string, unknown]>

/** Where the Pane draws its tabs: a place this window does not know, from
 * a newer engine, is the default, a row of their own. */
export const knownPlace = (tabs: Tabs): Tabs => (tabs in NEXT ? tabs : "row")

/** The switch that moves the tabs from `now` to the next place, into
 * `browser.toml`; the look brings it back. */
export function TabsSwitch({ now }: { now: Tabs }) {
  const [next, label, Icon] = NEXT[now]
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label={label}
      title={label}
      className="shrink-0"
      onClick={() => void browserHost()?.tabs(next)}
    >
      <Icon />
    </Button>
  )
}
