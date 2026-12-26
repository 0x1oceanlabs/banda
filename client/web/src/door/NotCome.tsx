/**
 * What a browser shows in the window's place where the window did not come
 * (#2241): its code has not arrived, or the machine that served the page
 * does not answer it, or does not let it in. The Person reads which, with
 * a way on; what comes late takes the card's place.
 */
import { type ReactNode, useEffect, useRef, useState } from "react"
import { type Engine, PING, Refused } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import { Spinner } from "@banda/ui/components/spinner"
import { useAct } from "@banda/ui/hooks/use-act"
import { within } from "@banda/ui/lib/within"
import { ANSWERS_IN, machineAtDoor } from "../boot/browser"
import { servedAgain, waits } from "../safe/starts"
import { DoorCard } from "./DoorCard"

/** How long the window may take to come before the page says so, in ms. */
const COMES_IN = 15_000

/** The same once the machine said why not: `atDoor`, which shows a card of
 * its own for another machine's key, goes first, and may ask that machine
 * its name for 5 s before. */
const REFUSED_IN = 6_000

/** Runs `say` once the window has not come in `ms` in sight of the
 * Person: a phone stops a page out of sight, which then waits anew. Gives
 * back what ends the wait, as an effect does. */
export function notComeIn(say: () => void, ms = COMES_IN): () => void {
  let over: ReturnType<typeof setTimeout> | undefined
  const seen = () => {
    clearTimeout(over)
    if (!document.hidden) over = setTimeout(say, ms)
  }
  seen()
  document.addEventListener("visibilitychange", seen)
  return () => {
    clearTimeout(over)
    document.removeEventListener("visibilitychange", seen)
  }
}

/** A file of the page that did not arrive, as each browser says it of an
 * `import()`, and Vite of its styles; any other error is one the page's
 * own code met, which says what it is. */
const NOT_HERE =
  /dynamically imported module|module script|JavaScript MIME type|Unable to preload/

/** How long a file asked for anew may take, in ms. */
const ASKS_IN = 10_000

/** The page's files that did not arrive, as their elements said and
 * as the browser's timing said before it was cleared. */
const missed = new Set<string>()

/** Hears which of the page's files do not arrive by an element: a module
 * Vite asks for ahead by a link, and a stylesheet; and keeps those the
 * browser's timing says as it is full, 250 entries, which it then clears
 * to read the next. Gives back what stops. */
export function hearMissing(
  on: EventTarget = window,
  timing: Performance = performance
): () => void {
  // An element's error does not bubble: it is heard on its way down.
  const heard = ({ target }: Event) => {
    if (target instanceof HTMLLinkElement) missed.add(target.href)
    else if (target instanceof HTMLScriptElement) missed.add(target.src)
  }
  const full = () => {
    for (const name of timedMissing(timing)) if (ours(name)) missed.add(name)
    timing.clearResourceTimings()
  }
  on.addEventListener("error", heard, true)
  timing.addEventListener("resourcetimingbufferfull", full)
  return () => {
    on.removeEventListener("error", heard, true)
    timing.removeEventListener("resourcetimingbufferfull", full)
  }
}

/** The files the browser's timing says got nothing or an error status. A
 * browser that says no status, as WebKit, says an empty body. */
function timedMissing(timing = performance): string[] {
  return (
    timing.getEntriesByType("resource") as (PerformanceResourceTiming & {
      responseStatus?: number
    })[]
  )
    .filter(
      ({ responseStatus = 0, decodedBodySize }) =>
        responseStatus >= 400 || decodedBodySize === 0
    )
    .map(({ name }) => name)
}

/** The page's own scripts and stylesheets that did not arrive: as their
 * elements said, as the error `said` names one, and as the browser's
 * timing says of each, a module imported with no element and what loaded
 * before the page heard. */
