import { FadeText } from "@banda/ui/components/fade-text"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { projectLabel } from "@banda/ui/lib/projects"
import { cn } from "@banda/ui/lib/utils"
import type { PaneRow as Row } from "../model/panes"
import { useInFocus, usePaneNamed } from "../sources"
import { useOpen } from "./open"
import { pickProps } from "./usePick"

/**
 * An open Pane's row in the section "Panes" (ADR 0143, decision 3): its
 * kind's icon, what it is called now, its quieter detail and its
 * Project's Sign. A click, or Enter on the pick, goes to the Pane where
 * it stands (`pane.pick`, by its id); the sidebar does nothing itself.
 */
export function PaneRow({
  pane,
  stop,
  picked,
  under = false,
}: {
  pane: Row
  /** Its key among the list's stops. */
  stop: string
  picked: boolean
  /** It stands under its Task's card, set in from it, with no Sign: its
   * Project is the card's. */
  under?: boolean
}) {
  const open = useOpen()
  const current = useInFocus(pane.id)
  const { Icon, title, detail } = usePaneNamed(pane)
  const { summary } = pane
  return (
    <button
      type="button"
      {...pickProps(stop, picked)}
      data-pane={pane.id}
      data-current={current || undefined}
      tabIndex={-1}
      className={cn(
        "flex w-full min-w-0 items-center gap-2 rounded-control px-2 py-1 text-left text-ui text-muted-foreground outline-none hover:bg-foreground/5 hover:text-foreground",
        under && "pl-7",
        current && "bg-foreground/8 text-foreground"
      )}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => open("pane.pick", { entry: pane.id })}
    >
      {Icon && <Icon className="size-3.5 shrink-0" />}
      <FadeText tip={title} className="min-w-0 flex-1">
        {title}
      </FadeText>
      {detail && (
        <span className="max-w-[40%] shrink-0 truncate text-meta text-muted-foreground">
          {detail}
        </span>
      )}
      {summary && !under && (
        <span className="shrink-0" title={projectLabel(summary)}>
          <ProjectSign project={summary} size={14} />
        </span>
      )}
    </button>
  )
}
