/**
 * The Questions that stand in the chat, each answered where it was asked
 * (ADR 0199, #3805): its Thread draws the cards, its entries put them in
 * their places, and the keys answer the one in sight.
 */
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import type { Asking } from "@banda/contract/agents"
import { drawnByApp } from "../thread/claims"
import type { Followed } from "../thread/live-thread"
import { type Asked, openAsks } from "../thread/asks"
import {
  inSight,
  keyedIn,
  onceEach,
  type Pointed,
  type Pointing,
  pointedIn,
} from "./in-view"
import type { AnswerKeys } from "./Questions"

/** How its Thread draws the card of Question `id`; none for one it draws
 * no card for, as one its own App draws. */
type Draw = (id: string) => React.ReactNode

/** Where the card of another Task's Question an entry points at stands
 * among its Thread's. */
export type Points = {
  stands: Stands
  /** That the Question entry `entry` points at waits, or no longer. */
  says: (entry: string, waits: Pointing | undefined) => void
  /** The entry whose card the keys answer, and the keys. */
  keyed: string | undefined
  keys: React.Ref<AnswerKeys>
  escStops: boolean
}

const Cards = createContext<Draw | null>(null)
// Apart, so a card pointed at draws again only as the keys move.
const PointsIn = createContext<Points | undefined>(undefined)

/** Gives a Thread's entries the cards of its open Questions, and the
 * place of those they point at. */
export function AsksInChat({
  value: { draw, points },
  children,
}: {
  value: { draw: Draw; points: Points | undefined }
  children: React.ReactNode
}) {
  return (
    <Cards.Provider value={draw}>
      <PointsIn.Provider value={points}>{children}</PointsIn.Provider>
    </Cards.Provider>
  )
}

/** The card of Question `id` in the chat, if its Thread answers it
 * there. */
export function useCardInChat(id: string): React.ReactNode {
  return useContext(Cards)?.(id)
}

/** The place of a Question an entry points at, where its Thread counts
 * them: in the new window. */
export function usePointsInChat(): Points | undefined {
  return useContext(PointsIn)
}

/** What a card in the chat says of itself to its Thread. */
export type Stands = {
  /** While in sight, how to check it again at the key press; and whether
   * it would be with the line over the composer gone. */
  onSight: (
    id: string,
    check: (() => boolean) | undefined,
    withoutLine: boolean
  ) => void
  /** Whether it holds the focus. */
  onFocus: (id: string, has: boolean) => void
  /** The box of the line over the composer, while it shows. */
  onLine: (line: HTMLElement | null) => void
  /** What the chat gets of its place as it goes. */
  lineRoom: () => number
}

/** The Questions of a Thread in the new window, `state` what it holds:
 * those that wait, but the ones `claimed` by their own App, and which of
 * them the keys answer, as their cards say what they do. `listed` are all
 * that wait, as the Task's list names them: one asked before the entries
 * held is read for, a page at a time. Those of other Tasks its entries
 * point at come after them, as their cards say. */
