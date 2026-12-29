/**
 * The title of the Task a notice is of, after its line (#4613): an Arc's
 * wake carries the Task's IDs alone, none of its words (ADR 0185, decision
 * 7), and the window reads its title as its Person does, by `tasks` across
 * their Projects. That read stays on its machine: a Task it does not find
 * has the title another machine lists it by in this window
 * (`useTitleElsewhere`, #4729), and opens nothing, as that title says no
 * Project to open it in. One no other machine lists either, as one gone or
 * archived, shows nothing. Muted, it goes on in the
 * line's own text, so the two wrap as one. It opens the Task as a
 * Task's link does. A line stays shown while its Task goes: clicked, it
 * reads it again, and one gone since opens nothing and leaves the line
 * alone. A Task renamed since names the line anew (#4750); one moved
 * between machines since, as the line is mounted next. A Pane in a window
 * of its own is given no lists, so there another machine's Task has none.
 */
import { useCallback, useMemo, useState } from "react"
import type { Engine, Params, ProjectId } from "@banda/contract"
import type { FromTask, TaskCard, ThreadList } from "@banda/contract/agents"
import { useTitleElsewhere } from "@banda/ui/hooks/use-item"
import { READ_AGAIN, type Source, useLive } from "@banda/ui/hooks/use-live"
import { useRead } from "@banda/ui/hooks/use-read"
import { useThreadAround } from "../../thread/context"
import { useOpenFrom } from "./Messages"

export function NoticeTask({ thread }: { thread: string }) {
  const { engine, project, host, acts } = useThreadAround()
  const read = useCallback(
    () => cardRead(engine, project, thread),
    [engine, project, thread]
  )
  const found = useRead(read)
  const [gone, setGone] = useState(false)
  const card = found.state === "ready" ? found.value : undefined
  const home = card && !card.machine ? card.project : undefined
  const source = useMemo(
    () => (home === undefined ? null : titleSource(engine, home, thread)),
    [engine, home, thread]
  )
  const named = useLive(engine, home ?? project, source)
  const listed = useTitleElsewhere(
    found.state === "ready" && !card ? thread : null,
    host
  )
  const opens = useOpenFrom(card && fromCard(card))
  if (!card) return listed ? <Title title={listed} /> : null
  if (gone) return null
  const title = (named.state === "ready" && named.view.title) || card.title
  return (
    <Title
      title={title}
      onOpen={
        opens &&
        (() =>
          void read()
            .catch(() => card)
            .then((now) => {
              // Where it is now, should it have moved. None of another
              // machine may be only out of this engine's reach: its Pane
              // says so.
              const at = now ?? (card.machine ? card : undefined)
              if (at) acts.openFrom(fromCard(at))
              else setGone(true)
            }))
      }
    />
  )
}

/** The Task `card` is of, as what opens it takes it. */
const fromCard = (card: TaskCard): FromTask => ({
  project: card.project,
  thread: card.task,
  project_name: card.project_name,
  title: card.title,
  machine: card.machine,
})

/** The title after the line: a click opens its Task, where `onOpen` does. */
function Title({ title, onOpen }: { title: string; onOpen?: () => void }) {
  return (
    <span className="text-muted-foreground/70">
      {" · "}
      {onOpen ? (
        // No button: one is a box of its own, and its words would not go
        // on in the line's.
        <a
          role="button"
          tabIndex={0}
          onClick={onOpen}
          onKeyDown={(event) => {
            if (event.key !== "Enter" && event.key !== " ") return
            event.preventDefault()
            onOpen()
          }}
          className="cursor-pointer rounded-small outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50"
        >
          {title}
        </a>
      ) : (
        title
      )}
    </span>
  )
}

type Named = { at: number; title?: string }

/** The title of `thread`, a Task of `project` on this machine, followed as
 * it is renamed there: the last it had once it left. */
export function titleSource(
  engine: Engine,
  project: ProjectId,
  thread: string
): Source<Named> {
  let title: string | undefined
  return {
    read: async () => {
      const list = await oneRead(engine, project, { task: thread })
      title = list.tasks.find((task) => task.id === thread)?.title ?? title
      return { at: list.at, title }
    },
    filter: { module: "agents", subject: thread, kinds: ["thread.renamed"] },
    apply: () => READ_AGAIN,
  }
}

/** The reads of Tasks under way, by engine: lines of the same Task share
 * one, as an Arc's chat has many, and a card's goes to every Project of the
 * Person on that machine; a line shown again after reads anew. */
const reads = new WeakMap<Engine, Map<string, Promise<ThreadList>>>()

/** The Tasks `asked` of `project`: the same read under way, if there is
 * one. */
function oneRead(
  engine: Engine,
  project: ProjectId,
  asked: Params<"agents.tasks">
): Promise<ThreadList> {
  const held = reads.get(engine) ?? new Map<string, Promise<ThreadList>>()
  reads.set(engine, held)
  const key = JSON.stringify([project, asked])
  const under = held.get(key)
  if (under) return under
  const list = engine
    .call("agents.tasks", asked, { project })
    .finally(() => held.delete(key))
  held.set(key, list)
  return list
}

/** The card of `thread`, read from `project` across the Person's
 * Projects. */
const cardRead = (engine: Engine, project: ProjectId, thread: string) =>
  oneRead(engine, project, { scope: "person", task: thread, short: true }).then(
    (list) => cardOf(list, thread)
  )

/** The card of `thread` where the read found it: in its own Project's list,
 * or another's, wherever it went since (a Task's ID is its own). */
export function cardOf(list: ThreadList, thread: string): TaskCard | undefined {
  return [...(list.cards ?? []), ...(list.elsewhere ?? [])].find(
    (card) => card.task === thread
  )
}
