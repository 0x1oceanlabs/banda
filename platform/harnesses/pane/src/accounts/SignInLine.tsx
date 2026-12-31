/**
 * The sign-ins in Settings (ADR 0158, variant A): a card's line when its
 * sign-in needs the Person, and one strip over the cards when sign-ins
 * end soon. The machine's engine reads them from each Harness's own files
 * (`harnesses.sign_ins`), read again as an Account changes; the words are
 * `signins.ts`'.
 */
import { CARD_GROUND } from "@banda/ui/components/card"
import { useMemo } from "react"
import type { Engine } from "@banda/contract"
import type { AccountSignIn, HarnessView } from "@banda/contract/harnesses"
import { Button } from "@banda/ui/components/button"
import {
  READ_AGAIN,
  type Source,
  useMachineLive,
} from "@banda/ui/hooks/use-live"
import { useAct } from "@banda/ui/hooks/use-act"
import { cn } from "@banda/ui/lib/utils"
import { ClockIcon } from "lucide-react"
import { type Said, stripWords } from "./signins"

type SignIns = { at: number; list: readonly AccountSignIn[] }

/** What the engine says again on: a sign-in, a sign-out, the list. */
const SIGN_INS_CHANGE = {
  module: "harnesses",
  kinds: ["account_changed", "list_changed"],
}

/** The sign-ins of `engine`'s machine, none till it said. */
export function useSignIns(engine: Engine): readonly AccountSignIn[] {
  const source = useMemo<Source<SignIns>>(
    () => ({
      // The answer names no position: every change after it reads it again.
      read: async () => ({
        at: 0,
        list: await engine.call("harnesses.sign_ins", {}),
      }),
      filter: SIGN_INS_CHANGE,
      apply: () => READ_AGAIN,
    }),
    [engine]
  )
  const live = useMachineLive(engine, source)
  return live.state === "ready" ? live.view.list : NONE
}

const NONE: readonly AccountSignIn[] = []

/** A card's line of its sign-in, with Keep and Sign in again; the line
 * alone with no `onSignIn`, where the page it opens has no sign-in for
 * this Person. Its buttons sit over the card's own, which opens the
 * page. */
export function SignInLine({
  engine,
  account,
  said,
  onSignIn,
}: {
  engine: Engine
  account: string
  said: Said
  onSignIn?: () => void
}) {
  const { busy, problem, act } = useAct()
  const keep = () =>
    void act(
      () => engine.command("harnesses.keep_login", { harness: account }),
      "Keep"
    )
  return (
    <div className="flex items-center justify-between gap-2">
      <div className="min-w-0 text-meta">
        <p
          className={cn(
            "truncate",
            said.tone === "ended" ? "text-destructive" : "text-warning"
          )}
        >
          {problem ?? said.line}
        </p>
        {said.more && (
          <p className="truncate text-muted-foreground">{said.more}</p>
        )}
      </div>
      {onSignIn && (
        <div className="flex shrink-0 items-center gap-1">
          {said.keep && (
            <Button
              size="xs"
              variant="ghost"
              className="relative"
              disabled={busy}
              onClick={keep}
            >
              Keep
            </Button>
          )}
          <Button
            size="xs"
            variant="outline"
            className="relative"
            onClick={onSignIn}
          >
            Sign in again
          </Button>
        </div>
      )}
    </div>
  )
}

/** The strip over the cards while sign-ins end soon: Renew opens the
 * soonest one's page, where it signs in again; the next then leads. */
export function EndingStrip({
  ending,
  now,
  onRenew,
}: {
  ending: readonly { account: HarnessView; ends: number }[]
  now: number
  onRenew: (id: string) => void
}) {
  const words = stripWords(ending, now)
  if (!words) return null
  return (
    <div
      role="status"
      aria-label="Sign-ins that end soon"
      className={cn(CARD_GROUND, "flex items-center gap-3 p-3")}
    >
      <ClockIcon className="size-4 shrink-0 text-warning" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-ui">{words.title}</p>
        <p className="truncate text-meta text-muted-foreground">{words.line}</p>
      </div>
      <Button size="sm" onClick={() => onRenew(ending[0]!.account.id)}>
        Renew sign-ins
      </Button>
    </div>
  )
}
