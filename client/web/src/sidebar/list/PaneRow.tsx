import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
} from "@banda/ui/components/context-menu"
import { callColor, ThreadMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { FadeText } from "@banda/ui/components/fade-text"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { useMinute } from "@banda/ui/hooks/use-now"
import { projectLabel } from "@banda/ui/lib/projects"
import type { CSSProperties } from "react"
import { MarkCell, Meta } from "../cards/parts"
import { ROW_ACT, RowActs, rowLook } from "../cards/row"
import type { Tone } from "../cards/model"
import { CardTime } from "../cards/Time"
import type { PaneRow as Row } from "../model/panes"
import { XIcon } from "lucide-react"
import { useRun } from "@banda/core/react"
import { useInFocus, usePaneMenus, usePaneNamed } from "../sources"
import { useOpen } from "./open"
import { pickProps } from "./usePick"

/** The × keeps its room in the row's last cell, as a card its acts'. */
const ONE_ACT = { "--acts": 1 } as CSSProperties

/**
 * An open Pane's row in the section "Panes" (ADR 0143, decision 3): its
 * kind's icon, what it is called now, its quieter detail and its
 * Project's Sign. While it says a Mark, as a terminal that calls (ADR
 * 0161, decision 5), the Mark stands in the icon's place; and a time it
 * says stands in the detail's, in its call's colour. A click, or Enter
 * on the pick, goes to the Pane where it stands (`pane.pick`, by its id). Under the pointer a × in the Sign's
 * place closes it (`pane.close`, by its id); a right click, Shift+F10 or
 * the Menu key opens its header's own menu there (`usePaneMenus`). The
 * sidebar does nothing itself.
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
   * Project is the card's. In the open Task's block it is smaller, and
   * the fill is the block's. */
  under?: boolean | "block"
}) {
  const open = useOpen()
  const current = useInFocus(pane.id)
  const { Icon, title, detail, mark, since, progress, says } =
    usePaneNamed(pane)
  const { summary } = pane
  const menus = usePaneMenus()
  const calls = mark && callColor(mark)
  // Closing changes in place: the Sidebar over the Strip stays.
  const run = useRun()
  return (
    <ContextMenu>
      <ContextMenuTrigger
        render={
          <div
            className="group/pane relative"
            data-pane-row=""
            style={ONE_ACT}
          />
        }
      >
        <button
          type="button"
          {...pickProps(stop, picked)}
          data-pane={pane.id}
          data-current={current || undefined}
          title={says}
          tabIndex={-1}
          // In the open Task's block, the fill is the block's.
          {...rowLook(
            { current: current && under !== "block" },
            "flex w-full min-w-0 items-center gap-2 px-2 text-left text-ui text-muted-foreground outline-none hover:text-foreground",
            under && "pl-8",
            (current || calls) && "text-foreground",
            under === "block" && "text-ui"
          )}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => open("pane.pick", { entry: pane.id })}
        >
          {mark ? (
            <MarkCell>
              <ThreadMark listed={{ id: pane.id, mark }} className="size-3.5" />
            </MarkCell>
          ) : (
            Icon && <Icon className="size-4 shrink-0" />
          )}
          <FadeText tip={title} className="min-w-0 flex-1">
            {title}
          </FadeText>
          {/* The × takes their place under the pointer, in one cell with
              its room, as a card's acts take its time's. */}
          <span className="grid shrink-0 items-center justify-items-end">
            <span
              data-acts-time=""
              className="flex items-center gap-2 [grid-area:1/1]"
            >
              {progress !== undefined ? (
                <Meta>{progress}%</Meta>
              ) : since !== undefined ? (
                <Since at={since} tone={calls} />
              ) : (
                detail && (
                  <span className="max-w-24 truncate text-meta text-muted-foreground">
                    {detail}
                  </span>
                )
              )}
              {/* The × takes its place under the pointer, so it has no card.
                  Its name is a title, which is no part of the row's name. */}
              {summary && !under && (
                <span className="flex shrink-0" title={projectLabel(summary)}>
                  <ProjectSign project={summary} size={14} />
                </span>
              )}
            </span>
            <span data-acts-room="" className="[grid-area:1/1]" />
          </span>
        </button>
        {/* Over the row's right, as a card's acts: the menu has Close. */}
        <RowActs>
          <Button
            {...ROW_ACT}
            aria-label={`Close ${title}`}
            title="Close"
            data-pane-close=""
            onClick={() => run("pane.close", { entry: pane.id })}
          >
            <XIcon />
          </Button>
        </RowActs>
      </ContextMenuTrigger>
      <ContextMenuContent aria-label="Pane menu" className="w-72">
        {menus(pane.id)}
      </ContextMenuContent>
    </ContextMenu>
  )
}

/** How long ago `at` was, as a card says its time: drawn again as each
 * minute begins, never by the second. */
function Since({ at, tone }: { at: number; tone: Tone | undefined }) {
  const time = { kind: "ago" as const, at, ...(tone && { tone }) }
  return <CardTime time={time} now={useMinute()} />
}
