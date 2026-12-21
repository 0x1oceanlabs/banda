/**
 * Settings → Machines' own rules and words (ADR 0095): the icons in
 * the picker's order, how Add numbers a name another machine shown has
 * and gives a sign for an icon one has (decision 3), what a Test says,
 * when a machine stays awake, why another is awake now and what its lid
 * does (ADR 0097), and what the Person's acts show while several run. A
 * machine's state, its build and what it says it is are the Window's
 * words (`../machines/words`). Pure, so plain tests
 * cover it.
 */
import { Refused } from "@banda/contract"
import type { Awake, MachineIcon, Named, Power } from "@banda/contract/machines"
import { type Row, rowsOf, type Setting } from "@banda/contract/settings"
import { cleanNamed } from "@banda/ui/hooks/use-status"
import { problem } from "@banda/ui/lib/words"
import {
  awakeWords,
  buildName,
  clock,
  doorWords,
  type HostTest,
  sameBuild,
} from "@banda/core"
import type { Near, Serving, Unmet } from "@banda/contract/network"
import { ELSEWHERE } from "../boot"
import { type Brought, named } from "../devices/asking"
import { factsWords } from "../machines/words"

/** What a machine is: each device's icon, in the picker's order
 * (decision 1), and what it is for, as the picker's tooltip says it. */
const DEVICES = {
  laptop: "A laptop",
  desktop: "A desktop, a Mac mini, an iMac",
  tower: "A tower",
  server: "A server",
  database: "A database's server",
  storage: "A NAS",
  router: "A router, a Raspberry Pi",
  vm: "A VM, a cloud host",
  phone: "A phone",
  tablet: "A tablet",
} satisfies Partial<Record<MachineIcon, string>>

/** The signs, which say nothing of the machine and tell two of a kind
 * apart (#4878), in the picker's order, the one Add gives them in. */
const SIGNS = {
  anchor: "An anchor",
  sailboat: "A sailboat",
  rocket: "A rocket",
  plane: "A plane",
  bike: "A bike",
  tent: "A tent",
  mountain: "A mountain",
  pine: "A pine",
  palm: "A palm",
  leaf: "A leaf",
  flower: "A flower",
  clover: "A clover",
  cherry: "A cherry",
  apple: "An apple",
  flame: "A flame",
  snowflake: "A snowflake",
  umbrella: "An umbrella",
  cat: "A cat",
  dog: "A dog",
  bird: "A bird",
  fish: "A fish",
  rabbit: "A rabbit",
  turtle: "A turtle",
  ghost: "A ghost",
  guitar: "A guitar",
  heart: "A heart",
  spade: "A spade",
  gem: "A gem",
  feather: "A feather",
  castle: "A castle",
} satisfies Partial<Record<MachineIcon, string>>

/** What each icon is, as the picker's tooltip says it. */
export const ICON_WORDS: Readonly<Record<MachineIcon, string>> = {
  ...DEVICES,
  ...SIGNS,
}

const iconsOf = (words: object) => Object.keys(words) as MachineIcon[]

/** The picker's two groups. */
export const ICON_GROUPS = [
  { title: "What it is", icons: iconsOf(DEVICES) },
  { title: "A sign of its own", icons: iconsOf(SIGNS) },
]

/** The most characters a machine's name has. */
export const NAME_MOST = 16

const same = (a: string, b: string) =>
  a.trim().toLowerCase() === b.trim().toLowerCase()

/**
 * `name`, numbered when a machine shown has it already (`taken`), as two
 * VMs both "Cloud": the first number free from 2, "Cloud 2", then "Cloud
 * 3". Names are the same whatever their case. A number that would take
 * it past 16 characters cuts the name before it.
 */
export function numbered(name: string, taken: readonly string[]): string {
  if (!taken.some((one) => same(one, name))) return name
  for (let n = 2; ; n++) {
    const tail = ` ${n}`
    const base = [...name]
      .slice(0, NAME_MOST - tail.length)
      .join("")
      .trimEnd()
    const next = `${base}${tail}`
    if (!taken.some((one) => same(one, next))) return next
  }
}

/**
 * The icon Add gives a new machine whose own is `icon`, past the icons of
 * the machines shown (`taken`): its own while no machine shown has it,
 * else the first sign none has, as a row tells a machine by its icon
 * alone (decision 3, #4878). With every sign taken it keeps its own.
 */
