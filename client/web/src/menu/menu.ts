/**
 * What the Banda menu lists (ADR 0017): empty, the Recent Threads and the
 * Actions run most; typed into, the Threads, Projects, what the modules'
 * sources find (ADR 0022, decision 4) and the Actions that fit the words,
 * then the sources' rows with no heading, as New Thread with them. A
 * Project, the sidebar's view and the theme are branches the menu goes
 * into, as Omarchy's menu does, and `Tab` shows what can be done with a
 * row. Plain data, so the window only draws it. It knows no module.
 */
import type {
  Browsed,
  Foreign,
  Peeked,
  ProjectId,
  ProjectSummary,
} from "@banda/contract"
import type { GroupBy } from "@banda/contract/sidebar"
import { standOf } from "@banda/ui/status"
import { type Key, keyLabel, keyText } from "@banda/ui/lib/keys"
import type { Listed, Lists } from "@banda/ui/pane"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import type { MachineIcon, Named } from "@banda/contract/machines"
import type { Action, ItemAction, MenuRow } from "@banda/ui/module"
import type { Shell } from "../window/actions"
import { GROUP_WORDS } from "../sidebar"
import { type Answer, ANSWERS } from "../trust/trust"
import {
  type LookRow,
  schemeRows,
  THEME,
  themeRows,
  THEMES,
  type Theming,
} from "./theme"
import { folderGone } from "@banda/ui/lib/projects"

/** Where the menu opens: its root, or its Actions, as the key sheet. */
export type At = "root" | "actions"

/** One row, and what choosing it does. */
export type Choice =
  /** Opens the Thread; `beside` brings it to this workspace. */
  | {
      kind: "thread"
      id: string
      project: ProjectId
      listed: Listed
      beside?: true
    }
  /** A branch: the Project's Threads, and a new one there. */
  | { kind: "project"; id: string; project: ProjectSummary }
  /** A branch: how the sidebar's list is grouped. */
  | { kind: "views"; id: string }
  /** A branch: the schemes of the theme in force, and Themes… (ADR 0098,
   * decision 21). */
  | { kind: "theme"; id: string }
  /** A branch: the themes there are. */
  | { kind: "themes"; id: string }
  /** Writes look.toml's scheme or theme. */
  | LookRow
  | { kind: "action"; id: string; action: Action<Shell> }
  /** A branch: a family of actions, as the key sheet folds them. */
  | {
      kind: "family"
      id: string
      title: string
      actions: readonly Action<Shell>[]
    }
  /** Waits for a key and binds it to the action, in `keys.toml`. */
  | { kind: "bind"; id: string; action: Action<Shell> }
  /** Frees one of the action's keys, in `keys.toml`. */
  | { kind: "free"; id: string; action: Action<Shell>; key: Key }
  /** A new Thread: with `words`, in `project` where given; the menu's own
   * Alt+Enter, and a Project's Tab. */
  | { kind: "ask"; id: string; words: string; project?: ProjectId }
  /** What a module's source found; choosing it runs it. */
  | { kind: "found"; id: string; row: MenuRow }
  /** Groups the sidebar's list (ADR 0098, decision 7). */
  | { kind: "group"; id: string; group: GroupBy; current: boolean }
  /** Runs one of a Thread's item actions on it, by its id (ADR 0087,
   * decision 12): Later…, Wake now, Archive thread. */
  | {
      kind: "item"
      id: string
      action: string
      project: ProjectId
      listed: Listed
    }
  /** A branch: the ways to add a Project (ADR 0026), `on` a machine once
   * it is known; with none, where the Window reaches other machines, it
   * asks where first (ADR 0120, decision 1). */
  | { kind: "add"; id: string; on?: On }
  /** A branch: one way to add a Project; the field takes its name or path. */
  | { kind: "source"; id: string; source: Source; on?: On }
  /** Adds a Project: a new one by its name, or a folder on disk. */
  | { kind: "adding"; id: string; how: Adding }
  /** A branch: whether to trust a folder on disk that looks foreign, as
   * it is added (ADR 0083, decision 5; ADR 0084, decision 13). Its folder
   * is as it was typed or picked. */
  | { kind: "trust"; id: string; how: FolderAdding; foreign: Foreign }
  /** An answer to that: adds the folder, trusted as `how` says. */
  | { kind: "answer"; id: string; how: FolderAdding; answer: Answer }
  /** A folder the path field lists, or the one above (`up`): choosing it
   * types `path`, as the Person typed the path, to go on in. */
  | { kind: "folder"; id: string; name: string; path: string; up?: true }
  /** A branch: the path field that finds a missing Project's folder. */
  | { kind: "locate"; id: string; project: ProjectSummary }
  /** A Project's file the path field lists (ADR 0184): choosing it opens
   * it, by this device's key or else the phrase step. */
  | {
      kind: "backup"
      id: string
      name: string
      path: string
      size: number
      modified?: number
    }
  /** A branch: the recovery phrase that opens `from`, which this device's
   * key does not; the field takes its words, and they go with the step. */
  | { kind: "phrase"; id: string; from: string }
  /** A branch: the file's Project is on this machine already, and lands
   * only as a copy. */
  | { kind: "here"; id: string; how: Restoring }
  /** A branch: the folder the file lands in, a path field. */
  | { kind: "landing"; id: string; how: Restoring }
  /** A branch: whether to trust the Project restored (ADR 0083, decision
   * 5), Not yet first. */
  | { kind: "vouch"; id: string; how: Restoring }
  /** The next step of a restore, or the restore itself once its trust is
   * said; with none, it is not done, and the menu closes. */
  | { kind: "restore"; id: string; how?: Restoring }
  /** A branch: one module's source alone, its rows with no words too,
   * as quick open shows the Project's files (ADR 0073, decision 11). */
  | { kind: "finds"; id: string; source: string; label: string }

