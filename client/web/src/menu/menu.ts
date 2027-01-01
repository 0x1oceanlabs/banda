/**
 * What the Banda menu lists (ADR 0017, ADR 0233): what its sources find
 * (ADR 0022, decision 4), in one list, then what the words themselves can
 * do, as New Task with them; empty, what the sources say is usual. What a row
 * leads to (`MenuRow.inside`) is a branch the menu goes into, as Omarchy's
 * menu does; `Tab` shows what can be done with a row. Plain data, so the
 * window only draws it. It knows no module.
 */
import type { Browsed, ProjectId, ProjectSummary } from "@banda/contract"
import { type Key, sameKey } from "@banda/ui/lib/keys"
import type { MenuAct, MenuRow, Source as RowSource } from "@banda/ui/module"
import {
  ADD_BRANCH,
  ADD_BRANCHES,
  ADD_OWN,
  type AddChoice,
  addName,
  addRows,
  isRestoreStep,
  restoreTitle,
  onBranch,
  type On,
  restoreRows,
  type Source,
  SOURCE_ORDER,
  sourceBranch,
  trustRows,
  wordsBack,
  wordsIn,
} from "./add"
import { folderGone } from "@banda/ui/lib/projects"
import { mostUsed, ranked } from "./rank"

/** One row, and what choosing it does. */
export type Choice =
  /** A new Thread: with `words`, in `project` where given; the menu's own
   * Alt+Enter. */
  | { kind: "ask"; id: string; words: string; project?: ProjectId }
  /** What a source found; choosing it runs it, or goes into the source it
   * leads to (`MenuRow.inside`). */
  | {
      kind: "found"
      id: string
      row: MenuRow
      /** What it is, among the rows of other sources (`Source.kind`). */
      of?: string
    }
  /** A branch: the path field that finds a missing Project's folder. */
  | { kind: "locate"; id: string; project: ProjectSummary }
  | AddChoice
  /** A branch: one source alone, its rows with no words too: what a row
   * leads to, or a module's, as quick open shows the Project's files (ADR
   * 0073, decision 11). In a Project (`Source.project`), every source's
   * there. */
  | { kind: "inside"; id: string; source: RowSource }

const BRANCHES = ["locate", "inside", ...ADD_BRANCHES] as const

/** A row the menu goes into rather than runs. */
export type Branch = Extract<Choice, { kind: (typeof BRANCHES)[number] }>

export function isBranch(row: Choice): row is Branch {
  return (BRANCHES as readonly string[]).includes(row.kind)
}

/** A row the menu runs itself: a Project to add, a folder to type. */
export type Own = Extract<Choice, { kind: (typeof ADD_OWN)[number] }>

export function isOwn(row: Choice): row is Own {
  return (ADD_OWN as readonly string[]).includes(row.kind)
}

type Inside = Extract<Branch, { kind: "inside" }>

/** A branch's name, as its chip in the field shows it. */
export function branchName(branch: Branch): string {
  switch (branch.kind) {
    case "locate":
      return LOCATE
    case "inside":
      return branch.source.label
    default:
      return addName(branch)
  }
}

/** T3 Code's words for finding a missing folder. */
export const LOCATE = "Locate folder"

/** The chips the field shows for `path`, by name: a file chosen says its
 * way, and each name shows once, as the steps of a file's restore name
 * the file. */
export function chipsOf(path: readonly Branch[]): string[] {
  const names = path
    .filter(
      (branch, at) =>
        branch.kind !== "source" ||
        branch.source !== "file" ||
        at === path.length - 1
    )
    .map(branchName)
  return names.filter((name, at) => name !== names[at - 1])
}

/** The words the source gone into keeps (`Source.words`). */
function keptIn(path: readonly Branch[]): string | undefined {
  const inside = path.at(-1)
  return inside?.kind === "inside" ? inside.source.words : undefined
}

/** What the field holds as the menu goes into `path`. */
export const startsWith = (path: readonly Branch[]) =>
  keptIn(path) ?? wordsIn(path)

/** Whether Esc clears `words` first: words a source keeps go back with it. */
export const clears = (path: readonly Branch[], words: string) =>
  keptIn(path) === undefined && words !== wordsIn(path)

