/**
 * The kinds of Pane this window knows, the Watches on what calls for the
 * Person, the previewers that draw files and what fills the Slots, built
 * from the modules (ADR 0022): theirs, and the window's own, the launcher
 * and another machine's name. A Pane or a Watch runs only while the
 * engine runs its module.
 */
import { ordered, type LinkClaim } from "@banda/ui/lib/claims"
import { type Engine, type ProjectId, Unreachable } from "@banda/contract"
import type { Named } from "@banda/contract/workspaces"
import { type Act, HERE, type KeptHosts, sameData } from "@banda/core"
import type { Verb } from "@banda/ui/intents"
import {
  type Action,
  type AnyPaneKind,
  defineModule,
  type ItemAction,
  type Module,
  type Previewer,
  type Scope,
  scoped,
  type Source,
  type TopPart,
  type Widget,
} from "@banda/ui/module"
import { type Label, type PaneState, paneOf, type Watch } from "@banda/ui/pane"
import type { Filler, Fillers } from "@banda/ui/slots"
import type { LucideIcon } from "lucide-react"
import { toast } from "@banda/ui/components/sonner"
import { memo, useCallback, useSyncExternalStore } from "react"
import type { Kinds } from "./launcher"
import { machineHeader } from "./window/named"
import { backHeader } from "./phone"
import { connectionWidget } from "./bar/connection/Connection"
import { flowWidget } from "./bar/flow/Flow"
import { problemsWidget } from "./bar/problems/Problems"
import { updateWidget } from "./bar/update/Update"
import { modules } from "./modules"
import { keepProblem } from "./problems/keep"
import { settingsPane } from "./settings/pane"
import { countsWidget, SIDEBAR } from "./sidebar"
import type { Entry } from "./tiling/model"
import { tilingWidgets } from "./tiling/widgets"

/** The Settings Pane's scope: its search's key (ADR 0071, decision 1). */
const SETTINGS: Scope = { id: "settings", title: "Settings" }

/** The sidebar's scope (ADR 0098, decision 13): while the focus is in it,
 * its plain keys act on the card picked (`window/actions.ts`). */
const SIDEBAR_SCOPE: Scope = { id: SIDEBAR, title: "Sidebar" }

/** The window's own things, as a module of their own: the settings and
 * their search (ADR 0016), the sidebar's scope,
 * another machine's name in a Pane's header (ADR 0095, decision 7), and on
 * the Bar the sidebar list's counts, the Flow (ADR 0098, decision 20) and
 * the Tiling's widgets (ADR 0087, decision 5). */
export const windowModule = defineModule({
  id: "window",
  engine: false,
  panes: [settingsPane],
  actions: [
    scoped(SETTINGS.id, {
      id: "settings.search",
      title: "Search the settings",
      section: "Settings",
      keys: [{ code: "Slash" }],
    }),
  ],
  scopes: [SETTINGS, SIDEBAR_SCOPE],
  slots: [backHeader, machineHeader],
  bar: [
    countsWidget,
    flowWidget,
    ...tilingWidgets,
    updateWidget,
    problemsWidget,
    connectionWidget,
  ],
})

const all: readonly Module[] = [windowModule, ...modules]

/** What the modules draw in the Window's Top layer when asked, by id. */
export const tops: ReadonlyMap<string, TopPart> = new Map(
  all.flatMap((m) => m.top).map((part) => [part.id, part])
)

/** The Actions the Apps say are usual (`Action.usual`), in the modules'
 * order, as an empty menu offers them: Settings shows their keys beside
 * the window's own. */
export const usuals: readonly { id: string; title: string }[] = all
  .flatMap((m) => m.actions)
  .filter((action) => action.usual)

/** The action that answers each of Banda's verbs (`Action.answers`; ADR
 * 0157), by the verb: an App's, so the page asks for a new Task and names
 * none. One action answers a verb, which a test holds. */
const answers: ReadonlyMap<string, Action> = new Map(
  all
    .flatMap((m) => m.actions)
    .flatMap((action) => (action.answers ? [[action.answers, action]] : []))
)

/** The action that answers `verb`, as `new.task@1`; none while no App
 * here does, so what would ask it draws no button. */
export function answerOf(verb: Verb): Action | undefined {
  return answers.get(verb)
}

/** What goes with `project` as it is removed, as each App that says so
 * says of its own (`Module.goesWith`): "3 Tasks". */
