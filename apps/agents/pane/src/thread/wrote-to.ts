/**
 * Whom the Person wrote to on this device, kept as a message goes from a
 * Task's message box or the Banda menu: which Arc the menu asks first.
 */
import { type Engine, newId, type ProjectId } from "@banda/contract"
import type { ThreadId } from "@banda/contract/agents"
import type { Started } from "@banda/ui/hooks/use-item"
import { kept } from "@banda/ui/lib/kept"

/** The Tasks written to, the latest last. */
export const wroteTo = kept(
  "banda.agents.wrote-to",
  (value): value is true => value === true
)

/** `arcs`, the one last written to first. */
export function lastFirst(
  arcs: readonly Started[],
  wrote: Readonly<Record<string, true>>
): readonly Started[] {
  const last = Object.keys(wrote)
    .map((id) => arcs.find(({ listed }) => listed.id === id))
    .findLast((arc) => arc !== undefined)
  return last ? [last, ...arcs.filter((arc) => arc !== last)] : arcs
}

/** Sends `text`, written in the Banda menu, to Task `thread`, once. */
export async function writeTo(
  engine: Engine,
  project: ProjectId,
  thread: ThreadId,
  text: string,
  from: { machine: string; here: boolean } | null
): Promise<void> {
  await engine.commandAt(
    "agents.send",
    { thread, text, from },
    project,
    newId(),
    { once: true }
  )
  wroteTo.put(thread, true)
}