export function movedIcon(
  icon: MachineIcon,
  taken: readonly MachineIcon[]
): MachineIcon {
  if (!taken.includes(icon)) return icon
  return iconsOf(SIGNS).find((one) => !taken.includes(one)) ?? icon
}

/** What Add writes on a new machine, and why. */
export type Settled = {
  /** Its name and icon once Add has written them; its own, where
   * nothing shown has them. */
  named: Named
  /** The name it had, when a machine shown has it too and it is
   * numbered. */
  sameName?: string
  /** The machine shown that has its icon, by its name and that icon,
   * when Add gives it a sign. */
  sameIcon?: Named
}

/** A machine shown beside another: its name, and its icon where this
 * device heard one, as the `desktop` one it has never heard draws with
 * is no icon of its own. */
export type Beside = { name: string; icon?: MachineIcon }

/** What Add makes of a new machine that names itself `found`, beside the
 * machines shown (`shown`: this one and the others): its name numbered
 * and a sign for its icon, as each clashes (decision 3). */
export function settle(found: Named, shown: readonly Beside[]): Settled {
  const name = numbered(
    found.name,
    shown.map((one) => one.name)
  )
  const icon = movedIcon(
    found.icon,
    shown.flatMap((one) => one.icon ?? [])
  )
  const holder = shown.find((one) => one.icon === found.icon)
  return {
    named: { name, icon },
    ...(name !== found.name && { sameName: found.name }),
    ...(icon !== found.icon &&
      holder && {
        sameIcon: { name: holder.name, icon: found.icon },
      }),
  }
}

/** Whether an engine refused an icon of this window's for having none
 * such, an older Banda's (#4878), by the words its settings say it with;
 * a machine.toml it cannot read or write is refused in others. */
export const lacksIcon = (error: unknown) =>
  error instanceof Refused &&
  error.refusal.code === "invalid" &&
  error.refusal.message.includes("unknown variant")

/** `settled` with the icon the machine names itself by (`found`), where
 * no sign is written in its place. */
export const iconLeft = (
  found: Named,
  { named, sameName }: Settled
): Settled => ({
  named: { ...found, name: named.name },
  ...(sameName !== undefined && { sameName }),
})

/** What Add has settled of the machine that names itself `found` where
 * `error` kept it from writing `settled` on it, and why (`failed`). An
 * icon alone that the Person may not change there, as a member, stays the
 * machine's own and is no failure (#4078); a name two machines share is
 * said. A sign an older Banda has not is said too, the name written
 * before it standing. */
export function unwritten(
  found: Named,
  settled: Settled,
  error: unknown
): { settled: Settled; failed?: string } {
  const { named, sameIcon } = settled
  if (lacksIcon(error))
    return { settled: { named, sameIcon }, failed: OLDER_ADDED }
  const failed = failedWords(error)
  if (!(error instanceof Refused && error.refusal.code === "forbidden"))
    return { settled, failed }
  const left = iconLeft(found, settled)
  return left.sameName === undefined
    ? { settled: left }
    : { settled: left, failed }
}

/** What Add's Connect says it will write on the new machine, a line for
 * each change; none when nothing clashes. */
export function settleWords({ named, sameName, sameIcon }: Settled): string[] {
  return [
    sameName !== undefined &&
      `${sameName} is taken, so Add names the new machine ${named.name} and writes that on it.`,
    sameIcon !== undefined &&
      `${sameIcon.name} has the ${sameIcon.icon} icon, so Add gives the new machine the ${named.icon}.`,
  ].filter((line): line is string => line !== false)
}

/** What Add says once it has added the machine `name`, as Connect found
 * it, and written on it what clashed (`settled`; none while it waits for
 * its first welcome), or why that was not written (`failed`). */
export function addedWords(
  name: string,
  settled?: Settled,
  failed?: string
): string {
  if (!settled) return `Added ${name}.`
  const { named, sameName, sameIcon } = settled
  const written = [
    sameName !== undefined && `the name ${named.name}`,
    sameIcon !== undefined && `the ${named.icon} icon`,
  ].filter(Boolean)
  if (written.length === 0) return `Added ${named.name}.`
  if (failed !== undefined)
    return `Added ${sameName ?? named.name}, but Banda could not write ${written.join(" and ")} on it: ${failed}`
  return `Added ${named.name}. Written on it: ${written.join(" and ")}. Change it in its row.`
}

