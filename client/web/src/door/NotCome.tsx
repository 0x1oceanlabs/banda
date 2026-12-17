/**
 * What a browser shows in the window's place where the window did not come
 * (#2241): its code has not arrived, or the machine that served the page
 * does not answer it, or does not let it in. The Person reads which, with
 * a way on; what comes late takes the card's place.
 */
import { type ReactNode, useEffect, useRef, useState } from "react"
import { Button } from "@banda/ui/components/button"
import { Spinner } from "@banda/ui/components/spinner"
import { useAct } from "@banda/ui/hooks/use-act"
import { machineAtDoor } from "../boot/browser"
import { servedAgain, waits } from "../safe/starts"
import { DoorCard } from "./DoorCard"

/** How long the window may take to come before the page says so, in ms. */
const COMES_IN = 15_000

/** The same once the machine said why not: `atDoor`, which shows a card of
 * its own for another machine's key, goes first, and may ask that machine
 * its name for 5 s before. */
const REFUSED_IN = 6_000

/** Runs `say` once the window has not come `within` ms in sight of the
 * Person: a phone stops a page out of sight, which then waits anew. Gives
 * back what ends the wait, as an effect does. */
export function notComeIn(say: () => void, within = COMES_IN): () => void {
  let over: ReturnType<typeof setTimeout> | undefined
  const seen = () => {
    clearTimeout(over)
    if (!document.hidden) over = setTimeout(say, within)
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

/** The window did not come: its code is on its way still, or it `failed`,
 * as a file that did not arrive or by an error of its own. */
export function NotCome({ failed }: { failed?: unknown }) {
  if (failed === undefined)
    return (
      <Says stands="loading" title="Still loading">
        This is taking longer than usual. The page opens by itself once
        everything has arrived.
      </Says>
    )
  const missing = NOT_HERE.test(String(failed))
  return (
    <Says stands={missing ? "no-code" : "failed"} title="Banda didn't load">
      {missing ? (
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
}: {
  refused: string | undefined
  answers: boolean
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
  if (answers) return <NotCome />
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
  children,
}: {
  stands: string
  title: string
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
  // the browser or of a proxy, which asks no more: this one stays. What is
  // on its way still would hold up the asking: then the network is enough.
  const again = async () => {
    const answers =
      stands === "loading" ? navigator.onLine : await machineAtDoor()
    if (answers && shown.current) servedAgain()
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
