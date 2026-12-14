/**
 * "Sign in on <machine>" for a login the Task's machine lacks (ADR 0167,
 * decision 2): a new Account there with the login's name and emblem, then
 * its sign-in, as Settings' Add account does. The sign-in is the Task's
 * machine's own; none travels from another (ADR 0104).
 */
import { useState } from "react"
import type { Engine } from "@banda/contract"
import type {
  AccountList,
  HarnessView,
  LoginElsewhere,
} from "@banda/contract/harnesses"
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
import { AccountLogin } from "../settings/AccountLogin"
import { Problem } from "../thread/SignIn"

export function SignInHere({
  engine,
  accounts,
  away,
  on,
  far,
  omarchy,
  onClose,
}: {
  /** The Task's machine's engine, and what it says of its Accounts. */
  engine: Engine
  accounts: AccountList
  away: LoginElsewhere
  /** The Task's machine's name. */
  on: string
  /** That machine is another than this window's: only its ways that
   * work from this computer show (ADR 0186, decision 1). */
  far?: boolean
  /** It is a login an Account of Omarchy's holds (ADR 0158, decision 2). */
  omarchy?: boolean
  onClose: () => void
}) {
  const { harness, login, colour, icon, on: elsewhere } = away
  const next = accounts.harnesses.find((one) => one.id === harness)?.next
  // A name an Account here has already is the next one's instead: each
  // machine numbers its own C1, C2…
  const taken = accounts.accounts.some((one) => one.name === away.name)
  const [made, setMade] = useState<HarnessView>()
  // Once made, its own: the list then has its name taken.
  const name = made?.name ?? (taken && next ? next.name : away.name)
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
          login,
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
    if (busy || running) return
    // An Account made and never signed in goes with the dialog: the
    // picker offers its login again, and the next try makes another.
    if (made) void dropUnsigned(engine, made.id)
    onClose()
  }
  return (
    <Dialog open onOpenChange={(open) => !open && close()}>
      <DialogContent className="max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Emblem of={elsewhereEmblem(away)} />
            Sign {name} in {omarchy ? "to Banda" : `on ${on}`}
          </DialogTitle>
          <DialogDescription>
            {omarchy
              ? `${login.email ?? login.id}, as in Omarchy. Banda keeps its own sign-in, in its folder; Omarchy's stays as it is.`
              : `${login.email ?? login.id}, as on ${elsewhere.join(" and ")}. The sign-in is kept on ${on} only.`}
          </DialogDescription>
        </DialogHeader>
        {made && (
          <AccountLogin
            engine={engine}
            harness={made.id}
            on={far ? on : undefined}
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

/** Removes the Account `id` where it holds no sign-in. */
async function dropUnsigned(engine: Engine, id: string) {
  try {
    const status = await engine.call("harnesses.account_status", {
      harness: id,
    })
    // Unknown, it stays: only one the Harness says no one is in goes.
    if (status.signed_in_as?.signed_in !== false) return
    await engine.command("harnesses.remove_account", { harness: id })
  } catch {
    // It stays, as one made in Settings and left does.
  }
}

/** What tells a login elsewhere from another. */
export function elsewhereKey(one: LoginElsewhere): string {
  return `${one.harness} ${one.login.id}`
}

/** What a login elsewhere's emblem is drawn from: its Account's there. */
export function elsewhereEmblem(one: LoginElsewhere): EmblemOf {
  return {
    id: elsewhereKey(one),
    name: one.name,
    harness: one.harness,
    mark: one.mark,
    icon: one.icon,
    colour: one.colour,
  }
}
