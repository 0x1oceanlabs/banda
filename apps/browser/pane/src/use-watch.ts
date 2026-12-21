/**
 * A machine's tab drawn in a Pane (ADR 0132, decision 6): the hook that
 * holds its watch (`Watching`) while the Pane shows it. It hears its
 * Tile's Configure for whether anyone sees the tab and how large its
 * place is, and draws each frame into an image itself, outside React:
 * the Pane is drawn again only as what the watch tells changes, or the
 * picture's place does, never for a frame. What the Person does over
 * the picture goes to the tab under that watch (`Acts`), and what they
 * copy there comes to this device's clipboard.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { Input } from "@banda/contract/browser"
import { holdFor } from "@banda/ui/hooks/use-hold"
import { phoneForm } from "@banda/ui/hooks/use-phone"
import { copyText } from "@banda/ui/lib/clipboard"
import { tileOf } from "@banda/ui/lib/tile"
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react"
import { Acts } from "./acting"
import { give } from "./given"
import { readMachineTabs } from "./machine-tabs"
import { overThere } from "./tabs"
import { threadOf } from "./threads"
import {
  type Fit,
  fit,
  type Frame,
  NOT_YET,
  type Size,
  type Told,
  Watching,
} from "./watching"

/** How long an act waits for its watch's id, in steps of `WAIT` ms. */
const WAIT = 50
const WAITS = 40

const sameFit = (a: Fit | null, b: Fit | null) =>
  a === b ||
  (a !== null &&
    b !== null &&
    a.left === b.left &&
    a.top === b.top &&
    a.width === b.width &&
    a.height === b.height)

/** The frame drawn last of each machine's tab, by its Project and id, for
 * the latest few: a tab shown again draws it at once while its watch gets
 * its first, and never says it is getting the page (#4696). While the tab
 * is not shown, `held` is that picture: an image takes a frame at once
 * only while the browser has it, and it frees one no image holds, as it
 * likes (#4784). */
const lastFrames = new Map<string, { frame: Frame; held?: HTMLImageElement }>()
const KEPT_FRAMES = 8
/** How long a kept frame shows with no fresh one, in ms: then the tab
 * says it is getting the page, as the Person's acts wait for it. */
const KEPT_FOR = 1000

const keyOf = (project: ProjectId, tab: number) => `${project} ${tab}`
const srcOf = (frame: Frame) => `data:image/jpeg;base64,${frame.data}`

function keepFrame(key: string, frame: Frame): void {
  lastFrames.delete(key)
  lastFrames.set(key, { frame })
  if (lastFrames.size > KEPT_FRAMES)
    lastFrames.delete(lastFrames.keys().next().value!)
}

/** Holds the picture of `key`'s kept frame, as its watch ends. */
function holdFrame(key: string): void {
  const last = lastFrames.get(key)
  if (!last) return
  last.held = new Image()
  last.held.src = srcOf(last.frame)
}

/** What a watch told, and where its picture is. */
type Seen = { told: Told; fit: Fit | null }
type Kept = Seen & { tab: number | undefined }
const FRESH: Seen = { told: NOT_YET, fit: null }

export type Watch = {
  told: Told
  /** Where the picture is in its place; none before the first frame. */
  fit: Fit | null
  /** The place the tab shows in: its size is the Pane's page area. */
  place: (element: HTMLElement | null) => void
  /** The image the frames are drawn into. */
  picture: (element: HTMLImageElement | null) => void
  /** What the Person did in the page, in order: sent under this watch,
   * and dropped while the tab shows no picture. */
  did: (...inputs: Input[]) => void
  /** Whether the tab's history goes nowhere `to`, as the watch says
   * (#3479): not known is somewhere. */
  nowhere: (to: string) => boolean
  /** Answers what the page waits for: its dialog (#3502) or its file
   * chooser (#3559), refused when it is no longer open; or drops files
   * on it (#3610). Sent at once, apart from `did`'s, so its refusal is
   * heard. */
  answer: (answer: Input) => Promise<void>
  /** Gives files of the Person's device to the tab's pages (#3618):
   * answers their jobs, by which an input gives the page them. */
  give: (files: readonly File[], signal?: AbortSignal) => Promise<string[]>
  /** The device's file picker is open over the tab, or no more (#3678).
   * A phone's covers the window, which then reads hidden: the watch goes
   * on meanwhile, as the page's chooser is cancelled with its last one. */
  picking: (picker: Picker) => void
}

/** The device's file picker: one `closed` counts until the tab shows
 * again, and none does once the page's chooser is gone. */
export type Picker = "open" | "closed" | null

/** Watches the machine's tab `tab` of `project` on its machine, `engine`,
 * while this is drawn and its Tile shows; none of it for no tab. `id` is
 * the Pane's tab that does. */
