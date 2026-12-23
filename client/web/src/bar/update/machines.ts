/**
 * What the update widget says of each machine (ADR 0131, decision 1):
 * one row each, one word at its right, at most one act, and a second line
 * only when the Person needs a why. This machine's row holds this
 * window's app too, as its engine says it (`app`, ADR 0137): one Update
 * does both. Pure, so plain tests cover it;
 * Update.tsx draws it, and Settings → Machines draws the same line.
 */
import type { MachineIcon } from "@banda/contract/machines"
import type { AppUpdate, UpdateState, Waits } from "@banda/contract/updates"
import { MINUTE, ago } from "@banda/ui/lib/words"
import {
  above,
  dayOf,
  isReleased,
  numberOf,
  saidOf,
  todayOf,
} from "@banda/contract/version"

/** A version as a row names it, by its number alone (ADR 0141, decision
 * 1): `1751`. None for what no release names, as a checkout's build:
 * Banda Local says no number. */
const shortOf = (version: string): string | undefined =>
  isReleased(version) ? numberOf(version) : undefined

/** A machine as the widget shows it. */
export type MachineUpdates = {
  /** Its key in `hosts.toml`; none for this machine. */
  host?: string
  name: string
  icon: MachineIcon
  /** The window does not reach it now. */
  away: boolean
  /** Banda is stopped there, as this machine's Panes say it: the reason
   * it is away. */
  stopped?: boolean
  /** What its engine last said, kept while it is away; none before it
   * said anything. */
  said?: UpdateState
  /** Its engine answers no `updates.state`: one older than ADR 0119's
   * step 3. */
  refused?: boolean
}

/** What a machine's row is. */
export type RowKind =
  /** It runs the newest version found. */
  | "ok"
  /** It runs less than the newest found, or said nothing yet, and nothing
   * is on its way. */
  | "behind"
  /** A new version downloads. */
  | "taking"
  /** A new version is in place, and one Update takes it. */
  | "ready"
  /** The Person said Update: it installs, then restarts. */
  | "updating"
  /** A new version is in place, and the machine takes it by itself once
   * nothing runs. */
  | "waits"
  | "failed"
  | "away"
  /** It takes nothing by itself. */
  | "off"

/** What a row's one button does. */
export type Act =
  /** Takes what is ready: this window's app, and the machine's engine. */
  | "update"
  /** Looks again: after a failure. */
  | "retry"
  /** Stops the Agents a held Update drains for, and restarts now. */
  | "restart"

/** A machine's row. */
export type Row = {
  kind: RowKind
  /** The version it runs, short. */
  from?: string
  /** The version it goes to, short, while one is on its way or ready. */
  to?: string
  /** The one word at its right; none where its button stands. */
  status?: string
  /** The line under its name, only when it needs one. */
  why?: string
  /** What the popover's head says under its title while the Person's
   * Update drains: "Restarting once 2 Agents finish · new turns wait 8 min". */
  restarting?: string
  /** What went wrong, as the program said it, behind Details. */
  details?: string
  /** Its one button. */
  act?: Act
  /** A download's share, 0 to 1, and its words: `31 of 68 MB`. */
  share?: number
  size?: string
  /** The command that installs this window's app (macOS, brew). */
  command?: string
  /** This window's app is part of what its Update takes. */
  app?: boolean
  /** The engine moves on its Update; else only the app restarts. */
  engine?: boolean
}

/** Machine `machine`'s row at `now`. This machine's holds its app, as
 * its engine says it; `turns` Agents work there, where the window counts
 * them itself. `found` is the newest version any machine found
 * (`newestOf`): a machine is up to date only on that one, or on the
 * newest it found itself where no other is given. */
export function rowOf(
  machine: MachineUpdates,
  now: number,
  turns?: number,
  found?: string
): Row {
  const engine = engineRow(machine, now, found)
  // What one away last said is not what it does now.
  if (machine.away) return engine
  const said = machine.said
  // Another machine's app is its own window's to show.
  // One held to a version its Person chose takes no app along.
  const held = said?.chosen !== undefined && said.app?.phase === "ready"
  const app = machine.host === undefined && !held ? said?.app : undefined
  const row = app ? withApp(engine, app, said?.with_app) : engine
  // The Person's Update waits there for the Agents (ADR 0137, decision 4).
  return said?.held && (row.kind === "ready" || row.kind === "waits")
    ? heldRow(row, turns ?? said.waits?.turns ?? 0, said.waits, now)
    : row
}

