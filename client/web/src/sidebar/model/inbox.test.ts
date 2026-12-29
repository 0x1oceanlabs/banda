import type { PersonId, ProjectId, ProjectSummary } from "@banda/contract"
import type { MarkState } from "@banda/ui/lib/mark-state"
import { HOUR, MINUTE } from "@banda/ui/lib/words"
import type { Listed, Lists } from "@banda/ui/pane"
import type { Stand } from "@banda/ui/status"
import { expect, test } from "vitest"
import type { ArcCalls, ArcLine } from "./arcs"
import { type Drawn, sidebarOf } from "./drawn"
import type { Piece } from "./flat"
import type { Open } from "./panes"
import {
  ARCHIVE_FIRST,
  ARCHIVE_SHOWN,
  CHILDREN,
  type InboxView,
  PROJECT_LOOK,
  projectCallsOf,
  projectsMark,
  SHELF,
} from "./inbox"

const project = (
  id: string,
  name: string,
  scratch = false
): ProjectSummary => ({
  id,
  name,
  folder: `/${id}`,
  pinned: false,
  archived: false,
  sees_others: false,
  sign: { kind: "letters", text: name[0], picked: false },
  trusted: true,
  scratch,
  missing: false,
})
const banda = project("p1", "banda")
const work = project("p2", "Work")
const loose = project("p3", "Scratch", true)
// Another machine's Project, of the same name as this one's.
const onMac = project("p9", "banda")

/** Tuesday, 10 November 2026, 15:00 by the local clock. */
const NOW = new Date(2026, 10, 10, 15, 0).getTime()
const ago = (ms: number) => NOW - ms
/** `days` after today, at `hour:minute`, by the local clock. */
const on = (days: number, hour: number, minute = 0) =>
  new Date(2026, 10, 10 + days, hour, minute).getTime()

const listed = (
  id: string,
  mark: MarkState,
  changed: number,
  more: Partial<Listed> = {}
): Listed => ({
  id,
  title: id,
  mark,
  changed,
  pane: { kind: "agents.task", args: { thread: id } },
  ...more,
})

/** One Thread in every place, on two machines, as their Apps list them. */
const LISTS: Lists = {
  p1: [
    listed("asks", "asking", ago(14 * MINUTE)),
    listed("done", "done", ago(40 * MINUTE)),
    // Its time came 10 minutes ago, long after it last changed.
    listed("woke", "rest", ago(5 * HOUR), {
      later: { at: ago(5 * HOUR), until: ago(10 * MINUTE) },
    }),
    listed("seen", "rest", ago(2 * HOUR)),
    listed("build", "working", ago(MINUTE), { began: ago(30 * MINUTE) }),
    listed("nap", "rest", ago(HOUR), {
      later: { at: ago(HOUR), until: on(0, 18, 30) },
    }),
    listed("dream", "rest", ago(3 * HOUR), {
      later: { at: ago(3 * HOUR), someday: true },
    }),
    listed("old", "rest", on(-2, 9), { archived: true }),
  ],
  p2: [
    listed("invoices", "failed", ago(4 * MINUTE)),
    listed("font", "rest", ago(20 * MINUTE)),
    listed("tests", "working", ago(MINUTE), { began: ago(5 * MINUTE) }),
    listed("trip", "rest", ago(2 * HOUR), {
      later: { at: ago(2 * HOUR), until: on(1, 9) },
    }),
    // Put off until its turn ends, while it still works.
    listed("report", "working", ago(MINUTE), {
      began: ago(HOUR),
      later: { at: ago(HOUR) },
    }),
    listed("letter", "rest", ago(HOUR), {
      later: { at: ago(HOUR), until: on(3, 9) },
    }),
    listed("today", "rest", ago(HOUR), { archived: true }),
  ],
  p3: [listed("jot", "done", ago(HOUR))],
  p9: [
    listed("ship", "asking", ago(30 * MINUTE)),
    listed("lint", "working", ago(MINUTE), { began: ago(HOUR) }),
  ],
}

/** This machine's Projects, and the Mac with its own. */
const HERE = [banda, work, loose]
const MAC = { name: "mac", projects: [onMac] }

/** What the sidebar draws of `lists` as `view` has it, with this
 * machine's Projects `projects`. */
const of = (
  lists: Lists,
  {
    group = "none",
    order = "oldest",
    open = true,
    working = true,
    ...view
  }: InboxView,
  projects: readonly ProjectSummary[] = HERE
): Drawn =>
  sidebarOf({
    lists,
    now: NOW,
    projects,
    elsewhere: [MAC],
    settings: { group, inbox: { order, open, working } },
    view,
  })

/** The pieces the list draws, top down: all but the cards. */
const pieces = ({ items }: Pick<Drawn, "items">) =>
  items.flatMap((item) => (item.kind === "piece" ? [item.piece] : []))

/** The list, a line each, as a Person would read it: a part's cards on
 * one line. */
function shape({ items }: Pick<Drawn, "items">): string[] {
  const lines: string[] = []
  let part: string | undefined
  for (const item of items) {
    if (item.kind === "piece") {
      lines.push(line(item.piece))
      part = undefined
      continue
    }
    const { row, child } = item.entry
    const id = `${child?.under ? "↳" : ""}${row.listed.id}`
    if (item.block === part) lines.push(`${lines.pop()} ${id}`)
    else lines.push(`${item.stand}: ${id}`)
    part = item.block
  }
  return lines
}
/** What an Arc's line says: its look, with ! where it calls, nothing for
 * one at rest; and a folded line, of those under it that call. */
const says = ({ look: { look }, calls }: ArcLine) =>
  look === "idle" && !calls ? "" : ` ${look}${calls ? "!" : ""}`
const callsSay = (calls: ArcCalls | undefined) =>
  calls
    ? ` ${calls.map((one) => one.row.listed.id + says(one)).join(", ")}`
    : ""
function line(block: Piece): string {
  switch (block.kind) {
    case "head":
      return `# ${block.label}${block.count === undefined ? "" : ` · ${block.count}`}`
    case "section":
      return `## ${block.label}${block.count === undefined ? "" : ` · ${block.count}`}${callsSay(block.arcs?.calls)}${block.folded ? ", folded" : ""}`
    case "group":
      return `[${block.key}] ${block.waiting} wait, ${block.working} work${block.folded ? ", folded" : ""}`
    case "divider":
      return "---"
    case "arc":
      return `arc: ${block.row.listed.id}${says(block)}`
    case "arc-others":
      return `others: ${block.count}${callsSay(block.calls)}${block.folded ? " ▸" : " ▾"}`
    case "new-arc":
      return `new arc: ${block.draft}`
    case "pane":
      return `pane: ${block.pane.id}`
    case "more":
      return `+ ${block.count} ${block.of}`
    case "zero": {
      const next = block.next === undefined ? "" : `, next ${block.next}`
      const someday =
        block.someday === undefined ? "" : `, ${block.someday} someday`
      const first = block.first ? ", first run" : ""
      return `zero: ${block.working} at work${next}${someday}${first}`
    }
    case "empty":
      return `empty: ${block.tab}`
    case "project":
      return `project ${block.asks}: ${block.project.name}`
  }
}

/** Each card, top down: of the place `stand`, or of every place. */
const cards = ({ items }: Pick<Drawn, "items">, stand?: Stand) =>
  items.flatMap((item) =>
    item.kind === "card" && (stand === undefined || item.stand === stand)
      ? [item.entry]
      : []
  )

/** Each card's Thread and the moment its time counts from, top down: of
 * the place `stand`, or of every place. */
const times = (drawn: Pick<Drawn, "items">, stand?: Stand) =>
  cards(drawn, stand).map(({ row, at }): [string, number] => [
    row.listed.id,
    at,
  ])

