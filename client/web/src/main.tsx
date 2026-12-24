import "./renamed"
import { Tips } from "@banda/ui/components/tooltip"
import { bytesBy, relayBytesFrom } from "@banda/ui/hooks/use-file-url"
import {
  followNamed,
  followThisNamed,
  seenNamed,
} from "@banda/ui/hooks/use-status"
import type { Engine } from "@banda/contract"
import { type ReactNode, StrictMode } from "react"
import { createRoot } from "react-dom/client"
import "@banda/ui/globals.css"
import { ownEngine } from "@banda/core"
import { HostsContext, KeptHosts, onDevice, poppedOf } from "@banda/core/react"
import { stepLoops } from "@banda/ui/lib/loops"
import { toldBy } from "@banda/ui/lib/told-by"
import { quiet } from "./calls/quiet"
import { followFrame } from "./frame"
import { followLook } from "./look"
import { keepProblem, logTold, watchProblems } from "./problems/keep"
import { hearMissing, NotCome, notComeIn } from "./door/NotCome"
import { type Broke, BrokeCard } from "./safe/Broke"
import { OFFER_AFTER, starting, waits } from "./safe/starts"
import { settingsThrough } from "./settings/write"
import { device } from "./boot"
import { phoneSays } from "./boot/phone"
import { DIRECTORY } from "./directory"
import { oneOf } from "@banda/contract/one"

// Whether the page is in Banda's desktop window, which alone draws a page
// in it: a browser's is at a machine's door.
const desktop = device.has("webview")
// The look the desktop reads (ADR 0007), else the system's light or dark.
// A file's URL is the device's: its own hosts, or a machine's door.
bytesBy(device.bytes)
followLook(device.look)
followFrame(device.frame)
// What loops forever steps 12 times a second, rather than keep the window
// drawing on every refresh of the screen (ADR 0117).
stepLoops(document)
// This machine's engine is one of the machines' (ADR 0124): while it
// does not answer, its Panes say so, and nothing waits silently.
// A browser's is the door that served it the page, once that machine has
// paired it (`atDoor`): until then there is no engine to reach.
/** The engine the window opened on, for what says it broke. */
let reached: Engine | undefined
/** What broke in the page is a Problem (ADR 0039); React says it on the
 * console as it would. */
const kept = (error: unknown) => {
  console.error(error)
  keepProblem(error)
}
const root = createRoot(document.getElementById("root")!, {
  // What an error boundary caught, as a Pane that broke; on the console
  // alone where the boundary told of it and nothing of Banda is at fault.
  onCaughtError: (error, { errorBoundary }) => {
    const told = toldBy(errorBoundary)
    if (told) void logTold(told, error)
    else kept(error)
  },
  // What none caught takes the window down: it says so, and how to go on,
  // rather than leave an empty window.
  onUncaughtError: (error) => {
    kept(error)
    broke({ what: "page", said: String(error) })
  },
})

// The page's one tip (#4428), beside whatever the root draws, a door's
// card or a broken start's.
createRoot(document.body.appendChild(document.createElement("div"))).render(
  <Tips />
)

/** A card of the door shown once the window opened, as of a machine with
 * another key: it stands in the window's place at once, for good, and
 * nothing `draw` draws comes over it, its code late or never (#4118). Its
 * Try again loads the page again. */
let standing = false
/** Draws what the window's start draws, where no card stands. */
const draw = (node: ReactNode) => {
  if (!standing) root.render(<StrictMode>{node}</StrictMode>)
}

/** Waits for what draws the page next. Where its code does not arrive, as
 * over a phone's network, or is long on its way to a browser, the page
 * says so (#2241); what comes late takes that card's place. */
const comes = (next: Promise<void>): Promise<void> => {
  const notCome = (failed?: unknown) =>
    draw(<NotCome failed={failed} engine={() => reached} />)
  if (!desktop) {
    const came = notComeIn(() => notCome())
    const waited = waits()
    next = next.finally(came).then(waited)
  }
  return next.catch((error: unknown) => {
    kept(error)
    if (desktop) broke({ what: "page", said: String(error) })
    else notCome(error)
  })
}

