/**
 * The Panes in windows of their own (ADR 0025, decision 9): main keeps
 * which, and their places in the workspaces keep stand-ins. In the new
 * window, a Task's Agent away takes its Group's Panes to its window, the
 * Task's card (#4263): they are away here too, for all that leaves a
 * Pane away to its window, and its key brings the Task back.
 */
import type { Args } from "@banda/ui/module"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { device } from "../boot"
import { identityOf, leads } from "../registry"
import { awayWith, groupsOf } from "../tiling/card"
import { entries, focused, samePane, type Workspaces } from "../tiling/model"
import { pickOf } from "../tiling/opening"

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
  // A Task named goes to a window of its own once its Agent's Pane
  // stands, a pick away (#4263): at once where it stands already.
  const wanted = useRef<ReturnType<typeof pickOf>>(undefined)
  const goes = useCallback(
    (state: Workspaces) => {
      const want = wanted.current
      const lead =
        want &&
        entries(state).find(
          (entry) => leads(entry) && samePane(entry, want, identityOf)
        )
      if (!lead) return
      wanted.current = undefined
      if (!awayNow.current.has(lead.id)) popOut(lead.id)
    },
    [popOut]
  )
  useEffect(() => goes(workspaces), [goes, workspaces])
  // The Pane in focus goes to a window of its own, or comes back.
  const togglePopOut = useCallback(
    (task?: Args) => {
      if (task) {
        wanted.current = pickOf(task)
        return goes(drawnNow())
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
