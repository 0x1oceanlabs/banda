import { useContext, useMemo, useState } from "react"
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
import { ChoiceCard } from "../devices/ChoiceCard"
import { expel, signsBeside } from "../devices/network"
import { expelledWords } from "./machines"

/**
 * "Remove <name>?", of a machine's row in Settings → Machines: from this
 * window, which stops reaching it and may add it again, or, where it is
 * a machine of this one's network, from the network for good, as one
 * lost or stolen (ADR 0164, decision 4). `onRemove` takes it out of the
 * window, after either.
 */
export function RemoveMachine({
  open,
  engine,
  name,
  hostKey,
  onCancel,
  onRemove,
}: {
  open: boolean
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
  // Whether it is of this machine's network, read as the dialog opens:
  // Remove waits for it, so the choice is there before the Person acts.
  const listed = useRead(
    useMemo(
      () =>
        open && hostKey !== undefined
          ? () => engine.call("devices.list", {})
          : null,
      [engine, hostKey, open]
    )
  )
  const reading = hostKey !== undefined && listed.state === "loading"
  const member =
    hostKey !== undefined &&
    listed.state === "ready" &&
    signsBeside(listed.value, hostKey)
  const forGood = member && where === "network"
  const close = (then: () => void) => {
    setWhere("window")
    then()
  }
  const go = () => {
    if (!forGood) return close(onRemove)
    void act(async () => {
      const did = await expel(engine, hostKey, (key) => {
        // The entry that is live, of a machine listed twice.
        const hosts = kept.get().filter((one) => one.state.hostKey === key)
        const host = hosts.find((one) => one.state.state === "live") ?? hosts[0]
        return (
          host && {
            engine: kept.engine(host.name),
            name: host.named?.name ?? host.name,
          }
        )
      })
      const description = expelledWords(name, did)
      toast(
        `Removed ${name} from your network`,
        description === undefined ? undefined : { description }
      )
      close(onRemove)
    }, "Remove")
  }
  return (
    <Dialog
      open={open}
      onOpenChange={(now) => !now && !busy && close(onCancel)}
    >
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
          <Button
            variant="outline"
            disabled={busy}
            onClick={() => close(onCancel)}
          >
            Cancel
          </Button>
          <Button variant="destructive" disabled={busy || reading} onClick={go}>
            {forGood ? `Remove ${name} from your network` : `Remove ${name}`}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
