/**
 * A Thread whose place writes the messages (`PaneProps.writes`, ADR 0202,
 * decision 2), as the phone's frame does: it draws no composer, and what
 * it would put in one goes to the place.
 */
import { type RefObject, useLayoutEffect } from "react"
import type { Written } from "@banda/ui/pane"
import type { ComposerHandle } from "../composer/Composer"

/** Gives `composerRef`, where `place` writes the messages, the composer's
 * part such a place takes: words put back and quotes go to it, and what
 * names a file or a sub-agent stays here. */
export function useWrittenThere(
  composerRef: RefObject<ComposerHandle | null>,
  place: ((written: Written) => void) | undefined
) {
  useLayoutEffect(() => {
    if (!place) return
    const none = () => undefined
    composerRef.current = {
      putBack: (text) => place({ text }),
      quote: (text) => place({ text, quote: true }),
      take: none,
      point: none,
      focus: none,
      about: none,
      comment: none,
    }
    return () => void (composerRef.current = null)
  }, [composerRef, place])
}
