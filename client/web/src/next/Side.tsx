/**
 * The new window's sidebar: the main navigation, on the glass at the
 * Window's left (#2742). Top down: the Arcs' card, the list's own; "+
 * New" across its row and Search at its right, each an action there is
 * (row 31); the list in its sections, which is the sidebar's own
 * (`Sections`) and only placed here, with that row in it; and the gear,
 * Banda's settings. The Window's root draws it while the sidebar is kept
 * shown, beside the card; in a window too narrow for both, across
 * over it, one at a time (row 95): what opens a Pane or the menu gives
 * the card back. It is the sidebar to what reads the page by
 * `data-sidebar`: with no motion it jumps, its fields keep their keys,
 * and a cut title's tip stands beside it. It is drawn again as its
 * Projects change, not at each change of the Tiling. Its edge is dragged
 * to size it, as the old window's is.
 */
import type { Engine, ProjectSummary } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { cn } from "@banda/ui/lib/utils"
import { PlusIcon, SearchIcon, SettingsIcon } from "lucide-react"
import { memo } from "react"
import { useLookSidebar } from "../look"
import { Dismiss, Edge, Sections, useOpen } from "../sidebar"
import { AskedTrust } from "../trust/TrustCard"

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

/** The sidebar with the edge that sizes and hides it, the one the old
 * window's has (`Edge`; #2742, row 52): one part, one width kept. */
export function Side({
  docked,
  across,
  ...list
}: {
  docked: Docked
  engine: Engine
  projects: ProjectSummary[]
  /** Too narrow for the card beside it: the list across, over the card,
   * which a pick gives back (#2742, row 95). */
  across: boolean
}) {
  if (across)
    return (
      <Dismiss value={docked.hideOver}>
        <List {...list} hiding={false} across />
      </Dismiss>
    )
  return (
    <>
      <List {...list} hiding={docked.hiding} across={false} />
      <Edge
        width={docked.sidebarWidth}
        columnMin={docked.columnMin}
        onWidth={docked.setSidebarWidth}
        onHide={docked.hideSidebar}
        onHiding={docked.setHiding}
        flush
      />
    </>
  )
}

const List = memo(function List({
  engine,
  projects,
  hiding,
  across,
}: {
  engine: Engine
  projects: ProjectSummary[]
  /** Letting the edge go now would hide it: it is drawn faint. */
  hiding: boolean
  across: boolean
}) {
  const look = useLookSidebar()
  // Over the card, what opens lets the list go first, as its rows do.
  const run = useOpen()
  const keyFor = useKeyLabel()
  const key = keyFor("pane.new")
  return (
    <aside
      data-next-side=""
      data-sidebar=""
      aria-label="Sidebar"
      className={cn(
        "flex shrink-0 flex-col pb-1 pl-1",
        across
          ? "absolute inset-0 z-sidebar bg-desk pr-1"
          : "w-(--sidebar-width)",
        hiding && "*:opacity-40"
      )}
    >
      <Sections engine={engine} projects={projects} look={look}>
        <div className="flex items-center gap-0.5 px-1.5">
          <button
            type="button"
            onClick={() => run("pane.new")}
            className="group/new flex min-h-7.5 min-w-0 flex-1 items-center gap-2 rounded-control px-2 text-ui text-muted-foreground outline-none hover:bg-foreground/5 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50"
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
      <AskedTrust engine={engine} projects={projects} />
    </aside>
  )
})