/** A machine a Project is added on (ADR 0120, decision 1): this one, or
 * another by its key in `hosts.toml`, as its row of "Add Project" shows
 * it. An `away` one is listed and adds nothing. */
export type On = {
  /** Its key; none for this machine. */
  host?: string
  name: string
  icon: MachineIcon
  /** What its row says of it: its Projects, or that it is away. */
  about: string
  away?: true
}

/** A machine as "Add Project" takes it: its Projects as the Window shows
 * them, and whether the Window reaches it now. */
export type MachineOn = {
  host?: string
  named: Named
  projects: number
  away: boolean
}

/** The machines "Add Project" asks about: this one first, then the
 * others in the Window's order; none where it reaches no other, so
 * the branch goes on as it did. */
export function machinesOn(machines: readonly MachineOn[]): On[] {
  if (!machines.some((one) => one.host !== undefined)) return []
  return machines.map(({ host, named, projects, away }) => {
    const has = away
      ? "away"
      : projects === 0
        ? "no Projects yet"
        : projects === 1
          ? "1 Project"
          : `${projects} Projects`
    return {
      ...(host !== undefined && { host }),
      name: named.name,
      icon: named.icon,
      // This one says so, as its name alone is one among the others'.
      about: host === undefined ? `${THIS_COMPUTER} · ${has}` : has,
      ...(away && { away: true as const }),
    }
  })
}

/** How a Project is added: a new folder by its name, or a folder on disk,
 * made first when it does not exist, trusted as the Person answered when
 * it looks foreign; or where a missing Project's folder is now (ADR 0026,
 * decision 6). */
export type Adding =
  { name: string } | FolderAdding | { locate: ProjectId; folder: string }

/** A folder on disk to add, made first when `create` says so. */
export type FolderAdding = {
  folder: string
  create: boolean
  trusted?: boolean
}

/** A Project's file as the steps of its restore have it: where it is on
 * the machine it lands on, what opened it, what it said of itself, and
 * then what the Person chose. */
export type Restoring = {
  from: string
  /** This device's key for it, or the phrase typed; held only here. */
  opening: { key: string } | { phrase: string }
  peeked: Peeked
  /** Lands under an id of its own, beside the Project here. */
  copy: boolean
  folder?: string
  /** Whether its folder is to be made. */
  create?: boolean
  trusted?: boolean
}

/** The ways to add a Project, as T3 Code's "Add project" lists them, in
 * their order; a Project's file last. */
export const SOURCE_ORDER = ["new", "folder", "file"] as const
export type Source = (typeof SOURCE_ORDER)[number]

const BRANCHES = [
  "project",
  "views",
  "theme",
  "themes",
  "family",
  "add",
  "source",
  "locate",
  "finds",
  "trust",
  "phrase",
  "here",
  "landing",
  "vouch",
] as const
const OWN = [
  "bind",
  "free",
  "adding",
  "answer",
  "folder",
  "backup",
  "restore",
] as const

/** A row the menu goes into rather than runs. */
export type Branch = Extract<Choice, { kind: (typeof BRANCHES)[number] }>

export function isBranch(row: Choice): row is Branch {
  return (BRANCHES as readonly string[]).includes(row.kind)
}

/** A row the menu runs itself: a key to change, a Project to add, a folder
 * to type. */
export type Own = Extract<Choice, { kind: (typeof OWN)[number] }>

export function isOwn(row: Choice): row is Own {
  return (OWN as readonly string[]).includes(row.kind)
}

/** A branch's name, as its chip in the field shows it. */
export function branchName(branch: Branch): string {
  switch (branch.kind) {
    case "project":
      return branch.project.name
    case "family":
      return branch.title
    case "views":
      return VIEWS
    case "theme":
      return THEME
    case "themes":
      return THEMES
    case "add":
      return branch.on ? `on ${branch.on.name}` : ADD_PROJECT
    case "source":
      return sourceWords(branch).title
    case "locate":
      return LOCATE
    case "finds":
      return branch.label
    case "trust":
      return folderName(branch.how.folder)
    case "phrase":
      return RECOVERY_PHRASE
    case "here":
      return folderName(branch.how.from)
    case "landing":
      return branch.how.copy ? AS_A_COPY : folderName(branch.how.from)
    case "vouch":
      return folderName(branch.how.folder ?? "")
  }
}