const INBOX = [
  "# Your turn · 6",
  "turn: jot done ship asks woke invoices",
  "---",
  "open: font seen",
  "# Working · 3",
  "working: lint build tests",
]
const BY_PROJECT = [
  "[project:p1] 3 wait, 1 work",
  "turn: done asks woke",
  "---",
  "open: seen",
  "working: build",
  "[project:mac/p9] 1 wait, 1 work",
  "turn: ship",
  "working: lint",
  "[project:p2] 1 wait, 1 work",
  "turn: invoices",
  "---",
  "open: font",
  "working: tests",
  "[project:none] 1 wait, 0 work",
  "turn: jot",
]
const LATER = [
  "# Today",
  "later: nap",
  "# Tomorrow",
  "later: trip",
  "# Later",
  "later: letter",
  "# Someday",
  "later: dream",
  "# When done",
  "later: report",
]
const ARCHIVE = ["# Today", "archived: today", "# Earlier", "archived: old"]

test.each<[string, InboxView, string[]]>([
  [
    "the Inbox: Your turn oldest first, Open newest under a divider, then the shelf",
    { tab: "inbox" },
    INBOX,
  ],
  [
    "the Inbox, newest first",
    { tab: "inbox", order: "newest" },
    [
      "# Your turn · 6",
      "turn: invoices woke asks ship done jot",
      ...INBOX.slice(2),
    ],
  ],
  [
    "the Inbox by Project: by name, no Project's last, each with its places",
    { tab: "inbox", group: "project" },
    BY_PROJECT,
  ],
  [
    "the Inbox by Project, newest first",
    { tab: "inbox", group: "project", order: "newest" },
    BY_PROJECT.map((at) =>
      at === "turn: done asks woke" ? "turn: woke asks done" : at
    ),
  ],
  [
    "the Inbox without Open and the shelf",
    { tab: "inbox", open: false, working: false },
    ["# Your turn · 6", "turn: jot done ship asks woke invoices"],
  ],
  [
    "Working: every Task at work, by when it began",
    { tab: "working", order: "newest" },
    ["working: lint build tests"],
  ],
  [
    "Working by Project",
    { tab: "working", group: "project" },
    [
      "[project:p1] 0 wait, 1 work",
      "working: build",
      "[project:mac/p9] 0 wait, 1 work",
      "working: lint",
      "[project:p2] 0 wait, 1 work",
      "working: tests",
    ],
  ],
  [
    "Later by the local day, Someday and When done last",
    { tab: "later" },
    LATER,
  ],
  ["Later is not grouped", { tab: "later", group: "project" }, LATER],
  [
    "Archive: the last archived first, under Today and Earlier",
    { tab: "archive" },
    ARCHIVE,
  ],
  ["Archive is not grouped", { tab: "archive", group: "project" }, ARCHIVE],
])("%s", (_, view, blocks) => {
  expect(shape(of(LISTS, view))).toEqual(blocks)
})

test("each tab counts its own: the Inbox Your turn and Open, and calls while Your turn has cards", () => {
  const { tabs } = of(LISTS, { tab: "later" })
  expect(tabs).toEqual({
    inbox: { count: 8, calls: true },
    working: { count: 3, calls: false },
    later: { count: 5, calls: false },
    archive: { count: 2, calls: false },
  })
  // Open left out of the Inbox is not counted there.
  expect(of(LISTS, { tab: "inbox", open: false }).tabs.inbox).toEqual({
    count: 6,
    calls: true,
  })
  const settled = { p1: [listed("seen", "rest", ago(HOUR))] }
  expect(of(settled, { tab: "inbox" }).tabs.inbox).toEqual({
    count: 1,
    calls: false,
  })
})

test("Alt+U and the counts walk Your turn oldest first, whatever the order, the groups or the folds", () => {
  const view: InboxView = {
    tab: "inbox",
    order: "newest",
    group: "project",
    folded: new Set(["project:p1"]),
  }
  expect(of(LISTS, view).keys).toEqual([
    "p3:jot",
    "p1:done",
    "p9:ship",
    "p1:asks",
    "p1:woke",
    "p2:invoices",
    "p2:font",
    "p1:seen",
    "p9:lint",
    "p1:build",
    "p2:tests",
  ])
})

test("a folded group keeps its rollup and hides its rows", () => {
  const view: InboxView = {
    tab: "inbox",
    group: "project",
    folded: new Set(["project:p1"]),
  }
  const drawn = of(LISTS, view)
  expect(shape(drawn).slice(0, 2)).toEqual([
    "[project:p1] 3 wait, 1 work, folded",
    "[project:mac/p9] 1 wait, 1 work",
  ])
  const blocks = pieces(drawn)
  expect(blocks[0]).toMatchObject({ project: banda, mark: "asking" })
  // Another machine's group names it; no Project's names no Project.
  expect(blocks.find((block) => block.key === "project:mac/p9")).toMatchObject({
    project: onMac,
    host: "mac",
  })
  const none = blocks.find((block) => block.key === "project:none")
  expect(none).not.toHaveProperty("project")
})

test("a group's rollup says how many wait and how many work, and the loudest of what calls, folded or not: never a Thread at work's", () => {
  const rollup = (lists: Lists, folded: boolean) => {
    const view: InboxView = {
      tab: "inbox",
      group: "project",
      folded: new Set(folded ? ["project:p1"] : []),
    }
    const [group] = pieces(of(lists, view))
    return group?.kind === "group"
      ? [group.mark, group.waiting, group.working, group.folded]
      : undefined
  }
  // Failed is louder than a question, and both than Done.
  const calls = {
    p1: [
      listed("asks", "asking", ago(14 * MINUTE)),
      listed("done", "done", ago(40 * MINUTE)),
      listed("broke", "failed", ago(MINUTE)),
      listed("build", "working", ago(MINUTE), { began: ago(30 * MINUTE) }),
    ],
  }
  expect(rollup(calls, true)).toEqual(["failed", 3, 1, true])
  expect(rollup(calls, false)).toEqual(["failed", 3, 1, false])
  // One that woke rings as its card does.
  const woke = {
    p1: [
      listed("done", "done", ago(40 * MINUTE)),
      listed("woke", "rest", ago(5 * HOUR), {
        later: { at: ago(5 * HOUR), until: ago(10 * MINUTE) },
      }),
    ],
  }
  expect(rollup(woke, true)).toEqual(["woke", 2, 0, true])
  // What only works and is open calls no one: its mark rests.
  const quiet = {
    p1: [
      listed("seen", "rest", ago(2 * HOUR)),
      listed("build", "working", ago(MINUTE), { began: ago(30 * MINUTE) }),
    ],
  }
  expect(rollup(quiet, true)).toEqual(["rest", 0, 1, true])
})

test("the shelf shows its first six, then how many more; asked, all of them", () => {
  const busy = {
    p1: Array.from({ length: SHELF + 2 }, (_, i) =>
      listed(`w${i}`, "working", ago(MINUTE), { began: ago((10 - i) * MINUTE) })
    ),
  }
  expect(shape(of(busy, { tab: "inbox" }))).toEqual([
    "zero: 8 at work",
    "# Working · 8",
    "working: w0 w1 w2 w3 w4 w5",
    "+ 2 working",
  ])
  expect(shape(of(busy, { tab: "inbox", more: true }))).toEqual([
    "zero: 8 at work",
    "# Working · 8",
    "working: w0 w1 w2 w3 w4 w5 w6 w7",
  ])
  // The Working tab shows every one.
  expect(shape(of(busy, { tab: "working" }))).toEqual([
    "working: w0 w1 w2 w3 w4 w5 w6 w7",
  ])
})

