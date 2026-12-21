import { useContext, useEffect, useLayoutEffect, useRef, useState } from "react"
import { useMessageScroller } from "@banda/ui/components/message-scroller"
import { cancelFrame, onDraw } from "@banda/ui/lib/frames"
import { TileContext } from "@banda/ui/lib/tile"
import { COMPOSER } from "../scopes"

/** The Threads whose place it remembers, the latest left last. */
const KEEP = 50
/** How many messages there were, counted from the first one held then,
 * `from`: a count, not the last one's id, as a reply's draft gives its
 * place to the reply under a new id; from an id, as a Thread read in
 * pages (P4-1) holds more or fewer of its first ones. */
type Count = { count: number; from: string }
/** Where a Person left a Thread: the message at the top of its Pane, once
 * they scrolled up; or, left at its end, how many messages they saw. */
type Place = { top: string } | { seen: Count }
/** Each Thread's place, while the window lives. */
const places = new Map<string, Place>()
/** Closer to the end than this, in px, a Thread is at its end: the
 * scroller's own `scrollEdgeThreshold`. */
export const AT_END = 8
/** The peek over a message the scroller moves near the top, in px: the
 * line before it shows above. Its Provider takes it too. */
export const PEEK = 64
/** How long after a Thread comes back what it holds may still be drawn,
 * in ms: a hidden Tile's commits wait up to five seconds (`useLive`). */
const RETURNING = 1200
/** How long what came is still drawn once it is, in ms, from when it is
 * found: markdown, code and Mermaid take their room after the text. */
const HOLD = 2000
const MESSAGE = "[data-message-id]"
/** What the scroller marks each message with, "true" on one it places
 * near the top: one the Person sent. */
const ANCHOR = "data-scroll-anchor"
/** What the Thread's viewport hears when its Person asks to go to where
 * the unseen begins: the sidebar's Enter on its card, already open. */
export const UNSEEN = "banda:unseen"
/** What it hears when they ask, by a key, for the message of theirs
 * before or after the one they look at: its `detail` is -1 or 1, and it
 * is prevented when there was one to go to (`Minimap`). */
export const OWN = "banda:own-message"

function keep(thread: string, place: Place | undefined) {
  places.delete(thread)
  if (place === undefined) return
  places.set(thread, place)
  if (places.size > KEEP) places.delete(places.keys().next().value!)
}

/** Whether the viewport has reached the end. The scroller hides its
 * arrow earlier, as soon as the Person starts going there. */
export function atEnd(view: HTMLElement) {
  const { scrollHeight, scrollTop, clientHeight } = view
  return scrollHeight - scrollTop - clientHeight <= AT_END
}

/** How much of `view`'s top lies under its place's own controls, in px,
 * as the phone's bar (#4512): what a row aimed at the top clears, and
 * what no reader sees (#4527). None in a window. */
export function underOf(view: HTMLElement): number {
  const under = getComputedStyle(view).getPropertyValue("--under-top")
  return Number.parseFloat(under) || 0
}

/** Where a reader of `view` begins to see it: its top, below its place's
 * own controls. */
const seenTop = (view: HTMLElement) =>
  view.getBoundingClientRect().top + underOf(view)

/** The message at the top of `view`, under no control of its place. */
function topOf(view: HTMLElement): string | undefined {
  const top = seenTop(view)
  for (const item of view.querySelectorAll<HTMLElement>(MESSAGE))
    if (item.getBoundingClientRect().bottom > top) return item.dataset.messageId
  return undefined
}

/** How many messages `view` shows; none for an empty Thread. */
function seenOf(view: HTMLElement): Count | undefined {
  const all = view.querySelectorAll<HTMLElement>(MESSAGE)
  const from = all[0]?.dataset.messageId
  return from === undefined ? undefined : { count: all.length, from }
}

/** The messages `view` holds, and where among them the `count`th from
 * `from` is; none when it does not hold `from`. */
