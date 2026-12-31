/**
 * Add Project, as the Banda menu goes through it (ADR 0026): the machine
 * it adds on (ADR 0120), its ways, the path field, the question of a
 * foreign folder's trust, and a Project's file's steps (ADR 0184). Plain
 * data, as the menu's own; it knows the menu's rows by their type alone.
 */
import type { Foreign, Peeked, ProjectId } from "@banda/contract"
import type { MachineIcon, Named } from "@banda/contract/machines"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import { tilde } from "../settings/whose"
import { type Answer, ANSWERS, RESTORED } from "../trust/trust"
import type { Branch, Browsing, Choice } from "./menu"

/** The rows of Add Project, among the menu's. */
export type AddChoice =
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
   * said; with none, it is not done, and the menu closes. A folder that
   * is not there yet is made (`create`). */
  | { kind: "restore"; id: string; how?: Restoring; create?: boolean }

/** The branches of Add Project, and the rows the menu runs itself. */
export const ADD_BRANCHES = [
  "add",
  "source",
  "trust",
  "phrase",
  "here",
  "landing",
  "vouch",
] as const
export const ADD_OWN = [
  "adding",
  "answer",
  "folder",
  "backup",
  "restore",
] as const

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
  /** What it holds; one whose Project is `here` lands as a copy, under
   * an id of its own. */
  peeked: Peeked
  folder?: string
  trusted?: boolean
}

/** The steps of a restore once its file opened. */
const RESTORE_STEPS = ["here", "landing", "vouch"] as const
export type RestoreStep = Extract<
  Branch,
  { kind: (typeof RESTORE_STEPS)[number] }
>

export function isRestoreStep(
  branch: Branch | undefined
): branch is RestoreStep {
  return (RESTORE_STEPS as readonly string[]).includes(branch?.kind ?? "")
}

/** The ways to add a Project, as T3 Code's "Add project" lists them, in
 * their order; a Project's file last. */
export const SOURCE_ORDER = ["new", "folder", "file"] as const
export type Source = (typeof SOURCE_ORDER)[number]

const ADD_PROJECT = "Add Project"
const AS_A_COPY = "As a copy"

/** A branch of Add Project's name, as its chip in the field shows it. */
export function addName(
  branch: Extract<Branch, { kind: (typeof ADD_BRANCHES)[number] }>
): string {
  switch (branch.kind) {
    case "add":
      return branch.on ? `on ${branch.on.name}` : ADD_PROJECT
    case "source":
      return sourceWords(branch).title
    case "trust":
      return folderName(branch.how.folder)
    case "phrase":
      return folderName(branch.from)
    case "here":
      return folderName(branch.how.from)
    case "landing":
      return branch.how.peeked.here ? AS_A_COPY : folderName(branch.how.from)
    case "vouch":
      return folderName(branch.how.folder ?? "")
  }
}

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
 * own, not this disk's, and its name stays with the step, as the field
 * names the last one alone. */
export function sourceWords({ source, on }: { source: Source; on?: On }): {
  title: string
  about: string
} {
  if (on?.host === undefined) return SOURCES[source]
  if (source === "new")
    return { ...SOURCES.new, title: `${SOURCES.new.title} on ${on.name}` }
  return source === "folder"
    ? { title: `Folder on ${on.name}`, about: `Browse ${on.name}'s folders` }
    : {
        title: `Backup file on ${on.name}`,
        about: `Restore a Project from a .banda file on ${on.name}`,
      }
}

/** "Add Project", as the branch the menu goes into. */
export const ADD_BRANCH: Branch = { kind: "add", id: "project.add" }

/** "Add Project" on machine `on`, as the branch under it. */
export function onBranch(on: On): Extract<Branch, { kind: "add" }> {
  return { kind: "add", id: `project.add@${on.host ?? ""}`, on }
}

