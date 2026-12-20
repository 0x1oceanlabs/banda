/**
 * Panes in tabs of their own, in a browser at a door, as the desktop's
 * main opens windows of their own (ADR 0025, decision 9; #4610): the
 * same route draws the Pane alone (`poppedRoute`), and the tabs of one
 * window talk over a channel of the door's origin. Each tab a window
 * opens is named for that window's tab and the Pane, so two windows at
 * the same door never take each other's Panes. A window holds its name's
 * lock while it lives, so its Panes' tabs ask it nothing once it went
 * (#4624).
 */
import { type PoppedAsk, poppedRoute } from "@banda/core"
import { toast } from "@banda/ui/components/sonner"

/** What a tab of Banda says on the channel, and for which window. */
type Said =
  | { is: "here" | "gone" | "close"; by: string; pane: string }
  | { is: "who"; by: string }
  | { is: "ask"; by: string; asked: PoppedAsk }

/** The start of a Pane's tab's name: `banda-pane:<window>:<pane>`. */
const NAMED = "banda-pane"

/** Why no tab opened: the browser blocks a tab opened with no click or
 * key of the Person's, as an Agent's `act`. */
export const BLOCKED = {
  title: "Your browser blocked the new tab",
  description:
    "It shows here instead. Allow pop-ups for this page to open a tab.",
}

/** Why a Pane's tab asks its window nothing: it went, and this tab may
 * become one. */
export const LEFT = {
  title: "Banda's window has closed",
  action: "Open Banda here",
}

/** How often a Pane's tab looks again for a window that may be
 * reloading, and for how long, in ms: a window claims its name again as
 * it listens again, once its page has started (#4665). */
const AGAIN = 500
const WAIT = 3000

/** The window's tab and the Pane a tab of `name` draws, where a window
 * opened it for one. */
function poppedBy(name: string): { by: string; pane: string } | undefined {
  const [named, by, pane] = name.split(":")
  return named === NAMED && by && pane ? { by, pane } : undefined
}

/** A new name for this tab among its door's tabs, kept across a
 * reload. */
function named(on: Window): string {
  const made = on.crypto.randomUUID()
  on.sessionStorage.setItem(NAMED, made)
  return made
}

/**
 * The device's `popped` in a browser tab `on`, over `channel`: a window
 * opens each Pane in a tab and follows which are out; a Pane's tab says
 * it is there, closes when asked, and hands what it asks to its window.
 */
