/**
 * A machine's tab drawn in a Pane (ADR 0132, decision 6): the hook that
 * holds its watch (`Watching`) while the Pane shows it. It hears its
 * Tile's Configure for whether anyone sees the tab and how large its
 * place is, and draws each frame into an image itself, outside React:
 * the Pane is drawn again only as what the watch tells changes, or the
 * picture's place does, never for a frame.
 */
import type { Engine, ProjectId } from "@banda/contract"
import { phoneForm } from "@banda/ui/hooks/use-phone"
import { tileOf } from "@banda/ui/lib/tile"
import { useCallback, useEffect, useRef, useState } from "react"
import { readMachineTabs } from "./machine-tabs"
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

const sameFit = (a: Fit | null, b: Fit | null) =>
  a === b ||
  (a !== null &&
    b !== null &&
    a.left === b.left &&
    a.top === b.top &&
    a.width === b.width &&
    a.height === b.height)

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
}

/** Watches the machine's tab `tab` of `project` on its machine, `engine`,
 * while this is drawn and its Tile shows; none of it for no tab. */
export function useWatch(
  engine: Engine,
  project: ProjectId,
  tab: number | undefined
): Watch {
  // What the watch of `tab` told and where its picture is: another
  // tab's is not this one's.
  const [kept, setKept] = useState<Kept>({ tab, ...FRESH })
  const { told, fit: drawn } = kept.tab === tab ? kept : FRESH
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
    const width = Math.round(at.clientWidth)
    const height = Math.round(at.clientHeight)
    if (state === "hidden" || !width || !height)
      return watching.current.hidden()
    watching.current.shown({ width, height, scale, phone: phoneForm() })
    refit()
  }, [refit])

  useEffect(() => {
    if (tab === undefined) return
    page.current = null
    const draw = async (frame: Frame) => {
      const into = image.current
      if (!into) return
      into.src = `data:image/jpeg;base64,${frame.data}`
      await into.decode()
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
      tell: (now) => {
        // The rows that offer the tab hear it went.
        if (now.phase !== "getting" && now.phase !== "live")
          void readMachineTabs(engine, project)
        change((was) => ({ ...was, told: now }))
      },
      turnOf: (agent) => threadOf(agent)?.listed.began,
      later: (run, ms) => {
        const timer = setTimeout(run, ms)
        return () => clearTimeout(timer)
      },
    })
    watching.current = one
    look()
    const at = box.current
    const stop = at ? tileOf(at).watch(look) : undefined
    return () => {
      stop?.()
      one.hidden()
      if (watching.current === one) watching.current = null
    }
  }, [engine, project, tab, look, refit, change])

  // Its place may change with no Configure, as the tabs go to the left:
  // asked as the Pane is drawn, which a frame never does.
  useEffect(look)

  return {
    told,
    fit: drawn,
    place: useCallback((element: HTMLElement | null) => {
      box.current = element
    }, []),
    picture: useCallback((element: HTMLImageElement | null) => {
      image.current = element
    }, []),
  }
}
