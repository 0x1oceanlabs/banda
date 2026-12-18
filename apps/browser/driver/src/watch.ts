/**
 * A tab as its watchers see it (ADR 0132, decision 6): its page's
 * picture as it changes, where it is, and who drives it. One screencast
 * of the tab's Chromium feeds every watcher, runs only while one
 * watches, and is paced by them:
 *
 * - A watcher has one frame in flight. It gets the next, the latest
 *   there is, once it acked that one: a slow one misses frames, and none
 *   waits in a queue.
 * - Chromium sends its next frame once any watcher acked the last, so
 *   the fastest sets how many it makes, and a slow one holds up no other.
 *
 * Chromium's screencast pictures a page at one pixel for each of its CSS
 * pixels, whatever scale the page is laid out for. So once the page is
 * still, a watcher whose screen is finer gets one sharp picture more,
 * at its scale.
 */
import type {
  Chooser,
  Dialog,
  Driving,
  PointerShape,
  Watched as Told,
} from "@banda/contract/browser"
import type { CDPSession, Page } from "playwright-core"
import { EDGE } from "./capture"
import type { Heard } from "./dialogs"
import { goesFrom } from "./page"

/** What a watcher's Pane is: its size in CSS pixels, its screen's scale,
 * and whether it is a phone's. */
export type Viewer = {
  width: number
  height: number
  scale: number
  phone: boolean
}

/** What a watcher hears, as the contract has it, without what the
 * engine adds: the watch's id on a frame, the site its Agent asks for
 * and who waits in the tab, and an end's words. A frame is acked by its
 * number. */
export type Watching =
  | Omit<Extract<Told, { kind: "frame" }>, "watch">
  | Extract<Told, { kind: "page" }>
  | {
      kind: "state"
      driver: Driving | null
      dialog?: Dialog
      chooser?: Chooser
    }
  | Extract<Told, { kind: "typing" }>
  | Extract<Told, { kind: "copied" }>
  | { kind: "ended"; why: "closed" }

/** Where a tab's page is, as its `page` news says it. */
type Place = Omit<Extract<Told, { kind: "page" }>, "kind">

const same = (one: Place, other: Place) =>
  one.url === other.url &&
  one.title === other.title &&
  one.back === other.back &&
  one.forward === other.forward &&
  one.failed === other.failed

/** The least side a watcher lays a page out at. The longest is `EDGE`,
 * the picture's: a longer Pane has its page laid out smaller, in the
 * Pane's shape, so an Agent's picture of it keeps its bound, and a
 * moving frame its weight. */
const LEAST = 200
/** The longest side of a sharp picture, in its own pixels: a phone's
 * page at 2.27, a 1280 by 800 Pane's at 1.5. Measured at 150 to 160 KB
 * and 60 to 120 ms each; three times a phone's page is 175 KB, and twice
 * a wide Pane's 200 KB. */
const SHARPEST = 1920
/** A moving frame's JPEG quality, and a sharp picture's. At 1280 by 800
 * a page of text is 80 KB at 60 and 105 KB at 80. */
const MOVING = 60
const SHARP = 80
/** The least time between two frames: 30 a second at most. A page that
 * moves gave 60 a second to a watcher beside it, 6 MB/s and most of a
 * core of Chromium's, which nobody sees the better for. */
const APART = 33
/** How long a page is still before its sharp picture is taken, and how
 * long after it Chromium's frames of that picture may come. */
const STILL = 250
const ECHO = 200

/** How many frames in a row may be of another shape than their page
 * before one is shown as it is: a picture is better than none. */
const STALE = 5

/** The size of the JPEG `data`, in base64, as its head says it. */
function pictured(data: string): { width: number; height: number } | null {
  // The size is in the first few hundred bytes, after the tables.
  const jpeg = Buffer.from(data.slice(0, 4096), "base64")
  for (let at = 2; at + 9 <= jpeg.length;) {
    const marker = jpeg[at + 1]!
    if (marker >= 0xc0 && marker <= 0xc3)
      return {
        width: jpeg.readUInt16BE(at + 7),
        height: jpeg.readUInt16BE(at + 5),
      }
    at += 2 + jpeg.readUInt16BE(at + 2)
  }
  return null
}

/** Whether the frame `data` is of another shape than its page, of
 * `size`: immediately after a page is laid out anew, Chromium may send
 * the picture it had, fitted into the new size. */
