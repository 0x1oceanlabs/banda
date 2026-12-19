/**
 * The page's native view (ADR 0202, decisions 2 and 6): a WebView of the
 * app's own that serves the page's files from the app at one origin,
 * hears its main document alone, and writes a new token into each load
 * of it. `src/page.ts` answers what it hears.
 */
import { requireNativeModule, requireNativeView } from "expo"

import type { Shown } from "../../src/task"

const BandaPage: Shown = {
  View: requireNativeView("BandaPage"),
  able: requireNativeModule<Pick<Shown, "able">>("BandaPage").able,
}
export default BandaPage