/** What a window says of what it did as the machine `name` it added
 * answered (`bringIn`, ADR 0152, decision 6): the devices it let in
 * there, that machine's window let in on the others, the machines that
 * did not answer, those that answered but let only an admin there see
 * their devices, and those that refused; none where it did nothing. */
export function broughtWords(
  name: string,
  { brought, sent, missed, adminOnly, refused }: Brought
): string | undefined {
  const all = [
    brought.length === 1 && `${brought[0]} reaches ${name} now.`,
    brought.length > 1 &&
      `Your ${brought.length} other devices reach ${name} now: ${named(brought)}.`,
    sent.length > 0 &&
      `What was paired on ${name} reaches your other machines now: ${named(sent)}.`,
    missed.length > 0 &&
      `${named(missed)} did not answer: ${name} and your devices there are not let in on each other.`,
    adminOnly.length > 0 &&
      `${named(adminOnly)} ${adminOnly.length > 1 ? "answer" : "answers"}.`,
    ...refused.map((one) => `Refused on ${one}`),
  ].filter(Boolean)
  return all.length > 0 ? all.join(" ") : undefined
}

/** What a window says under "Removed <name> from your network"
 * (`expel`; ADR 0164, decision 4): that the removed machine did not hear
 * of it, and the machines of the network that did not take the removal;
 * none where all did. */
export function expelledWords(
  name: string,
  { missed, heard }: { missed: readonly string[]; heard: boolean }
): string | undefined {
  const all = [
    !heard &&
      `${name} did not hear of it: your devices are let in there until it does.`,
    missed.length > 0 &&
      `${named(missed)} did not answer, and ${missed.length > 1 ? "trust" : "trusts"} ${name} for now.`,
  ].filter(Boolean)
  return all.length > 0 ? all.join(" ") : undefined
}

/** Why another machine's name and icon cannot be changed now: only its
 * engine writes them, and only while it is live. */
export const renameWords = (name: string) => `Rename ${name} when it is back`

/** Why machine `name` did not take the icon picked (`lacksIcon`). */
export const olderWords = (name: string) =>
  `${name} runs an older Banda, which does not have this icon. Update it there first.`

/** Throws a refusal on, in `words` where an older Banda has not the icon
 * asked for (`lacksIcon`). */
export const saidOlder = (words: string) => (error: unknown) => {
  throw lacksIcon(error) ? new Told(words) : error
}

/** Why a machine just added did not take the sign Add gave it. */
const OLDER_ADDED =
  "Banda is older there and has no such icon. Update it, then pick one in its row."

/** Why this machine did not: its engine runs on until nothing works, after
 * the window took an update. */
export const OLDER_HERE =
  "Banda has not restarted on its update here yet. Pick this icon once it has."

/** Why whether another machine stays awake on power cannot be set now, as
 * its name cannot (ADR 0097). */
export const awayWords = (name: string) => `Set it on ${name} when it is back`

/** The name and icon a Test found the machine has, cleaned again as a
 * welcome's are, `name` where it says an empty one; none from a banda
 * before them, or where nothing was found. Main cleaned them already
 * (ADR 0095, decision 2): the page draws no name it has not cleaned
 * itself. */
export function foundNamed(test: HostTest, name: string): Named | undefined {
  return test.state === "found" && test.named
    ? cleanNamed(test.named, name)
    : undefined
}

/**
 * What a Test, or Add's Connect, found, named `name` where the machine
 * says no name of its own: found, with its system, cleaned again as its
 * name is, and its banda's build; Tailscale's sign-in; or why not, in the
 * window's words.
 */
export function testWords(
  test: HostTest,
  name: string
): { found: boolean; title: string; detail?: string } {
  switch (test.state) {
    case "found": {
      const said = factsWords([test.system])
      const system = said ? ` · ${said}` : ""
      const build = sameBuild(test.banda, test.own)
        ? "same build"
        : `${buildName(test.own)} here`
      return {
        found: true,
        title: `Found ${foundNamed(test, name)?.name ?? name}${system}`,
        detail: `banda ${buildName(test.banda)}, ${build}`,
      }
    }
    case "missing": {
      const said = factsWords([test.system, archWords(test.arch)])
      return {
        found: true,
        title: `Found ${name}${said ? ` · ${said}` : ""}`,
        detail: `No Banda there yet. Banda ${buildName({ build: null, version: test.version })} is put in ${name}'s own folder; it then updates itself.`,
      }
    }
    case "signin":
      return { found: false, title: "Sign in to Tailscale to reach it" }
    case "away":
      return { found: false, title: `No answer: ${test.why}` }
    case "refused":
      return { found: false, title: `Cannot use it: ${test.why}` }
  }
}