export function goesWith(
  engine: Engine,
  project: ProjectId
): Promise<string[]> {
  return Promise.all(all.flatMap((m) => m.goesWith?.(engine, project) ?? []))
}

/** The first of them: a new Task, while Tasks run. A phone's list has it
 * as its one door to something new. */
export const usual = usuals.at(0)

/** The Panes the modules offer, after the window's own. */
export const kinds: readonly AnyPaneKind[] = all.flatMap((m) => m.panes)

/** Each kind of Pane, and its module, by its kind. Its Pane is drawn
 * again only as its own props change (ADR 0088, decision 7): not as its
 * Tile's title or its Thread's mark does. */
const byKind = new Map(
  all.flatMap((module) =>
    module.panes.map(
      (kind) =>
        [
          kind.kind,
          { kind: { ...kind, Pane: memo(kind.Pane) }, module },
        ] as const
    )
  )
)

/** What the bar's mark hears from the modules (ADR 0005, decision 9), each
 * with its module. */
export const watches: readonly { watch: Watch; module: Module }[] = all.flatMap(
  (module) => module.watches.map((watch) => ({ watch, module }))
)

/** Where the Banda menu finds the modules' rows, each with its module. */
export const sources: readonly { source: Source; module: Module }[] =
  all.flatMap((module) => module.sources.map((source) => ({ source, module })))

/** How the modules draw kinds of file (ADR 0073, decision 6), in their
 * order: a Pane that shows a file picks among them. */
export const previewers: readonly Previewer[] = all.flatMap(
  (module) => module.previewers
)

/** The web addresses the modules open in Banda (ADR 0154, decision 2), in
 * their order, a claim on the rest last: a link a Pane follows opens in
 * the first that claims it. */
export const claims: readonly LinkClaim[] = ordered(
  all.flatMap((module) => module.links)
)

/** What the modules show on the bar, each with its module, by its id.
 * Each is drawn again only as its own props change (ADR 0088, decision
 * 7). */
export const widgets: ReadonlyMap<string, { widget: Widget; module: Module }> =
  new Map(
    all.flatMap((module) =>
      module.bar.map(
        (widget) =>
          [
            widget.id,
            { widget: { ...widget, Widget: memo(widget.Widget) }, module },
          ] as const
      )
    )
  )
/** What fills each Slot (ADR 0082, decision 8): what the modules that
 * run put there, in their order, the window's own first. The Window gives
 * it to what it draws (`Slots`), and each Slot's owner reads its own. */
export function slotsOf(engineModules: readonly string[]): Fillers {
  const fillers: { [slot: string]: Filler[] } = {}
  for (const module of all)
    if (runs(module, engineModules))
      for (const one of module.slots) (fillers[one.slot] ??= []).push(one)
  // Each went in under its own Slot, so each list holds that Slot's alone.
  return fillers as Fillers
}

/** The item actions of the module that lists Items of Pane kind `kind`,
 * found by the kind's first word (ADR 0022, decision 5; ADR 0087,
 * decision 12), in its order. */
export function itemsOf(kind: string): readonly ItemAction[] {
  const id = kind.split(".", 1)[0]
  return all.find((module) => module.id === id)?.items ?? []
}

/** Each module's actions and item actions, by id, with their module. */
const byAction = new Map(
  all.flatMap((module) =>
    [...module.actions, ...module.items].map(
      (action) => [action.id, module] as const
    )
  )
)

/**
 * Where a module's action runs, as the router weighs it (ADR 0106, law
 * 3): an App's with an engine part, on the machine of the Project it acts
 * on, while that machine runs the App; the device's, as the browser's,
 * on this device alone; the window's own module's and an App's with no
 * engine part, as the notifications', in the window. None for an action
 * of no module: one of the window's own.
 */
export function moduleAct(id: string): Omit<Act, "title"> | undefined {
  const module = byAction.get(id)
  if (!module) return undefined
  if (module.engine) return { at: "owner", app: module.id, here: true }
  if (module.device) return { at: "device", here: true }
  return { at: "window" }
}

/**
 * Opening `pane`, as the router weighs it (ADR 0106, decision 2): on the
 * owner's machine where its kind says `elsewhere`, while that machine
 * runs its module; else on this machine alone, as a kind that would reach
 * this device's files. None for a kind this window does not know.
 */
