/**
 * The Panes in windows of their own (ADR 0025, decision 9): main keeps
 * which, and their places in the workspaces keep stand-ins. In the new
 * window, a Task's Agent away takes its Group's Panes to its window, the
 * Task's card (#4263): they are away here too, for all that leaves a
 * Pane away to its window, and its key brings the Task back.
 */
import type { Route } from "@banda/core"
import type { Args } from "@banda/ui/module"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { device } from "../boot"
import { identityOf, leads } from "../registry"
import { awayWith, groupsOf } from "../tiling/card"
import { entries, focused, samePane, type Workspaces } from "../tiling/model"
import { pickOf } from "../tiling/opening"

type Picked = NonNullable<ReturnType<typeof pickOf>>

/** How long a Task picked is waited for, to go to its window. */
const WAITED = 10_000

export function usePoppedOut(
  drawnNow: () => Workspaces,
  workspaces: Workspaces,
  next: boolean
) {
  const [own, setOwn] = useState<ReadonlySet<string>>(() => new Set())
  useEffect(() => device.popped.follow(setOwn), [])
  const away = useMemo(
    () => (next ? awayWith(workspaces, own, leads) : own),
    [next, workspaces, own]
  )
  const awayNow = useRef(away)
  useEffect(() => {
    awayNow.current = away
  }, [away])
  // A Pane draws in one window: one in a window of its own whose Task
  // goes to its window comes back, to be its tab there; and the windows
  // of the Tasks come back as this one switches, as theirs draws by the
  // window it started with.
  const was = useRef(next)
  useEffect(() => {
    const switched = next !== was.current
    was.current = next
    if (own.size === 0 || !(next || switched)) return
    const tasks = groupsOf(workspaces, leads).filter(
      ({ lead }) => lead !== undefined && own.has(lead.id)
    )
    for (const { lead, panes } of tasks)
      for (const { id } of switched ? [lead!] : panes)
        if (own.has(id)) device.popped.close(id)
  }, [next, workspaces, own])
  // Its window opens as big as its tile, or as the room of the Panes
  // where that is hidden, as a Task's the card shows not yet (#4263).
  const popOut = useCallback((entry: string) => {
    const tile = document.querySelector(`[data-tile="${CSS.escape(entry)}"]`)
    const drawn = tile?.getBoundingClientRect()
    const size = drawn?.width
      ? drawn
      : document.querySelector("main")?.getBoundingClientRect()
    device.popped.open(entry, size?.width ?? 0, size?.height ?? 0)
  }, [])
  // A Task named goes to a window of its own once its Agent's Pane
  // stands, a pick away (#4263), or its window comes to the front, once
  // each time it is asked; one whose pick is refused, or whose Pane does
  // not stand soon after, is no longer waited for.
  const wanted = useRef<Picked[]>([])
  const drop = (want: Picked) => {
    wanted.current = wanted.current.filter((one) => one !== want)
  }
  const goes = useCallback(
    (state: Workspaces) => {
      const gone = new Set<string>()
      for (const want of wanted.current) {
        const lead = entries(state).find(
          (entry) => leads(entry) && samePane(entry, want, identityOf)
        )
        if (!lead) continue
        drop(want)
        if (!gone.has(lead.id)) popOut(lead.id)
        gone.add(lead.id)
      }
    },
    [popOut]
  )
  useEffect(() => goes(workspaces), [goes, workspaces])
  // The Pane in focus goes to a window of its own, or comes back.
  const togglePopOut = useCallback(
    (task?: Args, pick?: (task: Args) => Promise<Route>) => {
      const want = task && pickOf(task)
      if (want) {
        wanted.current = [...wanted.current, want]
        goes(drawnNow())
        // One drawn already goes as it is: no pick moves this card.
        if (!wanted.current.includes(want)) return
        const forget = () => drop(want)
        void pick?.(task).then(
          (route) => (route.runs ? setTimeout(forget, WAITED) : forget()),
          forget
        )
        return
      }
      const entry = focused(drawnNow())?.id
      if (!entry) return
      if (!awayNow.current.has(entry)) return popOut(entry)
      // A Pane of a Task away is in its window: the Task comes back.
      const group = groupsOf(drawnNow(), leads).find(({ panes }) =>
        panes.some(({ id }) => id === entry)
      )
      const lead = group?.lead?.id
      device.popped.close(
        lead !== undefined && awayNow.current.has(lead) ? lead : entry
      )
    },
    [popOut, drawnNow, goes]
  )
  return { away, awayNow, popOut, togglePopOut }
}
