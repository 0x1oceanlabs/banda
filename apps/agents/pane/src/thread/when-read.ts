import type { Engine, ProjectId } from "@banda/contract"
import type { Defaults } from "@banda/contract/agents"
import { useAccountList } from "@banda/ui/hooks/use-harnesses"
import { useOnceReady } from "@banda/ui/hooks/use-once-ready"
import type { Drafted } from "./drafted"

/** Whether what was chosen can go with a message: it is its Harness's, which
 * the accounts say, whose `list` is read. Once it went, a model goes to the account that
 * offers it, by `every` one's defaults, and then where it `starts` is asked
 * again. With none to start on it goes at once, to be refused. */
export function isRead(
  picks: Drafted | undefined,
  list: "loading" | "ready" | "refused",
  every: Record<string, Defaults> | undefined,
  { starts, waiting }: { starts?: unknown; waiting: boolean }
): boolean {
  if (!picks || list === "refused" || (!starts && !waiting)) return true
  return list === "ready" && (!picks.went || (!!every && !waiting))
}

/** A new Task's `send` once the accounts it may start on are read, as it is
 * then; nothing where it can go at once, as where its machine is `out`. */
export function useWhenRead<T>(
  engine: Engine,
  picks: Drafted | undefined,
  {
    out,
    readIn,
    every,
    first,
  }: {
    out: boolean
    /** Where the defaults are read; null for nowhere. */
    readIn: ProjectId | null | undefined
    every: Record<string, Defaults> | undefined
    first: { starts?: unknown; waiting: boolean }
  },
  send: T
): (() => Promise<T>) | undefined {
  const { state } = useAccountList(engine)
  const all = readIn === null ? {} : every
  const ready = out || isRead(picks, state, all, first)
  const once = useOnceReady(ready, send)
  return ready ? undefined : once
}