export function browserPopped(
  on: Window = window,
  channel: BroadcastChannel = new BroadcastChannel(NAMED)
) {
  let self = on.sessionStorage.getItem(NAMED) ?? named(on)
  const mine = poppedBy(on.name)
  const say = (said: Said) => channel.postMessage(said)
  const hear = (heard: (said: Said) => void) => {
    const listener = ({ data }: MessageEvent<Said>) => heard(data)
    channel.addEventListener("message", listener)
    return () => channel.removeEventListener("message", listener)
  }
  /** It says it went and becomes a window, so its Pane is back. */
  const windowHere = (mine: { by: string; pane: string }) => {
    say({ is: "gone", ...mine })
    on.name = ""
    on.location.replace(on.location.pathname + on.location.search)
  }
  const leave = (mine: { by: string; pane: string }) => {
    on.close()
    // A tab no script opened, as one the browser restored, stays open.
    if (!on.closed) windowHere(mine)
  }
  /** Whether the window `by` is there: it holds its name's lock while it
   * lives (`claim`), however it went. A browser with no locks, as on a
   * page not served securely, takes it to be. */
  const there = async (by: string) => {
    const locks = on.navigator?.locks
    if (!locks) return true
    const { held = [] } = await locks.query()
    return held.some((lock) => lock.name === `${NAMED}:${by}`)
  }
  // A Pane's tab says it is there, again when its window asks or it
  // comes back from the browser's cache, and that it went as it closes;
  // its window may close it.
  if (mine) {
    const here = () => say({ is: "here", ...mine })
    here()
    hear((said) => {
      if (said.by !== mine.by) return
      if (said.is === "who") here()
      if (said.is === "close" && said.pane === mine.pane) leave(mine)
    })
    on.addEventListener("pagehide", () => say({ is: "gone", ...mine }))
    on.addEventListener("pageshow", (event) => event.persisted && here())
  }
  /** What follows this window's tabs does again as its name changes. */
  let renew: (() => void) | undefined
  // A window holds its name while it lives: a tab the Person duplicated,
  // which copies it, takes a new one, so two windows never take each
  // other's Panes.
  const claim = (name: string) =>
    on.navigator.locks.request(
      `${NAMED}:${name}`,
      { ifAvailable: true },
      (lock) => {
        if (lock) return new Promise<void>(() => undefined)
        self = named(on)
        renew?.()
        void claim(self)
        return undefined
      }
    )
  if (!mine && on.navigator?.locks) void claim(self)
  /** The tabs this window opened, by their Pane. */
  const tabs = new Map<string, Window>()
  /** The asks of a Pane's tab, in the order it made them, and until when
   * they wait for its window to be back, while it is not. */
  let asking = Promise.resolve()
  let until = 0
  /** A tab opened as the Person asked, for a Task's Pane not yet there. */
  let waiting: Window | null = null
  return {
    open: (pane: string): void => {
      const name = `${NAMED}:${self}:${pane}`
      const shown = tabs.get(pane)
      if (shown && !shown.closed) return shown.focus()
      const url = new URL(poppedRoute(pane), on.location.href).href
      let tab = waiting
      waiting = null
      if (tab && !tab.closed) {
        tab.name = name
        tab.location.href = url
      } else tab = on.open(url, name)
      if (!tab)
        return void toast.warning(BLOCKED.title, {
          id: BLOCKED.title,
          description: BLOCKED.description,
        })
      tabs.set(pane, tab)
    },
    close: (pane: string): void => {
      // A Pane's tab closes itself: its going says so to its window.
      if (mine?.pane === pane) return leave(mine)
      say({ is: "close", by: self, pane })
      tabs.get(pane)?.close()
      tabs.delete(pane)
    },
    follow: (take: (panes: ReadonlySet<string>) => void) => {
      const out = new Set<string>()
      const stop = hear((said) => {
        if (said.by !== self) return
        if (said.is === "here") out.add(said.pane)
        else if (said.is === "gone") out.delete(said.pane)
        else return
        take(new Set(out))
      })
      const start = () => {
        out.clear()
        take(new Set(out))
        say({ is: "who", by: self })
      }
      start()
      renew = start
      return () => {
        if (renew === start) renew = undefined
        stop()
      }
    },
    /** Opens a tab now, on the Person's click or key, for a Task's Pane
     * that stands a moment later: the browser opens one only then. What
     * it gives closes it if no Pane took it. */
    prepare: (): (() => void) => {
      const tab =
        waiting && !waiting.closed
          ? waiting
          : on.open("", `${NAMED}:${self}:waiting`)
      waiting = tab
      return () => {
        if (!tab || waiting !== tab) return
        waiting = null
        tab.close()
      }
    },
    ask: (asked: PoppedAsk): void => {
      if (!mine) return
      // One after another, so an ask that waits is not overtaken.
      asking = asking.then(async () => {
        let found = await there(mine.by)
        // One wait for all its asks: those behind one that gave up do not
        // wait again.
        while (!found && Date.now() < (until ||= Date.now() + WAIT)) {
          await new Promise((done) => on.setTimeout(done, AGAIN))
          found = await there(mine.by)
        }
        if (found) {
          until = 0
          return say({ is: "ask", by: mine.by, asked })
        }
        toast.warning(LEFT.title, {
          id: LEFT.title,
          action: {
            label: LEFT.action,
            // A name of its own: its window's Panes' other tabs stay
            // that window's, not this one's.
            onClick: () => {
              named(on)
              windowHere(mine)
            },
          },
        })
      })
    },
    asked: (listener: (asked: PoppedAsk) => void) =>
      hear((said) => {
        if (said.is === "ask" && said.by === self) listener(said.asked)
      }),
  }
}