/** Where ⌫ on an empty field goes: the branch above, its field as it is
 * there, or as Add Project's steps say (`wordsBack`); the `words` a source
 * keeps go along. */
export function back(
  path: readonly Branch[],
  words = ""
): { path: Branch[]; words: string } {
  const left = path.slice(0, -1)
  if (keptIn(path) !== undefined) return { path: left, words }
  return {
    path: left,
    words: keptIn(left) ?? wordsBack(path.at(-1), left),
  }
}

/** "Add Project" as a row leads to it, while the menu has its steps
 * (#5863, slice 5). */
export const addProject: RowSource = {
  id: ADD_BRANCH.id,
  label: branchName(ADD_BRANCH),
  Find: () => null,
}

/** The branch `source` is, gone into by `id`. While the menu adds Projects
 * itself (#5863, slice 5), `addProject` is its first step, and a Project
 * whose folder is missing goes to find it; one that did not open has its
 * folder (#2820). */
export function branchInto(
  source: RowSource,
  id: string,
  projects: readonly ProjectSummary[]
): Branch {
  if (source === addProject) return ADD_BRANCH
  const gone = projects.find(
    (one) => one.id === source.project && folderGone(one)
  )
  return gone
    ? { kind: "locate", id: locateRoute(gone.id), project: gone }
    : { kind: "inside", id, source }
}

/** `path`, where `words` are typed, with `branch` gone into: in place of the
 * same source where it is on the way there, as what was picked in a list
 * changes what led to it. A source that keeps its words has them there, and
 * its anew too. */
export function goneInto(
  path: readonly Branch[],
  branch: Branch,
  words: string
): Branch[] {
  if (branch.kind !== "inside") return [...path, branch]
  const same = path.findIndex(
    (one) => one.kind === "inside" && one.source.id === branch.source.id
  )
  if (same >= 0) {
    const kept = keptIn(path.slice(0, same + 1))
    return [
      ...path.slice(0, same),
      kept === undefined ? branch : keeping(branch, kept),
    ]
  }
  const last = path.at(-1)
  return last?.kind === "inside" && last.source.words !== undefined
    ? [...path.slice(0, -1), keeping(last, words), branch]
    : [...path, branch]
}

/** `branch`, its source with these words in its field. */
const keeping = (branch: Inside, words: string): Inside => ({
  ...branch,
  source: { ...branch.source, words },
})

/** The route of "Locate folder" for a missing Project. */
export function locateRoute(project: ProjectId): string {
  return `project.locate.${project}`
}

/** Where the menu opens: at its root, or at a source of its own (`start`)
 * as the key sheet, inside the branches of `path`, with `words` typed. Each
 * opening is new: the menu starts again at it, though it is open. */
export type Opening = {
  n: number
  start?: Inside
  path: Branch[]
  words: string
  /** The draft its added Project is for (`place.draft@1`), by its key;
   * none, and a new Task starts in it. */
  draft?: string
}

let openings = 0

/** The menu as Alt+Space opens it, or `at` a source, as Alt+K. */
export function openingAt(at?: RowSource): Opening {
  const start: Inside | undefined = at && {
    kind: "inside",
    id: at.id,
    source: at,
  }
  return { n: ++openings, start, path: [], words: "" }
}

/** The menu at its root, inside `path`. */
function openingInside(path: Branch[], words = startsWith(path)): Opening {
  return { ...openingAt(), path, words }
}

/** The settings Pane's link a route names, `settings.agents.codex` as
 * `agents/codex`; none for a route of the menu's. */
export function settingsLinkOf(route: string): string | undefined {
  const [first, ...rest] = route.trim().split(".")
  return first === "settings" ? rest.join("/") : undefined
}

