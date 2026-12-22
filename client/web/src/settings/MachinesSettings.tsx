/**
 * Settings → Machines (ADR 0095, decision 9): this machine's name and
 * icon, which its own engine writes in its `machine.toml`, and when it
 * stays awake (ADR 0097); each other machine of `hosts.toml`, whose row
 * opens in place, its battery and why it is awake while it is live, its
 * name and icon and whether it stays awake on power written on that
 * machine through its engine while it is live, its address and its
 * `banda` written in `hosts.toml` through the desktop. `AddMachine` finds
 * and adds a machine (decision 3). Every write here is the
 * Person's: the engines take them as theirs, and the desktop's calls are
 * the window's.
 */
import {
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
} from "react"
import type { Engine } from "@banda/contract"
import type { Serving } from "@banda/contract/network"
import type { MachineIcon as Icon, Named } from "@banda/contract/machines"
import { tomlOf } from "@banda/contract/settings"
import { Button } from "@banda/ui/components/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@banda/ui/components/card"
import { Input } from "@banda/ui/components/input"
import { MachineIcon, MachineMark } from "@banda/ui/components/machine-icon"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { Spinner } from "@banda/ui/components/spinner"
import { Switch } from "@banda/ui/components/switch"
import { BusySwitch, Stands, SwitchRow } from "./SwitchRow"
import { useAccount } from "@banda/ui/hooks/use-harnesses"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { useRead } from "@banda/ui/hooks/use-read"
import {
  FILE,
  useAsk,
  useAwakeSwitches,
  useRefused,
  withRefused,
  writeMachine,
} from "./machine-settings"
import { cleanNamed, forgetNamed, useStatus } from "@banda/ui/hooks/use-status"
import { shownProjects } from "@banda/ui/lib/projects"
import { cn } from "@banda/ui/lib/utils"
import {
  ChevronDownIcon,
  ChevronRightIcon,
  LaptopIcon,
  PlayIcon,
  PlugZapIcon,
  PowerIcon,
  Undo2Icon,
} from "lucide-react"
import {
  batteryWords,
  doorWords,
  type HostEntry,
  HostsContext,
  type HostTest,
  type Shown,
  useHereNamed,
  useHosts,
} from "@banda/core/react"
import { BatteryIcon } from "@banda/ui/components/battery-icon"
import { device } from "../boot"
import { useTurnsOn } from "../calls/battery"
import { useLookProblems, useLookSettings } from "../look"
import { usePicks } from "./usePicks"
import { MachinePicker } from "./MachinePicker"
import { Members, useMembers, youAreWords } from "./Members"
import { NetworkLine } from "./NetworkLine"
import {
  AWAKE_ROWS,
  type AwakeKey,
  awakeValue,
  awayWords,
  type Beside,
  foundNamed,
  iconWords,
  lidWords,
  NAME_MOST,
  pluggedInThere,
  powerRow,
  renameWords,
  shellLine,
  showRows,
  shownOn,
  testWords,
  OLDER_HERE,
  olderWords,
  saidOlder,
  servedWords,
  Told,
  type Wrote,
} from "./machines"
import {
  buildWords,
  factsWords,
  routeWords,
  stateWords,
} from "../machines/words"
import type { CustomRow, SectionProps } from "@banda/ui/settings"
import { RemoveMachine } from "./RemoveMachine"
import { Keyed, RowFrame } from "@banda/ui/components/setting-row"
import { SettingRow } from "./SettingRow"
import { AWAKE_UNTIL } from "../machines/by-hand"
import { KeepAwakeRow } from "./KeepAwakeRow"
import { UpdatesRow } from "./UpdatesRow"

import { AddMachine } from "./AddMachine"
import { shownBeside } from "./adding"
import {
  type ClaudeThere,
  SignIn,
  SignInClaude,
  TestFound,
} from "./MachineConnection"

/** A name as a field gives it: empty goes back to what Banda finds. */
const nameOf = (text: string) => (text === "" ? null : text)

/** The Harness "Sign in to Claude on <name>" is of. */
const CLAUDE = "claude"

/** The icons the machines in `others` have, each with their names. */
function takenBy(others: readonly Beside[]): ReadonlyMap<Icon, string[]> {
  const taken = new Map<Icon, string[]>()
  for (const { icon, name } of others)
    if (icon) taken.set(icon, [...(taken.get(icon) ?? []), name])
  return taken
}