const RECOVERY_PHRASE = "Recovery phrase"
const AS_A_COPY = "As a copy"
const VIEWS = "Sidebar view"
/** The ways to group the sidebar's list, in the view menu's order. */
const GROUPS = Object.keys(GROUP_WORDS) as GroupBy[]
const ADD_PROJECT = "Add Project"
/** T3 Code's words for finding a missing folder. */
export const LOCATE = "Locate folder"

/** Each way to add a Project: its row's words. */
export const SOURCES: Record<Source, { title: string; about: string }> = {
  new: { title: "New Project", about: "Start a new Project from a name" },
  folder: { title: "Local folder", about: "Browse a folder on disk" },
  file: {
    title: "From a backup file",
    about: "Restore a Project from its .banda file",
  },
}

/** A way's words on machine `on`: another machine's folders are its
 * own, not this disk's. */
export function sourceWords({ source, on }: { source: Source; on?: On }): {
  title: string
  about: string
} {
  if (on?.host === undefined || source === "new") return SOURCES[source]
  return source === "folder"
    ? { title: `Folder on ${on.name}`, about: `Browse ${on.name}'s folders` }
    : {
        title: `Backup file on ${on.name}`,
        about: `Restore a Project from a .banda file on ${on.name}`,
      }
}

/** "Add Project", as the branch the menu goes into. */
const ADD_BRANCH: Branch = { kind: "add", id: "project.add" }

/** "Add Project" on machine `on`, as the branch under it. */
function onBranch(on: On): Extract<Branch, { kind: "add" }> {
  return { kind: "add", id: `project.add@${on.host ?? ""}`, on }
}

function sourceBranch(source: Source, on?: On): Branch {
  return {
    kind: "source",
    id: `project.add.${source}`,
    source,
    ...(on && { on }),
  }
}

/** The machine the branches of `path` add a Project on; none for this
 * one, and where the menu asked nothing. */
export function onIn(path: readonly Branch[]): On | undefined {
  for (const branch of path.toReversed())
    if (branch.kind === "add" && branch.on) return branch.on
  return undefined
}

/** Whether the field is a path, as in "Local folder" and "Locate
 * folder". */
export function isPathField(inside: Branch | undefined): boolean {
  return (
    inside?.kind === "locate" ||
    inside?.kind === "landing" ||
    (inside?.kind === "source" && inside.source !== "new")
  )
}

/** The ending of the files a path field lists beside its folders: a
 * Project's file's, where one is looked for. */
export function endingIn(inside: Branch | undefined): string | undefined {
  return inside?.kind === "source" && inside.source === "file"
    ? "banda"
    : undefined
}

/** What the field holds as the menu goes into `path`: the path field
 * starts at the home folder, or where the missing folder was. */
export function wordsIn(path: readonly Branch[]): string {
  const inside = path.at(-1)
  if (inside?.kind === "locate")
    return inside.project.folder.replace(/[^/]*$/, "")
  if (inside?.kind === "landing")
    return inside.how.folder ?? inside.how.peeked.folder
  return isPathField(inside) ? "~/" : ""
}

/** A path field's text after a new path is typed over the old one: the
 * new one wins, as in GTK's location bar. `~/~/code` is `~/code`,
 * `~//etc` is `/etc`. */
export function restarted(words: string): string {
  const again = Math.max(words.lastIndexOf("/~/"), words.lastIndexOf("//"))
  return again < 0 ? words : words.slice(again + 1)
}

/** What a folder in a path field does: added, made first when `create`,
 * or found as the missing Project's, which only a folder that is there
 * can be. */
export function pathAdding(
  inside: Branch | undefined,
  folder: string,
  create = false
): Adding | undefined {
  if (inside?.kind !== "locate") return { folder, create }
  return create ? undefined : { locate: inside.project.id, folder }
}

/** The folder on disk adding `how` looks at first, there or to be made,
 * as the Person has not said whether to trust it yet. A new Project from
 * a name, under Banda's root, asks nothing, and a located one keeps its
 * trust. */
export function lookedAt(how: Adding): FolderAdding | undefined {
  return "create" in how && how.trusted === undefined ? how : undefined
}

/** The question a folder that looks foreign asks, as the branch the menu
 * goes into from its path. */
export function trustBranch(how: FolderAdding, foreign: Foreign): Branch {
  return { kind: "trust", id: "project.add.trust", how, foreign }
}

type AnswerRow = Extract<Choice, { kind: "answer" }>

/** The answers to the question: Not yet first, which Enter takes. */
function trustRows(how: FolderAdding): AnswerRow[] {
  const row = (answer: Answer, trusted: boolean): AnswerRow => ({
    kind: "answer",
    id: trusted ? "answer.trust" : "answer.not-yet",
    how: { ...how, trusted },
    answer,
  })
  return [row(ANSWERS.notYet, false), row(ANSWERS.trust, true)]
}

