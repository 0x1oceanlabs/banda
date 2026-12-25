/**
 * The sidebar as the Person's inbox of their Agents' work (ADR 0098,
 * decisions 1–5, 12 and 24), a step of `sidebarOf` (`drawn.ts`): the
 * rows in, each where `status.ts` says it stands (`rowsOf`), and this
 * machine's Projects that wait for the Person (decision 16); out, each
 * tab's count, the blocks the list draws for the tab in view, what inbox
 * zero or the first run says (decision 25), and the one order of what
 * calls, which `Alt+U` and the counts go by. A Thread another Agent
 * started is its child: at work, it sits under its parent. It never works
 * out where a Thread stands, only where it goes in its place. Pure, with
 * no DOM and no React; its tests go through `sidebarOf`.
 */
import type { ProjectSummary } from "@banda/contract"
import { loudest, type MarkState } from "@banda/ui/lib/mark-state"
import { atOf, lookOf, ownArc, STAND_WORDS, type Stand } from "@banda/ui/status"
import type { Drawn, SidebarInput } from "./drawn"
import { itemKey, keyOf, liveWork, pieceKey, type Row, rowKey } from "./rows"
import {
  groupsOf,
  jumpFor,
  linksOf,
  placeOf,
  projectCard,
  summaryOf,
  type Catalog,
  type Jumps,
  type Parts,
  type Summary,
} from "./groups"
import type { Settings } from "./settings"
import { dayAt } from "../../calls/later-time"
import { folderGone } from "@banda/ui/lib/projects"

/** The tabs at the sidebar's top, in their order, as `1`–`4` pick them. */
export type Tab = "inbox" | "working" | "later" | "archive"
export const TABS: readonly Tab[] = ["inbox", "working", "later", "archive"]

/** A place with nothing in it, which says what goes there (decision 25):
 * a tab but the Inbox, whose is inbox zero. */
export type EmptyAt = Exclude<Tab, "inbox">

/** How the Person has the list in view, with what `sidebar.toml` says of
 * it: how it is grouped, and Your turn's order and whether the Inbox
 * shows Open and the Working shelf, each as by default when left out. */
export type InboxView = SidebarInput["view"] &
  Partial<Pick<Settings, "group" | "arcs" | "projects">> &
  Partial<Settings["inbox"]>

/** A row as its place draws it, with the moment its time counts from:
 * the call's, or when it woke; the start of the turn at work; the last
 * change; the wake time, or when it was put off with none; when it was
 * archived. A child also names its parent. */
export type Entry = { row: Row; at: number; child?: Child }

/** A Thread another Agent started through Banda (decision 24): its
 * parent's title, which line 3 says, and whether it sits under its parent
 * with ↳, as at work; `arc` where its parent is an Arc, which leads it
 * (#2742, row 4), and whether that Arc's machine is out of reach. */
export type Child = {
  parent: string
  under?: true
  arc?: { away: boolean }
}

/** What inbox zero says (decision 4): how many work, when the next one
 * wakes by its time, and, once a week, how many sleep until Someday; or,
 * on the first run, that a Project starts it all (decision 25). */
export type Zero = {
  working: number
  next?: number
  someday?: number
  first?: true
}

/** What a Project waits for the Person to do (decision 16): find the
 * folder it was in, or read why it did not open (#2820). One not trusted
 * is said over the composer of its own Tasks, not here (decision 16, as
 * amended 2026-12-17, #4008). */
export type ProjectAsks = "missing" | "closed"

/** A Project of this machine that waits for the Person: a card of its
 * own in Your turn, with what it asks. */
export type ProjectCall = { project: ProjectSummary; asks: ProjectAsks }

/** The look a Project's card shows: one whose folder is gone, or that
 * did not open, stops all its work, as a failure does. */
export const PROJECT_LOOK: Readonly<Record<ProjectAsks, MarkState>> = {
  missing: "failed",
  closed: "failed",
}

/**
 * This machine's Projects that wait for the Person, in their order: one
 * whose folder is missing or that did not open. A Thread's own No
 * Project asks nothing.
 */
export function projectCallsOf(
  projects: readonly ProjectSummary[]
): ProjectCall[] {
  return projects.flatMap((project): ProjectCall[] =>
    project.scratch || project.archived || !project.missing
      ? []
      : [{ project, asks: folderGone(project) ? "missing" : "closed" }]
  )
}

/** The loudest look of `calls`: what the Bar's Mark shows of them
 * (#3898), at rest with none. */
export const projectsMark = (calls: readonly ProjectCall[]): MarkState =>
  loudest(calls.map(({ asks }) => PROJECT_LOOK[asks]))

/** What the Inbox hears of this machine's Projects: those that wait for
 * the Person, and whether none of its own is there yet, the first run. */
