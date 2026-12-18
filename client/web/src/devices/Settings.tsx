/**
 * Settings → Devices (ADR 0124, decisions 3 and 4; SE5): the devices the
 * machine picked under "Settings for" lets in at its door, as that
 * machine keeps them, and Remove, which cuts one from it at once, or from
 * every machine the window reaches. A device joins by asking at a door:
 * the window asks the Person then (`AskingDialog.tsx`), so nothing here adds
 * one. An admin sees every device; a member their own, and invites more; a
 * viewer their own alone, as the engine says each (`devicesOf`; #4060).
 *
 * Under them, while that machine expects another to bring a Task (ADR
 * 0125, decision 4), which machine, into which Project and until when:
 * it leaves the list as the Task arrived, and Remove ends it at once.
 *
 * Over them, in a browser that has pushes, whether this device takes
 * them (SE7; `push.ts`): the switch the phone's list asks with once, and
 * a push to try it by, from the machine shown.
 */
import { useCallback, useEffect, useState } from "react"
import type { Guest, PairedDevice } from "@banda/contract/network"
import { Button } from "@banda/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import { Empty, EmptyDescription, EmptyTitle } from "@banda/ui/components/empty"
import { Group, RowFrame, Rows } from "@banda/ui/components/setting-row"
import { toast } from "@banda/ui/components/sonner"
import { Spinner } from "@banda/ui/components/spinner"
import { Switch } from "@banda/ui/components/switch"
import { useAct } from "@banda/ui/hooks/use-act"
import { useNow } from "@banda/ui/hooks/use-now"
import { Refused } from "@banda/contract"
import { useRead } from "@banda/ui/hooks/use-read"
import type { SectionProps } from "@banda/ui/settings"
import { clock } from "@banda/core/react"
import { MonitorUpIcon, PlusIcon } from "lucide-react"
import { youMay } from "../settings/roles"
import { hearAsking, named, type Reached } from "./asking"
import { InviteDialog } from "./InviteDialog"
import { Recovery } from "./Recovery"
import { devicesOf, pairedWords, remove, removeOwn } from "./paired"
import { type Stand, turnOff, turnOn, useStand } from "./push"
import { KIND_ICONS, useReached } from "./reached"
import { type Reach, reachOf, useBesides, Where } from "./Where"