function placed(view: HTMLElement, { count, from }: Count) {
  const all = [...view.querySelectorAll<HTMLElement>(MESSAGE)]
  const at = all.findIndex((item) => item.dataset.messageId === from)
  return { all, at: at < 0 ? undefined : at + count }
}

/** The message `id` in `area`, if it holds it. */
export function rowOf(area: HTMLElement, id: string) {
  return area.querySelector<HTMLElement>(
    `[data-message-id="${CSS.escape(id)}"]`
  )
}

/** Where its Person leaves `view`: the message at its top, once they
 * scrolled up by hand (`up`); else the messages they saw. */
function placeOf(view: HTMLElement, up: boolean): Place | undefined {
  if (up) {
    const top = topOf(view)
    return top === undefined ? undefined : { top }
  }
  const seen = seenOf(view)
  return seen === undefined ? undefined : { seen }
}

/** The replies `view` draws, and the tools' rows among them. */
const repliesOf = (view: HTMLElement) =>
  view.querySelectorAll<HTMLElement>(`[${ANCHOR}="false"]`)

/** When a row last opened in place, and the replies there were then. */
type Stopped = { at: number; replies: WeakSet<Element> }

/** Keys that scroll a Thread up. */
const UP_KEYS = new Set(["PageUp", "ArrowUp", "Home"])
/** How long after a hand's move a scroll is its, in ms. */
const HAND = 600

/**
 * Whether the Person scrolled `view` up by hand (ADR 0094, decision 2):
 * a wheel, a touch, a key, its scrollbar, the minimap or a step between
 * their messages moved it, and it
 * has not come back to the end since. The scroller's own moves, as it
 * places a message just sent, are not theirs; it keeps its mode to
 * itself. `hand` keeps when a hand last moved it, and what a row that
 * opened in place `stopped`. Returns how to stop.
 */
export function watchHand(
  view: HTMLElement,
  hand: { movedAt: number; stopped?: Stopped },
  heard: (up: boolean) => void
) {
  const watching = new AbortController()
  const on = { passive: true, signal: watching.signal }
  const moves = () => (hand.movedAt = performance.now())
  view.addEventListener(
    "wheel",
    (event) => {
      if (event.deltaY < 0) moves()
      // `stopFollowing` without `up`: a row opened in place, no hand's
      // scroll (#5093).
      else if (!event.isTrusted && event.deltaY === 0)
        hand.stopped = {
          at: performance.now(),
          replies: new WeakSet(repliesOf(view)),
        }
    },
    on
  )
  view.addEventListener("touchmove", moves, on)
  view.addEventListener(OWN, moves, on)
  view.addEventListener(
    "keydown",
    (event) =>
      (UP_KEYS.has(event.key) || (event.key === " " && event.shiftKey)) &&
      moves(),
    on
  )
  // Its scrollbar is the viewport itself; the minimap is beside it.
  ;(view.parentElement ?? view).addEventListener(
    "pointerdown",
    ({ target }) =>
      (target === view ||
        (target instanceof Element &&
          target.closest('nav[aria-label="Your messages"]'))) &&
      moves(),
    on
  )
  view.addEventListener(
    "scroll",
    () => {
      if (atEnd(view)) heard(false)
      else if (performance.now() - hand.movedAt < HAND) heard(true)
    },
    on
  )
  return () => watching.abort()
}

/** Whether the follow of `reply`, begun at `started`, is stopped: a row
 * opened since, or when `reply` was there already, so what opened may be
 * what pushed it past the end. One that came after is followed. */
export function heldStill(
  stopped: Stopped | undefined,
  reply: Element,
  started: number
): boolean {
  return !!stopped && (stopped.at >= started || stopped.replies.has(reply))
}

type Scroll = ReturnType<typeof useMessageScroller>["scrollToMessage"]
/** The page before those it holds: the entry it is read before, and how
 * to read it, which says whether it did; none when it holds the Thread's
 * first entry (P4-1). */
type Earlier = { before: string; read: () => Promise<boolean> } | undefined
/** How many pages back a kept place is looked for: one a rewind took is
 * not read to the Thread's start. */
