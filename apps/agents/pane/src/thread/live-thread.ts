/** A Thread as a Pane follows it: loaded once, then each of its events. */
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import {
  type Engine,
  type Event,
  lacks,
  type ProjectId,
  Refused,
} from "@banda/contract"
import {
  decodeFact,
  type Fact,
  type Item,
  type ItemId,
  knownItem,
  type SubagentId,
  type ThreadId,
  type ThreadView,
  type WhySupervised,
} from "@banda/contract/agents"
import { READ_AGAIN, useLive } from "@banda/ui/hooks/use-live"
import { useFound } from "@banda/ui/hooks/use-projects"
import { changedBy, ends, namedBy, startedBy, subOf } from "./facts"
import { apply, fromView, type ThreadState, withPage, withWhole } from "./state"
import { firstHeld } from "./turns"

/** Why Banda kept a Thread Supervised, and when, in ms since the epoch. */
export type Supervised = WhySupervised & { at: number }

/**
 * A Thread as its Pane follows it: the engine's view of it, which the
 * Pane's projection keeps equal (ADR 0014, decision 3), and what the Pane
 * heard as it followed that no view holds.
 */
export type Followed = ThreadState & {
  /** Why Banda last kept it Supervised while this Pane followed it, and
   * when (ADR 0083): the fence no longer keeps its Full access. A view
   * read again forgets it; the Pane keeps what it said of it. */
  supervised?: Supervised
  /** What each sub-agent at work last did, its latest entry, as this
   * Pane heard it: what its row says it does now (ADR 0103, decision 15).
   * A view read again forgets it, until each does its next thing. */
  heard?: ReadonlyMap<SubagentId, Item>
}

/** `apply`, what Banda said as it kept the Thread Supervised, and what
 * each sub-agent last did. Pure, so plain tests cover it. */
export function follow(state: Followed, event: Event): Followed {
  const next: Followed = apply(state, event)
  if (next === state) return next
  const fact = decodeFact(event)
  if (!fact) return next
  const heard = hear(next.heard, fact, event, next)
  const followed = heard === next.heard ? next : { ...next, heard }
  return fact.kind === "thread.configured" && fact.payload.supervised
    ? {
        ...followed,
        supervised: { ...fact.payload.supervised, at: event.at },
      }
    : followed
}

/**
 * What the Pane heard of each sub-agent, after `fact`: the entry a fact of
 * its lane starts is its latest, and a change by ID reaches it; one that
 * ended is forgotten, as are those a rewind took. Its Question is not its
 * work: the Thread keeps it, and its row reads it there. The same map when
 * nothing changed.
 */
function hear(
  heard: ReadonlyMap<SubagentId, Item> | undefined,
  fact: Fact,
  event: Event,
  state: ThreadState
): ReadonlyMap<SubagentId, Item> | undefined {
  const sub = subOf(fact)
  if (sub !== undefined && fact.kind !== "question.asked") {
    const was = heard?.get(sub)
    const latest =
      was !== undefined && was.id === namedBy(fact)
        ? changedBy(was, fact, event)
        : startedBy(fact, event)
    if (latest === undefined || latest === was) return heard
    return new Map(heard).set(sub, latest)
  }
  if (!heard?.size) return heard
  const id = namedBy(fact)
  if (id !== undefined) {
    for (const [lane, item] of heard)
      if (item.id === id) {
        const latest = changedBy(item, fact, event)
        return latest === item ? heard : new Map(heard).set(lane, latest)
      }
    return heard
  }
  const forget = (gone: (lane: SubagentId) => boolean) => {
    const kept = new Map([...heard].filter(([lane]) => !gone(lane)))
    return kept.size === heard.size ? heard : kept
  }
  switch (fact.kind) {
    case "subagent.ended":
      return forget((lane) => lane === fact.payload.subagent)
    case "subagent.changed":
      return fact.payload.state !== undefined && ends(fact.payload.state)
        ? forget((lane) => lane === fact.payload.subagent)
        : heard
    case "thread.rewound": {
      const kept = new Set(state.subagents.map((lane) => lane.id))
      return forget((lane) => !kept.has(lane))
    }
    default:
      return heard
  }
}

