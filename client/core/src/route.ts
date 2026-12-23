/**
 * The one router for acts (ADR 0106, law 3): where an act runs, by whose
 * its values are, for every Pane, key, menu and Widget alike, so an
 * action does the same from each. It replaces the sets of actions a Pane
 * on another host could run, and the silent drop of the rest: an act
 * runs where its values live, or says why not.
 *
 * Its four owners are a Project, whose machine runs what acts on it; a
 * machine's own thing, by its Host scope's ID, as Settings for arc; the
 * device, as its browser's pages and its disk; and the window, as the
 * arrangement, whatever machine the Panes it moves are on. The window
 * says what it knows of each act's App (`Act`); the router places the
 * values by the Window's hosts (`KeptHosts`), and never runs on this
 * machine what belongs to another.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { Cap } from "./device"
import { type DeviceFile, deviceFile, type ProjectFile } from "./files"
import { type KeptHosts, namedIn, UNKNOWN } from "./hosts"
import { paneHost, type PaneState } from "./pane"
import type { Args } from "./run"

/**
 * Whose an act's values are (ADR 0106, law 3): a Project's, whose machine
 * is the one that has it, as the directory says, `pane`'s args only for an
 * arrangement written before it did (`KeptHosts.hostOf`); a machine's own,
 * by its Host scope's ID; the device's; or the window's.
 */
export type Owner =
  | { project: ProjectId; pane?: Pick<PaneState, "args"> }
  | { machine: ProjectId }
  | "device"
  | "window"

/**
 * An act as the router weighs it: what the window knows of it and of its
 * App. Where it runs:
 *
 * - `owner`: on the machine its values are on, as an App's with an engine
 *   part, there while that machine's welcome lists the App (`app`); or
 *   in this window where the App is the window's, and that machine only
 *   weighs its args (`refuses`), as a link of arc's own;
 * - `device`: on this device, as the browser's pages and this device's
 *   disk, which another machine's values never reach;
 * - `window`: in this window, whatever machine its values are on, as the
 *   arrangement's: what it does to a Project it does through that
 *   Project's session.
 */
export type Act = {
  /** Its words, as a toast names what does not run: "Open in a browser". */
  title: string
  at: "owner" | "device" | "window"
  /** Its App, whose engine part runs it on the owner's machine. */
  app?: string
  /** Where its args name no Project, it acts in the one the Person is in
   * (ADR 0087, decision 4), as an App's acts do. */
  here?: true
  /** Why it does not run on another machine `machine` for these `args`,
   * though nothing else stops it: a `localhost` link of arc's. None where
   * it runs. */
  refuses?: (
    args: Args | undefined,
    machine: string
  ) => Pick<Refused, "why" | "offer"> | undefined
  /** `args` cut to the one thing they name, by its Project and its ID,
   * which is all that goes from a Pane to another machine's Project: a
   * Task a chat names. None where they name no such thing, or for an act
   * that takes more of the Pane's than a name. */
  names?: (args: Args) => Args | undefined
  /** Its args may name a machine, `machine`, by its Host scope's ID, as the
   * one whose settings to open: one the Window shows, whatever its state. */
  machine?: boolean
  /** Why this device does not run it at all, wherever its Project is, as
   * a browser tab opens no file in the system's app. None where it runs. */
  unable?: () => string | undefined
}

/**
 * Where an act is asked from: a Pane, whose values are its owner's alone,
 * so of another machine's Project it only names a thing; or the Person's
 * key, menu or Widget, where Here is, whose args name any Project, and
 * whose Project, where they name none, is Here's.
 */
export type From = { pane: Owner } | { here: Owner }

/** What the router says of an act: it runs, with its args as they go,
 * on host `host` or on this machine; or it does not, and why, in the
 * Person's words, short (`why`) and as a toast says it (`said`). */
export type Route =
  { runs: true; args: Args | undefined; host?: string } | Refused

/** An act that does not run, and why: short (`why`), and as a toast says
 * it (`said`), with text the Person may want to copy (`offer`). */
export type Refused = {
  runs: false
  why: string
  said: string
  offer?: { about: string; copy: string }
}

/** What the router reads of the Window's hosts. */
export type Hosts = Pick<
  KeptHosts,
  "get" | "hostOf" | "seen" | "machines" | "modulesOf" | "sessionOf"
>

/** Where an owner's values are: this machine, a host by its key, or
 * nowhere the Window reaches, in words. */
type Where = { here: true } | { host: string } | { nowhere: string }

/**
 * Where `owner`'s values are, as the Window's hosts place them: a Project
 * on the machine that has it (`KeptHosts.hostOf`, by the directory); a
 * machine by its Host scope's ID, among those the Window shows; none for
 * the device's and the window's. A machine the Window does not show, or a
 * Project no machine it knows has, is nowhere: an act on it fails closed,
 * never on this machine.
 */