const REACH = 25
/** How long a page read may wait to be drawn, in ms: a hidden Tile's
 * commits wait up to five seconds (`useLive`). */
const DRAWN = 6000

/** What came while a Thread was away, looked for as it comes back: once
 * the scroller settled (two frames), the first message not seen goes
 * near the top, if its start is above the screen. */
class Coming {
  private seen: (Count & { until: number }) | null = null
  private frame = 0
  private holding: AbortController | undefined
  /** Whether its Person scrolled up by hand, from `watchHand`, and how
   * many messages there were then: what came after they did not see. */
  up = false
  upAt: Count | undefined
  /** When a hand last moved the view, in ms, from `watchHand`. */
  movedAt = -Infinity
  /** What a row that opened in place stopped, from `watchHand`. */
  stopped: Stopped | undefined

  private readonly view: React.RefObject<HTMLDivElement | null>
  private readonly scroll: Scroll
  private readonly earlier: React.RefObject<Earlier>

  constructor(
    view: React.RefObject<HTMLDivElement | null>,
    scroll: Scroll,
    earlier: React.RefObject<Earlier>
  ) {
    this.view = view
    this.scroll = scroll
    this.earlier = earlier
  }

  /** When the Thread last came back, in ms: what lands with it is placed
   * by its start (ADR 0094, decision 3), not followed. */
  backAt = -Infinity

  back(seen: Count) {
    this.backAt = performance.now()
    this.holding?.abort()
    this.seen = { ...seen, until: performance.now() + RETURNING }
    this.again()
  }

  /** Reads pages before until `view` holds the message `id`, then does
   * `then`: a place kept further back than the page read at first. */
  async reach(id: string, then: () => void) {
    for (let pages = 0; ; pages++) {
      const view = this.view.current
      if (!view) return
      if (rowOf(view, id)) return then()
      const earlier = this.earlier.current
      if (!earlier || pages >= REACH || !(await earlier.read())) return
      const until = performance.now() + DRAWN
      while (
        this.earlier.current?.before === earlier.before &&
        performance.now() < until
      )
        await new Promise((drawn) => onDraw(drawn))
    }
  }

  /** Looks again, if it still looks. */
  again() {
    if (!this.seen) return
    cancelFrame(this.frame)
    this.frame = onDraw(() => {
      this.frame = onDraw(() => this.look())
    })
  }

  /** Whether it looks for what came while the Thread was away. */
  get looking() {
    return this.seen !== null
  }

  stop() {
    cancelFrame(this.frame)
    this.seen = null
    this.holding?.abort()
  }

  private look() {
    const its = this.seen
    const view = this.view.current
    if (!its || !view) return
    if (performance.now() > its.until) {
      this.seen = null
      return
    }
    const { all, at: seen } = placed(view, its)
    // What was seen begins before the page read: the pages before it
    // are read, then it looks again.
    if (seen === undefined && this.earlier.current) {
      this.seen = null
      void this.reach(its.from, () => this.back(its))
      return
    }
    const count = all.length
    // Nothing came yet: what was held may be drawn still.
    if (count === seen) return
    this.seen = null
    // Fewer, as a rewind leaves, or its first gone: nothing to place by.
    if (seen !== undefined && count > seen) this.hold(view, seen)
  }

