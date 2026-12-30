import {
  createContext,
  type MouseEvent,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import { createPortal } from "react-dom"
import type { JsonValue } from "@banda/contract"
import { XIcon, type LucideIcon } from "lucide-react"
import { cn } from "../lib/utils"
import { Button } from "./button"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
} from "./context-menu"
import { useKeyLabel } from "../hooks/use-key-of"
import { HeaderMore, useHeaderFold } from "./header-more"

/**
 * What the window gives every Pane's header, its own or the frame's (ADR
 * 0066): Banda's buttons at the header's end, and the Pane menu's rows
 * for a right click.
 */
type Tile = {
  /** What the Window and the Apps show of the Pane at its header's
   * start, as a phone's way back and a Thread's Mark. */
  start?: ReactNode
  /** Banda's buttons, after the Pane's own: the Pane menu's. */
  actions?: ReactNode
  /** The Pane menu's rows, which a right click on the header opens. */
  menu?: ReactNode
  /** What a double click on the header does: its column the whole screen
   * wide, and back. */
  onWide?: () => void
  /** A row of the window's under the header, as the Sheet's switch
   * between machines. */
  under?: ReactNode
  /** How the header is drawn where its tile is a part of one card (ADR
   * 0188), which has the surface, the tabs and their close: a `lead`,
   * its Agent's head, has no close, as a Task has none; a `tab`'s is a
   * quiet line of the Pane in front, with no icon and no close, which
   * are its tab's. Neither has a line under it. Left out, a tile's own. */
  form?: "lead" | "tab"
}
const TileHeader = createContext<Tile>({})

/** Whether the Pane's tab names it: its header is a card's quiet line
 * under that tab (`form: "tab"`), so a Pane that draws its own header
 * leaves its name out there, and says it once. */
const useNamedByTab = () => useContext(TileHeader).form === "tab"

/** How high a head of that one card is, 44 (#5716): its Agent's, a
 * Task's as an Arc's, with the tabs beside it on one line, and a Pane's
 * quiet line under its tab. */
const CARD_HEAD = "h-11"

/** A button of a card's head that is on: a brighter sign and no chip
 * (#5716), where a ghost button pressed has one. */
const HEAD_ON =
  "pressed:bg-transparent pressed:text-foreground pressed:hover:bg-foreground/5"

/** Where a Pane's own buttons go in the header the frame draws for it. */
const Slot = createContext<{
  element: HTMLElement | null
  set: (element: HTMLElement | null) => void
} | null>(null)

/** Gives the header drawn inside it a place for the buttons of the Pane
 * drawn inside it ({@link InHeader}). */
function HeaderSlot({ children }: { children: ReactNode }) {
  const [element, set] = useState<HTMLElement | null>(null)
  const slot = useMemo(() => ({ element, set }), [element])
  return <Slot value={slot}>{children}</Slot>
}

/** A Pane's buttons, drawn at its tile's header's end before the window's own;
 * nowhere when the tile draws no header. */
function InHeader({ children }: { children: ReactNode }) {
  const element = useContext(Slot)?.element
  return element ? createPortal(children, element) : null
}

/**
 * A place beside a Pane, which the frame gives the Pane drawn inside it
 * as the header gives its buttons one ({@link InHeader}): the new
 * window's card gives its Agent's Thread a tab of the side panel for its
 * Details (#2742, row 44; #5717). The Pane draws what is its own
 * there, and keeps whether it does; it asks the frame to bring it in
 * front or to put it back, and which is in front is the frame's to say.
 * None where a frame gives no place: the Pane then draws as it does
 * alone.
 */