/** Where ⌫ on an empty field goes: the branch above, its field as it is
 * there; back from the question, the path as it was typed; back from a
 * file's steps to the path field, the file's folder, and the phrase typed
 * goes. */
export function back(path: readonly Branch[]): {
  path: Branch[]
  words: string
} {
  const left = path.slice(0, -1)
  const from = path.at(-1)
  const to = left.at(-1)
  const file = from && fileOf(from)
  return {
    path: left,
    words:
      from?.kind === "trust"
        ? from.how.folder
        : from?.kind === "vouch"
          ? (from.how.folder ?? "")
          : to?.kind === "source" && file !== undefined
            ? folderOf(file)
            : to?.kind === "phrase" || to?.kind === "here"
              ? ""
              : wordsIn(left),
  }
}

/** The file a restore's step is of. */
function fileOf(branch: Branch): string | undefined {
  if (branch.kind === "phrase") return branch.from
  if (
    branch.kind === "here" ||
    branch.kind === "landing" ||
    branch.kind === "vouch"
  )
    return branch.how.from
  return undefined
}

/** The folder a file is in, as a path field goes on from it. */
function folderOf(file: string): string {
  return file.replace(/[^/]*$/, "")
}

/** A folder's own name, the last of its path. */
function folderName(folder: string): string {
  return folder.replace(/\/+$/, "").split("/").at(-1) || folder
}

/** The sidebar's view, as the branch the menu goes into. */
const VIEWS_BRANCH: Branch = { kind: "views", id: "views" }

/** The theme, and the themes in it, as the branches the menu goes into. */
const THEME_BRANCH: Branch = { kind: "theme", id: "theme" }
const THEMES_BRANCH: Branch = { kind: "themes", id: "theme.themes" }

/** A Project, as the branch the menu goes into: one whose folder is
 * missing goes to find it; one that did not open has its folder (#2820). */
function projectBranch(project: ProjectSummary): Branch {
  return folderGone(project)
    ? locateBranch(project)
    : { kind: "project", id: `project:${project.id}`, project }
}

function locateBranch(project: ProjectSummary): Branch {
  return { kind: "locate", id: locateRoute(project.id), project }
}

/** The route of "Locate folder" for a missing Project. */
export function locateRoute(project: ProjectId): string {
  return `project.locate.${project}`
}

/** Where the menu opens: at its root or its Actions, inside the
 * branches of `path`, with `words` typed. Each opening is new: the menu
 * starts again at it, though it is open. */
export type Opening = { n: number; at: At; path: Branch[]; words: string }

let openings = 0

/** The menu as Alt+Space opens it, or Alt+K at its Actions. */
export function openingAt(at: At, path: Branch[] = [], words = ""): Opening {
  return { n: ++openings, at, path, words }
}

/** The settings Pane's link a route names, `settings.agents.codex` as
 * `agents/codex`; none for a route of the menu's. */
export function settingsLinkOf(route: string): string | undefined {
  const [first, ...rest] = route.trim().split(".")
  return first === "settings" ? rest.join("/") : undefined
}

/**
 * Where `banda menu ROUTE` opens the menu (ADR 0017, decision 7): an
 * empty route at its root, `actions` at its Actions, `views` in the
 * sidebar's view, `project.add` in "Add Project" (`project.add.new`,
 * `project.add.folder` at one of its ways, ADR 0026; `project.add@arc` on
 * that machine, ADR 0120), `project.locate.<id>`
 * at "Locate folder" for a missing Project, `project.<name>` (or its ID) in
 * a Project, `find.<source>` in a module's source alone, as `find.files.find`
 * in the Project's files. Any other words open it with them typed in. A
 * settings route opens the settings Pane instead (`settingsLinkOf`).
 * Before ADR 0069 the routes said `space.`, which is read as `project.`
 * for one stable release (grace).
 */
export function openingOf(
  route: string,
  projects: readonly ProjectSummary[],
  sources: readonly { id: string; label: string }[] = [],
  machines: readonly On[] = []
): Opening {
  const words = route.trim().replace(/^space\./, "project.")
  if (words === "actions") return openingAt("actions")
  if (words === "views") return openingAt("root", [VIEWS_BRANCH])
  const finds = sources.find((one) => words === `find.${one.id}`)
  if (finds)
    return openingAt("root", [
      {
        kind: "finds",
        id: `find.${finds.id}`,
        source: finds.id,
        label: finds.label,
      },
    ])
  // `project.add@arc` is on that machine, `project.add@` on this one: a
  // machine the Window does not list, or reaches none but this, asks as
  // `project.add` does.
  const adding = /^project\.add(?:\.(new|folder))?(?:@(.*))?$/.exec(words)
  if (adding) {
    const way = adding[1] as Source | undefined
    const host = adding[2]
    const on =
      host === undefined
        ? undefined
        : machines.find((one) => (one.host ?? "") === host && !one.away)
    const path = [
      ADD_BRANCH,
      ...(on ? [onBranch(on)] : []),
      ...(way ? [sourceBranch(way, on)] : []),
    ]
    return openingAt("root", path, wordsIn(path))
  }
  // A Project by its name or ID; one whose folder is missing, at
  // "Locate folder".
  const named = /^project\.(?:locate\.)?(.+)$/.exec(words)?.[1].toLowerCase()
  const project = projects.find(
    (one) => one.id === named || one.name.toLowerCase() === named
  )
  if (!project) return openingAt("root", [], words)
  const path = [projectBranch(project)]
  return openingAt("root", path, wordsIn(path))
}