export type ProjectsHeard = {
  calls?: readonly ProjectCall[]
  catalog?: Catalog
  none?: boolean
}

/** One block of the list, top down. Each has a key that stays its own. */
export type Block =
  /** A part's or a bucket's heading, with how many it holds. */
  | { kind: "head"; key: string; label: string; count?: number }
  /** An Arc's line in the Arcs' folder, the list's first part where
   * every place stands in one list (ADR 0187, decision 6; #2742, rows 77,
   * 78 and 91): its `count` of unread messages, its card's, as its engine
   * counted them. The folder's first line, the main Arc's, says whether
   * it `folds` where Arcs stand under it; folded, its count is the whole
   * folder's, the lists' sums added, `partial` where that is at least so
   * many. */
  | {
      kind: "arc"
      key: string
      row: Row
      count?: number
      partial?: true
      folds?: boolean
      calls?: ArcCalls
    }
  /** "Other members'", the line of the Arcs' folder after which the Arcs
   * of its other members stand, and how many they are (#5370). */
  | { kind: "arc-others"; key: string; count: number; folded: boolean }
  /** "New Arc", the last of the Person's own lines in the Arcs' folder (#2742, row 73): the
   * id of the Pane that holds its `draft`, while one is open. With no Arc
   * listed it is the `first` one's line, "Arc", alone in the folder
   * (#3892). */
  | { kind: "new-arc"; key: string; draft?: string; first?: true }
  /** A section's head, where every place stands in one list (ADR 0188):
   * its word, how many it holds where it says so, and whether it is
   * folded; unless it is, what it holds follows it. */
  | {
      kind: "section"
      key: string
      label: string
      count?: number
      folded: boolean
    }
  /** A group's header (decision 7): its Project (none for the group of
   * no Project) and the other machine it is on, whether it is folded,
   * and its rollup: the loudest look of what calls in it, how many wait
   * for the Person and how many work. */
  | {
      kind: "group"
      key: string
      project?: ProjectSummary
      host?: string
      folded: boolean
      mark: MarkState
      waiting: number
      working: number
      /** In sections, the counts and the folders of this group. */
      summary?: Summary
    }
  /** The hairline above Open (decision 3). */
  | { kind: "divider"; key: string }
  /** A Project that waits for the Person, first in Your turn (decision
   * 16). */
  | ({ kind: "project"; key: string } & ProjectCall)
  /** Cards of one place, in their order; Pinned's, a block a card, have
   * one key, as they are one part. */
  | { kind: "rows"; key: string; stand: Stand; rows: Entry[] }
  /** What a cut list leaves out: the shelf's "+ N more", the Archive's
   * "Show older"; under the Archive's section, "All in the archive", with
   * how many it holds. */
  | {
      kind: "more"
      key: string
      of: More
      count: number
    }
  /** A parent's children at work past the first three: "↳ + 4 more at
   * work", by its card's key. */
  | { kind: "more"; key: string; of: "children"; parent: string; count: number }
  /** Inbox zero, in words. */
  | ({ kind: "zero"; key: string } & Zero)
  /** A place with nothing in it, which says what goes there (decision
   * 25). */
  | { kind: "empty"; key: string; tab: EmptyAt }

/** A cut list: Working's shelf, the Archive's tab, the Archive's section. */
type More = "working" | "archived" | "archive"

/** A group's header, when the list is grouped. */
export type GroupBlock = Extract<Block, { kind: "group" }>

/** A tab's count, and whether it is the Person's turn there. */
export type TabCount = { count: number; calls: boolean }

/** The Inbox as `sidebarOf` says it, the list still in its blocks. In
 * sections, the Panes' head stands in its place with no count, for
 * `sidebarOf` to put the open Panes that are no Task's there, or take it
 * out. */
export type Inbox = Pick<
  Drawn,
  "tabs" | "yours" | "zero" | "keys" | "jumps"
> & {
  blocks: Block[]
}

/** How many of Working the Inbox's shelf shows before "+ N more": its
 * Threads that are no child at work, each with its children. */
export const SHELF = 6

/** How many children at work a parent shows before "+ N more at work". */
export const CHILDREN = 3

/** How many archived Threads the Archive draws before "Show older": a
 * list over about 200 rows is not drawn whole (ADR 0088, decision 7). */
export const ARCHIVE_SHOWN = 200

/** How many archived Threads the Archive's section shows before "All in
 * the archive". */
export const ARCHIVE_FIRST = 3

/** The sections of the list with every place in it, in their order (ADR
 * 0188): the Arcs' folder and in it the other members', what the Person pinned, the Inbox's parts, the
 * open Panes that are no Task's, then Later and the Archive. The folder,
 * its others and the last two first show folded. */
