/**
 * The desktop's side of the browser, on `window.banda.browser`
 * (client/desktop/src/preload.ts), reached by the one door a module's part
 * of the bridge has (`hostOf`); none outside Banda's desktop window. Its
 * news goes to the pages and to the downloads here.
 */
import { useEffect, useSyncExternalStore } from "react"
import type { WindowStep } from "@banda/contract/browser"
import { hostOf } from "@banda/ui/desktop"
import { useKeysIn, useMod } from "@banda/ui/hooks/use-key-of"
import type {
  Actions,
  BROWSER_BRIDGE,
  BrowserHost,
  BrowserNews,
  Download,
} from "./desktop"
import { BROWSER } from "./keys"

/** The table's part, with the extensions' buttons the preload adds to it
 * (`BrowserHost`). */
export function browserHost(): BrowserHost | undefined {
  return hostOf<typeof BROWSER_BRIDGE>("browser") as BrowserHost | undefined
}

/** Tells main the keys in force, which it takes from a page and gives
 * the window (ADR 0071, decision 4): each Pane that shows a page does,
 * and what else is to hear main's news from before it. */
export function usePageKeys(): void {
  const mod = useMod()
  const keys = useKeysIn(BROWSER)
  useEffect(() => {
    browserHost()?.keys({ mod, keys })
  }, [mod, keys])
}

/** Calls `listener` with the desktop's news; returns how to stop. */
export function hearNews(listener: (news: BrowserNews) => void): () => void {
  return browserHost()?.listen(listener) ?? (() => undefined)
}

/** This run's downloads, the latest last, as main keeps them. */
let downloads: readonly Download[] = []

/** The step that brings back the sandbox this window's pages miss; none
 * where they have it. */
let missing: WindowStep | undefined

const watching = new Set<() => void>()

hearNews((news) => {
  if (news.kind === "downloads") downloads = news.downloads
  else if (news.kind === "unsandboxed") missing = news.step
  else return
  for (const each of watching) each()
})

/** Calls `changed` on each change of the two; returns how to stop. */
function watch(changed: () => void): () => void {
  watching.add(changed)
  return () => watching.delete(changed)
}

export function useDownloads(): readonly Download[] {
  return useSyncExternalStore(watch, () => downloads)
}

export function useMissing(): WindowStep | undefined {
  return useSyncExternalStore(watch, () => missing)
}

/** The extensions' buttons, while a Pane shows them. */
let actions: Actions = { actions: [] }
const watchingActions = new Set<() => void>()
let stopActions: (() => void) | undefined

let reading: Promise<void> | null = null
let again = false

/** Reads the buttons again, one read at a time: news during a read reads
 * once more after it. A read that changed nothing draws nothing. */
function readActions(): void {
  const host = browserHost()
  if (!host) return
  if (reading) {
    again = true
    return
  }
  reading = host.actions
    .state()
    .then(({ actions: now }) => {
      if (JSON.stringify(now) === JSON.stringify(actions.actions)) return
      actions = { actions: now }
      for (const each of watchingActions) each()
    })
    .catch(() => undefined)
    .finally(() => {
      reading = null
      if (!again) return
      again = false
      readActions()
    })
}

/** Calls `changed` on each change of the extensions' buttons; returns how
 * to stop. */
export function watchActions(changed: () => void): () => void {
  watchingActions.add(changed)
  if (!stopActions) {
    stopActions = browserHost()?.actions.listen(readActions)
    readActions()
  }
  return () => {
    watchingActions.delete(changed)
    if (watchingActions.size) return
    stopActions?.()
    stopActions = undefined
  }
}

export function actionsNow(): Actions {
  return actions
}
