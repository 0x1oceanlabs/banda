/**
 * What the window's Threads mean to the Person's pages, which are
 * Electron's: the end of a Thread's turn ends its drive, and its own end
 * the lend of a tab to it (ADR 0083, decision 4); the Person's answers on
 * a page go to the Thread that waits there; and its row says it waits.
 */
import type { Engine } from "@banda/contract"
import type { Listed, Watch, WatchProps } from "@banda/ui/pane"
import { useEffect } from "react"
import type { SiteAnswer, Wait } from "./desktop"
import { browserHost } from "./host"
import { asking, drivers, lends, watchPages, watchWaits } from "./pages"
import {
  doneWith,
  tellThread,
  threadOf,
  threadsIn,
  watchLists,
  windowNow,
} from "./threads"

/**
 * Follows the Threads that drive tabs until the return is called: one
 * whose turn ended, or that began another, drives none now, and main lets
 * its tabs go. A Thread that drives with no turn running, as a test's
 * Agent does, drives until the Person stops it. A Thread a tab is lent to
 * that its Project lists no more, once it lists Threads at all, is gone:
 * its session ended, and main ends the lend. With no window there are no
 * lists, which says nothing of any Thread.
 */
export function followThreads(): () => void {
  /** When the turn began that each driving Thread runs. */
  const turns = new Map<string, number>()
  const check = () => {
    const window = windowNow()
    if (!window) return
    for (const { agent, project } of lends()) {
      const listed = window.items.get()[project] ?? []
      if (!threadsIn(listed).length) continue
      if (!listed.some((each) => each.agent === agent))
        browserHost()?.ended(agent)
    }
    const driving = drivers()
    for (const agent of driving) {
      const began = threadOf(agent)?.listed.began
      const was = turns.get(agent)
      if (was === undefined) {
        if (began !== undefined) turns.set(agent, began)
      } else if (began !== was) {
        turns.delete(agent)
        browserHost()?.settled(agent)
      }
    }
    for (const agent of turns.keys())
      if (!driving.has(agent)) turns.delete(agent)
  }
  const stops = [watchLists(check), watchPages(check)]
  check()
  return () => {
    for (const stop of stops) stop()
  }
}

/**
 * The Person is done with what the Thread of `agent` handed them on the
 * page of `contents`, `why` (ADR 0029, decision 6): the tab is the
 * Thread's again.
 */
export const handBack = (
  engine: Engine,
  contents: number,
  agent: string,
  why: string
) =>
  tell(engine, agent, browserHost()?.answered(contents, agent), doneWith(why))

/** What the Thread hears of each answer to whether it may use a site. */
const SAID: Record<SiteAnswer, string> = {
  once: "allowed once. Carry on.",
  always: "always allowed. Carry on.",
  deny: "denied. Carry on without it.",
}

/** The Person's answer to whether the Thread of `agent` may use `site`,
 * which it waits for on the page of `contents` (decision 7, B). */
export const allowSite = (
  engine: Engine,
  contents: number,
  agent: string,
  site: string,
  answer: SiteAnswer
) =>
  tell(
    engine,
    agent,
    browserHost()?.allowed(contents, agent, answer),
    `${site}: ${SAID[answer]}`
  )

/** Says `text` in the Thread of `agent` once main took the answer it
 * waited for. A second press finds no wait, and says nothing. */
async function tell(
  engine: Engine,
  agent: string,
  answered: Promise<boolean> | undefined,
  text: string
): Promise<void> {
  if (await answered) await tellThread(engine, agent, text)
}

/** What the sidebar's row of a Thread that waits for the Person on a tab
 * says: one they stopped, once it called there again; one that handed the
 * tab over, at once. */
function callOf(wait: Wait): string {
  switch (wait.reason) {
    case "stopped":
      return "Stopped on a tab: let it drive again there"
    case "handoff":
      return `Your turn in a tab: ${wait.why}`
    case "site":
      return `Asks to use ${wait.site}`
  }
}

/**
 * The Threads of a Project that wait for the Person on a tab, as their rows
 * show it (ADR 0029, decision 6): a Thread the Person stopped asks them
 * once it calls there again, and the window calls them as for a
 * Harness's Question. Stopping it calls nobody: the Person did.
 */
export const waitsWatch: Watch = { Watch: WaitsWatch }

function WaitsWatch({ project, report }: WatchProps) {
  useEffect(() => {
    let was: string | undefined
    const check = () => {
      const listed = asking().flatMap(({ contents, wait, asked }): Listed[] => {
        const { agent } = wait
        const thread = threadOf(agent)
        if (thread?.project !== project) return []
        return [
          {
            id: `browser:${contents}:${agent}`,
            title: thread.listed.title,
            mark: "asking",
            changed: asked,
            calls: callOf(wait),
            on: agent,
            pane: thread.listed.pane,
          },
        ]
      })
      const said = JSON.stringify(listed)
      if (said === was) return
      was = said
      report({ listed })
    }
    check()
    // A Thread's title and Project are the lists'; the rest, the waits'.
    const stops = [watchLists(check), watchWaits(check)]
    return () => {
      for (const stop of stops) stop()
    }
  }, [project, report])
  return null
}