export function sourceBranch(source: Source, on?: On): Branch {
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
  if (inside?.kind === "locate") return folderOf(inside.project.folder)
  if (inside?.kind === "landing")
    return inside.how.folder ?? tilde(inside.how.peeked.folder)
  if (inside?.kind === "inside") return inside.source.words?.() ?? ""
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

/** Whether `row` adds the home folder as the path field starts in it, where
 * one Enter too many would (#5778). One typed by its whole path is meant. */
export function addsHome(row: Choice): boolean {
  return (
    row.kind === "adding" &&
    "create" in row.how &&
    /^~\/*$/.test(row.how.folder)
  )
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
export function trustRows(how: FolderAdding): AnswerRow[] {
  const row = (answer: Answer, trusted: boolean): AnswerRow => ({
    kind: "answer",
    id: trusted ? "answer.trust" : "answer.not-yet",
    how: { ...how, trusted },
    answer,
  })
  return [row(ANSWERS.notYet, false), row(ANSWERS.trust, true)]
}

/** What the field holds going back to `left` from `from`: back from the
 * question, the path as it was typed; back from a file's steps to the
 * path field, the file's folder; back to the phrase or to a copy's
 * question, nothing, as the phrase typed goes with its step. The words of a
 * source that keeps them go along. */
export function wordsBack(from: Branch | undefined, left: readonly Branch[]) {
  const to = left.at(-1)
  const file = from && fileOf(from)
  if (from?.kind === "trust") return from.how.folder
  if (from?.kind === "vouch") return from.how.folder ?? ""
  if (from?.kind === "inside" && from.source.words) return from.source.words()
  if (to?.kind === "source" && file !== undefined) return folderOf(file)
  if (to?.kind === "phrase" || to?.kind === "here") return ""
  return wordsIn(left)
}

/** The file a restore's step is of. */
function fileOf(branch: Branch): string | undefined {
  if (branch.kind === "phrase") return branch.from
  return isRestoreStep(branch) ? branch.how.from : undefined
}

/** The folder a file is in, as a path field goes on from it. */
function folderOf(file: string): string {
  return file.replace(/[^/]*$/, "")
}

/** A folder's own name, the last of its path. */
function folderName(folder: string): string {
  return folder.replace(/\/+$/, "").split("/").at(-1) || folder
}

/** The rows of one way to add a Project, or of "Locate folder", for what
 * is typed: the Project to add or locate first, then for a path the folder
 * above and the folders that fit. */
export function addRows(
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
  if (!how) return folders
  const adding: Choice = { kind: "adding", id: "adding", how }
  // Enter goes into the first folder there: not one of the path before,
  // while the home folder is read.
  if (addsHome(adding) && browsed?.partial !== query) return [adding]
  return [adding, ...folders]
}

/** The rows of a Project's file's path field: the folder above, then the
 * files of its ending and the folders that fit, by name; the files first
 * where a name is typed. A file chosen opens; a folder is gone into. */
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
  // A file's name typed is what Enter opens, before the folder above.
  const named = !query.endsWith("/") && files.length > 0
  return named
    ? [...files, ...above, ...inside]
    : [...above, ...files, ...inside]
}

/** A restore's row's title, as its view says it and its step's words
 * find it. */
export function restoreTitle(
  row: Extract<Choice, { kind: "restore" }>
): string {
  if (!row.how) return "Cancel"
  if (row.how.trusted !== undefined)
    return (row.how.trusted ? RESTORED.trust : RESTORED.notYet).title
  if (row.id === "restore.copy") return "Restore as a copy"
  return row.create ? "Create & Restore here" : "Restore here"
}

/** The rows of a restore's step: Restore as a copy or Cancel, where its
 * Project is here; the folder it lands in, then the folders to go into;
 * or the question of its trust, Not yet first, which Enter takes. */
export function restoreRows(
  inside: RestoreStep,
  query: string,
  browsed: Browsing | undefined
): Choice[] {
  const { how } = inside
  if (inside.kind === "here")
    return [
      { kind: "restore", id: "restore.copy", how },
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
          how: { ...how, folder: query },
          create,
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
