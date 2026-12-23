/**
 * Invite a device (ADR 0152, decision 3; variant A of the mock, Roma
 * 2026-12-06): an invitation the machine `at` makes, as a QR code for a
 * phone's camera and as a link, and where the device it lets in joins. A
 * window that is the Person there makes it; the device that opens it is
 * paired by `at` with no one asked. As Allow does, this window then lets
 * it in on the other machines it reaches, which it can do only while it
 * is open: closed before, the device is on `at` alone, and asks at the
 * others with a code.
 *
 * The same dialog invites a member (ADR 0179, decision 15; variant A):
 * the role first, with what it gives and what its Person can read there,
 * and their name; then an invitation with them, which brings a Person new
 * to `at`, on `at` alone. Either is dropped by "Cancel the invitation".
 */
import { type KeyboardEvent, useEffect, useRef, useState } from "react"
import { MEMBER_NAME_MOST, type Role } from "@banda/contract"
import type { Invitation, Link, PairedDevice } from "@banda/contract/network"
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
import { Input } from "@banda/ui/components/input"
import { Spinner } from "@banda/ui/components/spinner"
import { Segment, Segments } from "@banda/ui/components/segments"
import { useNow } from "@banda/ui/hooks/use-now"
import { problem } from "@banda/ui/lib/words"
import { sameData } from "@banda/core"
import { clock } from "@banda/core/react"
import { TriangleAlertIcon } from "lucide-react"
import { failedWords, SERVE_DOOR } from "../settings/machines"
import {
  INVITED_AS,
  roleAbout,
  ROLE_WORDS,
  trustWords,
} from "../settings/roles"
import { named, type Reached, spread } from "./asking"
import { QrCode } from "./QrCode"
import { type Reach, reachOf, useBesides, Where } from "./Where"

/** How often the dialog looks whether the device came in, in ms. */
const LOOK_EVERY = 2000

/** How an invitation stands in the dialog. */
type Stands =
  | { state: "choosing" }
  | { state: "making" }
  | {
      state: "made"
      /** The invitation, with its secret and links read by its id. */
      invitation: Invitation & Link
      /** When it was made, by this device's clock. */
      at: number
    }
  | { state: "joined"; device: PairedDevice; on: string[]; missed: string[] }
  | { state: "refused"; why: string }

/** What an invitation for a member offers: their role, and the name the
 * others will see them by. */
type Offer = { role: Role; name: string }

/** What the dialog warns of a link that lets no new device in, for
 * `person`, a member, or a device of one's own. `own`: its maker is no
 * admin of `machine`, so cannot turn the switch. That may be on with no
 * door served: its row says why. */
function noWayInWords(machine: string, person?: string, own?: boolean) {
  const device = person === undefined ? "A new device" : `${person}'s device`
  const turn = own
    ? `Ask an admin of ${machine} to check that “${SERVE_DOOR}” is on there`
    : `Check that “${SERVE_DOOR}” is on for ${machine} in Settings → Machines`
  const opens =
    person === undefined
      ? `on a device that shares a tailnet with ${machine}`
      : "over a tailnet you share"
  return `${device} cannot open this link over the internet. ${turn}, then make a new link: that one opens ${opens}.`
}

/** What the dialog says of a link while the relay it goes by has yet to
 * say whether it lets in a new device, for `person` or of one's own. */
const unheardWords = (person?: string) =>
  `Banda is still checking whether ${person === undefined ? "a new device" : `${person}'s device`} can open this link over the internet.`

