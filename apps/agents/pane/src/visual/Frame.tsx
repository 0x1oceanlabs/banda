/**
 * The Frame (ADR 0062, decision 7; ADR 0091, decision 6): a page apart
 * from Banda in a sandboxed frame, wearing the look and following it, as
 * tall as the page says it is, its links and its keys passed on as the
 * MCP Apps words say (ADR 0037, decisions 4 and 5). A Visual's entry, its
 * preview and its Pane draw it; an MCP App's `ui://` page will too.
 *
 * The engine of the machine that keeps it serves its page, dressed for
 * the frame (ADR 0106, decision 6): it gives a token for the page, asked
 * for through the Pane's session as the frame comes near, and the
 * device's address for the page names it.
 */
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react"
import { ChartLineIcon } from "lucide-react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Fit, VisualId } from "@banda/contract/agents"
import {
  type Mint,
  tokenUrl,
  useMinted,
  useRestarts,
} from "@banda/ui/hooks/use-file-url"
import { saidByAPage } from "@banda/ui/lib/keys"
import { onThemeChange } from "@banda/ui/lib/look"
import {
  heard,
  heightAt,
  lookedAt,
  lookMessage,
  SANDBOX,
  type VisualLook,
  visualLook,
} from "./visual-frame"

/** A Visual as its Thread keeps it, and as its Pane's args. The frame
 * has an origin of its own and no `allow-same-origin`, so the page runs
 * its scripts and nothing of Banda's; what it says is heard only from its
 * own frame. */
export type VisualArgs = {
  visual: VisualId
  title: string
  /** How tall the Agent said it is, till the page says. */
  height: number
  /** How tall the window found it at several widths, before it loads. */
  heights: Fit[]
}

/** Where a Visual's Project is, and what its frame asks of its Pane. */
export type VisualPlace = {
  /** The Pane's session: the engine of the machine that keeps the page. */
  engine: Engine
  project: ProjectId
  /** That machine, by its name in `hosts.toml`; none for this one. */
  host?: string
  /** Opens a web address on this device, through the router (ADR 0106,
   * law 2). */
  openLink: (url: string) => void
}

/** How far from showing a frame of another machine's asks for its page. */
const NEAR = "800px"

/**
 * Where the frame under `near` loads the page from, with its first look,
 * dressed by its engine. It is asked for once the frame comes near
 * showing, since its token lasts an hour and a long Thread's far Visuals
 * may load later than that, and again before that hour ends and as its
 * engine restarts (`useMinted`). Undefined till then and while its engine
 * answers, which waits while that machine is away, as a read may; null
 * when it gives none, as an engine older than the method, and where this
 * device makes no address; false where that engine is older than the
 * dress.
 */
