/**
 * "Ask Claude about it" (ADR 0103, decision 25): a sub-agent's Pane asks
 * its Thread's to start a message about it, in this window. The Thread's
 * Pane takes the ask as it draws its composer, which puts the sub-agent's
 * chip first; one not taken yet gives way to the next, but
 * a ready message is put after one that waits. The Crew Pane's
 * Ask Claude to go on asks the same way, with a ready message (decision
 * 26). A selection sent to a side chat uses its own composer's Quote.
 */
import { type RefObject, useEffect, useSyncExternalStore } from "react"
import type { ComposerHandle } from "../composer/Composer"

/** What a Thread's composer is asked to start: a message about the
 * sub-agent `about`, a ready message, or words to quote. */
export type Ask = { about: string } | { draft: string } | { quote: string }

const asked = new Map<string, Ask>()
const heard = new Set<() => void>()

const keyOf = (project: string, thread: string) => `${project}\n${thread}`

function tell() {
  for (const hear of heard) hear()
}

function listen(hear: () => void): () => void {
  heard.add(hear)
  return () => void heard.delete(hear)
}

/** Asks Thread `thread` of `project` to start a message about the
 * sub-agent `label`. */
export function askAbout(project: string, thread: string, label: string) {
  asked.set(keyOf(project, thread), { about: label })
  tell()
}

/** The ready message `text` after one that `waits` still; the same one pressed
 * again is one message. */
export function draftAfter(waits: Ask | undefined, text: string): Ask {
  const before = waits && "draft" in waits ? waits.draft : text
  return { draft: before === text ? text : `${before}\n${text}` }
}

/** Asks Thread `thread` of `project` to put the ready message `text` in
 * its composer, after what is written there and any message that waits. */
export function draftIn(project: string, thread: string, text: string) {
  const key = keyOf(project, thread)
  asked.set(key, draftAfter(asked.get(key), text))
  tell()
}

/** Leave the selected words for Quote, even if the tab is still opening. */
export function quoteIn(project: string, thread: string, quote: string) {
  asked.set(keyOf(project, thread), { quote })
  tell()
}

/** What Thread `thread` of `project` is asked to start, if anything, kept
 * current. */
export function useAskedAbout(
  project: string,
  thread: string | null
): Ask | undefined {
  return useSyncExternalStore(listen, () =>
    thread === null ? undefined : asked.get(keyOf(project, thread))
  )
}

/** Only one composer can take this ask, even where two show the Thread. */
function takeAsk(project: string, thread: string, ask: Ask) {
  const key = keyOf(project, thread)
  if (asked.get(key) !== ask) return false
  asked.delete(key)
  tell()
  return true
}

/** Puts what Thread `thread` is asked to start in its `composer`, once
 * its Thread is `ready`. */
export function useTakeAskedAbout(
  project: string,
  thread: string | null,
  ready: boolean,
  composer: RefObject<ComposerHandle | null>
) {
  const askedAbout = useAskedAbout(project, thread)
  useEffect(() => {
    const box = composer.current
    if (askedAbout === undefined || thread === null || !ready || !box) return
    if (!takeAsk(project, thread, askedAbout)) return
    if ("about" in askedAbout) box.about(askedAbout.about)
    else if ("quote" in askedAbout) box.quote(askedAbout.quote)
    else box.putBack(askedAbout.draft, [])
  }, [askedAbout, project, thread, ready, composer])
}