export function InviteDialog({
  at,
  others,
  relay,
  own = false,
  member,
  nameYourself,
  onClose,
}: {
  /** The machine whose door the device comes in at. */
  at: Reached
  /** The other machines the window reaches. */
  others: readonly Reached[]
  /** The relay the machine says its invitation goes through, if any. */
  relay?: string
  /** The caller is no admin of `at`, which says them their own devices
   * alone (`devicesOf`; #4060). */
  own?: boolean
  /** It invites a member, a Person new to `at`, as the role they are
   * given: it asks for it and their name first. */
  member?: boolean
  /** The caller is the owner, who has no name here yet: the first
   * member's invitation asks it once, for the members to read them by
   * (ADR 0179, decision 23). */
  nameYourself?: boolean
  /** Closed: `joined` says a device came in, for the list to read again. */
  onClose: (joined: boolean) => void
}) {
  const [stands, setStands] = useState<Stands>({
    state: member ? "choosing" : "making",
  })
  // The member's role and name, as the Person sets them, and as the
  // invitations made since offer them.
  const [role, setRole] = useState<Role>("member")
  const [person, setPerson] = useState("")
  const [yours, setYours] = useState("")
  // Why the machine did not take the owner's name: it is asked again.
  const [unnamed, setUnnamed] = useState<string>()
  const [offer, setOffer] = useState<Offer>()
  // Why "Cancel the invitation" did not drop it: it stays, to try again.
  const [uncancelled, setUncancelled] = useState<string>()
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
    // A member's waits for their role and name.
    if (member && !offer) return
    let on = true
    void (async () => {
      try {
        const made = await engine.command("network.invite", offer ?? {})
        if (made.id !== undefined) ids.current.add(made.id)
        // Its receipt keeps no secret (#3115): the secret and its links
        // are read by its id, while it waits to be used. An engine from
        // before it said them in its answer still does.
        const said = made as Invitation & Partial<Link>
        const byId = { id: made.id ?? "" }
        // One whose link is not read is dropped, not left to wait unseen.
        const dropped = (error: unknown) => {
          void engine.command("network.uninvite", byId).catch(() => {})
          throw error
        }
        const link =
          said.secret !== undefined && said.links !== undefined
            ? { secret: said.secret, links: said.links }
            : await engine.call("network.invitation", byId).catch(dropped)
        const invitation = { ...made, ...link }
        if (on) setStands({ state: "made", invitation, at: Date.now() })
      } catch (error) {
        if (on) setStands({ state: "refused", why: problem(error) })
      }
    })()
    return () => {
      on = false
    }
  }, [engine, nth, member, offer])

  // Looks whether the device it lets in came, while the dialog is open,
  // past its time too: one that came at its last moment is let in still,
  // and this device's clock need not be the machine's.
  const made = stands.state === "made" ? stands : undefined
  const out = made !== undefined && now > made.invitation.until
  useEffect(() => {
    if (!made) return
    const look = async () => {
      if (spreading.current !== undefined) return
      const { devices, invited } = await engine.call(
        own ? "network.mine" : "network.list",
        {}
      )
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
      // A member comes in on this machine alone, as themselves.
      if (offer) {
        setStands({
          state: "joined",
          device,
          on: [latest.current.at.name],
          missed: [],
        })
        toast(`${offer.name} joined ${latest.current.at.name} as ${offer.role}`)
        return
      }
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
  }, [engine, made, offer, own])

  // The relay had not said yet as the link was read: it is read again till
  // it has, as its word can change which link is handed (#5222).
  const unheard = made?.invitation.relay_silent
  const unsaid = unheard && !out ? made : undefined
  useEffect(() => {
    const id = unsaid?.invitation.id
    if (!unsaid || id === undefined) return
    let reading = false
    const read = async () => {
      if (reading) return
      reading = true
      try {
        const link = await engine.call("network.invitation", { id })
        const invitation = { ...unsaid.invitation, ...link }
        if (sameData(invitation, unsaid.invitation)) return
        setStands((now) => (now === unsaid ? { ...unsaid, invitation } : now))
      } catch {
        // Asked again, one refused too: the machine's word for one it
        // forgot is the same while a device uses it (#5281).
      } finally {
        reading = false
      }
    }
    const timer = setInterval(() => void read(), LOOK_EVERY)
    return () => clearInterval(timer)
  }, [engine, unsaid])

  const links = made?.invitation.links ?? []
  const link = links[0]
  // A link at a relay opens nothing in a browser yet (ADR 0177): Banda
  // on the device takes it.
  const atRelay = (one: string) =>
    relay !== undefined && one.startsWith(`${relay}/`)
  // The relay lets no new device in by its link, and no door is served to
  // go by instead: said as it is made (#5174).
  const noWayIn = made?.invitation.relay_refuses && links.length === 1
  const relayed = noWayIn || unheard || (link !== undefined && atRelay(link))
  // The engine chooses the first usable link. Only offer the app when
  // that link is the relay's. A member's invitation and a relay still
  // being checked keep the browser code where there is one.
  const [browser, setBrowser] = useState(false)
  const door = relayed ? links.find((one) => !atRelay(one)) : undefined
  const app =
    !member &&
    !unheard &&
    !made?.invitation.relay_refuses &&
    link !== undefined &&
    link.startsWith("https://") &&
    atRelay(link)
  const both = app && door !== undefined
  const showBrowser = both && browser
  const shown = showBrowser ? door : link
  const scanned = app ? shown : (door ?? link)
  // The engine puts the door's link first where the relay lacks the
  // invitation's pass (#5168).
  const note =
    showBrowser || (!relayed && links.some(atRelay))
      ? `The code and the link open only on a device that shares a tailnet with ${at.name}.`
      : scanned !== link
        ? "The code is for a phone on your tailnet."
        : undefined
  const forDevice = () => {
    if (!relayed || showBrowser)
      return "Point the device's camera at the code, or open the link on it. It lets one device in, with no one asked. It gets all you can do there."
    const how = app
      ? "On your phone, open Banda and choose Scan QR code. On a computer, paste the link in Banda under Settings → Machines → Add a machine."
      : "Paste the link in Banda on the device: Settings → Machines → Add a machine."
    const reach = app ? "reaches the machine from any network, and " : ""
    return `${how} It ${reach}lets one device in, with no one asked. It gets all you can do there.`
  }
  const called = person.trim()
  const yourName = yours.trim()
  const ready = called !== "" && (!nameYourself || yourName !== "")
  // The owner's own name first: a link is made once it holds, and one
  // refused is asked again.
  const make = async () => {
    setUnnamed(undefined)
    if (nameYourself) {
      setStands({ state: "making" })
      const refused = await engine
        .command("members.name", { name: yourName })
        .then(() => undefined, problem)
      if (refused !== undefined) {
        setUnnamed(refused)
        setStands({ state: "choosing" })
        return
      }
    }
    setOffer({ role, name: called })
    setStands({ state: "making" })
    setNth((n) => n + 1)
  }
  const enter = (event: KeyboardEvent) => {
    if (event.key === "Enter" && ready) void make()
  }
  // Drops the invitation no device used: what does not drop stays, with
  // why, to cancel again.
  const id = made?.invitation.id
  const cancel = () => {
    if (id === undefined) return
    setUncancelled(undefined)
    engine.command("network.uninvite", { id }).then(
      () => onClose(false),
      (error: unknown) => setUncancelled(failedWords(error))
    )
  }
  const trust = trustWords(role, at.name)
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose(stands.state === "joined")}
    >
      <DialogContent data-invite={stands.state} className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>
            {!member
              ? `Invite a device to ${at.name}`
              : offer
                ? `Invite ${offer.name} as ${offer.role}`
                : `Invite a member to ${at.name}`}
          </DialogTitle>
          <DialogDescription>
            {member && !offer
              ? "A link for one Person, with the role you give. Their other devices they add themselves."
              : member
                ? relayed
                  ? "Give the link to the Person, for Banda on their device: Settings → Machines → Add a machine. It lets one device in, with no one asked, as a Person new here."
                  : "The Person points their device's camera at the code, or opens the link on it. It lets one device in, with no one asked, as a Person new here."
                : forDevice()}
          </DialogDescription>
        </DialogHeader>
        {stands.state === "choosing" && (
          <div className="flex flex-col gap-3">
            <Segments aria-label="Their role">
              {INVITED_AS.map((one) => (
                <Segment
                  key={one}
                  checked={one === role}
                  onClick={() => setRole(one)}
                >
                  {ROLE_WORDS[one]}
                </Segment>
              ))}
            </Segments>
            <p className="text-meta text-muted-foreground">
              {roleAbout(role, at.name)}
            </p>
            {trust && (
              <p className="flex gap-2 rounded-control bg-muted p-3 text-meta">
                <TriangleAlertIcon className="mt-0.5 size-3.5 shrink-0" />
                <span>{trust}</span>
              </p>
            )}
            {nameYourself && (
              <label className="flex flex-col gap-1.5">
                <span className="text-meta font-medium">Your name</span>
                <Input
                  aria-label="Your name"
                  placeholder="Name"
                  value={yours}
                  maxLength={MEMBER_NAME_MOST}
                  onChange={(event) => setYours(event.target.value)}
                  onKeyDown={enter}
                />
                <span className="text-meta text-muted-foreground">
                  How members see you on {at.name}. Asked once.
                </span>
                {unnamed && (
                  <span role="alert" className="text-meta text-destructive">
                    {unnamed}
                  </span>
                )}
              </label>
            )}
            <label className="flex flex-col gap-1.5">
              <span className="text-meta font-medium">Their name</span>
              <Input
                aria-label="Their name"
                placeholder="Name"
                value={person}
                maxLength={MEMBER_NAME_MOST}
                onChange={(event) => setPerson(event.target.value)}
                onKeyDown={enter}
              />
            </label>
          </div>
        )}
        {stands.state === "making" && <Spinner />}
        {stands.state === "refused" && (
          <p role="alert" className="text-meta text-destructive">
            {stands.why}
          </p>
        )}
        {both && (
          <Segments aria-label="Open invitation with">
            <Segment checked={!browser} onClick={() => setBrowser(false)}>
              Banda app
            </Segment>
            <Segment checked={browser} onClick={() => setBrowser(true)}>
              Browser
            </Segment>
          </Segments>
        )}
        {shown && stands.state === "made" && (
          <div className="flex items-center gap-4">
            <QrCode
              text={scanned ?? shown}
              label={`An invitation to ${at.name}, as a QR code`}
              className={
                out ? "size-32 shrink-0 opacity-30" : "size-32 shrink-0"
              }
            />
            <div className="flex min-w-0 flex-col items-start gap-1.5">
              <span className="font-mono text-meta break-all text-muted-foreground">
                {shown}
              </span>
              <CopyButton
                key={showBrowser ? "browser" : "app"}
                text={shown}
                label="Copy link"
              />
              {note && (
                <span className="text-meta text-muted-foreground">{note}</span>
              )}
            </div>
          </div>
        )}
        {noWayIn && (
          <p className="text-meta text-warning">
            {noWayInWords(at.name, offer?.name, own)}
          </p>
        )}
        {unsaid && (
          <p role="status" className="text-meta text-muted-foreground">
            {unheardWords(offer?.name)}
          </p>
        )}
        {stands.state === "joined" && offer && (
          <p role="status" className="text-ui">
            {offer.name} joined {at.name} as {offer.role}.
          </p>
        )}
        {stands.state === "joined" && !offer && (
          <p role="status" className="text-ui">
            {stands.device.name} joined {named(stands.on)}.
            {stands.missed.length > 0 && (
              <span className="block text-meta text-muted-foreground">
                Not {named(stands.missed)}: it asks there again.
              </span>
            )}
          </p>
        )}
        {uncancelled && (
          <p role="alert" className="text-meta text-destructive">
            {uncancelled}
          </p>
        )}
        {stands.state === "made" && !member && (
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
          {stands.state === "choosing" && (
            <Button disabled={!ready} onClick={() => void make()}>
              Make a link
            </Button>
          )}
          {stands.state === "made" && !out && id !== undefined && (
            <Button variant="ghost" onClick={cancel}>
              Cancel the invitation
            </Button>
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
          {stands.state !== "choosing" && (
            <Button onClick={() => onClose(stands.state === "joined")}>
              Done
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
