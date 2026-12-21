/**
 * The title of the Task a notice is of, after its line (#4613): an Arc's
 * wake carries the Task's IDs alone, none of its words (ADR 0185, decision
 * 7), and the window reads its title as its Person does, by `tasks` across
 * their Projects. Muted, it gives way to the line: the title is cut, never
 * the line's words. It opens the Task as a Task's link does; one the read
 * does not find, as one gone or on a machine not reached, shows nothing.
 * A line stays shown while its Task goes: clicked, it reads it again, and
 * one gone since opens nothing and leaves the line alone.
 */
import { useCallback, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { TaskCard, ThreadList } from "@banda/contract/agents"
import { useRead } from "@banda/ui/hooks/use-read"
import { useThreadAround } from "../../thread/context"
import { openElsewhere } from "./Messages"

export function NoticeTask({ thread }: { thread: string }) {
  const { engine, project, acts } = useThreadAround()
  const read = useCallback(
    () => cardRead(engine, project, thread),
    [engine, project, thread]
  )
  const found = useRead(read)
  const [gone, setGone] = useState(false)
  const card = found.state === "ready" ? found.value : undefined
  if (!card || gone) return null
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
      onClick={() =>
        void read().then(
          (now) => (now ? opens?.() : setGone(true)),
          () => opens?.()
        )
      }
      title={card.title}
      className="min-w-16 flex-1 truncate text-left text-muted-foreground/70 enabled:hover:text-foreground"
    >
      · {card.title}
    </button>
  )
}

/** The reads of Tasks' cards under way, by engine: lines of the same Task
 * share one, as each goes to every Project of the Person on each of their
 * machines; a line shown again after reads anew. */
const reads = new WeakMap<Engine, Map<string, Promise<TaskCard | undefined>>>()

/** The card of `thread`, read from `project` across the Person's Projects:
 * the read of it under way, if there is one. */
function cardRead(
  engine: Engine,
  project: ProjectId,
  thread: string
): Promise<TaskCard | undefined> {
  const held = reads.get(engine) ?? new Map()
  reads.set(engine, held)
  const key = `${project} ${thread}`
  const under = held.get(key)
  if (under) return under
  const card = engine
    .call(
      "agents.tasks",
      { scope: "person", task: thread, short: true },
      { project }
    )
    .then((list) => cardOf(list, thread))
    .finally(() => held.delete(key))
  held.set(key, card)
  return card
}

/** The card of `thread` where the read found it: in its own Project's list,
 * or another's, wherever it went since (a Task's ID is its own). */
export function cardOf(list: ThreadList, thread: string): TaskCard | undefined {
  return [...(list.cards ?? []), ...(list.elsewhere ?? [])].find(
    (card) => card.task === thread
  )
}
