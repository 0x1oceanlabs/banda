/**
 * The new window's sidebar: the main navigation, on the glass at the
 * Window's left (#2742). Top down: the Arcs' card, the list's own; "+
 * New" across its row and Search at its right, each an action there is
 * (row 31); the list in its sections, which is the sidebar's own
 * (`Sections`) and only placed here, with that row in it; and the
 * list's view, Quiet's bell and the gear, Banda's settings. The
 * Window's root draws it while the sidebar is kept shown, beside the
 * card; in a window too
 * narrow for both, across over it, one at a time (row 95): what opens a
 * Pane or the menu gives the card back. It is the sidebar to what reads
 * the page by `data-sidebar`: with no motion it jumps, its fields keep
 * their keys, and a cut title's tip stands beside it. Hidden by the
 * logo, it slides
 * out over the card while the pointer is on the logo, the window's left
 * edge or itself (row 24; `slide.ts`). It is drawn again as its
 * Projects change, not at each change of the Tiling. Its edge is dragged
 * to size it, as the old window's is.
 */
import type { Engine, ProjectSummary } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { magnetOf } from "@banda/ui/lib/borders"
import { cn } from "@banda/ui/lib/utils"
import { PlusIcon, SearchIcon, SettingsIcon } from "lucide-react"
import { memo, useEffect, useState } from "react"
import { useStore } from "@banda/core/react"
import { useLookColumns, useLookSidebar } from "../look"
import {
  Dismiss,
  Edge,
  MachinesPopover,
  rowLook,
  Sections,
  sectionsView,
  type SidebarView,
  useOpen,
  ViewMenu,
} from "../sidebar"
import { PushAsk } from "../devices/PushAsk"
import { Bell } from "../bar/bell/Bell"
import { usePhone } from "../phone"
import { AskedTrust } from "../trust/TrustCard"
import { FLOATING } from "../window/Peek"
import { useTopStands } from "../window/top"
import type { Sides } from "./sides"
import { pointerSlide } from "./slide"

/** What the Window keeps of its sidebar's width, this device's (the
 * Window's `useDocked`): how wide, and the narrowest column it leaves
 * room for; a new width, the sidebar hidden, and whether letting go now
 * would hide it. */
type Docked = {
  sidebarWidth: number
  columnMin: number
  hiding: boolean
  setSidebarWidth: (rem: number) => void
  hideSidebar: () => void
  setHiding: (hiding: boolean) => void
  /** The list across the card let go: the card shows. */
  hideOver: () => void
}

type SideProps = {
  docked: Docked
  engine: Engine
  projects: ProjectSummary[]
  /** Whether it is shown, and how: too narrow for the card beside it, the
   * list is across, over the card, which a pick gives back (#2742, row
   * 95). */
  sides: Sides
}

/** The sidebar, and the trust card a Task's line or mode asks by, there
 * whether the sidebar is shown or not (#4008). */
export function Side(props: SideProps) {
  return (
    <>
      <AskedTrust engine={props.engine} projects={props.projects} />
      <Sidebar {...props} />
    </>
  )
}

/** The sidebar with the edge that sizes and hides it, the one the old
 * window's has (`Edge`; #2742, row 52): one part, one width kept. */
function Sidebar({ docked, sides, ...shown }: SideProps) {
  // Folded and scrolled as it was left, wherever it is drawn next.
  const [kept] = useState(sectionsView)
  const { snap } = useLookColumns()
  const list = { ...shown, kept }
  if (sides.slides) return <Slides {...list} />
  if (!sides.shown) return null
  if (sides.across)
    return (
      <Dismiss value={docked.hideOver}>
        <List {...list} hiding={false} place="across" />
        <Stands />
      </Dismiss>
    )
  return (
    <>
      <List {...list} hiding={docked.hiding} place="beside" />
      <Edge
        width={docked.sidebarWidth}
        columnMin={docked.columnMin}
        onWidth={docked.setSidebarWidth}
        onHide={docked.hideSidebar}
        onHiding={docked.setHiding}
        flush
        magnet={magnetOf(snap)}
      />
    </>
  )
}

/** The list across the card took its place, and its keys (#4823, #4838). */
function Stands() {
  useTopStands()
  return null
}

