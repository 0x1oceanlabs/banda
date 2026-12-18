/**
 * One Pane a window of its own draws (ADR 0025, decision 9), as the
 * engine keeps it: its args as it asked for them, drawn until the
 * engine's event has them, and its close, which a removed Project's asks
 * for. A Pane alone has one; a Task's card one for each of its Panes
 * (#4263). The rest of its frame is its window's (`Popped`).
 */
import type { Engine } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { type ReactNode, useCallback, useMemo, useState } from "react"
import { send } from "../tiling/arrange"
import { type Entry, samePane } from "../tiling/model"
import { keptPane } from "../tiling/naming"
import { closing } from "../tiling/opening"
import type { Frame } from "../tiling/PaneFrame"
import { useRemovedClose } from "./removed"

/** The workspaces as the engine keeps them, and when. */
export type KeptNow =
  { workspaces: Parameters<typeof keptPane>[0]; at: number } | undefined

/** What the window gives each of its Panes' frames. */
export type Around = Omit<Frame, "update" | "close">

/** The Pane `id` of `kept`, its frame and its close. */
export function usePoppedPane(
  engine: Engine,
  kept: KeptNow,
  id: string,
  around: Around
) {
  const [asked, setAsked] = useState<{ args: unknown; until: number }>()
  const found = kept && keptPane(kept.workspaces, id)
  const args = asked && kept && asked.until > kept.at ? asked.args : found?.args
  // The same object while it shows the same: an event of another Pane
  // does not draw it again.
  const [entry, setEntry] = useState<Entry>()
  const now: Entry | undefined = found && {
    id,
    project: found.project,
    pane: { kind: found.kind, args: args as PaneState["args"] },
  }
  if (now ? !entry || !samePane(entry, now) : entry) setEntry(now)
  const close = useCallback(() => {
    send(engine, closing(id).command).catch((error: unknown) =>
      console.warn("The Pane did not close:", error)
    )
  }, [engine, id])
  // The window leaves it to this one, which knows what is typed in it.
  useRemovedClose(entry, close)
  const frame: Frame = useMemo(
    () => ({
      ...around,
      update: (_entry, { args }: PaneState) => {
        setAsked({ args, until: Infinity })
        engine.commandAt("workspaces.update", { pane: id, args }).then(
          ({ at }) =>
            setAsked((was) =>
              was?.args === args ? { args, until: at ?? 0 } : was
            ),
          (error: unknown) => {
            console.warn("The workspaces did not change:", error)
            setAsked(undefined)
          }
        )
      },
      close,
    }),
    [around, engine, id, close]
  )
  return { entry, found, frame, close }
}

/** A Pane of a Task's card, drawn by `draw` once the engine has it. */
export function PoppedPane({
  engine,
  kept,
  id,
  around,
  draw,
}: {
  engine: Engine
  kept: KeptNow
  id: string
  around: Around
  draw: (entry: Entry, frame: Frame) => ReactNode
}) {
  const { entry, frame } = usePoppedPane(engine, kept, id, around)
  return entry ? draw(entry, frame) : null
}
