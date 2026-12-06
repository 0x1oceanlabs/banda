/**
 * Invite a device (ADR 0152, decision 3; variant A of the mock, Roma
 * 2026-12-06): an invitation the machine `at` makes, as a QR code for a
 * phone's camera and as a link, and where the device it lets in joins. A
 * window that is the Person there makes it; the device that opens it is
 * paired by `at` with no one asked. As Allow does, this window then lets
 * it in on the other machines it reaches, which it can do only while it
 * is open: closed before, the device is on `at` alone, and asks at the
 * others with a code.
 */
import { useEffect, useState } from "react"
import type { Invitation, PairedDevice } from "@banda/contract/devices"
import { Button } from "@banda/ui/components/button"
import { CopyButton } from "@banda/ui/components/copy-button"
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
import { Spinner } from "@banda/ui/components/spinner"
import { useNow } from "@banda/ui/hooks/use-now"
import { problem } from "@banda/ui/lib/words"
import { clock } from "@banda/core/react"
import { named, type Reached, spread } from "./asking"
import { ChoiceCard } from "./ChoiceCard"
import { QrCode } from "./QrCode"

/** How often the dialog looks whether the device came in, in ms. */
const LOOK_EVERY = 2000

/** How an invitation stands in the dialog. */
type Stands =
  | { state: "making" }
  | {
      state: "made"
      invitation: Invitation
      /** The devices there before it, so the one it lets in is the new
       * one that says it was invited. */
      before: Set<string>
      /** When it was made, by this device's clock. */
      at: number
    }
  | { state: "joined"; device: PairedDevice; on: string[]; missed: string[] }
  | { state: "refused"; why: string }

export function InviteDialog({
  at,
  others,
  onClose,
}: {
  /** The machine whose door the device comes in at. */
  at: Reached
  /** The other machines the window reaches. */
  others: readonly Reached[]
  /** Closed: `joined` says a device came in, for the list to read again. */
  onClose: (joined: boolean) => void
}) {
  const [stands, setStands] = useState<Stands>({ state: "making" })
  const [where, setWhere] = useState<"every" | "one">("every")
  // Which invitation this is: one whose time ran out is made anew.
  const [nth, setNth] = useState(0)
  const now = useNow(1000)

  useEffect(() => {
    let on = true
    void (async () => {
      try {
        const { devices } = await at.engine.call("devices.list", {})
        const invitation = await at.engine.command("devices.invite", {})
        const before = new Set(devices.map(({ id }) => id))
        if (on) setStands({ state: "made", invitation, before, at: Date.now() })
      } catch (error) {
        if (on) setStands({ state: "refused", why: problem(error) })
      }
    })()
    return () => {
      on = false
    }
  }, [at, nth])

  // Looks whether the device came in, while the invitation waits.
  const made = stands.state === "made" ? stands : undefined
  const out = made !== undefined && now > made.invitation.until
  useEffect(() => {
    if (!made || out) return
    let on = true
    const look = async () => {
      const { devices } = await at.engine.call("devices.list", {})
      const device = devices.find(
        (one) => one.invited && !made.before.has(one.id)
      )
      if (!device || !on) return
      on = false
      const also = where === "every" ? others : []
      const missed = await spread(at, device, also).catch(() =>
        also.map(({ name }) => name)
      )
      const joinedOn = [at, ...also]
        .map(({ name }) => name)
        .filter((name) => !missed.includes(name))
      setStands({ state: "joined", device, on: joinedOn, missed })
      toast(`${device.name} joined ${named(joinedOn)}`, {
        description:
          missed.length > 0
            ? `Not ${named(missed)}: it asks there again.`
            : `By the invitation you made at ${clock(made.at)}.`,
      })
    }
    const timer = setInterval(() => void look().catch(() => {}), LOOK_EVERY)
    return () => {
      on = false
      clearInterval(timer)
    }
  }, [at, made, out, others, where])

  const every = named([at, ...others].map(({ name }) => name))
  const link = made?.invitation.links[0]
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose(stands.state === "joined")}
    >
      <DialogContent data-invite={stands.state} className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Invite a device to {at.name}</DialogTitle>
          <DialogDescription>
            Point the device's camera at the code, or open the link on it. It
            lets one device in, with no one asked. It gets all you can do there.
          </DialogDescription>
        </DialogHeader>
        {stands.state === "making" && <Spinner />}
        {stands.state === "refused" && (
          <p role="alert" className="text-meta text-destructive">
            {stands.why}
          </p>
        )}
        {link && stands.state === "made" && (
          <div className="flex items-center gap-4">
            <QrCode
              text={link}
              label={`An invitation to ${at.name}, as a QR code`}
              className={
                out ? "size-32 shrink-0 opacity-30" : "size-32 shrink-0"
              }
            />
            <div className="flex min-w-0 flex-col items-start gap-1.5">
              <span className="font-mono text-meta break-all text-muted-foreground">
                {link}
              </span>
              <CopyButton text={link} label="Copy link" />
            </div>
          </div>
        )}
        {stands.state === "joined" && (
          <p role="status" className="text-ui">
            {stands.device.name} joined {named(stands.on)}.
            {stands.missed.length > 0 && (
              <span className="block text-meta text-muted-foreground">
                Not {named(stands.missed)}: it asks there again.
              </span>
            )}
          </p>
        )}
        {others.length > 0 && stands.state === "made" && (
          <RadioGroup
            aria-label="Where it joins"
            value={where}
            onValueChange={(value) => setWhere(value as "every" | "one")}
          >
            <ChoiceCard
              value="every"
              title={`On ${every}`}
              about={`Every machine this window reaches, once it joined ${at.name}.`}
            />
            <ChoiceCard
              value="one"
              title={`Only ${at.name}`}
              about="It asks again at each other machine."
            />
          </RadioGroup>
        )}
        <DialogFooter className="items-center">
          {made && (
            <span className="mr-auto text-meta text-muted-foreground">
              {out
                ? "Its time ran out."
                : `Good until ${clock(made.invitation.until)} · not used yet`}
            </span>
          )}
          {out && (
            <Button
              variant="outline"
              onClick={() => {
                setStands({ state: "making" })
                setNth((n) => n + 1)
              }}
            >
              Make a new one
            </Button>
          )}
          <Button onClick={() => onClose(stands.state === "joined")}>
            Done
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
