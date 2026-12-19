/**
 * The page's native view (ADR 0202, decisions 2 and 6): a WebView of the
 * app's own that serves the page's files from the app at one origin,
 * hears its main document alone, and tells each load of it by a new
 * token, which that document makes as it begins. `src/page.ts` answers what it hears.
 */
import { requireNativeModule, requireNativeView } from "expo"

import type { Shown } from "../../src/task"

const BandaPage: Shown = {
  View: requireNativeView("BandaPage"),
  able: requireNativeModule<Pick<Shown, "able">>("BandaPage").able,
}
export default BandaPage