export function useAsksInChat(
  state: Followed | undefined,
  claimed: readonly string[],
  listed: readonly Asking[] | undefined,
  readEarlier: () => Promise<boolean>
): {
  open: readonly Asked[]
  /** Those pointed at, each Question once, as the line counts them. */
  pointed: readonly Pointed[]
  /** The Question, or the entry that points at one, the keys answer. */
  keyed: string | undefined
  inView: (id: string) => boolean
  /** Whether it needs no line: in sight in the view as it is with the line
   * gone. The line takes its height from the view, so by the view as it is
   * it would send itself away, and stay away (#5716). */
  needsNoLine: (id: string) => boolean
  stillInSight: () => boolean
  stands: Stands
  says: Points["says"]
} {
  const open = useMemo(
    () =>
      state ? openAsks(state).filter((ask) => !drawnByApp(ask, claimed)) : [],
    [state, claimed]
  )
  const before = state?.earlier
  const unread =
    before !== undefined &&
    !!listed?.some(({ item }) => !state?.items.some(({ id }) => id === item))
  useEffect(() => {
    if (unread) void readEarlier()
  }, [unread, before, readEarlier])
  const [sight, setSight] = useState<ReadonlyMap<string, () => boolean>>(
    new Map()
  )
  const [lineless, setLineless] = useState<ReadonlySet<string>>(new Set())
  const [focused, setFocused] = useState<string>()
  const onSight = useCallback<Stands["onSight"]>((id, check, withoutLine) => {
    setSight((was) => {
      if (was.get(id) === check) return was
      const now = new Map(was)
      if (check) now.set(id, check)
      else now.delete(id)
      return now
    })
    setLineless((was) => {
      if (was.has(id) === withoutLine) return was
      const now = new Set(was)
      if (withoutLine) now.add(id)
      else now.delete(id)
      return now
    })
  }, [])
  const onFocus = useCallback(
    (id: string, has: boolean) =>
      setFocused((was) => (has ? id : was === id ? undefined : was)),
    []
  )
  const line = useRef<HTMLElement>(null)
  const onLine = useCallback<Stands["onLine"]>((box) => {
    line.current = box
  }, [])
  const lineRoom = useCallback(() => roomOf(line.current), [])
  const stands = useMemo<Stands>(
    () => ({ onSight, onFocus, onLine, lineRoom }),
    [onSight, onFocus, onLine, lineRoom]
  )
  const [pointing, setPointing] = useState<ReadonlyMap<string, Pointing>>(
    new Map()
  )
  const says = useCallback(
    (entry: string, waits: Pointing | undefined) =>
      setPointing((was) => {
        const kept = was.get(entry)
        if (!waits ? !kept : kept && same(kept, waits)) return was
        const now = new Map(was)
        if (waits) now.set(entry, waits)
        else now.delete(entry)
        return now
      }),
    []
  )
  const pointed = useMemo(
    () => (state ? pointedIn(state.items, pointing) : []),
    [state, pointing]
  )
  const once = useMemo(() => onceEach(pointed), [pointed])
  const keyed = keyedIn(open, pointed, sight, focused)
  return {
    open,
    pointed: once,
    keyed,
    inView: (id: string) => sight.has(id),
    needsNoLine: (id: string) => lineless.has(id),
    // A scroll and a key can land before the observer's next report.
    stillInSight: () => keyed !== undefined && !!sight.get(keyed)?.(),
    stands,
    says,
  }
}

/** Whether two reports of one Question that waits say the same. */
function same(one: Pointing, other: Pointing): boolean {
  return (
    one.question === other.question &&
    one.who === other.who &&
    one.words === other.words &&
    one.at === other.at
  )
}

/** How often a card that scrolls says where it is: each twentieth. */
const STEPS = Array.from({ length: 21 }, (_, step) => step / 20)

/** What the chat gets of the line's place as it goes: its height, and the
 * gap to what stands next to it. */
const roomOf = (line: HTMLElement | null) =>
  line
    ? line.offsetHeight +
      (Number.parseFloat(getComputedStyle(line.parentElement!).rowGap) || 0)
    : 0

/** The box the Thread's messages scroll in. */
const VIEW = "[data-slot=message-scroller-viewport]"

/** The place of Question `id`'s card in the chat, which says whether it is
 * in sight and holds the focus. `goTo` (`thread/place.ts`) finds it. */
export function StandsInChat({
  id,
  stands: { onSight, onFocus, lineRoom },
  onSeen,
  children,
}: {
  id: string
  stands: Stands
  /** Told too, for a card that reads again as it comes into sight. */
  onSeen?: (sees: boolean) => void
  children: React.ReactNode
}) {
  const box = useRef<HTMLDivElement>(null)
  const foot = useRef<HTMLSpanElement>(null)
  useEffect(() => {
    const card = box.current
    const root = card?.closest(VIEW)
    if (!card || !root || !foot.current) return
    const check = () =>
      inSight(card.getBoundingClientRect(), root.getBoundingClientRect())
    // Its foot is watched too: one that fills the view shows as much of
    // itself while its answers pass the view's edge.
    const watch = new IntersectionObserver(
      () => {
        const sees = check()
        const { top, bottom } = root.getBoundingClientRect()
        onSight(
          id,
          sees ? check : undefined,
          inSight(card.getBoundingClientRect(), {
            top,
            bottom: bottom + lineRoom(),
          })
        )
        onSeen?.(sees)
      },
      { root, threshold: STEPS }
    )
    watch.observe(card)
    watch.observe(foot.current)
    return () => {
      watch.disconnect()
      onSight(id, undefined, false)
      onSeen?.(false)
      onFocus(id, false)
    }
  }, [id, onSight, onFocus, lineRoom, onSeen])
  return (
    <div
      ref={box}
      data-ask={id}
      className="relative"
      onFocus={() => onFocus(id, true)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget))
          onFocus(id, false)
      }}
    >
      {children}
      <span
        ref={foot}
        aria-hidden
        className="pointer-events-none absolute bottom-0 left-0 size-px"
      />
    </div>
  )
}
