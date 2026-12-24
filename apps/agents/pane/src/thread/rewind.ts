/**
 * A Thread taken back to before one of its messages, as "Edit from here"
 * does: the files of its Copy first where the Person asks for them, then
 * the Thread itself, and what is said and done where an answer was lost on
 * the way (#3868).
 */
import { type RefObject, useEffect, useRef, useState } from "react"
import { notDone, type Engine, type ProjectId } from "@banda/contract"
import type { ThreadId, TurnId } from "@banda/contract/agents"
import { toast } from "@banda/ui/components/sonner"
import type { ComposerHandle } from "../composer/Composer"
import { putBack } from "../composer/drafts"
import type { ThreadActs } from "./context"
import type { ThreadState } from "./state"
import { firstHeld } from "./turns"

type Edit = ThreadActs["rewind"]

/** Edit needs a composer. If another Person closes the Task or the Pane
 * goes while the host rewinds it, keep the message in its own draft,
 * just as when the command's answer is lost (#3425, #3868). */
export async function editWith(
  thread: ThreadId | null,
  composer: RefObject<Pick<ComposerHandle, "putBack"> | null>,
  rewind: (...args: Parameters<Edit>) => Promise<boolean | undefined>,
  ...[turn, message, files]: Parameters<Edit>
): Promise<void> {
  const { body } = message
  if (thread === null || !composer.current || body.kind !== "message") return
  if (!(await rewind(turn, message, files))) return
  if (composer.current) composer.current.putBack(body.text, body.images)
  else putBack(thread, body.text, body.images)
}

/** Said when a Copy's files went back and its Thread then did not. */
const FILES_ONLY =
  "The files went back, but the Task did not. Edit from here again."

/** Said where the answer was lost on the way, of the files' step and of
 * the Task's after it: which of the two went back, as far as is known
 * (#3868). */
const FILES_PERHAPS =
  "The files may have gone back, but the Task did not. Edit from here again."
const TASK_PERHAPS =
  "The files went back; the Task may have too. Look before you edit again."

/** How long the two stay, in ms: nothing else on the Pane says them. */
const LASTS = { duration: 20_000 }

/** Takes a Thread back to before `turn`'s message: true once it went.
 * With `copy`, the Copy it works in, that Copy's files go back first, and
 * a step of the two cut off on its way is said here, and is false. Else it
 * fails where the Thread did not go, or may have. `mayHaveGone` is called
 * where the Thread may have. */
export async function rewindTo(
  engine: Engine,
  project: ProjectId,
  turn: TurnId,
  mayHaveGone: () => void,
  copy?: { thread: ThreadId; worksIn: string }
): Promise<boolean> {
  if (copy) {
    const { thread, worksIn } = copy
    // Asked first whether the Thread may go back: one that may not leaves
    // its files as they are. Each goes once, so nothing of it lands later,
    // by itself (ADR 0106, law 4).
    const once = { project, once: true }
    await engine.call("agents.may_rewind", { turn }, once)
    try {
      await engine.in(worksIn).call("git.rewind", { thread, turn }, once)
    } catch (error) {
      if (notDone(error)?.outcome !== "may_have_run") throw error
      toast.warning(FILES_PERHAPS, LASTS)
      return false
    }
  }
  try {
    await engine.command("agents.rewind", { turn }, project)
    return true
  } catch (error) {
    const outcome = notDone(error)?.outcome
    if (outcome === "may_have_run") mayHaveGone()
    if (copy && outcome === "refused") toast.warning(FILES_ONLY)
    if (!copy || outcome !== "may_have_run") throw error
    toast.warning(TASK_PERHAPS, LASTS)
    return false
  }
}

/** A rewind of `thread` to before `turn`'s message whose answer was lost,
 * as `last` was the Thread's last turn; `back` is for one that went. */
export type Unsure = {
  thread: ThreadId
  turn: TurnId
  last: TurnId | undefined
  back: () => void
}

/** The Thread's last turn. */
export const lastOf = (state: Pick<ThreadState, "turns"> | undefined) =>
  state?.turns.at(-1)?.id

/** What became of `unsure`, as the Pane shows `state` of `thread`: it went
 * once its turn left; it did not where a turn came after it all the same.
 * Not known till then, nor while the Thread is not read. One read in pages
 * holds every turn since its first message, and none before it (#5307).
 * Each is its message's first, and those run as they were made: only one
 * tried again goes ahead of them (#5462). */
export function becameOf(
  { thread: of, turn, last }: Omit<Unsure, "back">,
  thread: ThreadId | null,
  state: Pick<ThreadState, "turns" | "items" | "earlier"> | undefined
): "went" | "stayed" | undefined {
  if (of !== thread || state === undefined) return undefined
  if (!state.turns.some(({ id }) => id === turn)) {
    const from = firstHeld(state)
    const left = state.earlier === undefined || (from && from.id < turn)
    // Else it is before them, on a page not read, or gone from there.
    return left ? "went" : undefined
  }
  return lastOf(state) === last ? undefined : "stayed"
}

/** The latest rewind whose answer was lost, and how to set it: its `back`
 * is called once, when it went (`becameOf`). */
export function useUnsure(
  thread: ThreadId | null,
  state: ThreadState | undefined
) {
  const held = useState<Unsure>()
  const [unsure] = held
  const settled = useRef<Unsure>(undefined)
  useEffect(() => {
    if (!unsure || settled.current === unsure) return
    const became = becameOf(unsure, thread, state)
    if (!became) return
    settled.current = unsure
    if (became === "went") unsure.back()
  }, [unsure, thread, state])
  return held
}
