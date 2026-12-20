/**
 * The new window's Bar (#2742, rows 21, 32 to 34 and 58): the Window's
 * line across its top, which the Person arranges in place. It is the Bar
 * (`bar/Bar.tsx`), with the same widgets and the same `[bar]`, and takes
 * its place as the old window goes.
 *
 *   in    widgets   each part's widgets, drawn, and `off`, those the
 *                   engine runs that no part lists
 *                   (`bar/layout/Widgets.tsx`)
 *         listed    `[bar]`'s lists, which a move rewrites
 *         edit      Edit bar while it is on, which the Window keeps, as
 *                   the action `bar.edit` starts it too
 *         engine    this machine's engine, for the Mark
 *         projects  this machine's Projects, for the Mark
 *   draws the Mark at the left edge; the parts `left`, `center` and
 *         `right`. The sides share what the middle leaves and never go
 *         under their widgets, so the middle stands in the window's while
 *         it can, and a long side pushes it
 *   gives `onArrange` with `[bar]`'s new lists and its `off`, once a widget is let go
 *         or moved by its card; `onEdit` as Edit bar starts, opens a
 *         widget's card, and ends
 *
 * **Edit bar.** A right-click starts it, on a widget too, and so does a
 * widget dragged, which needs no key: the drag goes on. The parts are outlined, the widgets sway and take no click, one with
 * nothing to say stands as its bare icon, and a tray under the Bar holds
 * those off it, until Done, or an Esc no Pane kept. Let go away from both,
 * a widget goes back. Every widget goes to the tray, what tells of Banda
 * itself too, which `[bar]`'s `off` then names, so it stays there where
 * no list names it (#3920). A click on a widget there opens
 * its card under it (`WidgetCard.tsx`): its own settings, which a small ▾
 * says it has, and where it goes. The card a widget with settings opens
 * elsewhere ends with the way to them (`bar.edit`).
 */