// ADR 0168: its Agent waits on a fact, and nothing calls its Person.
test("what waits on a fact is on Working's shelf, after what works, and in no count", () => {
  const waits = (id: string, since: number) =>
    listed(id, "rest", ago(MINUTE), {
      waitsOn: [{ label: "#7", since }],
      // Its engine says it stands there (ADR 0169).
      stands: { stand: "waits_on" },
    })
  const lists = {
    p1: [
      waits("later-wait", ago(5 * MINUTE)),
      listed("build", "working", ago(MINUTE), { began: ago(2 * MINUTE) }),
      waits("first-wait", ago(HOUR)),
    ],
  }
  const drawn = of(lists, { tab: "inbox" })
  expect(shape(drawn)).toEqual([
    "zero: 1 at work",
    "# Working · 1",
    "working: build first-wait later-wait",
  ])
  expect(drawn.tabs.inbox).toEqual({ count: 0, calls: false })
  expect(drawn.tabs.working).toEqual({ count: 1, calls: false })
  expect(shape(of(lists, { tab: "working" }))).toEqual([
    "working: build first-wait later-wait",
  ])
  // With nothing at work, the shelf says what it holds.
  const only = { p1: [waits("first-wait", ago(HOUR))] }
  expect(shape(of(only, { tab: "inbox" }))).toEqual([
    "zero: 0 at work",
    "# Waits on · 1",
    "working: first-wait",
  ])
})

test("the Archive draws the last 200, then Show older; asked, all of them", () => {
  const many = {
    p1: Array.from({ length: ARCHIVE_SHOWN + 1 }, (_, i) =>
      listed(`a${i}`, "rest", on(-1, 12) - i * MINUTE, { archived: true })
    ),
  }
  const cut = of(many, { tab: "archive" })
  expect(pieces(cut).at(-1)).toEqual({
    kind: "more",
    key: "archived:more",
    of: "archived",
    count: 1,
  })
  expect(cards(cut)).toHaveLength(ARCHIVE_SHOWN)
  const all = of(many, { tab: "archive", more: true })
  expect(pieces(all).map((block) => block.kind)).toEqual(["head"])
  expect(cards(all)).toHaveLength(ARCHIVE_SHOWN + 1)
})

test("a tab with nothing says so; the Inbox with nothing is inbox zero", () => {
  const blocks = (tab: InboxView["tab"]) => shape(of({}, { tab }))
  expect(blocks("inbox")).toEqual(["zero: 0 at work"])
  expect(blocks("working")).toEqual(["empty: working"])
  expect(blocks("later")).toEqual(["empty: later"])
  expect(blocks("archive")).toEqual(["empty: archive"])
})

/** A Project not trusted, one whose folder is missing, and one archived. */
const strange = { ...project("p4", "Strange"), trusted: false }
const client = { ...project("p4", "Client"), missing: true }
const gone = { ...project("p5", "Old"), missing: true }
const shelved = { ...project("p6", "Shelved"), missing: true, archived: true }

test("this machine's Projects that wait for the Person: one missing, not one not trusted, which its Tasks say over their composer (ADR 0098, decision 16, as of 2026-12-17)", () => {
  const asked = (projects: ProjectSummary[]) =>
    pieces(of({}, { tab: "inbox" }, projects)).flatMap((block) =>
      block.kind === "project" ? [`${block.asks}: ${block.project.name}`] : []
    )
  expect(asked([banda, strange, gone, loose, shelved])).toEqual([
    "missing: Old",
  ])
  // One missing is missing, trusted or not.
  expect(asked([{ ...gone, trusted: false }])).toEqual(["missing: Old"])
  // One that did not open says so, with its folder there (#2820).
  const held = "This Project is open in another Banda."
  expect(asked([{ ...gone, closed: held }])).toEqual(["closed: Old"])
  expect(PROJECT_LOOK).toEqual({ missing: "failed", closed: "failed" })
})

test("the Mark calls with the loudest of them, and is at rest with none (#3898)", () => {
  const mark = (projects: ProjectSummary[]) =>
    projectsMark(projectCallsOf(projects))
  expect(mark([banda, loose, shelved, strange])).toBe("rest")
  expect(mark([client, gone])).toBe("failed")
})

test("a Project that waits is a card first in Your turn, which it counts and calls by (ADR 0098, decision 16)", () => {
  const asking = [...HERE, client, gone]
  const inbox = of(LISTS, { tab: "inbox" }, asking)
  expect(shape(inbox)).toEqual([
    "# Your turn · 8",
    "project missing: Client",
    "project missing: Old",
    ...INBOX.slice(1),
  ])
  expect(pieces(inbox)[1]).toMatchObject({
    key: "project-card:p4",
    project: client,
    asks: "missing",
  })
  expect(inbox.tabs.inbox).toEqual({ count: 10, calls: true })
  // With no Thread of the Person's, it is still their turn: no inbox zero.
  const alone = of({}, { tab: "inbox" }, [client])
  expect(shape(alone)).toEqual(["# Your turn · 1", "project missing: Client"])
  expect(alone.zero).toBeUndefined()
  expect(alone.tabs.inbox).toEqual({ count: 1, calls: true })
  // The other tabs show none.
  expect(shape(of(LISTS, { tab: "later" }, asking))).toEqual(LATER)
})

test("grouped, a Project's card is first in its group, whose header calls with its look", () => {
  const view: InboxView = { tab: "inbox", group: "project" }
  const asking = [banda, { ...work, missing: true }, loose, client]
  const drawn = of(LISTS, view, asking)
  expect(shape(drawn)).toEqual([
    ...BY_PROJECT.slice(0, 8),
    "[project:p4] 1 wait, 0 work",
    "project missing: Client",
    "[project:p2] 2 wait, 1 work",
    "project missing: Work",
    ...BY_PROJECT.slice(9),
  ])
  expect(
    pieces(drawn).find((block) => block.key === "project:p4")
  ).toMatchObject({ mark: "failed" })
  // Folded, its group keeps the call in its rollup.
  const folded = of(LISTS, { ...view, folded: new Set(["project:p4"]) }, asking)
  expect(shape(folded)).toContain("[project:p4] 1 wait, 0 work, folded")
  expect(shape(folded)).not.toContain("project missing: Client")
})

test("with no Project and no Thread at all, inbox zero is the first run (ADR 0098, decision 25)", () => {
  const first = of({}, { tab: "inbox" }, [])
  expect(first.zero).toEqual({ working: 0, first: true })
  expect(shape(first)).toEqual(["zero: 0 at work, first run"])
  // In sections nothing is drawn, no "Arcs" either: "New" makes the first
  // (ADR 0227, decision 6).
  expect(shape(of({}, SECTIONS, []))).toEqual([])
  // A Project, or a Thread even archived, and it is plain inbox zero.
  expect(of({}, { tab: "inbox" }, [banda]).zero).toEqual({ working: 0 })
  const archived = {
    p3: [listed("old", "rest", ago(HOUR), { archived: true })],
  }
  expect(of(archived, { tab: "inbox" }, [loose]).zero).toEqual({
    working: 0,
  })
})

test("inbox zero says how many work and when the next wakes by its time", () => {
  const calm = {
    p1: [
      listed("build", "working", ago(MINUTE), { began: ago(HOUR) }),
      listed("old", "rest", ago(HOUR), { archived: true }),
      // Put off until done: it wakes by no time.
      listed("report", "working", ago(MINUTE), { later: { at: ago(HOUR) } }),
      listed("trip", "rest", ago(HOUR), {
        later: { at: ago(HOUR), until: on(1, 9) },
      }),
      listed("nap", "rest", ago(HOUR), {
        later: { at: ago(HOUR), until: on(0, 18, 30) },
      }),
    ],
  }
  const inbox = of(calm, { tab: "inbox" })
  expect(inbox.zero).toEqual({ working: 1, next: on(0, 18, 30) })
  expect(shape(inbox)).toEqual([
    `zero: 1 at work, next ${on(0, 18, 30)}`,
    "# Working · 1",
    "working: build",
  ])
  // Inbox zero is told on every tab, for what reads it there.
  expect(of(calm, { tab: "later" }).zero).toEqual(inbox.zero)
  // Something that is the Person's is no zero.
  expect(of(LISTS, { tab: "inbox" }).zero).toBeUndefined()
  // Open left out of the Inbox leaves it at zero.
  const open = { p1: [listed("seen", "rest", ago(HOUR))] }
  expect(of(open, { tab: "inbox", open: false }).zero).toEqual({
    working: 0,
  })
})