/** A machine's architecture as people name it: x64, arm64. */
const archWords = (arch: string) => (arch === "x86_64" ? "x64" : arch)

/** One step of Install, in words, and whether it is done or still runs. */
export type InstallStep = { words: string; done: boolean }

/**
 * Install's steps on machine `name`, in words, from the lines its
 * `install.sh` said so far (scripts/install.sh): the download, done once
 * it is checked; the check; putting it in place; and, once `installed`,
 * starting its engine, which the window does as it adds the machine. The
 * last still runs, until Banda is there.
 */
export function installSteps(
  lines: readonly string[],
  name: string
): InstallStep[] {
  let version = ""
  let size = ""
  const steps: InstallStep[] = []
  const now = (words: string) => {
    for (const step of steps) step.done = true
    steps.push({ words, done: false })
  }
  for (const line of lines) {
    const [word, ...rest] = line.split(" ")
    switch (word) {
      case "version":
        version = buildName({ build: null, version: rest[0] ?? "" })
        break
      case "downloading": {
        const bytes = Number(rest[1])
        size = bytes > 0 ? ` (${Math.round(bytes / 1e6)} MB)` : ""
        now(`Downloading ${version}${size}, on ${name}`)
        break
      }
      case "checked": {
        const download = steps.at(-1)
        if (download)
          download.words = `Downloaded ${version}${size}, on ${name}`
        now("Checked")
        now("Putting it in place")
        break
      }
      case "present":
        now(`${version} is on ${name} already`)
        now("Starting its engine")
        break
      case "warning": {
        // What its Agents will lack there, said once, as a step done.
        const words = rest.join(" ")
        steps.push({
          words: words.charAt(0).toUpperCase() + words.slice(1),
          done: true,
        })
        break
      }
      case "installed":
        now("Starting its engine")
        break
    }
  }
  return steps
}

/** The keys of `machine.toml` that say when a machine stays awake, each
 * with Banda's own value: while its Agents work, on; while it is plugged
 * in, off (ADR 0097, decisions 1 and 2). */
export const AWAKE = {
  "awake-while-working": true,
  "awake-plugged-in": false,
} as const

export type AwakeKey = keyof typeof AWAKE

/** Each key as `machines.get` names it, in its `awake`. */
const SAID: Readonly<Record<AwakeKey, keyof Awake>> = {
  "awake-while-working": "while_working",
  "awake-plugged-in": "plugged_in",
}

/** This machine's switches, under its name, with what each says of the
 * machine `name`. */
export const AWAKE_ROWS: readonly {
  key: AwakeKey
  title: string
  about: (name: string) => string
}[] = [
  {
    key: "awake-while-working",
    title: "Stay awake while Agents work",
    about: (name) =>
      `${name} does not sleep by itself while a Turn runs here, and for 10 minutes after. Its screen sleeps as usual.`,
  },
  {
    key: "awake-plugged-in",
    title: "Stay awake while plugged in",
    about: (name) =>
      `While on power, ${name} never sleeps by itself, so other machines can reach it.`,
  },
]

/** What an engine's `machines.get` (`naming`) says of when its machine
 * stays awake; none from an engine before ADR 0097, which says nothing of
 * it, or one that says it otherwise. */
export function awakeSaid(naming: unknown): Awake | undefined {
  const { awake } = (
    typeof naming === "object" && naming !== null ? naming : {}
  ) as { awake?: unknown }
  if (typeof awake !== "object" || awake === null) return undefined
  const { while_working, plugged_in } = awake as Partial<
    Record<keyof Awake, unknown>
  >
  return typeof while_working === "boolean" && typeof plugged_in === "boolean"
    ? { while_working, plugged_in }
    : undefined
}

/**
 * Whether `key` of this machine is on: as the look reads its
 * `machine.toml` (`keyed`), so a change by hand shows at once; else as its
 * engine said in `machines.get` (`naming`), as before the look comes;
 * else Banda's own.
 */
export function awakeOn(
  key: AwakeKey,
  keyed: Readonly<Record<string, Setting>> | undefined,
  naming?: unknown
): boolean {
  const looked = keyed?.[key]?.value
  if (typeof looked === "boolean") return looked
  return awakeSaid(naming)?.[SAID[key]] ?? AWAKE[key]
}

