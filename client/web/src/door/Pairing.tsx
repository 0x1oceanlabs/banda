/**
 * What a browser shows at a machine's door before that machine has paired
 * it (ADR 0124, decision 6; SE5): whose door it is, the code the Person
 * compares, what to do with it, and the name this browser will go by
 * there. Until Allow the page knows nothing of the Person, so the card
 * is all there is. Allowed, the page becomes the window. A code lasts as
 * long as its connection, which a phone ends as the Person leaves the page
 * to send the code: back on it, the card asks anew, and says so (#2241).
 */
import { useEffect, useId, useState } from "react"
import type { Asking } from "@banda/contract"
import { clock } from "@banda/core"
import { Button } from "@banda/ui/components/button"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@banda/ui/components/input-group"
import { Spinner } from "@banda/ui/components/spinner"
import { CheckIcon, GlobeIcon, SmartphoneIcon } from "lucide-react"
import type { Pairs, Self } from "../boot/browser"
import { DoorCard } from "./DoorCard"

/** The longest name a device asks under, as the Person reads it in a
 * list. */
const NAME_MAX = 60

/** How long after a page came back in sight a connection that ended while
 * it was away may say so, in ms: a phone says it only then. */
const JUST_BACK = 10_000

export function Pairing({
  machine,
  suggested,
  pair,
  onPaired,
}: {
  /** The machine at the door, by the name it gives itself; none while it
   * has not said, or where nothing answers. */
  machine: string | undefined
  /** What this browser suggests it is read by, and its kind. */
  suggested: Self
  pair: Pairs
  /** The machine paired this device: the page opens the window. */
  onPaired: () => void
}) {
  const [name, setName] = useState(suggested.name)
  /** The name it asks under now, and which asking this is: a new name,
   * or asking again, is a new asking with a new code. `ended`: in place of
   * one whose code ended while the page was out of sight. */
  const [asks, setAsks] = useState<{
    name: string
    nth: number
    ended?: boolean
  }>({ name: suggested.name, nth: 0 })
  /** How an asking stands, and the code it showed, for the card that
   * says it expired; of the asking before, it counts for nothing. */
  const [heard, setHeard] = useState<{
    of: typeof asks
    asking: Asking
    code?: { code: string; until: number }
  }>()
  const { asking, code } = heard?.of === asks ? heard : {}
  const field = useId()
  const { kind } = suggested
  const what = kind === "phone" ? "phone" : "browser"
  const where = machine ?? "this machine"
  const Icon = kind === "phone" ? SmartphoneIcon : GlobeIcon

  useEffect(() => {
    /** The code it waits on now, good until then; whether it showed one. */
    let until = Infinity
    let shown = false
    /** When the page came back in sight, and whether the asking ended with
     * no word out of it: one that ends in sight says so, and asks no more. */
    let back = -Infinity
    let gone = false
    const anew = () => {
      if (!gone || document.hidden) return
      setAsks(({ name, nth, ended }) => ({
        name,
        nth: nth + 1,
        ended: shown || ended,
      }))
    }
    const looked = () => {
      if (!document.hidden) back = Date.now()
      // Its connection may have gone with nothing said here.
      gone ||= until < back
      anew()
    }
    document.addEventListener("visibilitychange", looked)
    const stop = pair({ name: asks.name, kind }, (asking) => {
      setHeard((was) => ({
        of: asks,
        asking,
        code:
          asking.state === "asked"
            ? asking
            : was?.of === asks
              ? was.code
              : undefined,
      }))
      if (asking.state === "paired") onPaired()
      until = asking.state === "asked" ? asking.until : Infinity
      shown ||= asking.state === "asked"
      gone ||=
        asking.state === "lost" &&
        (document.hidden || Date.now() - back < JUST_BACK)
      anew()
    })
    return () => {
      document.removeEventListener("visibilitychange", looked)
      stop()
    }
  }, [asks, kind, pair, onPaired])

  // Until a code shows, the one before it is still to be said ended.
  const again = () =>
    setAsks(({ name, nth, ended }) => ({
      name,
      nth: nth + 1,
      ended: ended && !code,
    }))
  /** The name as written, asked under once the Person leaves the field. */
  const renamed = () => {
    const written = name.trim()
    if (!written) return setName(asks.name)
    setName(written)
    if (written !== asks.name) setAsks({ name: written, nth: 0 })
  }

  /** What the card says of an asking that ended, and what asks again. */
  const ended =
    asking?.state === "lost"
      ? {
          title: "No answer",
          detail: `The door of ${where} did not answer.`,
          again: "Ask again",
        }
      : asking?.state !== "refused"
        ? undefined
        : asking.refusal.code === "expired"
          ? {
              title: "The code expired",
              detail: code
                ? `Nobody allowed this ${what} by ${clock(code.until)}.`
                : `Nobody allowed this ${what} in time.`,
              again: "Get a new code",
              // Struck through, so nobody compares it.
              old: code?.code,
            }
          : {
              title: "Not allowed",
              detail:
                asking.refusal.code === "forbidden"
                  ? `This ${what} was not allowed on ${where}.`
                  : asking.refusal.message,
              again: "Ask again",
            }
  return (
    <DoorCard machine={machine} stands={asking?.state ?? "asking"}>
      {asking?.state === "paired" ? (
        <>
          <div>
            <p className="inline-flex items-center gap-1.5 text-title font-semibold">
              <CheckIcon aria-hidden className="size-4 text-added" />
              Allowed
            </p>
            <p className="text-muted-foreground">On {where}.</p>
          </div>
          <Waits>Opening Banda…</Waits>
        </>
      ) : ended ? (
        <>
          {ended.old && (
            <p className="font-mono text-heading font-semibold text-muted-foreground/60 tabular-nums line-through">
              {ended.old}
            </p>
          )}
          <div role="status">
            <p className="text-title font-semibold">{ended.title}</p>
            <p className="text-muted-foreground">{ended.detail}</p>
          </div>
          <Button onClick={again}>{ended.again}</Button>
        </>
      ) : (
        <>
          <p
            aria-label="Code"
            className="min-h-(--text-figure--line-height) font-mono text-figure font-semibold tabular-nums"
          >
            {asking?.state === "asked" ? asking.code : ""}
          </p>
          {asks.ended && asking?.state === "asked" && (
            <p className="text-pretty text-muted-foreground">
              This is a new code. The one before ended while you were away from
              this page.
            </p>
          )}
          <div className="flex flex-col gap-1">
            <p>Allow this {what} in Banda on a computer you already use.</p>
            <p className="text-meta text-muted-foreground">
              The code there must match this one.
            </p>
          </div>
          <hr className="w-full border-border" />
          <div className="flex w-full items-center gap-2 text-left">
            <label
              htmlFor={field}
              className="shrink-0 text-meta text-muted-foreground"
            >
              This {what}
            </label>
            <InputGroup className="min-w-0 flex-1">
              <InputGroupAddon>
                <Icon aria-hidden />
              </InputGroupAddon>
              <InputGroupInput
                id={field}
                value={name}
                maxLength={NAME_MAX}
                autoComplete="off"
                spellCheck={false}
                onChange={(event) => setName(event.target.value)}
                onBlur={renamed}
                onKeyDown={(event) => {
                  if (event.key === "Enter") event.currentTarget.blur()
                }}
              />
            </InputGroup>
          </div>
          <Waits>
            {asking?.state === "asked"
              ? `Waiting for Allow · the code is good until ${clock(asking.until)}`
              : `Asking ${where}…`}
          </Waits>
        </>
      )}
    </DoorCard>
  )
}

/** What the card waits for, in a quiet line. */
function Waits({ children }: { children: string }) {
  return (
    <p
      role="status"
      className="inline-flex items-center gap-1.5 text-meta text-muted-foreground"
    >
      <Spinner aria-hidden className="size-3.5" />
      {children}
    </p>
  )
}
