/** What holds a Thread's Send, and in which words. */
import { heldWords, type useMachineOf } from "@banda/core/react"
import type { Status } from "@banda/contract"
import { seenNamed } from "@banda/ui/hooks/use-status"
import { ARC_HELD } from "./new-arc"

/**
 * `held`: why its machine takes nothing now, this one too while its own
 * engine is out of reach (ADR 0124); or a new Arc, till it has a Project
 * to hear (`noProject`). `holds`: what Send says it is off for, which it
 * is not where the message waits for the machine (`waits`, ADR 0105).
 */
export function holdsOf(
  at: ReturnType<typeof useMachineOf>,
  status: Status["state"],
  now: { noProject: boolean; closed: boolean; waits: boolean }
): { held?: string; holds?: string } {
  const held =
    (at && heldWords(at.key, at.shown, status, seenNamed)) ??
    (now.noProject ? ARC_HELD : undefined)
  if (now.closed) return { held, holds: "Reopen this Task to write in it." }
  return { held, holds: now.waits ? undefined : held }
}
