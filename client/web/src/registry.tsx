/**
 * The kinds of Pane this window knows, the Watches on what calls for the
 * Person, the previewers that draw files and what fills the Slots, built
 * from the modules (ADR 0022): theirs, and the window's own, the launcher
 * and another machine's name. A Pane or a Watch runs only while the
 * engine runs its module.
 */
import { ordered, type LinkClaim } from "@banda/ui/lib/claims"
import type { Engine, ProjectId } from "@banda/contract"
import type { Named } from "@banda/contract/workspaces"
import { type Act, sameData } from "@banda/core"
import type { Verb } from "@banda/ui/intents"
import {
  type Action,
  type AnyPaneKind,
  defineModule,
  type ItemAction,
  type Led,
  type Module,
  type Previewer,
  type Scope,
  scoped,
  type Source,
  type TopPart,
  type Widget,
} from "@banda/ui/module"
import {
  type Draft,
  type Inboxed,
  type Label,
  type Listed,
  type PaneState,
  paneOf,
  type Watch,
} from "@banda/ui/pane"
import type { Filler, Fillers } from "@banda/ui/slots"
import type { LucideIcon } from "lucide-react"
import { memo, useCallback, useSyncExternalStore } from "react"
import type { Kinds } from "./launcher"
import { machineHeader } from "./window/named"
import { actionsSource } from "./actions/source"
import { machinesSource } from "./machines/source"
import { backHeader } from "./phone"
import { connectionWidget } from "./bar/connection/Connection"
import { problemsWidget } from "./bar/problems/Problems"
import { awakeWidget } from "./bar/awake/Awake"
import { updateWidget } from "./bar/update/Update"
import { bellWidget } from "./bar/bell/Bell"
import { modules } from "./modules"
import { keepProblem } from "./problems/keep"
import { settingsPane } from "./settings/pane"
import { countsWidget, SIDEBAR, viewsSource } from "./sidebar"
import type { Entry } from "./tiling/model"
import { asideWidget } from "./tiling/widgets"
import { projectsSource, tasksSource } from "./window/sources"

/** The Settings Pane's scope: its search's key (ADR 0071, decision 1). */
const SETTINGS: Scope = { id: "settings", title: "Settings" }

/** The sidebar's scope (ADR 0098, decision 13): while the focus is in it,
 * its plain keys act on the card picked (`window/actions.ts`). */
const SIDEBAR_SCOPE: Scope = { id: SIDEBAR, title: "Sidebar" }

