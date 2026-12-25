/**
 * What the sidebar draws, from what it is given (the window's rule 2; ADR
 * 0098): one pure function, `sidebarOf`, with one input and one output,
 * both plain data. Where each Thread stands, in what order, what each tab
 * and the bar count, and the one order `Alt+U` walks are decided here
 * alone: the sidebar list, the small inbox, the bar's counts and Alt+U
 * read its answer and work none of it out again. The engine will give
 * the same answer for every client (SE7, "told anywhere"); then it
 * replaces this function, and the two types below are what it fills.
 *
 * Inside, the steps go in a row: the rows (`rows.ts`, each where
 * `status.ts` says it stands), the Inbox's blocks (`inbox.ts`), and the
 * list as flat items (`flat.ts`). What the window keeps of its own is the
 * one rule under the pointer (`still.ts`). Pure, so plain tests cover it.
 */
import type { ProjectSummary } from "@banda/contract"
import type { Count } from "@banda/contract/sidebar"
import { loudest, type MarkState, works } from "@banda/ui/lib/mark-state"
import type { Lists } from "@banda/ui/pane"
import { isAway, lookOf, takes } from "@banda/ui/status"
import { type Item, itemsOf, panesSection } from "./flat"
import type { ArcsHeard } from "./arcs"
import {
  inboxOf,
  PROJECT_LOOK,
  projectCallsOf,
  type Tab,
  type TabCount,
  type Zero,
} from "./inbox"
import { sectionFolded, sectionKey } from "./sections"
import { type Open, panesOf, withPanes } from "./panes"
import { type Elsewhere, type Row, rowsOf } from "./rows"
import type { Jumps } from "./groups"
import type { Settings } from "./settings"

/** The key of the Panes' head, where the list is in sections. */
const PANES_HEAD = sectionKey("panes")

const NONE: ReadonlySet<string> = new Set()

/** What the sidebar is given. */
export type SidebarInput = {
  /** What every App lists, by Project, this machine's and the others'. */
  lists: Lists
  /** The Later clock, by which each Thread stands where it does (ADR
   * 0074). */
  now: number
  /** This machine's Projects. */
  projects: readonly ProjectSummary[]
  /** The other machines of `hosts.toml` whose rows the Window shows, in
   * its order, with their Projects (ADR 0081, decision 4). */
  elsewhere: readonly Elsewhere[]
  /** `sidebar.toml` as `banda look` resolves it: how the list is grouped,
   * and what the Inbox shows in what order. */
  settings: Pick<Settings, "group" | "inbox"> &
    Partial<Pick<Settings, "arcs" | "projects">>
  /** The open Panes of this device's arrangement, in the order of the
   * workspaces and of each Strip; none where they are not listed, as in
   * the bar's small inbox. */
  open?: readonly Open[]
  /** The Task in focus, by its `project:thing` key: its Group's Panes
   * are rows under its card. */
  focus?: string
  /** The Arcs' unread messages together, as the stores added the lists'
   * sums (ADR 0187, decision 8): the folded folder's count. */
  arcs?: ArcsHeard["sum"]
  /** How the Person has the list in view. */
  view: {
    tab: Tab
    /** The rest of a cut list shows: the shelf's "+ N more", the
     * Archive's "Show older". */
    more?: boolean
    /** What the Person turned from how it first shows, by its key: the
     * groups folded, and the parents whose children at work they
     * unfolded past three. */
    folded?: ReadonlySet<string>
    /** Every place in one list, each a section under a head that folds
     * (ADR 0188): Pinned, Your turn, Open, Working, the open Panes, then Later
     * and the Archive, folded as they first show. `tab` is the Inbox. */
    sections?: boolean
    /** When inbox zero last told how many sleep until Someday, as this
     * device keeps it; it tells once a week (decision 12). */
    someday?: number
  }
}

/** One of the bar's counts (ADR 0035): how many it takes, and the loudest
 * look of them, as the bar's Mark takes it. */
export type BarCount = { count: number; mark: MarkState }