export type Section =
  | "arcs"
  | "others"
  | "pinned"
  | "turn"
  | "open"
  | "working"
  | "panes"
  | "later"
  | "archive"
const SHUT: ReadonlySet<Section> = new Set([
  "arcs",
  "others",
  "later",
  "archive",
])

/** The Arcs' folder as the sidebar is given it: its sum, the lists'
 * added where they are joined (`ArcsSum` of the stores), the Task in
 * focus by its `project:thing` key, and the Pane that holds the `draft`
 * of a new Arc, by its id, while one is open. */
export type ArcsHeard = {
  sum?: { unread: number; partial: boolean }
  focus?: string
  draft?: string
}

/** The key of "New Arc" among the list's stops. */
const NEW_ARC = "arcs:new"

/** A section's key, its head's and its fold's. */
export const sectionKey = (section: Section): string => `section:${section}`

/** Whether `section` is folded, by what the Person `turned` from how it
 * first shows. */
export const sectionFolded = (
  section: Section,
  turned?: ReadonlySet<string>
): boolean => (turned?.has(sectionKey(section)) ?? false) !== SHUT.has(section)

/** The word of the open Panes that are no Task's, a section's or the
 * list's last part's. */
export const PANES = "Panes"

/** The word of the Tasks the Person pinned, a section's. */
const PINNED = "Pinned"

/** A Thread at work and its children at work under it, theirs too, each
 * by when it began. */
type Family = { entry: Entry; children: Entry[] }

/** Later's buckets, in their order (decision 5), by their keys. */
const LATER = [
  ["today", "Today"],
  ["tomorrow", "Tomorrow"],
  ["later", "Later"],
  ["someday", "Someday"],
  ["done", "When done"],
] as const
type Bucket = (typeof LATER)[number][0]

/** Whether the Thread of `entry` wakes by its time. */
const timed = ({ row }: Entry) => row.listed.later?.until !== undefined
/** Whether the Thread of `entry` sleeps until Someday. */
const someday = ({ row }: Entry) => row.listed.later?.someday === true

/** Which of Later's buckets holds `entry`: by its time, against the local
 * midnights of tomorrow and the day after; else Someday, or When done. */
function bucketOf(entry: Entry, tomorrow: number, after: number): Bucket {
  if (!timed(entry)) return someday(entry) ? "someday" : "done"
  if (entry.at < tomorrow) return "today"
  return entry.at < after ? "tomorrow" : "later"
}

const oldest = (a: Entry, b: Entry) => a.at - b.at
const newest = (a: Entry, b: Entry) => b.at - a.at

/**
 * The Inbox of `rows` as `view` has it, at `now`, the Later clock by
 * which each row stands where it does, and of what it `heard` of this
 * machine's Projects: those that wait for the Person go first in Your
 * turn, and with no Project and no Thread at all, inbox zero is the first
 * run. In sections, the Arcs are the folder's lines, as `arcs` has it,
 * and stand in no section; a Task the Person pinned is drawn in Pinned
 * alone, whatever it does, and is counted and called as it stands.
 */
