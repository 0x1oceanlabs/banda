/** The browser's window part: its Pane, its actions, what the Banda
 * menu finds of it and its section of Settings (ADR 0013, ADR 0022). It
 * is always on: only a machine's tab asks an engine's part, its
 * machine's, and says so itself where that has none (ADR 0132). */
import type { ProjectId } from "@banda/contract"
import { BROWSER_FILE } from "@banda/contract/browser"
import { aboutOf } from "@banda/contract/settings"
import { defineModule, scoped, takes, zoomActions } from "@banda/ui/module"
import { paneOf } from "@banda/ui/pane"
import { GlobeIcon } from "lucide-react"
import { searchNow } from "./address"
import { browserPane } from "./BrowserPane"
import { actionOf, BROWSER, BROWSER_KEYS, LEND } from "./keys"
import { openWith } from "./pages"
import { placeBeside } from "./placing"
import { BrowserFoot } from "./SettingsFoot"
import { sitePane } from "./SitePane"
import { sitesSource, webSource } from "./sources"
import { tabCards } from "./TabCards"
import { browserAt, NEW_BROWSER } from "./tabs"
import { followThreads, waitsWatch } from "./threads"

export const browser = defineModule({
  id: "browser",
  engine: false,
  // Its acts are this device's, as the Person's pages are: an arc page
  // reaches it as a link, and later through a forwarded port (ADR 0106,
  // decision 2). A machine's tab is its machine's: what the Person does
  // in it goes to that machine's engine, which is no act of the window's.
  device: true,
  // A browser, and the Pane of an App that is a site, which the browser
  // draws (ADR 0148, decision 4).
  panes: [browserPane, sitePane],
  // Every page no other App claims opens here, where Banda's browser runs
  // for the Project (`browser.open` says whether it does).
  links: [{ claims: () => true, action: "browser.open", rest: true }],
  actions: [
    {
      id: "browser.new",
      title: "New browser",
      section: "Panes",
      // As Omarchy's Super+Shift+Return.
      keys: [{ code: "Enter", mod: true, shift: true }],
      usual: true,
      run: (window) => window.open(paneOf(browserPane, NEW_BROWSER)),
    },
    {
      // A page, or `words` to search the web for: the Banda menu's words
      // as a page, and a Thread's "Search the web". A file opens in Files.
      id: "browser.open",
      args: takes({
        address: "a page's address",
        file: "a file's absolute path, to show",
        words: "words to search the web for",
        project: "the Project to open it in",
      }),
      title: "Open in a browser",
      section: "Panes",
      unlisted: true,
      run: (window, args = {}) => {
        const { address, words, project } = args
        const url =
          typeof words === "string"
            ? searchNow(words)
            : typeof address === "string"
              ? address
              : ""
        window.open(
          paneOf(browserPane, browserAt(url)),
          typeof project === "string" ? (project as ProjectId) : undefined
        )
      },
    },
    // The browser's own keys, Chrome's (ADR 0071, decision 1).
    ...BROWSER_KEYS.map(({ does, ...rest }) =>
      scoped(BROWSER, { ...rest, id: actionOf(does), section: "Browser" })
    ),
    ...zoomActions(BROWSER, BROWSER, "the page", "Browser"),
    // Banda's own key for the lend gesture (ADR 0083, decision 4); Chrome
    // has none.
    scoped(BROWSER, {
      id: LEND,
      title: "Lend the tab to a Task, or take it back",
      section: "Browser",
      keys: [{ code: "KeyL", mod: true, shift: true }],
    }),
  ],
  scopes: [{ id: BROWSER, title: "Browser" }],
  sources: [webSource, sitesSource],
  watches: [waitsWatch],
  // A card for each machine's tab of a Task, docked on its composer.
  slots: [tabCards],
  // browser.toml's rows, and under them, which it draws itself: the
  // setup of the machine's browser for Agents, and the sites its Agents
  // may use.
  settings: {
    id: "browser",
    title: "Browser",
    icon: GlobeIcon,
    files: [
      { name: BROWSER_FILE.name },
      {
        name: BROWSER_FILE.name,
        tables: ["agents"],
        title: "Agent tools",
        drawnKeys: ["agents.sites"],
      },
    ],
    about: aboutOf(BROWSER_FILE.name),
    Foot: BrowserFoot,
  },
  // A tab an extension opens goes to the browser the Person was in last
  // (`placeBeside`). A Thread drives the tab it was lent until its turn
  // ends (`followThreads`).
  start: (window) => {
    const following = followThreads(window)
    const opening = openWith((url) => {
      const args = browserAt(url)
      let id = args.tabs[0].id
      placeBeside(
        window,
        undefined,
        (holder) => {
          id = holder.open(url)
        },
        args
      )
      return id
    })
    return () => {
      following()
      opening()
    }
  },
})