export function kindAct(pane: PaneState): Act | undefined {
  const known = byKind.get(pane.kind)
  if (!known) return undefined
  const { kind, module } = known
  return {
    title: told(() => kind.title(pane.args), kind.kind),
    at: told(() => opensElsewhere(kind, pane.args), false) ? "owner" : "device",
    ...(module.engine && { app: module.id }),
    here: true,
  }
}

/** Whether `kind` opens on its owner's machine with `args`
 * (`PaneKind.elsewhere`). */
const opensElsewhere = (kind: AnyPaneKind, args: PaneState["args"]) =>
  typeof kind.elsewhere === "function"
    ? kind.elsewhere(args)
    : kind.elsewhere === true

export function kindOf(kind: string): AnyPaneKind | undefined {
  return byKind.get(kind)?.kind
}

/** What broke a kind's words, each said once, not at every drawing. */
const broke = new Set<string>()

/**
 * What a kind says of a Pane, or `otherwise` when the Pane's args break
 * it: an Agent or an older Banda may have kept args the kind cannot read,
 * and one such Pane never takes the window down.
 */
function told<T>(say: () => T, otherwise: T): T {
  try {
    return say()
  } catch (error) {
    if (!broke.has(String(error))) {
      broke.add(String(error))
      console.error(error)
      keepProblem(error)
    }
    return otherwise
  }
}

/** The one thing a Pane shows, as its kind names it (`PaneKind.shows`). */
export function showsOf(pane: PaneState): string | null {
  return told(() => kindOf(pane.kind)?.shows?.(pane.args) ?? null, null)
}

/** The Copy a Pane works in, as its kind names it (`PaneKind.copy`), or
 * the string `copy` of its args. */
export function copyOf(pane: PaneState): string | null {
  return told(() => {
    const named = kindOf(pane.kind)?.copy?.(pane.args)
    if (named !== undefined) return named
    const args = pane.args as { copy?: unknown } | null
    return typeof args?.copy === "string" ? args.copy : null
  }, null)
}

/**
 * `pane` as it opens beside a Pane of the same Project that works in
 * `copy` (`copyOf`), as the Pane in focus or the one that opens it (ADR
 * 0145, decision 10): one that acts in a folder (`PaneKind.inCopy`) and
 * names no Copy takes it. Any other, as it is.
 */
export function besideCopy(pane: PaneState, copy: string | null): PaneState {
  if (copy === null || kindOf(pane.kind)?.inCopy !== true) return pane
  if (copyOf(pane) !== null) return pane
  return { ...pane, args: { ...(pane.args as object), copy } }
}

/** Where a Pane of its kind stands in the row: on its Project's workspace
 * when its kind says so (`PaneKind.home`), else right of the Pane in
 * front. Whether the row is on is its caller's to ask. */
export function homeOf(pane: PaneState): "project" | "right" {
  return told(() => kindOf(pane.kind)?.home?.(), false) ? "project" : "right"
}

/** The kinds that say `home`, whatever it answers now: as the engine reads
 * them from the Apps' `window.json`, where it is a flag, and places a Pane
 * of one by the Flow itself (ADR 0110, decision 5). */
export const HOME_KINDS: readonly string[] = kinds
  .filter((kind) => kind.home !== undefined)
  .map((kind) => kind.kind)

/** The kinds that are lists beside other Panes (`PaneKind.narrow`): as
 * the engine reads them from the Apps' `window.json`, and gives a new
 * column for one the narrowest of the Tiling's widths (ADR 0127, decision
 * 4). */
export const NARROW_KINDS: readonly string[] = kinds
  .filter((kind) => kind.narrow === true)
  .map((kind) => kind.kind)

/** The kinds that open as a Group of their own, which lead a Group as it
 * moves: as the engine reads them from the Apps' `window.json`, and
 * refuses a move by (ADR 0110, decision 8). */
export const LEAD_KINDS: readonly string[] = kinds
  .filter((kind) => kind.grouped === true)
  .map((kind) => kind.kind)

/** Whether a Pane opens as a Group of its own (`PaneKind.grouped`). */
export function groupedOf(pane: PaneState): boolean {
  return kindOf(pane.kind)?.grouped === true
}

/** A Group's lead, whose Project the Group moves as: its Agent's Thread,
 * the Pane that opens as a Group of its own (ADR 0102, decision 6). */
