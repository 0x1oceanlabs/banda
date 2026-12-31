/**
 * The Person's words sent to an Arc from the Banda menu (ADR 0233,
 * decision 2), and which Arc that is: the one they last wrote to on this
 * device, else the first in their order.
 */
import { newId } from "@banda/contract"
import type { ThreadId } from "@banda/contract/agents"
import { toast } from "@banda/ui/components/sonner"
import type { Started } from "@banda/ui/hooks/use-item"
import { kept } from "@banda/ui/lib/kept"
import { problem } from "@banda/ui/lib/words"
import type { WindowApi } from "@banda/ui/module"
import { draftIn } from "../thread/ask-about"
import { showTask } from "./answering"

/** The Tasks the Person wrote to on this device, the latest last. */
export const wroteTo = kept(
  "banda.agents.wrote-to",
  (value): value is true => value === true
)

/** `arcs`, the one last written to first. */
export function lastFirst(
  arcs: readonly Started[],
  wrote: Readonly<Record<string, true>>
): readonly Started[] {
  const ids = Object.keys(wrote)
  const last = ids.findLast((id) => arcs.some(({ listed }) => listed.id === id))
  const isLast = ({ listed }: Started) => listed.id === last
  return arcs.toSorted((a, b) => Number(isLast(b)) - Number(isLast(a)))
}

/** Sends `words` to `arc`, once; refused, they wait in its message box, which
 * opens. */
export async function askArc(
  window: WindowApi,
  { project, listed }: Started,
  words: string
): Promise<void> {
  const thread = listed.id as ThreadId
  try {
    const machine = window.machines().find(({ host }) => !host)?.named?.name
    const from = machine ? { machine, here: !listed.host } : null
    const params = { thread, text: words, from }
    await window
      .sessionOf(project, listed.pane)
      .commandAt("agents.send", params, project, newId(), { once: true })
    wroteTo.put(thread, true)
    toast(`Sent to ${listed.title}`)
  } catch (error) {
    draftIn(project, thread, words)
    showTask(window, project, thread)
    toast.error(problem(error, "your message"))
  }
}