/**
 * The Thread `thread` of `project` as its engine has it now. Its entries of
 * a kind this window does not know are left out, and named once in
 * `window.log` (ADR 0103, decision 10): a newer engine wrote them.
 */
export async function readThread(
  engine: Engine,
  project: ProjectId,
  thread: ThreadId,
  held: Held = { first: undefined, pages: 0 }
): Promise<Followed> {
  // As it is asked: the view drawn meanwhile may say another first entry.
  const { first, pages } = held
  let state = fromView(await pageOf(engine, project, thread))
  if (first === undefined || pages === 0) return state
  // Read again, it reads back to the first entry it held, or all in one
  // read when it held all: what its Person scrolled up to stays. At most a
  // page more than it read before, as what came since moved each page on.
  const all = pages === Infinity
  for (let read = 0; read <= pages; read++) {
    const before = state.earlier
    if (before === undefined) break
    if (state.items.some((item) => item.id === first)) break
    const page = await pageOf(engine, project, thread, before, all)
    state = withPage(state, page, before)
    if (read === pages) held.pages = pages + 1
  }
  return state
}

/** What a Thread read in pages holds: its first entry, and how many pages
 * before its latest it read, Infinity once it read all. */
type Held = { first: ItemId | undefined; pages: number }

/** Names once in `window.log` the kinds of `view`'s entries this window
 * does not know, which it leaves out (ADR 0103, decision 10). */
function sayUnknown(view: ThreadView): ThreadView {
  const unknown = new Set(
    view.items.filter((item) => !knownItem(item)).map((item) => item.body.kind)
  )
  if (unknown.size > 0)
    console.warn(
      `agents: left out entries of kinds this window does not know: ${[...unknown].join(", ")}`
    )
  return view
}

/** How many of a Task's entries a page holds (P4-1): its latest first,
 * then each page before them as its Person scrolls up. */
const PAGE = 200

/** What an older engine does not take of a page's ask, as it refused it:
 * `latest`, so it reads a Task whole only; `joins`, and so `joins_turns`,
 * which came after it; or `joins_turns` alone. */
const lacking = new WeakMap<Engine, "latest" | "joins" | "joins_turns">()

/** A page of `thread`'s entries: its latest, or those before `before`;
 * or with `all` the whole Thread. An engine from before pages refuses
 * `latest` as a parameter it does not take, `invalid` (#3267): its Task
 * is read whole, and so from then on; one that has pages and not `joins`
 * or `joins_turns` is asked for them without it (#5307). Remove each once
 * no machine runs an engine from before it. A page before one is asked
 * only of an engine that gave one. */
async function pageOf(
  engine: Engine,
  project: ProjectId,
  thread: ThreadId,
  before?: ItemId,
  all = false
): Promise<ThreadView> {
  const whole = () =>
    engine.call("agents.task", { thread }, { project }).then(sayUnknown)
  const lacked = lacking.get(engine)
  if (all || (before === undefined && lacked === "latest")) return whole()
  const asked = {
    thread,
    latest: PAGE,
    ...(before && { before }),
    ...(lacked !== "joins" && { joins: true }),
    ...(lacked === undefined && { joins_turns: true }),
  }
  try {
    return sayUnknown(await engine.call("agents.task", asked, { project }))
  } catch (error) {
    if (!(error instanceof Refused) || error.refusal.code !== "invalid")
      throw error
    for (const part of ["joins_turns", "joins"] as const)
      if (asked[part] && lacks(error.refusal, part)) {
        lacking.set(engine, part)
        return pageOf(engine, project, thread, before)
      }
    if (before !== undefined) throw error
    lacking.set(engine, "latest")
    return whole()
  }
}

/** Whether `event`, which made `next` of `state`, rewound the Thread to
 * before what it holds, so it is read again: to a turn it does not hold, on
 * a page not read or that a page read since says is gone, or taking the
 * entry the next page is read before. */
export function rewoundPast(
  state: ThreadState,
  next: ThreadState,
  event: Event
): boolean {
  const fact = next === state ? undefined : decodeFact(event)
  if (fact?.kind !== "thread.rewound") return false
  const to = state.turns.find((turn) => turn.id === fact.payload.turn)
  if (!state.items.some((item) => item.id === to?.message)) return true
  if (state.earlier === undefined) return false
  // No message of a turn may be left, though a notice before it is.
  const took = next.items[0]?.id !== state.items[0]?.id
  return took || firstHeld(next) === undefined
}