/** How often an open row reads its machine's last round trip. */
const ROUND_TRIP_EVERY = 5000

/** `engine`'s last round trip in ms while `on`, read again as its pings
 * go on; none before one came. */
function useRoundTrip(engine: Engine, on: boolean): number | undefined {
  const watch = useCallback(
    (changed: () => void) => {
      if (!on) return () => {}
      const timer = setInterval(changed, ROUND_TRIP_EVERY)
      return () => clearInterval(timer)
    },
    [on]
  )
  return useSyncExternalStore(watch, () => (on ? engine.roundTrip : undefined))
}

export function MachinesSettings({ engine, lit, run }: SectionProps) {
  const hosts = useHosts()
  const here = useHereNamed()
  // "Sign in to Claude on <name>": a terminal here, a shell of a Project
  // here, that runs Claude there over ssh; the App that answers
  // `run.command@1` opens it, so not from a dialog of the settings.
  const { listed } = useProjects(engine)
  const project =
    listed.state === "ready"
      ? shownProjects(listed.value).find((one) => !one.missing)?.id
      : undefined
  const claude = useMemo<ClaudeThere>(
    () => ({
      project,
      open:
        run &&
        project !== undefined &&
        (async (ssh) => {
          const line = shellLine(await device.hosts.terminalArgs(ssh, "claude"))
          run("run.command@1", { line: `ssh ${line}`, project })
        }),
    }),
    [project, run]
  )
  return (
    <>
      <ThisMachine engine={engine} named={here} hosts={hosts} lit={lit} />
      <Card size="sm" role="group" aria-label="Other machines">
        <CardHeader>
          <CardTitle>Other machines</CardTitle>
          <CardDescription>
            Whose Projects this window shows. Changes apply at once.
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col border-t px-0">
          {hosts.length === 0 && (
            <p className="px-(--card-spacing) py-3 text-ui text-muted-foreground">
              No other machine yet. Add one below, and its Projects show under
              its name.
            </p>
          )}
          {hosts.map((host) => (
            <HostRow
              key={host.name}
              home={engine}
              host={host}
              lit={lit}
              run={run}
              others={shownBeside(here, hosts, host.name)}
              claude={claude}
            />
          ))}
          <AddMachine
            engine={engine}
            here={here}
            hosts={hosts}
            claude={claude}
          />
        </CardContent>
      </Card>
      {hosts.length > 0 && <ShowCard name={here?.name} />}
    </>
  )
}

/** Show (ADR 0095, decision 9): how this machine's windows name the
 * machines, the two keys of `[machines]` in `sidebar.toml`, shown only
 * here, and only with another machine, as with one nothing is named. */
function ShowCard({ name }: { name?: string }) {
  const keyed = useLookSettings()["sidebar.toml"]
  const problems = useLookProblems().filter(({ path }) =>
    path.endsWith("/sidebar.toml")
  )
  const here = name ?? "this machine"
  return (
    <Card size="sm" role="group" aria-label="Show" className="pb-0">
      <CardHeader>
        <CardTitle>Show</CardTitle>
        <CardDescription>
          How windows on {here} show the machines.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col divide-y border-t px-0 *:px-(--card-spacing)">
        {showRows(here).map((row) => (
          <SettingRow
            key={row.key}
            row={row}
            setting={keyed?.[row.key]}
            problems={problems.filter((one) => one.key === row.key)}
            Custom={row.key === "machines.rows" ? OnTasks : undefined}
          />
        ))}
      </CardContent>
    </Card>
  )
}

/** Another machine's icon on its Tasks, on or off (#4821): the new list
 * draws `named` and `icon` alike, so the file's three ways are two here;
 * on writes `icon`, as the row says. */
const OnTasks: CustomRow = ({ row, setting, set }) => (
  <Switch
    label={row.title}
    on={setting?.value !== "off"}
    onChange={(on) => set(tomlOf(on ? "icon" : "off"))}
  />
)

/** This machine: its icon, which opens the picker; its name; what it is,
 * as its engine says; and when it stays awake, as the look reads its
 * machine.toml, with what its lid does where it has a battery. */
