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
 * to `at`, on `at` alone. Where the machine knows that Person's ID by
 * another Banda, the admin says here whether to let them in (`Claimed`,
 * #5175). Closed while a member's is good, it opens on that one again.
 * Either is dropped by "Cancel the invitation". One the machine says
 * lets no one in any more is shown so, whatever became of it (#5281).
 */
import {
  type KeyboardEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react"
import {
  type Engine,
  MEMBER_NAME_MOST,
  Refused,
  type Role,
} from "@banda/contract"
import type {
  Invitation,
  Link,
  Listed,
  PairedDevice,
} from "@banda/contract/network"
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
import { failedWords, SERVE_DOOR } from "../settings/machines"
import {
  INVITED_AS,
  roleAbout,
  ROLE_WORDS,
  trustWords,
} from "../settings/roles"
import { named, type Reached, spread } from "./asking"
import { Caution } from "./Caution"
import { type Claim, ClaimedWords } from "./Claimed"
import { QrCode } from "./QrCode"
import { type Reach, reachOf, useBesides, Where } from "./Where"

/** How often the dialog looks whether the device came in, in ms. */
const LOOK_EVERY = 2000

/** How long the words of a device that waits for the admin stand, as they
 * say now, before "Let in" takes a click: one meant for the button it came
 * in place of is not one for it. */
const READ_FIRST = 1000

/** What became of an admin's "Let in" on an invitation: none, or one that
 * was refused, may be asked again. */
type LetIn = "asking" | "yes" | undefined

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
      /** Why its machine has no link to hand for it now (#5132). */
      noLink?: string
    }
  | { state: "joined"; device: PairedDevice; on: string[]; missed: string[] }
  | { state: "refused"; why: string }

/** An invitation made, as the dialog shows it. */
type Made = Extract<Stands, { state: "made" }>

/** What an invitation for a member offers: their role, and the name the
 * others will see them by. */
type Offer = { role: Role; name: string }

/** A member's invitation this window made, by its id, as it was made. */
type Waiting = {
  id: string
  stands: Made
  offer: Offer
  /** An admin let the device it was refused for in by it. */
  letIn: boolean
}

/** The last one made on each machine, for as long as it may be good: the
 * dialog opens on it again, so an admin who closed it reads what became
 * of the link they sent. The machine says whether it is. */
const lastMade = new WeakMap<Engine, Waiting>()

const stillGood = (engine: Engine) => {
  const last = lastMade.get(engine)
  return last && last.stands.invitation.until > Date.now() ? last : undefined
}

/** The one kept on `engine`, where it is the invitation `id`: another's
 * end or answer is not its. */
const keptAs = (engine: Engine, id?: string) => {
  const kept = lastMade.get(engine)
  return kept?.id === id ? kept : undefined
}

/** The device one of the invitations `ids` let in, by what the machine
 * `listed`: none where it was removed since. */
const cameBy = (
  { devices, invited }: Pick<Listed, "devices" | "invited">,
  ids: ReadonlySet<string>
) => {
  const came = invited?.find((one) => ids.has(one.invitation))
  return devices.find((one) => one.id === came?.device && !one.removed_at)
}

/** `made` with no link, where `error` is its machine's word that it has
 * none to hand: no relay is named and no door is served now, or Tailscale
 * does not say (#5132). As it was for any other. */
const withoutLink = (made: Made, error: unknown): Made =>
  error instanceof Refused && error.refusal.code === "conflict"
    ? {
        ...made,
        invitation: { ...made.invitation, links: [], relay_silent: false },
        noLink: problem(error),
      }
    : made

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
  /** The relay the machine named as the dialog opened, if any, for an
   * engine that does not say which link is its. */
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
  const { engine } = at
  // The member's invitation it opens on, made before and good still.
  const [before] = useState(() => (member ? stillGood(engine) : undefined))
  const [stands, setStands] = useState<Stands>(
    before?.stands ?? { state: member ? "choosing" : "making" }
  )
  // The member's role and name, as the Person sets them, and as the
  // invitations made since offer them.
  const [role, setRole] = useState<Role>("member")
  const [person, setPerson] = useState("")
  const [yours, setYours] = useState("")
  // Why the machine did not take the owner's name: it is asked again.
  const [unnamed, setUnnamed] = useState<string>()
  const [offer, setOffer] = useState<Offer | undefined>(before?.offer)
  // Why the last press, to cancel it or to let a device in, was refused:
  // the invitation stays, to try again.
  const [failed, setFailed] = useState<string>()
  // The invitation is being cancelled.
  const [dropping, setDropping] = useState(false)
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
  // The invitations this dialog made, by what the machine tells them by.
  const ids = useRef(new Set(before && [before.id]))
  // The invitation shown now where a device was refused by it for the
  // admin to decide, and by which of them they let that device in.
  const [claim, setClaim] = useState<Claim & { since: number }>()
  const [letIn, setLetIn] = useState<Record<string, LetIn>>(
    before?.letIn ? { [before.id]: "yes" } : {}
  )
  // How often that was done: a look begun before says what was then.
  const wereLetIn = useRef(0)
  // The invitation the machine says lets no one in any more, by its id.
  const [gone, setGone] = useState<string>()
  // The device let in on the others, once, whatever runs again meanwhile.
  const spreading = useRef<string>(undefined)

  // Asks for another Person's invitation: one made here before is not it.
  const chooseAnew = useCallback(() => {
    ids.current.clear()
    setFailed(undefined)
    setOffer(undefined)
    setPerson("")
    setStands({ state: "choosing" })
  }, [])

  // Asks the machine for the one made before, with its links as they are
  // now. Till it answers, and where it does not, the dialog shows it as it
  // was. "not_found" is said of one it forgot, and of one a device is
  // coming in by: the look below says which. An engine from before it said
  // so has another asked for, and this one is looked for again the next
  // time the dialog opens.
  const unread = stands === before?.stands ? before : undefined
  useEffect(() => {
    if (!unread) return
    let on = true
    const { id, stands } = unread
    const read = async () => {
      const link = await engine
        .call("network.invitation", { id })
        .catch(async (error: unknown) => {
          if (!(error instanceof Refused && error.refusal.code === "not_found"))
            throw error
          const listed = await engine.call("network.list", {})
          if (listed.waits || cameBy(listed, new Set([id]))) throw error
          return undefined
        })
      if (!on || spreading.current !== undefined) return
      if (!link) return chooseAnew()
      const invitation = { ...stands.invitation, ...link }
      if (!sameData(invitation, stands.invitation))
        setStands({ ...stands, invitation })
    }
    void read().catch((error: unknown) =>
      setStands((now) => (now === stands ? withoutLink(stands, error) : now))
    )
    return () => {
      on = false
    }
  }, [engine, unread, chooseAnew])

  useEffect(() => {
    // A member's is made by a press alone.
    if (member && nth === 0) return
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
        const stands = { state: "made", invitation, at: Date.now() } as const
        // Closed meanwhile too, a member's waits for the next opening.
        if (offer && made.id !== undefined)
          lastMade.set(engine, { id: made.id, stands, offer, letIn: false })
        if (on) setStands(stands)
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
  // and this device's clock need not be the machine's. The same look says
  // whether it may let one in still, and who waits for the admin by it.
  const made = stands.state === "made" ? stands : undefined
  const out = made !== undefined && now > made.invitation.until
  // It lets no one in any more, before its time.
  const lost = gone !== undefined && gone === made?.invitation.id && !out
  useEffect(() => {
    if (!made) return
    const look = async () => {
      if (spreading.current !== undefined) return
      const then = wereLetIn.current
      const {
        devices,
        invited,
        claimed,
        waits: open,
      } = own
        ? { ...(await engine.call("network.mine", {})), claimed: undefined }
        : await engine.call("network.list", {})
      if (then !== wereLetIn.current) return
      const waits = claimed?.find(
        (one) => one.invitation === made.invitation.id
      )
      if (waits) {
        const { person } = waits
        const { owner, ...known } = await engine.call("members.known", {
          person,
        })
        if (then !== wereLetIn.current) return
        // The owner's ID is no one else's: there is nothing to decide.
        setClaim((shown) => {
          if (owner) return undefined
          const says = { ...waits, ...known }
          return shown && sameData({ ...says, since: shown.since }, shown)
            ? shown
            : { ...says, since: Date.now() }
        })
      } else setClaim(undefined)
      // The machine says which device an invitation let in: one that
      // another invitation of this window's let in is not it. The ones
      // this dialog made before count too, as the machine may hold one
      // good that this device's clock says is out.
      const device =
        made.invitation.id === undefined
          ? // An engine from before it said so: whoever this device invited.
            devices.find(
              (one) => one.invited && one.added_by === made.invitation.by
            )
          : cameBy({ devices, invited }, ids.current)
      // One it says let a device in did, though it lists that device only
      // the next time.
      const { id } = made.invitation
      const stands =
        !open ||
        id === undefined ||
        open.includes(id) ||
        invited?.some((one) => one.invitation === id)
      setGone(stands ? undefined : id)
      if (!device || spreading.current !== undefined) return
      spreading.current = device.id
      // A member comes in on this machine alone, as themselves.
      if (offer) {
        if (keptAs(engine, made.invitation.id)) lastMade.delete(engine)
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
    const looks = () => void look().catch(() => {})
    // One made before may have let its device in since.
    if (made === before?.stands) looks()
    const timer = setInterval(looks, LOOK_EVERY)
    return () => clearInterval(timer)
  }, [engine, made, offer, own, before])

  // The relay had not said yet as the link was read: it is read again till
  // it has, as its word can change which link is handed (#5222). So is one
  // its machine has no link for, which has one once its door is back.
  const noLink = made?.noLink
  const unheard = made?.invitation.relay_silent
  const unsaid =
    (unheard || noLink !== undefined) && !out && !lost ? made : undefined
  useEffect(() => {
    const id = unsaid?.invitation.id
    if (!unsaid || id === undefined) return
    let reading = false
    const say = (next: Made) => {
      if (sameData(next, unsaid)) return
      setStands((now) => (now === unsaid ? next : now))
    }
    const read = async () => {
      if (reading) return
      reading = true
      try {
        const link = await engine.call("network.invitation", { id })
        const invitation = { ...unsaid.invitation, ...link }
        say({ ...unsaid, invitation, noLink: undefined })
      } catch (error) {
        // Asked again, one refused too: the machine's word for one it
        // forgot is the same while a device uses it, and the look above
        // tells the two apart.
        say(withoutLink(unsaid, error))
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
  // on the device takes it. An engine from before #5382 does not say which
  // it is: by the relay it named as the dialog opened, till the previous
  // Stable says it (ADR 0183).
  const relayLink =
    made?.invitation.relay_link ??
    links.find((one) => relay !== undefined && one.startsWith(`${relay}/`))
  const atRelay = (one: string) => one === relayLink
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
  // One whose time ran out is let in by the next invitation.
  const waiting = made && !out && !lost
  const id = made?.invitation.id
  const lets = id === undefined ? undefined : letIn[id]
  const decides = waiting && claim?.invitation === id ? claim : undefined
  // With no member of that ID in the way.
  const asks = decides && !decides.member ? decides : undefined
  // Its ID is freed of the Banda it came from, and this invitation alone
  // lets the device in as it asks again.
  const letsIn = async ({ person, invitation }: Claim) => {
    setFailed(undefined)
    const said = (said: LetIn) =>
      setLetIn((now) => ({ ...now, [invitation]: said }))
    said("asking")
    try {
      await engine.command("members.free", { person })
      await engine.command("network.let_in", { id: invitation, person })
      wereLetIn.current += 1
      setClaim(undefined)
      said("yes")
      // The dialog may be closed by now.
      const kept = keptAs(engine, invitation)
      if (kept) lastMade.set(engine, { ...kept, letIn: true })
    } catch (error) {
      setFailed(failedWords(error))
      said(undefined)
    }
  }
  const anew = () => {
    setFailed(undefined)
    setStands({ state: "making" })
    setNth((n) => n + 1)
  }
  // Drops the invitation no device used: what does not drop stays, with
  // why, to cancel again.
  const cancel = () => {
    if (id === undefined) return
    setFailed(undefined)
    setDropping(true)
    engine.command("network.uninvite", { id }).then(
      () => {
        if (keptAs(engine, id)) lastMade.delete(engine)
        onClose(false)
      },
      (error: unknown) => {
        setDropping(false)
        setFailed(failedWords(error))
      }
    )
  }
  const trust = trustWords(role, at.name)
  const about = () => {
    if (decides) return "A device was not let in, and waits for you."
    // It may have let them in before Banda there started again: it keeps
    // that no longer.
    if (lost)
      return offer
        ? `This invitation lets no one in any more. If ${offer.name} is not in yet, make a new one and give them the new link.`
        : "This invitation lets no device in any more. Make a new one."
    if (lets === "yes" && offer && waiting)
      return `Ask ${offer.name} to try again. The same link lets that device in as ${offer.name}.`
    // It names no code and no link where there is none.
    if (stands.state === "refused" || noLink !== undefined) return ""
    if (member && !offer)
      return "A link for one Person, with the role you give. Their other devices they add themselves."
    if (member)
      return relayed
        ? "Give the link to the Person, for Banda on their device: Settings → Machines → Add a machine. It lets one device in, with no one asked, as a Person new here."
        : "The Person points their device's camera at the code, or opens the link on it. It lets one device in, with no one asked, as a Person new here."
    return forDevice()
  }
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
          <DialogDescription>{about()}</DialogDescription>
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
            {trust && <Caution>{trust}</Caution>}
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
        {decides && offer && (
          <ClaimedWords claim={decides} invited={offer.name} at={at.name} />
        )}
        {shown && stands.state === "made" && !decides && (
          <div className="flex items-center gap-4">
            <QrCode
              text={scanned ?? shown}
              label={`An invitation to ${at.name}, as a QR code`}
              className={
                waiting ? "size-32 shrink-0" : "size-32 shrink-0 opacity-30"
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
        {noWayIn && !decides && !lost && (
          <p className="text-meta text-warning">
            {noWayInWords(at.name, offer?.name, own)}
          </p>
        )}
        {unsaid &&
          !decides &&
          (noLink === undefined ? (
            <p role="status" className="text-meta text-muted-foreground">
              {unheardWords(offer?.name)}
            </p>
          ) : (
            <p role="alert" className="text-meta text-destructive">
              {noLink}
            </p>
          ))}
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
        {before && nth === 0 && (waiting || lost) && (
          <Button
            variant="link"
            className="justify-self-start px-0"
            disabled={dropping || lets === "asking"}
            onClick={chooseAnew}
          >
            Invite someone else
          </Button>
        )}
        {failed && (
          <p role="alert" className="text-meta text-destructive">
            {failed}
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
          {made && !lost && (
            <span className="mr-auto text-meta text-muted-foreground">
              {out
                ? "Its time ran out."
                : `Good until ${clock(made.invitation.until)}${decides ? "" : " · not used yet"}`}
            </span>
          )}
          {stands.state === "choosing" && (
            <Button disabled={!ready} onClick={() => void make()}>
              Make a link
            </Button>
          )}
          {waiting && id !== undefined && (
            <Button variant="ghost" onClick={cancel}>
              {asks ? "Keep out" : "Cancel the invitation"}
            </Button>
          )}
          {asks && offer && (
            <Button
              disabled={lets === "asking" || now < asks.since + READ_FIRST}
              onClick={() => void letsIn(asks)}
            >
              Let in as {offer.name}
            </Button>
          )}
          {(out || lost || stands.state === "refused") && (
            <Button variant="outline" onClick={anew}>
              {out || lost ? "Make a new one" : "Try again"}
            </Button>
          )}
          {stands.state !== "choosing" && !asks && (
            <Button onClick={() => onClose(stands.state === "joined")}>
              Done
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