import type { Engine, ProjectSummary } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import { popoverVariants } from "@banda/ui/components/popover"
import { TIP } from "@banda/ui/components/tooltip"
import { slideOf } from "@banda/ui/lib/ease"
import { cn } from "@banda/ui/lib/utils"
import { ChevronDownIcon } from "lucide-react"
import {
  type PointerEvent,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import { type Layout, offAfter, same, written } from "../../bar/layout/arrange"
import { PARTS, type Part } from "../../bar/layout/placed"
import { layoutOf, useStanding } from "../../bar/layout/useArranging"
import type { Drawn } from "../../bar/layout/Widgets"
import { Mark } from "../../bar/mark/Mark"
import { useTop } from "../../window/top"
import { carried } from "../../card/lifted"
import { WidgetCard } from "./WidgetCard"
import { arranged, type Spot, spotAt, type Zone, type ZoneBox } from "./zones"

/** Edit bar while it is on, and the widget whose card is open in it. */
export type BarEdit = { card?: string }

/** A widget the pointer carries: its width, and where it would stand. */
type Held = { id: string; width: number; spot: Spot }

const widgetsIn = (zone: Element) => [
  ...zone.querySelectorAll<HTMLElement>("[data-widget]"),
]
const zonesIn = (bar: HTMLElement) => [
  ...bar.querySelectorAll<HTMLElement>("[data-zone]"),
]
/** Where `widget` stands in the window, by the layout, which a slide in
 * play does not change. */
const placeOf = (zone: DOMRect, widget: HTMLElement) => ({
  x: zone.left + widget.offsetLeft,
  y: zone.top + widget.offsetTop,
})

/** `zone` as the page has it now, without the widget `carried`: as one is
 * lifted the page still draws it. */
const zoneNow = (zone: HTMLElement, carried: string): ZoneBox => {
  const box = zone.getBoundingClientRect()
  const { left, top, right, bottom } = box
  return {
    zone: zone.dataset.zone as Zone,
    left,
    top,
    right,
    bottom,
    middles: widgetsIn(zone)
      .filter((one) => one.dataset.widget !== carried)
      .map((one) => placeOf(box, one).x + one.offsetWidth / 2),
  }
}

export function Bar({
  engine,
  projects,
  widgets,
  off,
  listed,
  takenOff,
  fixed,
  edit,
  onEdit,
  onArrange,
}: {
  engine: Engine
  projects: readonly ProjectSummary[]
  widgets: Record<Part, readonly Drawn[]>
  off: readonly Drawn[]
  listed: Layout
  /** `[bar]`'s `off`: what stands in the tray though a list may name it,
   * Banda's own the Person took off (#3920) and by default the clock
   * (#2742, row 57). */
  takenOff: readonly string[]
  /** It stays as its engine keeps it, which refuses its lists here: no
   * widget is carried, and `onEdit` says why (#4642). */
  fixed?: boolean
  edit: BarEdit | undefined
  onEdit: (edit: BarEdit | undefined) => void
  onArrange: (bar: Layout, off: readonly string[]) => void
}) {
  const bar = useRef<HTMLElement>(null)
  const tray = useRef<HTMLDivElement>(null)
  const [held, setHeld] = useState<Held>()
  const stop = useRef<() => void>(undefined)
  useEffect(() => () => stop.current?.(), [])
  // It ends with the Bar, as the Person goes back to the old window.
  useEffect(() => () => onEdit(undefined), [onEdit])

  const shown = useMemo(() => layoutOf(widgets), [widgets])
  const [layout, stand] = useStanding(shown)
  const byId = new Map(
    [...PARTS.flatMap((part) => widgets[part]), ...off].map(
      (one) => [one.id, one] as const
    )
  )
  const zones: Record<Zone, readonly string[]> = {
    ...layout,
    off: [...byId.keys()].filter(
      (id) => !PARTS.some((part) => layout[part].includes(id))
    ),
  }

  // Edit bar is a part of the Top layer, the tray its root: it takes the
  // keys, an Esc nothing kept ends it, and the keys go back where they
  // were (`window/top/stack.ts`).
  const editing = edit !== undefined
  const done = () => onEdit(undefined)
  useTop(editing, { part: "bar", layer: "sidebar", keys: true, close: done })
  useEffect(() => {
    if (editing) tray.current?.focus({ preventScroll: true })
  }, [editing])

  /** The widget `id` goes to `spot`, and `[bar]` says so. */
  const put = (id: string, spot: Spot) => {
    const after = arranged(layout, id, spot)
    if (same(after, layout)) return
    stand(after)
    onArrange(written(listed, shown, after), offAfter(takenOff, after))
  }

  /** What is in the Bar, and not in a menu or a card a widget opened,
   * whose events come here too. */
  const inBar = (target: EventTarget) =>
    bar.current?.contains(target as Node) ?? false

  const press = (event: PointerEvent) => {
    const root = bar.current
    const thing = (event.target as Element).closest<HTMLElement>(
      "[data-widget]"
    )
    const id = thing?.dataset.widget
    if (fixed || !root || !thing || !id || !inBar(thing)) return
    if (event.button !== 0 || (event.pointerType === "touch" && !editing))
      return
    const zone = thing.closest<HTMLElement>("[data-zone]")!
    const width = thing.offsetWidth
    const home: Spot = {
      zone: zone.dataset.zone as Zone,
      at: widgetsIn(zone).indexOf(thing),
    }
    let spot = home
    stop.current = carried(event, thing, root, {
      lifted: () => {
        onEdit({})
        setHeld({ id, width, spot })
      },
      over: (to) => {
        const next =
          spotAt(
            zonesIn(root).map((one) => zoneNow(one, id)),
            to.clientX,
            to.clientY
          ) ?? home
        if (next.zone === spot.zone && next.at === spot.at) return
        spot = next
        setHeld({ id, width, spot })
      },
      dropped: (kept) => {
        setHeld(undefined)
        if (!kept) return undefined
        const cell = root.querySelector("[data-cell]")?.getBoundingClientRect()
        put(id, spot)
        return cell
      },
    })
  }

  // The others slide to where they stand now, while one is carried and as
  // it is let go.
  const places = useRef(new Map<string, { x: number; y: number }>())
  const wasHeld = useRef(false)
  useLayoutEffect(() => {
    const slides = held !== undefined || wasHeld.current
    wasHeld.current = held !== undefined
    const were = places.current
    places.current = new Map()
    if (!editing || !bar.current) return
    for (const zone of zonesIn(bar.current)) {
      const box = zone.getBoundingClientRect()
      for (const one of widgetsIn(zone)) {
        const id = one.dataset.widget!
        const now = placeOf(box, one)
        const was = were.get(id)
        places.current.set(id, now)
        if (!slides || !was || (was.x === now.x && was.y === now.y)) continue
        const how = slideOf(one)
        if (!how) continue
        one.animate(
          [
            { transform: `translate(${was.x - now.x}px, ${was.y - now.y}px)` },
            { transform: "none" },
          ],
          how
        )
      }
    }
  })

  const draw = (zone: Zone) => {
    const drawn = zones[zone]
      .filter((id) => id !== held?.id)
      .flatMap((id) => {
        const one = byId.get(id)
        if (!one) return []
        return [
          <Placed
            key={id}
            of={one}
            zone={zone}
            editing={editing}
            carded={edit?.card === id}
            onCard={(open) => onEdit(open ? { card: id } : {})}
            onGo={(to) => {
              onEdit({})
              put(id, { zone: to, at: to === "off" ? 0 : layout[to].length })
              // The card goes with the place it was opened in.
              tray.current?.focus({ preventScroll: true })
            }}
            tray={tray}
          />,
        ]
      })
    if (held?.spot.zone === zone)
      drawn.splice(
        held.spot.at,
        0,
        <span
          key="cell"
          aria-hidden
          data-cell=""
          className="h-6.5 shrink-0 rounded-control border-2 border-foreground/20 bg-muted/40"
          style={{ width: held.width }}
        />
      )
    return (
      <div
        data-zone={zone}
        data-over={(held && held.spot.zone === zone) || undefined}
        className={cn(
          "relative flex items-center rounded-control frame:[-webkit-app-region:no-drag]",
          editing &&
            "min-h-7.5 min-w-15 px-1 outline-[1.5px] -outline-offset-1 outline-foreground/25 outline-dashed data-over:bg-foreground/5",
          // A side takes all the room beside the middle, to let go in.
          editing && (zone === "left" || zone === "right") && "flex-1",
          zone === "right" && "justify-end",
          zone === "off" && "min-h-8.5 flex-wrap"
        )}
      >
        {drawn}
      </div>
    )
  }

  return (
    // Where Banda draws the window's title bar, as on macOS (ADR 0030),
    // the Bar is it: the system's window buttons sit at its start, and its
    // empty space moves the window.
    <header
      ref={bar}
      data-bar=""
      data-editing={editing || undefined}
      onPointerDown={press}
      onContextMenu={(event) => {
        // A widget's own menu opened, or what one opened was clicked.
        if (event.defaultPrevented || !inBar(event.target)) return
        event.preventDefault()
        onEdit({})
      }}
      className={cn(
        "relative grid h-(--bar-height) shrink-0 grid-cols-[minmax(max-content,1fr)_auto_minmax(max-content,1fr)] items-center border-b border-(--bar-rule) frame:[-webkit-app-region:drag]",
        editing && "z-sidebar select-none"
      )}
    >
      <div className="flex items-center gap-1 ps-1.5 frame:ps-[calc(var(--frame-inset)+--spacing(1.5))]">
        {/* The Mark stays at the left edge, as the Apple menu does. */}
        <div className="flex frame:[-webkit-app-region:no-drag]">
          <Mark engine={engine} projects={projects} />
        </div>
        {draw("left")}
      </div>
      {draw("center")}
      <div className="flex items-center justify-end pe-1.5">
        {draw("right")}
      </div>
      {editing && (
        // Under the Bar, it takes none of the drag the Bar gives the
        // window's frame: there a click would move the window and never
        // reach Done, as on macOS.
        <div
          ref={tray}
          role="group"
          aria-label="Edit bar"
          data-top="bar"
          tabIndex={-1}
          // A wide card of the Top layer's, as the widget's (#4350).
          className={cn(
            popoverVariants({ size: "wide" }),
            "absolute top-full left-1/2 mt-1.5 -translate-x-1/2 frame:[-webkit-app-region:no-drag]"
          )}
        >
          <div className="flex items-center gap-2 text-meta text-muted-foreground">
            <span className="min-w-0 flex-1">
              Off the bar · drag a widget here to take it off
            </span>
            <Button size="xs" onClick={done}>
              Done
            </Button>
          </div>
          {draw("off")}
        </div>
      )}
    </header>
  )
}

/** A widget in its place. In Edit bar it is held, a click opens its card
 * and not what it opens elsewhere, its name stands under the pointer, and
 * where it draws nothing now, its icon is there for it. */
function Placed({
  of,
  zone,
  editing,
  carded,
  onCard,
  onGo,
  tray,
}: {
  of: Drawn
  zone: Zone
  editing: boolean
  /** Its card is open. */
  carded: boolean
  onCard: (open: boolean) => void
  onGo: (to: Zone) => void
  /** Who has the keys once the card closes. */
  tray: RefObject<HTMLElement | null>
}) {
  const { id, name, icon: Icon, when, settings, node } = of
  const place = useRef<HTMLDivElement>(null)
  return (
    <>
      <div
        ref={place}
        data-widget={id}
        data-sways={editing && !carded ? "" : undefined}
        onClick={(event) => {
          // A click in a card it opened comes here too, and is not its own.
          if (editing && event.currentTarget.contains(event.target as Node))
            onCard(!carded)
        }}
        className={cn(
          "relative flex items-center rounded-control",
          editing && "cursor-grab touch-none bg-foreground/5 [--sway:1.3deg]",
          carded && "ring-2 ring-ring"
        )}
      >
        <div inert={editing} className="peer flex items-center empty:hidden">
          {node}
        </div>
        {editing && (
          <>
            <span className="grid size-6.5 place-items-center rounded-control text-muted-foreground ring-1 ring-foreground/20 ring-inset peer-not-empty:hidden">
              <Icon aria-hidden className="size-3.5" />
            </span>
            {/* Its card by the keys: a ▾ where it has settings, else the
             * whole widget. */}
            <button
              type="button"
              aria-label={settings ? `${name} settings` : name}
              aria-expanded={carded}
              className={cn(
                "cursor-[inherit] rounded-control text-muted-foreground outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
                settings
                  ? "-ml-1 grid h-6 w-5 place-items-center"
                  : "absolute inset-0"
              )}
            >
              {settings && <ChevronDownIcon aria-hidden className="size-3" />}
            </button>
            {!carded && (
              <span
                className={cn(
                  TIP,
                  "pointer-events-none absolute top-full z-raised mt-1 hidden gap-1 whitespace-nowrap in-[[data-widget]:hover]:flex peer-not-empty:*:data-when:hidden",
                  // At a side it stays in the window.
                  zone === "left"
                    ? "left-0"
                    : zone === "right"
                      ? "right-0"
                      : "left-1/2 -translate-x-1/2"
                )}
              >
                <span className="font-medium">{name}</span>
                {when && <span data-when="">· {when}</span>}
              </span>
            )}
          </>
        )}
      </div>
      <WidgetCard
        of={of}
        zone={zone}
        open={carded}
        onClose={() => onCard(false)}
        onGo={onGo}
        under={place}
        back={tray}
      />
    </>
  )
}