function whereOf(hosts: Hosts, owner: Owner): Where | undefined {
  if (owner === "device" || owner === "window") return undefined
  if ("machine" in owner) {
    const machine = hosts.machines
      .get()
      .find((one) => one.machine === owner.machine)
    if (!machine) return { nowhere: UNKNOWN }
    return machine.host === undefined ? { here: true } : { host: machine.host }
  }
  const host = hosts.hostOf(owner.project, owner.pane && paneHost(owner.pane))
  if (host === null) return { nowhere: UNKNOWN }
  return host === undefined ? { here: true } : { host }
}

/**
 * The host whose Host scope's ID is `machine`, whatever its state, by its
 * key: none for this machine, and `null` for one the Window does not show.
 * A key the directory kept counts only until its engine says its ID: that
 * key may be another machine's by now. An owner is placed by another list
 * (`whereOf`): the machines an act runs on, live or away, none stopped.
 */
export function hostOfMachine(
  hosts: Pick<Hosts, "get" | "hostOf">,
  machine: ProjectId
): string | undefined | null {
  const name = hosts.hostOf(machine)
  if (name === undefined) return undefined
  const shown = hosts.get().find((one) => one.name === name)
  return shown && (shown.machine ?? machine) === machine ? shown.name : null
}

const sameWhere = (a: Where, b: Where) =>
  "here" in a
    ? "here" in b
    : "host" in a
      ? "host" in b && a.host === b.host
      : false

/** Host `host`'s name, as the Window shows it or this device last saw it. */
const nameOf = (hosts: Hosts, host: string) =>
  namedIn(hosts.get(), host, hosts.seen).name

/** A machine's name as the Person reads it: a host's, or `device` for
 * this computer. */
const machineName = (hosts: Hosts, where: Where | undefined, device: string) =>
  where && "host" in where ? nameOf(hosts, where.host) : device

const refused = (
  why: string,
  said = why,
  offer?: Refused["offer"]
): Refused => ({ runs: false, why, said, ...(offer && { offer }) })

/**
 * Where `act`, asked `from` a Pane or where the Person is, runs with
 * `args` (ADR 0106, law 3):
 *
 * - A Project its args name is its owner; else, asked from a Pane, the
 *   Pane's owner, whose Project goes into its args, so what runs it acts
 *   on the Pane's; else, for an App's act, Here's; else none, as an act
 *   of the window or the device that takes no Project's values.
 * - A Pane's values are its owner's: a Project of another machine it
 *   names is refused, as values of two machines are, never sent to that
 *   machine in the Pane's place. Only the name of a thing there goes,
 *   with nothing else of the Pane's, for an act that opens it by that
 *   alone (`Act.names`).
 * - What this device cannot do runs nowhere (`Act.unable`), nor what
 *   names a machine the Window does not show (`Act.machine`).
 * - The window's own acts run, whatever their owner.
 * - On this machine, every act runs, as before.
 * - On a host the Window does not know, none runs: it fails closed.
 * - On another machine, the device's acts do not run, nor an App's that
 *   machine's welcome does not list: "Not on arc yet: Open in a browser".
 *   An App's act there runs, while that machine is away too: its own acts
 *   fail at once then, in the words of its pill (ADR 0106, law 4), as a
 *   Pane it opens shows that pill. One whose args do not fit that machine
 *   says so (`Act.refuses`), as a `localhost` link of arc's.
 */
