/**
 * The title of the Task a notice is of, after its line (#4613): an Arc's
 * wake carries the Task's IDs alone, none of its words (ADR 0185, decision
 * 7), and the window reads its title as its Person does, by `tasks` across
 * their Projects. Muted, it gives way to the line: the title is cut, never
 * the line's words. It opens the Task as a Task's link does; one the read
 * does not find, as one gone or on a machine not reached, shows nothing.
 */
import { useCallback } from "react"
import type { Place, TaskCard, ThreadList } from "@banda/contract/agents"
import { useRead } from "@banda/ui/hooks/use-read"
import { useThreadAround } from "../../thread/context"
import { openElsewhere } from "./Messages"

export function NoticeTask({ of }: { of: Place }) {
  const { engine, project, acts } = useThreadAround()
  const read = useCallback(
    () =>
      engine
        .call(
          "agents.tasks",
          { scope: "person", task: of.thread, short: true },
          { project }
        )
        .then((list) => cardOf(list, of)),
    [engine, project, of]
  )
  const found = useRead(read)
  const card = found.state === "ready" ? found.value : undefined
  if (!card) return null
  const opens = openElsewhere(acts.openFrom, {
    project: card.project,
    thread: card.task,
    project_name: card.project_name,
    title: card.title,
    machine: card.machine,
  })
  return (
    <button
      type="button"
      disabled={!opens}
      onClick={opens}
      title={card.title}
      className="min-w-16 flex-1 truncate text-left text-muted-foreground/70 enabled:hover:text-foreground"
    >
      · {card.title}
    </button>
  )
}

/** The card of the Task `of` names, where the read found it: in its own
 * Project's list, or another's. */
export function cardOf(list: ThreadList, of: Place): TaskCard | undefined {
  return [...(list.cards ?? []), ...(list.elsewhere ?? [])].find(
    (card) => card.task === of.thread && card.project === of.project
  )
}
