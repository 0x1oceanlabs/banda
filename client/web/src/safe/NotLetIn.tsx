/**
 * What the window says while Banda on this machine has not let it in at
 * its door (#3591): what happened, the engine's words, and what the
 * Person can do for that why. Drawn alone, in place of the logo the
 * window starts with, as `BrokeCard` is.
 */
import { useEffect, useId, useState } from "react"
import type { HereDevice, HostState, NotLetIn } from "@banda/core"
import { BandaMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { useAct } from "@banda/ui/hooks/use-act"
import { device } from "../boot"

const TEXT: Record<
  NotLetIn["cause"],
  { title: string; body: string; said: boolean }
> = {
  older: {
    title: "This window is newer than Banda here",
    body: "Banda on this machine runs an older version and can't let this window in. Quit Banda and open it again to take this window's version.",
    said: false,
  },
  taken: {
    title: "This window's key is taken",
    body: "Another device is paired with the key this window uses. Remove that device, then try again.",
    said: true,
  },
  silent: {
    title: "Banda here isn't answering",
    body: "This window asked Banda on this machine to let it in and got no answer. It tries again by itself.",
    said: false,
  },
  other: {
    title: "Banda here didn't let this window in",
    body: "It said why below. This window tries again by itself.",
    said: true,
  },
}

/** Why this machine's engine has not let this window in, as main says it,
 * now and as it changes; none while it has, or in a browser. While main
 * tries again (connecting) it is the why before, so the card stays. */
export function useNotLetIn(): NotLetIn | undefined {
  // Read once: the device makes a new one each time it is asked.
  const [here] = useState<HereDevice | undefined>(() => device.hosts.here)
  const [notLetIn, setNotLetIn] = useState<NotLetIn>()
  useEffect(() => {
    if (!here) return
    let gone = false
    // A change told while the first answer was on its way is newer.
    let told = false
    const take = (state: HostState | undefined) => {
      if (gone) return
      setNotLetIn((was) =>
        state?.state === "refused"
          ? state.notLetIn
          : state?.state === "connecting"
            ? was
            : undefined
      )
    }
    void here.now().then(
      (state) => told || take(state),
      () => {}
    )
    const stop = here.follow((state) => {
      told = true
      take(state)
    })
    return () => {
      gone = true
      stop()
    }
  }, [here])
  return notLetIn
}

export function NotLetInCard({ notLetIn }: { notLetIn: NotLetIn }) {
  const { busy, problem, act } = useAct()
  const title = useId()
  const text = TEXT[notLetIn.cause]
  // An older engine lets no window in however often it is asked.
  const again = notLetIn.cause !== "older"
  return (
    <main className="grid h-dvh place-items-center p-6">
      <section
        role="alert"
        aria-labelledby={title}
        className="flex w-full max-w-md flex-col gap-2 rounded-card border bg-popover p-5 text-popover-foreground shadow-float"
      >
        <BandaMark state="offline" playful={0} className="size-5" />
        <h1 id={title} className="text-title font-semibold">
          {text.title}
        </h1>
        <p className="text-ui text-muted-foreground">{text.body}</p>
        {text.said && (
          <p className="rounded-control bg-muted px-2 py-1.5 font-mono text-meta break-words text-muted-foreground">
            {notLetIn.said}
          </p>
        )}
        <div className="mt-2 flex flex-wrap gap-2">
          {again && (
            <Button
              disabled={busy}
              onClick={() => void act(async () => device.hosts.pair?.(""))}
            >
              Try now
            </Button>
          )}
          <Button
            variant={again ? "secondary" : "default"}
            onClick={() => device.problems.logs()}
          >
            Open the log
          </Button>
        </div>
        {problem && (
          <p role="alert" className="text-meta text-destructive">
            {problem}
          </p>
        )}
      </section>
    </main>
  )
}
