/**
 * The tabs of the card's side panel (#2742, rows 37 and 38; ADR 0188):
 * one for each Pane beside the Agent, its icon and its name, the one in
 * front filled, each with its ×. A click shows the Pane, which is the
 * frame's focus; × and a middle click close it, the frame's close. A tab
 * whose Thread calls the Person carries its mark in its icon's place, so
 * no call hides behind another tab, and one an Agent opened its dot.
 */
import { BandaMark, MARK_WORDS } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import type { Chime } from "@banda/ui/sound"
import { XIcon } from "lucide-react"
import { nameOf, useSaid } from "../registry"
import { useKeptNames } from "../tiling/kept"
import type { Entry } from "../tiling/model"
import { AgentMark, type Frame } from "../tiling/PaneFrame"

export function CardTabs({
  entries,
  active,
  called,
  marked,
  frame,
}: {
  entries: readonly Entry[]
  active: number
  called: (entry: Entry) => Chime | undefined
  /** An Agent opened it, and the Person has not looked at it yet. */
  marked: (entry: Entry) => boolean
  frame: Frame
}) {
  const said = useSaid()
  const names = useKeptNames()
  return (
    <div
      role="tablist"
      className="flex h-11 min-w-0 items-center gap-1 px-2 text-ui"
    >
      {entries.map((entry, e) => {
        const { title, Icon } = nameOf(
          entry.pane,
          said.get(entry.id),
          names.get(entry.id)
        )
        const call = called(entry)
        const shown = e === active
        return (
          <div
            key={entry.id}
            data-shown={shown}
            className="group/tab flex h-7 min-w-0 items-center rounded-control text-muted-foreground hover:text-foreground data-[shown=true]:bg-muted data-[shown=true]:text-foreground"
          >
            <button
              type="button"
              role="tab"
              aria-selected={shown}
              data-pane={entry.id}
              title={call ? `${title} · ${MARK_WORDS[call]}` : title}
              className="flex h-full min-w-0 items-center gap-1.5 pr-1 pl-2 outline-none focus-visible:underline"
              // The focus stays in the tile, as a Deck's names take none.
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => frame.focus(entry.id)}
              onAuxClick={(event) => {
                if (event.button === 1) frame.close(entry.id)
              }}
            >
              {call ? (
                <BandaMark
                  variant="agent"
                  state={call}
                  playful={0}
                  className="size-3.5 shrink-0"
                />
              ) : (
                Icon && <Icon className="size-3.5 shrink-0" />
              )}
              <span className="min-w-0 truncate">{title}</span>
              {marked(entry) && <AgentMark />}
            </button>
            <Button
              variant="ghost"
              size="icon-xs"
              tabIndex={-1}
              aria-label={`Close ${title}`}
              title="Close"
              className="mr-1 size-5 shrink-0 text-muted-foreground/70"
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => frame.close(entry.id)}
            >
              <XIcon />
            </Button>
          </div>
        )
      })}
    </div>
  )
}