function engineRow(machine: MachineUpdates, now: number, found?: string): Row {
  const { said, name } = machine
  const from = said && shortOf(said.running)
  if (machine.away)
    return { kind: "away", from, status: machine.stopped ? "Stopped" : "Away" }
  if (machine.refused)
    return {
      kind: "off",
      status: "Update by hand",
      why: `Banda on ${name} is too old to update itself: update it there once.`,
    }
  // One that said nothing yet is not known to be up to date.
  if (!said) return { kind: "behind" }
  if (said.taking) {
    const { version, share, size } = said.taking
    return {
      kind: "taking",
      from,
      to: shortOf(version),
      share,
      size: sizeOf(share * size, size),
      status: sizeOf(share * size, size) ?? "Updating",
    }
  }
  if (said.ready) {
    const to = shortOf(said.ready)
    const waits = said.waits
    if (waits?.person || said.takes === "ask")
      return { kind: "ready", from, to, act: "update", engine: true }
    // It moves only as Banda restarts there: this window's Update does.
    if (waits?.restart)
      return {
        kind: "waits",
        from,
        to,
        status: "Ready",
        why: "Updates when Banda restarts.",
      }
    return {
      kind: "waits",
      from,
      to,
      status: waitingWord(waits, now),
      why: waitWords(waits, now),
    }
  }
  if (said.failed)
    return {
      kind: "failed",
      from,
      status: "Couldn't update",
      why: plainOf(said.failed),
      details: said.failed,
      act: "retry",
    }
  if (said.off)
    return { kind: "off", from, status: "Off", why: endWith(said.off) }
  const newest = higher(found, said.newest)
  if (newest && above(newest, said.running))
    return {
      kind: "behind",
      from,
      status: from,
      why: `${numberOf(newest)} is out.`,
    }
  // One that has not looked yet, as it just started, does not know.
  if (unlooked(said)) return { kind: "behind", from, status: from }
  return { kind: "ok", from, status: "Up to date" }
}

/** Whether a machine that says `said` has found nothing yet: no look of
 * its engine is over. */
const unlooked = (said: UpdateState) =>
  said.looked === undefined && said.newest === undefined

/** The higher of two versions, either of which may be none. */
function higher(a: string | undefined, b: string | undefined) {
  if (a === undefined || b === undefined) return a ?? b
  return above(b, a) ? b : a
}

/** The words of a row that updates since the Person said so. */
const DOING = { installing: "Installing", restarting: "Restarting" } as const

/** `row` since the Person said Update: the one word says what it does,
 * and it has no button until it is done or failed. */
export function updatingRow(
  row: Row,
  doing: keyof typeof DOING = "installing"
): Row {
  return {
    kind: "updating",
    from: row.from,
    to: row.to,
    status: DOING[doing],
    why: "Banda restarts by itself in a moment.",
  }
}

/** `row` once the Person said to update when the Agents there finish.
 * While the engine drains for them (`drains` until, ADR 0086, decision
 * 6), new turns wait; it cuts none when that is over, lets new turns
 * start and tries again later (ADR 0215). Restart now stops them at once
 * all the while (mock A, #2886). */
function heldRow(
  row: Row,
  counted: number,
  said: Waits | undefined,
  now: number
): Row {
  // The engine waits for the turns it counts: those this window does not
  // see too.
  const drains = said?.drains_until
  const turns = Math.max(counted, said?.turns ?? 0)
  const waits = { turns, terminals: 0, person: false }
  if (turns > 0 && drains !== undefined && drains > now) {
    const agents = turns === 1 ? "the Agent" : `the ${turns} Agents`
    const minutes = Math.max(1, Math.ceil((drains - now) / MINUTE))
    return {
      kind: "waits",
      from: row.from,
      to: row.to,
      status: "Waits",
      why: `Restart now stops ${agents}, and Banda goes on with ${turns === 1 ? "its turn" : "their turns"} once.`,
      act: "restart",
      restarting: `Restarting once ${turns === 1 ? "its Agent finishes" : `${turns} Agents finish`} · new turns wait ${minutes} min`,
    }
  }
  return {
    kind: "waits",
    from: row.from,
    to: row.to,
    status: turns > 0 ? waitingWord(waits, 0) : "After its Agents",
    why: waitWords(waits, 0) ?? "Updates by itself once they finish.",
    ...(turns > 0 && { act: "restart" as const }),
  }
}

/** This machine's row with this window's app in it: one Update takes
 * both, the app at once and the engine once nothing runs. `stops`, where
 * the engine stops with the app. */
