/**
 * The sections of a Task's details in the new window (#2742, rows 45, 47
 * and 50), as the Person arranged them: in their order, without those they
 * hid, each folded or open. ⋯ in a section's head hides it, moves it or
 * starts Edit details, as a right-click on the card and a head dragged do:
 * there each is its head alone, dragged into an order, with Hide or Show
 * at its end, until Done or Esc.
 *
 * The order and what is hidden are `[details]` in agents.toml, which one
 * action writes, `agents.details.arrange`; which are folded is this
 * device's.
 */
import {
  type PointerEvent,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react"
import { AGENTS_FILE, type DetailsLayout } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { SectionFold } from "@banda/ui/components/thread-details"
import { kept } from "@banda/ui/lib/kept"
import { useFile } from "@banda/ui/lib/look"
import { inOrder, movedTo, reordered, sameOrder } from "@banda/ui/lib/order"
import { cn } from "@banda/ui/lib/utils"
import type { WindowApi } from "@banda/ui/module"
import {
  ChevronDownIcon,
  ChevronUpIcon,
  EllipsisIcon,
  EyeOffIcon,
  Settings2Icon,
} from "lucide-react"
import { ARRANGE } from "./arrange"

/** The sections the Person folded, by the id of what fills each, the same
 * for every Task on this device: one not here is open. */
const folds = kept(
  "banda.agents.details-folded",
  (value): value is true => value === true
)

/** What a press on a head goes past before it drags it, in px. */
const SLOP = 4

/** A part of the card: its id, and what it draws; none where the Task has
 * nothing of it now, as no Plan. */
export type Section = { id: string; label?: string; holds?: ReactNode }

/** A section held by the pointer: the drawn ones in the order it makes,
 * and where on it the pointer is, from its top. `still`, the pointer is
 * about where it was, at that height, once the card was as it is. */
type Held = {
  id: string
  ids: string[]
  grip: number
  y: number
  still?: number
}

/** The sections the card draws, by their elements: those that hold
 * something in this Task. */
const drawnIn = (card: HTMLElement | null) =>
  [...(card?.children ?? [])].filter(
    (one): one is HTMLElement =>
      one instanceof HTMLElement &&
      one.dataset.section !== undefined &&
      one.childElementCount > 0
  )
const idOf = (section: HTMLElement) => section.dataset.section!

/** The details' layout, and the way to write it. What was written stands
 * until the file says it, or a while: of two writes one after the other,
 * the first that lands does not undo the second. */
function useLayout(run: WindowApi["run"] | undefined) {
  // An engine from before it says none.
  const file: DetailsLayout | undefined = useFile(AGENTS_FILE).details
  const [pending, setPending] = useState<DetailsLayout | null>(null)
  const [seen, setSeen] = useState(file)
  if (seen !== file) {
    setSeen(file)
    if (
      pending &&
      file &&
      sameOrder(pending.order, file.order) &&
      sameOrder(pending.hidden, file.hidden)
    )
      setPending(null)
  }
  useEffect(() => {
    if (!pending) return
    const late = setTimeout(() => setPending(null), 3000)
    return () => clearTimeout(late)
  }, [pending])
  const { order, hidden } = pending ?? file ?? { order: [], hidden: [] }
  const write = (next: Partial<DetailsLayout>) => {
    setPending({ order, hidden, ...next })
    run?.(ARRANGE, {
      ...(next.order && { order: next.order.join(" ") }),
      ...(next.hidden && { hidden: next.hidden.join(" ") }),
    })
  }
  return { order, hidden, write }
}

export function DetailsSections({
  sections,
  opening,
  run,
}: {
  sections: readonly Section[]
  /** The part of a row a key asked for: its section shows for it, hidden
   * or not. */
  opening: string | null
  run: WindowApi["run"] | undefined
}) {
  const folded = folds.use()
  const card = useRef<HTMLDivElement>(null)
  const place = useRef<HTMLDivElement>(null)
  const layout = useLayout(run)
  const [arranged, setArranged] = useState(false)
  const pressed = useRef<{ id: string; grip: number; y: number }>(null)
  const [held, setHeld] = useState<Held | null>(null)
  // The same at once: a quick flick lets go before the next draw.
  const holding = useRef<Held>(null)
  const hold = (next: Held | null) => {
    holding.current = next
    setHeld(next)
  }
  // However it ended, as by Esc or a key, the press has ended with it.
  useEffect(() => {
    if (held) return
    holding.current = null
    pressed.current = null
  }, [held])
  const late = useLate()

  const byId = new Map(sections.map((one) => [one.id, one]))
  const known = inOrder(
    layout.order,
    sections.map(({ id }) => id)
  )
  const order = held ? reordered(known, new Set(held.ids), held.ids) : known
  const hidden = new Set(layout.hidden)
  const here = order.filter((id) => byId.get(id)?.holds)
  const shown = here.filter(
    (id) => arranged || !hidden.has(id) || id === opening
  )

  // The card takes the focus as Edit details starts, so Esc ends it and
  // stops no turn, and as what had the focus goes with a section or with
  // Done. Once drawn, so a menu, which goes with the focus, has gone first.
  const refocus = useRef(false)
  useEffect(() => {
    if (!refocus.current) return
    refocus.current = false
    card.current?.focus({ preventScroll: true })
  })
  const arrange = () => {
    refocus.current = true
    setArranged(true)
  }
  const done = () => {
    refocus.current = true
    setArranged(false)
    setHeld(null)
  }
  // A key that asks for a row ends it, as a head alone has no rows.
  if (arranged && opening !== null) {
    setArranged(false)
    setHeld(null)
  }
  const write = (ids: readonly string[]) => {
    const next = reordered(known, new Set(ids), ids)
    if (!sameOrder(next, known)) layout.write({ order: next })
  }
  const hide = (id: string, off: boolean) =>
    layout.write({
      hidden: off
        ? [...layout.hidden, id]
        : layout.hidden.filter((one) => one !== id),
    })

  /** Where `from` goes with the pointer at `y`: before the first other one
   * whose middle is under it. By the layout, which a move in play does
   * not change. Till it has moved it stays, though the card folded under
   * it. */
  const over = (from: Held, y: number): Held => {
    if (from.still !== undefined && Math.abs(y - from.still) < SLOP)
      return { ...from, y }
    const top = card.current!.getBoundingClientRect().top
    const drawn = drawnIn(card.current)
    const others = drawn.filter((one) => idOf(one) !== from.id)
    const at = others.findIndex(
      (one) => y - top < one.offsetTop + one.offsetHeight / 2
    )
    // Among the ones drawn now: Edit details draws the hidden ones too,
    // which were not there as the drag that started it was.
    const ids = drawn.map(idOf)
    const to = at < 0 ? others.length : at
    return { ...from, ids: movedTo(ids, from.id, to), y, still: undefined }
  }
  const onPointerDown = (event: PointerEvent) => {
    const target = event.target as Element
    const head = target.closest("[data-section-head]")
    const section = head?.closest<HTMLElement>("[data-section]")
    if (event.button !== 0 || !section) return
    if (target.closest("[data-section-tools]")) return
    // A finger on the card scrolls it; in Edit details it drags.
    if (!arranged && event.pointerType !== "mouse") return
    const grip = event.clientY - section.getBoundingClientRect().top
    pressed.current = { id: idOf(section), grip, y: event.clientY }
  }
  const onPointerMove = (event: PointerEvent) => {
    // Let go where the card did not hear it, it is held no more.
    if ((event.buttons & 1) === 0) return release()
    if (holding.current) return hold(over(holding.current, event.clientY))
    const press = pressed.current
    if (!press || Math.abs(event.clientY - press.y) < SLOP) return
    // From here the moves are the card's, wherever the pointer goes, and
    // the release is no click of the head.
    card.current!.setPointerCapture(event.pointerId)
    if (!arranged) arrange()
    const ids = drawnIn(card.current).map(idOf)
    const y = event.clientY
    const still = arranged ? undefined : y
    hold({ id: press.id, ids, grip: press.grip, y, still })
  }
  /** Lets go of it, at `y` or where it was last. */
  const release = (y?: number) => {
    pressed.current = null
    const was = holding.current
    if (!was) return
    hold(null)
    write(y === undefined ? was.ids : over(was, y).ids)
  }

  // The held one follows the pointer from the place it would take, which
  // `place` marks; the others slide to theirs, and it does once let go.
  const tops = useRef(new Map<string, number>())
  const heldId = held?.id
  const heldY = held && held.y - held.grip
  useLayoutEffect(() => {
    const before = tops.current
    tops.current = new Map()
    if (!card.current) return
    const drawn = drawnIn(card.current)
    // Edit details may end with one held.
    if (!arranged) return drawn.forEach((one) => (one.style.transform = ""))
    const top = card.current.getBoundingClientRect().top
    for (const one of drawn) {
      const id = idOf(one)
      const was = before.get(id)
      if (id === heldId && heldY !== null) {
        // Never out of the card, which would have to scroll for it.
        const most = card.current.offsetHeight - one.offsetHeight
        const at = Math.max(0, Math.min(heldY - top, most))
        const y = at - one.offsetTop
        one.style.transform = `translateY(${y}px)`
        tops.current.set(id, at)
        Object.assign(place.current!.style, {
          top: `${one.offsetTop}px`,
          height: `${one.offsetHeight}px`,
        })
        continue
      }
      one.style.transform = ""
      tops.current.set(id, one.offsetTop)
      if (was === undefined || was === one.offsetTop) continue
      const slide = slideOf(one)
      if (!slide) continue
      one.animate(
        [
          { transform: `translateY(${was - one.offsetTop}px)` },
          { transform: "none" },
        ],
        slide
      )
    }
  })

  /** The ⋯ of the section `id`, called `name`. */
  const more = (id: string, name: string) => (
    <More
      name={name}
      around={() => {
        const ids = drawnIn(card.current).map(idOf)
        return { at: ids.indexOf(id), of: ids.length }
      }}
      onHide={() => {
        refocus.current = true
        hide(id, true)
      }}
      onMove={(by) => {
        const ids = drawnIn(card.current).map(idOf)
        write(movedTo(ids, id, ids.indexOf(id) + by))
      }}
      onEdit={arrange}
    />
  )

  return (
    <div
      ref={card}
      tabIndex={-1}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={(event) => release(event.clientY)}
      onPointerCancel={() => {
        pressed.current = null
        hold(null)
      }}
      onContextMenu={(event) => {
        // A dialog a section opened is not in the card, though its events
        // come here.
        if (!event.currentTarget.contains(event.target as Node)) return
        event.preventDefault()
        event.stopPropagation()
        if (!arranged) arrange()
      }}
      onKeyDown={(event) => {
        if (!arranged || event.key !== "Escape") return
        event.preventDefault()
        event.stopPropagation()
        done()
      }}
      className={cn(
        "relative flex flex-col outline-none",
        arranged && "select-none",
        "not-has-[>section:not(:empty),>[data-none]]:hidden"
      )}
    >
      {arranged && (
        <div className="flex items-center gap-2 px-2 pb-1 text-meta text-muted-foreground">
          <span className="min-w-0 flex-1">Drag to order</span>
          <Button size="xs" onClick={done}>
            Done
          </Button>
        </div>
      )}
      {held && (
        <div
          ref={place}
          aria-hidden
          className="absolute inset-x-0 rounded-control border border-dashed border-foreground/20 bg-muted/50"
        />
      )}
      {shown.map((id) => {
        const { label, holds } = byId.get(id)!
        const off = hidden.has(id)
        return (
          <section
            key={id}
            aria-label={label}
            data-section={id}
            data-section-sways={arranged && held?.id !== id ? "" : undefined}
            className={cn(
              "flex flex-col gap-0.5 empty:hidden",
              arranged
                ? "mb-1 cursor-grab touch-none rounded-control border bg-tile last:mb-0"
                : "pb-1 last:pb-0",
              arranged && off && "opacity-45",
              held?.id === id && "z-raised cursor-grabbing shadow-float"
            )}
          >
            <SectionFold
              value={{
                open: !arranged && !folded[id],
                turn: (open) => (open ? folds.drop(id) : folds.put(id, true)),
                arranged,
                tools: arranged
                  ? (name) => (
                      <Button
                        variant="ghost"
                        size="xs"
                        aria-label={`${off ? "Show" : "Hide"} ${name}`}
                        onClick={() => hide(id, !off)}
                      >
                        {off ? "Show" : "Hide"}
                      </Button>
                    )
                  : (name) => more(id, name),
              }}
            >
              {holds}
            </SectionFold>
          </section>
        )
      })}
      {/* Not where a section shows. A section that shows may hold nothing
          now, so it does not say that all are hidden, and as a Task opens
          it may hold nothing yet. */}
      {!arranged &&
        here.length > shown.length &&
        (late || shown.length === 0) && (
          <div
            data-none=""
            className="flex items-center gap-2 px-2 text-meta text-muted-foreground [section:not(:empty)~&]:hidden"
          >
            <span className="min-w-0 flex-1">Some sections are hidden</span>
            <Button variant="ghost" size="xs" onClick={arrange}>
              Edit details
            </Button>
          </div>
        )}
    </div>
  )
}

/** Whether it was drawn a while ago, when what its sections hold came. */
function useLate() {
  const [late, setLate] = useState(false)
  useEffect(() => {
    const after = setTimeout(() => setLate(true), 1000)
    return () => clearTimeout(after)
  }, [])
  return late
}

/** How a section slides to its place, by the look's tokens; none where
 * nothing is to move: the Person's `[motion] off`, or less motion asked of
 * the system. */
function slideOf(section: HTMLElement): KeyframeAnimationOptions | null {
  if (
    document.documentElement.hasAttribute("data-still") ||
    matchMedia("(prefers-reduced-motion: reduce)").matches
  )
    return null
  const look = getComputedStyle(section)
  const dur = look.getPropertyValue("--dur")
  return {
    duration: parseFloat(dur) * (dur.trim().endsWith("ms") ? 1 : 1000),
    easing: look.getPropertyValue("--ease").trim(),
  }
}

/** A section's ⋯: hide it, move it by one, or edit them all. */
function More({
  name,
  around,
  onHide,
  onMove,
  onEdit,
}: {
  name: string
  /** Which of the drawn ones it is, read as the menu opens. */
  around: () => { at: number; of: number }
  onHide: () => void
  onMove: (by: 1 | -1) => void
  onEdit: () => void
}) {
  const [stands, setStands] = useState({ at: 0, of: 1 })
  // ⋯ goes as its section hides or Edit details starts, so the focus is
  // not to go back to it: the card takes it.
  const goes = useRef(false)
  const going = (act: () => void) => () => {
    goes.current = true
    act()
  }
  return (
    <DropdownMenu onOpenChange={(open) => open && setStands(around())}>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={`Hide or move ${name}`}
            title="Hide, move, edit details"
            className="size-5 text-muted-foreground hover:text-foreground"
          />
        }
      >
        <EllipsisIcon />
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        aria-label={name}
        className="min-w-44"
        finalFocus={() => !goes.current}
      >
        <DropdownMenuItem onClick={going(onHide)}>
          <EyeOffIcon />
          Hide {name}
        </DropdownMenuItem>
        <DropdownMenuItem disabled={stands.at <= 0} onClick={() => onMove(-1)}>
          <ChevronUpIcon />
          Move up
        </DropdownMenuItem>
        <DropdownMenuItem
          disabled={stands.at >= stands.of - 1}
          onClick={() => onMove(1)}
        >
          <ChevronDownIcon />
          Move down
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={going(onEdit)}>
          <Settings2Icon />
          Edit details…
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
