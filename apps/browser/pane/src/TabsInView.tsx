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
import { type Tab, titleOf } from "./tabs"

/**
 * The places of the tabs in `row` (its children) that are not wholly in
 * its view, measured again as it scrolls, changes size or its `count` of
 * tabs changes; and the tab at `shown` is scrolled into view, in the row
 * alone, as it changes.
 */
export function useOutOfView(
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
      const next = [...strip.children].flatMap((tab, at) => {
        const of = tab.getBoundingClientRect()
        return of.left < left - 1 || of.right > right + 1 ? [at] : []
      })
      setOut((was) =>
        was.length === next.length && was.every((at, i) => at === next[i])
          ? was
          : next
      )
    }
    measure()
    const sized = new ResizeObserver(measure)
    sized.observe(strip)
    strip.addEventListener("scroll", measure, { passive: true })
    return () => {
      sized.disconnect()
      strip.removeEventListener("scroll", measure)
    }
  }, [row, count])
  useEffect(() => {
    const strip = row.current
    const tab = strip?.children[shown]
    if (!strip || !tab) return
    // Not `scrollIntoView`, which would scroll the tiles' strip too.
    const was = strip.getBoundingClientRect()
    const now = tab.getBoundingClientRect()
    if (now.left < was.left) strip.scrollBy({ left: now.left - was.left })
    else if (now.right > was.right)
      strip.scrollBy({ left: now.right - was.right })
  }, [row, shown, count])
  return out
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
                <span className="truncate">{titleOf(tab)}</span>
              </DropdownMenuItem>
            )
          )
        })}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
