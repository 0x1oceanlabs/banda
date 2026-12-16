/**
 * Which sections of the Task's details the Person folded, by the id of
 * what fills each, the same for every Task on this device (#2742, row 45).
 * A section no one folded is open.
 */
import { useSyncExternalStore } from "react"

const KEPT = "banda.agents.details-folded"

let folded: ReadonlySet<string> | undefined
const hearing = new Set<() => void>()

const now = () => (folded ??= read())

function read(): ReadonlySet<string> {
  try {
    const kept = JSON.parse(localStorage.getItem(KEPT) ?? "[]")
    return new Set(Array.isArray(kept) ? kept.map(String) : [])
  } catch {
    return new Set()
  }
}

/** Opens or folds the section `id`, in every card of this window. */
export function turnSection(id: string, open: boolean) {
  const next = new Set(now())
  if (open) next.delete(id)
  else next.add(id)
  folded = next
  try {
    localStorage.setItem(KEPT, JSON.stringify([...next]))
  } catch {
    // No storage: it stays so in this window.
  }
  for (const hear of hearing) hear()
}

/** The sections folded now, kept current. */
export function useFolded(): ReadonlySet<string> {
  return useSyncExternalStore((hear) => {
    hearing.add(hear)
    return () => hearing.delete(hear)
  }, now)
}
