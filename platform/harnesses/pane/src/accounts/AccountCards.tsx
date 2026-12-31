/**
 * The accounts as cards, by Harness (ADR 0093, decision 9): each shows its
 * emblem and name, Default or Fallback, its plan and email, its two own
 * limit windows, and its Threads and last use. A card opens its page; an
 * account that is off, signed out or spent shows dimmed, with what to do.
 */
import { type ReactNode, useState } from "react"
import type { Engine } from "@banda/contract"
import type {
  AccountMachines,
  HarnessView,
  Limits,
} from "@banda/contract/harnesses"
import { Button } from "@banda/ui/components/button"
import { Emblem } from "@banda/ui/components/emblem"
import { TONE } from "@banda/ui/lib/setup"
import { cn } from "@banda/ui/lib/utils"
import { clock } from "@banda/core/react"
import { ChevronRightIcon } from "lucide-react"
import { useWrite } from "@banda/ui/hooks/use-write"
import { useAccount } from "@banda/ui/hooks/use-harnesses"
import { SetupAction } from "./setup/SetupRow"
import { installed, rowOf } from "./setup/setup"
import { useSetup } from "./setup/use-setup"
import { outOf } from "@banda/ui/hooks/use-starts-on"
import type { AccountUsed } from "@banda/ui/slots"
import { percent } from "../limits"
import { AccountRole, Meter, type Roles } from "./AccountPage"
import { MachinesLine } from "./Elsewhere"
import { SignInLine } from "./SignInLine"
import type { Said } from "./signins"
import {
  cardWindows,
  measured,
  lastWords,
  startFailed,
  threadsWords,
  whoWords,
} from "./accounts"

export type CardProps = {
  machine?: string
  remote?: boolean
  single?: boolean
  engine: Engine
  harness: HarnessView
  limits?: Limits
  limitNote?: string
  now: number
  use?: AccountUsed
  roles: Roles
  /** Why its Person may not change it, as its engine says. */
  refused?: string
  /** Whether its Person may set up the machine's Harnesses. */
  setsUp: boolean
  /** Where else its login is signed in, as the engine says. */
  machines?: AccountMachines
  /** What its sign-in needs of the Person, if anything (ADR 0158). */
  said?: Said
  onOpen: () => void
}

/** An account's card: it asks the Harness who is signed in while on. */
export function AccountCard(props: CardProps) {
  const { write, refused } = useWrite()
  return props.harness.enabled ? (
    <Reading {...props} />
  ) : (
    <Frame {...props} dim>
      <div className="flex items-center justify-between gap-2 text-meta text-muted-foreground">
        Off for new Tasks
        {!props.refused && (
          <Button
            size="xs"
            variant="outline"
            className="relative"
            onClick={() =>
              write(
                props.engine
                  .command("harnesses.update_account", {
                    harness: props.harness.id,
                    enabled: true,
                  })
                  .then(() => [])
              )
            }
          >
            Enable
          </Button>
        )}
      </div>
      {refused.map((message) => (
        <p key={message} className="text-meta text-destructive">
          {message}
        </p>
      ))}
    </Frame>
  )
}

