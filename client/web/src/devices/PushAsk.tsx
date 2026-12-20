/**
 * Pushes, as a browser asks for them once (ADR 0124, decision 10;
 * SE7): a card over a phone's list, and in a wide tab the first part of
 * the bell's card (Roma, 2026-12-20, #4596), with what to do so an
 * Agent's call reaches the device while the Person is away. In an
 * iPhone's Safari that is to put the page on the Home Screen, where alone iOS lets a page take pushes; from there,
 * and in any other browser, one tap, and the browser asks. "Not now" puts
 * the card aside for good on this device: Settings → Devices has the same
 * switch.
 *
 * `PushKept` is the other half: while pushes are on, it says to every
 * machine the page reaches where a push finds this device. And `Looking`
 * says to each, from any device, that the Person looks at Banda here: a
 * machine pushes only while they look at none. `Told` hears from each
 * what this device is to tell them of. `SealKept` says to each
 * this device's seal key, so a Project's file is sealed to it too.
 */
import type { Engine } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import { toast } from "@banda/ui/components/sonner"
import { useAct } from "@banda/ui/hooks/use-act"
import { MENU_SEPARATOR } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import { problem as words } from "@banda/ui/lib/words"
import { useEffect, useState, useSyncExternalStore } from "react"
import { named } from "./asking"
import { elsewhere } from "./elsewhere"
import { kept, later, turnOn, useStand } from "./push"
import { useReached } from "./reached"
import { sayTo } from "./seal"
import { telling } from "./telling"

export function PushAsk({
  engine,
  at = "list",
}: {
  engine: Engine
  /** Over a phone's list, or in the bell's card, over Quiet. */
  at?: "list" | "bell"
}) {
  const stand = useStand()
  const reached = useReached(engine)
  const [aside, setAside] = useState(later.is)
  const { busy, act } = useAct()
  if (aside || (stand !== "home" && stand !== "ask")) return null
  const notNow = () => {
    later.say()
    setAside(true)
  }
  // In the bell's card its words and buttons are a menu's, as Quiet's.
  const bell = at === "bell"
  const said = cn("text-muted-foreground", bell && "text-meta")
  const size = bell ? "xs" : "default"
  // What went wrong is said in a toast, which outlives the card: the
  // bell's may close under the browser's own question.
  const on = () =>
    act(async () => {
      try {
        const now = await turnOn(reached.map((one) => one.engine))
        if (now === "on") toast("Pushes are on for this device")
      } catch (error) {
        toast.error(words(error, "Turn on"))
      }
    })
  return (
    <>
      <section
        data-push-ask={stand}
        aria-label="Pushes"
        className={
          !bell
            ? "m-(--gap-outer) mb-0 flex shrink-0 flex-col gap-2 rounded-tile border bg-panel p-4 text-ui"
            : "flex flex-col gap-1 px-2 pt-1.5 pb-2 text-ui"
        }
      >
        <h2 className="font-medium">Get a push when an Agent calls you</h2>
        {stand === "home" ? (
          <>
            <p className={said}>
              In Safari, Banda cannot push. Add it to your Home Screen first:
            </p>
            <ol className={cn("list-decimal pl-5", said)}>
              <li>Tap Share</li>
              <li>Add to Home Screen</li>
              <li>Open Banda from there, and let it join once more</li>
            </ol>
          </>
        ) : (
          <p className={said}>
            {named(reached.map((one) => one.name))} will push to this device
            while you are not looking at Banda.
          </p>
        )}
        <div className="flex justify-end gap-2">
          <Button variant="ghost" size={size} disabled={busy} onClick={notNow}>
            Not now
          </Button>
          {stand === "ask" && (
            <Button size={size} disabled={busy} onClick={() => void on()}>
              Turn on
            </Button>
          )}
        </div>
      </section>
      {bell && <div role="separator" className={MENU_SEPARATOR} />}
    </>
  )
}

/** While this device takes pushes, tells each machine the page reaches
 * where one finds it: as the page starts, and as it reaches another. */
export function PushKept({ engine }: { engine: Engine }) {
  const on = useStand() === "on"
  const reached = useReached(engine)
  useEffect(() => {
    if (!on) return
    // A browser that gives no subscription now gives one the next time.
    void kept(reached.map((one) => one.engine)).catch(() => {})
  }, [on, reached])
  return null
}

/** Says this device's seal key to every machine the page reaches, once
 * each (`seal.ts`): a Project's file made there is sealed to it too. */
export function SealKept({ engine }: { engine: Engine }) {
  const reached = useReached(engine)
  useEffect(() => {
    // A browser with no X25519 says none: the phrase still opens files.
    void sayTo(reached.map((one) => one.engine)).catch(() => {})
  }, [reached])
  return null
}

/** Hears from each machine the page reaches which of its Tasks to tell
 * the Person of here (`telling.ts`). */
export function Told({ engine }: { engine: Engine }) {
  return useReached(engine).map((one, at) => <Tells key={at} {...one} />)
}

function Tells({ engine, host }: { engine: Engine; host?: string }) {
  useEffect(() => {
    const gone = () => telling.gone(host)
    // A machine from before it refuses the stream: the window decides.
    const stop = engine.stream(
      undefined,
      "notifications.tells",
      {},
      (said) => telling.say(host, said),
      gone
    )
    // The stream is asked again by itself once the connection is back.
    const unwatch = engine.watch(({ state }) => {
      if (state !== "open") gone()
    })
    return () => {
      unwatch()
      stop()
      gone()
    }
  }, [engine, host])
  return null
}

const LOOKS = ["focus", "blur", "visibilitychange"] as const

const followLooks = (hear: () => void) => {
  for (const one of LOOKS) window.addEventListener(one, hear, true)
  return () => {
    for (const one of LOOKS) window.removeEventListener(one, hear, true)
  }
}

/** The window is in front and its page is shown: a phone's browser put
 * away keeps the focus it had. */
const looks = () =>
  document.hasFocus() && document.visibilityState === "visible"

/** While the Person looks at Banda in this window, holds `network.front`
 * on each machine the page reaches: it sees here what calls, so none
 * pushes. A machine hears the hold end as the window goes behind
 * another, the page is put away, or its connection goes. Each machine's
 * is held by itself, so another coming or going lets none go. While they
 * do not look here, it hears from each whether they look at another
 * device (`elsewhere.ts`). */
export function Looking({ engine }: { engine: Engine }) {
  const looking = useSyncExternalStore(followLooks, looks, () => false)
  const reached = useReached(engine)
  const Held = looking ? Front : Away
  return reached.map((one, at) => <Held key={at} engine={one.engine} />)
}

function Away({ engine }: { engine: Engine }) {
  useEffect(() => {
    // A machine from before it refuses the stream: it says nothing.
    const stop = engine.stream(
      undefined,
      "network.elsewhere",
      {},
      (looks) => elsewhere.say(engine, looks),
      () => elsewhere.say(engine, false)
    )
    return () => {
      stop()
      elsewhere.say(engine, false)
    }
  }, [engine])
  return null
}

function Front({ engine }: { engine: Engine }) {
  useEffect(
    () =>
      // A machine from before it refuses the stream: it pushes to none.
      engine.stream(
        undefined,
        "network.front",
        {},
        () => {},
        () => {}
      ),
    [engine]
  )
  return null
}
