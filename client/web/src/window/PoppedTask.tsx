/**
 * A Task's card in a window of its own (#4263; #2742, the second-agent
 * mock): in the new window, a Task's Agent popped out takes its Group
 * along, as the card draws it, with no sidebar and no Bar: the Agent at
 * the left, its Panes as tabs at the right, the one in front under them.
 * Which one is in front is this window's own, so the Window's focus never
 * moves; what it opens goes to the Window, into the Group, and comes here
 * as a tab, in front. The Window's card draws the Group as away meanwhile
 * (`windowsOf` in `popped-out.ts`).
 */
import type { ProjectSummary } from "@banda/contract"
import { BehindContext } from "@banda/ui/components/keeps-keys"
import { SURFACE } from "@banda/ui/components/surface"
import { cn } from "@banda/ui/lib/utils"
import { type ReactNode, useMemo, useState } from "react"
import { Opens } from "../card/Opens"
import { CardTabs } from "../card/Tabs"
import { showsOf } from "../registry"
import type { Entry } from "../tiling/model"
import { type Frame, PaneFrame } from "../tiling/PaneFrame"
import { askingFirst, type Closing } from "./closing"
import type { Around } from "./popped-pane"

export function PoppedTask({
  lead,
  panes,
  modules,
  project,
  frame,
  closing,
  tab,
}: {
  lead: Entry
  /** The Group's other Panes, its tabs. */
  panes: readonly Entry[]
  modules: readonly string[]
  project: (entry: Entry) => ProjectSummary | undefined
  /** The lead's frame. */
  frame: Frame
  /** This window's questions before a Pane closes. */
  closing: Closing
  /** Draws the tab `id` with `draw`, as the engine has it, its frame
   * made of `around` (`PoppedPane`). */
  tab: (
    id: string,
    around: Around,
    draw: (entry: Entry, frame: Frame) => ReactNode
  ) => ReactNode
}) {
  const [focused, setFocus] = useState(lead.id)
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
  // The focus on a tab that closed goes to the one in front, or the Agent.
  const focus =
    focused === lead.id || panes.some(({ id }) => id === focused)
      ? focused
      : (shown?.id ?? lead.id)
  const focusOn = useMemo(
    () => (entry: string) => {
      setFocus(entry)
      if (entry !== lead.id) setFront(entry)
    },
    [lead.id]
  )
  // A hand's close of a tab, its × or its head's, asks first here, where
  // the Pane says what closing it ends, its tab in front (#4277): the
  // Window has the Group away and would close it at once. Close sends it
  // on to the Window. The Agent's head closes as it did.
  const own = useMemo<Frame>(() => {
    const run: Frame["run"] = (action, args, from) => {
      const entry = args?.entry
      if (action !== "pane.close" || typeof entry !== "string")
        return frame.run(action, args, from)
      askingFirst(
        closing,
        entry,
        () => frame.run(action, args, from),
        () => focusOn(entry)
      )
    }
    return {
      ...frame,
      run,
      focus: focusOn,
      closeByHand: (entry) =>
        entry === lead.id ? frame.close(entry) : run("pane.close", { entry }),
    }
  }, [frame, focusOn, closing, lead.id])
  // + after the tabs, or in the Agent's head while there are none, as
  // the card has it. What it opens goes to the Window, into the Group,
  // and comes here as a tab, in front. It has no Reopen line, which is
  // the card's: `pane.reopen` brings back what the Window's Group in
  // focus closed, and this one is away there.
  const plus = <Opens modules={modules} from={lead} frame={own} />
  const tile = (entry: Entry, card: "lead" | "tab", frame: Frame) => (
    <BehindContext value={card === "tab" && entry.id !== shown?.id}>
      <PaneFrame
        entry={entry}
        modules={modules}
        focused={focus === entry.id}
        marked={false}
        unlisted={card === "lead" && showsOf(entry.pane) !== null}
        project={project(entry)}
        mixed={false}
        frame={frame}
        hidden={card === "tab" && entry.id !== shown?.id}
        card={card}
        actions={card === "lead" && shown === undefined ? plus : undefined}
      />
    </BehindContext>
  )
  return (
    <div
      // Where a tab's question before it closes stands (`window/Asks.tsx`).
      data-popped-task=""
      className={cn(
        // The card on the desk, as the window draws it.
        "m-2 grid min-h-0 min-w-0 grow overflow-hidden",
        SURFACE,
        shown !== undefined && "grid-cols-2"
      )}
    >
      <div className="flex min-h-0 min-w-0 flex-col">
        {tile(lead, "lead", own)}
      </div>
      {shown !== undefined && (
        <div className="flex min-h-0 min-w-0 flex-col border-l border-border">
          <div className="flex min-w-0 items-center pr-2">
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
            {plus}
          </div>
          {panes.map((pane) => (
            <div
              key={pane.id}
              className={cn(
                "min-h-0 min-w-0 grow flex-col",
                pane === shown ? "flex" : "hidden"
              )}
            >
              {tab(pane.id, own, (entry, frame) => tile(entry, "tab", frame))}
            </div>
          ))}
        </div>
      )}
    </div>
  )
}