test("inbox zero says how many sleep until Someday once a week, from Monday", () => {
  const dreaming = {
    p1: ["a", "b"].map((id) =>
      listed(id, "rest", ago(HOUR), {
        later: { at: ago(9 * 24 * HOUR), someday: true },
      })
    ),
  }
  const zero = (someday?: number) =>
    of(dreaming, { tab: "inbox", someday }).zero
  expect(zero()).toEqual({ working: 0, someday: 2 })
  // Told on Sunday night, last week: this week has not been told.
  expect(zero(on(-2, 23))).toEqual({ working: 0, someday: 2 })
  // Told this Monday morning: not again this week.
  expect(zero(on(-1, 9))).toEqual({ working: 0 })
})

test("a steer leaves a Question's age and place in Your turn and Alt+U alone (#4444)", () => {
  const inbox = (since: number) =>
    of(
      {
        p1: [
          listed("asks", "asking", NOW, {
            stands: { stand: "turn", calls: "asking", since },
          }),
          listed("failed", "failed", ago(MINUTE)),
        ],
      },
      { tab: "inbox" }
    )
  const waiting = inbox(ago(2 * MINUTE))
  expect(times(waiting, "turn")).toEqual([
    ["asks", ago(2 * MINUTE)],
    ["failed", ago(MINUTE)],
  ])
  expect(waiting.keys).toEqual(["p1:asks", "p1:failed"])
  // A new call on the same Task has its own time.
  expect(inbox(NOW).keys).toEqual(["p1:failed", "p1:asks"])
})

test("Woke counts from when it woke, and a Thread woken by hand goes to the top of Open", () => {
  const lists = {
    p1: [
      // Its time came while it slept since five hours ago.
      listed("woke", "rest", ago(5 * HOUR), {
        later: { at: ago(5 * HOUR), until: ago(10 * MINUTE) },
      }),
      // A question woke it early.
      listed("asked", "asking", ago(3 * MINUTE), {
        later: {
          at: ago(HOUR),
          until: on(1, 9),
          woke: { at: ago(3 * MINUTE), by: "question" },
        },
      }),
      listed("call", "done", ago(20 * MINUTE)),
      listed("seen", "rest", ago(30 * MINUTE)),
      // Its Person woke it a minute ago: no call, so Open.
      listed("woken", "rest", ago(2 * HOUR), {
        later: {
          at: ago(2 * HOUR),
          until: on(1, 9),
          woke: { at: ago(MINUTE), by: "woken" },
        },
      }),
    ],
  }
  const inbox = of(lists, { tab: "inbox" })
  expect(times(inbox, "turn")).toEqual([
    ["call", ago(20 * MINUTE)],
    ["woke", ago(10 * MINUTE)],
    ["asked", ago(3 * MINUTE)],
  ])
  expect(times(inbox, "open")).toEqual([
    ["woken", ago(MINUTE)],
    ["seen", ago(30 * MINUTE)],
  ])
})

test("a call after it woke counts from the call, not the wake", () => {
  const lists = {
    p1: [
      listed("call", "asking", ago(10 * MINUTE)),
      // Put off while at work, its time came half an hour ago; it
      // finished five minutes ago, and its Person has not looked since.
      listed("finished", "done", ago(5 * MINUTE), {
        later: {
          at: ago(HOUR),
          until: ago(30 * MINUTE),
          woke: { at: ago(30 * MINUTE), by: "time" },
        },
      }),
    ],
  }
  const inbox = of(lists, { tab: "inbox" })
  expect(times(inbox, "turn")).toEqual([
    ["call", ago(10 * MINUTE)],
    ["finished", ago(5 * MINUTE)],
  ])
  expect(inbox.keys).toEqual(["p1:call", "p1:finished"])
})

test("each place's time counts from its own moment", () => {
  const at = (view: InboxView) => Object.fromEntries(times(of(LISTS, view)))
  expect(at({ tab: "inbox" })).toMatchObject({
    // A call, from the call; Woke, from when it woke.
    asks: ago(14 * MINUTE),
    woke: ago(10 * MINUTE),
    // Open, from its last change.
    seen: ago(2 * HOUR),
    // At work, from when its turn began, not its last change.
    build: ago(30 * MINUTE),
  })
  expect(at({ tab: "later" })).toMatchObject({
    // Later, from its wake time, or when it was put off with none.
    nap: on(0, 18, 30),
    dream: ago(3 * HOUR),
    report: ago(HOUR),
  })
})

test("the Archive counts from when each was archived, not its last change", () => {
  const lists = {
    p1: [
      listed("yesterday", "rest", on(-1, 9), {
        archived: true,
        archivedAt: on(-1, 10),
      }),
      listed("lunch", "done", ago(3 * HOUR), {
        archived: true,
        archivedAt: ago(2 * HOUR),
      }),
      // Last changed three days ago, archived a minute ago.
      listed("stale", "rest", on(-3, 9), {
        archived: true,
        archivedAt: ago(MINUTE),
      }),
    ],
  }
  const inbox = of(lists, { tab: "archive" })
  expect(shape(inbox)).toEqual([
    "# Today",
    "archived: stale lunch",
    "# Earlier",
    "archived: yesterday",
  ])
  expect(times(inbox)).toEqual([
    ["stale", ago(MINUTE)],
    ["lunch", ago(2 * HOUR)],
    ["yesterday", on(-1, 10)],
  ])
})

// What the prototype's own rules did, read from what the Apps list.
test("the one the Person saw becomes Open, at the top", () => {
  const before = {
    p1: [
      listed("done", "done", ago(10 * MINUTE)),
      listed("older", "rest", ago(HOUR)),
    ],
  }
  expect(shape(of(before, { tab: "inbox" }))).toEqual([
    "# Your turn · 1",
    "turn: done",
    "---",
    "open: older",
  ])
  // Seen, its App lists it at rest: it calls no more.
  const after = {
    p1: [
      listed("done", "rest", ago(10 * MINUTE)),
      listed("older", "rest", ago(HOUR)),
    ],
  }
  expect(shape(of(after, { tab: "inbox" }))).toEqual(["open: done older"])
})

test("unread puts it back in Your turn at its call's own time", () => {
  const calls = [
    listed("first", "failed", ago(30 * MINUTE)),
    listed("last", "asking", ago(10 * MINUTE)),
  ]
  const seen = {
    p1: [...calls, listed("read", "rest", ago(20 * MINUTE))],
  }
  expect(shape(of(seen, { tab: "inbox" })).slice(0, 2)).toEqual([
    "# Your turn · 2",
    "turn: first last",
  ])
  const unread = {
    p1: [...calls, listed("read", "done", ago(20 * MINUTE))],
  }
  expect(shape(of(unread, { tab: "inbox" }))).toEqual([
    "# Your turn · 3",
    "turn: first read last",
  ])
})

test("an answer sends it to Working, last, by when its turn began", () => {
  const asking = listed("asks", "asking", ago(10 * MINUTE))
  const busy = listed("busy", "working", ago(MINUTE), { began: ago(HOUR) })
  expect(shape(of({ p1: [asking, busy] }, { tab: "inbox" }))).toEqual([
    "# Your turn · 1",
    "turn: asks",
    "# Working · 1",
    "working: busy",
  ])
  const answered = { ...asking, mark: "working" as const, began: NOW }
  expect(shape(of({ p1: [answered, busy] }, { tab: "inbox" }))).toEqual([
    "zero: 2 at work",
    "# Working · 2",
    "working: busy asks",
  ])
})

/** A Thread at work that began `minutes` ago, started by `parent`'s Agent
 * when it names one. */
const busy = (id: string, minutes: number, parent?: string) =>
  listed(id, "working", ago(MINUTE), {
    began: ago(minutes * MINUTE),
    ...(parent ? { parent } : {}),
  })