export function inboxOf(
  rows: readonly Row[],
  view: InboxView,
  now: number,
  heard: ProjectsHeard = {},
  arcs: ArcsHeard = {}
): Inbox {
  const by: Record<Stand, Row[]> = {
    turn: [],
    open: [],
    working: [],
    waits_on: [],
    later: [],
    archived: [],
  }
  // In sections an Arc is a line of the Arcs' folder, and the sections
  // hold Tasks alone (#2742, row 91); one archived is put away as any
  // Task. The list of tabs has no folder: there it stands as a Task.
  const inFolder = (row: Row) =>
    view.sections === true &&
    row.listed.arc !== undefined &&
    row.stand !== "archived"
  const keyed = new Map(rows.map((row) => [itemKey(row), row]))
  const parentOf = (row: Row) => keyed.get(parentKey(row) ?? "")
  // The Arc that leads it: an archived Arc leads no more, as it is filed
  // as a Task.
  const ledBy = (row: Row) => {
    const parent = parentOf(row)
    return parent?.listed.arc && parent.stand !== "archived"
      ? parent
      : undefined
  }
  // In sections, one an Arc leads leaves the list where the Person asked
  // so (#2742, row 17), unless pinned: its Arc's Tasks show it. One
  // archived stays in the Archive, as the Arc's Tasks show none; one
  // another member's Arc leads stays in the list, as no line of the
  // Person's own shows that it asks (#5370).
  const arcOf = (row: Row) => {
    if (inFolder(row)) return row
    if (
      view.sections &&
      view.arcs?.tasks === false &&
      row.stand !== "archived" &&
      !isPinned(row)
    ) {
      const arc = ledBy(row)
      return arc && ownArc(arc.listed) ? arc : undefined
    }
  }
  // One hidden that asks the Person still asks: the bar counts it, its
  // Arc's line shows its mark (#4106), and the list says no inbox zero
  // over it.
  let away = 0
  const asking: Record<string, Row[]> = {}
  const viaArc: Jumps = {}
  for (const row of rows) {
    const arc = arcOf(row)
    if (!arc) {
      by[row.stand].push(row)
      continue
    }
    // The small inbox counts an Arc's hidden work. If it has no card
    // to show, point to the Arc without changing the Person's setting.
    const tab = jumpFor(row)
    if (tab)
      viaArc[tab] ??= {
        group: sectionKey("arcs"),
        key: pieceKey(undefined, itemKey(arc)),
      }
    if (row !== arc && (row.stand === "turn" || row.stand === "open")) {
      away++
      if (tab === "inbox") (asking[itemKey(arc)] ??= []).push(row)
    }
  }
  const entryOf = (row: Row): Entry => {
    const parent = parentOf(row)
    return {
      row,
      at: atOf(row),
      ...(parent
        ? {
            child: {
              parent: parent.listed.title,
              ...(ledBy(row) && {
                arc: { away: parent.listed.away === true },
              }),
            },
          }
        : {}),
    }
  }
  const entries = (stand: Stand, order: typeof oldest) =>
    by[stand].map(entryOf).sort(order)
  const calling = entries("turn", oldest)
  const open = entries("open", newest)
  // What waits on a fact goes after what works, on the same shelf and
  // the same tab (ADR 0168): its Agent's work goes on without its Person.
  const works = entries("working", oldest)
  const live = atWork(works)
  const working = [...works, ...entries("waits_on", oldest)]
  const turn = view.order === "newest" ? [...calling].reverse() : calling
  // In sections every place shows, whatever `[inbox]` says of the Inbox.
  const shown = view.open === false && !view.sections ? [] : open
  const asks = heard.calls ?? []
  const yours = turn.length + asks.length
  // Only the tabs say inbox zero: sections draw none (#4393).
  const zeroed = !view.sections && yours + shown.length + away === 0
  // Later and the Archive are put in order only where they are read: the
  // Archive has no bound (ADR 0088, decision 7), and the tabs count them
  // by how many each holds.
  const folded = view.folded ?? new Set<string>()
  // In sections, a place is read while its section is unfolded.
  const reads = (tab: "later" | "archive") =>
    view.sections ? !sectionFolded(tab, folded) : view.tab === tab
  const later = zeroed || reads("later") ? entries("later", oldest) : []
  const archived = reads("archive") ? entries("archived", newest) : []
  const zero = zeroed
    ? {
        ...zeroOf(live, later, view, now),
        ...(heard.none && rows.length === 0 ? { first: true as const } : {}),
      }
    : undefined
  const parts: Parts = {
    turn,
    open: shown,
    working: view.working === false ? [] : working,
  }
  const byProject = view.group === "project"
  // A child goes in its parent's group (decision 24).
  const rootOf = (row: Row) => {
    let root = row
    const seen = new Set([row])
    for (let up = parentOf(root); up && !seen.has(up); up = parentOf(up)) {
      seen.add(up)
      root = up
    }
    return root
  }
  // A section of the list with every place in it: none when it holds
  // nothing; else its head with the number it says, if one, and, unless
  // it is folded, what it holds.
  const section = (
    name: Section,
    label: string,
    count: number,
    held: () => Block[],
    said: number | null = count
  ): Block[] => {
    if (count === 0) return []
    const shut = sectionFolded(name, folded)
    const head = { kind: "section" as const, key: sectionKey(name), label }
    return [
      { ...head, ...(said === null ? {} : { count: said }), folded: shut },
      ...(shut ? [] : held()),
    ]
  }
  let links: ReturnType<typeof linksOf> | undefined
  const blocks = ((): Block[] => {
    // Every place in one list, each under its head, in their order (ADR
    // 0188): the Inbox's parts whole, the Panes' head for `sidebarOf` to
    // fill, then Later and the Archive, its last few unless `more`, which
    // shows as many as its tab does. The Archive's head says no number:
    // it has no bound.
    // What the Person pinned is drawn in Pinned alone, so each section
    // holds, and its head counts, the rest. Pinned's says no number but
    // folded, how many in it call: they show nowhere else.
    if (view.sections) {
      const some = view.more ? ARCHIVE_SHOWN : ARCHIVE_FIRST
      const pinned = rows.filter((row) => !inFolder(row) && isPinned(row))
      const rest = (held: readonly Entry[]) =>
        held.filter(({ row }) => !isPinned(row))
      const [turns, opens, busy] = [turn, open, working].map(rest)
      const [shelf, count] = shelfSays(busy)
      if (byProject) {
        const cut = new Map<string, string>()
        for (const { entry, children } of familiesOf(busy))
          for (const child of children.slice(CHILDREN))
            cut.set(itemKey(child.row), itemKey(entry.row))
        links = linksOf(
          [...turn, ...open, ...working],
          asks,
          view.projects?.origin !== false,
          rootOf,
          { pinned: sectionKey("pinned"), cut, viaArc }
        )
      }
      const calls = turn.length - turns.length
      const sleeps = by.later.filter((row) => !isPinned(row)).length
      return [
        ...folderOf(
          rows.filter(inFolder),
          folded,
          arcs,
          !rows.some((row) => ownArc(row.listed)),
          (arc) =>
            callsOf(
              arc ? (asking[itemKey(arc)] ?? []) : Object.values(asking).flat(),
              now
            )
        ),
        // No inbox zero: a place with nothing in it is not drawn, and the
        // first run is the first Arc's line alone, and its draft (#3892;
        // Roma, 2026-12-19, #4393).
        ...section(
          "pinned",
          PINNED,
          pinned.length,
          () => pinnedOf(pinned.map(entryOf)),
          (sectionFolded("pinned", folded) && calls) || null
        ),
        ...(byProject
          ? grouped(
              { turn: turns, open: opens, working: busy },
              folded,
              now,
              rootOf,
              asks,
              heard.catalog,
              links
            )
          : [
              ...section(
                "turn",
                STAND_WORDS.turn,
                turns.length + asks.length,
                () => partsOf({ turn: turns }, "", folded, asks)
              ),
              ...section("open", STAND_WORDS.open, opens.length, () => [
                cards("open", "open", opens),
              ]),
              ...section(
                "working",
                shelf,
                busy.length,
                () => workingOf("working", familiesOf(busy), folded),
                count ?? null
              ),
            ]),
        {
          kind: "section",
          key: sectionKey("panes"),
          label: PANES,
          folded: sectionFolded("panes", folded),
        },
        ...section("later", STAND_WORDS.later, sleeps, () =>
          laterOf(rest(later), now)
        ),
        ...section(
          "archive",
          STAND_WORDS.archived,
          by.archived.length,
          () => [
            cards("archive", "archived", archived.slice(0, some)),
            ...more(
              "archive",
              view.more || archived.length <= some ? 0 : archived.length
            ),
          ],
          null
        ),
      ]
    }
    switch (view.tab) {
      case "inbox":
        return [
          ...(zero ? [{ kind: "zero" as const, key: "zero", ...zero }] : []),
          ...(byProject
            ? grouped(parts, folded, now, rootOf, asks)
            : inbox(parts, view.more === true, folded, asks)),
        ]
      case "working":
        if (working.length === 0) return [empty("working")]
        return byProject
          ? grouped({ working }, folded, now, rootOf)
          : workingOf("working", familiesOf(working), folded)
      case "later":
        return later.length === 0 ? [empty("later")] : laterOf(later, now)
      case "archive":
        return archived.length === 0
          ? [empty("archive")]
          : archiveOf(archived, view.more === true, now)
    }
  })()
  return {
    tabs: {
      inbox: { count: yours + shown.length, calls: yours > 0 },
      working: { count: live, calls: false },
      later: { count: by.later.length, calls: false },
      archive: { count: by.archived.length, calls: false },
    },
    yours,
    blocks,
    ...(links && { jumps: links.jumps }),
    ...(zero ? { zero } : {}),
    // At work, each child under its parent, not by when it began.
    keys: [
      ...calling,
      ...open,
      ...familiesOf(working).flatMap(({ entry, children }) => [
        entry,
        ...children,
      ]),
    ].map(({ row }) => rowKey(row)),
  }
}

