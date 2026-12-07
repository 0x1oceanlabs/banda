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
import { cn } from "@banda/ui/lib/utils"
import type { CSSProperties } from "react"
import { Meta } from "../cards/parts"
import type { Tone } from "../cards/model"
import { CardTime } from "../cards/Time"
import { actsWidth } from "../model/acts"
import type { PaneRow as Row } from "../model/panes"
import { XIcon } from "lucide-react"
import { useRun } from "@banda/core/react"
import { useInFocus, usePaneMenus, usePaneNamed } from "../sources"
import { useOpen } from "./open"
import { pickProps } from "./usePick"

/** The ×'s room in the row's last cell, as a card keeps its acts'. */
const ROOM = { "--room": `${actsWidth(1)}px` } as CSSProperties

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
   * Project is the card's. */
  under?: boolean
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
        render={<div className="group/pane relative" data-pane-row="" />}
      >
        <button
          type="button"
          {...pickProps(stop, picked)}
          data-pane={pane.id}
          data-current={current || undefined}
          title={says}
          tabIndex={-1}
          className={cn(
            "flex w-full min-w-0 items-center gap-2 rounded-control px-2 py-1 text-left text-ui text-muted-foreground outline-none group-hover/pane:bg-foreground/5 hover:text-foreground",
            under && "pl-7",
            (current || calls) && "text-foreground",
            current && "bg-foreground/8"
          )}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => open("pane.pick", { entry: pane.id })}
        >
          {mark ? (
            <ThreadMark listed={{ id: pane.id, mark }} className="size-3.5" />
          ) : (
            Icon && <Icon className="size-3.5 shrink-0" />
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
              {summary && !under && (
                <span title={projectLabel(summary)}>
                  <ProjectSign project={summary} size={14} />
                </span>
              )}
            </span>
            <span data-acts-room="" style={ROOM} className="[grid-area:1/1]" />
          </span>
        </button>
        {/* Over the row's right, as a card's acts: hidden from the keys
            and a screen reader, which have the menu's Close. */}
        <span
          aria-hidden
          data-acts=""
          className="absolute top-1/2 right-1 -translate-y-1/2"
        >
          <Button
            variant="ghost"
            size="icon-xs"
            tabIndex={-1}
            aria-label={`Close ${title}`}
            title="Close"
            data-pane-close=""
            className="size-5 text-muted-foreground"
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => run("pane.close", { entry: pane.id })}
          >
            <XIcon className="size-3.5" />
          </Button>
        </span>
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