/** The window's own things, as a module of their own: the settings and
 * their search (ADR 0016), the sidebar's scope,
 * the Tasks, the Projects and the sidebar's view as the Banda menu finds
 * them,
 * another machine's name in a Pane's header (ADR 0095, decision 7), and on
 * the Bar the sidebar list's counts, the set-aside pill and the Window's status. */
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
  sources: [tasksSource, projectsSource, viewsSource],
  slots: [backHeader, machineHeader],
  bar: [
    countsWidget,
    asideWidget,
    awakeWidget,
    bellWidget,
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

/** The modules whose lists come from their machine's inbox where its
 * engine says them there (P4-5b), each with its module. */
export const inboxed: readonly { inbox: Inboxed; module: Module }[] =
  all.flatMap((module) =>
    module.inbox ? [{ inbox: module.inbox, module }] : []
  )

/** Where the Banda menu finds its rows, each with its module, in the order
 * their headings stand: the window's own, the Apps', then the machines and
 * the actions. */
export const sources: readonly { source: Source; module: Module }[] = [
  ...all.flatMap((module) =>
    module.sources.map((source) => ({ source, module }))
  ),
  ...[machinesSource, actionsSource].map((source) => ({
    source,
    module: windowModule,
  })),
]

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

/** The module that lists Items of Pane kind `kind`, by its first word. */
const listerOf = (kind: string) => {
  const id = kind.split(".", 1)[0]
  return all.find((module) => module.id === id)
}

/** The item actions of the module that lists Items of Pane kind `kind`,
 * found by the kind's first word (ADR 0022, decision 5; ADR 0087,
 * decision 12), in its order. */
export function itemsOf(kind: string): readonly ItemAction[] {
  return listerOf(kind)?.items ?? []
}

/** Where `item` of `project` leads in the Banda menu, as its App says
 * (`Module.leads`). */
export function leadsTo(item: Listed, project: ProjectId): Led | undefined {
  return listerOf(item.pane.kind)?.leads?.(item, project)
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

/** The id of the module whose kind of Pane it is. */
export function moduleOf(kind: string): string | undefined {
  return byKind.get(kind)?.module.id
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

/** `pane` made anew by the ID of what it shows and nothing else of its
 * args (`PaneKind.named`): none where it shows no thing, or its kind is
 * not named so, as a terminal, whose args may hold a line to run. */
export function namedOf({ kind, args }: PaneState): PaneState | undefined {
  const shows = showsOf({ kind, args })
  if (typeof shows !== "string") return undefined
  const named = told(() => kindOf(kind)?.named?.(shows), undefined)
  return named && { kind, args: named }
}

/** What a Pane is a draft of, as its kind names it (`PaneKind.draft`). */
export function draftOf(pane: PaneState): Draft | null {
  return told(() => kindOf(pane.kind)?.draft?.(pane.args) ?? null, null)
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

/** The kinds whose close ends what they show (`PaneKind.gone`): as the
 * engine reads them from the Apps' `window.json`, and keeps no closed
 * Pane of one to come back. */
export const GONE_KINDS: readonly string[] = kinds
  .filter((kind) => kind.gone === true)
  .map((kind) => kind.kind)

/** The args that make a Pane the one it is, by its kind (`PaneKind.own`):
 * as the engine reads them from the Apps' `window.json`, and shows the
 * Person no second one as two arrangements join. */
export const OWN_ARGS: Readonly<Record<string, string[]>> = Object.fromEntries(
  kinds.flatMap(({ kind, own }) => (own ? [[kind, [...own]]] : []))
)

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

/** A Pane as what makes it that one Pane (`PaneKind.own`, `identity`). */
export function identityOf(pane: PaneState): PaneState {
  const { own, identity } = kindOf(pane.kind) ?? {}
  return told(() => {
    const { kind, args } = pane
    if (identity) return { kind, args: { identity: identity(args) } }
    if (!own) return pane
    const kept = own.map((arg) => [arg, args[arg] ?? null])
    return { kind, args: Object.fromEntries(kept) }
  }, pane)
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

/** Whether the Pane of `entry` is drawn here, said it anything yet or
 * not. */
export const drawnHere = (entry: string): boolean => drawn.has(entry)

/** Keeps what the Pane of `entry` says it shows now, or with `null` that
 * it shows none: a Pane drawn here alone (`hearLabels`). Whether it says
 * another name than it did, or another thing its close ends: its Mark,
 * time and progress are the page's, and no name. A title of no words
 * says none, as the engine keeps it (`kept_name`), unless the Pane says
 * more than its name. */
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
    was?.detail !== label?.detail ||
    was?.ends !== label?.ends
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
  const Icon = told(() => kind?.iconOf?.(pane.args), undefined) ?? kind?.icon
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

/** Lets a Pane's module let go of what this device keeps for it
 * (`PaneKind.closed`). What its Project's machine keeps, that machine's
 * engine lets go of as the workspaces say the Pane left, carried there
 * while it is away (ADR 0182, decision 5). */
export function closedOf({ project, pane }: Pick<Entry, "project" | "pane">) {
  told(
    () => kindOf(pane.kind)?.closed?.({ project, args: pane.args }),
    undefined
  )
}

/** What a Pane keeps running on its Project's machine, as its kind names
 * it (`PaneKind.running`). */
export function runningOf(pane: PaneState): readonly string[] {
  return told(() => kindOf(pane.kind)?.running?.(pane.args) ?? [], [])
}

/** Whether words its Person did not send are kept for a Pane alone, as its
 * kind says (`PaneKind.unsent`). */
export function unsentIn(pane: PaneState): boolean {
  return told(() => kindOf(pane.kind)?.unsent?.(pane.args) ?? false, false)
}

/** Whether a Pane is a new one with nothing of its Person's in it, as its
 * kind says (`PaneKind.empty`). */
export function emptyIn(pane: PaneState): boolean {
  return told(() => kindOf(pane.kind)?.empty?.(pane.args) ?? false, false)
}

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

/** Whether a Pane comes as the Sheet, as its kind says (`PaneKind.sheet`,
 * ADR 0102, decision 5). */
export function sheetsOf(pane: PaneState): boolean {
  return kindOf(pane.kind)?.sheet === true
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
