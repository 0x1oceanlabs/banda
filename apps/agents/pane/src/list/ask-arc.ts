/**
 * The Person's words sent to an Arc from the Banda menu (ADR 0233,
 * decision 2).
 */
import { newId } from "@banda/contract"
import type { ThreadId } from "@banda/contract/agents"
import { toast } from "@banda/ui/components/sonner"
import type { Started } from "@banda/ui/hooks/use-item"
import { problem } from "@banda/ui/lib/words"
import type { WindowApi } from "@banda/ui/module"
import { draftIn } from "../thread/ask-about"
import { wroteTo } from "../thread/wrote-to"
import { showTask } from "./answering"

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