function useAddress(
  { engine, project }: VisualPlace,
  visual: VisualId,
  near: React.RefObject<HTMLElement | null>,
  attempt: number
): string | null | false | undefined {
  // With nothing to watch it come near, as in tests, it is near at once.
  const [isNear, setNear] = useState(
    () => typeof IntersectionObserver === "undefined"
  )
  useEffect(() => {
    const own = near.current
    if (!own || isNear) return
    const watch = new IntersectionObserver(
      (seen) => {
        if (!seen.some((one) => one.isIntersecting)) return
        watch.disconnect()
        setNear(true)
      },
      { rootMargin: NEAR }
    )
    watch.observe(own)
    return () => watch.disconnect()
  }, [near, isNear])
  const restarts = useRestarts(engine)
  // The first look goes with the address; once the page is loaded, each
  // new one is posted, so it repaints without loading again.
  const mint = useMemo<Mint<string | false>>(
    () => (id) =>
      engine
        .call(
          "agents.visual_link",
          { visual: id as VisualId, dressed: true },
          { project }
        )
        .then(({ token, dressed }) => {
          if (dressed !== true) return false
          const url = tokenUrl(engine, token, "page")
          return url && lookedAt(url, lookNow())
        }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- made again on purpose
    [engine, project, restarts, attempt]
  )
  const address = useMinted(mint, isNear ? visual : null)
  return isNear ? address : undefined
}

/** The look the window shows now. */
function lookNow(): VisualLook {
  const root = document.documentElement
  const style = getComputedStyle(root)
  return visualLook(
    (token) => style.getPropertyValue(token),
    root.classList.contains("dark")
  )
}

/** The page in its frame, as wide as its place and as tall as the page,
 * at `zoom`: laid out that much narrower, then drawn that much larger, as
 * a browser zooms. */
export function VisualFrame({
  place,
  visual,
  title,
  height,
  heights,
  zoom = 1,
  className,
}: VisualArgs & { place: VisualPlace; zoom?: number; className?: string }) {
  const frame = useRef<HTMLIFrameElement>(null)
  const held = useRef<HTMLDivElement>(null)
  const [fits, setFits] = useState<number>()
  /** How tall the frame is till its page says. */
  const [guess, setGuess] = useState(height)
  const [attempt, setAttempt] = useState(0)
  const link = useAddress(place, visual, held, attempt)
  const [failed, setFailed] = useState<string>()
  const address = link && link === failed ? null : link
  const retried = useRef(false)
  useLayoutEffect(() => {
    retried.current = false
  }, [visual, place.engine, place.project])
  const openLink = useRef(place.openLink)
  useLayoutEffect(() => {
    openLink.current = place.openLink
  })

  // Till the page says its height, the frame takes the one the window
  // found for its width, from its first paint.
  useLayoutEffect(() => {
    const own = frame.current
    if (!own || heights.length === 0 || fits !== undefined) return
    const fit = () => setGuess(heightAt(heights, own.clientWidth, height))
    fit()
    const watch = new ResizeObserver(fit)
    watch.observe(own)
    return () => watch.disconnect()
    // Its frame comes with its address, for another machine's.
  }, [heights, height, fits, address])

  useLayoutEffect(() => {
    const own = frame.current
    if (!own || !address) return
    const post = () =>
      own.contentWindow?.postMessage(lookMessage(lookNow()), "*")
    const stop = onThemeChange(post)

    // Even a 404 fires load in a sandboxed frame. A dressed page also
    // reports its height, sometimes before load. Allow the message to
    // arrive before asking for one fresh link. Never time the transfer.
    let answered = false
    let timer: ReturnType<typeof setTimeout> | undefined
    const loaded = () => {
      post()
      if (answered) return
      timer = setTimeout(() => {
        if (retried.current) return setFailed(address)
        retried.current = true
        setAttempt((n) => n + 1)
      }, 1500)
    }
    const listen = (event: MessageEvent) => {
      if (event.source !== own.contentWindow) return
      const said = heard(event.data)
      if (!said) return
      if (said.kind === "size") {
        answered = true
        clearTimeout(timer)
        retried.current = false
        return setFits(said.height)
      }
      // Keys still work after the click's transient activation expires.
      if (document.activeElement !== own) return
      if (said.kind === "link") {
        if (navigator.userActivation.isActive) openLink.current(said.url)
      }
      // A key the page left goes on from its frame, as one pressed on it,
      // but as the page's: it runs nothing that acts as the Person.
      else
        own.dispatchEvent(
          saidByAPage(
            new KeyboardEvent("keydown", {
              ...said.key,
              bubbles: true,
              cancelable: true,
            })
          )
        )
    }
    own.addEventListener("load", loaded, { once: true })
    window.addEventListener("message", listen)
    return () => {
      clearTimeout(timer)
      stop()
      own.removeEventListener("load", loaded)
      window.removeEventListener("message", listen)
    }
  }, [address])

  const tall = fits ?? guess
  // Its machine's engine gave no page for it, or one older than the dress.
  if (address === null || address === false)
    return (
      <p className="flex items-center gap-2 text-ui text-muted-foreground">
        <ChartLineIcon className="size-4 shrink-0" />
        <span className="min-w-0 truncate">
          {address === false
            ? `${place.host ?? "This machine"} runs an older Banda: update it to show this Visual.`
            : `${place.host ?? "This machine"} gave no page for this Visual.`}
        </span>
      </p>
    )
  // Till its address is known, its place is held at its height.
  if (address === undefined)
    return (
      <div ref={held} className={className} style={{ height: tall * zoom }} />
    )
  return (
    <div ref={held} className={className} style={{ height: tall * zoom }}>
      <iframe
        key={address}
        ref={frame}
        src={address}
        title={title}
        sandbox={SANDBOX}
        loading="lazy"
        style={{
          width: `${100 / zoom}%`,
          height: tall,
          transform: `scale(${zoom})`,
        }}
        // The frame's scheme is the window's, as the page's is, so it
        // stays clear over the Thread.
        className="block origin-top-left border-0 bg-transparent [color-scheme:light] dark:[color-scheme:dark]"
      />
    </div>
  )
}