function ThisMachine({
  engine,
  named,
  hosts,
  lit,
}: {
  engine: Engine
  named: Named | undefined
  hosts: readonly Shown[]
  lit?: string
}) {
  const status = useStatus(engine)
  const members = useMembers(engine)
  const read = useCallback(() => engine.call("machines.get", {}), [engine])
  const naming = useRead(read)
  const { listed } = useProjects(engine)
  const { busy, problem, ask } = useAsk()
  const keyed = useLookSettings()[FILE]
  // Why the Person may not change machine.toml here, as a member at this
  // machine's door: its rows say so, and offer no change.
  const refused = useRefused(engine, FILE, true, members.read)
  const got = naming.state === "ready" ? naming.value : undefined
  // What Banda finds, which a key machine.toml leaves out takes; each
  // cleaned as a welcome's is, as a hand edit of machine.toml may say
  // anything.
  const found = got && cleanNamed(got.found, "")
  const now = named ?? (got && cleanNamed(got, ""))
  const project =
    listed.state === "ready" ? shownProjects(listed.value)[0] : undefined
  const awake = useAwakeSwitches(engine, keyed, got, ask)
  const set = (key: "name" | "icon", value: string | null) =>
    ask(() => writeMachine(engine, key, value).catch(saidOlder(OLDER_HERE)))
  const pick = usePicks((icon: Icon) => set("icon", icon))
  if (!now)
    return (
      <Card size="sm">
        <Spinner />
      </Card>
    )
  // Its model only where it says one cleanly (ADR 0095, decision 9).
  const facts = factsWords([got?.model, got?.system])
  const build =
    status.state === "open"
      ? /^banda (\S+)/.exec(status.engine)?.[1]
      : undefined
  // What machine.toml changed of what Banda finds, to take out.
  const changed = found
    ? (["name", "icon"] as const).filter((key) => now[key] !== found[key])
    : []
  return (
    <Card
      size="sm"
      role="group"
      aria-label="This machine"
      data-key="this"
      className={cn(lit === "this" && "ring-2 ring-primary/60")}
    >
      <CardHeader>
        <CardTitle>This machine</CardTitle>
        <CardDescription>
          {withRefused(
            "Every window shows this machine by this name and icon.",
            refused
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col border-t px-0 pt-3">
        <Keyed
          dataKey="name"
          className="flex flex-wrap items-center gap-3 px-(--card-spacing) pb-3"
        >
          {refused ? (
            <span className="flex items-center gap-2 text-ui font-medium">
              <Keyed dataKey="icon">
                <MachineIcon icon={now.icon} size={20} />
              </Keyed>
              {now.name}
            </span>
          ) : (
            <>
              <Keyed around dataKey="icon" className="rounded-control">
                <Popover>
                  <PopoverTrigger
                    render={
                      <Button
                        variant="outline"
                        className="size-11 p-0"
                        aria-label="Change this machine's icon"
                        title="Icon"
                      />
                    }
                  >
                    <MachineIcon icon={now.icon} size={20} />
                  </PopoverTrigger>
                  <PopoverContent align="start">
                    <MachinePicker
                      named={now}
                      about={`Written on ${now.name}, for every window.`}
                      taken={takenBy(shownBeside(undefined, hosts))}
                      project={project}
                      onName={(name) => set("name", nameOf(name))}
                      onIcon={pick}
                    />
                  </PopoverContent>
                </Popover>
              </Keyed>
              <NameField
                label="This machine's name"
                value={now.name}
                placeholder={found?.name}
                onCommit={(name) => set("name", nameOf(name))}
              />
              {changed.length > 0 && found && (
                <Button
                  variant="ghost"
                  size="icon-sm"
                  className="text-muted-foreground"
                  aria-label="Back to what Banda finds"
                  title={`Back to what Banda finds: ${found.name}, the ${iconWords(found.icon)} icon`}
                  disabled={busy}
                  onClick={() =>
                    void ask(async () => {
                      for (const key of changed)
                        await writeMachine(engine, key, null)
                    })
                  }
                >
                  <Undo2Icon />
                </Button>
              )}
            </>
          )}
          <div className="ml-auto text-right text-meta leading-5 text-muted-foreground">
            {facts && <div>{facts}</div>}
            {build && (
              <div
                className="tabular-nums"
                title={status.state === "open" ? status.engine : undefined}
              >
                Banda {build}
              </div>
            )}
          </div>
        </Keyed>
        <div className="divide-y border-t empty:hidden [&>[data-key]]:px-(--card-spacing)">
          <Members engine={engine} name={now.name} {...members} />
        </div>
        {AWAKE_ROWS.map(({ key, title, about }) => (
          <SwitchRow
            key={key}
            dataKey={key}
            title={title}
            about={about(now.name)}
            on={awake.on(key)}
            busy={busy}
            refused={refused}
            onChange={(on) => awake.turn(key, on)}
            className="border-t px-(--card-spacing) py-3 last:pb-0"
          />
        ))}
        <div className="border-t [&>[data-key]]:px-(--card-spacing)">
          <KeepAwakeRow
            name={now.name}
            system={got?.system}
            setting={keyed?.[AWAKE_UNTIL]}
            busy={busy}
            refused={refused}
            onPick={(value) =>
              ask(() =>
                writeMachine(engine, AWAKE_UNTIL, value).then(() => true)
              )
            }
          />
        </div>
        <ServeDoor
          engine={engine}
          name={now.name}
          live
          busy={busy}
          // Off is Banda's own: the line goes.
          onTurn={(on) =>
            void ask(() => writeMachine(engine, "serve-door", on ? true : null))
          }
          dataKey="serve-door"
          refused={refused}
          className="border-t px-(--card-spacing) py-3"
        />
        <div className="border-t [&>[data-key]]:px-(--card-spacing)">
          <UpdatesRow named={now} engine={engine} live refused={refused} />
        </div>
        {got?.battery === true && (
          <p className="flex items-center gap-2 border-t px-(--card-spacing) pt-2.5 text-meta text-muted-foreground">
            <LaptopIcon className="size-3.5 shrink-0" />
            {lidWords(now.name, got.system)}
          </p>
        )}
        {problem && (
          <p
            role="alert"
            className="px-(--card-spacing) pt-2 text-meta text-destructive"
          >
            {problem}
          </p>
        )}
      </CardContent>
    </Card>
  )
}

/** A name in a field, written on Enter or as it loses the focus; an
 * empty one goes back to what Banda finds. */
function NameField({
  label,
  value,
  placeholder,
  onCommit,
}: {
  label: string
  value: string
  placeholder?: string
  onCommit: (name: string) => void
}) {
  const commit = (text: string) => {
    if (text.trim() !== value) onCommit(text.trim())
  }
  return (
    <Input
      // A new name from the machine starts the field afresh.
      key={value}
      aria-label={label}
      defaultValue={value}
      placeholder={placeholder}
      maxLength={NAME_MOST}
      className="h-9 w-56"
      onBlur={(event) => commit(event.currentTarget.value)}
      onKeyDown={(event) => {
        if (event.key === "Enter") commit(event.currentTarget.value)
      }}
    />
  )
}

/**
 * A field of `hosts.toml`'s entry, as main writes it: on Enter, or as it
 * loses the focus unless `enterOnly`, where it goes back to what the
 * entry has, as a half-typed address would be connected to at once.
 * Unless `empty`, an empty one is not written and the field goes back.
 */
function EntryField({
  label,
  value,
  placeholder,
  empty,
  enterOnly,
  onCommit,
}: {
  label: string
  value: string
  placeholder?: string
  empty?: boolean
  enterOnly?: boolean
  onCommit: (text: string) => void
}) {
  const commit = (field: HTMLInputElement) => {
    const now = field.value.trim()
    if (now === "" && !empty) field.value = value
    else if (now !== value) onCommit(now)
  }
  return (
    <Input
      key={value}
      aria-label={label}
      defaultValue={value}
      placeholder={placeholder}
      title={value || undefined}
      spellCheck={false}
      className="h-8 w-64 font-mono text-meta"
      onBlur={(event) => {
        if (enterOnly) event.currentTarget.value = value
        else commit(event.currentTarget)
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") commit(event.currentTarget)
      }}
    />
  )
}

/**
 * Another machine of `hosts.toml`, which opens in place: as a link names
 * it (`machines/<key>`), or as the Person opens it. Its name and icon,
 * and whether it stays awake on power, are written on it, through its
 * engine, and only while it is live: one sent while it is away would wait
 * for it, and the Person would not see it go.
 */
function HostRow({
  home,
  host,
  lit,
  run,
  others,
  claude,
}: {
  /** This machine's engine. */
  home: Engine
  host: Shown
  lit?: string
  run?: SectionProps["run"]
  /** The other machines shown, this one's too, for the picker's grey. */
  others: readonly Beside[]
  claude: ClaudeThere
}) {
  const kept = useContext(HostsContext)
  const { name: key, named, state, power } = host
  const { name } = named
  // Its battery, while it is live (ADR 0097, decision 7), and why it is
  // awake, with how many of its Agents' Turns run: under its Battery, or
  // as Awake where it has none.
  const battery = power?.battery
  const turns = useTurnsOn(key)
  const awake = powerRow(power, turns)
  // Opened or closed here, until a link names another row.
  const [toggled, setToggled] = useState<{ lit?: string; open: boolean }>()
  const open = toggled && toggled.lit === lit ? toggled.open : lit === key
  const { busy, doing, problem, ask } = useAsk()
  // What Test found, while the machine stays in the state it was in.
  const [tested, setTested] = useState<{ in: string; test: HostTest }>()
  const [removing, setRemoving] = useState(false)
  const live = state.state === "live"
  // Who is a member there, and as what the Person is, while it is live.
  const members = useMembers(kept.engine(key), live)
  const youAre = live ? youAreWords(members.read) : undefined
  // Why the Person may not change its machine.toml there, as its engine
  // says it: each of its rows says so, and offers no change.
  const refused = useRefused(kept.engine(key), FILE, live, members.read)
  // Its entry as hosts.toml has it: as main last wrote it, until its
  // state says it (a machine connecting again keeps its last state).
  const inState = `${state.ssh ?? ""}\n${state.door ?? ""}\n${state.banda ?? ""}`
  const [wrote, setWrote] = useState<{ was: string; entry: HostEntry }>()
  const entry =
    wrote?.was === inState
      ? wrote.entry
      : {
          ssh: state.ssh,
          door: state.door,
          banda: state.banda,
          relay: state.relay,
        }
  const { ssh, door, banda, relay } = entry
  const set = (change: { ssh?: string; banda?: string }) =>
    void ask(async () =>
      setWrote({ was: inState, entry: await device.hosts.set(key, change) })
    )
  // Only while it is live, and its engine with it: a write sent as it
  // goes would wait for it to come back. Whether it was written; else
  // why not, as `away` says it while it is not live.
  const writeThere = (
    field: "name" | "icon" | AwakeKey | "serve-door",
    value: string | boolean | null,
    away: string
  ) =>
    ask(async () => {
      const engine = kept.engine(key)
      if (
        kept.get().find((one) => one.name === key)?.state.state !== "live" ||
        engine.status.state !== "open"
      )
        throw new Told(away)
      await writeMachine(engine, field, value).catch(
        saidOlder(olderWords(name))
      )
      return true
    })
  const rename = (field: "name" | "icon", value: string | null) =>
    writeThere(field, value, renameWords(name))
  const pick = usePicks((icon: Icon) => rename("icon", icon))
  const test = () =>
    void ask(async () => {
      if (ssh === undefined) return
      setTested(undefined)
      const test = await device.hosts.test(ssh, banda ?? null)
      setTested({ in: state.state, test })
    }, `Testing ${name}…`)
  const remove = () => {
    setRemoving(false)
    void ask(async () => {
      await device.hosts.remove(key, state.handed && state.hostKey)
      forgetNamed(key)
    })
  }
  const build = buildWords(state)
  const route = routeWords(
    state,
    name,
    useRoundTrip(kept.engine(key), open && live)
  )
  const why =
    state.state === "away" || state.state === "refused" ? state.why : undefined
  // Whether Claude is signed in there, as its Harness says, read while
  // the row is open and the machine live: reading starts it there.
  const [round, setRound] = useState(0)
  const account = useAccount(
    kept.engine(key),
    open && live ? CLAUDE : undefined,
    round
  )
  const signedOut =
    open &&
    live &&
    account.state === "ready" &&
    account.view.account.signed_in_as?.signed_in === false
  const shownTest = tested?.in === state.state ? tested.test : undefined
  const words = shownTest && testWords(shownTest, name)
  const found = shownTest && foundNamed(shownTest, name)
  return (
    <div data-key={key} className="flex flex-col border-b last:border-b-0">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setToggled({ lit, open: !open })}
        className={cn(
          "flex min-h-11 items-center gap-2 px-(--card-spacing) text-left text-ui hover:bg-accent/40",
          lit === key && "bg-accent/60"
        )}
      >
        {open ? (
          <ChevronDownIcon className="size-3.5 shrink-0 text-muted-foreground" />
        ) : (
          <ChevronRightIcon className="size-3.5 shrink-0 text-muted-foreground" />
        )}
        <MachineMark
          named={named}
          form="full"
          className="text-ui text-foreground [&_svg]:text-muted-foreground"
        />
        {ssh !== name && (
          <span className="min-w-0 truncate font-mono text-meta text-muted-foreground">
            {ssh ?? doorWords(door ?? relay ?? "")}
          </span>
        )}
        <span
          className="ml-auto flex shrink-0 items-center gap-1.5 text-meta text-muted-foreground tabular-nums"
          title={why}
        >
          {battery && <BatteryIcon battery={battery} />}
          <span>
            {battery && `${battery.percent}% · `}
            {stateWords(state)}
            {youAre && ` · ${youAre}`}
          </span>
        </span>
      </button>
      {open && (
        <div className="flex flex-col pb-1 pl-6">
          {why && (
            <p className="flex items-center gap-3 px-4 pt-1 pb-2 text-meta text-muted-foreground">
              <span className="min-w-0 flex-1">
                {name}: {why}
              </span>
              {state.state === "away" && (
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => kept.start(key)}
                >
                  Try again
                </Button>
              )}
            </p>
          )}
          {state.state === "signin" && (
            <p className="px-4 pt-1 pb-2 text-meta">
              <SignIn url={state.url}>
                Sign in to Tailscale to reach {name}
              </SignIn>
            </p>
          )}
          <div className="flex flex-col divide-y">
            <RowFrame
              dataKey={`${key}.named`}
              title="Name and icon"
              about={withRefused(
                live
                  ? `Set on ${name}. Every window shows it the same.`
                  : `${renameWords(name)}.`,
                refused
              )}
            >
              <span className="flex items-center gap-2">
                <MachineMark named={named} form="full" />
                {!refused && (
                  <Popover>
                    <PopoverTrigger
                      render={
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={!live || busy}
                          title={live ? undefined : renameWords(name)}
                        />
                      }
                    >
                      Edit
                    </PopoverTrigger>
                    <PopoverContent align="end">
                      <MachinePicker
                        named={named}
                        about={
                          live
                            ? `Written on ${name}, for every window.`
                            : `${renameWords(name)}.`
                        }
                        taken={takenBy(others)}
                        project={host.projects.at(0)}
                        disabled={!live}
                        onName={(text) => rename("name", nameOf(text))}
                        onIcon={pick}
                      />
                    </PopoverContent>
                  </Popover>
                )}
              </span>
            </RowFrame>
            {live && (
              <Members engine={kept.engine(key)} name={name} {...members} />
            )}
            {awake && (
              <RowFrame
                dataKey={`${key}.${awake.key}`}
                title={awake.title}
                about={awake.about}
              >
                {battery && (
                  <span className="flex items-center gap-1.5 text-ui tabular-nums">
                    <BatteryIcon battery={battery} />
                    {batteryWords(battery)}
                  </span>
                )}
              </RowFrame>
            )}
            <PluggedIn
              host={key}
              name={name}
              live={live}
              busy={busy}
              refused={refused}
              onTurn={(on) =>
                writeThere(
                  "awake-plugged-in",
                  awakeValue("awake-plugged-in", on),
                  awayWords(name)
                )
              }
            />
            <ServeDoor
              engine={kept.engine(key)}
              name={name}
              live={live}
              busy={busy}
              onTurn={(on) =>
                void writeThere("serve-door", on ? true : null, awayWords(name))
              }
              dataKey={`${key}.serve-door`}
              refused={refused}
              row
            />
            <UpdatesRow
              host={key}
              named={named}
              engine={kept.engine(key)}
              live={live}
              refused={refused}
            />
            {door !== undefined && (
              <RowFrame
                dataKey={`${key}.door`}
                title="Door"
                about={`Where ${name} lets this device in, on your tailnet.`}
              >
                <span className="font-mono text-meta text-muted-foreground">
                  {doorWords(door)}
                </span>
              </RowFrame>
            )}
            <RowFrame
              dataKey={`${key}.ssh`}
              title="Address"
              about={
                state.relayAlone
                  ? `None: ${name} is reached through its relay. Test, start and stop Banda on ${name} itself.`
                  : ssh === undefined
                    ? `None: ${name} is reached at its door alone. Add its ssh address to test, start and stop Banda there from here.`
                    : "The ssh destination. Enter saves it, and a change reconnects it."
              }
            >
              {!state.relayAlone && (
                <EntryField
                  label={`${name}'s address`}
                  value={ssh ?? ""}
                  placeholder="user@machine"
                  empty={door !== undefined}
                  enterOnly
                  onCommit={(text) => set({ ssh: text })}
                />
              )}
            </RowFrame>
            {ssh !== undefined && (
              <RowFrame
                dataKey={`${key}.banda`}
                title={`Banda on ${name}`}
                about="Empty: Banda finds its own there."
              >
                <EntryField
                  label={`Banda on ${name}`}
                  value={banda ?? ""}
                  placeholder="its own"
                  empty
                  onCommit={(text) => set({ banda: text })}
                />
              </RowFrame>
            )}
            {signedOut && ssh !== undefined && (
              <RowFrame
                dataKey={`${key}.claude`}
                title="Claude"
                about={`Not signed in on ${name}: its Agents cannot start there.`}
              >
                <SignInClaude
                  claude={claude}
                  ssh={ssh}
                  name={name}
                  onCheck={() => setRound((now) => now + 1)}
                />
              </RowFrame>
            )}
            {route && (
              <RowFrame
                dataKey={`${key}.route`}
                title="Route"
                about={route.about}
              >
                <span className="text-meta text-muted-foreground tabular-nums">
                  {route.road}
                </span>
              </RowFrame>
            )}
            <NetworkLine
              home={home}
              hostKey={state.hostKey}
              name={name}
              dataKey={`${key}.network`}
            />
            {build && (
              <RowFrame dataKey={`${key}.build`} title="Build">
                <span className="text-meta text-muted-foreground tabular-nums">
                  {build}
                </span>
              </RowFrame>
            )}
            <div className="flex flex-wrap items-center gap-1 px-2.5 py-2">
              {ssh !== undefined && (
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={busy}
                  onClick={test}
                >
                  <PlugZapIcon />
                  Test connection
                </Button>
              )}
              {run &&
                ssh !== undefined &&
                (live || state.state === "refused") && (
                  <Button
                    size="sm"
                    variant="ghost"
                    disabled={busy}
                    onClick={() => run("hosts.stop", { name: key })}
                  >
                    <PowerIcon />
                    Stop Banda on {name}
                  </Button>
                )}
              {state.state === "stopped" && (
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={busy}
                  onClick={() => kept.start(key)}
                >
                  <PlayIcon />
                  Start Banda on {name}
                </Button>
              )}
              <Button
                size="sm"
                variant="ghost"
                className="ml-auto text-destructive hover:text-destructive"
                disabled={busy}
                onClick={() => setRemoving(true)}
              >
                Remove…
              </Button>
            </div>
          </div>
          {doing && !shownTest && (
            <p className="flex items-center gap-2 px-4 pb-2 text-meta text-muted-foreground">
              <Spinner className="size-3" />
              {doing}
            </p>
          )}
          {words && shownTest && (
            <TestFound
              test={shownTest}
              words={words}
              icon={found?.icon}
              actions={
                <Button
                  size="sm"
                  variant="ghost"
                  className="text-muted-foreground"
                  onClick={() => setTested(undefined)}
                >
                  Close
                </Button>
              }
            />
          )}
          {problem && (
            <p role="alert" className="px-4 pb-2 text-meta text-destructive">
              {problem}
            </p>
          )}
        </div>
      )}
      <RemoveMachine
        open={removing}
        engine={home}
        name={name}
        hostKey={state.hostKey}
        handed={state.handed}
        onCancel={() => setRemoving(false)}
        onRemove={remove}
      />
    </div>
  )
}