export function leads(entry: { pane: PaneState }): boolean {
  return groupedOf(entry.pane)
}

/** A Pane as what makes it that one Pane (`PaneKind.identity`). */
export function identityOf(pane: PaneState): PaneState {
  const identity = kindOf(pane.kind)?.identity
  return told(
    () =>
      identity
        ? { kind: pane.kind, args: { identity: identity(pane.args) } }
        : pane,
    pane
  )
}

/** What Panes said they show now (`PaneProps.label`), by their entry:
 * kept here while the window runs, to draw at once; the engine keeps it
 * too, for a Pane that says nothing here (`tiling/naming.ts`). `null` is
 * a Pane that said it shows none, and so is called by its kind; one that
 * said nothing here, as one not drawn, is not in it. */
let said: ReadonlyMap<string, Label | null> = new Map()
const hearing = new Set<() => void>()
/** The Panes drawn here now, by their entry: what one says is kept. */
const drawn = new Set<string>()

/** What the Pane of `entry` says is kept from now, as it is drawn here,
 * until the function this gives is called, as it is drawn no more: what
 * it said is forgotten then, and what it says as it goes is not kept. */
export function hearLabels(entry: string): () => void {
  drawn.add(entry)
  return () => {
    drawn.delete(entry)
    if (!said.has(entry)) return
    const next = new Map(said)
    next.delete(entry)
    tell(next)
  }
}

/** Keeps what the Pane of `entry` says it shows now, or with `null` that
 * it shows none: a Pane drawn here alone (`hearLabels`). Whether it says
 * another name than it did: its Mark, time and progress are the page's,
 * and no name. A title of no words says none, as the engine keeps it
 * (`kept_name`), unless the Pane says more than its name. */
export function sayLabel(entry: string, says: Label | null): boolean {
  if (!drawn.has(entry)) return false
  const nameAlone = (label: Label) =>
    Object.entries(label).every(
      ([key, value]) => key === "title" || key === "detail" || value == null
    )
  const blank = says && !says.title.trim() && nameAlone(says)
  const label = blank ? null : says
  const was = said.get(entry)
  if (was !== undefined && sameLabel(was, label)) return false
  tell(new Map(said).set(entry, label))
  return (
    was === undefined ||
    was?.title !== label?.title ||
    was?.detail !== label?.detail
  )
}

/** Whether two Panes say the same, or both that they show none. */
const sameLabel = (a: Label | null, b: Label | null): boolean =>
  a === null || b === null ? a === b : sameData(a, b)

function tell(next: ReadonlyMap<string, Label | null>): void {
  said = next
  for (const hear of hearing) hear()
}

/** What Panes said they show now, by their entry. */
export function saidNow(): ReadonlyMap<string, Label | null> {
  return said
}

function hearSaid(hear: () => void): () => void {
  hearing.add(hear)
  return () => hearing.delete(hear)
}

/** What Panes said they show now, drawn again as one says another. */
export function useSaid(): ReadonlyMap<string, Label | null> {
  return useSyncExternalStore(hearSaid, saidNow)
}

/** What the Pane of `entry` said it shows now, `null` when it said none
 * and nothing when it said nothing here, drawn again only as it says
 * another. */
export function useLabel(entry: string): Label | null | undefined {
  const read = useCallback(() => said.get(entry), [entry])
  return useSyncExternalStore(hearSaid, read, read)
}

/**
 * What a Pane is called, the one rule for every place that names it: what
 * it `said` it shows here; where it said none (`null`), its kind's; and
 * where it said nothing here, as one not drawn, what the engine keeps of
 * what it said (`named`; ADR 0143, decision 5), else its kind's.
 */
export function nameOf(
  pane: PaneState,
  said: Label | null | undefined,
  named: Named | undefined
): Label & { Icon: LucideIcon | undefined } {
  return labelOf(pane, said === undefined ? named : (said ?? undefined))
}

/** A Pane's title, quieter detail and icon: what it said it shows `now`,
 * else what its kind gives. */
export function labelOf(
  pane: PaneState,
  now?: Label
): Label & { Icon: LucideIcon | undefined } {
  const kind = kindOf(pane.kind)
  const Icon = kind?.icon
  if (!kind) return { title: "Unknown Pane", detail: null, Icon }
  if (now) return { ...now, Icon }
  return told(
    () => ({
      title: kind.title(pane.args),
      detail: kind.detail?.(pane.args) ?? null,
      Icon,
    }),
    { title: "Pane", detail: null, Icon }
  )
}