export function DevicesSettings({ engine }: SectionProps) {
  const [here, ...hosts] = useReached(engine)
  // The machine shown, and the others the window reaches.
  const at = hosts.find((one) => one.engine === engine) ?? here!
  const others = [here!, ...hosts].filter((one) => one !== at)
  // Read again as a device is removed here, and as one that asked is
  // answered, which is when one joins.
  const [round, setRound] = useState(0)
  useEffect(
    () => hearAsking(engine, () => setRound((round) => round + 1)),
    [engine]
  )
  const read = useCallback(
    async () => {
      const seen = await devicesOf(engine)
      // Who may only read invites nothing. A refusal of the right reads as
      // none, and the devices show still; a connection lost reads again.
      const works =
        !seen.own ||
        (await engine.call("members.list", {}).then(
          (members) => youMay(members, "write"),
          (no: unknown) => {
            if (no instanceof Refused) return false
            throw no
          }
        ))
      // Which the caller may remove, the engine says, and it alone (#4169).
      // One from before it says none, and the rule it kept stands here: one
      // who is no admin removes only where the engine says which device
      // asks (#4158), and never a machine's own window, which pairs itself
      // again (ADR 0124, decision 6), nor the device in use, removed from
      // another.
      const kept = works && (!seen.own || seen.calling !== undefined)
      const removable =
        seen.removable ??
        (kept ? seen.devices : [])
          .filter((one) => !one.here && one.id !== seen.calling)
          .map((one) => one.id)
      return { ...seen, works, removable }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps -- a new round reads again
    [engine, round]
  )
  const listed = useRead(read)
  const [removing, setRemoving] = useState<PairedDevice>()
  const [inviting, setInviting] = useState(false)
  const now = useNow(60_000)

  if (listed.state === "loading") return <Spinner />
  // The pushes of the caller's own device are theirs whatever the machine
  // refuses. An engine from before it says a Person their own devices lets
  // an admin alone read them, which to another is no error.
  if (listed.state === "refused")
    return (
      <div className="flex flex-col gap-3">
        <Pushes at={at} all={[at, ...others]} />
        {listed.refusal.code === "forbidden" ? (
          <p className="text-meta text-muted-foreground">
            An admin of {at.name} sees the devices that reach it.
          </p>
        ) : (
          <p className="text-ui text-destructive">{listed.refusal.message}</p>
        )}
      </div>
    )
  const {
    devices,
    pushed,
    guests,
    doors,
    relay,
    calling,
    recovery,
    makes_recovery,
    own,
    works,
    removable,
  } = listed.value
  const removes = removable.length > 0
  // A device reaches the machine only where its door is served beyond it
  // (ADR 0152, decision 3), or through its relay (ADR 0177, decision 5):
  // an invitation of one served nowhere is none. An engine from before
  // its doors says none.
  const served = (doors?.length ?? 0) > 0 || relay !== undefined
  return (
    <div className="flex flex-col gap-3">
      <Pushes at={at} all={[at, ...others]} />
      <Group
        title={own ? `Yours on ${at.name}` : `On ${at.name}`}
        action={
          served &&
          works && (
            <Button
              size="sm"
              variant="outline"
              onClick={() => setInviting(true)}
            >
              <PlusIcon />
              Invite a device…
            </Button>
          )
        }
      >
        <Rows>
          {devices.length === 0 && (
            <Empty>
              <EmptyTitle>
                {own
                  ? `No device of yours has joined ${at.name} yet`
                  : `No device has joined ${at.name} yet`}
              </EmptyTitle>
              {/* The engine asks an admin alone about one that asks. */}
              {!own && (
                <EmptyDescription>
                  Open {at.name}'s address in a browser or on the phone. Its
                  request shows in this window.
                </EmptyDescription>
              )}
            </Empty>
          )}
          {devices.map((device) => {
            const Icon = KIND_ICONS[device.kind]
            return (
              <div
                key={device.id}
                data-device={device.id}
                className="flex items-center gap-3 px-3 py-2.5"
              >
                <Icon
                  aria-hidden
                  className="size-4 shrink-0 text-muted-foreground"
                />
                <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className="flex items-center gap-2">
                    <span className="truncate text-ui font-medium">
                      {device.name}
                    </span>
                  </span>
                  <span className="truncate text-meta text-muted-foreground">
                    {pairedWords(
                      device,
                      now,
                      devices.find((one) => one.id === device.added_by)?.name,
                      calling
                    )}
                    {pushed?.includes(device.id) && " · takes pushes"}
                  </span>
                </div>
                {removable.includes(device.id) && (
                  <Button
                    size="sm"
                    variant="ghost"
                    aria-label={`Remove ${device.name}…`}
                    onClick={() => setRemoving(device)}
                  >
                    Remove…
                  </Button>
                )}
              </div>
            )
          })}
        </Rows>
      </Group>
      <p className="px-1 text-meta text-muted-foreground">
        Each device reaches {at.name} as you, by a key of its own.{" "}
        {removes
          ? `Remove one and it is cut from ${at.name} at once.`
          : `An admin of ${at.name} sees every device, and removes one.`}
        {own && removes && ` An admin of ${at.name} sees every device.`}
      </p>
      {/* The phrase is its maker's alone: the engine says who (#4210). */}
      {makes_recovery && (
        <Recovery
          engine={engine}
          made={recovery}
          onChanged={() => setRound((round) => round + 1)}
        />
      )}
      {guests.length > 0 && (
        <Expected
          engine={engine}
          guests={guests}
          now={now}
          onRemoved={() => setRound((round) => round + 1)}
        />
      )}
      {!served && !own && (
        <p className="px-1 text-meta text-muted-foreground">
          To invite a device by a link or a QR code, serve {at.name}'s door on
          your tailnet.
        </p>
      )}
      {inviting && (
        <InviteDialog
          at={at}
          // An admin alone hands a device the other machines: one of
          // another Person's joins this machine, and no more.
          others={own ? [] : others}
          relay={relay}
          own={own}
          onClose={() => {
            setInviting(false)
            // A device may have come in as it closed: read the list again.
            setRound((round) => round + 1)
          }}
        />
      )}
      {removing && (
        <RemoveDevice
          key={removing.id}
          device={removing}
          at={at}
          // Another Person's device is theirs on this machine alone.
          others={own ? [] : others}
          own={own}
          onClose={(changed) => {
            setRemoving(undefined)
            if (changed) setRound((round) => round + 1)
          }}
        />
      )}
    </div>
  )
}

/** The machines this one expects, each to bring one Task into one
 * Project, a day at most. */
function Expected({
  engine,
  guests,
  now,
  onRemoved,
}: {
  engine: SectionProps["engine"]
  guests: readonly Guest[]
  now: number
  onRemoved: () => void
}) {
  // The machine's Projects, for their names.
  const read = useCallback(() => engine.call("projects.list", {}), [engine])
  const projects = useRead(read)
  const { busy, problem, act } = useAct()
  const nameOf = (guest: Guest) =>
    (projects.state === "ready"
      ? projects.value.find((one) => one.id === guest.project)?.name
      : undefined) ?? "a Project"
  return (
    <>
      <Group title="Expected, to bring a Task">
        <Rows>
          {guests.map((guest) => (
            <div
              key={guest.id}
              data-guest={guest.id}
              className="flex items-center gap-3 px-3 py-2.5"
            >
              <MonitorUpIcon
                aria-hidden
                className="size-4 shrink-0 text-muted-foreground"
              />
              <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className="truncate text-ui font-medium">
                  {guest.name}
                </span>
                <span className="truncate text-meta text-muted-foreground">
                  Into {nameOf(guest)} · until {clock(guest.until, now)}
                </span>
              </div>
              <Button
                size="sm"
                variant="ghost"
                disabled={busy}
                aria-label={`Remove ${guest.name}`}
                onClick={() =>
                  void act(async () => {
                    await engine.command("network.remove", { device: guest.id })
                    onRemoved()
                  }, "Remove")
                }
              >
                Remove
              </Button>
            </div>
          ))}
        </Rows>
      </Group>
      {problem && (
        <p role="alert" className="px-1 text-meta text-destructive">
          {problem}
        </p>
      )}
    </>
  )
}

/** What the switch's row says. */
const PUSH_WORDS =
  "An Agent's call reaches this device while you are not looking at Banda."

/** What it says where the switch cannot be turned here, and why. */
const PUSH_FIXED: Partial<Record<Stand, string>> = {
  home: "On an iPhone, Banda takes pushes once it is on the Home Screen: tap Share, then Add to Home Screen, and open it from there.",
  denied:
    "The browser blocks notifications from this page. Allow them in its settings, then turn this on.",
}

/** Whether this device takes pushes, and a push from `at` to try it by.
 * Nothing in Banda's app, which takes none. */
function Pushes({ at, all }: { at: Reached; all: readonly Reached[] }) {
  const stand = useStand()
  const { busy, problem, act } = useAct()
  if (stand === "none") return null
  const engines = all.map((one) => one.engine)
  const turn = (on: boolean) =>
    act<unknown>(() => (on ? turnOn(engines) : turnOff(engines)), "Pushes")
  const send = () =>
    act(async () => {
      await at.engine.command("network.push_try", {})
      toast(`${at.name} pushed to this device`)
    }, "Send")
  const fixed = PUSH_FIXED[stand]
  return (
    <Group title="This device">
      <Rows>
        <RowFrame
          dataKey="push"
          title="Pushes"
          about={fixed ?? PUSH_WORDS}
          wrong={problem ? [problem] : undefined}
        >
          {fixed ? (
            <Switch label="Pushes" on={false} disabled />
          ) : (
            <Switch
              label="Pushes"
              on={stand === "on"}
              onChange={(on) => !busy && void turn(on)}
            />
          )}
        </RowFrame>
        {stand === "on" && (
          <RowFrame
            dataKey="push-try"
            title="Send a test push"
            about={`From ${at.name}, to this device.`}
          >
            <Button
              size="sm"
              variant="outline"
              disabled={busy}
              onClick={() => void send()}
            >
              Send
            </Button>
          </RowFrame>
        )}
      </Rows>
    </Group>
  )
}

function RemoveDevice({
  device,
  at,
  others,
  own,
  onClose,
}: {
  device: PairedDevice
  at: Reached
  others: readonly Reached[]
  /** The caller is no admin of `at`: it removes one of their own. */
  own: boolean
  /** `changed`: it was removed, or refused, which may say the row changed
   * meanwhile, as another's now. */
  onClose: (changed: boolean) => void
}) {
  const [where, setWhere] = useState<Reach>("every")
  const said = useBesides(at, others)
  const { busy, problem, act } = useAct()
  const go = () =>
    act(async () => {
      if (own) {
        await removeOwn(at.engine, device)
        return onClose(true)
      }
      const also = reachOf(where, others, said)
      const { missed } = await remove(at.engine, device, also)
      if (missed.length > 0)
        toast(`${device.name} still reaches ${named(missed)}`, {
          description: "Remove it there once this window reaches it.",
        })
      onClose(true)
    }, "Remove")
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && onClose(problem !== undefined)}
    >
      <DialogContent showCloseButton={false} className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Remove {device.name}?</DialogTitle>
          <DialogDescription>
            {/* One who is no admin lets it in again by an invitation. */}
            {own
              ? `It is cut from ${at.name} at once. To come back, invite it again.`
              : "It is cut at once. To come back it asks again, with a new code."}
          </DialogDescription>
        </DialogHeader>
        <Where
          at={at}
          said={said}
          value={where}
          onChange={setWhere}
          label="Where it is removed"
          leaves
          line={(machines) => `It leaves your network: ${machines}.`}
          every={(machines) => ({
            title: "From every machine",
            about: `${machines}.`,
          })}
          network={(machines, apart) => ({
            title: `Only from ${machines}`,
            about: `It keeps reaching ${apart}.`,
          })}
        />
        {problem && (
          <p role="alert" className="text-meta text-destructive">
            {problem}
          </p>
        )}
        <DialogFooter>
          <Button
            variant="outline"
            disabled={busy}
            onClick={() => onClose(problem !== undefined)}
          >
            Cancel
          </Button>
          <Button
            variant="outline"
            className="text-destructive hover:text-destructive"
            disabled={busy || !said}
            onClick={() => void go()}
          >
            Remove {device.name}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
