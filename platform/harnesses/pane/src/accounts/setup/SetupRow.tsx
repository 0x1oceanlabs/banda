/**
 * A Harness's row (ADR 0140, decision 6): its emblem and name, where its
 * setup is, and one button, which opens its sheet. And the card of rows a
 * new Thread shows while no Harness is ready.
 */
import type { Engine } from "@banda/contract"
import type { HarnessView, Setup } from "@banda/contract/harnesses"
import { Button } from "@banda/ui/components/button"
import { Emblem } from "@banda/ui/components/emblem"
import { TONE } from "@banda/ui/lib/setup"
import { cn } from "@banda/ui/lib/utils"
import { toast } from "@banda/ui/components/sonner"
import { problem } from "@banda/ui/lib/words"
import { useAct } from "@banda/ui/hooks/use-act"
import { addBuiltIn } from "../accounts"
import { useThisName } from "../Elsewhere"
import type { SetupRowOf } from "./use-setup"
import { SetupSheet } from "./SetupSheet"
import { rowOf } from "./setup"

type Shown = {
  engine: Engine
  account: HarnessView
  setup: Setup
  machine?: string
  /** What its sheet's button says once it is ready. */
  done?: string
  note?: string
  open: boolean
  onSheet: (open: boolean) => void
  /** Hears its sheet close on a Harness that is ready. */
  onReady?: () => void
  onTry?: () => void
}

/** The row's one button, and the sheet it opens; nothing where there is
 * nothing to do and no sheet open. One who may not set it up may still
 * have it checked again, with no sheet: `onSheet` hears it was. */
export function SetupAction({
  engine,
  account,
  setup,
  done,
  note,
  open,
  onSheet,
  onReady,
  onTry,
  className,
  machine,
  setsUp = true,
}: Shown & { className?: string; setsUp?: boolean }) {
  const words = rowOf(setup)
  const checks = setup.sign_in_unknown && !setup.running
  const check = () =>
    engine
      .call("harnesses.setup", { harness: account.id })
      .catch((error: unknown) => toast.error(problem(error)))
  const show = (next: boolean) => {
    onSheet(next)
    // Only the open sheet follows the result. A late reply must not
    // select an Agent after the Person has moved on.
    if (next && checks) void check()
    if (!next && setup.ready) onReady?.()
  }
  const act = setsUp
    ? () => show(true)
    : checks && (() => void check().then(() => onSheet(false)))
  return (
    <>
      {words.button && act && (
        <Button
          size="xs"
          variant={done || setup.running ? "outline" : "default"}
          className={className}
          aria-label={`${words.button}: ${account.name}`}
          onClick={act}
        >
          {words.button}
        </Button>
      )}
      {open && (
        <SetupSheet
          engine={engine}
          account={account}
          setup={
            machine ? { ...setup, name: setup.name + " · " + machine } : setup
          }
          open
          onOpenChange={show}
          note={note}
          onTry={onTry}
          done={done}
        />
      )}
    </>
  )
}

/** First setup and Settings share the machine's catalog. Adding asks
 * only for the entry. Its sheet still waits for the Person to install. */
export function ConnectAgent({
  engine,
  rows,
  open,
  onSheet,
  onReady,
  onTry,
  again,
}: {
  engine: Engine
  rows: readonly SetupRowOf[]
  open?: string
  onSheet: (id: string, show: boolean) => void
  onReady: (account: string) => void
  onTry: (account: string) => void
  again: () => void
}) {
  const machine = useThisName(engine)
  const { act, problem, busy } = useAct()
  const add = async (id: string) => {
    onSheet(id, true)
    const added = await act(() => addBuiltIn(engine, id))
    if (!added) onSheet(id, false)
  }
  return (
    <section
      aria-label="Connect an Agent"
      className="flex w-full max-w-md flex-col gap-3"
    >
      <div className="flex flex-col gap-1 text-center">
        <h2 className="text-heading font-medium">Connect an Agent</h2>
        <p className="text-ui text-muted-foreground">
          Choose one on {machine}. Use your own plan.
        </p>
      </div>
      <ul className="flex flex-col divide-y rounded-card border bg-card">
        {rows.map(({ account, setup, note, checking }) => {
          const words = setup ? rowOf(setup, machine) : undefined
          const selected = open === account.id
          return (
            <li
              key={account.id}
              className="flex items-center gap-3 px-3 py-2.5"
            >
              <Emblem of={account} className="size-6 shrink-0" />
              <div className="min-w-0 flex-1">
                <p className="text-ui font-medium">
                  {setup?.name ?? account.name}
                </p>
                <p
                  className={cn(
                    "text-meta text-muted-foreground",
                    words?.tone && TONE[words.tone]
                  )}
                >
                  {words?.line ??
                    (checking || selected
                      ? "Waiting for " + machine
                      : "Available to add")}
                </p>
              </div>
              {setup ? (
                <SetupAction
                  engine={engine}
                  account={account}
                  setup={setup}
                  note={note}
                  machine={machine}
                  done="Write the first message"
                  open={selected}
                  onSheet={(show) => onSheet(account.id, show)}
                  onTry={() => {
                    onTry(account.id)
                    onReady(account.id)
                  }}
                  onReady={() => onReady(account.id)}
                />
              ) : checking ? null : (
                <Button
                  size="xs"
                  variant="outline"
                  aria-label={`Add and set up: ${account.name}`}
                  disabled={busy || open !== undefined}
                  onClick={() => void add(account.id)}
                >
                  {selected ? "Adding…" : "Add & set up"}
                </Button>
              )}
            </li>
          )
        })}
      </ul>
      {problem && (
        <p role="alert" className="text-meta text-destructive">
          {problem}
        </p>
      )}
      <div className="flex flex-wrap items-center justify-between gap-2 text-meta text-muted-foreground">
        <span>You can add more in Settings → Agents.</span>
        <Button size="xs" variant="ghost" disabled={busy} onClick={again}>
          Check all
        </Button>
      </div>
    </section>
  )
}
