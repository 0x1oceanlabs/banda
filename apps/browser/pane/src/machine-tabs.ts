/**
 * The machine's tabs of a Project, as `browser.tabs` of its machine lists
 * them (ADR 0132, decision 1): which of the tabs a Task's rows name still
 * live there, and how many there are. Read when something asks, and
 * again when a tab opened or a watch ended: nothing says a tab closed.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { SeenTab } from "@banda/contract/browser"
import { useEffect, useSyncExternalStore } from "react"

type Kept = {
  tabs: readonly SeenTab[]
  listening: Set<() => void>
  reading: Promise<readonly SeenTab[]> | null
}

const NONE: readonly SeenTab[] = []
const kept = new Map<ProjectId, Kept>()

function of(project: ProjectId): Kept {
  let one = kept.get(project)
  if (!one) {
    one = { tabs: NONE, listening: new Set(), reading: null }
    kept.set(project, one)
  }
  return one
}

/** Reads the machine's tabs of `project` again, one read at a time; a
 * machine that refuses, as one from before it had any, has none. */
export function readMachineTabs(
  engine: Engine,
  project: ProjectId
): Promise<readonly SeenTab[]> {
  const one = of(project)
  one.reading ??= engine
    .call("browser.tabs", {}, { project })
    .then(
      (tabs) => tabs.filter((tab) => tab.place === "machine"),
      () => NONE
    )
    .then((tabs) => {
      one.reading = null
      if (JSON.stringify(tabs) !== JSON.stringify(one.tabs)) {
        one.tabs = tabs
        for (const heard of [...one.listening]) heard()
      }
      return one.tabs
    })
  return one.reading
}

/** The machine's tabs of `project`, read as this is first drawn and
 * drawn again as they change. */
export function useMachineTabs(
  engine: Engine,
  project: ProjectId
): readonly SeenTab[] {
  useEffect(() => {
    void readMachineTabs(engine, project)
  }, [engine, project])
  return useSyncExternalStore(
    (heard) => {
      const { listening } = of(project)
      listening.add(heard)
      return () => listening.delete(heard)
    },
    () => of(project).tabs
  )
}