  /**
   * Keeps the start of what came on screen, the `seen`th message on,
   * while it is still drawn: at the end, the scroller follows it as it
   * grows, past its start. Stop once placed or when the Person
   * scrolls, including with the button to the end (#4924).
   */
  private hold(view: HTMLElement, seen: number) {
    const until = performance.now() + HOLD
    const firstOf = () => view.querySelectorAll<HTMLElement>(MESSAGE)[seen]
    let first = firstOf()
    const place = () => {
      // A draft gives its place to its message.
      if (!first?.isConnected) first = firstOf()
      if (!first) return true
      const top = seenTop(view)
      if (first.getBoundingClientRect().top >= top) return false
      this.scroll(first.dataset.messageId!, {
        align: "start",
        scrollMargin: PEEK,
      })
      return true
    }
    if (place()) return
    this.holding = new AbortController()
    const on = { passive: true, signal: this.holding.signal }
    const release = () => this.holding?.abort()
    for (const move of ["wheel", "touchmove", OWN, UNSEEN])
      view.addEventListener(move, release, on)
    view.addEventListener(
      "keydown",
      ({ key }) => {
        if (["End", "PageDown", "ArrowDown", " "].includes(key)) release()
      },
      on
    )
    // The button is beside the view. A click covers keys and touch too.
    view.parentElement
      ?.querySelector("[data-slot=message-scroller-button]")
      ?.addEventListener("click", release, on)
    view.addEventListener(
      "scroll",
      () => {
        if (performance.now() > until || this.up || place()) release()
      },
      on
    )
  }
}

/** Whether its Person watches the latest exchange in `view`: at its end,
 * or with the last message they sent near the top, where the scroller
 * placed it. */
function watchingLatest(view: HTMLElement) {
  if (atEnd(view)) return true
  const sent = view.querySelectorAll<HTMLElement>(`[${ANCHOR}="true"]`)
  const last = sent[sent.length - 1]
  if (!last) return false
  const below = last.getBoundingClientRect().top - seenTop(view)
  return below >= 0 && below <= 2 * PEEK
}

/** Whether `item` fills `view`: it began on screen, under no control of
 * its place, and runs past it. */
function fills(view: HTMLElement, item: HTMLElement) {
  const { bottom } = view.getBoundingClientRect()
  const at = item.getBoundingClientRect()
  return at.top >= seenTop(view) && at.top < bottom && at.bottom > bottom
}

/**
 * Keeps where a Person left `thread`, and takes them back there when it
 * opens again (ADR 0010, decision 8): where they scrolled up to, or, left
 * at its end, the first message they did not see, near the top (ADR 0094,
 * decision 3). Inside the Thread's message scroller, whose viewport is
 * `viewport`; `last` is its last message, to look again as what was held
 * away is drawn. It shows nothing.
 */
