/** Settings → Machines → Add (ADR 0095, decision 3, ADR 0152). */
import {
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react"
import { type Door, doorIn, type Engine } from "@banda/contract"
import type { Named } from "@banda/contract/machines"
import { Button } from "@banda/ui/components/button"
import { Input } from "@banda/ui/components/input"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { Keyed } from "@banda/ui/components/setting-row"
import { Spinner } from "@banda/ui/components/spinner"
import { useRead } from "@banda/ui/hooks/use-read"
import { useAsk } from "./machine-settings"
import { cn } from "@banda/ui/lib/utils"
import { CheckIcon } from "lucide-react"
import {
  doorWords,
  type Joined,
  HostsContext,
  type HostTest,
  type Shown,
} from "@banda/core/react"
import { device } from "../boot"
import { PLACES } from "./names"
import { join, type Joining, Kept, KeyRefused, Stopped } from "./join"
import { Copyable } from "@banda/ui/components/copyable"
import {
  addedWords,
  broughtWords,
  foundNamed,
  installSteps,
  type Settled,
  settleWords,
  testWords,
  nearOffered,
  Told,
} from "./machines"
import { bringIn } from "../devices/asking"
import { reachedNow } from "../devices/reached"

import { type ClaudeThere, SignInClaude, TestFound } from "./MachineConnection"
import { preview, settleAdded } from "./adding"

/** Install running on machine `name`: each step its `install.sh` said
 * so far, in words, the last with a spinner, and Cancel. */
function Installing({
  name,
  lines,
  cancel,
}: {
  name: string
  lines: readonly string[]
  cancel: () => void
}) {
  const steps = installSteps(lines, name)
  return (
    <div
      role="status"
      className="flex items-start gap-3 rounded-control bg-foreground/5 px-3 py-2.5 text-ui"
    >
      <MachineIcon
        icon="server"
        size={20}
        className="mt-0.5 text-muted-foreground"
      />
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <div className="font-medium">Installing Banda on {name}</div>
        {steps.length === 0 && (
          <div className="flex items-center gap-2 text-meta text-muted-foreground">
            <Spinner className="size-3" />
            Reaching {name}
          </div>
        )}
        {steps.map((step) => (
          <div
            key={step.words}
            className={cn(
              "flex items-center gap-2 text-meta",
              step.done ? "text-muted-foreground" : "text-foreground"
            )}
          >
            {step.done ? (
              <CheckIcon className="size-3" />
            ) : (
              <Spinner className="size-3" />
            )}
            {step.words}
          </div>
        ))}
      </div>
      <Button
        size="sm"
        variant="ghost"
        className="self-center"
        onClick={cancel}
      >
        Cancel
      </Button>
    </div>
  )
}

/** Addresses Add a machine offers under `label`, as chips: one picked
 * is the address, and Add connects there at once. None, nothing. */
function Chips({
  label,
  chips,
  picked,
  busy,
  pick,
}: {
  label: string
  chips: readonly {
    value: string
    title?: string
    shown: ReactNode
    mono?: boolean
  }[]
  picked: string
  busy: boolean
  pick: (value: string) => void
}) {
  if (chips.length === 0) return null
  return (
    <div
      role="group"
      aria-label={label}
      className="flex flex-wrap items-center gap-2 text-meta text-muted-foreground"
    >
      {label}:
      {chips.map(({ value, title, shown, mono }) => (
        <button
          key={value}
          type="button"
          title={title}
          aria-pressed={picked === value}
          disabled={busy}
          onClick={() => pick(value)}
          className={cn(
            "inline-flex items-center gap-1 rounded-control border px-2 py-0.5 text-meta text-foreground hover:bg-accent disabled:opacity-50",
            mono && "font-mono",
            picked === value && "border-ring"
          )}
        >
          {shown}
        </button>
      ))}
    </div>
  )
}

/**
 * Add a machine: the Hosts of `~/.ssh/config` as chips, an address, and
 * Connect, which finds what is there and starts nothing; then Add, which
 * writes it in `hosts.toml` by a key made from the address. The Person
 * types no name: the machine has its own.
 */
export function AddMachine({
  engine,
  here,
  hosts,
  claude,
}: {
  /** This machine's engine. */
  engine: Engine
  /** This machine's name and icon now. */
  here: Named | undefined
  hosts: readonly Shown[]
  claude: ClaudeThere
}) {
  const kept = useContext(HostsContext)
  const reached = hosts.flatMap((one) => one.state.ssh ?? []).join(" ")
  // Read again as a machine comes or goes: none reached is suggested.
  const suggest = useCallback(
    () =>
      device.hosts
        .suggestions()
        .then((all) => all.filter((one) => !reached.split(" ").includes(one))),
    [reached]
  )
  const suggested = useRead(suggest)
  // The machines near on the tailnet (ADR 0152, decision 5), asked as
  // Machines opens: a suggestion, which asks at that door.
  const nearby = useCallback(() => engine.call("network.nearby", {}), [engine])
  const near = useRead(nearby)
  const [address, setAddress] = useState("")
  const [answer, setAnswer] = useState<{ address: string; test: HostTest }>()
  // A slow Connect may answer after the Person typed another address.
  const found = answer?.address === address.trim() ? answer : undefined
  const [added, setAdded] = useState<{
    name: string
    settled?: Settled
    failed?: string
    /** What it said of the devices it let in there. */
    brought?: string
  }>()
  /**
   * The machine `entry` was added, by `name` until it answers with its
   * own: once it answers, its name and icon are settled beside the others
   * (`settleAdded`), and the Person's devices let in there and its own on
   * the others (`bringIn`), whether Settings is open then or not; what
   * was done, or why not, shows while it is. One listed before, its
   * pairing `renewed`, keeps its name and icon (#5166).
   */
  const followAdded = (entry: Joined, name: string) => {
    setAddress("")
    setAdded({ name })
    const there = kept.engine(entry.name)
    void (async () => {
      const done = await settleAdded(there, entry.name, kept, entry.renewed)
      if (!done) return
      setAdded({ name, ...done })
      const { settled, failed } = done
      // A name that was not written is not what it is called.
      const named = (failed && settled.sameName) ?? settled.named.name
      // As the window reaches them now, which may be after Settings went.
      const others = reachedNow(kept, engine).filter(
        (one) => one.engine !== there
      )
      const did = await bringIn({ engine: there, name: named }, others)
      setAdded({ name, ...done, brought: broughtWords(named, did) })
    })()
  }
  // The machine Install set up and Add added, by its address: what its
  // Agents need there is offered next.
  const [installed, setInstalled] = useState<{ ssh: string; name: string }>()
  const { busy, doing, problem, ask } = useAsk()
  // A machine asked at its door (ADR 0152): who answered there, the code
  // its Person allows, and how to stop asking.
  const [joining, setJoining] = useState<Joining & { stop: () => void }>()
  // The relay that refused this device, and its key to send for its list.
  const [refusedBy, setRefusedBy] = useState<KeyRefused>()
  // The address nothing was asked at, as this window could not come in
  // there as its Person, and why.
  const [held, setHeld] = useState<{ address: string; why: Kept }>()
  // An asking ends with the form that shows it: none goes on unseen.
  const asked = useRef<() => void>(undefined)
  useEffect(() => () => asked.current?.(), [])
  const joinAt = (at: Door, address: string, anyway: boolean) =>
    void ask(async () => {
      setAnswer(undefined)
      const asking = join(
        at,
        (said) => setJoining({ ...said, stop: asking.stop }),
        anyway ? undefined : engine
      )
      asked.current = asking.stop
      try {
        const { entry, name } = await asking.done
        followAdded(entry, name)
      } catch (error) {
        if (error instanceof KeyRefused) setRefusedBy(error)
        if (error instanceof Kept) setHeld({ address, why: error })
        if (!(error instanceof Stopped)) throw error
      } finally {
        asked.current = undefined
        setJoining(undefined)
      }
    }, "Looking for its door…")
  // One at a time: a second's answer could come before the first's. By an
  // invitation this window brings its Person's network, or not (`anyway`).
  const connect = (to: string, anyway = false) => {
    const ssh = to.trim()
    if (!ssh || busy) return
    setAdded(undefined)
    setInstalled(undefined)
    setRefusedBy(undefined)
    setHeld(undefined)
    // A door's address, or an invitation's link: this device asks there.
    const at = doorIn(ssh)
    if (at === "cut")
      return void ask(() =>
        Promise.reject(
          new Told(
            "This invitation does not read: its link may be cut short. Make a new one on that machine."
          )
        )
      )
    if (at) return joinAt(at, ssh, anyway)
    void ask(async () => {
      setAnswer(undefined)
      setAnswer({ address: ssh, test: await device.hosts.test(ssh, null) })
    }, `Looking at ${ssh}…`)
  }
  const words = found && testWords(found.test, found.address)
  const { already, settled } = found ? preview(found, here, hosts) : {}
  // By the name Connect found, until it answers with its own.
  const addAt = async (ssh: string, name: string | undefined) => {
    const entry = await device.hosts.add({ ssh })
    setAnswer(undefined)
    followAdded(entry, name ?? entry.name)
  }
  const add = () => {
    if (!found) return
    const ssh = found.address
    const name = settled?.sameName ?? settled?.named.name
    void ask(() => addAt(ssh, name), "Adding…")
  }
  // Install, where Connect found no Banda (ADR 0119, decision 8): the
  // machine downloads it and puts it in place, saying each step; then
  // Connect again, and Add, which starts its engine.
  const [installing, setInstalling] = useState<{
    address: string
    lines: string[]
  }>()
  const install = () => {
    if (!found || busy) return
    const ssh = found.address
    setAdded(undefined)
    setInstalled(undefined)
    setInstalling({ address: ssh, lines: [] })
    void ask(async () => {
      try {
        await device.hosts.install(ssh, (line) =>
          setInstalling((now) =>
            now?.address === ssh
              ? { address: ssh, lines: [...now.lines, line] }
              : now
          )
        )
        const test = await device.hosts.test(ssh, null)
        setAnswer({ address: ssh, test })
        if (test.state === "found") {
          const name = foundNamed(test, ssh)?.name
          await addAt(ssh, name)
          setInstalled({ ssh, name: name ?? ssh })
        }
      } finally {
        setInstalling(undefined)
      }
    }, `Installing Banda on ${ssh}…`)
  }
  const chips = suggested.state === "ready" ? suggested.value : []
  const nearChips =
    near.state === "ready"
      ? nearOffered(
          near.value,
          hosts.map(({ state }) => state)
        )
      : []
  const pick = (value: string) => {
    setAddress(value)
    connect(value)
  }
  return (
    <Keyed dataKey={PLACES.add.key} className="flex flex-col gap-2 px-3 py-3">
      <div className="flex flex-wrap items-baseline gap-x-2">
        <span className="text-ui font-medium">{PLACES.add.title}</span>
        <span className="text-meta text-muted-foreground">
          Banda reads its name and icon.
        </span>
      </div>
      <Chips
        label="On your tailnet"
        chips={nearChips.map((one) => ({
          value: one.door,
          title: doorWords(one.door),
          shown: (
            <>
              <MachineIcon icon="server" />
              {one.name}
            </>
          ),
        }))}
        picked={address}
        busy={busy}
        pick={pick}
      />
      <Chips
        label="From ~/.ssh/config"
        chips={chips.map((chip) => ({ value: chip, shown: chip, mono: true }))}
        picked={address}
        busy={busy}
        pick={pick}
      />
      <form
        className="flex gap-2"
        onSubmit={(event) => {
          event.preventDefault()
          connect(address)
        }}
      >
        <Input
          aria-label="Address of the machine to add"
          placeholder="Name, user@machine, or a link"
          value={address}
          spellCheck={false}
          className="h-8 flex-1 font-mono text-meta"
          onChange={(event) => {
            // What Connect found is of the address it looked at.
            setAddress(event.target.value)
            setAnswer(undefined)
          }}
        />
        <Button
          type="submit"
          variant="outline"
          disabled={busy || !address.trim()}
        >
          Connect
        </Button>
      </form>
      {doing && !installing && !joining && (
        <p className="flex items-center gap-2 text-meta text-muted-foreground">
          <Spinner className="size-3" />
          {doing}
        </p>
      )}
      {joining && (
        <div
          role="status"
          className="flex flex-col gap-2 rounded-control border px-3 py-2.5"
        >
          <div className="flex flex-wrap items-baseline gap-x-2">
            <span className="text-ui font-medium">{joining.name}</span>
            <span className="text-meta text-muted-foreground">
              {joining.relayed
                ? `through ${doorWords(joining.door)}`
                : `at its door, ${doorWords(joining.door)}`}
            </span>
          </div>
          {joining.code ? (
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <span
                aria-label="Code"
                className="font-mono text-ui tracking-wide whitespace-nowrap"
              >
                {joining.code}
              </span>
              <span className="min-w-0 flex-1 text-meta text-muted-foreground">
                Allow this code on {joining.name}, or on a device {joining.name}{" "}
                already lets in. It waits 5 minutes.
              </span>
            </div>
          ) : (
            <p className="flex items-center gap-2 text-meta text-muted-foreground">
              <Spinner className="size-3" />
              Asking {joining.name}…
            </p>
          )}
          <div className="flex justify-end">
            <Button size="sm" variant="ghost" onClick={joining.stop}>
              Cancel
            </Button>
          </div>
        </div>
      )}
      {installing && (
        <Installing
          name={installing.address}
          lines={installing.lines}
          cancel={() => void device.hosts.cancelInstall(installing.address)}
        />
      )}
      {found && words && !installing && (
        <div className="-mx-2.5">
          <TestFound
            test={found.test}
            words={words}
            icon={
              settled?.named.icon ??
              (found.test.state === "missing" ? "server" : undefined)
            }
            actions={
              <>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => setAnswer(undefined)}
                >
                  Cancel
                </Button>
                {found.test.state === "missing" ? (
                  <Button size="sm" disabled={busy} onClick={install}>
                    Install Banda on {found.address}
                  </Button>
                ) : (
                  words.found &&
                  !already && (
                    <Button size="sm" disabled={busy} onClick={add}>
                      Add
                    </Button>
                  )
                )}
              </>
            }
          >
            {already && (
              <div className="text-meta text-muted-foreground">
                {already.named.name} is added already.
              </div>
            )}
            {settled &&
              settleWords(settled).map((line) => (
                <div key={line} className="text-meta text-muted-foreground">
                  {line}
                </div>
              ))}
          </TestFound>
        </div>
      )}
      {added && (
        <p role="status" className="text-meta text-muted-foreground">
          {addedWords(added.name, added.settled, added.failed)}
          {added.brought && ` ${added.brought}`}
        </p>
      )}
      {installed && (
        <SignInClaude
          claude={claude}
          ssh={installed.ssh}
          name={added?.settled?.named.name ?? installed.name}
        />
      )}
      {problem && (
        <p role="alert" className="text-meta text-destructive">
          {problem}
        </p>
      )}
      {refusedBy && problem === refusedBy.message && (
        <KeyToList refused={refusedBy} />
      )}
      {held?.address === address.trim() && problem === held.why.message && (
        <div className="flex flex-col items-start gap-2">
          <div className="flex gap-2">
            {held.why.again && (
              <Button
                size="sm"
                variant="outline"
                onClick={() => connect(address)}
              >
                Try again
              </Button>
            )}
            <Button
              size="sm"
              variant={held.why.again ? "ghost" : "outline"}
              onClick={() => connect(address, true)}
            >
              Join anyway
            </Button>
          </div>
          <span className="text-meta text-muted-foreground">
            Unless {held.why.name} is your own, you join it as someone new: the
            machines you already joined will not know it is you.
          </span>
        </div>
      )}
    </Keyed>
  )
}

/** This device's key, for the list of the relay that refused it (ADR
 * 0177, decision 6): kept by hand, so a new invitation is asked for once
 * the key is on it. */
function KeyToList({ refused }: { refused: KeyRefused }) {
  return (
    <div className="flex flex-col gap-2">
      <span className="text-meta text-muted-foreground">This device’s key</span>
      <Copyable text={refused.key} label="Copy the key" />
      <span className="text-meta text-muted-foreground">
        Send it to whoever keeps {refused.relay}’s list, then ask for a new
        invitation.
      </span>
    </div>
  )
}
