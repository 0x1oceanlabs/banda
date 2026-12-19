/**
 * The last notices, which the bell shows again (ADR 0048, decision 3;
 * ADR 0056, decision 2): plain data, so they are kept across a restart,
 * in the window's own storage. A thing's newer notice takes its older's
 * place, but that of a Question which still waits.
 */
import { Store } from "@banda/core"
import { type Told, toldOf } from "./told"

/** How many of the last notices the bell shows. */
export const LAST = 5

/** Where the window keeps them. */
const KEPT = "banda.notifications.recent"

/** `kept` with `told` the newest, `LAST` at most, the oldest first: its
 * older one is gone, and each that `over` says is. Pure, so plain tests
 * cover it. */
export function withNewest(
  kept: readonly Told[],
  told: Told,
  over: (key: string) => boolean = () => false
): Told[] {
  const stays = kept.filter(({ key }) => key !== told.key && !over(key))
  return [...stays, told].slice(-LAST)
}

function read(): Told[] {
  try {
    const said: unknown = JSON.parse(localStorage.getItem(KEPT) ?? "[]")
    if (!Array.isArray(said)) return []
    return said.flatMap((one) => {
      const told = toldOf(one)
      return told ? [told] : []
    })
  } catch {
    return []
  }
}

/** The last notices, the oldest first: the bell's card follows them while
 * it is open. */
export const recent = new Store<readonly Told[]>(read())

/** Keeps `told` as the newest, and those no more that `over` says. */
export function keep(told: Told, over?: (key: string) => boolean): void {
  recent.set(withNewest(recent.get(), told, over))
  try {
    localStorage.setItem(KEPT, JSON.stringify(recent.get()))
  } catch {
    // A window that keeps nothing shows what it told since it started.
  }
}