test("at work, a child sits under its parent with ↳, not by when it began, and its own children under it; one whose parent does not work stands by itself (ADR 0098, decision 24)", () => {
  const lists = {
    p1: [
      busy("plan", 50),
      busy("lint", 40),
      // Began before its parent did not: it still goes under it.
      busy("card", 30, "plan"),
      busy("fold", 45, "plan"),
      busy("deep", 10, "card"),
      // Its parent asks: it works by itself, by when it began.
      listed("asker", "asking", ago(MINUTE)),
      busy("alone", 20, "asker"),
      // Its parent was deleted: it lists as before.
      busy("orphan", 35, "gone"),
    ],
  }
  const inbox = of(lists, { tab: "working" })
  expect(shape(inbox)).toEqual([
    "working: plan ↳fold ↳card ↳deep lint orphan alone",
  ])
  const childOf = (id: string) =>
    cards(inbox).find(({ row }) => row.listed.id === id)?.child
  expect(childOf("card")).toEqual({ parent: "plan", under: true })
  expect(childOf("deep")).toEqual({ parent: "card", under: true })
  // Standing by itself, it still names its parent, for its line 3.
  expect(childOf("alone")).toEqual({ parent: "asker" })
  expect(childOf("orphan")).toBeUndefined()
  expect(childOf("plan")).toBeUndefined()
  // Alt+U and the counts walk them as the list shows them.
  expect(inbox.keys).toEqual([
    "p1:asker",
    "p1:plan",
    "p1:fold",
    "p1:card",
    "p1:deep",
    "p1:lint",
    "p1:orphan",
    "p1:alone",
  ])
})

test("a child that asks or fails goes to Your turn by itself, by when it called, naming its parent (ADR 0098, decision 24)", () => {
  const lists = {
    p1: [
      busy("plan", 50),
      listed("split", "asking", ago(3 * MINUTE), { parent: "plan" }),
      listed("broke", "failed", ago(MINUTE), { parent: "plan" }),
      listed("done", "done", ago(2 * MINUTE)),
    ],
  }
  const inbox = of(lists, { tab: "inbox" })
  expect(shape(inbox)).toEqual([
    "# Your turn · 3",
    "turn: split done broke",
    "# Working · 1",
    "working: plan",
  ])
  expect(cards(inbox, "turn").map(({ child }) => child)).toEqual([
    { parent: "plan" },
    undefined,
    { parent: "plan" },
  ])
})

test("past three children at work, a parent shows how many more, which unfold on its own (ADR 0098, S14b)", () => {
  const kids = Array.from({ length: CHILDREN + 4 }, (_, i) =>
    busy(`c${i}`, 40 - i, "plan")
  )
  const lists = { p1: [busy("plan", 50), ...kids, busy("lint", 30)] }
  const cut = of(lists, { tab: "working" })
  expect(shape(cut)).toEqual([
    "working: plan ↳c0 ↳c1 ↳c2",
    "+ 4 children",
    "working: lint",
  ])
  expect(pieces(cut)[0]).toEqual({
    kind: "more",
    key: ":plan:children",
    of: "children",
    parent: ":plan",
    count: 4,
  })
  // Every child is still counted, and walked by Alt+U.
  expect(cut.tabs.working.count).toBe(CHILDREN + 6)
  expect(cut.keys).toHaveLength(CHILDREN + 6)
  const all = of(lists, { tab: "working", folded: new Set([":plan"]) })
  expect(shape(all)).toEqual([
    `working: plan ${kids.map(({ id }) => `↳${id}`).join(" ")} lint`,
  ])
})

test("the shelf keeps a family whole: it cuts after six Threads that are no one's child at work, and counts the rest (ADR 0098, S14b)", () => {
  const lists = {
    p1: [
      ...Array.from({ length: SHELF + 1 }, (_, i) => busy(`w${i}`, 60 - i)),
      busy("kid", 5, "w0"),
      busy("late", 1, "w6"),
    ],
  }
  expect(shape(of(lists, { tab: "inbox" }))).toEqual([
    "zero: 9 at work",
    "# Working · 9",
    "working: w0 ↳kid w1 w2 w3 w4 w5",
    "+ 2 working",
  ])
})

test("grouped, a child goes in its parent's group, under it at work (ADR 0098, S14b)", () => {
  const lists = {
    p1: [busy("plan", 50)],
    // Started in Work by banda's Agent: it goes in banda's group.
    p2: [
      busy("tests", 40),
      busy("card", 30, "plan"),
      listed("split", "asking", ago(MINUTE), { parent: "plan" }),
    ],
  }
  expect(shape(of(lists, { tab: "inbox", group: "project" }))).toEqual([
    "[project:p1] 1 wait, 2 work",
    "turn: split",
    "working: plan ↳card",
    "[project:p2] 0 wait, 1 work",
    "working: tests",
  ])
})

/** The list in sections (ADR 0188), with what the Person turned from how
 * it first shows. */
const SECTIONS = { tab: "inbox", sections: true } as const
const turned = (...sections: string[]) => ({
  ...SECTIONS,
  folded: new Set(sections.map((section) => `section:${section}`)),
})

test("in sections, every place stands in one list under its head: Your turn, Open and Working, then Later and the Archive, folded as they first show", () => {
  const drawn = of(LISTS, SECTIONS)
  expect(shape(drawn)).toEqual([
    "## Your turn · 6",
    "turn: jot done ship asks woke invoices",
    "## Open · 2",
    "open: font seen",
    "## Working · 3",
    "working: lint build tests",
    "## Later · 5, folded",
    "## Archive, folded",
  ])
  // The counts and Alt+U's order are the Inbox's, as on its tab.
  const inbox = of(LISTS, { tab: "inbox" })
  expect(drawn.tabs).toEqual(inbox.tabs)
  expect(drawn.keys).toEqual(inbox.keys)
})

test("a section folds and unfolds by its head: one folded keeps its head and its count, Later unfolded shows its days, the Archive its last", () => {
  expect(shape(of(LISTS, turned("open", "later", "archive")))).toEqual([
    "## Your turn · 6",
    "turn: jot done ship asks woke invoices",
    "## Open · 2, folded",
    "## Working · 3",
    "working: lint build tests",
    "## Later · 5",
    "# Today",
    "later: nap",
    "# Tomorrow",
    "later: trip",
    "# Later",
    "later: letter",
    "# Someday",
    "later: dream",
    "# When done",
    "later: report",
    "## Archive",
    "archived: today old",
  ])
})

test("a section with nothing in it is not drawn, and a Project that waits is first in Your turn", () => {
  const lists = { p1: [listed("old", "rest", on(-2, 9), { archived: true })] }
  expect(shape(of(lists, SECTIONS))).toEqual(["## Archive, folded"])
  expect(shape(of(lists, SECTIONS, [banda, client]))).toEqual([
    "## Your turn · 1",
    "project missing: Client",
    "## Archive, folded",
  ])
})

test("what the Person pinned stands in Pinned alone, above Your turn, the first pinned first, each as its own place draws it; its counts, Alt+U and inbox zero are as with no pin (#3773)", () => {
  const PINS = ["trip", "build", "asks", "old", "seen"]
  const pin = (lists: Lists): Lists =>
    Object.fromEntries(
      Object.entries(lists).map(([id, held]) => [
        id,
        held.map((one) =>
          PINS.includes(one.id)
            ? { ...one, pinned: PINS.indexOf(one.id) + 1 }
            : one
        ),
      ])
    )
  const drawn = of(pin(LISTS), SECTIONS)
  expect(shape(drawn)).toEqual([
    "## Pinned",
    "later: trip build asks seen",
    "## Your turn · 5",
    "turn: jot done ship woke invoices",
    "## Open · 1",
    "open: font",
    "## Working · 2",
    "working: lint tests",
    "## Later · 4, folded",
    // Archived, it is put away as any other.
    "## Archive, folded",
  ])
  expect(
    drawn.items.flatMap((item) =>
      item.kind === "card" && item.block === "pinned" ? [item.stand] : []
    )
  ).toEqual(["later", "working", "turn", "open"])
  const { tabs, yours, zero, keys, counts, calm } = of(LISTS, SECTIONS)
  expect(drawn).toMatchObject({ tabs, yours, keys, counts, calm })
  expect(drawn.zero).toEqual(zero)
  // Its head folds it, as any section's does, and then says how many call.
  expect(shape(of(pin(LISTS), turned("pinned"))).slice(0, 2)).toEqual([
    "## Pinned · 1, folded",
    "## Your turn · 5",
  ])
  // The old window's list has no such section: there it stands in its own.
  const inbox = { tab: "inbox" } as const
  expect(shape(of(pin(LISTS), inbox))).toEqual(shape(of(LISTS, inbox)))
})

