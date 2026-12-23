/**
 * The Threads as the window lists them (ADR 0029, decision 4): the title
 * a driven tab shows, the way to its Thread and the turn it runs, the
 * Threads of a Project the Person may lend a tab to (ADR 0083, decision
 * 4), and what a Thread is told or answered. Any client has these lists;
 * what they mean to the Person's pages is `page-threads.ts`'s.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { Question } from "@banda/contract/browser"
import type { WindowApi } from "@banda/ui/module"
import { type Listed, listedOf } from "@banda/ui/pane"
import { useMemo, useSyncExternalStore } from "react"
import type { SiteAnswer } from "./desktop"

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

/** Follows the lists and the Tiling of `window`, the module's, until the
 * return is called. */
export function followLists(window: WindowApi): () => void {
  shell = window
  const heard = () => {
    for (const listener of listening) listener()
  }
  const stops = [window.items.subscribe(heard), window.tiled.subscribe(heard)]
  heard()
  return () => {
    for (const stop of stops) stop()
    if (shell !== window) return
    shell = null
    heard()
  }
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
 * The Person is done with what an Agent handed them on a machine's tab,
 * `tab` of `project` (ADR 0132, decision 5): its machine, which keeps the
 * handoff, says which Agent handed the tab over and why as it ends it,
 * and that Agent's Thread hears so here.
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
  await tellThread(engine, agent, doneWith(why))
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

/** What a Thread hears once the Person is done with what it handed them,
 * `why`. */
export const doneWith = (why: string) => `Done: ${why}. Carry on.`

/**
 * Says `text` in the Thread of `agent`, as the Person's message: it
 * starts its next turn. A send that fails is left unhandled, which keeps
 * it as a Problem (ADR 0039).
 */
export async function tellThread(
  engine: Engine,
  agent: string,
  text: string
): Promise<void> {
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