/**
 * Where `banda menu ROUTE` opens the menu (ADR 0017, decision 7): an
 * empty route at its root, `project.add` in "Add Project"
 * (`project.add.new`, `project.add.folder`, `project.add.file` at one of
 * its ways, ADR 0026;
 * `project.add@arc` on that machine, ADR 0120), `project.locate.<id>`
 * at "Locate folder" for a missing Project, `project.<name>` (or its ID) in
 * a Project, `find.<source>` in a module's source alone, as `find.files.find`
 * in the Project's files, or what a source says of it (`Source.route`), as
 * `views` in the sidebar's view. Any other words open it with them typed
 * in. The Window opens `actions` at the key sheet itself, and a settings
 * route in the settings Pane (`settingsLinkOf`).
 * Before ADR 0069 the routes said `space.`, which is read as `project.`
 * for one stable release (grace).
 */
export function openingOf(
  route: string,
  projects: readonly ProjectSummary[],
  sources: readonly RowSource[] = [],
  machines: readonly On[] = []
): Opening {
  const words = route.trim().replace(/^space\./, "project.")
  const source = sources.find((one) => words === `find.${one.id}`)
  if (source) return openingInside([{ kind: "inside", id: words, source }])
  // `project.add@arc` is on that machine, `project.add@` on this one: a
  // machine the Window does not list, or reaches none but this, asks as
  // `project.add` does.
  const adding = /^project\.add(?:\.(new|folder|file))?(?:@(.*))?$/.exec(words)
  if (adding) {
    const way = adding[1] as Source | undefined
    const host = adding[2]
    const on =
      host === undefined
        ? undefined
        : machines.find((one) => (one.host ?? "") === host && !one.away)
    return openingInside([
      ADD_BRANCH,
      ...(on ? [onBranch(on)] : []),
      ...(way ? [sourceBranch(way, on)] : []),
    ])
  }
  for (const { route } of sources) {
    const into = route?.(words, projects)
    if (into) return openingInside([branchInto(into, into.id, projects)])
  }
  return openingInside([], words)
}

/** A group of rows under its heading; the fallback row has none. */
export type Group = {
  label: string
  rows: Choice[]
}