function withApp(engine: Row, app: AppUpdate, stops = false): Row {
  const have = shortOf(app.running)
  const to = app.version && shortOf(app.version)
  switch (app.phase) {
    case "failed":
      return {
        ...engine,
        kind: "failed",
        from: engine.from ?? have,
        status: "Couldn't update",
        why: plainOf(app.why ?? ""),
        details: app.why,
        act: "retry",
      }
    case "downloading":
      return engine.kind === "failed"
        ? engine
        : {
            kind: "taking",
            from: have,
            to,
            share: app.share ?? 0,
            size: app.size ? sizeOf(app.down ?? 0, app.size) : undefined,
            status: app.size ? sizeOf(app.down ?? 0, app.size) : "Updating",
          }
    case "ready":
    case "installing":
    case "restarting": {
      if (engine.kind === "failed" || engine.kind === "taking") return engine
      const ready: Row = {
        kind: "ready",
        from: have,
        to,
        act: "update",
        app: true,
        // The engine goes too where it is ready and moves by itself.
        engine: (engine.kind === "ready" || engine.kind === "waits") && !stops,
      }
      return app.phase === "ready" ? ready : updatingRow(ready, app.phase)
    }
    case "out":
      return {
        kind: "ready",
        from: have,
        to,
        status: "Ready",
        why: "Run this in a terminal to update:",
        command: app.command,
      }
    case "updated":
      return engine.kind === "failed" ||
        engine.kind === "taking" ||
        engine.kind === "ready" ||
        engine.kind === "behind"
        ? engine
        : {
            kind: "ok",
            from: have,
            status: "Up to date",
            why: "Updated just now.",
          }
    default:
      return engine
  }
}

/** The word at a waiting row's right: what holds it. */
function waitingWord(waits: Waits | undefined, now: number): string {
  const turns = waits?.turns ?? 0
  if (turns === 1) return "After 1 Agent"
  if (turns > 1) return `After ${turns} Agents`
  if ((waits?.terminals ?? 0) > 0) return "After terminals"
  if (waits?.typed_until !== undefined && waits.typed_until > now) return "Soon"
  return "Updating"
}

/** What a copy in place waits for, in a line: "Updates by itself once 2
 * Agents finish and its terminal closes." None where nothing holds it. */
export function waitWords(
  waits: Waits | undefined,
  now: number
): string | undefined {
  if (!waits) return undefined
  const what: string[] = []
  if (waits.turns === 1) what.push("its Agent finishes")
  else if (waits.turns > 1) what.push(`${waits.turns} Agents finish`)
  if (waits.terminals === 1) what.push("its terminal closes")
  else if (waits.terminals > 1)
    what.push(`its ${waits.terminals} terminals close`)
  if (waits.typed_until !== undefined && waits.typed_until > now)
    what.push(`no one types there until ${clockOf(waits.typed_until)}`)
  if (what.length === 0) return undefined
  const last = what.pop()!
  return `Updates by itself once ${what.length > 0 ? `${what.join(", ")} and ${last}` : last}.`
}

/**
 * What went wrong, in the Person's words: the program's own text stays
 * behind Details.
 */
export function plainOf(raw: string): string {
  if (/did not start/i.test(raw))
    return "The new version didn't start, so the one before is back."
  if (/no room|no space|ENOSPC|disk/i.test(raw)) return "Not enough disk space."
  if (/token|hello|forbidden|refused/i.test(raw))
    return "Banda lost touch with itself for a moment."
  if (/sha512|checksum|size|corrupt|broken/i.test(raw))
    return "The download was broken."
  if (
    /network|internet|disconnected|fetch|ENOTFOUND|ECONN|EAI_AGAIN|timed? ?out|offline|unreach|github/i.test(
      raw
    )
  )
    return "Couldn't reach the releases. Check the connection."
  if (/permission|EACCES|EPERM/i.test(raw))
    return "Banda may not write where it keeps its copy."
  return "Something went wrong."
}

/** `12:04`, by this machine's clock. */
function clockOf(at: number): string {
  return new Date(at).toLocaleTimeString("en-GB", {
    hour: "2-digit",
    minute: "2-digit",
  })
}

/** An engine's words as a sentence. */
const endWith = (words: string) => (/[.!?]$/.test(words) ? words : `${words}.`)

/** `31 of 68 MB`. */
function sizeOf(down: number, size: number): string | undefined {
  if (!size) return undefined
  const mb = (bytes: number) => bytes / 1_000_000
  const digits = mb(size) < 10 ? 1 : 0
  return `${mb(down).toFixed(digits)} of ${mb(size).toFixed(digits)} MB`
}