export function routeAct(
  hosts: Hosts,
  act: Act,
  from: From,
  args?: Args
): Route {
  const cannot = act.unable?.()
  if (cannot !== undefined) return refused(cannot)
  if (
    act.machine &&
    typeof args?.machine === "string" &&
    hostOfMachine(hosts, args.machine as ProjectId) === null
  )
    return refused(UNKNOWN)
  const pane = "pane" in from ? from.pane : undefined
  const asked =
    typeof args?.project === "string" ? (args.project as ProjectId) : undefined
  let owner: Owner | undefined
  let runWith = args
  if (asked !== undefined) {
    // The Pane's own Project, and Here's as a Pane's act comes again
    // through the window's run from the Pane in focus, is placed as the
    // Pane is; a Pane's host counts only for a Project no machine the
    // Window knows has, as its host has not listed it yet, which goes
    // there, never to this machine (`KeptHosts.hostOf`). One another
    // machine has is placed by the directory, so a Pane never lends its
    // host to a third machine's Project. Args name no host: the directory
    // places a Project by its ID alone.
    const by = "pane" in from ? from.pane : from.here
    const lends =
      typeof by === "object" &&
      "project" in by &&
      (by.project === asked || pane !== undefined)
    owner = lends ? { project: asked, pane: by.pane } : { project: asked }
    // A Pane of the window's or the device's, as the Sheet's, holds no
    // machine's values, so the Project it names is placed alone.
    const its = pane !== undefined ? whereOf(hosts, pane) : undefined
    if (its !== undefined) {
      if ("nowhere" in its) return refused(its.nowhere)
      const whose = whereOf(hosts, owner)!
      if ("nowhere" in whose) return refused(whose.nowhere)
      if (!sameWhere(whose, its)) {
        const name = "host" in its ? nameOf(hosts, its.host) : "this machine"
        const names = args && act.names?.(args)
        if (!names) return refused(`That is not on ${name}`)
        runWith = names
      }
    }
  } else if (act.at !== "window") {
    owner = pane ?? (act.here && "here" in from ? from.here : undefined)
    if (pane !== undefined && typeof pane === "object" && "project" in pane)
      runWith = { ...args, project: pane.project }
  }
  if (act.at === "window" || owner === undefined)
    return { runs: true, args: runWith }
  const where = whereOf(hosts, owner)
  if (where === undefined || "here" in where)
    return { runs: true, args: runWith }
  if ("nowhere" in where) return refused(where.nowhere)
  const { host } = where
  const shown = hosts.get().find((one) => one.name === host)
  if (!shown)
    return refused(`This window does not reach ${nameOf(hosts, host)}`)
  const modules = hosts.modulesOf(host)
  if (
    act.at === "device" ||
    (act.app !== undefined && modules && !modules.includes(act.app))
  ) {
    const why = `Not on ${nameOf(hosts, host)} yet`
    return refused(why, `${why}: ${act.title}`)
  }
  const no = act.refuses?.(runWith, nameOf(hosts, host))
  if (no) return refused(no.why, no.why, no.offer)
  return { runs: true, args: runWith, host }
}

/**
 * The device as a Pane holds it (ADR 0106, law 1 and law 6): what it can
 * do, by the closed list of capabilities (ADR 0082, decision 12), and
 * whether a file of a Project is one of this computer's, its path here
 * if it is. Thin in stage 2: a Pane asks it, never where it is.
 */
export type PaneDevice = {
  has: (cap: Cap) => boolean
  local: (file: ProjectFile) => DeviceFile | undefined
  /** Where a file another app dropped is on this computer's disk; none
   * where no desktop says, as in a browser. */
  pathOf: (file: File) => DeviceFile | undefined
  /**
   * Why `file`, held over a Pane of `to`'s Project, cannot go there, in
   * the Person's words, where the file is (ADR 0106, decision 3); none
   * when one machine has both. Only the machines count: a drop between
   * two Projects of one machine still goes.
   */
  across: (file: ProjectFile, to: ProjectId) => string | undefined
  /**
   * The machine that has `project`, for what a Pane carries from one
   * machine to another, as a file's copy (ADR 0120, decision 4): its
   * session, where every act there goes, and its name as the Person
   * reads it, the device's own for this computer. It throws as an act
   * there would while the machine is away (`KeptHosts.sessionOf`).
   */
  machineOf: (project: ProjectId) => { engine: Engine; name: string }
}

/** The words for a file on another machine than where it is held
 * (`PaneDevice.across`), by the two machines' names. */
const fileIsOn = (its: string, held: string) =>
  `That file is on ${its}, not on ${held}`

/**
 * The device for a Pane, as `has` says what this device can do and
 * `device` names this computer (`this Mac`): a file is this computer's
 * only where the directory places its Project on this machine, whichever
 * machine's Pane asks.
 */
export function deviceFor(
  hosts: Hosts,
  has: (cap: Cap) => boolean,
  device = "this machine",
  pathOf: (file: File) => string | undefined = () => undefined
): PaneDevice {
  return {
    has,
    pathOf: (file) => {
      const path = pathOf(file)
      return path ? deviceFile(path) : undefined
    },
    local: (file) => {
      const where = whereOf(hosts, { project: file.project })
      return where && "here" in where ? deviceFile(file.path) : undefined
    },
    across: (file, to) => fileAcross(hosts, file, to, device),
    machineOf: (project) => {
      const where = whereOf(hosts, { project })
      return {
        engine: hosts.sessionOf(project),
        name: machineName(hosts, where, device),
      }
    },
  }
}

/** `PaneDevice.across`, for what names no Pane's device, as the window's own
 * `file.attach`: `device` names this computer. */
export function fileAcross(
  hosts: Hosts,
  file: ProjectFile,
  to: ProjectId,
  device: string
): string | undefined {
  const whose = whereOf(hosts, { project: file.project })
  const its = whereOf(hosts, { project: to })
  if (whose === undefined || its === undefined) return undefined
  if ("nowhere" in whose) return whose.nowhere
  if ("nowhere" in its) return its.nowhere
  if (sameWhere(whose, its)) return undefined
  return fileIsOn(
    machineName(hosts, whose, device),
    machineName(hosts, its, device)
  )
}