/** Lets a Pane's module let go of it (`PaneKind.closed`), on the session
 * `engineOf` gives. Where its machine is out of reach, as that session
 * refuses or the act it answers does, or it may not have heard as it
 * went, `away` hears why: the Window keeps it to let go of once that
 * machine is back (ADR 0106, decision 4). Any other failure is the
 * module's, and is let be. */
export function closedOf(
  engineOf: () => Engine,
  entry: Pick<Entry, "project" | "pane">,
  here: boolean,
  away: (why: Unreachable) => void = () => undefined
): void {
  const kind = kindOf(entry.pane.kind)
  if (!kind?.closed) return
  // Not one no machine the Window knows has: that names no machine.
  const missed = (error: unknown) => {
    if (error instanceof Unreachable && error.machine) away(error)
  }
  let engine: Engine
  try {
    engine = engineOf()
  } catch (error) {
    return missed(error)
  }
  const { project, pane } = entry
  const act = told(
    () => kind.closed?.({ engine, project, args: pane.args, here }),
    undefined
  )
  if (act instanceof Promise) act.catch(missed)
}

/** What hears a Pane closed while its machine was away (`closedOf`): it
 * waits on this device for that machine, said in a toast (ADR 0106,
 * decision 4). */
export function keptAway(
  hosts: KeptHosts,
  { project, pane }: Pick<Entry, "project" | "pane">
) {
  return (why: Unreachable) => {
    hosts.left.add({
      host: why.host,
      boot: hosts.bootOf(why.host),
      project,
      pane,
    })
    toast(
      why.host === HERE
        ? "Closes once Banda is back on this machine"
        : `Closes on ${why.machine} once it is back`
    )
  }
}

/** Lets go of each Pane closed while away once its machine is back, on
 * that machine's engine; one it cannot hear again waits again. Returns
 * how to stop. Each is let go of as one away is, this machine's too:
 * what waits for this one was kept before its engine let go of a
 * terminal by itself (P1-8), so it never heard that Pane leave. */
export const letGoWhenBack = (hosts: KeptHosts) =>
  hosts.onLeft((one, engine) =>
    closedOf(
      () => engine,
      one,
      false,
      (why) => hosts.left.add({ ...one, host: why.host })
    )
  )

/** Whether `module` runs: always, with no engine part; else while the
 * engine runs it. */
export function runs(module: Module, engineModules: readonly string[]) {
  return !module.engine || engineModules.includes(module.id)
}

/** Whether a kind of Pane's module runs. */
export function kindRuns(kind: string, engineModules: readonly string[]) {
  const known = byKind.get(kind)
  return known !== undefined && runs(known.module, engineModules)
}

/** Whether the Pane is a list that sits beside others (`PaneKind.narrow`). */
function narrow(pane: PaneState): boolean {
  return kindOf(pane.kind)?.narrow === true
}

/** Whether a Pane comes as the Sheet, as its kind says (`PaneKind.sheet`,
 * ADR 0102, decision 5). */
export function sheetsOf(pane: PaneState): boolean {
  return kindOf(pane.kind)?.sheet === true
}

/**
 * The rem a column is never drawn narrower than, from the look's `min`:
 * the widest its Panes ask for; a list asks for half.
 */
export function minOf(
  column: { entries: readonly { pane: PaneState }[] },
  min: number
): number {
  return column.entries.some((entry) => !narrow(entry.pane)) ? min : min / 2
}

/** The Panes a Person can start, in the order the menu lists them. */
export function startable(engineModules: readonly string[]): PaneState[] {
  return kinds
    .filter((kind) => kind.start && kindRuns(kind.kind, engineModules))
    .map((kind) => paneOf(kind, kind.start!))
}

/** Those a tile can become: not a kind that comes as the Sheet, as Usage
 * does. */
export function tileable(engineModules: readonly string[]): PaneState[] {
  return startable(engineModules).filter((pane) => !sheetsOf(pane))
}

/** The kinds the launchers offer, as the Window hands them its own: those
 * a tile can become (`tileable`). */
export const KINDS: Kinds = {
  all: kinds.filter((kind) => !kind.sheet),
  runs: kindRuns,
}