/** What the bar's icon shows over every row: the worst first. No pill,
 * no words but its hover. */
export type Worst =
  | { kind: "failed"; name: string }
  | { kind: "updated"; version: string }
  | { kind: "ready"; version?: string }
  | { kind: "downloading"; share: number; version?: string }
  /** The Person said Update, and it installs or restarts. */
  | { kind: "updating"; version?: string }
  /** The Person's Update waits for the Agents, and new turns wait for
   * it: the head's line. */
  | { kind: "waits"; restarting: string }
  | { kind: "looking" }
  /** Nothing is on its way; `title`, where not every machine is known to
   * be up to date, is what the hover says in place of that. */
  | { kind: "quiet"; title?: string }

/** The row whose Person's Update drains for the Agents, if one does. */
const drainingOf = <R extends { row: Row }>(rows: readonly R[]) =>
  rows.find(({ row }) => row.restarting !== undefined)

/** The bar's icon over `rows`, with this window's `app`; `checking`
 * while the look the Person asked for runs. */
export function worstOf(
  app: AppUpdate | undefined,
  rows: readonly { machine: MachineUpdates; row: Row }[],
  checking = false
): Worst {
  const failed = rows.find(({ row }) => row.kind === "failed")
  if (failed) return { kind: "failed", name: failed.machine.name }
  if (app?.phase === "updated")
    return { kind: "updated", version: numberOf(app.running) }
  const updating = rows.find(({ row }) => row.kind === "updating")
  if (updating) return { kind: "updating", version: updating.row.to }
  const restarting = drainingOf(rows)?.row.restarting
  if (restarting) return { kind: "waits", restarting }
  const ready = rows.find(
    ({ row }) => row.kind === "ready" || row.kind === "waits"
  )
  if (ready) return { kind: "ready", version: ready.row.to }
  const taking = rows.find(({ row }) => row.kind === "taking")
  if (taking)
    return {
      kind: "downloading",
      share: taking.row.share ?? 0,
      version: taking.row.to,
    }
  if (checking) return { kind: "looking" }
  // Nothing is on its way, yet not every machine is known to be up to
  // date: the hover says that much, never a bare "Banda", the logo's name.
  const here = rows.find(({ machine }) => machine.host === undefined)
  if (here?.row.kind === "away")
    return {
      kind: "quiet",
      title: here.machine.stopped
        ? "Banda is stopped on this machine"
        : "Banda's updates",
    }
  if (here?.row.kind === "off")
    return { kind: "quiet", title: `${nameOf(app)}'s updates are off` }
  const newest = newestOf(
    app,
    rows.map(({ machine }) => machine)
  )
  // One that said nothing yet names no version below it.
  const below = rows.some(
    ({ row }) => row.kind === "behind" && row.why !== undefined
  )
  if (newest && below)
    return { kind: "quiet", title: `${saidOf(nameOf(app), newest)} is out` }
  if (here?.machine.said && unlooked(here.machine.said))
    return { kind: "quiet", title: "Not checked for updates yet" }
  return { kind: "quiet" }
}

/** This Banda's name, as this window's app says it: `Banda Dev`. */
export const nameOf = (app: AppUpdate | undefined): string =>
  app?.name ?? "Banda"

/** What the title and the bar's hover say once every machine runs the
 * newest, of the Banda named `name`. */
export const upToDate = (name: string) => `${name} is up to date`

/** What the machines know of the versions they name, each by its number
 * as a row says it: the day of its commit, and the PRs its release
 * holds, as the engine read them in the release's notes. */
export type Known = {
  /** This Banda's name: `Banda Dev`. */
  name: string
  /** The reader's day, as `2026-12-01`. */
  today: string
  days: ReadonlyMap<string, string>
  prs: ReadonlyMap<string, readonly number[]>
}

/** What `machines` know at `now`: a machine knows the day of the version
 * it runs, and what the newest's release says. */
export function knownOf(
  app: AppUpdate | undefined,
  machines: readonly MachineUpdates[],
  now: number
): Known {
  const days = new Map<string, string>()
  const prs = new Map<string, readonly number[]>()
  for (const { said } of machines) {
    if (said?.built) days.set(numberOf(said.running), said.built)
    if (!said?.newest || !said.notes) continue
    const newest = numberOf(said.newest)
    if (said.notes.day) days.set(newest, said.notes.day)
    if (said.notes.prs?.length) prs.set(newest, said.notes.prs)
  }
  return { name: nameOf(app), today: todayOf(now), days, prs }
}

