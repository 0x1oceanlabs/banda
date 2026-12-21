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

/** A Task takes its tabs with it. If one already had a window of its
 * own, it joins the Task there and its separate window closes. */
function windowsOf(state: Workspaces, own: ReadonlySet<string>) {
  const tabs = new Map<string, string>()
  if (own.size)
    for (const { lead, panes } of groupsOf(state, leads))
      if (lead && own.has(lead.id))
        for (const pane of panes) tabs.set(pane.id, lead.id)
  return {
    away: tabs.size ? new Set([...own, ...tabs.keys()]) : own,
    windowOf: (id: string) => tabs.get(id) ?? (own.has(id) ? id : undefined),
    closing: [...tabs.keys()].filter((id) => own.has(id)),
  }
}

export function usePoppedOut(
  drawnNow: () => Workspaces,
  workspaces: Workspaces
) {
  const windows = useOwnWindow()
  const [own, setOwn] = useState<ReadonlySet<string>>(() => new Set())
  useEffect(() => device.popped.follow(setOwn), [])
  const { away, windowOf, closing } = useMemo(
    () => windowsOf(workspaces, own),
    [workspaces, own]
  )
  const awayNow = useRef(away)
  useEffect(() => {
    awayNow.current = away
    for (const id of closing) device.popped.close(id)
  }, [away, closing])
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