/** A group of rows under its heading; the fallback row has none. */
export type Group = {
  label: string
  rows: Choice[]
}

/** What the menu lists besides the words typed. */
export type Sources = {
  lists: Lists
  projects: readonly ProjectSummary[]
  actions: readonly Action<Shell>[]
  /** How the sidebar's list is grouped now. */
  group: GroupBy
  /** Whether the sidebar's list is in sections, the new window's, which
   * has no groups: then no row leads to the sidebar's view (#3957).
   * "views" as a route still does, which writes the old window's. */
  sections?: boolean
  /** The theme in force, and the themes there are; none in a device
   * with no pick of a theme, which shows its machine's look and offers
   * no row that would only refuse (ADR 0146, decision 4). */
  theme?: Theming
  /** The clock a Thread's Later is read by (ADR 0074). */
  now: number
  /** A Thread's item actions, its App's and the sidebar list's (ADR
   * 0087, decision 12): Tab lists the rows each offers the menu. */
  items: (listed: Listed) => readonly ItemAction<Shell>[]
  /** What the modules' sources found for the words, in the modules'
   * order, each under its source's heading. */
  found: readonly Found[]
  /** How often and lately a row was chosen, by its id: more ranks first
   * among equal matches. */
  weight: (id: string) => number
  /** The folders that fit the path typed, once the engine said them. */
  browsed?: Browsing
  /** The machines "Add Project" asks about (`machinesOn`). */
  machines?: readonly On[]
}

/** What the engine said for the path `partial`: while the next path is
 * read, its folders still show, but not whether the path exists. */
export type Browsing = Browsed & { partial: string }

/** The rows one source found, under its heading. */
export type Found = { id: string; label: string; rows: readonly MenuRow[] }

/** What the bar's logo does, and what the sidebar's foot held (ADR 0098,
 * decision 21): the sidebar shown or hidden, the key sheet and the theme.
 * The last two have no button left, so the empty menu always offers them
 * all: what is chosen often pushes out T3
 * Code's rows, never these. */
const KEPT = ["sidebar.toggle", "menu.keys", "theme"]

/** The window's own Actions an empty menu offers, as T3 Code's palette
 * offers its own, by the action's id or the branch's; then the kept ones. */
const OWN_USUAL = ["pane.new", "calls.answer", "overview.toggle", ...KEPT]

/** The Actions an empty menu offers: those the Apps say are usual
 * (`Action.usual`), in their order, then the window's own. The menu names
 * no App's (the window's rule 4). */
function usualOf(actions: readonly Action<Shell>[]): string[] {
  return [
    ...actions.filter((action) => action.usual).map((action) => action.id),
    ...OWN_USUAL,
  ]
}

/** A row's id among the usual Actions: an action's own, or the branch's. */
function rootIdOf(row: Choice): string {
  return row.kind === "action" ? row.action.id : row.id
}

/** The key sheet's sections first, in this order; a module's own section
 * (`Action.section`) after them. */
const SECTIONS = ["Tasks", "Panes", "Columns", "Workspaces", "Banda"]

/** How many rows of each group a search shows. */
const SHOWN = { threads: 8, projects: 5, actions: 8, recent: 6 }

/**
 * The menu's rows for `words`: opened `at` its root or its Actions, or
 * `inside` a branch.
 */