/** The window, on this machine's engine. */
function open(engine: Engine) {
  reached = engine
  watchProblems(engine)
  // The Person's Quiet, as the engine keeps it for every machine of
  // theirs (ADR 0181), in every window and tab.
  quiet.follow(document.documentElement, engine)
  // Its files' bytes come through the device, which reads them there.
  relayBytesFrom(engine)
  // Its settings are written through it, as another machine's (P1-4).
  settingsThrough(engine)
  // A Pane in a window of its own draws alone (ADR 0025, decision 9).
  const popped = poppedOf(location.hash)
  // One Task's Thread, with nothing of the window, as the phone's frame
  // shows it (ADR 0202, decision 2).
  const one = !popped && oneOf(location.hash)
  // The other machines a browser was handed by a window that joined
  // one (ADR 0152, decision 6), now and as they change: it reaches them
  // beside its own. The desktop's main reads them from its engine
  // itself, and takes none here. An engine from before it says them ends
  // the stream: none, then.
  const { hand } = device.hosts
  if (!popped && hand)
    engine.stream(undefined, "network.machines", {}, hand, () => {})
  const show = () => {
    const view = popped
      ? import("./window/Popped").then(({ Popped }) => (
          <HostsContext value={hostsBeside(engine)}>
            <Popped engine={engine} pane={popped} />
          </HostsContext>
        ))
      : one
        ? import("./one/One").then(({ One, IN_TAB }) => {
            const hosts = hostsBeside(engine)
            // The route can change while One loads, before the first draw.
            const drawn = () => {
              const route = location.hash
              const shown = oneOf(route)
              if (!shown) {
                location.reload()
                return null
              }
              return (
                <HostsContext value={hosts}>
                  <One
                    engine={engine}
                    shown={shown}
                    said={phoneSays?.(route) ?? IN_TAB}
                  />
                </HostsContext>
              )
            }
            window.addEventListener("hashchange", () => draw(drawn()))
            return drawn()
          })
        : import("./App").then(({ App }) => <App engine={engine} />)
    void comes(view.then(draw))
  }
  // The main window counts its starts; after two that broke, it asks.
  if (!popped && !one && starting() >= OFFER_AFTER)
    root.render(
      <BrokeCard engine={engine} broke={{ what: "starts" }} onOpen={show} />
    )
  else show()
}

// What of the page does not arrive is asked for anew as the Person tries
// again (#4134).
if (!desktop) hearMissing()
if (desktop)
  // No name is this machine's own engine, as `start`'s.
  open(ownEngine(device.engine, () => device.hosts.pair(""), device.hosts.here))
else if (phoneSays)
  void comes(import("./door").then(({ onPhone }) => onPhone(open)))
else
  void comes(
    import("./door").then(({ atDoor }) =>
      atDoor(open, (card) => {
        standing = reached !== undefined
        root.render(<StrictMode>{card}</StrictMode>)
      })
    )
  )

/**
 * The hosts of a page that is not the main window, as a Pane's window of
 * its own or one Pane with no window: another host's Panes reach it from
 * here too (ADR 0081), for the page's life; one of this machine's, its
 * engine. What waits for a host is the main window's to send: this one
 * queues it there, through the device (#1299). It finds which machine has
 * its Project where the main window keeps it (ADR 0106, decision 1).
 */
function hostsBeside(engine: Engine): KeptHosts {
  const names = {
    seen: seenNamed,
    follow: followNamed,
    followHere: followThisNamed,
  }
  const hosts = new KeptHosts(device.hosts, names, engine, {
    waiting: onDevice(() => localStorage, window),
    drains: false,
    directory: DIRECTORY,
    relay: relayBytesFrom,
  })
  window.addEventListener("pagehide", hosts.follow())
  return hosts
}

/** Says what broke, in place of the window (ADR 0039, decision 2), once
 * React has let go of the one that broke. */
function broke(what: Broke) {
  const engine = reached
  // Before a browser has paired there is no engine to set the
  // workspaces aside on, and nothing of the window to open again.
  if (!engine) return
  setTimeout(() =>
    root.render(
      <BrokeCard engine={engine} broke={what} onOpen={device.problems.reopen} />
    )
  )
}