/** What the sidebar draws. */
export type Drawn = {
  /** Each tab's count, and whether it is the Person's turn there. */
  tabs: Record<Tab, TabCount>
  /** How many call the Person: the Threads and the Projects of Your
   * turn, whatever tab is in view. Its head says it, but in sections,
   * where it counts those not in Pinned (`model/inbox.ts`). */
  yours: number
  /** The tab in view as the list draws it, top down: inbox zero or a
   * tab's empty words, the parts' heads, the groups' headers, the cards,
   * the dividers and what a cut list leaves out. */
  items: Item[]
  /** Where the bar goes when Projects replace the Inbox sections. */
  jumps?: Jumps
  /** Set while nothing in the Inbox is the Person's, on every tab. */
  zero?: Zero
  /** The `project:thing` key of each Thread Alt+U walks, in the one order
   * of what calls: Your turn oldest first, whatever `[inbox] order` says,
   * then Open, then Working by when it began, each child under its
   * parent; across groups, folds, tabs and machines. */
  keys: string[]
  /** Each of the bar's counts, over every Thread not put away and the
   * Projects of Your turn; `[bar] counts` says which the bar shows. */
  counts: Record<Count, BarCount>
  /** Nothing waits for the Person and nothing works: the calm square. */
  calm: boolean
  /** Every row the list was made of, each where it stands. */
  rows: Row[]
}

/**
 * What the sidebar draws of `input`: this machine's rows, then each other
 * machine's, each where it stands at `now`; this machine's Projects that
 * wait for the Person first in Your turn; with no Project of its own and
 * no Thread at all, inbox zero is the first run.
 */
export function sidebarOf({
  lists,
  now,
  projects,
  elsewhere,
  settings,
  open = [],
  focus,
  arcs,
  view,
}: SidebarInput): Drawn {
  const rows = [
    ...rowsOf(lists, projects, now),
    ...elsewhere.flatMap((host) => rowsOf(lists, host.projects, now, host)),
  ]
  const calls = projectCallsOf(projects)
  // A new Arc's draft stands in the Arcs' folder, where it is drawn: one,
  // the first, and not among the open Panes.
  const draft = open.find((one) => one.draft === "arc")?.id
  const { blocks, ...inbox } = inboxOf(
    rows,
    {
      ...view,
      group: settings.group,
      projects: settings.projects,
      arcs: settings.arcs,
      ...settings.inbox,
    },
    now,
    {
      calls,
      catalog: { projects, elsewhere },
      none: projects.every((project) => project.scratch),
    },
    { sum: arcs, focus, draft }
  )
  // What is put away, Later or archived, the bar counts not, nor looks at.
  // A Project's card in Your turn it counts as a Task's there (#3287).
  const present = [
    ...calls.map(({ asks }) => ({
      stand: "turn" as const,
      mark: PROJECT_LOOK[asks],
      look: PROJECT_LOOK[asks],
      quiet: false,
    })),
    ...rows.flatMap(({ stand, listed }) =>
      isAway(stand) || (stand === "working" && listed.away)
        ? []
        : [
            {
              stand,
              mark: listed.mark,
              look: lookOf(listed, now).look,
              quiet: listed.stands?.quiet,
            },
          ]
    ),
  ]
  // In the Inbox, each open Pane that is no Task's: with its Group's Task
  // where the tab draws its card, else in "Panes", which closes the list
  // (ADR 0143, decision 3).
  // In sections, "Panes" stands where the Inbox left its head, before
  // Later and the Archive, whose cards have their Groups' Panes too.
  const inFolder = blocks.some((one) => one.kind === "new-arc" && one.draft)
  const listed = (items: Item[]): Item[] => {
    const panes = view.tab === "inbox" && open.length > 0
    const placed = panes
      ? withPanes(
          items,
          panesOf(
            inFolder ? open.filter((one) => one.id !== draft) : open,
            lists,
            projects
          ),
          focus,
          view.sections ? (view.folded ?? NONE) : undefined
        )
      : { items, loose: [] }
    if (!view.sections)
      return panes ? [...placed.items, ...panesSection(placed.loose)] : items
    const at = placed.items.findIndex((item) => item.key === PANES_HEAD)
    return [
      ...placed.items.slice(0, at),
      ...panesSection(placed.loose, sectionFolded("panes", view.folded)),
      ...placed.items.slice(at + 1),
    ]
  }
  // One that calls its reader for nothing the bar counts not, as their
  // engine's counts do: they wrote before the one it calls (#4574).
  const countOf = (count: Count): BarCount => {
    const taken = present.filter(
      ({ stand, mark, quiet }) => !quiet && takes(count, stand, mark)
    )
    return {
      count: taken.length,
      mark: loudest(taken.map(({ look }) => look)),
    }
  }
  return {
    ...inbox,
    items: listed(itemsOf(blocks)),
    counts: {
      asking: countOf("asking"),
      done: countOf("done"),
      waiting: countOf("waiting"),
      working: countOf("working"),
    },
    calm:
      !present.some(({ stand }) => stand === "turn") &&
      !works(loudest(present.map(({ look }) => look))),
    rows,
  }
}
