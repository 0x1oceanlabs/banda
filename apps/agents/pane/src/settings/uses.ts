/**
 * How much the machine's Projects' Threads use each account, which the
 * agents App counts and hands the accounts' cards in Settings (P5-4,
 * #4702). The sums are plain data, so plain tests cover them.
 */
import { useCallback } from "react"
import type { Engine } from "@banda/contract"
import type { AccountUse } from "@banda/contract/agents"
import { useInFront } from "@banda/ui/hooks/use-in-front"
import { useRead } from "@banda/ui/hooks/use-read"
import { openProjects } from "@banda/ui/lib/projects"
import type { AccountUsed } from "@banda/ui/slots"

/** An account no Thread used. */
const UNUSED: AccountUsed = { threads: 0, turns: 0 }

/** Monday 00:00 of the week `now` is in, on this computer's clock: from
 * when "this week" counts. */
export function weekStart(now: number): number {
  const day = new Date(now)
  day.setHours(0, 0, 0, 0)
  const sinceMonday = (day.getDay() + 6) % 7
  day.setDate(day.getDate() - sinceMonday)
  return day.getTime()
}

/** Each account's use summed over the Projects' answers. */
export function usesOf(
  projects: readonly (readonly AccountUse[])[]
): Map<string, AccountUsed> {
  const uses = new Map<string, AccountUsed>()
  for (const { harness, threads, last, turns } of projects.flat()) {
    const was = uses.get(harness) ?? UNUSED
    const latest =
      last === undefined || (was.last ?? 0) > last ? was.last : last
    uses.set(harness, {
      threads: was.threads + threads,
      turns: was.turns + turns,
      ...(latest !== undefined && { last: latest }),
    })
  }
  return uses
}

/** How the machine's Projects use each account, read as the section
 * opens and as the window comes to the front; a Project that does not
 * answer counts none. */
export function useUses(engine: Engine): Map<string, AccountUsed> | undefined {
  const front = useInFront()
  const read = useRead(
    useCallback(
      async () => {
        const since = weekStart(Date.now())
        const projects = openProjects(await engine.call("projects.list", {}))
        const asked = projects.map(({ id: project }) =>
          engine
            .call("agents.accounts", { since }, { project })
            .catch((): AccountUse[] => [])
        )
        return usesOf(await Promise.all(asked))
      },
      // eslint-disable-next-line react-hooks/exhaustive-deps -- asked again on purpose
      [engine, front]
    )
  )
  return read.state === "ready" ? read.value : undefined
}