type AsidePlace = {
  /** Where to draw; none while the place is not on screen, as a side
   * panel hidden. */
  element: HTMLElement | null
  /** The panel it is a part of is on screen, whatever is in front there. */
  panel: boolean
  /** It is in front: what is drawn there shows. */
  front: boolean
  /** Asks the frame to bring the place in front, or to put it back.
   * Whether it does: a place with nothing drawn in it comes in front of
   * nothing. */
  ask: (front: boolean) => boolean
  /** The Pane's own switch for what it draws there, told to the frame
   * while the Pane has one ({@link useAsideSwitch}): the frame's close
   * of the place, and what brings it back, run it. None once the Pane has
   * nothing to show there or goes; the place given to another Pane, the
   * frame keeps it for when this one has it again. */
  switches: (own: AsideSwitch | undefined) => void
}
/** Whether a Pane shows what it draws beside it, wherever that stands,
 * and the way to show or hide it; and what the frame gave it to keep of
 * the place, as where its tab stands, which the Pane keeps with what it
 * keeps of itself and reads no more than it reads a stranger's note. */
type AsideSwitch = {
  shown: boolean
  show: (shown: boolean) => void
  kept: JsonValue | undefined
  keep: (kept: JsonValue) => void
}
const Aside = createContext<AsidePlace | null>(null)

/** The place beside it its frame gives the Pane drawn here; none where
 * it gives none. */
const useAside = () => useContext(Aside)

/** Tells the frame the Pane's own switch for its place beside it, as
 * `shown` or what it keeps for the frame changes: the frame closes the
 * place, and brings it back, by the last `show` given, called from a
 * click or a key long after this drew. Nothing where no frame gives a
 * place, and none told while `shown` says nothing. */
function useAsideSwitch(
  shown: boolean | undefined,
  show: AsideSwitch["show"],
  kept: AsideSwitch["kept"],
  keep: AsideSwitch["keep"]
) {
  const switches = useContext(Aside)?.switches
  const now = useRef({ show, keep, kept })
  useEffect(() => {
    now.current = { show, keep, kept }
  })
  // The same two functions for the frame while the Pane stands, and what
  // it keeps told anew only as it says something else: its args come
  // back as a new value that says the same.
  const [ways] = useState(() => ({
    show: (to: boolean) => now.current.show(to),
    keep: (to: JsonValue) => now.current.keep(to),
  }))
  const says = JSON.stringify(kept)
  useEffect(() => {
    switches?.(
      shown === undefined
        ? undefined
        : { shown, kept: now.current.kept, ...ways }
    )
  }, [switches, shown, says, ways])
  // Taken back from the frame that had it last, as the Pane goes.
  const told = useRef(switches)
  useEffect(() => {
    if (switches) told.current = switches
  }, [switches])
  useEffect(() => () => told.current?.(undefined), [])
}

/** What a Pane draws in the place beside it; nowhere while the place is
 * not on screen or none is given. */
function InAside({ children }: { children: ReactNode }) {
  const element = useContext(Aside)?.element
  return element ? createPortal(children, element) : null
}

/** What in a header answers a click itself, as the browser's row of tabs:
 * the mouse's own gestures leave it be. */
const CONTROLS =
  "button, input, textarea, select, a, [contenteditable], [role=tablist]"

const onControl = (event: MouseEvent) =>
  event.target instanceof Element && event.target.closest(CONTROLS) !== null

/**
 * A tile's header: one row as tall as every Pane's, with what the Pane puts
 * in it, then its buttons at its right end: the Pane's own, a line, then
 * the window's and close (ADR 0066, decision 2, as amended). They show on
 * every Pane, on no plate, faint until the Pane has the focus or the
 * pointer.
 *
 * The frame draws it for most Panes; a Pane that draws its own (`header:
 * false`) draws it with this. The mouse carries the Pane by it
 * (`data-handle`); a double click makes its column the whole screen wide,
 * a middle click closes it, a right click opens the Pane menu.
 */
