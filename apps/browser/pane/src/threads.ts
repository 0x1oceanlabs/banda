/**
 * The Threads that drive tabs with Banda's tools, as the window lists
 * them (ADR 0029, decision 4): the title a driven page's pill shows, the
 * way to its Thread, and the end of its turn, which ends its drive; and
 * the Threads of a Project the Person may lend a tab to, and the end of
 * one a tab is lent to (ADR 0083, decision 4).
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { Question } from "@banda/contract/browser"
import type { WindowApi } from "@banda/ui/module"
import {
  type Listed,
  listedOf,
  type Watch,
  type WatchProps,
} from "@banda/ui/pane"
import { useEffect, useMemo, useSyncExternalStore } from "react"
import type { SiteAnswer, Wait } from "./desktop"
import { browserHost } from "./host"
import { asking, drivers, lends, watchPages, watchWaits } from "./pages"

/** The window, while the module runs. */
let shell: WindowApi | null = null
/** What hears the window, from before the module runs. */
const listening = new Set<() => void>()
/** Calls `listener` as the module's window comes or goes and as its
 * lists or its Tiling change, from before the module runs; returns how
 * to stop. */
export const watchLists = (listener: () => void) => {
  listening.add(listener)
  return () => void listening.delete(listener)
}

/** The window, while the module runs: what a part drawn in another
 * App's Slot asks it through. */
export const windowNow = (): WindowApi | null => shell

/** The Thread of `agent` as the window lists it, and its Project. */
export function threadOf(
  agent: string
): { project: ProjectId; listed: Listed } | null {
  return shell && listedOf(shell.items.get(), agent)
}

/** The Thread of `agent` as listed, drawn again as the lists change. */
export function useThreadOf(agent: string): Listed | null {
  return useSyncExternalStore(watchLists, () => threadOf(agent)?.listed ?? null)
}

/** The Thread `thread` of `project` as listed, by its id, drawn again
 * as the lists change: its Agent, and the turn it runs. None while the
 * window does not list it. */
export function useListedThread(
  project: ProjectId,
  thread: string
): Listed | null {
  return useSyncExternalStore(
    watchLists,
    () =>
      shell?.items.get()[project]?.find((each) => each.id === thread) ?? null
  )
}

const NONE: readonly Listed[] = []

/** The Threads among `listed`, a Project's rows: each one an Agent works
 * in, the latest first. */
export function threadsIn(listed: readonly Listed[]): Listed[] {
  return listed
    .filter((each) => each.agent !== undefined)
    .toSorted((a, b) => b.changed - a.changed)
}

/** The Threads of `project`, the latest first, drawn again as the lists
 * change. */
export function useThreadsOf(project: ProjectId): readonly Listed[] {
  const listed = useSyncExternalStore(
    watchLists,
    () => shell?.items.get()[project] ?? NONE
  )
  return useMemo(() => threadsIn(listed), [listed])
}

/** `project`, as the window lists it: open on its machine. */
const listedProject = (project: ProjectId) =>
  shell?.projects().find((each) => each.id === project)

/** Whether `project` is open on its machine, as the window lists it, so
 * another Pane can show a file there (#3477): not a No Project Task's
 * before its first message makes it, nor one whose folder is missing.
 * Open, where no window says. */
export const isOpen = (project: ProjectId): boolean =>
  !shell || listedProject(project) !== undefined

/** The name of `project`, as the window shows it; none for one it has
 * not open. */
export function useProjectName(project: ProjectId): string | undefined {
  return useSyncExternalStore(watchLists, () => listedProject(project)?.name)
}

/** The name a lent tab's Thread, of `agent`, goes by: its title, or "A
 * Thread" while the window does not list it; none for a tab not lent.
 * Drawn again as the lists change. */
export function useLentTo(agent: string | undefined): string | undefined {
  return useSyncExternalStore(watchLists, () =>
    agent === undefined
      ? undefined
      : (threadOf(agent)?.listed.title ?? "A Task")
  )
}

/**
 * Follows the Threads that drive tabs until the return is called: one
 * whose turn ended, or that began another, drives none now, and main lets
 * its tabs go. A Thread that drives with no turn running, as a test's
 * Agent does, drives until the Person stops it. A Thread a tab is lent to
 * that its Project lists no more, once it lists Threads at all, is gone:
 * its session ended, and main ends the lend.
 */
export function followThreads(window: WindowApi): () => void {
  shell = window
  /** When the turn began that each driving Thread runs. */
  const turns = new Map<string, number>()
  const check = () => {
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
  const heard = () => {
    for (const listener of listening) listener()
  }
  const stops = [
    window.items.subscribe(heard),
    window.tiled.subscribe(heard),
    watchLists(check),
    watchPages(check),
  ]
  heard()
  return () => {
    for (const stop of stops) stop()
    if (shell !== window) return
    shell = null
    heard()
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
  tell(
    engine,
    agent,
    browserHost()?.answered(contents, agent),
    `Done: ${why}. Carry on.`
  )

/**
 * The same on a machine's tab, `tab` of `project` (ADR 0132, decision
 * 5): its machine, which keeps the handoff, says which Agent handed the
 * tab over and why as it ends it, and that Agent's Thread hears so here.
 */
export async function handBackThere(
  engine: Engine,
  project: ProjectId,
  tab: number
): Promise<void> {
  const { agent, why } = await engine.call(
    "browser.hand_back",
    { tab },
    { project }
  )
  await tell(engine, agent, Promise.resolve(true), `Done: ${why}. Carry on.`)
}

/**
 * The Person's answer to the Question that asks whether a Task may use
 * the site of a machine's tab (ADR 0132, slice 3): it goes to the Task
 * of `project` as any answer does, so its docked tab closes itself and its
 * machine tells the Agent.
 */
export const answerSite = (
  engine: Engine,
  project: ProjectId,
  question: Question,
  answer: SiteAnswer
) =>
  engine.command(
    "agents.answer",
    { item: question.ask, choice: answer },
    project
  )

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

/**
 * Says `text` in the Thread of `agent`, as the Person's message, once
 * main took the answer the Thread waited for: it starts its next turn. A
 * second press finds no wait, and says nothing. A send that fails is left
 * unhandled, which keeps it as a Problem (ADR 0039).
 */
async function tell(
  engine: Engine,
  agent: string,
  answered: Promise<boolean> | undefined,
  text: string
): Promise<void> {
  if (!(await answered)) return
  const thread = threadOf(agent)
  if (!thread) return
  await engine.command(
    "agents.send",
    {
      thread: thread.listed.id,
      text,
      images: [],
      settings: null,
      steer: false,
    },
    thread.project
  )
}

/** The title of the Thread of `agent`, as listed, drawn again as the
 * lists change. */
export function useTitleOf(agent: string): string {
  return useSyncExternalStore(
    watchLists,
    () => threadOf(agent)?.listed.title ?? "An Agent"
  )
}

/** The turn the Thread of `agent` runs now, by when it began, drawn
 * again as the lists change; none while it runs none, or for no Agent. */
export function useTurnOf(agent: string | undefined): number | undefined {
  return useSyncExternalStore(watchLists, () =>
    agent === undefined ? undefined : threadOf(agent)?.listed.began
  )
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
