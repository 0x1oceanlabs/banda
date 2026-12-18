import { Effect } from "effect"
import type { BrowserWindow } from "electron"

/** What the page answers once it has drawn the frame it is at. */
const DRAWN =
  "new Promise((drawn) => requestAnimationFrame(() => setTimeout(drawn)))"

/** A busy page or one out of sight may never draw. */
export const DRAWS = "250 millis"

export const drawn = (window: BrowserWindow) =>
  Effect.tryPromise(() => window.webContents.executeJavaScript(DRAWN)).pipe(
    Effect.timeout(DRAWS),
    Effect.ignore
  )
