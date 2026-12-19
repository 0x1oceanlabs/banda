/**
 * The way back in the card's head (#4264; #2742, the second-agent mock):
 * "‹ Alpha fixes the build", the Task the card showed before. A click
 * runs `group.before`, as Alt+Minus does: there and, again, back. Which
 * Task that is, is the card's (`before.ts`); this draws it.
 */
import { Badge } from "@banda/ui/components/badge"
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
    <Badge
      variant="chip"
      render={<button type="button" />}
      title={keyFor("group.before", `Back to ${title}`)}
      className="max-w-48 min-w-0 shrink gap-0.5 pl-1"
      onClick={run}
    >
      <ChevronLeftIcon />
      <span className="truncate">{title}</span>
    </Badge>
  )
}