export function menuOf({
  words,
  at,
  inside,
  sources,
}: {
  words: string
  at: At
  inside?: Branch
  sources: Sources
}): Group[] {
  const { lists, projects, group, theme, found, weight } = sources
  const byRecent = byRecentAt(sources.now)
  const query = words.trim()
  const byWeight = (row: Choice) => weight(row.id)
  // The actions, and the branches among them, as one list.
  const actions = sources.actions.filter((action) => !action.unlisted)
  const views = sources.sections ? [] : [VIEWS_BRANCH]
  const actionRows: Choice[] = [
    ...actions.map(actionRow),
    ...views,
    ADD_BRANCH,
    ...(theme ? [THEME_BRANCH] : []),
  ]
  // What the sources found: the groups with a heading, by it in the
  // modules' order, and the rows with none.
  const headed = new Map<string, Choice[]>()
  for (const { label, rows } of found)
    if (label)
      headed.set(label, [...(headed.get(label) ?? []), ...rows.map(foundRow)])
  const sourced: Group[] = [...headed].map(([label, rows]) => ({ label, rows }))
  const last: Group = {
    label: "",
    rows: found
      .filter((one) => !one.label)
      .flatMap((one) => one.rows.map(foundRow)),
  }
  const actionTexts = (row: Choice) =>
    row.kind === "action"
      ? [row.action.title, row.action.id]
      : isBranch(row)
        ? [branchName(row)]
        : []
  const threadsOf = (project: string, listed: readonly Listed[]) =>
    listed.map((one) => ({
      kind: "thread" as const,
      id: `thread:${project}:${one.id}`,
      project: project as ProjectId,
      listed: one,
    }))
  const fitting = <Row extends Choice>(
    rows: readonly Row[],
    texts: (row: Row) => string[]
  ): Row[] => (query ? ranked(rows, query, texts, byWeight) : [...rows])

  if (inside?.kind === "finds")
    return nonEmpty([
      {
        label: "",
        rows: found
          .filter((one) => one.id === inside.source)
          .flatMap((one) => one.rows.map(foundRow)),
      },
    ])
  if (inside?.kind === "views")
    return nonEmpty([
      {
        label: "",
        rows: fitting(
          GROUPS.map((by) => ({
            kind: "group" as const,
            id: `group:${by}`,
            group: by,
            current: by === group,
          })),
          (row) => [GROUP_WORDS[row.group], "group by"]
        ),
      },
    ])
  if (theme && inside?.kind === "theme")
    return nonEmpty([
      {
        label: "",
        rows: fitting<Choice>(
          [...schemeRows(theme.now), THEMES_BRANCH],
          lookTexts
        ),
      },
    ])
  if (theme && inside?.kind === "themes")
    return nonEmpty([
      {
        label: "",
        rows: fitting(themeRows(theme.now, theme.listed), lookTexts),
      },
    ])
  if (inside?.kind === "project") {
    const here = inside.project.id
    // Its new Thread first, as its sources find it, then its Threads.
    return nonEmpty([
      last,
      {
        label: "Tasks",
        rows: fitting(
          threadsOf(here, lists[here] ?? []).toSorted(byRecent),
          threadTexts
        ),
      },
      ...sourced,
    ])
  }

  if (inside?.kind === "add") {
    const where = inside.on ? [] : (sources.machines ?? [])
    return nonEmpty([
      {
        label: "",
        rows:
          where.length > 0
            ? fitting(where.map(onBranch), (row) => [row.on?.name ?? ""])
            : fitting(
                SOURCE_ORDER.map((source) => sourceBranch(source, inside.on)),
                actionTexts
              ),
      },
    ])
  }
  if (inside?.kind === "source" || inside?.kind === "locate")
    return nonEmpty([
      { label: "", rows: addRows(inside, query, sources.browsed) },
    ])
  if (inside?.kind === "trust")
    return nonEmpty([
      {
        label: "",
        rows: fitting(trustRows(inside.how), (row) => [row.answer.title]),
      },
    ])
  if (
    inside?.kind === "here" ||
    inside?.kind === "landing" ||
    inside?.kind === "vouch"
  )
    return nonEmpty([
      { label: "", rows: restoreRows(inside, query, sources.browsed) },
    ])

  if (inside?.kind === "family")
    return nonEmpty([
      { label: "", rows: fitting(inside.actions.map(actionRow), actionTexts) },
    ])
  if (at === "actions") {
    if (query)
      return nonEmpty([
        { label: "Actions", rows: fitting(actionRows, actionTexts) },
      ])
    // The key sheet: every action by section, a family as one row, the
    // sidebar's view with the Threads, and Add Project and the theme with
    // Banda's.
    const sections = new Map<string, Choice[]>(
      SECTIONS.map((label) => [label, []])
    )
    const families = new Map<string, Action<Shell>[]>()
    for (const action of actions) {
      if (!sections.has(action.section)) sections.set(action.section, [])
      const rows = sections.get(action.section) ?? []
      const { family } = action
      if (!family) rows.push(actionRow(action))
      else if (families.has(family)) families.get(family)?.push(action)
      else {
        const members = [action]
        families.set(family, members)
        rows.push({
          kind: "family",
          id: `family:${family}`,
          title: family,
          actions: members,
        })
      }
    }
    sections.get("Tasks")?.push(...views)
    sections.get("Banda")?.push(ADD_BRANCH, ...(theme ? [THEME_BRANCH] : []))
    return nonEmpty([...sections].map(([label, rows]) => ({ label, rows })))
  }

  const threads = Object.entries(lists).flatMap(([project, listed]) =>
    threadsOf(project, listed)
  )
  if (!query) {
    // The actions run most, then the ones T3 Code's palette offers; the
    // kept ones keep their room, each in its place among the rest.
    const offers = usualOf(actions)
    const usual = (row: Choice) => {
      const place = offers.indexOf(rootIdOf(row))
      return place === -1 ? offers.length : place
    }
    const kept = (row: Choice) => KEPT.includes(rootIdOf(row))
    const ranked = actionRows
      .filter((row) => byWeight(row) > 0 || offers.includes(rootIdOf(row)))
      .toSorted((a, b) => byWeight(b) - byWeight(a) || usual(a) - usual(b))
    const room = offers.length - ranked.filter(kept).length
    const others = ranked.filter((row) => !kept(row)).slice(0, room)
    const offered = ranked.filter((row) => kept(row) || others.includes(row))
    return nonEmpty([
      {
        label: "Recent Tasks",
        rows: threads.toSorted(byRecent).slice(0, SHOWN.recent),
      },
      { label: "Actions", rows: offered },
    ])
  }

  return nonEmpty([
    {
      label: "Tasks",
      rows: fitting(threads, threadTexts).slice(0, SHOWN.threads),
    },
    {
      label: "Projects",
      rows: fitting(projects.map(projectBranch), (row) =>
        "project" in row ? [row.project.name] : []
      ).slice(0, SHOWN.projects),
    },
    ...sourced,
    {
      label: "Actions",
      rows: fitting(actionRows, actionTexts).slice(0, SHOWN.actions),
    },
    last,
  ])
}

