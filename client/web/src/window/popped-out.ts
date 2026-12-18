/**
 * The Panes in windows of their own (ADR 0025, decision 9): main keeps
 * which, and their places in the workspaces keep stand-ins. In the new
 * window, a Task's Agent away takes its Group's Panes to its window, the
 * Task's card (#4263): they are away here too, for all that leaves a
 * Pane away to its window, and its key brings the Task back.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { device } from "../boot"
import { leads } from "../registry"
import { awayWith, groupsOf } from "../tiling/card"
import { focused, type Workspaces } from "../tiling/model"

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
  // Its window opens as big as its tile.
  const popOut = useCallback((entry: string) => {
    const tile = document.querySelector(`[data-tile="${CSS.escape(entry)}"]`)
    const size = tile?.getBoundingClientRect()
    device.popped.open(entry, size?.width ?? 0, size?.height ?? 0)
  }, [])
  // The Pane in focus goes to a window of its own, or comes back.
  const togglePopOut = useCallback(() => {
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
  }, [popOut, drawnNow])
  return { away, awayNow, popOut, togglePopOut }
}