function stale(data: string, size: { width: number; height: number }) {
  const had = pictured(data)
  if (!had || !had.height || !size.height) return false
  const off = had.width / had.height / (size.width / size.height)
  return off < 0.97 || off > 1.03
}

/** `viewer` as a page is laid out for it: its sides no longer than
 * `EDGE`, in its shape, and its scale as fine as its screen shows the
 * page then, up to what `SHARPEST` pictures, and no less than 1. */
export function layoutFor(viewer: Viewer): Viewer {
  const fit = Math.min(1, EDGE / Math.max(viewer.width, viewer.height))
  const side = (px: number) => Math.max(LEAST, Math.round(px * fit))
  const width = side(viewer.width)
  const height = side(viewer.height)
  const finest = Math.max(1, SHARPEST / Math.max(width, height))
  const scale = Math.min(Math.max(1, viewer.scale / fit), finest)
  return { width, height, scale, phone: viewer.phone }
}

/** Lays `page` out for `viewer`, a layout of `layoutFor`: its size
 * through Playwright, which keeps what it knows of the viewport true;
 * then its scale, and a phone's page and touch, which only the browser
 * sets on a page that runs. They hold across the page's navigations. */
export async function layOut(page: Page, session: CDPSession, viewer: Viewer) {
  const { width, height, scale, phone } = viewer
  await page.setViewportSize({ width, height })
  await session.send("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: scale,
    mobile: phone,
  })
  await session.send("Emulation.setTouchEmulationEnabled", {
    enabled: phone,
    maxTouchPoints: 5,
  })
}

type Frame = Extract<Watching, { kind: "frame" }>

type Watcher = {
  /** The frame it has not acked yet. */
  flying: number | undefined
  /** The last frame it was sent. */
  seen: number
}

/** A tab's watchers, while it has any. */
export type Watched = {
  /** A new watcher, by its id: it hears where the page is, who drives
   * it and its dialog, that its focus is where one types when it is, and
   * its picture, at once. */
  add(watch: number): void
  /** The watcher `watch` drew the frame `frame`. */
  ack(watch: number, frame: number): void
  /** The watcher `watch` went: whether it was the last, and the
   * screencast stopped. */
  remove(watch: number): boolean
  /** Whether a sharp picture is taken for a page laid out at `scale`. */
  sharpen(scale: number): void
  /** The page was laid out anew. Chromium does not always picture a
   * still page again then, and its watchers would keep the old one: so
   * its screencast starts again, which pictures the page at once. */
  again(): void
  /** The page went to another address, or its load failed: where it is
   * and where its history goes are read again, as the browser may have
   * said the address before the page was there, or before why. */
  landed(): void
  /** Its page set its title: it is read again, as the browser tells of
   * none a script set (#4238). */
  titled(): void
  /** Who drives the tab now. */
  drive(driver: Driving | null): void
  /** Whether the page's focus is where one types now. */
  typing(on: boolean): void
  /** The pointer's shape where the Person's pointer is, as the page
   * asks for it now: each watcher hears it as it changes, and one that
   * comes, at once (#2023). */
  pointer(shape: PointerShape): void
  /** The tab closed: every watcher hears so. */
  end(): void
}

/** Starts watching a tab over `session`, its own CDP session: `say`
 * tells one watcher something, `typing` whether the page's focus is
 * where one types, and `failed` why the page at an address did not
 * open. */
