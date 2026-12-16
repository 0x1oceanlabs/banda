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
  useRef,
  useState,
} from "react"
import type { Asked } from "../thread/state"
import { inSight, keyedOf } from "./in-view"

/** How its Thread draws the card of Question `id`; none for one it draws
 * no card for, as one its own App draws. */
type Draw = (id: string) => React.ReactNode

const Cards = createContext<Draw | null>(null)

/** Gives a Thread's entries the cards of its open Questions. */
export const AsksInChat = Cards.Provider

/** The card of Question `id` in the chat, if its Thread answers it
 * there. */
export function useCardInChat(id: string): React.ReactNode {
  return useContext(Cards)?.(id)
}

/** What a card in the chat says of itself to its Thread. */
export type Stands = {
  /** Whether it is in sight. */
  onSight: (id: string, sees: boolean) => void
  /** Whether it holds the focus. */
  onFocus: (id: string, has: boolean) => void
}

/** Which of `open` the keys answer, as their cards say what they do. */
export function useKeyed(open: readonly Asked[]): {
  keyed: Asked | undefined
  stands: Stands
} {
  const [sight, setSight] = useState<ReadonlySet<string>>(new Set())
  const [focused, setFocused] = useState<string>()
  const onSight = useCallback(
    (id: string, sees: boolean) =>
      setSight((was) => {
        if (was.has(id) === sees) return was
        const now = new Set(was)
        if (sees) now.add(id)
        else now.delete(id)
        return now
      }),
    []
  )
  const onFocus = useCallback(
    (id: string, has: boolean) =>
      setFocused((was) => (has ? id : was === id ? undefined : was)),
    []
  )
  const [stands] = useState<Stands>({ onSight, onFocus })
  return { keyed: keyedOf(open, sight, focused), stands }
}

/** How often a card that scrolls says where it is: each twentieth. */
const STEPS = Array.from({ length: 21 }, (_, step) => step / 20)

/** The box the Thread's messages scroll in. */
const VIEW = "[data-slot=message-scroller-viewport]"

/** The place of Question `id`'s card in the chat, which says whether it is
 * in sight and holds the focus. `goTo` (`thread/place.ts`) finds it. */
export function StandsInChat({
  id,
  stands: { onSight, onFocus },
  children,
}: {
  id: string
  stands: Stands
  children: React.ReactNode
}) {
  const box = useRef<HTMLDivElement>(null)
  const foot = useRef<HTMLSpanElement>(null)
  useEffect(() => {
    const card = box.current
    const root = card?.closest(VIEW)
    if (!card || !root || !foot.current) return
    // Its foot is watched too: one that fills the view shows as much of
    // itself while its answers pass the view's edge.
    const watch = new IntersectionObserver(
      () =>
        onSight(
          id,
          inSight(card.getBoundingClientRect(), root.getBoundingClientRect())
        ),
      { root, threshold: STEPS }
    )
    watch.observe(card)
    watch.observe(foot.current)
    return () => {
      watch.disconnect()
      onSight(id, false)
      onFocus(id, false)
    }
  }, [id, onSight, onFocus])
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
