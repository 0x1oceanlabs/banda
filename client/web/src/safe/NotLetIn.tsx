/**
 * What the window says while Banda on this machine has not let it in at
 * its door (#3591): what happened, the engine's words, and what the
 * Person can do for that why. Drawn alone, in place of the logo the
 * window starts with, as `BrokeCard` is.
 */
import { useEffect, useId, useState } from "react"
import type { NotLetIn, Shown } from "@banda/core"
import { BandaMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { useAct } from "@banda/ui/hooks/use-act"
import { device } from "../boot"
import { WELL, wentWell } from "./starts"

const TEXT: Record<
  NotLetIn["cause"],
  { title: string; body: string; said: boolean; also?: string }
> = {
  older: {
    title: "This window is newer than Banda here",
    body: "Banda on this machine runs an older version and can't let this window in. Quit Banda and open it again to take this window's version.",
    said: false,
  },
  taken: {
    title: "This window's key is taken",
    body: "Another device is paired with the key this window uses. Remove that device in Settings → Devices on another of your devices, then try again.",
    said: true,
    also: "Or in a terminal here: banda devices remove <its name>",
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

/** Why the desktop says this machine has not let this window in, as the
 * hosts show this machine (`KeptHosts.here`); none while it has. */
export const notLetInOf = (shown: Shown | undefined): NotLetIn | undefined =>
  shown?.state.state === "away" ? shown.state.notLetIn : undefined

export function NotLetInCard({ notLetIn }: { notLetIn: NotLetIn }) {
  const { busy, problem, act } = useAct()
  // Why Banda could not quit and open again, as main says it.
  const [notReopened, setNotReopened] = useState<string>()
  const failed = problem ?? notReopened
  const title = useId()
  // The page did not break: its engine kept it out. Standing a while, it
  // counts as a start that went well, so the next is not offered to open
  // without the workspaces (ADR 0039, decision 2).
  useEffect(() => {
    const well = setTimeout(wentWell, WELL)
    return () => clearTimeout(well)
  }, [])
  const text = TEXT[notLetIn.cause]
  // An older engine lets no window in however often it is asked: Banda
  // quits, which stops it, and opens again with this window's.
  const older = notLetIn.cause === "older"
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
          {older ? (
            <Button
              disabled={busy}
              onClick={() =>
                void act(async () => setNotReopened(await device.reopen()))
              }
            >
              {busy ? "Stopping Banda…" : "Quit and reopen Banda"}
            </Button>
          ) : (
            <Button
              disabled={busy}
              onClick={() => void act(async () => device.hosts.pair?.(""))}
            >
              Try now
            </Button>
          )}
          <Button variant="secondary" onClick={() => device.problems.logs()}>
            Open the log
          </Button>
        </div>
        {text.also && (
          <p className="font-mono text-meta text-muted-foreground">
            {text.also}
          </p>
        )}
        {failed && (
          <p role="alert" className="text-meta text-destructive">
            {failed}
          </p>
        )}
      </section>
    </main>
  )
}
