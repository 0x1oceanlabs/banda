/**
 * A Thread whose place writes the messages (`PaneProps.writes`, ADR 0202,
 * decision 2), as the phone's frame does: it draws no composer, what it
 * would put in one goes to the place, and what the place wrote it sends.
 */
import { type RefObject, useLayoutEffect, useRef } from "react"
import { AGENTS_FILE, type Image } from "@banda/contract/agents"
import { fileNow } from "@banda/ui/lib/look"
import { NOT_SENT, type Sent, type WritesThere } from "@banda/ui/pane"
import type { ComposerHandle } from "../composer/Composer"
import { steers } from "../composer/enter-key"
import { measure, sendable } from "../composer/message"

/** The Thread's Send, as its composer calls it: why one did not go it
 * says to `told` alone. */
export type Send = (
  text: string,
  images: Image[],
  steer: boolean,
  told: (why: string) => void
) => Promise<boolean>

/**
 * Sends `text`, as the place wrote it, by the Thread's `send` as its
 * composer does, refused as the composer refuses it: nothing written, too
 * long, `held` (its words), or while one is on its way (`busy`); and
 * answers what became of it, which the place says, not the Thread.
 */
export async function sendThere(
  send: Send,
  text: string,
  steer: boolean,
  held: string | undefined,
  busy = false
): Promise<Sent> {
  const { written, over } = measure(text, [], 0)
  if (held !== undefined) return { unsent: held }
  if (busy) return { unsent: "Your last message is still on its way." }
  if (!sendable({ written, over, busy }))
    return { unsent: written ? TOO_LONG : "There is nothing to send." }
  let why: string = NOT_SENT.unsent
  const went = await send(text, [], steer, (said) => (why = said))
  return went ? { sent: true } : { unsent: why }
}

/** Why a message past the composer's longest did not go. */
const TOO_LONG = "Your message is too long to send: shorten it."

/** The composer's part as `place` takes it: words put back, a quote and an
 * example's words go to its box, which puts them under what is there; what
 * names a file or a sub-agent goes nowhere. */
export function handsTo(place: Pick<WritesThere, "put">): ComposerHandle {
  const none = () => undefined
  const words = (text: string) => place.put({ text })
  return {
    putBack: words,
    example: words,
    quote: (text) => place.put({ text, quote: true }),
    take: none,
    point: none,
    focus: none,
    about: none,
    comment: none,
  }
}

/** Gives `composerRef`, where `place` writes the messages, the composer's
 * part such a place takes ({@link handsTo}). The place takes the Thread's
 * `send` as it is when it sends, steered as the Person's Enter sends
 * where the turn takes it (`steering`, #4422). */
export function useWrittenThere(
  composerRef: RefObject<ComposerHandle | null>,
  writes: WritesThere | undefined,
  send: Send,
  held: string | undefined,
  session: { steering: boolean; waitingForAccount: boolean },
  /** A Question's form or a closed Task's Reopen replaces the box. */
  occupied: boolean
) {
  const { steering, waitingForAccount } = session
  // The page keeps a first message until the machine names an Account.
  // A known reason to refuse it can go back to the place at once.
  const place = waitingForAccount && held === undefined ? undefined : writes
  useLayoutEffect(() => {
    // On return a Question may have been answered or a Task reopened.
    place?.asking(occupied)
  }, [place, occupied])
  const now = useRef({ send, held, steering })
  // One message at a time, as the composer's Send waits for the last.
  const going = useRef(false)
  useLayoutEffect(() => {
    now.current = { send, held, steering }
  })
  useLayoutEffect(() => {
    if (!place) return
    composerRef.current = handsTo(place)
    const letGo = place.takes(async (text) => {
      const { send, held, steering } = now.current
      const steer = steers(fileNow(AGENTS_FILE).enter, false) && steering
      if (going.current) return sendThere(send, text, steer, held, true)
      going.current = true
      try {
        return await sendThere(send, text, steer, held)
      } finally {
        going.current = false
      }
    })
    return () => {
      letGo()
      place.asking(false)
      composerRef.current = null
    }
  }, [composerRef, place])
}
