/**
 * The new window's sidebar: the main navigation, on the glass at the
 * Window's left (#2742). Top down: "+ New" across its row and Search at
 * its right, each an action there is (row 31); the list in its sections,
 * which is the sidebar's own (`Sections`) and only placed here; and the
 * gear, Banda's settings. A window too `narrow` for it and the card, as a
 * phone's, draws the card alone for now.
 */
import type { Engine, ProjectSummary } from "@banda/contract"
import { useRun } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { PlusIcon, SearchIcon, SettingsIcon } from "lucide-react"
import { useLookSidebar } from "../look"
import { Sections } from "../sidebar"
import { AskedTrust } from "../trust/TrustCard"

export function Side({
  narrow,
  engine,
  projects,
}: {
  narrow: boolean
  engine: Engine
  projects: ProjectSummary[]
}) {
  const look = useLookSidebar()
  const run = useRun()
  const keyFor = useKeyLabel()
  if (narrow) return null
  const key = keyFor("pane.new")
  return (
    <aside
      data-next-side=""
      aria-label="Sidebar"
      className="flex w-(--sidebar-width) shrink-0 flex-col pb-1 pl-1"
    >
      <div className="flex items-center gap-0.5 px-1.5 pb-1">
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
      <Sections engine={engine} projects={projects} look={look} />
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
}