/** The sidebar hidden: nothing of it, but the window's left edge, which
 * pulls it out as the logo does. Out, it is the same list on a card of its
 * own, over the Window's, which keeps its width. */
function Slides(list: {
  engine: Engine
  projects: ProjectSummary[]
  kept: SidebarView
}) {
  const [{ slid, follow }] = useState(pointerSlide)
  const now = useStore(slid, (slid) => slid)
  useEffect(follow, [follow])
  return (
    <>
      <div
        aria-hidden
        data-side-edge=""
        className="absolute inset-y-0 left-0 z-sidebar w-2"
      />
      {now !== "in" && (
        <div
          data-slid={now}
          className={cn(
            "absolute top-0 bottom-2 left-2 z-sidebar flex pt-1 transition-transform duration-(--dur) ease-(--ease) in-data-still:transition-none data-[slid=going]:-translate-x-[calc(100%+--spacing(4))] motion-reduce:transition-none starting:-translate-x-[calc(100%+--spacing(4))]",
            FLOATING
          )}
        >
          <List {...list} hiding={false} place="out" />
        </div>
      )}
    </>
  )
}

const List = memo(function List({
  engine,
  projects,
  kept,
  hiding,
  place,
}: {
  engine: Engine
  projects: ProjectSummary[]
  kept: SidebarView
  /** Letting the edge go now would hide it: it is drawn faint. */
  hiding: boolean
  /** Beside the card, across it, or out over it. */
  place: "beside" | "across" | "out"
}) {
  const look = useLookSidebar()
  const phone = usePhone()
  // Over the card, what opens lets the list go first, as its rows do.
  const run = useOpen()
  const keyFor = useKeyLabel()
  const key = keyFor("pane.new")
  return (
    <aside
      data-next-side=""
      data-sidebar=""
      // It has the keys there, but on a phone, which has none.
      data-across={place === "across" && !phone ? "" : undefined}
      aria-label="Sidebar"
      className={cn(
        "flex shrink-0 flex-col pb-1 pl-1",
        place === "across"
          ? "absolute inset-0 z-sidebar bg-desk pr-1"
          : "w-(--sidebar-width)",
        place === "out" && "pr-1",
        hiding && "*:opacity-40"
      )}
    >
      {phone && <PushAsk engine={engine} />}
      <Sections
        engine={engine}
        projects={projects}
        look={look}
        kept={kept}
        passing={place === "out"}
      >
        <div className="flex items-center gap-0.5 px-1.5">
          <button
            type="button"
            onClick={() => run("pane.new")}
            {...rowLook(
              {},
              "group/new flex min-w-0 flex-1 items-center gap-2 px-2 text-ui text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50 in-data-phone:min-h-(--touch-row)"
            )}
          >
            <PlusIcon className="size-3.5 shrink-0" />
            New
            {key && (
              <span className="ml-auto shrink-0 text-small opacity-0 transition-opacity duration-(--dur-fast) ease-(--ease) group-hover/new:opacity-60">
                {key}
              </span>
            )}
          </button>
          <Button
            variant="ghost"
            size="icon-sm"
            className="text-muted-foreground"
            aria-label="Search"
            title={keyFor("menu.open", "Search")}
            onClick={() => run("menu.open")}
          >
            <SearchIcon />
          </Button>
        </div>
      </Sections>
      <div className="flex justify-end px-1.5 pt-0.5">
        {/* The machines' dot, with another machine, on the left, apart
            from the buttons, as the old window's foot has it (#4299). */}
        <MachinesPopover left />
        {/* The list's view (Roma, 2026-12-18; #4241), as the old window's
            foot has it (#4192). Quiet is the Bar's bell's (#4436), here
            on a phone, which has no Bar (#3968). */}
        <ViewMenu next />
        {phone && <Bell engine={engine} />}
        <Button
          variant="ghost"
          size="icon-sm"
          className="text-muted-foreground"
          aria-label="Settings"
          title={keyFor("settings.open", "Settings")}
          onClick={() => run("settings.open")}
        >
          <SettingsIcon />
        </Button>
      </div>
    </aside>
  )
})
