/**
 * One empty New at most (#5795): New opens one where the Person is, and
 * any other with nothing in it goes, whatever opened the two. What is
 * empty its App says by its args (`PaneKind.empty`).
 */
import { useEffect, useRef } from "react"
import { making } from "./draft-folder"
import { emptyIn } from "../registry"
import type { Change } from "../tiling/arrange"
import { current, emptyNews, focused, type Workspaces } from "../tiling/model"
import { closing } from "../tiling/opening"

/** The IDs of the empty News, in windows of their own too. */
const newsOf = (workspaces: Workspaces): string[] =>
  workspaces.list.flatMap(({ columns }) => emptyNews(columns, emptyIn))

/** The empty News that go: all but the one in focus, else the last. Those
 * `away`, in windows of their own, stay. */
export function spareNews(
  workspaces: Workspaces,
  away: ReadonlySet<string>
): string[] {
  const news = newsOf(workspaces).filter((id) => !away.has(id))
  const at = focused(workspaces)?.id
  const stays = news.find((id) => id === at) ?? news.at(-1)
  return news.filter((id) => id !== stays)
}

/** Whether the Pane in focus is an empty New: "New" above the sidebar's
 * list shows as the open one, as it has no line of its own. */
export function onEmptyNew(workspaces: Workspaces): boolean {
  const at = focused(workspaces)?.id
  return emptyNews(current(workspaces).columns, emptyIn).some((id) => id === at)
}

/** As another New comes the spare ones go, by the window in front alone, as
 * its tidy of the empty workspaces (`tidiedInFront`). Those there as the
 * page starts stay till then: it is not told yet which are `away`. */
export function useOneNew(
  workspaces: Workspaces,
  away: ReadonlySet<string>,
  /** In front, with its workspaces read. */
  front: boolean,
  change: (how: Change) => unknown
): void {
  // Each is asked to go once: refused, it stays, and is not asked again at
  // the change its refusal is.
  const asked = useRef(new Set<string>())
  const before = useRef<readonly string[]>(undefined)
  useEffect(() => {
    if (!front) return
    const was = before.current
    before.current = newsOf(workspaces)
    if (!was || before.current.every((id) => was.includes(id))) return
    for (const id of spareNews(workspaces, away)) {
      if (asked.current.has(id) || making.has(id)) continue
      asked.current.add(id)
      change(() => closing(id))
    }
  }, [front, workspaces, away, change])
}
