/**
 * A page of Banda's whose process died, or whose load failed, loads
 * again (#343). The window's arrangement lives in the engine, so the page
 * comes back as it was. Without this the window stays its background
 * colour alone, the engine and its Agents running behind it, until it is
 * closed and opened again.
 *
 * It loads again at most {@link AGAIN_MOST} times within
 * {@link AGAIN_WITHIN}: a page that dies as it loads would else load
 * forever. Past that it stays as it is, and says so in `window.log`.
 *
 * A page whose process lives but answers nothing, as Chromium's commit
 * deadlock leaves one that was hidden mid-frame (#3983), is ended so, and
 * so loads again: as its window comes in front of the Person, the page is
 * asked a script, and one that answers nothing in {@link ANSWER_WITHIN}
 * has stopped (#4050).
 */
import type { BrowserWindow } from "electron"

/** How many times a page loads again within {@link AGAIN_WITHIN}. */
export const AGAIN_MOST = 3
/** The span, in ms, that {@link AGAIN_MOST} counts in. */
export const AGAIN_WITHIN = 60_000
/** How long a failed load waits before it is tried again, in ms. */
const FAILED_WAIT = 1_000
/** Chromium's ERR_ABORTED: a load another load replaced, not a failure. */
const ABORTED = -3
/** How long, in ms, a page in front has to run a script before it is
 * taken as stopped: many times what one takes, so a page only slow is
 * left alone. */
export const ANSWER_WITHIN = 10_000

/**
 * The times a page loaded again, and whether it may at `now`: it may
 * while fewer than {@link AGAIN_MOST} of them are within
 * {@link AGAIN_WITHIN} of `now`. One that may is counted.
 */
export function againAt(times: number[], now: number): boolean {
  while (times.length > 0 && now - times[0]! >= AGAIN_WITHIN) times.shift()
  if (times.length >= AGAIN_MOST) return false
  times.push(now)
  return true
}

/** Loads the page of `window` again as its process dies, its load fails
 * or it stopped, at most as {@link againAt} lets it. */
export function revive(window: BrowserWindow, now = Date.now): void {
  const contents = window.webContents
  const times: number[] = []
  const again = (why: string, load: () => unknown) => {
    if (contents.isDestroyed()) return
    if (!againAt(times, now())) {
      console.error(
        `banda: the page ${why}, the ${AGAIN_MOST + 1}th time within ${AGAIN_WITHIN / 1000} s; it is not loaded again`
      )
      return
    }
    console.error(`banda: the page ${why}; loading it again`)
    load()
  }
  // The one question the page has not answered yet, and its deadline: a
  // load or a process gone drops it, and its late answer with it. A page
  // DevTools holds at a breakpoint answers nothing, and is not asked.
  let asked: ReturnType<typeof setTimeout> | null = null
  const drop = () => {
    if (asked) clearTimeout(asked)
    asked = null
  }
  const ask = () => {
    if (
      asked ||
      contents.isDestroyed() ||
      contents.isCrashed() ||
      contents.isLoadingMainFrame() ||
      contents.isDevToolsOpened()
    )
      return
    const mine = (asked = setTimeout(() => {
      asked = null
      console.error(
        `banda: the page answered nothing in ${ANSWER_WITHIN / 1000} s as its window came in front; its process is ended`
      )
      if (!contents.isDestroyed()) contents.forcefullyCrashRenderer()
    }, ANSWER_WITHIN))
    const answered = () => {
      if (asked === mine) drop()
    }
    contents.executeJavaScript("0").then(answered, answered)
  }
  window.on("show", ask)
  window.on("restore", ask)
  window.on("focus", ask)
  contents.on("did-start-navigation", ({ isMainFrame, isSameDocument }) => {
    if (isMainFrame && !isSameDocument) drop()
  })
  contents.on("render-process-gone", (_event, { reason }) => {
    drop()
    // A page that closed went on purpose. Why one ended is in the log
    // already (problems.ts).
    if (reason === "clean-exit") return
    again("'s process ended", () => contents.reload())
  })
  contents.on(
    "did-fail-load",
    (_event, code, description, url, isMainFrame) => {
      if (!isMainFrame || code === ABORTED) return
      again(`did not load (${description}, ${code})`, () =>
        setTimeout(() => {
          if (!contents.isDestroyed()) void contents.loadURL(url)
        }, FAILED_WAIT)
      )
    }
  )
}
