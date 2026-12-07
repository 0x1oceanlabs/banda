import { useCallback, useContext, useState } from "react"
import type { Engine } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import { RadioGroup } from "@banda/ui/components/radio-group"
import { toast } from "@banda/ui/components/sonner"
import { useAct } from "@banda/ui/hooks/use-act"
import { useRead } from "@banda/ui/hooks/use-read"
import { HostsContext } from "@banda/core/react"
import { named } from "../devices/asking"
import { ChoiceCard } from "../devices/ChoiceCard"
import { expel, signsBeside } from "../devices/network"

/**
 * "Remove <name>?", of a machine's row in Settings → Machines: from this
 * window, which stops reaching it and may add it again, or, where it is
 * a machine of this one's network, from the network for good, as one
 * lost or stolen (ADR 0164, decision 4). `onRemove` takes it out of the
 * window, after either.
 */
export function RemoveMachine({
  engine,
  name,
  hostKey,
  onCancel,
  onRemove,
}: {
  /** This machine's engine. */
  engine: Engine
  name: string
  /** The host key the machine proved to this window, where it did. */
  hostKey?: string
  onCancel: () => void
  onRemove: () => void
}) {
  const kept = useContext(HostsContext)
  const [where, setWhere] = useState<"window" | "network">("window")
  const { busy, problem, act } = useAct()
  const listed = useRead(
    useCallback(() => engine.call("devices.list", {}), [engine])
  )
  const member =
    hostKey !== undefined &&
    listed.state === "ready" &&
    signsBeside(listed.value, hostKey)
  const forGood = member && where === "network"
  const go = () => {
    if (!forGood) return onRemove()
    void act(async () => {
      const { missed } = await expel(engine, hostKey, (key) => {
        const host = kept.get().find((one) => one.state.hostKey === key)
        return (
          host && {
            engine: kept.engine(host.name),
            name: host.named?.name ?? host.name,
          }
        )
      })
      toast(
        `Removed ${name} from your network`,
        missed.length > 0
          ? {
              description: `${named(missed)} did not answer, and ${missed.length > 1 ? "trust" : "trusts"} ${name} for now.`,
            }
          : undefined
      )
      onRemove()
    }, "Remove")
  }
  return (
    <Dialog open onOpenChange={(open) => !open && !busy && onCancel()}>
      <DialogContent showCloseButton={false} className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Remove {name}?</DialogTitle>
          <DialogDescription>Its Projects stay on {name}.</DialogDescription>
        </DialogHeader>
        {member ? (
          <RadioGroup
            aria-label="Where it is removed from"
            value={where}
            onValueChange={(value) => setWhere(value as "window" | "network")}
          >
            <ChoiceCard
              value="window"
              title="From this window"
              about={`This window stops showing its Projects and Tasks. ${name} stays in your network: add it again any time.`}
            />
            <ChoiceCard
              value="network"
              title="From your network, for good"
              about={`For a machine lost, sold or stolen. None of your machines trusts ${name} from now on.`}
            />
          </RadioGroup>
        ) : (
          <p className="text-ui text-muted-foreground">
            This window stops showing its Projects and Tasks, and Banda goes on
            running there. Add it again to see them.
          </p>
        )}
        {forGood && (
          <ul className="flex list-disc flex-col gap-1 pl-5 text-ui text-muted-foreground">
            <li>
              Your devices are let in at {name} no more, once {name} hears of
              it.
            </li>
            <li>
              This cannot be undone: {name} joins again only with a new host
              key.
            </li>
          </ul>
        )}
        {problem && (
          <p role="alert" className="text-meta text-destructive">
            {problem}
          </p>
        )}
        <DialogFooter>
          <Button variant="outline" disabled={busy} onClick={onCancel}>
            Cancel
          </Button>
          <Button variant="destructive" disabled={busy} onClick={go}>
            {forGood ? `Remove ${name} from your network` : `Remove ${name}`}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