function PaneHeader({
  title,
  icon: Icon,
  onClose,
  closeTitle,
  className,
  children,
}: {
  /** What the close button closes, for its label. */
  title: string
  /** The Pane's kind's icon, drawn before its name. */
  icon?: LucideIcon | undefined
  onClose: () => void
  /** The close button's tooltip, where another key closes it than a
   * Pane's. */
  closeTitle?: string
  className?: string
  children: ReactNode
}) {
  const keyFor = useKeyLabel()
  const tile = useContext(TileHeader)
  const slot = useContext(Slot)
  const { form } = tile
  // The Pane's own buttons, which fold into one ⋯ where the header has no
  // room for them (#4524).
  const [head, setHead] = useState<HTMLElement | null>(null)
  const [own, setOwn] = useState<HTMLSpanElement | null>(null)
  const setSlot = slot?.set
  const ownRef = useCallback(
    (element: HTMLSpanElement | null) => {
      setOwn(element)
      setSlot?.(element)
    },
    [setSlot]
  )
  const folded = useHeaderFold(head, own)
  const header = (
    <header
      ref={setHead}
      data-handle=""
      data-form={form}
      className={cn(
        "flex h-9 shrink-0 items-center gap-2 border-b px-2.5 text-ui",
        className,
        form && cn(CARD_HEAD, "border-b-0"),
        // The Mark's place of 24 starts at 20 (its own -4), so the Mark stands over
        // the talk's left edge; with no button at its end, beside the
        // panel, its signs end at the talk's right edge (#5716).
        form === "lead" &&
          "pr-3 pl-6 [&:not(:has([data-slot=pane-buttons]_button))]:pr-6",
        form === "tab" && "pl-3"
      )}
      onDoubleClick={(event) => {
        if (tile.onWide && !onControl(event)) tile.onWide()
      }}
      // A middle press would scroll the page, or paste on Linux.
      onMouseDown={(event) => {
        if (event.button === 1 && !onControl(event)) event.preventDefault()
      }}
      onAuxClick={(event) => {
        if (event.button !== 1 || onControl(event) || form) return
        event.preventDefault()
        onClose()
      }}
    >
      {/* The way back to the list is first, then the sign. */}
      {tile.start}
      {Icon && form !== "tab" && (
        <Icon className="size-4 shrink-0 text-muted-foreground" />
      )}
      {children}
      <div
        data-slot="pane-buttons"
        className="relative ml-auto flex shrink-0 items-center gap-px text-muted-foreground/70 transition-colors group-hover/tile:text-muted-foreground in-data-form:gap-1 in-data-[form=lead]:not-has-[button]:hidden tile-selected:text-muted-foreground [[data-form]_&_svg:not([class*=size-])]:size-4"
      >
        {folded && own && <HeaderMore own={own} />}
        <span
          ref={ownRef}
          data-own=""
          data-folded={folded || undefined}
          className="flex items-center gap-px empty:hidden data-folded:pointer-events-none data-folded:invisible data-folded:absolute data-folded:top-0 data-folded:right-0"
        />
        <span
          aria-hidden
          className="mx-0.5 h-3.5 w-px shrink-0 bg-foreground/10 last:hidden in-data-whole:hidden in-data-[form=lead]:hidden [[data-own]:empty+&]:hidden"
        />
        {tile.actions}
        {!form && (
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={`Close ${title}`}
            title={closeTitle ?? keyFor("pane.close", "Close")}
            className="shrink-0"
            onClick={onClose}
          >
            <XIcon />
          </Button>
        )}
      </div>
    </header>
  )
  if (!tile.menu)
    return (
      <>
        {header}
        {tile.under}
      </>
    )
  return (
    <>
      <ContextMenu>
        <ContextMenuTrigger render={header} />
        <ContextMenuContent aria-label="Pane menu" className="w-72">
          {tile.menu}
        </ContextMenuContent>
      </ContextMenu>
      {tile.under}
    </>
  )
}

export {
  Aside,
  type AsidePlace,
  type AsideSwitch,
  CARD_HEAD,
  HEAD_ON,
  HeaderSlot,
  InAside,
  InHeader,
  PaneHeader,
  TileHeader,
  useAside,
  useAsideSwitch,
  useNamedByTab,
}
