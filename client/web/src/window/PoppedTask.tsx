/**
 * A Task's card in a window of its own (#4263; #2742, the second-agent
 * mock): in the new window, a Task's Agent popped out takes its Group
 * along, as the card draws it, with no sidebar and no Bar: the Agent at
 * the left, its Panes as tabs at the right, the one in front under them.
 * Which one is in front is this window's own, so the Window's focus never
 * moves; what it opens goes to the Window, into the Group, and comes here
 * as a tab, in front. The Window's card draws the Group as away meanwhile
 * (`awayWith`).
 */
import type { ProjectSummary } from "@banda/contract"
import { cn } from "@banda/ui/lib/utils"
import { useMemo, useState } from "react"
import { CardTabs } from "../card/Tabs"
import type { Entry } from "../tiling/model"
import { type Frame, PaneFrame } from "../tiling/PaneFrame"

export function PoppedTask({
  lead,
  panes,
  modules,
  project,
  frame,
}: {
  lead: Entry
  /** The Group's other Panes, its tabs. */
  panes: readonly Entry[]
  modules: readonly string[]
  project: (entry: Entry) => ProjectSummary | undefined
  frame: Frame
}) {
  const [focus, setFocus] = useState(lead.id)
  const [front, setFront] = useState<string>()
  // One that comes, as what the Agent opens, comes in front.
  const ids = panes.map((pane) => pane.id).join(" ")
  const [seen, setSeen] = useState(ids)
  if (seen !== ids) {
    const was = new Set(seen.split(" "))
    setSeen(ids)
    const come = panes.findLast((pane) => !was.has(pane.id))
    if (come) setFront(come.id)
  }
  const shown = panes.find((pane) => pane.id === front) ?? panes[0]
  const own = useMemo<Frame>(
    () => ({
      ...frame,
      focus: (entry) => {
        setFocus(entry)
        if (entry !== lead.id) setFront(entry)
      },
    }),
    [frame, lead.id]
  )
  const tile = (entry: Entry, card: "lead" | "tab") => (
    <PaneFrame
      entry={entry}
      modules={modules}
      focused={focus === entry.id}
      marked={false}
      project={project(entry)}
      mixed={false}
      frame={own}
      hidden={card === "tab" && entry !== shown}
      card={card}
    />
  )
  return (
    <div
      className={cn(
        "grid min-h-0 min-w-0 grow",
        shown !== undefined && "grid-cols-2"
      )}
    >
      <div className="flex min-h-0 min-w-0 flex-col">{tile(lead, "lead")}</div>
      {shown !== undefined && (
        <div className="flex min-h-0 min-w-0 flex-col border-l border-border">
          <CardTabs
            entries={panes}
            active={panes.indexOf(shown)}
            details={null}
            focused={focus === shown.id}
            lead={undefined}
            beside={undefined}
            called={() => undefined}
            marked={() => false}
            frame={own}
          />
          {panes.map((pane) => (
            <div
              key={pane.id}
              className={cn(
                "min-h-0 min-w-0 grow flex-col",
                pane === shown ? "flex" : "hidden"
              )}
            >
              {tile(pane, "tab")}
            </div>
          ))}
        </div>
      )}
    </div>
  )
}
