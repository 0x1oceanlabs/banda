import { useContext, useEffect, useRef, useState } from "react"
import { cancelFrame, onDraw } from "../lib/frames"
import { ALONE, TileContext, type TileState } from "../lib/tile"
import { useMachine } from "./use-status"
import {
  type Engine,
  type Event,
  type EventFilter,
  Refused,
  type Refusal,
  type ProjectId,
} from "@banda/contract"

/**
 * A view a Pane reads once and then keeps current from the Project's log.
 * Keep it in `useMemo`: a new source reads the view again.
 */
export type Source<S extends { at: number }> = {
  /** Reads the view; its `at` is where following starts. */
  read: () => Promise<S>
  /** While reading again, say loading when acting on the last answer
   * could do the wrong thing, as choosing an Account for a message. */
  clearOnRead?: boolean
  filter: EventFilter
  /**
   * The view after one event. Return the same object when nothing changed,
   * `READ_AGAIN` when only a fresh read can tell, and `readPart(…)` when a
   * read of a part of it can.
   */
  apply: (state: S, event: Event) => S | typeof READ_AGAIN | ReadPart<S>
}

/** What `apply` returns when the view must be read again. */
export const READ_AGAIN = Symbol("read again")

const PART = Symbol("read a part")

/** What a read of a part answers: how the view changes, and which of
 * the events that came while it read it holds already, which are not
 * applied again. */
export type Part<S> = {
  view: (view: S) => S
  covers: (event: Event) => boolean
}

/** A read of a part of the view, as one row of a list. While it reads,
 * the events that come wait, and are applied after it in their order;
 * one that fails reads the view whole. */
export type ReadPart<S> = { readonly [PART]: () => Promise<Part<S>> }

/** What `apply` returns when a read of a part of the view can tell. */
export const readPart = <S>(read: () => Promise<Part<S>>): ReadPart<S> => ({
  [PART]: read,
})

const isPart = <S>(next: unknown): next is ReadPart<S> =>
  typeof next === "object" && next !== null && PART in next

export type Live<S> =
  | { state: "loading" }
  | {
      state: "ready"
      view: S
      /** Changes the view as it is followed, as an event does: what the
       * Pane read beside it, as a page before it; and says whether it did.
       * It changes nothing once the view is read again; none where no
       * read follows it. */
      change?: (how: (view: S) => S) => boolean
    }
  | { state: "refused"; refusal: Refusal }

const LOADING = { state: "loading" } as const

/** How long to wait before reading again after the connection broke. */
const AGAIN = 500

/** How long what changed waits to be drawn, by its Tile's state (ADR
 * 0088, decision 4): while it shows, the next tick of the clock; while it
 * moves, about a tenth of a second; while it is hidden, five seconds;
 * each then in the next tick, of which a window away runs none. A hidden
 * Thread at work costs the window a draw of all of it each time: once a
 * second, eight of them kept it busy as if they showed; held until they
 * show, a minute's work was drawn in one task of 1.3 s (#2448). */
const HELD: Record<Exclude<TileState, "shown">, number> = {
  moving: 100,
  hidden: 5000,
}

/**
 * Reads a view, then follows the Project's events after it (ADR 0002,
 * decision 5). The view stays current across reconnects; when the engine
 * asks for a fresh read, it reads again. Events that arrive within one
 * tick render once; while the Tile it is drawn in moves or is hidden,
 * they are held longer (`HELD`), as a view read again is, and what is
 * held renders as soon as the Tile shows. A new `round` reads again too,
 * for what no event tells, as files changed on disk. A read keeps the
 * last view until the new answer unless the source asks to clear it.
 */