/** One thing that can be done with a row, as `Tab` lists them. */
export type Act = { title: string; key?: Key; row: Choice }

/** The keys a row's acts take in the menu. */
export const OPEN: Key = { code: "Enter" }
const BESIDE: Key = { code: "Enter", shift: true }

/** What can be done with `row`, the first as `Enter` does it. */
export function actsOf(row: Choice, sources: Sources): Act[] {
  switch (row.kind) {
    case "thread": {
      const { project, listed } = row
      const at = {
        project: sources.projects.find((one) => one.id === project),
        now: sources.now,
      }
      // Each row an item action offers the menu, and is on now, read as
      // the sidebar list's `offeredOf` reads it: this file loads no module.
      const items = sources.items(listed).flatMap((action): Act[] => {
        const shown = action.offered?.includes("menu") && action.row(listed, at)
        if (!shown || shown.off) return []
        // Counted as chosen by what it does, as before item actions (#862).
        const id = `${action.does ?? action.id}:${listed.id}`
        const act: Choice = {
          kind: "item",
          id,
          action: action.id,
          project,
          listed,
        }
        return [{ title: shown.title, row: act }]
      })
      return [
        { title: "Open", key: OPEN, row },
        { title: "Open beside", key: BESIDE, row: { ...row, beside: true } },
        ...items,
      ]
    }
    case "project":
      return [
        { title: "Open", key: OPEN, row },
        {
          title: "New Task here",
          row: {
            kind: "ask",
            id: `ask:${row.project.id}`,
            words: "",
            project: row.project.id,
          },
        },
      ]
    case "found":
      return (row.row.acts ?? []).map((act) => ({
        title: act.title,
        key: act.key,
        // An act counts as its row, chosen.
        row: foundRow({ ...row.row, run: act.run }),
      }))
    case "action":
      return [
        { title: "Run", key: OPEN, row },
        {
          title: "Add a key…",
          row: {
            kind: "bind",
            id: `bind:${row.action.id}`,
            action: row.action,
          },
        },
        ...(row.action.keys ?? []).map((key) => ({
          title: `Free ${keyLabel(key)}`,
          row: {
            kind: "free" as const,
            id: `free:${keyText(key)}`,
            action: row.action,
            key,
          },
        })),
      ]
    default:
      return []
  }
}

/** The rows of one way to add a Project, or of "Locate folder", for what
 * is typed: the Project to add or locate first, then for a path the folder
 * above and the folders that fit. */
function addRows(
  inside: Extract<Branch, { kind: "source" | "locate" }>,
  query: string,
  browsed: Browsing | undefined
): Choice[] {
  if (inside.kind === "source" && inside.source === "new")
    return query ? [{ kind: "adding", id: "adding", how: { name: query } }] : []
  if (inside.kind === "source" && inside.source === "file")
    return fileRows(query, browsed)
  const { create, folders } = folderRows(query, browsed)
  const how = query ? pathAdding(inside, query, create) : undefined
  return how ? [{ kind: "adding", id: "adding", how }, ...folders] : folders
}

/** The rows of a Project's file's path field: the folder above, then the
 * files of its ending and the folders that fit, by name. A file chosen
 * opens; a folder is gone into. */
function fileRows(query: string, browsed: Browsing | undefined): Choice[] {
  const { folders } = folderRows(query, browsed)
  const above = folders.filter((folder) => folder.up)
  const inside = folders.filter((folder) => !folder.up)
  const files = (browsed?.entries ?? []).flatMap((entry): Choice[] =>
    entry.size === undefined
      ? []
      : [
          {
            kind: "backup",
            id: `backup:${entry.name}`,
            name: entry.name,
            path: entry.path,
            size: entry.size,
            ...(entry.modified !== undefined && { modified: entry.modified }),
          },
        ]
  )
  return [...above, ...files, ...inside]
}