test("a section whose every Task is pinned is not drawn, and a child of a pinned Task at work stands by itself in Working", () => {
  const lists = {
    p1: [
      listed("lead", "working", ago(MINUTE), {
        began: ago(HOUR),
        pinned: 1,
      }),
      listed("child", "working", ago(MINUTE), {
        began: ago(MINUTE),
        parent: "lead",
      }),
      listed("nap", "rest", ago(HOUR), {
        later: { at: ago(HOUR), someday: true },
        pinned: 2,
      }),
    ],
  }
  expect(shape(of(lists, SECTIONS))).toEqual([
    "## Pinned",
    "working: lead nap",
    "## Working · 1",
    "working: child",
  ])
  // Folded with none that calls, its head says no number.
  expect(shape(of(lists, turned("pinned")))[0]).toBe("## Pinned, folded")
})

test("the Archive's section shows its last three, then All in the archive with how many it holds; asked, all of them", () => {
  const lists = {
    p1: Array.from({ length: ARCHIVE_FIRST + 2 }, (_, i) =>
      listed(`a${i}`, "rest", on(-1, 12) - i * MINUTE, { archived: true })
    ),
  }
  expect(shape(of(lists, turned("archive")))).toEqual([
    "## Archive",
    "archived: a0 a1 a2",
    "+ 5 archive",
  ])
  expect(shape(of(lists, { ...turned("archive"), more: true }))).toEqual([
    "## Archive",
    "archived: a0 a1 a2 a3 a4",
  ])
  // Shown whole, it draws as many as its tab does, the last archived.
  const many = {
    p1: Array.from({ length: ARCHIVE_SHOWN + 1 }, (_, i) =>
      listed(`a${i}`, "rest", on(-1, 12) - i * MINUTE, { archived: true })
    ),
  }
  const whole = of(many, { ...turned("archive"), more: true })
  expect(cards(whole)).toHaveLength(ARCHIVE_SHOWN)
  expect(pieces(whole).map((block) => block.kind)).toEqual(["section"])
  // Three or fewer leave nothing out.
  const few = { p1: lists.p1.slice(0, ARCHIVE_FIRST) }
  expect(shape(of(few, turned("archive"))).at(-1)).toBe("archived: a0 a1 a2")
})

test("in sections Working is whole, each child under its parent, and where nothing works its head says what its Threads wait on", () => {
  const many = {
    p1: Array.from({ length: SHELF + 2 }, (_, i) =>
      listed(`w${i}`, "working", ago(MINUTE), { began: ago((i + 1) * MINUTE) })
    ),
  }
  const working = shape(of(many, SECTIONS))
  expect(working[0]).toBe(`## Working · ${SHELF + 2}`)
  expect(working[1].split(" ")).toHaveLength(SHELF + 3)
  expect(working).toHaveLength(2)
  const waits = {
    p1: [
      listed("wait", "rest", ago(MINUTE), {
        waitsOn: [{ label: "#7", since: ago(HOUR) }],
        stands: { stand: "waits_on" },
      }),
    ],
  }
  expect(shape(of(waits, SECTIONS))).toEqual([
    "## Waits on · 1",
    "working: wait",
  ])
})

/** Three Arcs among the Tasks, two on this machine and the Mac's, each at
 * its place, with what its engine counted. */
const arc = (
  id: string,
  unread?: number,
  { arc, ...more }: Partial<Listed> = {}
) =>
  listed(id, unread ? "done" : "rest", ago(HOUR), {
    arc: { ...(unread ? { unread } : {}), ...arc },
    ...more,
  })
const WITH_ARCS: Lists = {
  p1: [
    listed("asks", "asking", ago(14 * MINUTE)),
    arc("ops", 2, { arc: { place: "38" } }),
    arc("chief", 1, { arc: { place: "18" } }),
    arc("gone", 4, { archived: true }),
  ],
  p9: [arc("away", 3, { host: "mac", away: true, arc: { place: "28" } })],
}
const withArcs = (
  view: InboxView,
  more: Partial<Parameters<typeof sidebarOf>[0]> = {}
) =>
  sidebarOf({
    lists: WITH_ARCS,
    now: NOW,
    projects: HERE,
    elsewhere: [MAC],
    settings: {
      group: "none",
      inbox: { order: "oldest", open: true, working: true },
    },
    view,
    ...more,
  })

test("in sections the Arcs stand first, a line each in the order of their places, on whatever machine, and in no other section; one calls while what its Agent wrote is unseen, at work again too, and the folded head has those that call (ADR 0227, decision 6)", () => {
  // Open as it first shows, each says its own, and the head nothing.
  const open = withArcs(SECTIONS)
  expect(shape(open)).toEqual([
    "## Arcs",
    "arc: chief done!",
    "arc: away done!",
    "arc: ops done!",
    "## Your turn · 1",
    "turn: asks",
    "## Archive, folded",
  ])
  // Folded, nothing stands under it: the loudest that calls is first, and
  // one at work that calls no one is not there.
  const folded = (...p1: Listed[]) =>
    shape(withArcs(turned("arcs"), { lists: { p1 } }))[0]
  expect(
    folded(
      arc("quiet"),
      arc("busy", 0, { mark: "working" }),
      arc("wrote", 2, { mark: "working" }),
      arc("late", 0, { mark: "asking", changed: ago(MINUTE) }),
      arc("done", 1, { mark: "done" }),
      arc("early", 0, { mark: "asking", changed: ago(2 * MINUTE) })
    )
  ).toBe(
    "## Arcs early asking!, done done!, wrote working!, late asking!, folded"
  )
  expect(folded(arc("quiet"), arc("busy", 0, { mark: "working" }))).toBe(
    "## Arcs, folded"
  )
  // One asleep on a machine out of reach is not louder than a call.
  const asleep = arc("asleep", 1, {
    mark: "working",
    away: true,
    changed: ago(2 * HOUR),
  })
  expect(folded(asleep, arc("asks", 0, { mark: "asking" }))).toBe(
    "## Arcs asks asking!, asleep offline!, folded"
  )
  // One put off calls no one, whatever it wrote.
  const later = { at: NOW, someday: true as const }
  expect(folded(arc("later", 1, { mark: "rest", later }))).toBe(
    "## Arcs, folded"
  )
  // What another member's Arc wrote its own Person is not unread here.
  expect(
    folded(arc("anns", 1, { mark: "rest", arc: { of: "ann" as PersonId } }))
  ).toBe("## Arcs, folded")
  // No Arc is a card of a section, calls in Your turn, or is walked by
  // Alt+U; one archived is put away as a Task is.
  expect(cards(open).map(({ row }) => row.listed.id)).toEqual(["asks"])
  expect(open.yours).toBe(1)
  expect(open.keys).toEqual(["p1:asks"])
  expect(open.tabs.archive.count).toBe(1)
  // With only that one, there is no section.
  const gone = WITH_ARCS.p1.filter((one) => one.id === "gone")
  expect(shape(withArcs(SECTIONS, { lists: { p1: gone } }))).toEqual([
    "## Archive, folded",
  ])
})

