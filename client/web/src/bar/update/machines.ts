/**
 * What the update widget says (ADR 0218): a head over every machine, one
 * line and one button for them all (`headOf`), and a row each with a mark
 * (`rowOf`). This machine's row holds this window's app too, as its
 * engine says it (`app`, ADR 0137): one Update does both. Pure, so plain
 * tests cover it; Update.tsx draws it, and Settings → Machines draws a
 * row's line.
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
  /** This page is in Banda's app there, so what the app runs is what the
   * Person looks at; a browser at the machine's door runs its engine's. */
  inApp?: boolean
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

/** What a row can be asked. */
export type Act =
  /** Takes what is ready: this window's app, and the machine's engine. */
  | "update"
  /** Looks again: after a failure. */
  | "retry"
  /** Stops the Agents it waits for, and updates now. */
  | "stop"

/** A machine's row. */
export type Row = {
  kind: RowKind
  /** The version it runs, short. */
  from?: string
  /** The version it goes to, short, while one is on its way or ready. */
  to?: string
  /** What it is, in a word or two. */
  status?: string
  /** Why, in a line, where it needs one. */
  why?: string
  /** The Agents its update waits for. */
  turns?: number
  /** The terminals that hold it too, and close where the Person stops
   * the Agents. */
  terminals?: number
  /** For how many minutes new turns wait there, as the engine drains. */
  drains?: number
  /** Its Agents never paused for it, so its engine holds no turn for it
   * any more (ADR 0222): the Person decides. */
  gaveUp?: boolean
  /** What went wrong, as the program said it. */
  details?: string
  /** What the Person can ask of it. */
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
  /** This window is older than its engine, and the row says so. */
  window?: boolean
}

/** Machine `machine`'s row at `now`. This machine's holds its app, as
 * its engine says it; `turns` Agents work there, where the window counts
 * them itself. `found` is the newest version any machine found
 * (`newestOf`), none before any look: a machine is up to date only on
 * that one, or on the newest it found itself where no other is given. */
export function rowOf(
  machine: MachineUpdates,
  now: number,
  turns?: number,
  found?: string
): Row {
  const engine = engineRow(machine, now, found)
  const said = machine.said
  // What one away last said is not what it does now.
  if (machine.away || !said) return engine
  const app = machine.host === undefined && machine.inApp ? said.app : undefined
  const old = app && olderWindow(app, said.running)
  const row = takingRow(machine, said, engine, now, turns, old !== undefined)
  return old ? ofWindow(row, old, numberOf(said.running)) : row
}

/** `engine`, with this window's app and the Person's Update in it. `old`,
 * where the window is older than its engine: that it just updated is then
 * no news. */
function takingRow(
  machine: MachineUpdates,
  said: UpdateState,
  engine: Row,
  now: number,
  turns: number | undefined,
  old: boolean
): Row {
  // Another machine's app is its own window's to show.
  // One held to a version its Person chose takes no app along.
  const held = said.chosen !== undefined && said.app?.phase === "ready"
  const app = machine.host === undefined && !held ? said.app : undefined
  const row =
    app && !(old && app.phase === "updated")
      ? withApp(engine, app, said.with_app)
      : engine
  if (row.kind !== "ready" && row.kind !== "waits") return row
  // The Person's Update waits there for the Agents (ADR 0137, decision 4).
  if (said.held)
    return heldRow(row, turns ?? said.waits?.turns ?? 0, said.waits, now)
  // What its Update would wait for: the Agents the restart stops.
  const stops = said.with_app ? turns : row.engine ? said.waits?.turns : 0
  return row.act === "update" && stops ? { ...row, turns: stops } : row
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
    const why = waitWords(waits, now)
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
      why: waits?.gave_up && why ? gaveUpWords(why) : why,
      ...stopOf(waits?.turns ?? 0),
      ...(waits?.gave_up && { gaveUp: true }),
      ...(waits?.turns && waits.terminals && { terminals: waits.terminals }),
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
  // One that has not looked yet, as it just started, does not know,
  // unless another machine looked.
  if (unlooked(said) && found === undefined) return { kind: "behind", from }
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

/** What a row that waits for `turns` Agents adds: how many, and that the
 * Person can stop them. */
const stopOf = (turns: number): Pick<Row, "turns" | "act"> =>
  turns > 0 ? { turns, act: "stop" } : {}

/** Why a row waits, in `why`, and that its engine gave up on a pause of
 * its Agents. */
const gaveUpWords = (why: string) =>
  `Its Agents don't pause: stop them to update now. ${why}`

/** `row` once the Person said Update and Agents work there. While the
 * engine drains for them (`drains_until`, ADR 0086, decision 6), new
 * turns wait; it cuts none when that is over, lets new turns start and
 * tries again later (ADR 0215), a few times (`gave_up`, ADR 0222). */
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
  const why = waitWords(waits, 0) ?? "Updates by itself once they finish."
  const gaveUp = turns > 0 && said?.gave_up === true
  const draining = turns > 0 && drains !== undefined && drains > now
  return {
    kind: "waits",
    from: row.from,
    to: row.to,
    status: turns > 0 ? waitingWord(waits, 0) : "Its Agents",
    why: gaveUp ? gaveUpWords(why) : why,
    ...stopOf(turns),
    ...(gaveUp && { gaveUp }),
    ...(turns > 0 && said?.terminals && { terminals: said.terminals }),
    ...(draining && {
      drains: Math.max(1, Math.ceil((drains - now) / MINUTE)),
    }),
  }
}