/** The rows of a restore's step: Restore as a copy or Cancel, where its
 * Project is here; the folder it lands in, then the folders to go into;
 * or the question of its trust, Not yet first, which Enter takes. */
function restoreRows(
  inside: Extract<Branch, { kind: "here" | "landing" | "vouch" }>,
  query: string,
  browsed: Browsing | undefined
): Choice[] {
  const { how } = inside
  if (inside.kind === "here")
    return [
      { kind: "restore", id: "restore.copy", how: { ...how, copy: true } },
      { kind: "restore", id: "restore.cancel" },
    ]
  if (inside.kind === "vouch")
    return [false, true].map((trusted) => ({
      kind: "restore",
      id: trusted ? "restore.trust" : "restore.not-yet",
      how: { ...how, trusted },
    }))
  const { create, folders } = folderRows(query, browsed)
  const here: Choice[] = query
    ? [
        {
          kind: "restore",
          id: "restore.here",
          how: { ...how, folder: query, create },
        },
      ]
    : []
  return [...here, ...folders]
}

export type Folder = Extract<Choice, { kind: "folder" }>

/**
 * For the path `query`: whether adding it makes its folder first, as the
 * engine said for that path, and the folders to go into: the one above,
 * then those that fit. Each is written as the path was typed, `~/code/`
 * from `~/co`; the one above a path typed at `~/` is whole.
 */
export function folderRows(
  query: string,
  browsed: Browsing | undefined
): { create: boolean; folders: Folder[] } {
  if (!browsed) return { create: false, folders: [] }
  const cut = query.lastIndexOf("/")
  const typed = cut === -1 ? `${query}/` : query.slice(0, cut + 1)
  const folders: Folder[] = []
  if (browsed.parent !== "/") {
    const above = typed.replace(/[^/]+\/$/, "")
    const whole = `${browsed.parent.replace(/\/[^/]*$/, "")}/`
    const path = above || whole
    folders.push({
      kind: "folder",
      id: "folder:..",
      name: "..",
      path,
      up: true,
    })
  }
  for (const { name, size } of browsed.entries)
    if (size === undefined)
      folders.push({
        kind: "folder",
        id: `folder:${name}`,
        name,
        path: `${typed}${name}/`,
      })
  return { create: browsed.partial === query && !browsed.exists, folders }
}

function actionRow(action: Action<Shell>): Choice {
  return { kind: "action", id: `action:${action.id}`, action }
}

function foundRow(row: MenuRow): Choice {
  return { kind: "found", id: row.id, row }
}

/** The Person's turn first, as it stands at `now`, then what changed
 * last: the sidebar's order. */
function byRecentAt(
  now: number
): (a: { listed: Listed }, b: { listed: Listed }) => number {
  const turn = ({ listed }: { listed: Listed }) =>
    Number(standOf(listed, now) === "turn")
  return (a, b) => turn(b) - turn(a) || b.listed.changed - a.listed.changed
}

/** A row of the theme's branches, by its words: a scheme's title, a
 * theme's name and what it has. */
function lookTexts(row: Choice): string[] {
  if (row.kind === "look") return [row.title, row.about ?? ""]
  return isBranch(row) ? [branchName(row)] : []
}

function threadTexts({ listed }: { listed: Listed }): string[] {
  return [listed.title, listed.said ?? "", listed.calls ?? ""]
}

/**
 * The things that fit every word of `query`, the best first: a text that
 * is the query, then one that starts with it, then one with a word that
 * starts with it, then one that holds every word. The first text counts
 * most; among equals the one that weighs more, then the list's order.
 */
export function ranked<Thing>(
  things: readonly Thing[],
  query: string,
  texts: (thing: Thing) => string[],
  weight: (thing: Thing) => number = () => 0
): Thing[] {
  const lower = query.toLowerCase()
  const words = lower.split(/\s+/).filter(Boolean)
  const rank = (thing: Thing) => {
    let best: number | undefined
    texts(thing).forEach((text, place) => {
      const found = rankOf(text.toLowerCase(), lower, words)
      if (found === undefined) return
      const score = found + place * 4
      if (best === undefined || score < best) best = score
    })
    return best
  }
  return things
    .flatMap((thing, order) => {
      const found = rank(thing)
      return found === undefined
        ? []
        : [{ thing, order, rank: found, weight: weight(thing) }]
    })
    .sort((a, b) => a.rank - b.rank || b.weight - a.weight || a.order - b.order)
    .map((found) => found.thing)
}

function rankOf(
  text: string,
  query: string,
  words: string[]
): number | undefined {
  if (text === query) return 0
  if (text.startsWith(query)) return 1
  if (text.includes(` ${query}`) || text.includes(`.${query}`)) return 2
  if (words.every((word) => text.includes(word))) return 3
  return undefined
}

function nonEmpty(groups: Group[]): Group[] {
  return groups.filter((group) => group.rows.length > 0)
}