/**
 * The Arcs' folder: a line an Arc, the main one first, the others as the
 * lists have them. Each says its own card's count, and none while its
 * machine is out of reach. Folded, the first line stands for the folder,
 * with the sum the lists said, and under it only the Arc that is open.
 * "New Arc" is its last line, and while one is a draft it stands in the
 * folded folder too. A Person with no main Arc listed is offered none
 * here: their first Arc is their main one and hears every Project,
 * whatever it was asked to hear. With no Arc listed at all, the folder
 * is that first one's line, "Arc", which asks for it as "New Arc" does,
 * with nothing to fold (#3892). It counts no message: a count is a
 * card's, the sum the stores'. All that is of the Person's own Arcs:
 * other members' are no part of its head or its count, and stand after
 * them under one line of their own, folded at first, each member's
 * together, the main one first, with no count (#5370).
 */
function folderOf(
  all: readonly Row[],
  turned: ReadonlySet<string>,
  { sum, focus, draft }: ArcsHeard,
  none: boolean,
  callsAt: (arc?: Row) => ArcCalls | undefined
): Block[] {
  const arcs = all.filter((row) => ownArc(row.listed))
  const theirs = all
    .filter((row) => !ownArc(row.listed))
    .toSorted(
      ({ listed: { arc: a } }, { listed: { arc: b } }) =>
        (a?.of ?? "").localeCompare(b?.of ?? "") ||
        Number(b?.main ?? false) - Number(a?.main ?? false)
    )
  const inFocus = (row: Row) => rowKey(row) === focus
  const main = arcs.find((row) => row.listed.arc?.main)
  const [head, ...under] = main
    ? [main, ...arcs.filter((row) => row !== main)]
    : arcs
  // Its calls are its own; the folded head's, its whole branch's.
  const line = (row: Row, count?: number, calls?: ArcCalls) => ({
    kind: "arc" as const,
    key: itemKey(row),
    row,
    ...(count ? { count } : {}),
    ...(calls ? { calls } : {}),
  })
  const shut = sectionFolded("others", turned)
  const others: Block[] =
    theirs.length === 0
      ? []
      : [
          {
            kind: "arc-others",
            key: sectionKey("others"),
            count: theirs.length,
            folded: shut,
          },
          ...(shut ? theirs.filter(inFocus) : theirs).map((row) => line(row)),
        ]
  // With no Arc listed at all, archived or not, the first one's line
  // alone (#3892); with some only archived, none of the Person's.
  if (!head)
    return [
      ...(none
        ? [
            {
              kind: "new-arc" as const,
              key: NEW_ARC,
              first: true,
              ...(draft ? { draft } : {}),
            },
          ]
        : []),
      ...others,
    ]
  const own = (row: Row) =>
    line(
      row,
      row.listed.away ? undefined : row.listed.arc?.unread,
      callsAt(row)
    )
  const made: Block[] = main
    ? [{ kind: "new-arc", key: NEW_ARC, ...(draft ? { draft } : {}) }]
    : []
  // One Arc alone with nothing under it is no folder to fold.
  if (under.length + made.length + others.length === 0) return [own(head)]
  if (!sectionFolded("arcs", turned))
    return [
      { ...own(head), folds: false },
      ...under.map(own),
      ...made,
      ...others,
    ]
  return [
    {
      // One Arc alone says its own count, folded too.
      ...(under.length === 0 ? own(head) : line(head, sum?.unread, callsAt())),
      ...(under.length > 0 && sum?.partial && { partial: true as const }),
      folds: true,
    },
    ...[...under, ...theirs].filter(inFocus).map((row) => line(row)),
    ...(draft ? made : []),
  ]
}

