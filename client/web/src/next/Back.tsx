/**
 * The way back in the card's head (#4264; #2742, the second-agent mock):
 * "‹ Alpha fixes the build", the Task the card showed before. A click
 * runs `group.before`, as Alt+Minus does: there and, again, back. Which
 * Task that is, is the card's (`before.ts`); this draws it.
 */
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { ChevronLeftIcon } from "lucide-react"
import { nameOf, useSaid } from "../registry"
import { useKeptNames } from "../tiling/kept"
import type { Entry } from "../tiling/model"

export function Back({ to, run }: { to: Entry; run: () => void }) {
  const said = useSaid()
  const names = useKeptNames()
  const keyFor = useKeyLabel()
  const { title } = nameOf(to.pane, said.get(to.id), names.get(to.id))
  return (
    <button
      type="button"
      title={keyFor("group.before", `Back to ${title}`)}
      className="flex max-w-48 min-w-0 shrink items-center gap-0.5 rounded-small bg-muted py-0.5 pr-1.5 pl-1 text-meta text-muted-foreground hover:text-foreground"
      onClick={run}
    >
      <ChevronLeftIcon className="size-3 shrink-0" />
      <span className="truncate">{title}</span>
    </button>
  )
}