/** Of one in place that nothing holds. */
const SOON = "Updates by itself in a moment."

/** The version of this window's app, where it is older than its engine,
 * which runs `running`. */
const olderWindow = (app: AppUpdate, running: string) =>
  above(running, app.running) ? shortOf(app.running) : undefined

/** `row` of a machine whose window runs `have`, older than its engine's
 * `runs`: the window is what the Person looks at, so the machine is not up
 * to date with it, and its row names its version (#5831). What the engine
 * does by itself stays the engine's, and why says the window's too. */
function ofWindow(row: Row, have: string, runs: string): Row {
  if (row.kind === "ok" || row.kind === "behind")
    return {
      kind: "behind",
      from: have,
      status: have,
      why: `This window is older than its engine, which runs ${runs}.`,
      window: true,
    }
  // The app's own row names it already.
  if (row.from === have) return row
  const why = row.why ?? (row.kind === "waits" ? SOON : undefined)
  const window = `This window runs ${have}.`
  return { ...row, why: why ? `${why} ${window}` : window, window: true }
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
        kind: "failed",
        from: have ?? engine.from,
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

/** `1 Agent`, `2 Agents`. */
const agents = (turns: number) => (turns === 1 ? "1 Agent" : `${turns} Agents`)

/** The word at a waiting row's right: what holds it. */
function waitingWord(waits: Waits | undefined, now: number): string {
  const turns = waits?.turns ?? 0
  if (turns > 0) return agents(turns)
  if ((waits?.terminals ?? 0) > 0) return "Terminals"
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

/** This Banda's name, as this window's app says it: `Banda Dev`. */
export const nameOf = (app: AppUpdate | undefined): string =>
  app?.name ?? "Banda"

/** What the machines know of the versions they name, each by its number
 * as a row says it: the day of its commit. */
export type Known = {
  /** This Banda's name: `Banda Dev`. */
  name: string
  /** The reader's day, as `2026-12-01`. */
  today: string
  days: ReadonlyMap<string, string>
}

/** What `machines` know at `now`: a machine knows the day of the version
 * it runs, and what the newest's release says. */
export function knownOf(
  app: AppUpdate | undefined,
  machines: readonly MachineUpdates[],
  now: number
): Known {
  const days = new Map<string, string>()
  for (const { said } of machines) {
    if (said?.built) days.set(numberOf(said.running), said.built)
    if (said?.newest && said.notes?.day)
      days.set(numberOf(said.newest), said.notes.day)
  }
  return { name: nameOf(app), today: todayOf(now), days }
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

/** A machine with its row. */
export type Listed = { machine: MachineUpdates; row: Row }

/** What the widget shows over every machine: the bar's icon and its
 * hover, and the popover's head and its one button. */
export type Head = {
  look:
    | "updating"
    | "ready"
    | "failed"
    | "updated"
    /** It waits for the Agents. */
    | "waits"
    | "downloading"
    /** The look the Person asked for runs. */
    | "looking"
    /** Every machine reached runs the newest. */
    | "ok"
    /** Nothing is on its way, and it is not known to be up to date. */
    | "quiet"
  title: string
  /** The quiet line under it. */
  say?: string
  /** What went wrong, as the program said it: the line's hover. */
  details?: string
  /** It waits for the Person's word: the bar's icon has its dot. */
  asks?: boolean
  /** What the button does: to `on`, or to every machine for a look. None
   * while it downloads or installs. */
  act?: Act | "check" | "copy"
  on: readonly Listed[]
  /** A download's share, 0 to 1. */
  share?: number
  /** The command that updates this window's app, for `copy`. */
  command?: string
}

/** A row's why as the head's line: one sentence alone ends with no stop. */
const lineOf = (why: string | undefined) =>
  why?.includes(". ") ? why : why?.replace(/\.$/, "")

/** `arc`, `arc and m1pro`, `3 machines`. */
const namesOf = (rows: readonly Listed[]): string =>
  rows.length > 2
    ? `${rows.length} machines`
    : rows.map(({ machine }) => machine.name).join(" and ")

/** The Agents the updates of `rows` wait for. */
export const turnsOf = (rows: readonly { row: Row }[]) =>
  rows.reduce((turns, { row }) => turns + (row.turns ?? 0), 0)

/** The terminals that stopping the Agents of `rows` closes. */
export const terminalsOf = (rows: readonly { row: Row }[]) =>
  rows.reduce((open, { row }) => open + (row.terminals ?? 0), 0)

/** The head over `rows` (mock 2026-12-23, variant B): what the Person can
 * do first. One that failed does not stand before what is ready on
 * another, or it would keep its Update from them; its row says it.
 * `only` is the host its Person asked to update: Update is that one's,
 * where it has one. */
export function headOf(
  rows: readonly Listed[],
  app: AppUpdate | undefined,
  now: number,
  checking = false,
  only?: string
): Head {
  const machines = rows.map(({ machine }) => machine)
  const known = knownOf(app, machines, now)
  const { name } = known
  const of = (...kinds: RowKind[]) =>
    rows.filter(({ row }) => kinds.includes(row.kind))
  const last = lookedOf(machines)
  const looked = lookedWords(last, now)
  const check = { act: "check", on: [] } as const
  /** `Banda 1763`, or its name alone for what no release names. */
  const named = (to: string | undefined) => (to ? `${name} ${to}` : name)

  const updating = of("updating")
  if (updating[0]) {
    const { to } = updating[0].row
    const restarts = updating.some(({ machine }) => machine.host === undefined)
    return {
      look: "updating",
      title: to ? `Updating to ${to}` : `Updating ${name}`,
      say:
        restarts || rows.length === 1
          ? "Banda restarts by itself in a moment"
          : `${of("ok").length} of ${rows.length} machines done`,
      on: [],
    }
  }

  const all = of("ready").filter(({ row }) => row.act === "update")
  const one = all.filter(({ machine }) => only && machine.host === only)
  const asked = one.length > 0 ? one : all
  if (asked[0]) {
    const { to } = asked[0].row
    const turns = turnsOf(asked)
    const day = to && dayIn(to, known)
    const once = `${agents(turns)} ${turns === 1 ? "finishes" : "finish"}`
    // The app beside an engine that goes on stops no Agent: it waits not.
    const restarts = asked.some(
      ({ machine, row }) => row.app && !machine.said?.with_app
    )
    return {
      look: "ready",
      title: `${named(to)} is ready`,
      say:
        turns > 0
          ? restarts
            ? `This window restarts now, the rest once ${once}`
            : `Updates ${asked.length < rows.length ? `${namesOf(asked)} ` : ""}once ${once}`
          : rows.length === 1
            ? day && `Out ${day}`
            : asked.length < rows.length
              ? `Updates ${namesOf(asked)}`
              : rows.length === 2
                ? "Updates both machines"
                : `Updates all ${rows.length} machines`,
      act: "update",
      on: asked,
    }
  }
  const failed = of("failed")
  if (failed[0])
    return {
      look: "failed",
      title: `Couldn't update ${failed[0].machine.name}`,
      say: lineOf(failed[0].row.why),
      details: failed[0].row.details,
      act: "retry",
      on: failed,
    }
  if (app?.phase === "updated" && !rows.some(({ row }) => row.window))
    return {
      look: "updated",
      title: `Updated to ${numberOf(app.running)}`,
      say: looked,
      ...check,
    }

  const waiting = of("waits")
  const held = waiting.filter(({ row }) => row.act === "stop")
  if (held[0]) {
    const turns = turnsOf(held)
    const finish = turns === 1 ? "it finishes" : "they finish"
    const drains = Math.max(0, ...held.map(({ row }) => row.drains ?? 0))
    // The Person's Update waits for no terminal, one by itself does.
    const open = terminalsOf(held.filter(({ machine }) => !machine.said?.held))
    // Those that never pause first: the button stops the ones it names.
    const stuck = held.filter(({ row }) => row.gaveUp)
    if (stuck[0]) {
      const one = turnsOf(stuck) === 1
      const whose = stuck.length < rows.length ? ` on ${namesOf(stuck)}` : ""
      return {
        look: "waits",
        title: `${stuck[0].row.to ?? name} waits for ${agents(turnsOf(stuck))}${whose}`,
        say: one
          ? "It doesn't pause · stop it to update"
          : "They don't pause · stop them to update",
        act: "stop",
        on: stuck,
        asks: true,
      }
    }
    return {
      look: "waits",
      title: `${held[0].row.to ?? name} waits for ${agents(turns)}`,
      say: drains
        ? `Once ${finish} · new turns wait ${drains} min`
        : `Updates by itself once ${finish}${open > 0 ? ` and ${open === 1 ? "a terminal closes" : `${open} terminals close`}` : ""}`,
      act: "stop",
      on: held,
    }
  }
  // It takes nothing by itself: what another machine can be asked is first.
  const out = of("ready")[0]
  if (out)
    return {
      look: "ready",
      title: `${named(out.row.to)} is ready`,
      say: lineOf(out.row.why),
      ...(out.row.command
        ? { act: "copy", on: [], command: out.row.command }
        : check),
    }

  if (waiting[0])
    return {
      look: "ready",
      title: `${named(waiting[0].row.to)} is ready`,
      say: lineOf(waiting[0].row.why ?? SOON),
      ...check,
    }

  const taking = of("taking")[0]
  if (taking)
    return {
      look: "downloading",
      title: `Downloading ${taking.row.to ?? name}`,
      say: taking.row.size,
      share: taking.row.share ?? 0,
      on: [],
    }
  if (checking)
    return { look: "looking", title: "Checking for updates…", on: [] }
  return {
    ...restOf(rows, app, known, last === undefined ? undefined : looked),
    ...check,
  }
}

/** The head while nothing is on its way: up to date only where every
 * machine reached is known to be. */
function restOf(
  rows: readonly Listed[],
  app: AppUpdate | undefined,
  known: Known,
  /** When they last looked, in words; none while one has not. */
  looked: string | undefined
): Pick<Head, "look" | "title" | "say"> {
  const { name } = known
  const here = rows.find(({ machine }) => machine.host === undefined)
  if (here?.row.kind === "away")
    return {
      look: "quiet",
      title: here.machine.stopped
        ? `${name} is stopped on this machine`
        : `${name}'s updates`,
    }
  if (here?.row.kind === "off")
    return {
      look: "quiet",
      title: `${name}'s updates are off`,
      say: lineOf(here.row.why),
    }
  const newest = higher(
    newestOf(
      app,
      rows.map(({ machine }) => machine)
    ),
    // Before any look, what this window's engine runs is out.
    here?.row.window ? here.machine.said?.running : undefined
  )
  const title = newest ? saidOf(name, newest) : name
  // One that said nothing yet names no version below it.
  const below = rows.filter(
    ({ row }) => row.kind === "behind" && row.why !== undefined
  )
  if (below[0])
    return {
      look: "quiet",
      title: `${title} is out`,
      say:
        below.length === 1
          ? `${below[0].row.window ? "This window" : below[0].machine.name} runs ${below[0].row.from ?? "an older one"}`
          : `${namesOf(below)} run an older one`,
    }
  if (here?.row.kind === "behind" && here.machine.said)
    return { look: "quiet", title: "Not checked for updates yet" }
  const away = rows.filter(({ row }) => row.kind === "away")
  const odd = rows.find(({ row }) => row.kind !== "away" && row.kind !== "ok")
  if (odd) return { look: "quiet", title, say: lineOf(odd.row.why) ?? looked }
  // Banda Local runs no version a release names.
  const number = newest === undefined ? undefined : shortOf(newest)
  const also =
    away.length > 0
      ? `${namesOf(away)} ${away.length === 1 ? "is" : "are"} away`
      : looked?.toLowerCase()
  return {
    look: "ok",
    title: `${name} is up to date`,
    say: number && [number, also].filter(Boolean).join(" · "),
  }
}

/** The bar's hover: the head's title, and how far a download is. */
export const hoverHead = (head: Head): string =>
  head.share === undefined
    ? head.title
    : `${head.title} · ${Math.round(head.share * 100)}%`

/** Whether the bar shows the widget at all: with something to say, or
 * always where the app updates itself, so Check now is at hand. */
export const shownOn = (head: Head, app: AppUpdate | undefined): boolean =>
  (head.look !== "quiet" && head.look !== "ok") || app?.always === true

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