/** What an Arc's line shows of the Tasks it leads that ask the Person
 * while the list hides them (#2742, row 17; #4106): the loudest look,
 * as a folded Project's header shows it, how many, and the one a click
 * on it opens, the loudest, the one that asked first of those. */
export type ArcCalls = { mark: MarkState; count: number; first: Row }

function callsOf(rows: readonly Row[], now: number): ArcCalls | undefined {
  const looks = rows.map((row) => ({ row, look: lookOf(row.listed, now).look }))
  const mark = loudest(looks.map(({ look }) => look))
  // The first that asked of the loudest; where none has its look, as
  // one put off here still, the first of all.
  const oldest = looks.toSorted((a, b) => atOf(a.row) - atOf(b.row))
  const first = oldest.find(({ look }) => look === mark) ?? oldest[0]
  return first && { mark, count: rows.length, first: first.row }
}

/** Whether the Person pinned the Task of `row`. One archived is put away,
 * whatever its host said of its pin. */
const isPinned = ({ listed, stand }: Row): boolean =>
  listed.pinned !== undefined && stand !== "archived"

/** Pinned's cards, the first pinned first, each with the look of the
 * place its Task stands in: one part, so the gaps between them are a
 * part's. */
function pinnedOf(pinned: readonly Entry[]): Block[] {
  const since = ({ row }: Entry) => row.listed.pinned ?? 0
  return pinned
    .toSorted((a, b) => since(a) - since(b))
    .map((entry) => cards("pinned", entry.row.stand, [entry]))
}

/** Inbox zero's words: how many work, the first wake by its time, and,
 * when this week has not been told yet, how many sleep until Someday. */