/** The Thread `thread` of `project`, live; none to follow without one.
 * Its latest entries are read first, and `readEarlier` puts the page
 * before them ahead (P4-1), which every event then reaches as it does the
 * rest. A rewind reads a Thread read in pages again: it may take the entry
 * the next page is read before. */
export function useThread(
  engine: Engine,
  project: ProjectId,
  thread: ThreadId | null
) {
  // What it holds, for a read again (P4-1): each Thread's own.
  const held = useRef<Held & { thread: ThreadId | null }>({
    thread: null,
    first: undefined,
    pages: 0,
  })
  const heldOf = useCallback((of: ThreadId) => {
    if (held.current.thread !== of)
      held.current = { thread: of, first: undefined, pages: 0 }
    return held.current
  }, [])
  const source = useMemo(
    () =>
      thread === null
        ? null
        : {
            read: () => readThread(engine, project, thread, heldOf(thread)),
            filter: { module: "agents", subject: thread },
            apply: (state: Followed, event: Event) => {
              const next = follow(state, event)
              return rewoundPast(state, next, event) ? READ_AGAIN : next
            },
          },
    [engine, project, thread, heldOf]
  )
  // Refused as its Project's folder is gone, it reads again once found.
  const [round, setRound] = useState(0)
  const live = useLive(engine, project, source, round)
  const again = useCallback(() => setRound((count) => count + 1), [])
  useFound(engine, project, live.state === "refused", again)
  const before = live.state === "ready" ? live.view.earlier : undefined
  const change = live.state === "ready" ? live.change : undefined
  const first = live.state === "ready" ? live.view.items[0]?.id : undefined
  useEffect(() => {
    if (thread !== null) heldOf(thread).first = first
  }, [heldOf, thread, first])
  // One page at a time: the top of the Thread shows while it is read.
  const reading = useRef<{
    before: ItemId | undefined
    done: Promise<boolean>
  } | null>(null)
  /** Reads the page before the entries held, or with `all` all of them in
   * one read, as a find does, and says whether it took: one that failed,
   * or came as the Thread was read again, is said false, and the top asks
   * again. */
  const readEarlier = useCallback(
    (all = false): Promise<boolean> => {
      // With all held, a find still reads whole the calls a page cut.
      const none = before === undefined && !all
      if (none || thread === null || !change) return Promise.resolve(true)
      const running = reading.current
      if (running && running.before === before) return running.done
      const done = (async () => {
        try {
          let took = false
          // Read again where a turn it does not hold changed meanwhile.
          for (let tries = 0, late = true; late && tries < 3; tries++) {
            const page = await pageOf(engine, project, thread, before, all)
            late = false
            change((view) => {
              const next = withPage(view, page, before)
              took = next !== view
              late = !took && view.earlier === before
              return next
            })
          }
          if (took) heldOf(thread).pages += all ? Infinity : 1
          return took
        } catch (error) {
          console.warn("agents: the page before could not be read", error)
          return false
        } finally {
          reading.current = null
        }
      })()
      reading.current = { before, done }
      return done
    },
    [engine, project, thread, before, change, heldOf]
  )
  /** Reads whole `was`, an entry a page cut, one read at a time each
   * (P4-1a-2), and says whether it took, as `readEarlier` does. */
  const wholes = useRef(new Map<ItemId, Promise<boolean>>())
  const readWhole = useCallback(
    (was: Item): Promise<boolean> => {
      if (thread === null || !change) return Promise.resolve(false)
      const reading = wholes.current.get(was.id)
      if (reading) return reading
      const asked = { thread, entry: was.id }
      const done = engine
        .call("agents.task", asked, { project })
        .then(
          ({ items: [whole] }) =>
            whole !== undefined && change((view) => withWhole(view, whole, was))
        )
        .catch((error: unknown) => {
          console.warn("agents: the entry could not be read whole", error)
          return false
        })
        .finally(() => wholes.current.delete(was.id))
      wholes.current.set(was.id, done)
      return done
    },
    [engine, project, thread, change]
  )
  return { ...live, readEarlier, readWhole }
}