/**
 * "Stay awake while plugged in" in another machine's row (ADR 0097,
 * decision 2): as that machine's `machines.get` says, asked as the row
 * opens while it is live, and turned through `onTurn`, which writes it
 * there. While the machine is not live, it is off, greyed, and takes no
 * click; while the row's acts run, it takes none either, yet keeps the
 * focus.
 */
function PluggedIn({
  host,
  name,
  live,
  busy,
  refused,
  onTurn,
}: {
  /** Its key in `hosts.toml`. */
  host: string
  name: string
  live: boolean
  busy: boolean
  /** Why the Person may not change it there, as its engine says. */
  refused?: string
  /** Whether it was written. */
  onTurn: (on: boolean) => Promise<boolean | undefined>
}) {
  const kept = useContext(HostsContext)
  const read = useMemo(
    () => (live ? () => kept.engine(host).call("machines.get", {}) : null),
    [kept, host, live]
  )
  const naming = useRead(read)
  const answer =
    naming.state === "ready"
      ? naming.value
      : naming.state === "refused"
        ? null
        : undefined
  // What the Person last set it to, over the answer it was set against:
  // one read again, as the machine is back, says it afresh.
  const [wrote, setWrote] = useState<Wrote>()
  const there = pluggedInThere(name, live, answer)
  const title = "Stay awake while plugged in"
  const on = there.can && shownOn(there.on, answer, wrote)
  const turn = (next: boolean) =>
    void onTurn(next).then(
      (done) => done && setWrote({ to: answer, was: there.on, on: next })
    )
  return (
    <RowFrame
      dataKey={`${host}.awake-plugged-in`}
      title={title}
      about={withRefused(there.about, refused)}
    >
      {refused ? (
        <Stands on={on} />
      ) : there.can ? (
        <BusySwitch
          label={`${title} on ${name}`}
          on={on}
          busy={busy}
          onChange={turn}
        />
      ) : (
        <Switch label={`${title} on ${name}`} on={on} disabled />
      )}
    </RowFrame>
  )
}

