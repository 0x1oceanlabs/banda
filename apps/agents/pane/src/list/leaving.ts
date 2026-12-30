/**
 * An Arc that goes, and its work (ADR 0227, decisions 2 and 8): archived or
 * turned back into a Task, it asks first where anything is lost
 * ({@link leaving}, `LeavingArc.tsx`), and what it leads and hears of is
 * handed on before it goes ({@link handWork}), so nothing goes unled as one
 * of them is refused.
 */
import {
  lacks,
  type MethodOf,
  newId,
  type Params,
  Refused,
} from "@banda/contract"
import type { ThreadId } from "@banda/contract/agents"
import { toast } from "@banda/ui/components/sonner"
import {
  type Found,
  type Leaves,
  loses,
  workOf,
} from "@banda/ui/lib/arc-leaving"
import { problem } from "@banda/ui/lib/words"
import type { WindowApi } from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { ownArc } from "@banda/ui/status"
import { EVERY } from "./rows"

/** The Top layer part that asks. */
export const LEAVING = "agents.leaving"

/** How an Arc goes. */
export type How = "archive" | "close" | "back"

/** {@link workOf} of the window's lists as they are. */
export const workNow = (window: WindowApi, arc: Found) =>
  workOf(window.items.get(), window.machines(), arc)

/** Has the Arc go by `go`, once its Person said what becomes of its work,
 * where anything is lost; whether it went. */
export function leaving(
  window: WindowApi,
  arc: Found,
  how: How,
  go: () => Promise<boolean>
): Promise<boolean> {
  const { project, listed } = arc
  if (!ownArc(listed) || !loses(workNow(window, arc).leaves)) return go()
  return new Promise((went) =>
    window.top(LEAVING, { project, item: listed.id, how }, (yes) =>
      went(yes ? go() : false)
    )
  )
}

/** Hands `leaves` of `arc` on to `to`: first that it is told of those it
 * leads, as nothing went yet where that is refused; then each Task, on its own
 * machine; then that it is told of every Task, given only where each went
 * (#5808); and last takes the news off `arc`, so brought back it has none of
 * what went. Why it was refused; none where all went, which a toast says. */
export async function handWork(
  window: WindowApi,
  arc: Found,
  { leads, hears }: Leaves,
  to: Found
): Promise<string | undefined> {
  const task = to.listed.id as ThreadId
  const { every, hears: named } = to.listed.arc ?? {}
  const hear = async (tasks: Params<"agents.hear">["tasks"]) => {
    try {
      await send(window, to, "agents.hear", { task, tasks })
      return undefined
    } catch (error) {
      return whyOf(window, to, "agents.hear", error)
    }
  }
  try {
    // One machine away, the rest would go, or it would stay with none.
    for (const { project, listed } of [arc, to, ...leads])
      window.sessionOf(project, listed.pane)
  } catch (error) {
    return problem(error, "handing on")
  }
  if (leads.length > 0 && !(every && named === undefined)) {
    const refused = await hear("started")
    if (refused !== undefined) return refused
  }
  const ends = await Promise.allSettled(
    leads.map((lead) =>
      send(window, lead, "agents.hand_on", {
        task: lead.listed.id as ThreadId,
        to: task,
      })
    )
  )
  const [first, ...more] = ends.flatMap((end, i) =>
    end.status === "rejected"
      ? [whyOf(window, leads[i], "agents.hand_on", end.reason)]
      : []
  )
  if (first !== undefined)
    return more.length === 0
      ? first
      : `${first} ${more.length} more ${more.length === 1 ? "was" : "were"} not handed on.`
  if (hears !== undefined && !every) {
    const refused = await hear("person")
    if (refused !== undefined) return refused
  }
  if (hears !== undefined)
    await send(window, arc, "agents.stop_waiting", {
      thread: arc.listed.id as ThreadId,
      ...EVERY,
    }).catch((error: unknown) =>
      console.warn("an Arc that goes is still told of every Task", error)
    )
  toast(`Its work went to ${to.listed.title}`)
  return undefined
}

/** Asks the engine of `at` once: nothing said to have failed lands later. */
async function send<M extends MethodOf<"command">>(
  window: WindowApi,
  { project, listed }: Found,
  method: M,
  params: Params<M>
): Promise<void> {
  const engine = window.sessionOf(project, listed.pane)
  await engine.commandAt(method, params, project, newId(), { once: true })
}

/** Why the Task was not handed on, or the Arc not told, by its title. */
function whyOf(
  window: WindowApi,
  { listed }: Found,
  method: string,
  error: unknown
): string {
  if (error instanceof Refused && lacks(error.refusal, method))
    return olderBanda(window, listed, "hand an Arc's work on")
  return `“${listed.title}”: ${problem(error, "handing on")}`
}

/** That the machine of `listed` runs a Banda too old to do `what`. */
export function olderBanda(
  window: WindowApi,
  { host }: Listed,
  what: string
): string {
  const on = window.machines().find((one) => one.host === host)?.named
  return `${on?.name ?? host ?? "This machine"} runs an older Banda: update it to ${what}.`
}
