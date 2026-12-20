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
import { useOwnWindow } from "./here"
import { identityOf, leads } from "../registry"
import { groupsOf } from "../tiling/card"
import { entries, focused, samePane, type Workspaces } from "../tiling/model"
import { pickOf } from "../tiling/opening"

type Picked = NonNullable<ReturnType<typeof pickOf>>

/** How long a Task picked is waited for, to go to its window. */
const WAITED = 10_000

/** The Window that shows each Pane also brings it back. A Task takes its
 * tabs in the new window only. Switching layouts brings the Tasks back,
 * since each window keeps the layout it started with. */
function windowsOf(state: Workspaces, own: ReadonlySet<string>, next: boolean) {
  const tasks = () =>
    own.size === 0
      ? []
      : groupsOf(state, leads).flatMap(({ lead, panes }) =>
          lead && own.has(lead.id) ? [{ id: lead.id, panes }] : []
        )
  // The old layout needs the Groups only on a switch.
  const out = next ? tasks() : undefined
  const tabs = new Map<string, string>()
  for (const task of out ?? [])
    for (const pane of task.panes) tabs.set(pane.id, task.id)
  return {
    away: tabs.size ? new Set([...own, ...tabs.keys()]) : own,
    windowOf: (id: string) => tabs.get(id) ?? (own.has(id) ? id : undefined),
    closing: (switched: boolean) =>
      switched
        ? (out ?? tasks()).map(({ id }) => id)
        : [...tabs.keys()].filter((id) => own.has(id)),
  }
}

export function usePoppedOut(
  drawnNow: () => Workspaces,
  workspaces: Workspaces,
  next: boolean
) {
  const windows = useOwnWindow()
  const [own, setOwn] = useState<ReadonlySet<string>>(() => new Set())
  useEffect(() => device.popped.follow(setOwn), [])
  const { away, windowOf, closing } = useMemo(
    () => windowsOf(workspaces, own, next),
    [workspaces, own, next]
  )
  const awayNow = useRef(away)
  const was = useRef(next)
  useEffect(() => {
    awayNow.current = away
    const switched = next !== was.current
    was.current = next
    for (const id of closing(switched)) device.popped.close(id)
  }, [away, closing, next])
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
      // A phone has no window of a Pane's own: its key does nothing.
      if (!windows) return
      const want = task && pickOf(task)
      if (want) {
        wanted.current = [...wanted.current, want]
        goes(drawnNow())
        // One drawn already goes as it is: no pick moves this card.
        if (!wanted.current.includes(want)) return
        // A browser opens a tab only on the Person's click or key: one is
        // readied now for the Pane that stands after the pick, and closed
        // if none does (#4610).
        const release = device.popped.prepare()
        const forget = () => {
          drop(want)
          release()
        }
        void pick?.(task).then(
          (route) => (route.runs ? setTimeout(forget, WAITED) : forget()),
          forget
        )
        return
      }
      const entry = focused(drawnNow())?.id
      if (!entry) return
      const window = windowOf(entry)
      if (window === undefined) popOut(entry)
      else device.popped.close(window)
    },
    [popOut, drawnNow, goes, windowOf, windows]
  )
  return { away, awayNow, popOut, togglePopOut }
}
