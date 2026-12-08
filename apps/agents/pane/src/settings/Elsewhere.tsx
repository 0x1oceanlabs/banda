/**
 * The Person's other machines in Settings' accounts (ADR 0167, decision
 * 1; ADR 0174): under an account, where else its login is signed in and
 * where not; and beside a Harness's accounts, a card for each login the
 * other machines hold and this one lacks, with its sign-in here. The
 * engine says all of it (`harnesses.accounts`): the window works out none.
 */
import { useEffect, useState } from "react"
import type { Engine } from "@banda/contract"
import type { AccountMachines, LoginElsewhere } from "@banda/contract/harnesses"
import { Button } from "@banda/ui/components/button"
import { Emblem } from "@banda/ui/components/emblem"
import { followThisNamed } from "@banda/ui/hooks/use-status"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import { elsewhereEmblem } from "../composer/SignInHere"

/** Where else an account's login is signed in, and where not, in a line:
 * `Also on arc · not on m1pro`. None where the engine says neither. */
export function machinesWords(
  machines: AccountMachines | undefined
): string | undefined {
  if (!machines) return undefined
  const words = [
    machines.on.length > 0 && `Also on ${machines.on.join(", ")}`,
    machines.not_on.length > 0 && `not on ${machines.not_on.join(", ")}`,
  ].filter((one) => one !== false)
  if (words.length === 0) return undefined
  const line = words.join(" · ")
  return line.charAt(0).toUpperCase() + line.slice(1)
}

/** The line under an account's card. */
export function MachinesLine({ machines }: { machines?: AccountMachines }) {
  const words = machinesWords(machines)
  return words === undefined ? null : (
    <p
      className="relative truncate text-meta text-muted-foreground"
      title={words}
    >
      {words}
    </p>
  )
}

/** This machine's name, as `engine`, its own, says it. */
export function useThisName(engine: Engine): string {
  const [name, setName] = useState<string>()
  useEffect(
    () => followThisNamed(engine, (named) => setName(named.name)),
    [engine]
  )
  return name || THIS_COMPUTER
}

/** A login the Person's other machines hold and this one lacks: quiet,
 * with the sign-in that brings it to this machine, `here`. */
export function ElsewhereCard({
  away,
  here,
  onSign,
}: {
  away: LoginElsewhere
  here: string
  onSign: () => void
}) {
  return (
    <div
      role="group"
      aria-label={`${away.name}, on ${away.on.join(", ")}`}
      className="flex min-w-0 flex-col gap-2.5 rounded-card border border-dashed p-3"
    >
      <div className="flex min-w-0 items-center gap-2.5">
        <Emblem of={elsewhereEmblem(away)} className="size-6 opacity-50" />
        <div className="min-w-0 flex-1 text-muted-foreground">
          <p className="truncate text-ui font-semibold">{away.name}</p>
          <p className="truncate text-meta">
            {away.login.email ?? away.login.id}
          </p>
        </div>
      </div>
      <div className="flex items-center justify-between gap-2">
        <span className="min-w-0 truncate text-meta text-muted-foreground">
          On {away.on.join(", ")}
        </span>
        <Button size="xs" variant="outline" onClick={onSign}>
          Sign in on {here}
        </Button>
      </div>
    </div>
  )
}