function zeroOf(
  working: number,
  later: readonly Entry[],
  view: InboxView,
  now: number
): Zero {
  const next = later.find(timed)?.at
  const sleeping = later.filter(someday).length
  // The week starts on Monday, at midnight.
  const monday = dayAt(now, -((new Date(now).getDay() + 6) % 7), 0, 0)
  const told = view.someday !== undefined && view.someday >= monday
  return {
    working,
    ...(next === undefined ? {} : { next }),
    ...(sleeping > 0 && !told ? { someday: sleeping } : {}),
  }
}

/** The Inbox with no groups: Your turn under its heading, the Projects
 * that `asks` first, Open under a divider, and the Working shelf, its
 * first few families unless `whole`, each parent's children past three
 * folded unless `unfolded` has it. */
function inbox(
  parts: Parts,
  whole: boolean,
  unfolded: ReadonlySet<string>,
  asks: readonly ProjectCall[]
): Block[] {
  const { turn = [], working = [] } = parts
  const families = familiesOf(working)
  const shelf = whole ? families : families.slice(0, SHELF)
  const shown = shelf.reduce((n, { children }) => n + 1 + children.length, 0)
  const yours = turn.length + asks.length
  // The shelf counts what works; what waits on a fact follows it, and
  // heads the shelf by its own word where nothing works (ADR 0168).
  return [
    ...(yours > 0 ? [head("turn", STAND_WORDS.turn, yours)] : []),
    ...partsOf({ turn, open: parts.open }, "", unfolded, asks),
    ...(working.length > 0
      ? [
          head("working", ...shelfSays(working)),
          ...workingOf("working", shelf, unfolded),
        ]
      : []),
    ...more("working", working.length - shown),
  ]
}

/** What Working's head says of `working`: how many work; where nothing
 * does, what its Threads wait on, and how many (ADR 0168). */
function shelfSays(working: readonly Entry[]): [label: string, count?: number] {
  const works = atWork(working)
  if (works) return [STAND_WORDS.working, works]
  // Offline workers keep their cards but supply no live count.
  if (working.some(({ row }) => row.stand === "working"))
    return [STAND_WORDS.working]
  return [STAND_WORDS.waits_on, working.length]
}

/** Exclude both offline workers and Tasks waiting on a fact (ADR 0168). */
function atWork(entries: readonly Entry[]): number {
  return entries.filter(({ row }) => liveWork(row)).length
}

/** The key of `row`'s parent's card, when another Agent started it. */
function parentKey({ host, listed }: Row): string | undefined {
  return listed.parent === undefined ? undefined : keyOf(host, listed.parent)
}

/**
 * `working`, by when each began, in families (decision 24): each Thread
 * whose parent does not work here, its children under it, and theirs
 * under each of them, with ↳. A child whose parent works elsewhere, or
 * not at all, stands by itself.
 */
function familiesOf(working: readonly Entry[]): Family[] {
  const keys = new Set(working.map(({ row }) => itemKey(row)))
  const under = new Map<string, Entry[]>()
  const top: Entry[] = []
  for (const entry of working) {
    const parent = parentKey(entry.row)
    if (parent !== undefined && keys.has(parent))
      under.set(parent, [...(under.get(parent) ?? []), entry])
    else top.push(entry)
  }
  const seen = new Set<string>()
  const below = (key: string): Entry[] =>
    (under.get(key) ?? []).flatMap((entry) => {
      const child = itemKey(entry.row)
      if (seen.has(child)) return []
      seen.add(child)
      const parent = entry.child?.parent ?? ""
      return [
        { ...entry, child: { ...entry.child, parent, under: true } },
        ...below(child),
      ]
    })
  const families = (entries: readonly Entry[]) =>
    entries.flatMap((entry): Family[] => {
      const key = itemKey(entry.row)
      if (seen.has(key)) return []
      seen.add(key)
      return [{ entry, children: below(key) }]
    })
  const placed = families(top)
  // Threads that name each other parents in a ring have no top: the first
  // to begin heads them.
  return [...placed, ...families(working)]
}

/** Working's cards in `families`, its blocks keyed after `key`: each
 * parent's first three children under it, then "+ N more at work" unless
 * `unfolded` has the parent. */
function workingOf(
  key: string,
  families: readonly Family[],
  unfolded: ReadonlySet<string>
): Block[] {
  const blocks: Block[] = []
  let part = key
  let rows: Entry[] = []
  for (const { entry, children } of families) {
    const parent = itemKey(entry.row)
    const cut =
      children.length > CHILDREN && !unfolded.has(parent)
        ? children.length - CHILDREN
        : 0
    rows.push(entry, ...children.slice(0, children.length - cut))
    if (cut === 0) continue
    blocks.push(cards(part, "working", rows), {
      kind: "more",
      key: `${parent}:children`,
      of: "children",
      parent,
      count: cut,
    })
    part = `${key}:${parent}`
    rows = []
  }
  return rows.length > 0 ? [...blocks, cards(part, "working", rows)] : blocks
}

