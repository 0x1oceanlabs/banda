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
import { useEffect, useRef, useState } from "react"
import type { Invitation, PairedDevice } from "@banda/contract/network"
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
import { toast } from "@banda/ui/components/sonner"
import { Spinner } from "@banda/ui/components/spinner"
import { useNow } from "@banda/ui/hooks/use-now"
import { problem } from "@banda/ui/lib/words"
import { clock } from "@banda/core/react"
import { named, type Reached, spread } from "./asking"
import { QrCode } from "./QrCode"
import { type Reach, reachOf, useBesides, Where } from "./Where"

/** How often the dialog looks whether the device came in, in ms. */
const LOOK_EVERY = 2000

/** How an invitation stands in the dialog. */
type Stands =
  | { state: "making" }
  | {
      state: "made"
      invitation: Invitation
      /** When it was made, by this device's clock. */
      at: number
    }
  | { state: "joined"; device: PairedDevice; on: string[]; missed: string[] }
  | { state: "refused"; why: string }

export function InviteDialog({
  at,
  others,
  relay,
  onClose,
}: {
  /** The machine whose door the device comes in at. */
  at: Reached
  /** The other machines the window reaches. */
  others: readonly Reached[]
  /** The relay the machine says its invitation goes through, if any. */
  relay?: string
  /** Closed: `joined` says a device came in, for the list to read again. */
  onClose: (joined: boolean) => void
}) {
  const [stands, setStands] = useState<Stands>({ state: "making" })
  const [where, setWhere] = useState<Reach>("every")
  const said = useBesides(at, others)
  // Which invitation this is: one whose time ran out is made anew.
  const [nth, setNth] = useState(0)
  const now = useNow(1000)
  // The machine and the others as they are now: the window draws them
  // anew as its machines change, which makes no new invitation.
  const latest = useRef({ at, others, where, said })
  useEffect(() => {
    latest.current = { at, others, where, said }
  })
  const { engine } = at
  // The invitations this dialog made, by what the machine tells them by.
  const ids = useRef(new Set<string>())
  // The device let in on the others, once, whatever runs again meanwhile.
  const spreading = useRef<string>(undefined)

  useEffect(() => {
    let on = true
    void (async () => {
      try {
        const invitation = await engine.command("network.invite", {})
        if (invitation.id !== undefined) ids.current.add(invitation.id)
        if (on) setStands({ state: "made", invitation, at: Date.now() })
      } catch (error) {
        if (on) setStands({ state: "refused", why: problem(error) })
      }
    })()
    return () => {
      on = false
    }
  }, [engine, nth])

  // Looks whether the device it lets in came, while the dialog is open,
  // past its time too: one that came at its last moment is let in still,
  // and this device's clock need not be the machine's.
  const made = stands.state === "made" ? stands : undefined
  const out = made !== undefined && now > made.invitation.until
  useEffect(() => {
    if (!made) return
    const look = async () => {
      if (spreading.current !== undefined) return
      const { devices, invited } = await engine.call("network.list", {})
      // The machine says which device an invitation let in: one that
      // another invitation of this window's let in is not it. The ones
      // this dialog made before count too, as the machine may hold one
      // good that this device's clock says is out.
      const came = invited?.find((one) => ids.current.has(one.invitation))
      const device = devices.find((one) =>
        made.invitation.id === undefined
          ? // An engine from before it said so: whoever this device invited.
            one.invited && one.added_by === made.invitation.by
          : one.id === came?.device && !one.removed_at
      )
      if (!device || spreading.current !== undefined) return
      spreading.current = device.id
      const { at, others, where, said } = latest.current
      const also = reachOf(where, others, said)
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
    return () => clearInterval(timer)
  }, [engine, made])

  const links = made?.invitation.links ?? []
  const link = links[0]
  // A link at a relay opens nothing in a browser yet (ADR 0177): Banda
  // on the device takes it.
  const atRelay = (one: string) =>
    relay !== undefined && one.startsWith(`${relay}/`)
  const relayed = link !== undefined && atRelay(link)
  // Until a browser reaches a machine through its relay (slice 5, #2569),
  // the code a phone opens carries the door on the tailnet where it
  // serves one: the same secret, another road.
  const scanned = (relayed && links.find((one) => !atRelay(one))) || link
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose(stands.state === "joined")}
    >
      <DialogContent data-invite={stands.state} className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Invite a device to {at.name}</DialogTitle>
          <DialogDescription>
            {relayed
              ? "Paste the link in Banda on the device: Settings → Machines → Add a machine. It reaches the machine from any network, and lets one device in, with no one asked. It gets all you can do there."
              : "Point the device's camera at the code, or open the link on it. It lets one device in, with no one asked. It gets all you can do there."}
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
              text={scanned ?? link}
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
              {scanned !== link && (
                <span className="text-meta text-muted-foreground">
                  The code is for a phone on your tailnet.
                </span>
              )}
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
        {stands.state === "made" && (
          <Where
            at={at}
            said={said}
            value={where}
            onChange={setWhere}
            label="Where it joins"
            line={(machines) => `It joins your network: ${machines}.`}
            every={(machines) => ({
              title: `On ${machines}`,
              about: `Every machine this window reaches, once it joined ${at.name}.`,
            })}
            network={(machines, apart) => ({
              title: `Only ${machines}`,
              about: `It asks again at ${apart}.`,
            })}
          />
        )}
        <DialogFooter className="items-center">
          {made && (
            <span className="mr-auto text-meta text-muted-foreground">
              {out
                ? "Its time ran out."
                : `Good until ${clock(made.invitation.until)} · not used yet`}
            </span>
          )}
          {(out || stands.state === "refused") && (
            <Button
              variant="outline"
              onClick={() => {
                setStands({ state: "making" })
                setNth((n) => n + 1)
              }}
            >
              {out ? "Make a new one" : "Try again"}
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
