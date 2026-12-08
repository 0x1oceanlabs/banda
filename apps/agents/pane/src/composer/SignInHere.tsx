/**
 * "Sign in on <machine>" for a login the Task's machine lacks (ADR 0167,
 * decision 2): a new Account there with the login's name and emblem, then
 * its sign-in, as Settings' Add account does. The sign-in is the Task's
 * machine's own; none travels from another (ADR 0104).
 */
import { useState } from "react"
import type { Engine } from "@banda/contract"
import type { HarnessView, LoginElsewhere } from "@banda/contract/harnesses"
import { Button } from "@banda/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import { Emblem, type EmblemOf } from "@banda/ui/components/emblem"
import { problem } from "@banda/ui/lib/words"
import { useAccounts } from "../harnesses"
import { AccountLogin } from "../settings/AccountLogin"
import { Problem } from "../thread/SignIn"

export function SignInHere({
  engine,
  away,
  on,
  onClose,
}: {
  /** The Task's machine's engine. */
  engine: Engine
  away: LoginElsewhere
  /** The Task's machine's name. */
  on: string
  onClose: () => void
}) {
  const { harness, login, name, colour, icon, on: elsewhere } = away
  const accounts = useAccounts(engine)
  const next = accounts?.harnesses.find((one) => one.id === harness)?.next
  const [made, setMade] = useState<HarnessView>()
  const [busy, setBusy] = useState(false)
  const [running, setRunning] = useState(false)
  const [refused, setRefused] = useState<string>()
  const create = async () => {
    if (!next || busy) return
    setBusy(true)
    setRefused(undefined)
    try {
      setMade(
        await engine.command("harnesses.connect_account", {
          harness,
          id: next.id,
          name,
          colour,
          kind: "subscription",
          ...(icon && { icon }),
        })
      )
    } catch (error) {
      setRefused(problem(error))
    } finally {
      setBusy(false)
    }
  }
  const close = () => {
    if (!busy && !running) onClose()
  }
  return (
    <Dialog open onOpenChange={(open) => !open && close()}>
      <DialogContent className="max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Emblem of={emblemOf(away)} />
            Sign {name} in on {on}
          </DialogTitle>
          <DialogDescription>
            {login.email ?? login.id}, as on {elsewhere.join(" and ")}. The
            sign-in is kept on {on} only.
          </DialogDescription>
        </DialogHeader>
        {made && (
          <AccountLogin
            engine={engine}
            harness={made.id}
            onRunning={setRunning}
          />
        )}
        {refused && <Problem>{refused}</Problem>}
        <DialogFooter>
          <Button variant="outline" disabled={busy || running} onClick={close}>
            {made ? "Done" : "Cancel"}
          </Button>
          {!made && (
            <Button disabled={busy || !next} onClick={() => void create()}>
              {busy ? "Adding…" : "Sign in"}
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

/** What a login elsewhere's emblem is drawn from: its Account's there. */
export function emblemOf(one: LoginElsewhere): EmblemOf {
  return {
    id: `${one.harness} ${one.login.id}`,
    name: one.name,
    harness: one.harness,
    mark: one.name.slice(0, 1).toUpperCase(),
    icon: one.icon,
    colour: one.colour,
  }
}