test("an Arc of an engine from before stands by when its Task was made, among those with a place (ADR 0227)", () => {
  const at = (moment: string) =>
    `${moment.slice(0, 8)}-${moment.slice(8)}-7abc-8def-0123456789ab`
  const old = arc(at("01a2a2850000"))
  const lists: Lists = {
    p1: [
      arc("late", 0, { arc: { place: "01a2a28600000123456789ab8" } }),
      old,
      arc("early", 0, { arc: { place: "01a2a28400000123456789ab8" } }),
    ],
  }
  expect(shape(withArcs(SECTIONS, { lists })).slice(1)).toEqual([
    "arc: early",
    `arc: ${old.id}`,
    "arc: late",
  ])
})

test("another member's Arcs stand after the Person's own under one line, folded at first, each member's together (#5370)", () => {
  const of = (person: string, id: string, place: string) =>
    arc(id, 7, { mark: "rest", arc: { of: person as PersonId, place } })
  const theirs = [
    of("bob", "releases", "28"),
    of("ann", "garden", "28"),
    of("ann", "anns", "18"),
    of("bob", "bobs", "18"),
  ]
  const lists: Lists = { ...WITH_ARCS, p1: [...theirs, ...WITH_ARCS.p1] }
  const lines = (
    view: InboxView,
    more: Partial<Parameters<typeof sidebarOf>[0]> = {}
  ) =>
    shape(withArcs(view, { lists, ...more })).filter((line) =>
      /[aA]rc(:|s)|^others/.test(line)
    )
  const own = [
    "## Arcs",
    "arc: chief done!",
    "arc: away done!",
    "arc: ops done!",
  ]
  expect(lines(SECTIONS)).toEqual([...own, "others: 4 ▸"])
  expect(lines(turned("others"))).toEqual([
    ...own,
    "others: 4 ▾",
    "arc: anns",
    "arc: garden",
    "arc: bobs",
    "arc: releases",
  ])
  expect(lines(turned("arcs"))).toEqual([
    "## Arcs chief done!, away done!, ops done!, folded",
  ])
  // One that calls the Person, who wrote in it, is on the folded line, and
  // on the folded head among the rest, one face for them all; opened, on
  // its own line alone.
  const asks = listed("anns", "asking", ago(MINUTE), {
    arc: { of: "ann" as PersonId },
  })
  const called = { lists: { p1: [asks, ...WITH_ARCS.p1] } }
  expect(lines(turned("arcs"), called)).toEqual([
    "## Arcs anns asking!, chief done!, ops done!, folded",
  ])
  expect(lines(SECTIONS, called).at(-1)).toBe("others: 1 anns asking! ▸")
  expect(lines(turned("others"), called).slice(-2)).toEqual([
    "others: 1 ▾",
    "arc: anns asking!",
  ])
  // With none of their own, the section stands with that one line.
  expect(lines(SECTIONS, { lists: { p1: theirs } })).toEqual([
    "## Arcs",
    "others: 4 ▸",
  ])
  // A Task another's Arc leads stays in the list, as no line of the
  // Person's own shows that it asks.
  const led = (parent: string) =>
    listed(`by-${parent}`, "asking", ago(MINUTE), { parent })
  const hidden = withArcs(SECTIONS, {
    lists: { p1: [...lists.p1, led("garden"), led("ops")] },
    settings: {
      group: "none",
      inbox: { order: "oldest", open: true, working: true },
      arcs: { tasks: false },
    },
  })
  expect(cards(hidden).map(({ row }) => row.listed.id)).toEqual([
    "asks",
    "by-garden",
  ])
})

test("a new Arc's draft stands last of the Person's own lines, and not among the open Panes, folded away too; with no Arc yet it is the section's one line; a second one is an open Pane (#3842, #3892; ADR 0227, decision 6)", () => {
  const draft = (id: string): Open => ({
    id,
    project: "p1" as ProjectId,
    pane: { kind: "x.arc", args: {} },
    shows: null,
    draft: "arc",
  })
  const lines = (view: InboxView, open: Open[], lists: Lists = WITH_ARCS) =>
    shape(withArcs(view, { open, lists })).filter(
      (line) => !/turn|Archive/.test(line)
    )
  const own = [
    "## Arcs",
    "arc: chief done!",
    "arc: away done!",
    "arc: ops done!",
  ]
  expect(lines(SECTIONS, [])).toEqual(own)
  expect(lines(SECTIONS, [draft("d1")])).toEqual([...own, "new arc: d1"])
  expect(lines(SECTIONS, [draft("d1"), draft("d2")])).toEqual([
    ...own,
    "new arc: d1",
    "## Panes · 1",
    "pane: d2",
  ])
  expect(lines(turned("arcs"), [draft("d1")])).toEqual([
    "## Arcs chief done!, away done!, ops done!, folded",
  ])
  expect(lines(SECTIONS, [draft("d1")], { p1: [] })).toEqual([
    "## Arcs",
    "new arc: d1",
  ])
  const theirs = arc("anns", 0, { arc: { of: "ann" as PersonId } })
  expect(lines(SECTIONS, [draft("d1")], { p1: [theirs] })).toEqual([
    "## Arcs",
    "new arc: d1",
    "others: 1 ▸",
  ])
})

test("the list of tabs, the window the Person knows, has no such section: an Arc stands there as the Task it is", () => {
  const plain: Lists = Object.fromEntries(
    Object.entries(WITH_ARCS).map(([project, all]) => [
      project,
      all.map((task) => {
        const plain = { ...task }
        delete plain.arc
        return plain
      }),
    ])
  )
  const tabs = { tab: "inbox" } as const
  const was = of(plain, tabs)
  const now = withArcs(tabs)
  expect(shape(now)).toEqual(shape(was))
  expect(now.tabs).toEqual(was.tabs)
  expect(now.keys).toEqual(was.keys)
  expect(pieces(now).some((piece) => piece.kind === "arc")).toBe(false)
})

test("in sections, with `[arcs] tasks` off, a Task an Arc leads leaves the list unless pinned; an archived Arc leads none (#2742, row 17)", () => {
  const lists: Lists = {
    p1: [
      arc("ops"),
      arc("old", 0, { archived: true }),
      listed("led", "asking", ago(MINUTE), { parent: "ops" }),
      listed("kept", "asking", ago(2 * MINUTE), { parent: "ops", pinned: 1 }),
      listed("loose", "asking", ago(3 * MINUTE), { parent: "old" }),
      listed("own", "asking", ago(4 * MINUTE)),
    ],
  }
  const drawn = (tasks: boolean) =>
    shape(
      sidebarOf({
        lists,
        now: NOW,
        projects: HERE,
        elsewhere: [MAC],
        settings: {
          group: "none",
          inbox: { order: "oldest", open: true, working: true },
          arcs: { tasks },
        },
        view: SECTIONS,
      })
    )
  expect(drawn(true)).toEqual([
    "## Arcs",
    "arc: ops",
    "## Pinned",
    "turn: kept",
    "## Your turn · 3",
    "turn: own loose led",
    "## Archive, folded",
  ])
  // Off, the one it leads leaves; pinned, it stays; one an archived Arc
  // started stands as any Task.
  expect(drawn(false)).toEqual([
    "## Arcs",
    "arc: ops asking!",
    "## Pinned",
    "turn: kept",
    "## Your turn · 2",
    "turn: own loose",
    "## Archive, folded",
  ])
})

test("a Task handed on to an Arc on another machine stands as led by it: hidden, that Arc's line calls for it (ADR 0227, decision 8)", () => {
  const drawn = sidebarOf({
    lists: {
      p1: [arc("ops"), listed("led", "asking", ago(MINUTE), { parent: "far" })],
      p9: [arc("far", 0, { host: "mac" })],
    },
    now: NOW,
    projects: HERE,
    elsewhere: [MAC],
    settings: {
      group: "none",
      inbox: { order: "oldest", open: true, working: true },
      arcs: { tasks: false },
    },
    view: SECTIONS,
  })
  expect(shape(drawn)).toContain("arc: far asking!")
  expect(shape(drawn)).not.toContain("turn: led")
})

