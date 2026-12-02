import { Button } from "@banda/ui/components/button"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { PlusIcon, SearchIcon } from "lucide-react"
import { useOpen } from "./open"

/**
 * The sidebar's head (ADR 0143, decision 1): Search and +, each a button
 * of an action there is. Search opens the Banda menu, the one search, as
 * its key does; + opens a new Pane, as its key does. The sidebar searches
 * nothing and starts nothing by itself.
 */
export function Head() {
  const keyFor = useKeyLabel()
  const open = useOpen()
  const key = keyFor("menu.open")
  return (
    <div className="flex items-center gap-0.5 px-1.5 pt-1.5 pb-0.5">
      <button
        type="button"
        aria-label="Search"
        title={keyFor("menu.open", "Search")}
        onClick={() => open("menu.open")}
        className="group/search flex h-7 min-w-0 flex-1 items-center gap-1.5 rounded-control px-1.5 text-ui text-muted-foreground/70 outline-none hover:bg-foreground/5 hover:text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring/50"
      >
        <SearchIcon className="size-3.5 shrink-0" />
        <span className="truncate">Search</span>
        {key && (
          <span className="ml-auto shrink-0 text-small opacity-0 transition-opacity duration-(--dur) ease-(--ease) group-hover/search:opacity-60">
            {key}
          </span>
        )}
      </button>
      <Button
        variant="ghost"
        size="icon-sm"
        className="text-muted-foreground"
        aria-label="New Pane"
        title={keyFor("pane.new", "New Pane")}
        onClick={() => open("pane.new")}
      >
        <PlusIcon />
      </Button>
    </div>
  )
}