function Reading(props: CardProps) {
  const { engine, harness, limits, now, use, said, onOpen } = props
  const [round, setRound] = useState(0)
  const read = useAccount(engine, harness.id, round)
  const who =
    read.state === "ready" ? read.view.account.signed_in_as : undefined
  const signedOut = who?.signed_in === false
  const failed = startFailed(read)
  const out = outOf(limits, now)
  const windows = cardWindows(limits)
  // One that does not start or is signed out may be one Banda can set
  // up: then its card says where its setup is, and opens its sheet,
  // which stays while open to say the Harness is ready.
  const [sheet, setSheet] = useState(false)
  // An installed remote CLI may require device login. Its Account page
  // offers only the ways that work from this computer (ADR 0186).
  const stuck =
    read.state === "refused" ||
    (read.state === "ready" && !who) ||
    (signedOut && !props.remote && props.setsUp)
  const setup = useSetup(engine, stuck || sheet ? harness.id : undefined)
  const settingUp =
    setup && setup.steps.length > 0 && (sheet || !setup.ready)
      ? setup
      : undefined
  // Where this Person may not ask who is signed in, it shows what the
  // machine says of it all the same.
  const known =
    read.state === "ready" ||
    (read.state === "refused" && !failed && !settingUp)
  const words =
    settingUp && rowOf(settingUp, props.remote ? props.machine : undefined)
  const signIn = (
    <Button size="xs" className="relative" onClick={onOpen}>
      Sign in
    </Button>
  )
  const middle =
    settingUp && words ? (
      <div className="flex items-center justify-between gap-2">
        <span
          className={cn(
            "min-w-0 truncate text-meta text-muted-foreground",
            words.tone && TONE[words.tone]
          )}
        >
          {words.line}
        </span>
        {props.setsUp || settingUp.sign_in_unknown ? (
          <SetupAction
            engine={engine}
            account={harness}
            setup={settingUp}
            machine={props.machine}
            className="relative"
            setsUp={props.setsUp}
            open={sheet}
            onSheet={(show) => {
              setSheet(show)
              if (!show) setRound((n) => n + 1)
            }}
          />
        ) : (
          // Their own is not theirs to set up, but to sign in to.
          !props.refused && installed(settingUp) && signIn
        )}
      </div>
    ) : failed ? (
      <p className="text-meta text-destructive">Does not start</p>
    ) : signedOut ? (
      <div className="flex items-center justify-between gap-2">
        <span className="text-meta text-destructive">Not signed in</span>
        {signIn}
      </div>
    ) : windows.length > 0 ? (
      <div className="grid grid-cols-2 gap-3">
        {windows.map((window) => {
          const used = measured(window, now)
          return (
            <div
              key={window.id}
              className="flex flex-col gap-1 text-meta"
              title={
                used === undefined || window.resets_at === undefined
                  ? undefined
                  : `${window.label}: starts again ${clock(window.resets_at, now)}`
              }
            >
              <span className="flex justify-between gap-1 text-muted-foreground">
                <span className="truncate">{window.label}</span>
                <span className="font-medium text-foreground tabular-nums">
                  {used === undefined ? "Awaiting update" : percent(used)}
                </span>
              </span>
              {used !== undefined && <Meter label={window.label} used={used} />}
            </div>
          )
        })}
      </div>
    ) : null
  return (
    <Frame
      {...props}
      who={
        read.state === "loading"
          ? "Checking…"
          : whoWords(limits, who) || (who?.signed_in ? "Ready" : undefined)
      }
      dim={failed !== undefined || signedOut || out !== undefined}
    >
      {middle}
      {!settingUp && !signedOut && known && props.limitNote && (
        <p className="text-meta text-muted-foreground">{props.limitNote}</p>
      )}
      {said && (read.state === "refused" ? known : !signedOut) ? (
        <SignInLine
          engine={engine}
          account={harness.id}
          said={said}
          onSignIn={read.state === "refused" ? undefined : onOpen}
        />
      ) : (
        !signedOut &&
        known &&
        (use || out) && (
          <p className="flex justify-between gap-2 text-meta text-muted-foreground">
            {out ? (
              <span className="text-destructive">
                Out{out.until === undefined ? "" : ` until ${clock(out.until)}`}
              </span>
            ) : (
              <span>{threadsWords(use?.threads ?? 0)}</span>
            )}
            <span>{lastWords(use?.last, now)}</span>
          </p>
        )
      )}
    </Frame>
  )
}

/** The card itself: the whole of it opens the page, under what it holds
 * to click. */
function Frame({
  harness,
  machine,
  single,
  roles,
  machines,
  onOpen,
  who,
  dim,
  children,
}: CardProps & { who?: string; dim?: boolean; children: ReactNode }) {
  return (
    <div
      role="group"
      aria-label={harness.name}
      className={cn(
        "relative flex min-w-0 flex-col gap-2 px-3 py-2 hover:bg-accent/60",
        dim && "text-muted-foreground"
      )}
    >
      <button
        type="button"
        aria-label={
          machine
            ? "Open " + harness.name + " on " + machine
            : "Open " + harness.name
        }
        className="absolute inset-0 outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
        onClick={onOpen}
      />
      <div className="flex min-w-0 items-center gap-3">
        {!single && <Emblem of={harness} className="size-6" />}
        <div className="min-w-0 flex-1">
          <p className="truncate text-ui font-medium">
            {single ? who || "Account details" : harness.name}
          </p>
          {!single && who && (
            <p className="truncate text-meta text-muted-foreground">{who}</p>
          )}
        </div>
        <AccountRole roles={roles} id={harness.id} />
        <ChevronRightIcon className="size-4 text-muted-foreground" />
      </div>
      {/* Under its name, not its sign. */}
      <div
        className={cn("flex flex-col gap-2 empty:hidden", !single && "pl-9")}
      >
        {children}
        <MachinesLine machines={machines} />
      </div>
    </div>
  )
}