export function useWatch(
  engine: Engine,
  project: ProjectId,
  tab: number | undefined,
  id: string
): Watch {
  // What the watch of `tab` told and where its picture is: another
  // tab's is not this one's.
  const [kept, setKept] = useState<Kept>({ tab, ...FRESH })
  const { told, fit: drawn } = kept.tab === tab ? kept : FRESH
  // Over there, and not only refused to this device: the Pane keeps none
  // of it running (`PaneKind.running`).
  const over = told.phase === "closed" || told.phase === "stopped"
  useEffect(() => {
    if (over) overThere(id)
  }, [over, id])
  const change = useCallback(
    (to: (was: Seen) => Seen) =>
      setKept((was) => {
        const mine = was.tab === tab ? was : FRESH
        const next = to(mine)
        return next === mine && was.tab === tab ? was : { ...next, tab }
      }),
    [tab]
  )
  const box = useRef<HTMLElement | null>(null)
  const image = useRef<HTMLImageElement | null>(null)
  /** The size of the page in the frame drawn last. */
  const page = useRef<Size | null>(null)
  const watching = useRef<Watching | null>(null)
  const acts = useRef<Acts | null>(null)
  const picker = useRef<Picker>(null)

  const refit = useCallback(() => {
    const at = box.current
    const next =
      at && page.current
        ? fit(page.current, { width: at.clientWidth, height: at.clientHeight })
        : null
    change((was) => (sameFit(was.fit, next) ? was : { ...was, fit: next }))
  }, [change])

  /** Tells the watch whether its place shows, and how large it is. */
  const look = useCallback(() => {
    const at = box.current
    if (!at || !watching.current) return
    const { state, scale } = tileOf(at).now()
    // Moving, it measures nothing (ADR 0088, decision 4).
    if (state === "moving") return
    if (state === "hidden" && picker.current) return
    if (picker.current === "closed") picker.current = null
    const width = Math.round(at.clientWidth)
    const height = Math.round(at.clientHeight)
    if (state === "hidden" || !width || !height)
      return watching.current.hidden()
    watching.current.shown({ width, height, scale, phone: phoneForm() })
    refit()
  }, [refit])

  // A tab shown again draws the frame drawn last of it before the window
  // paints, while its watch gets its first, which takes its place. Only
  // one the image has decoded at once: never another tab's picture in
  // its place.
  useLayoutEffect(() => {
    const last =
      tab === undefined ? undefined : lastFrames.get(keyOf(project, tab))?.frame
    const into = image.current
    page.current = null
    if (last && into) {
      into.src = srcOf(last)
      if (into.complete && into.naturalWidth > 0)
        page.current = { width: last.width, height: last.height }
    }
    refit()
  }, [project, tab, refit])

  useEffect(() => {
    if (tab === undefined) return
    const key = keyOf(project, tab)
    const draw = async (frame: Frame) => {
      const into = image.current
      if (!into) return
      keepFrame(key, frame)
      into.src = srcOf(frame)
      await into.decode()
      // Another tab shows meanwhile: its picture is not this one's.
      if (watching.current !== one) return
      const { width, height } = frame
      if (page.current?.width !== width || page.current.height !== height) {
        page.current = { width, height }
        refit()
      }
    }
    const one = new Watching({
      open: (looks, hear, ended) =>
        engine.stream(
          project,
          "browser.watch",
          { tab, ...looks },
          hear,
          (refusal, error) =>
            ended(
              refusal ?? (error && { code: "internal", message: error.message })
            )
        ),
      ack: (watch, frame) => {
        // A tab gone meanwhile says so on the stream.
        engine
          .call("browser.watched", { tab, watch, frame }, { project })
          .catch(() => {})
      },
      draw,
      copied: (text) => void copyText(text).catch(() => {}),
      tell: (now) => {
        // The rows that offer the tab hear it went.
        if (now.phase !== "getting" && now.phase !== "live") {
          void readMachineTabs(engine, project)
          lastFrames.delete(key)
        }
        change((was) => ({ ...was, told: now }))
      },
      turnOf: (agent) => threadOf(agent)?.listed.began,
      later: (run, ms) => {
        const timer = setTimeout(run, ms)
        return () => clearTimeout(timer)
      },
    })
    watching.current = one
    // A kept picture with no fresh one for long says the page is coming.
    const stale = page.current
      ? setTimeout(() => {
          if (one.told.phase !== "getting") return
          page.current = null
          refit()
        }, KEPT_FOR)
      : undefined
    const sending = new Acts(async (inputs) => {
      // A watch that began for a new size has no id until its first
      // frame: what the Person typed meanwhile waits for it. One that
      // ended acts no more.
      for (let waited = 0; waited < WAITS && one.watch === undefined; waited++)
        await new Promise((go) => setTimeout(go, WAIT))
      const watch = one.watch
      if (watch !== undefined)
        await engine.call("browser.input", { tab, watch, inputs }, { project })
    })
    acts.current = sending
    look()
    const at = box.current
    const stop = at ? tileOf(at).watch(look) : undefined
    return () => {
      clearTimeout(stale)
      stop?.()
      one.hidden()
      holdFrame(key)
      sending.drop()
      if (watching.current === one) watching.current = null
      if (acts.current === sending) acts.current = null
    }
  }, [engine, project, tab, look, refit, change])

  // Its place may change with no Configure, as the tabs go to the left:
  // asked as the Pane is drawn, which a frame never does.
  useEffect(look)

  return {
    told,
    fit: drawn,
    nowhere: (to) => (to === "back" || to === "forward") && told[to] === false,
    place: useCallback((element: HTMLElement | null) => {
      box.current = element
    }, []),
    picture: useCallback((element: HTMLImageElement | null) => {
      image.current = element
    }, []),
    answer: useCallback(
      async (answer: Input) => {
        const watch = watching.current?.watch
        if (tab === undefined || watch === undefined)
          throw new Error("This tab is not shown here any more.")
        await engine.call(
          "browser.input",
          { tab, watch, inputs: [answer] },
          { project }
        )
      },
      [engine, project, tab]
    ),
    give: useCallback(
      async (files: readonly File[], signal?: AbortSignal) => {
        if (tab === undefined)
          throw new Error("This tab is not shown here any more.")
        return holdFor(() => give(engine, project, tab, files, signal))
      },
      [engine, project, tab]
    ),
    picking: useCallback(
      (now: Picker) => {
        picker.current = now
        look()
      },
      [look]
    ),
    did: useCallback((...inputs: Input[]) => {
      const phase = watching.current?.told.phase
      if (phase === "live") acts.current?.did(...inputs)
    }, []),
  }
}