/** What the menu lists besides the words typed. */
export type Sources = {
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
export type Found = Pick<
  RowSource,
  "id" | "label" | "kind" | "sift" | "used" | "usualLabel"
> & {
  rows: readonly MenuRow[]
}

/** The one list of what fits the words, whatever it is (ADR 0233,
 * decision 2). */
export const RESULTS = "Results"
/** What the words themselves can do: a new Task, a search of the web. */
export const USE_WORDS = "Use these words"

/**
 * The menu's rows for `words`: at its root, or `inside` a branch.
 */
export function menuOf({
  words,
  inside,
  sources,
}: {
  words: string
  inside?: Branch
  sources: Sources
}): Group[] {
  const { found, weight } = sources
  const query = words.trim()
  const byWeight = (row: Choice) => weight(row.id)
  const fitting = <Row extends Choice>(
    rows: readonly Row[],
    texts: (row: Row) => string[]
  ): Row[] => (query ? ranked(rows, query, texts, byWeight) : [...rows])
  const textsOf = (row: Choice) =>
    row.kind === "found"
      ? [row.row.title, ...(row.row.words ?? [])]
      : isBranch(row)
        ? [branchName(row)]
        : []
  // A source's rows: those that fit the words, or, where it says them all,
  // found among them here.
  const sifted = ({ rows, sift }: Found, of?: string) => {
    const all = rows.map((row) => foundRow(row, of))
    return sift ? fitting(all, textsOf) : all
  }
  // What the sources with a heading found: before a word is typed each
  // under its own, in the modules' order; for words one list, the best
  // first whatever it is, not too many of one source at the root. What a
  // source looks up elsewhere, as the engine's files, stands after it: it
  // comes later, and moves no row Enter is about to take.
  const results = (): Group[] => {
    const headed = found.filter((one) => one.label)
    if (!query) return grouped(headed, (one) => sifted(one))
    const best = headed.flatMap((one) =>
      one.sift
        ? sifted(one, one.kind).slice(0, inside ? undefined : one.sift)
        : []
    )
    const later = headed.flatMap((one) =>
      one.sift ? [] : sifted(one, one.kind)
    )
    return [{ label: RESULTS, rows: [...fitting(best, textsOf), ...later] }]
  }
  // The rows of the sources with none.
  const last = (label = ""): Group => ({
    label,
    rows: found.filter((one) => !one.label).flatMap((one) => sifted(one)),
  })

  // In a Project, its new Thread first, as its source finds it.
  if (inside?.kind === "inside" && inside.source.project)
    return nonEmpty([last(), ...results()])
  if (inside?.kind === "inside")
    return grouped(
      found
        .filter((one) => one.id === inside.source.id)
        .map((one) => ({ ...one, label: "" })),
      (one) => sifted(one)
    )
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
                textsOf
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
  // The phrase's words find nothing: they go to the file alone.
  if (inside?.kind === "phrase") return []
  if (isRestoreStep(inside)) {
    const rows = restoreRows(inside, query, sources.browsed)
    // A path is not a title: the folder's step is found by its path.
    return nonEmpty([
      {
        label: "",
        rows:
          inside.kind === "landing"
            ? rows
            : fitting(rows, (row) =>
                row.kind === "restore" ? [restoreTitle(row)] : []
              ),
      },
    ])
  }

  if (!query)
    return grouped(
      found.map((one) => ({ ...one, label: one.usualLabel ?? one.label })),
      ({ rows, used }) =>
        (used ? mostUsed(rows, weight) : rows.filter((row) => row.usual)).map(
          (row) => foundRow(row)
        )
    )
  return nonEmpty([...results(), last(USE_WORDS)])
}

/** One thing that can be done with a row, as `Tab` lists them. */
export type Act = Pick<MenuAct, "title" | "key" | "icon"> & {
  row: Choice
}

/** The key that chooses a row. */
export const OPEN: Key = { code: "Enter" }

/** What Enter does with `row`, in a word, as it says it or as its act by
 * that key, of `acts`, does. */
export function verbOf(row: Choice, acts: readonly Act[]): string {
  if (row.kind === "answer" || (row.kind === "restore" && row.how))
    return "Choose"
  if (row.kind === "restore") return "Cancel"
  if (row.kind === "adding")
    return "name" in row.how ? "Create" : "locate" in row.how ? "Locate" : "Add"
  if (row.kind === "found" && row.row.on !== undefined)
    return row.row.on ? "Turn off" : "Turn on"
  const own = row.kind === "found" ? row.row.verb : undefined
  const act = acts.find(({ key }) => key && sameKey(key, OPEN))
  return own ?? act?.title ?? "Open"
}

/** What can be done with `row`, the first as `Enter` does it. */
export function actsOf(row: Choice): Act[] {
  if (row.kind !== "found") return []
  return actsIn(row.row).map(({ title, key, icon, ...does }) => ({
    title,
    key,
    icon,
    // One with a key counts as its row, chosen; another, as putting a Task
    // off, as itself.
    row: foundRow({
      id: key ? row.id : `${row.id}:${title}`,
      title,
      ...does,
    }),
  }))
}

type FoundRow = Extract<Choice, { kind: "found" }>
const kept = new WeakMap<MenuRow, FoundRow>()

/** `row` as the menu lists it: the same one while its source says the same,
 * so the next letter draws it no second time. */
function foundRow(row: MenuRow, of?: string): FoundRow {
  const before = kept.get(row)
  if (before && before.of === of) return before
  const now: FoundRow = { kind: "found", id: row.id, row, ...(of && { of }) }
  kept.set(row, now)
  return now
}

function actsIn({ acts = [] }: MenuRow): readonly MenuAct[] {
  return typeof acts === "function" ? acts() : acts
}

/** The rows `of` each source under their headings, in the sources' order. */
function grouped(
  found: readonly Found[],
  of: (one: Found) => readonly Extract<Choice, { kind: "found" }>[]
): Group[] {
  const headed = new Map<string, Choice[]>()
  for (const one of found)
    for (const row of of(one)) {
      const heading = row.row.heading ?? one.label
      const rows = headed.get(heading)
      if (rows) rows.push(row)
      else headed.set(heading, [row])
    }
  return [...headed].map(([label, rows]) => ({ label, rows }))
}

function nonEmpty(groups: Group[]): Group[] {
  return groups.filter((group) => group.rows.length > 0)
}