export function ScrollPlace({
  thread,
  viewport,
  last,
  earlier,
}: {
  thread: string
  viewport: React.RefObject<HTMLDivElement | null>
  last: string | undefined
  /** The page before, while there is one (P4-1). */
  earlier?: Earlier
}) {
  const { scrollToMessage, scrollToEnd } = useMessageScroller()
  const tile = useContext(TileContext)
  const reads = useRef(earlier)
  useLayoutEffect(() => {
    reads.current = earlier
  }, [earlier])
  const [coming] = useState(() => new Coming(viewport, scrollToMessage, reads))

  // Another Thread in its Pane: the place is kept as it goes.
  useLayoutEffect(() => {
    const kept = places.get(thread)
    if (kept && "top" in kept) {
      const top = kept.top
      void coming.reach(top, () => scrollToMessage(top, { align: "start" }))
    }
    if (kept && "seen" in kept) coming.back(kept.seen)
    // Its ref is gone by the time this cleans up; the element is not.
    const view = viewport.current
    return () => keep(thread, view ? placeOf(view, coming.up) : undefined)
  }, [thread, scrollToMessage, viewport, coming])

  useEffect(() => {
    const view = viewport.current
    if (!view) return
    return watchHand(view, coming, (up) => {
      if (up && !coming.up) coming.upAt = seenOf(view)
      coming.up = up
    })
  }, [viewport, coming])

  // Asked, it goes to where the unseen begins (ADR 0094, rule 3): the
  // first message that came since its Person scrolled up, near the top;
  // else its end.
  useEffect(() => {
    const view = viewport.current
    if (!view) return
    const go = () => {
      const { all, at } =
        coming.up && coming.upAt
          ? placed(view, coming.upAt)
          : { all: [], at: undefined }
      const first = at === undefined ? undefined : all[at]
      if (first)
        scrollToMessage(first.dataset.messageId!, {
          align: "start",
          scrollMargin: PEEK,
        })
      else scrollToEnd()
    }
    view.addEventListener(UNSEEN, go)
    return () => view.removeEventListener(UNSEEN, go)
  }, [viewport, coming, scrollToMessage, scrollToEnd])

  // Its Tile hidden: how many messages it showed is noted as it stops
  // showing, unless the Person scrolled up; the scroller keeps that place.
  useEffect(() => {
    let state = tile.now().state
    let left: Count | undefined
    const stop = tile.watch(({ state: now }) => {
      if (now === state) return
      const was = state
      state = now
      const view = viewport.current
      if (!view) return
      if (was === "shown") left = coming.up ? undefined : seenOf(view)
      if (was === "hidden" && left !== undefined) {
        coming.back(left)
        left = undefined
      }
    })
    return () => {
      stop()
      coming.stop()
    }
  }, [tile, viewport, coming])

  // What was held while it was away is drawn: look again.
  useLayoutEffect(() => {
    coming.again()
  }, [coming, last])

  // Watching, it follows (ADR 0094, decision 1): a reply that lands
  // whole leaves the scroller on the message sent, as it follows only a
  // reply it sees grow. While the Person watches the latest exchange,
  // the newest reply, once drawn, takes the Thread to its end if it began
  // on screen and runs past it.
  const follow = useRef({ thread, last, frame: 0 })
  const now = useRef({ tile, scrollToEnd })
  useLayoutEffect(() => {
    now.current = { tile, scrollToEnd }
  }, [tile, scrollToEnd])
  useEffect(() => {
    const was = follow.current
    const came = was.thread === thread && was.last !== undefined
    const changed = was.last !== last
    Object.assign(was, { thread, last })
    if (!changed) return
    cancelFrame(was.frame)
    const view = viewport.current
    if (!came || !view) return
    // Looked at as it is drawn, while it may still take its room, from
    // the second frame on, as the scroller begins its own moves.
    const started = performance.now()
    const until = started + HOLD
    let frames = 0
    const look = () => {
      // A hand took over while this reply was settling. Opening context
      // can leave the end without a scroll event when the chat used to fit.
      if (coming.up || coming.movedAt >= started) return
      if (Math.abs(coming.backAt - started) < RETURNING) return
      if (
        ++frames > 2 &&
        !coming.looking &&
        // Moved by a hand, it may not have left the end yet.
        performance.now() - coming.movedAt >= HAND &&
        now.current.tile.now().state === "shown" &&
        !view.hasAttribute("data-autoscrolling")
      ) {
        // The newest reply, though a tool's row may have come after it.
        const replies = repliesOf(view)
        const reply = replies[replies.length - 1]
        if (
          reply &&
          !heldStill(coming.stopped, reply, started) &&
          watchingLatest(view) &&
          fills(view, reply)
        )
          return now.current.scrollToEnd()
      }
      if (performance.now() < until) was.frame = onDraw(look)
    }
    was.frame = onDraw(look)
  }, [thread, last, viewport, coming])
  useEffect(() => () => cancelFrame(follow.current.frame), [])

  return null
}

/** A step between its Person's messages in the Thread `pane` draws; false
 * when there was none to take. A key pressed in a field is the field's, as
 * in a draft, where it moves the caret: all but the empty composer's. */
export function stepToOwn(
  pane: Element | null,
  by: -1 | 1,
  pressed?: KeyboardEvent
): boolean {
  const field =
    pressed?.target instanceof Element
      ? pressed.target.closest("input, textarea, [contenteditable]")
      : null
  const composer = `[data-scope="${COMPOSER}"]`
  if (field && (!field.closest(composer) || !!field.textContent)) return false
  const view = pane?.querySelector("[data-slot=message-scroller-viewport]")
  return (
    !!view &&
    !view.dispatchEvent(new CustomEvent(OWN, { detail: by, cancelable: true }))
  )
}