/**
 * "Reach this machine from your other devices" (ADR 0152, decision 4),
 * for this machine or in another machine's `row`: how its door on the
 * tailnet stands, as its engine streams it (`network.serving`), turned
 * through `onTurn`, which writes `serve-door` there. While the machine is
 * not live, or has not said, it takes no click.
 */
function ServeDoor({
  engine,
  name,
  live,
  busy,
  onTurn,
  refused,
  row,
  dataKey,
  className,
}: {
  engine: Engine
  name: string
  live: boolean
  busy: boolean
  onTurn: (on: boolean) => void
  /** Why the Person may not change it there, as its engine says. */
  refused?: string
  /** Drawn as a row of another machine's, not this one's card. */
  row?: boolean
  dataKey: string
  className?: string
}) {
  const [serving, setServing] = useState<Serving>()
  // Why the machine does not say, as one whose Banda is older than this.
  const [ended, setEnded] = useState<string>()
  useEffect(() => {
    if (!live) return
    return engine.stream(
      undefined,
      "network.serving",
      {},
      (now) => {
        setEnded(undefined)
        setServing(now)
      },
      (refusal) => {
        setServing(undefined)
        setEnded(refusal && `${name}: ${refusal.message}`)
      }
    )
  }, [engine, live, name])
  const ready = live && serving !== undefined
  const on = serving?.wanted ?? false
  const title = "Reach this machine from your other devices"
  // A member is refused the stream too, in the same words: said once.
  const about = refused
    ? withRefused(serving && servedWords(name, live, serving), refused)
    : (live && ended) || servedWords(name, live, serving)
  if (row)
    return (
      <RowFrame dataKey={dataKey} title={title} about={about}>
        {refused ? (
          <Stands on={on} />
        ) : ready ? (
          <BusySwitch
            label={`${title}: ${name}`}
            on={on}
            busy={busy}
            onChange={onTurn}
          />
        ) : (
          <Switch label={`${title}: ${name}`} on={on} disabled />
        )}
      </RowFrame>
    )
  return (
    <SwitchRow
      dataKey={dataKey}
      title={title}
      about={about}
      on={on}
      busy={busy || !ready}
      refused={refused}
      onChange={onTurn}
      className={className}
    />
  )
}