export async function watched(
  session: CDPSession,
  dialogs: Heard,
  driver: () => Driving | null,
  say: (watch: number, event: Watching) => void,
  typing: () => boolean = () => false,
  failed: (url: string) => string | undefined = () => undefined
): Promise<Watched> {
  const watchers = new Map<number, Watcher>()
  let shape: PointerShape = "default"
  const all = (event: Watching) => {
    for (const watch of watchers.keys()) say(watch, event)
  }
  /** The pointer's shape, said with where the page's focus is: a Banda
   * of the last Stable reads no event of its own for it. */
  const shaped = (): Watching => ({
    kind: "typing",
    on: typing(),
    pointer: shape,
  })
  /** The latest picture, and the number of the last one. */
  let latest: Frame | undefined
  let count = 0
  /** Chromium's last frame as it sent it: one the same again is no
   * news. */
  let cast = ""
  /** The frames Chromium waits for an ack of, each by its own id, and
   * when it may next be acked. */
  let owed: { frame: number; id: number }[] = []
  let next = 0
  let sharp = false
  /** While a sharp picture is taken, and its echo comes: the frame held
   * back, and when the wait for the echo ends. */
  let echo:
    { held?: Parameters<typeof take>; ends?: NodeJS.Timeout } | undefined
  let resting: NodeJS.Timeout | undefined
  let over = false
  /** How many frames in a row were of another shape than their page. */
  let staled = 0

  /** Who drives the tab, `now`, the dialog its page shows, which stops
   * it until it is answered (#3502), and the file chooser it opened
   * (#3559). */
  const stated = (now: Driving | null): Watching => {
    const dialog = dialogs.current()
    const chooser = dialogs.chooser()
    return {
      kind: "state",
      driver: now,
      ...(dialog && { dialog }),
      ...(chooser && { chooser }),
    }
  }

  /** A tab that closed answers nothing more. */
  const quiet = (sent: Promise<unknown>) => void sent.catch(() => {})
  const paid = (sessionId: number) =>
    quiet(session.send("Page.screencastFrameAck", { sessionId }))

  /** Lets Chromium make its next frame after each one up to `frame`:
   * one each `APART`, as it has more than one under way. */
  const pay = (frame: number) => {
    for (const { id } of owed.filter((each) => each.frame <= frame)) {
      const now = Date.now()
      const at = Math.max(now, next)
      next = at + APART
      if (at > now) setTimeout(() => paid(id), at - now)
      else paid(id)
    }
    owed = owed.filter((each) => each.frame > frame)
  }

  /** Sends the latest picture to each watcher that has none in flight
   * and has not seen it. */
  const offer = () => {
    if (!latest) return
    for (const [watch, watcher] of watchers) {
      if (watcher.flying !== undefined || watcher.seen >= latest.frame) continue
      watcher.flying = watcher.seen = latest.frame
      say(watch, latest)
    }
  }

  /** Takes a frame of Chromium's as the latest picture. */
  const take = (data: string, size: { width: number; height: number }) => {
    cast = data
    latest = { kind: "frame", frame: ++count, data, ...size }
    offer()
    rest()
  }

  /** The page as it is now, at the watchers' scale. A page that shows a
   * dialog pictures nothing until it is answered.
   *
   * Taking it makes Chromium send frames of its own: the page as the
   * picture had it, without its scroll bars, then as it was. So from
   * then until the frame it had before comes again, or `ECHO` after the
   * picture, a frame is held back; one still held then was the page's
   * own, and is taken. */
  const sharpened = async () => {
    if (echo || !sharp || !latest || dialogs.current()) return
    echo = {}
    const { frame, width, height } = latest
    try {
      const { data } = await session.send("Page.captureScreenshot", {
        format: "jpeg",
        quality: SHARP,
        optimizeForSpeed: true,
      })
      if (over || count !== frame) return
      latest = { kind: "frame", frame: ++count, data, width, height }
      offer()
    } catch {
      // A tab that closed, or went elsewhere: its next frame says.
    } finally {
      if (echo) echo.ends = setTimeout(echoed, ECHO)
    }
  }
  const echoed = () => {
    const held = echo?.held
    clearTimeout(echo?.ends)
    echo = undefined
    if (held && !over) take(...held)
  }
  /** Once the page was still for `STILL`: its title is read again, as
   * the browser tells of none a script set, and its sharp picture
   * taken. */
  const rest = () => {
    clearTimeout(resting)
    resting = setTimeout(() => {
      look()
      void sharpened()
    }, STILL)
  }
  const look = () =>
    void session.send("Target.getTargetInfo").then(
      ({ targetInfo }) => over || placed(targetInfo),
      () => {}
    )

  type Cast = Parameters<
    Parameters<typeof session.on<"Page.screencastFrame">>[1]
  >[0]
  const framed = ({ data, sessionId, metadata }: Cast) => {
    const size = {
      width: Math.round(metadata.deviceWidth),
      height: Math.round(metadata.deviceHeight),
    }
    // The page as it was laid out before, pictured under its new size:
    // it is shown to no one, and the page is pictured again.
    if (stale(data, size) && staled++ < STALE) {
      paid(sessionId)
      setTimeout(recast, APART)
      return
    }
    staled = 0
    // The same frame again is no news, and ends a sharp picture's echo.
    if (data === cast) {
      if (echo) echo.held = undefined
      if (echo?.ends) echoed()
      return paid(sessionId)
    }
    if (echo) {
      echo.held = [data, size]
      return paid(sessionId)
    }
    owed.push({ frame: count + 1, id: sessionId })
    take(data, size)
  }

  /** Where the page is, and where its history goes from there, as the
   * browser has them, which asks the page nothing: it tells of each
   * address the page goes to. One reading of the history at a time. */
  const { targetInfo: own } = await session.send("Target.getTargetInfo")
  let at: Place = { url: "", title: "" }
  const tell = (now: Place) => {
    if (over || same(now, at)) return
    at = now
    all({ kind: "page", ...at })
  }
  let reading = Promise.resolve()
  let unread = false
  const placed = (info: { url: string; title: string }) => {
    // The address at once, in its order with the rest of the news, and
    // where the history goes once Chromium answered: read again for a new
    // address, a load that failed, a page that landed, or where the last
    // reading failed, not for a new title or a still page alone. Chromium
    // says the address before the page is there: till it landed, the
    // history is the last page's, or none can be read (#3954).
    const title = info.title === "about:blank" ? "" : info.title
    const why = failed(info.url)
    if (info.url !== at.url || why !== at.failed) unread = true
    tell({ ...at, url: info.url, title, failed: why })
    if (!unread) return
    unread = false
    reading = reading
      .then(async () => {
        const history = await session.send("Page.getNavigationHistory")
        tell({ ...at, ...goesFrom(history) })
      })
      .catch(() => void (unread = true))
  }
  const landed = () => {
    unread = true
    look()
  }
  placed(own)
  await reading
  const changed = ({ targetInfo }: { targetInfo: typeof own }) => {
    if (targetInfo.targetId === own.targetId) placed(targetInfo)
  }
  session.on("Page.screencastFrame", framed)
  session.on("Target.targetInfoChanged", changed)
  await session.send("Target.setDiscoverTargets", { discover: true })
  // A frame is the page's own size, whatever its layout.
  const casting = () =>
    session.send("Page.startScreencast", {
      format: "jpeg",
      quality: MOVING,
      maxWidth: EDGE,
      maxHeight: EDGE,
    })
  await casting()
  // The page's dialog, as it opens and is answered: the Person answers
  // it over the picture, which shows none (#3502).
  const unhear = dialogs.changed(() => all(stated(driver())))
  // A page that landed while this started had no one to say so to.
  landed()

  /** Starts the screencast again, which pictures the page at once. */
  function recast() {
    if (over) return
    // What Chromium waited for an ack of went with the old screencast.
    owed = []
    // Both at once, in this order: the browser takes them so, and a
    // stop that comes after stops this one too.
    quiet(session.send("Page.stopScreencast"))
    quiet(casting())
  }

  const stop = () => {
    over = true
    clearTimeout(resting)
    clearTimeout(echo?.ends)
    unhear()
    session.off("Page.screencastFrame", framed)
    session.off("Target.targetInfoChanged", changed)
    quiet(session.send("Page.stopScreencast"))
    quiet(session.send("Target.setDiscoverTargets", { discover: false }))
  }

  return {
    add: (watch) => {
      watchers.set(watch, { flying: undefined, seen: 0 })
      say(watch, { kind: "page", ...at })
      say(watch, stated(driver()))
      if (typing() || shape !== "default") say(watch, shaped())
      offer()
    },
    ack: (watch, frame) => {
      const watcher = watchers.get(watch)
      if (watcher?.flying !== frame) return
      watcher.flying = undefined
      pay(frame)
      offer()
    },
    remove: (watch) => {
      watchers.delete(watch)
      // What it had in flight holds Chromium up no more.
      pay(count)
      if (watchers.size) return false
      stop()
      return true
    },
    sharpen: (scale) => {
      sharp = scale > 1
      rest()
    },
    again: recast,
    landed,
    titled: look,
    drive: (driver) => all(stated(driver)),
    typing: (on) => all({ kind: "typing", on }),
    pointer: (now) => {
      if (now === shape) return
      shape = now
      all(shaped())
    },
    end: () => {
      all({ kind: "ended", why: "closed" })
      watchers.clear()
      stop()
    },
  }
}