export function useLive<S extends { at: number }>(
  engine: Engine,
  project: ProjectId,
  source: Source<S> | null,
  round = 0
): Live<S> {
  // What is held belongs to one source; a new source starts as loading.
  const [held, setHeld] = useState<{ source: Source<S> | null; live: Live<S> }>(
    {
      source,
      live: LOADING,
    }
  )

  const tile = useContext(TileContext)

  // How the running effect reads again, for a new round.
  const again = useRef(() => {})
  useEffect(() => {
    if (round > 0) again.current()
  }, [round])

  useEffect(() => {
    if (!source) return
    let stopped = false
    let unfollow = () => {}
    // What changed is drawn in a tick of the clock, or once a while is up.
    let frame = 0
    let timer: ReturnType<typeof setTimeout> | undefined
    // Each read is numbered: only the newest one's answer is held, and
    // only it follows.
    let newest = 0
    // Whether a view is drawn, which one read again then waits behind.
    let drawn = false
    // The view followed, not yet drawn. It stays while the view is read
    // again for a fact, so those that come often never keep a Tile from
    // drawing.
    let due: S | null = null
    const hold = (live: Live<S>) => {
      if (stopped) return
      // What waits to be drawn is older.
      cancel()
      due = null
      drawn = live.state === "ready"
      setHeld({ source, live })
    }
    // How the view the newest read follows is changed from outside.
    let change: (how: (view: S) => S) => boolean = () => false
    const draw = () => {
      if (due !== null) hold({ state: "ready", view: due, change })
    }
    const cancel = () => {
      cancelFrame(frame)
      frame = 0
      clearTimeout(timer)
      timer = undefined
    }
    const pace = () => {
      const { state } = tile.now()
      if (state === "shown") frame ||= onDraw(draw)
      else timer ??= setTimeout(() => (frame ||= onDraw(draw)), HELD[state])
    }
    // The Tile's state changed: what is held waits as the new one says. A
    // new size, which comes as often as every frame, changes nothing here.
    let state = tile.now().state
    const stopWatching = tile.watch((configure) => {
      if (configure.state === state) return
      state = configure.state
      if (due === null) return
      cancel()
      pace()
    })

    const start = async (): Promise<void> => {
      if (stopped) return
      const read = ++newest
      if (drawn && source.clearOnRead) hold(LOADING)
      unfollow()
      unfollow = () => {}
      const stale = () => stopped || read !== newest
      let view: S
      try {
        view = await source.read()
      } catch (error) {
        if (stale()) return
        if (error instanceof Refused)
          hold({ state: "refused", refusal: error.refusal })
        else setTimeout(() => void (stale() || start()), AGAIN)
        return
      }
      if (stale()) return
      // A view changed, by an event or from outside, is drawn as `pace`
      // says.
      const take = (next: S) => {
        if (next === view) return
        view = next
        due = next
        pace()
      }
      change = (how) => {
        if (stale()) return false
        take(how(view))
        return true
      }
      // The first is drawn at once. One read again waits as a change does,
      // so a hidden Tile draws none before its time (#2540); but outside a
      // Tile, as the window's own Projects, which it acts on while away.
      if (drawn && tile !== ALONE) {
        due = view
        pace()
      } else hold({ state: "ready", view, change })
      // The events that came while a part was read, applied after it.
      let waiting: Event[] | null = null
      const hear = (event: Event) => {
        if (waiting) {
          waiting.push(event)
          return
        }
        const next = source.apply(view, event)
        if (next === READ_AGAIN) {
          void start()
          return
        }
        if (!isPart<S>(next)) {
          take(next)
          return
        }
        waiting = []
        next[PART]().then(
          ({ view: how, covers }) => {
            if (stale()) return
            const after = waiting!
            waiting = null
            take(how(view))
            for (const event of after) {
              // One that read the view whole again ends these.
              if (stale()) return
              if (!covers(event)) hear(event)
            }
          },
          () => void (stale() || start())
        )
      }
      unfollow = engine.follow(
        project,
        view.at,
        source.filter,
        hear,
        (refusal) => {
          if (stale()) return
          if (refusal) hold({ state: "refused", refusal })
          else void start()
        },
        { view: true }
      )
    }

    // A new round's answer is the next view drawn: who asked for it waits
    // for that one.
    again.current = () => {
      cancel()
      due = null
      void start()
    }
    void start()
    return () => {
      again.current = () => {}
      stopped = true
      cancel()
      stopWatching()
      unfollow()
    }
  }, [engine, project, source, tile])

  return held.source === source ? held.live : LOADING
}

/**
 * A view of the machine's own log, as `useLive` keeps a Project's: it reads
 * once the engine says which log is the machine's. Keep `source` in
 * `useMemo`.
 */
export function useMachineLive<S extends { at: number }>(
  engine: Engine,
  source: Source<S> | null,
  round = 0
): Live<S> {
  const machine = useMachine(engine)
  return useLive(engine, machine ?? "", machine ? source : null, round)
}