/** The day of the version a row names by `number`, as a Person reads
 * it: `today`, `28 Nov`; none where no machine knows it. */
function dayIn(number: string, known: Known): string | undefined {
  const date = known.days.get(number)
  return date === undefined ? undefined : dayOf(date, known.today)
}

/** The version a row names by `number`, with its day where a machine
 * knows it: `1763 · today`. */
const withDay = (number: string, known: Known): string =>
  [number, dayIn(number, known)].filter(Boolean).join(" · ")

/** A row's hover: the version its machine runs with its day, and the one
 * it goes to, `1751 · 28 Nov → 1763 · today`. */
export function hoverOf(row: Row, known: Known): string | undefined {
  if (!row.from) return undefined
  const from = withDay(row.from, known)
  return row.to ? `${from} → ${withDay(row.to, known)}` : from
}

/** The popover's head: its title, and under it a quiet line where one
 * helps, with the PRs the version it names holds. */
export type Head = { title: string; say?: string; prs?: readonly number[] }

/** Whether the bar shows the widget at all: with something to say, or
 * always where the app updates itself, so Check now is at hand. */
export const shownOn = (worst: Worst, app: AppUpdate | undefined): boolean =>
  worst.kind !== "quiet" || app?.always === true

/** The popover's head over `rows` (mock 2026-12-01, variant A): a version
 * ready is in the title, its day and PRs under it; once every machine is
 * up to date, the line under says which version that is. */
export function titleOf(
  rows: readonly { machine: MachineUpdates; row: Row }[],
  newest: string | undefined,
  known: Known
): Head {
  const { name } = known
  const failed = rows.find(({ row }) => row.kind === "failed")
  if (failed) return { title: `Couldn't update ${failed.machine.name}` }
  const updating = rows.find(({ row }) => row.kind === "updating")
  if (updating?.row.to) return { title: `Updating to ${updating.row.to}` }
  const taking = rows.find(({ row }) => row.kind === "taking")
  if (taking?.row.to) return { title: `Downloading ${taking.row.to}` }
  const ready =
    drainingOf(rows) ??
    rows.find(({ row }) => row.kind === "ready" || row.kind === "waits")
  if (ready?.row.to)
    return {
      title: `${name} ${ready.row.to} is ready`,
      say: ready.row.restarting ?? dayIn(ready.row.to, known),
      prs: known.prs.get(ready.row.to),
    }
  const reached = rows.filter(({ row }) => row.kind !== "away")
  // This machine out of reach is not known to be up to date.
  const here = rows.find(({ machine }) => machine.host === undefined)
  if (
    here?.row.kind !== "away" &&
    reached.every(({ row }) => row.kind === "ok")
  ) {
    // Banda Local runs no version a release names.
    const number = newest === undefined ? undefined : shortOf(newest)
    if (number === undefined || reached.length !== rows.length)
      return { title: upToDate(name) }
    return {
      title: upToDate(name),
      say: withDay(number, known),
      prs: known.prs.get(number),
    }
  }
  return { title: newest ? saidOf(name, newest) : name }
}

/** The newest version any machine found on its channel, one away too:
 * what it found is still out. Before any look, the version this window's
 * app goes to, or runs. */
export function newestOf(
  app: AppUpdate | undefined,
  machines: readonly MachineUpdates[]
): string | undefined {
  return (
    machines.reduce<string | undefined>(
      (newest, { said }) => higher(newest, said?.newest),
      undefined
    ) ??
    app?.version ??
    app?.running
  )
}

/** When every machine reached that looks had looked, in ms since the
 * epoch: the oldest of their last looks, so "Checked" is true of each.
 * None while one of them has not looked yet, or none looks. */
export function lookedOf(
  machines: readonly MachineUpdates[]
): number | undefined {
  const looking = machines.filter(
    ({ away, said }) => !away && said !== undefined && said.off === undefined
  )
  const looks = looking.flatMap(({ said }) =>
    said?.looked ? [said.looked] : []
  )
  return looks.length > 0 && looks.length === looking.length
    ? Math.min(...looks)
    : undefined
}

/** "Checked 3 min ago". */
export function lookedWords(looked: number | undefined, now: number): string {
  if (looked === undefined) return "Not checked yet"
  const when = ago(looked, now)
  return when === "now" ? "Checked just now" : `Checked ${when} ago`
}

/** What machine.toml's `updates` says, in words: "When idle". */
export const TAKES = {
  "when-idle": "When idle",
  ask: "Ask",
  off: "Off",
} as const