/** What the Person last set a switch to (`on`), against what was heard of
 * its file then (`to`: the look's line, or the other machine's answer),
 * which said `was`. */
export type Wrote = {
  readonly to: unknown
  readonly was: boolean
  readonly on: boolean
}

/**
 * A switch the Person set: as they set it while what is heard of its file
 * (`heard`) is still what they set it against and says what it said then,
 * as the file is heard a moment after it is written; else as the file
 * says now (`said`). Anything heard since says the file afresh, so a
 * change by hand back to what it was shows too.
 */
export const shownOn = (
  said: boolean,
  heard: unknown,
  wrote?: Wrote
): boolean =>
  wrote !== undefined && wrote.to === heard && wrote.was === said
    ? wrote.on
    : said

/** What the "Network" line says of `name`, not met by this machine
 * since `unmet.since` (#2831): what it lacks, then the engine's why. */
export function unmetWords(
  name: string,
  unmet: Unmet,
  now = Date.now()
): string {
  const since = clock(unmet.since, now, { hours: 24 })
  return `${name} has not had this machine's changes since ${since}: Quiet, devices, machines. ${unmet.why}`
}

/** What "Reach this machine from your other devices" says of the machine
 * `name`, by how its door stands as its engine says (`serving`; none
 * before it said), and whether it is `live`. */
export function servedWords(
  name: string,
  live: boolean,
  serving: Serving | undefined
): string {
  if (!live) return awayWords(name)
  if (!serving) return "Asking…"
  const { wanted, pending, at, why } = serving
  if (pending)
    return wanted
      ? "Asking Tailscale to serve its door…"
      : "Taking its door down…"
  if (why) return why
  if (wanted && at)
    return `Banda serves its door on your tailnet, at ${doorWords(at)}.`
  if (wanted) return "Tailscale has not said where it serves the door."
  return `Banda serves its door on your tailnet, so a browser, a phone or another machine's window reaches ${name}.`
}

/** What `machine.toml` gets as the Person turns `key` `on`: none where
 * that is Banda's own, which takes the line out; else the value. */
export const awakeValue = (key: AwakeKey, on: boolean): boolean | null =>
  on === AWAKE[key] ? null : on

/** Whether a machine runs macOS, as `machines.get` says its system:
 * "macOS 26.1". */
const onMac = (system: unknown) =>
  typeof system === "string" && /^macOS\b/.test(system)

/** What a closed lid does to this machine, `name`, which has a battery,
 * as its `system` is: a Mac's sleeps it, whatever holds it awake; Linux's
 * and Windows' do what their own settings say. Banda changes neither
 * (ADR 0097, decision 4). */
export const lidWords = (name: string, system?: unknown): string =>
  onMac(system)
    ? `A closed lid still sleeps ${name}. Banda does not change its settings.`
    : `A closed lid does what ${name}'s own settings say. Banda does not change them.`

/**
 * "Stay awake while plugged in" in the row of another machine, `name`
 * (ADR 0097, decision 2): whether it is on, whether the Person can turn
 * it, and what the row says. It is set there, through its engine, so only
 * while it is `live`, and off-looking otherwise; `naming` is what its
 * `machines.get` answered, `undefined` while it is asked, `null` where it
 * refused. Its lid is named where it has a battery, as its system is.
 */
export function pluggedInThere(
  name: string,
  live: boolean,
  naming: unknown
): { on: boolean; can: boolean; about: string } {
  if (!live) return { on: false, can: false, about: `${awayWords(name)}.` }
  const set = `Set on ${name}, in its machine.toml.`
  if (naming === undefined) return { on: false, can: false, about: set }
  const said = awakeSaid(naming)
  if (!said)
    return {
      on: false,
      can: false,
      about: `Update Banda on ${name} to set it here.`,
    }
  const { battery, system } = naming as { battery?: unknown; system?: unknown }
  const about = [set, lidLine(battery, system)].filter(Boolean).join(" ")
  return { on: said.plugged_in, can: true, about }
}

/** What a closed lid does to a machine, in a short line, where it has a
 * battery (`battery`, as `machines.get` says it), as its `system` is: a
 * Mac's sleeps it, others do what their own settings say. None where it
 * has no battery. */
export const lidLine = (battery: unknown, system: unknown): string =>
  battery !== true
    ? ""
    : onMac(system)
      ? "A closed lid still sleeps it."
      : "A closed lid does what its own settings say."