export function missing(said = ""): string[] {
  const named = said.match(/https?:\/\/[^\s"')]+/g) ?? []
  return [...new Set([...missed, ...named, ...timedMissing()])].filter(ours)
}

/** Whether `href` is a script or a stylesheet of the page's own. */
function ours(href: string): boolean {
  try {
    const at = new URL(href)
    return at.origin === location.origin && /\.(js|css)$/.test(at.pathname)
  } catch {
    return false
  }
}

/** Asks anew for each file that did not arrive, as `said` failed. WebKit
 * keeps a load that failed for the tab, and gives it again to the page
 * loaded again, until the page itself has fetched that file anew (#4134). */
const askAnew = (said: string) =>
  Promise.allSettled(
    missing(said).map((href) =>
      fetch(href, { cache: "reload", signal: within(ASKS_IN) })
    )
  )

/** Whether the engine the page reached says anything in `ANSWERS_IN`,
 * over the connection it holds: heard just now, or to a light read sent
 * once. A refusal or a goodbye is an answer too. */
async function answersNow(engine: Engine): Promise<boolean> {
  const { state } = engine.status
  if (state === "refused") return true
  if (state !== "open") return false
  if (Date.now() - (engine.heard ?? 0) < PING.quiet) return true
  const asked = engine.call("sharing.state", {}, { once: true }).then(
    () => true,
    (error: unknown) => error instanceof Refused && !error.unsent
  )
  return Promise.race([
    asked,
    new Promise<false>((done) => setTimeout(done, ANSWERS_IN, false)),
  ])
}

/** The window did not come: its code is on its way still, or it `failed`,
 * as a file that did not arrive or by an error of its own. `engine`: the
 * one the page reached, where it has, as Try again is pressed. */
export function NotCome({
  failed,
  engine,
}: {
  failed?: unknown
  engine?: () => Engine | undefined
}) {
  if (failed === undefined)
    return (
      <Says stands="loading" title="Still loading" engine={engine}>
        This is taking longer than usual. The page opens by itself once
        everything has arrived.
      </Says>
    )
  const notHere = NOT_HERE.test(String(failed))
  return (
    <Says
      stands={notHere ? "no-code" : "failed"}
      title="Banda didn't load"
      engine={engine}
      first={notHere ? () => askAnew(String(failed)) : undefined}
    >
      {notHere ? (
        "Part of this page has not arrived. Check your connection, then try again."
      ) : (
        <span className="line-clamp-3">{String(failed)}</span>
      )}
    </Says>
  )
}

/** The card of a machine that has not let the page in, once the page
 * waited long enough for it; nothing before. `refused`: it said why not;
 * `answers`: it let the page in, and what it says first is on its way. */
export function NoAnswer({
  refused,
  answers,
  engine,
}: {
  refused: string | undefined
  answers: boolean
  engine: Engine
}) {
  const answered = refused !== undefined
  // What the page waited long enough for: a word, or to be let in after it.
  const [long, setLong] = useState<"word" | "let-in">()
  useEffect(waits, [])
  useEffect(
    () =>
      answered
        ? notComeIn(() => setLong("let-in"), REFUSED_IN)
        : notComeIn(() => setLong("word")),
    [answered]
  )
  if (!long) return null
  if (answers) return <NotCome engine={() => engine} />
  return answered && long === "let-in" ? (
    <Says stands="refused" title="Not let in">
      {refused}
    </Says>
  ) : (
    <Says stands="no-answer" title="No answer">
      This page keeps asking. Check that the computer Banda runs on is awake,
      and that this device can reach it.
    </Says>
  )
}

function Says({
  stands,
  title,
  engine,
  first,
  children,
}: {
  stands: string
  title: string
  engine?: () => Engine | undefined
  /** What is done before the page loads again, where a Banda answers. */
  first?: () => Promise<unknown>
  children: ReactNode
}) {
  const { busy, act } = useAct()
  // What came late may have taken the card's place as it asks.
  const shown = useRef(false)
  useEffect(() => {
    shown.current = true
    return () => void (shown.current = false)
  }, [])
  // Loaded again where no Banda answers, the page would be an error's of
  // the browser or of a proxy, which asks no more: this one stays. The
  // engine's own connection says so first: a question to the door would
  // wait behind the window's code where every connection to the machine
  // carries a file that hangs.
  const again = async () => {
    const reached = engine?.()
    const answers =
      (reached && (await answersNow(reached))) || (await machineAtDoor())
    if (!answers) return
    // One that does not come, or that this browser cannot ask for, as an
    // older Safari, still loads the page: no try is held up by a file.
    await Promise.resolve()
      .then(first)
      .catch(() => {})
    if (shown.current) servedAgain()
  }
  return (
    <DoorCard machine={undefined} stands={stands}>
      <div role="status" className="flex flex-col gap-1">
        <p className="text-title font-semibold">{title}</p>
        <p className="text-pretty break-words text-muted-foreground">
          {children}
        </p>
      </div>
      <Button disabled={busy} onClick={() => void act(again)}>
        {busy && <Spinner />}
        Try again
      </Button>
    </DoorCard>
  )
}