/** Each Project's group with something to show: its header, then,
 * unless it is folded, the Projects of it that `asks`, and its rows by
 * place, Open under a divider. Projects go by name, with no Project's
 * last. A child goes in its parent's group, the group of the first of its
 * parents that `rootOf` finds. A header's mark is the loudest look of
 * what calls in it, as its cards draw them at `now`. */
function grouped(
  parts: Parts,
  folded: ReadonlySet<string>,
  now: number,
  rootOf: (row: Row) => Row,
  asks: readonly ProjectCall[] = [],
  catalog?: Catalog,
  links?: ReturnType<typeof linksOf>
): Block[] {
  return groupsOf(parts, rootOf, asks, catalog, links).flatMap(
    ([key, group]): Block[] => {
      const { turn = [], working = [] } = group.parts
      const shut = folded.has(key)
      const looks = [
        ...group.asks.map(({ asks }) => PROJECT_LOOK[asks]),
        ...turn.map(({ row }) => lookOf(row.listed, now).look),
      ]
      return [
        {
          kind: "group",
          key,
          ...placeOf(group.first),
          folded: shut,
          mark: loudest(looks),
          ...(links && { summary: summaryOf(group, looks, links, shut) }),
          waiting: looks.length,
          working: atWork(working),
        },
        ...(shut
          ? []
          : partsOf(
              group.parts,
              `${key}:`,
              folded,
              group.asks,
              links === undefined
            )),
      ]
    }
  )
}

/** The rows of each place in `parts`, the Projects that `asks` first in
 * Your turn, Open under a divider when Your turn is above it, each block
 * keyed after `prefix`; at work, each child under its parent, past three
 * unless `unfolded` has it. */
function partsOf(
  parts: Parts,
  prefix: string,
  unfolded: ReadonlySet<string>,
  asks: readonly ProjectCall[] = [],
  divider = true
): Block[] {
  const { turn = [], open = [], working = [] } = parts
  const yours = turn.length + asks.length > 0
  return [
    ...asks.map((call): Block => ({
      kind: "project",
      key: projectCard(call),
      ...call,
    })),
    ...(turn.length > 0 ? [cards(`${prefix}turn`, "turn", turn)] : []),
    ...(divider && yours && open.length > 0
      ? [{ kind: "divider" as const, key: `${prefix}divider` }]
      : []),
    ...(open.length > 0 ? [cards(`${prefix}open`, "open", open)] : []),
    ...workingOf(`${prefix}working`, familiesOf(working), unfolded),
  ]
}

/** Later by when each wakes, under Today, Tomorrow, Later, Someday and
 * When done, by the local day. */
function laterOf(later: readonly Entry[], now: number): Block[] {
  const [tomorrow, after] = [dayAt(now, 1, 0, 0), dayAt(now, 2, 0, 0)]
  const buckets: Partial<Record<Bucket, Entry[]>> = {}
  for (const entry of later)
    (buckets[bucketOf(entry, tomorrow, after)] ??= []).push(entry)
  return LATER.flatMap(([key, label]): Block[] => {
    const held = buckets[key]
    return held
      ? [head(`later:${key}`, label), cards(`later:${key}`, "later", held)]
      : []
  })
}

/** The Archive, the last archived first, under Today and Earlier; its
 * first few unless `whole`. */
function archiveOf(
  archived: readonly Entry[],
  whole: boolean,
  now: number
): Block[] {
  const shown = whole ? archived : archived.slice(0, ARCHIVE_SHOWN)
  const today = dayAt(now, 0, 0, 0)
  const parts: Array<[string, string, Entry[]]> = [
    ["today", "Today", shown.filter((entry) => entry.at >= today)],
    ["earlier", "Earlier", shown.filter((entry) => entry.at < today)],
  ]
  return [
    ...parts.flatMap(([key, label, held]): Block[] =>
      held.length === 0
        ? []
        : [
            head(`archive:${key}`, label),
            cards(`archive:${key}`, "archived", held),
          ]
    ),
    ...more("archived", archived.length - shown.length),
  ]
}

function head(key: string, label: string, count?: number): Block {
  return {
    kind: "head",
    key: `${key}:head`,
    label,
    ...(count === undefined ? {} : { count }),
  }
}

/** What a cut list of `of` leaves out, when it leaves out any. */
function more(of: More, count: number): Block[] {
  return count > 0 ? [{ kind: "more", key: `${of}:more`, of, count }] : []
}

function cards(key: string, stand: Stand, rows: Entry[]): Block {
  return { kind: "rows", key, stand, rows }
}

function empty(tab: EmptyAt): Block {
  return { kind: "empty", key: `${tab}:empty`, tab }
}