test("with `[arcs] tasks` off, a hidden Task that asks keeps inbox zero away, and one archived stays in the Archive (#2742, row 17)", () => {
  const lists: Lists = {
    p1: [
      arc("ops"),
      listed("led", "asking", ago(MINUTE), { parent: "ops" }),
      listed("filed", "idle", ago(2 * MINUTE), {
        parent: "ops",
        archived: true,
      }),
    ],
  }
  const drawn = sidebarOf({
    lists,
    now: NOW,
    projects: HERE,
    elsewhere: [MAC],
    settings: {
      group: "none",
      inbox: { order: "oldest", open: true, working: true },
      arcs: { tasks: false },
    },
    view: SECTIONS,
  })
  expect(drawn.zero).toBeUndefined()
  expect(shape(drawn)).toEqual([
    "## Arcs",
    "arc: ops asking!",
    "## Archive, folded",
  ])
  expect(drawn.tabs.archive.count).toBe(1)
})

test("the Tasks an Arc leads call from their own rows, and only where the list hides them does the Arc's line, by the loudest of them; so all the bar counts and goes to calls in the list too (ADR 0227, decision 6)", () => {
  const drawn = (tasks: boolean, mark: MarkState, ...folded: string[]) =>
    sidebarOf({
      lists: {
        p1: [
          arc("chief", 0, { arc: { place: "18" } }),
          arc("ops", 0, { mark: "working", arc: { place: "28" } }),
          listed("led", mark, ago(MINUTE), { parent: "ops" }),
          // A second one, that calls no one.
          listed("busy", "working", ago(MINUTE), { parent: "chief" }),
        ],
      },
      now: NOW,
      projects: HERE,
      elsewhere: [MAC],
      settings: {
        group: "project",
        projects: { origin: true, rollup: true, order: "name" },
        inbox: { order: "oldest", open: true, working: true },
        arcs: { tasks },
      },
      view: turned(...folded),
    })
  const arcs = (...of: Parameters<typeof drawn>) =>
    shape(drawn(...of)).filter((line) => /^arc|Arcs/.test(line))
  for (const mark of ["asking", "failed", "done"] as const) {
    // Shown, it asks for itself, and the bar goes to it.
    expect(arcs(true, mark)).toEqual([
      "## Arcs",
      "arc: chief",
      "arc: ops working",
    ])
    expect(drawn(true, mark).jumps?.inbox?.key).toContain("led")
    // Hidden, its Arc says it, folded too, and the bar goes to the Arc.
    expect(arcs(false, mark)).toEqual([
      "## Arcs",
      "arc: chief",
      `arc: ops ${mark}!`,
    ])
    expect(arcs(false, mark, "arcs")).toEqual([`## Arcs ops ${mark}!, folded`])
    expect(drawn(false, mark).jumps?.inbox?.key).toContain("ops")
    expect(drawn(false, mark).counts.waiting).toEqual({ count: 1, mark })
  }
})

test("Projects joins common sources across machines while preserving the original row and action keys", () => {
  const draw = (origin: boolean, folded = false) =>
    sidebarOf({
      lists: {
        p1: [
          listed("a", "asking", NOW),
          listed("p", "working", NOW, { pinned: 1 }),
          listed("later", "rest", NOW, { later: { at: NOW, someday: true } }),
        ],
        p9: [listed("b", "done", NOW), listed("c", "working", NOW)],
        p2: [listed("unrelated", "rest", NOW)],
      },
      now: NOW,
      projects: [
        { ...banda, source: "key" },
        { ...work, name: banda.name },
      ],
      elsewhere: [
        { name: "mac", projects: [{ ...onMac, name: "other", source: "key" }] },
      ],
      settings: {
        group: "project",
        projects: { origin, rollup: true, order: "name" },
        inbox: { open: true, working: true, order: "oldest" },
      },
      view: {
        tab: "inbox",
        sections: true,
        folded: new Set(folded ? ["source:key"] : []),
      },
    })
  const groups = (drawn: Drawn) =>
    drawn.items.flatMap((i) =>
      i.kind === "piece" && i.piece.kind === "group" ? [i.piece] : []
    )
  expect(groups(draw(false))).toHaveLength(3)
  const both = draw(true)
  expect(groups(both)).toHaveLength(2)
  expect(groups(both).find((g) => g.key === "source:key")).toMatchObject({
    project: banda,
    summary: { total: 3, asking: 1, done: 1, shared: true },
    working: 1,
  })
  expect(
    both.items.flatMap((i) =>
      i.kind === "card" && i.region === "source:key" ? [i.entry.row.host] : []
    )
  ).toEqual([undefined, "mac", "mac"])
  const shut = draw(true, true)
  expect(
    shut.items.some((i) => i.kind === "card" && i.region === "source:key")
  ).toBe(false)
  expect(shut.counts).toEqual(both.counts)
  expect(
    shut.items.some((i) => i.kind === "card" && i.entry.row.listed.id === "p")
  ).toBe(true)
})

test("pinned, sleeping and empty clones keep a stable heading and their own folder, archived clones stay out", () => {
  const source = "joined"
  const local = { ...banda, source, name: "Zulu" }
  const other = { ...work, source, name: "Beta" }
  const remote = { ...onMac, source, name: "Alpha" }
  const draw = (localTasks: Listed[], away?: number) =>
    sidebarOf({
      now: NOW,
      projects: [
        other,
        local,
        { ...project("p0", "Archived"), source, archived: true },
      ],
      elsewhere: [{ name: "laptop", projects: [remote], away }],
      lists: {
        p1: localTasks,
        p9: [listed("worker", "working", NOW)],
      },
      settings: {
        group: "project",
        inbox: { order: "oldest", working: true, open: true },
      },
      view: {
        tab: "inbox",
        sections: true,
        folded: new Set(["source:joined"]),
      },
    })
  const header = (drawn: Drawn) =>
    drawn.items.flatMap((i) =>
      i.kind === "piece" && i.piece.kind === "group" ? [i.piece] : []
    )
  for (const tasks of [
    [],
    [listed("p", "done", NOW)],
    [listed("p", "done", NOW, { pinned: 1 })],
    [listed("p", "rest", NOW, { later: { at: NOW, someday: true } })],
  ]) {
    const groups = header(draw(tasks))
    expect(groups).toHaveLength(1)
    expect(groups[0]).toMatchObject({
      key: "source:joined",
      folded: true,
      project: local,
      working: 1,
      summary: {
        shared: true,
        folders: [
          { project: local },
          { project: other },
          { project: remote, host: "laptop", first: { key: "laptop:worker" } },
        ],
      },
    })
  }
  const offline = draw([], 0)
  expect(header(offline)[0]).toMatchObject({
    working: 0,
    summary: { total: 1 },
  })
  expect(header(offline)[0]?.summary?.folders[2]?.offline).toBe(true)
  expect(offline.jumps?.working).toBeUndefined()
  expect(offline.counts.working.count).toBe(0)
  expect(offline.tabs.working.count).toBe(0)
  expect(offline.keys).toEqual(["p9:worker"])
  expect(draw([]).jumps?.working).toEqual({
    group: "source:joined",
    key: "laptop:worker",
  })
})

test("the last worker offline keeps its card in Inbox and Projects with no live count", () => {
  for (const group of ["none", "project"] as const) {
    const drawn = sidebarOf({
      now: NOW,
      projects: [],
      elsewhere: [{ name: "mac", projects: [onMac], away: 0 }],
      lists: { p9: [listed("busy", "working", NOW)] },
      settings: {
        group,
        inbox: { order: "oldest", working: true, open: true },
      },
      view: { tab: "inbox", sections: true },
    })
    expect(drawn.items.find((i) => i.kind === "card")).toMatchObject({
      key: "mac:busy",
      entry: { row: { listed: { away: true } } },
    })
    expect(drawn.counts.working.count).toBe(0)
    expect(drawn.tabs.working.count).toBe(0)
    if (group === "none") {
      const header = drawn.items.find((i) => i.key === "section:working")
      expect(header).toMatchObject({
        kind: "piece",
        piece: { label: "Working" },
      })
      expect(header).not.toHaveProperty("piece.count")
    }
  }
})