/**
 * The line of another machine's open row that says why it is awake now
 * (ADR 0097, decision 7), by what it says on `machine.power` (`power`)
 * and how many of its Agents' Turns run in this window's lists
 * (`working`), as its hover says it beside Awake: under its Battery,
 * beside the battery in full, where it has one; else on its own, as
 * Awake, as a desktop's or a server's. None before its engine says it,
 * from an engine older than it, or while it is away.
 */
export function powerRow(
  power: Power | undefined,
  working: number | undefined
): { key: "battery" | "awake"; title: string; about: string } | undefined {
  if (!power) return undefined
  const about = awakeWords(power.awake, working).line
  return power.battery
    ? { key: "battery", title: "Battery", about }
    : { key: "awake", title: "Awake", about }
}

/** One of the Person's acts while it runs, with what it is doing in
 * words. An act is known by itself, not by its words, as two of them
 * may say the same. */
export type Act = { readonly words: string }

/** The Person's acts running in one part of Settings, oldest first, and
 * what went wrong in Banda's words until the next starts. Acts overlap,
 * as Enter in a field while a Test runs, so one that ends leaves the
 * others running. */
export type Acts = {
  readonly running: readonly Act[]
  readonly problem?: string
}

/** No act running, and nothing gone wrong. */
export const NO_ACTS: Acts = { running: [] }

/** `act` starts, the latest running, and what went wrong before goes. */
export const started = (acts: Acts, act: Act): Acts => ({
  running: [...acts.running, act],
})

/** `act` ends, the others running on; why it failed (`failed`) shows
 * until the next act starts, else what went wrong before stays. */
export const ended = (acts: Acts, act: Act, failed?: string): Acts => ({
  running: acts.running.filter((one) => one !== act),
  problem: failed ?? acts.problem,
})

/** What a part of Settings shows of its acts: busy while any runs, what
 * the latest still running is doing (`doing`), and what went wrong. */
export const shownActs = (
  acts: Acts
): { busy: boolean; doing?: string; problem?: string } => ({
  busy: acts.running.length > 0,
  doing: acts.running.at(-1)?.words,
  problem: acts.problem,
})

/** Words meant for the Person, which `failedWords` shows as they are. */
export class Told extends Error {}

/** The machines near (`network.nearby`) that Add a machine offers: none
 * the window has, by the host key one proved or by its door. */
export const nearOffered = (
  near: readonly Near[],
  has: readonly { hostKey?: string; door?: string }[]
): Near[] =>
  near.filter(
    (one) =>
      !has.some(
        (other) => other.hostKey === one.host_key || other.door === one.door
      )
  )

/** What went wrong, in Banda's words: Settings' own (`Told`), the
 * window's without the desktop, main's refusal over the bridge without
 * Electron's words around it, or an engine's. */
export function failedWords(error: unknown): string {
  if (error instanceof Told) return error.message
  const words = error instanceof Error ? error.message : ""
  if (words === ELSEWHERE) return words
  const main = /^Error invoking remote method '[^']*': (?:\w+: )?(.*)$/s.exec(
    words
  )
  return main?.[1] ?? problem(error)
}

/** The Show card's rows of `sidebar.toml`, by their keys, as it words
 * them (ADR 0095, decision 9); `name` is this machine's. */
const SHOW_WORDS: Readonly<
  Record<string, { title: string; about: (name: string) => string }>
> = {
  "machines.rows": {
    title: "Another machine's icon on its Tasks",
    about: () => "Its name shows as you point at it.",
  },
  "machines.this-too": {
    title: "Show this machine too",
    about: (name) => `${name}'s icon on its Tasks, and its name in its Panes.`,
  },
}

/** The two rows of the Show card, in the file's order, worded for this
 * machine's `name`; a search words them with "this machine", as it knows
 * none. */
export const showRows = (name = "this machine"): Row[] =>
  rowsOf("sidebar.toml").flatMap((row) => {
    const words = SHOW_WORDS[row.key]
    return words
      ? [{ ...row, title: words.title, about: words.about(name) }]
      : []
  })

/** `argv` as one line a shell types: each argument as it is where it is
 * plain, else in single quotes, as sh, bash, zsh and fish read them. */
export const shellLine = (argv: readonly string[]) =>
  argv
    .map((arg) =>
      /^[\w@%+=:,./-]+$/.test(arg) ? arg : `'${arg.replace(/'/g, `'\\''`)}'`
    )
    .join(" ")
