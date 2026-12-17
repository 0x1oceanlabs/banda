import type { ProjectId, ProjectSummary } from "@banda/contract"
import { DEFAULT_SIDEBAR } from "@banda/contract/sidebar"
import type { Listed, Lists } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { sidebarOf } from "./drawn"
import { gapAbove, inBlock, type Item } from "./flat"
import { blockKey, type Open, panesOf } from "./panes"
import { stillOf } from "./still"

const P = "p" as ProjectId
const project = { id: P, name: "site", trusted: true } as ProjectSummary
const task = { id: "t1", title: "Pick a colour" } as Listed
const lists: Lists = { [P]: [task] }
const task1 = { ...task, pane: { kind: "t", args: {} } } as Listed
const open = (id: string, shows: string | null = null): Open => ({
  id,
  project: P,
  pane: { kind: "k", args: {} },
  shows,
})

/** The Panes' section of `items`, as lines. */
const section = (items: readonly Item[]) =>
  items.flatMap((item) =>
    item.kind !== "piece"
      ? []
      : item.piece.kind === "head"
        ? [`# ${item.piece.label} · ${item.piece.count}`]
        : item.piece.kind === "section"
          ? [
              `## ${item.piece.label}${item.piece.count === undefined ? "" : ` · ${item.piece.count}`}${item.piece.folded ? ", folded" : ""}`,
            ]
          : item.piece.kind === "pane"
            ? [item.piece.pane.id]
            : []
  )

const input = {
  lists: {},
  now: 0,
  projects: [project],
  elsewhere: [],
  settings: DEFAULT_SIDEBAR,
  putOff: new Set<ProjectId>(),
}

test("each open Pane stands once: one that shows a listed Task is that Task's row, the rest are Panes' rows", () => {
  const rows = panesOf(
    [open("thread", "t1"), open("terminal"), open("unlisted", "gone")],
    lists,
    [project]
  )
  expect(rows.map((row) => row.id)).toEqual(["terminal", "unlisted"])
  expect(rows[0].summary).toBe(project)
  // A Project this machine does not hold has no Sign to draw.
  expect(panesOf([open("far")], lists, [])[0].summary).toBeUndefined()
})

test("the Panes that are no Task's close the Inbox, under a head with their count, and no other tab", () => {
  const drawn = (tab: "inbox" | "working", panes = true) =>
    section(
      sidebarOf({
        ...input,
        ...(panes ? { open: [open("one"), open("two")] } : {}),
        view: { tab },
      }).items
    )
  expect(drawn("inbox")).toEqual(["# Panes · 2", "one", "two"])
  expect(drawn("working")).toEqual([])
  // Where no Panes are given, as to the bar's small inbox, none are listed.
  expect(drawn("inbox", false)).toEqual([])
})

test("in sections the Panes that are no Task's stand after Working and before Later, under a head that folds them", () => {
  const items = (folded: string[] = []) =>
    sidebarOf({
      ...input,
      lists: {
        [P]: [
          { ...task1, mark: "working", changed: 0 },
          { ...task1, id: "t2", mark: "rest", changed: 0, later: { at: 0 } },
        ] as Listed[],
      },
      open: [open("one"), open("two")],
      view: { tab: "inbox", sections: true, folded: new Set(folded) },
    }).items
  const drawn = (folded?: string[]) => section(items(folded))
  expect(drawn()).toEqual([
    "## Working · 1",
    "## Panes · 2",
    "one",
    "two",
    "## Later · 1, folded",
  ])
  expect(drawn(["section:panes"])).toEqual([
    "## Working · 1",
    "## Panes · 2, folded",
    "## Later · 1, folded",
  ])
  // Under the pointer they keep their place among the sections.
  expect(section(stillOf(items(), items()))).toEqual(drawn())
})

test("in sections a Task in Later has its Group's Panes at its card, not among the Panes that are no Task's", () => {
  const sleeps = { ...task1, mark: "rest", changed: 0, later: { at: 0 } }
  const { items } = sidebarOf({
    ...input,
    lists: { [P]: [sleeps] as Listed[] },
    open: [{ ...open("term"), task: `${P}:t1` }, open("loose")],
    view: {
      tab: "inbox",
      sections: true,
      folded: new Set(["section:later"]),
    },
  })
  // Later's own head, of its day, follows its section's.
  expect(section(items).slice(0, 3)).toEqual([
    "## Panes · 1",
    "loose",
    "## Later · 1",
  ])
  const card = items.find((item) => item.kind === "card")
  expect(card?.kind === "card" && card.panes?.map((pane) => pane.id)).toEqual([
    "term",
  ])
})

test("under the pointer the Panes come and go at once, as no card runs from a click by them", () => {
  const items = (...ids: string[]) =>
    sidebarOf({
      ...input,
      lists: { [P]: [{ ...task, pane: { kind: "t", args: {} } } as Listed] },
      open: ids.map((id) => open(id)),
      view: { tab: "inbox" },
    }).items
  const still = stillOf(items("one"), items("two", "three"))
  expect(section(still).slice(-3)).toEqual(["# Panes · 2", "two", "three"])
})

test("a Group's Panes stand with its Task: rows under the card of the Task in focus, icons on any other's, and in Panes where the tab draws no card of it", () => {
  const other = { ...task, id: "t2", title: "Rework" } as Listed
  const drawn = (focus?: string, tab: "inbox" | "working" = "inbox") =>
    sidebarOf({
      ...input,
      lists: { [P]: [task, other] },
      open: [
        open("thread", "t1"),
        { ...open("diff"), task: "p:t1" },
        { ...open("shell"), task: "p:t2" },
        open("loose"),
      ],
      ...(focus ? { focus } : {}),
      view: { tab },
    }).items
  const lines = (items: readonly Item[]) =>
    items.flatMap((item) =>
      item.kind === "card"
        ? [
            `${item.entry.row.listed.id}${item.panes ? ` [${item.panes.map((pane) => pane.id).join()}]` : ""}`,
          ]
        : item.piece.kind === "pane"
          ? [`${item.piece.under ? "  under " : ""}${item.piece.pane.id}`]
          : item.piece.kind === "head" && item.piece.label === "Panes"
            ? [`# Panes · ${item.piece.count}`]
            : []
    )
  // No Task in focus: each card has its Group's Panes as icons.
  expect(lines(drawn())).toEqual([
    "t1 [diff]",
    "t2 [shell]",
    "# Panes · 1",
    "loose",
  ])
  // In focus, its Panes are rows under its card, stops of their own.
  expect(lines(drawn("p:t1"))).toEqual([
    "t1",
    "  under diff",
    "t2 [shell]",
    "# Panes · 1",
    "loose",
  ])
  // Under the pointer a card's icons follow, as they move no card.
  const still = stillOf(drawn("p:t1"), drawn())
  expect(lines(still).slice(0, 2)).toEqual(["t1 [diff]", "t2 [shell]"])
  // And a Task that comes into focus there keeps them as icons: no row
  // comes in under the pointer.
  const waits = stillOf(drawn(), drawn("p:t1"))
  expect(lines(waits).slice(0, 2)).toEqual(["t1 [diff]", "t2 [shell]"])
})

test("under the pointer a Pane that leaves its Task's card for Panes, or Panes for a card, stands once", () => {
  const drawn = (task: boolean) =>
    sidebarOf({
      ...input,
      lists: { [P]: [task1] },
      open: [
        open("thread", "t1"),
        { ...open("shell"), ...(task ? { task: "p:t1" } : {}) },
      ],
      focus: "p:t1",
      view: { tab: "inbox" },
    }).items
  const ids = (items: readonly Item[]) =>
    items.flatMap((item) =>
      item.kind === "card"
        ? [
            `card${item.panes ? ` [${item.panes.map((pane) => pane.id).join()}]` : ""}`,
          ]
        : item.piece.kind === "pane"
          ? [`${item.piece.under ? "under " : ""}${item.piece.pane.id}`]
          : []
    )
  // Out of the Group: in "Panes" alone.
  expect(ids(stillOf(drawn(true), drawn(false)))).toEqual(["card", "shell"])
  // Into the Group: on the card, as an icon, until the pointer leaves.
  expect(ids(stillOf(drawn(false), drawn(true)))).toEqual(["card [shell]"])
})

test("in sections the Task in focus and its Panes are one block: the Panes at once under its card, before its children at work, folded by its key; any other Task's card is no block (#3782)", () => {
  const at = (id: string, more: object = {}) =>
    ({ ...task1, id, mark: "working", changed: 0, began: 1, ...more }) as Listed
  const drawn = (focus?: string, folded: string[] = []) =>
    sidebarOf({
      ...input,
      lists: {
        [P]: [at("t1"), at("kid", { parent: "t1" }), at("t2", { began: 2 })],
      },
      open: [
        open("thread", "t1"),
        { ...open("diff"), task: "p:t1" },
        { ...open("shell"), task: "p:t1" },
      ],
      ...(focus ? { focus } : {}),
      view: { tab: "inbox", sections: true, folded: new Set(folded) },
    }).items
  // Each item, in brackets where it is of the block, and its gap above.
  const lines = (items: readonly Item[]) =>
    items.flatMap((item, i) => {
      // Inbox zero stands above, as nothing calls.
      if (item.kind === "piece" && item.piece.kind === "zero") return []
      const id =
        item.kind === "card"
          ? item.entry.row.listed.id
          : item.piece.kind === "pane"
            ? item.piece.pane.id
            : item.piece.kind
      return `${inBlock(item) ? `[${id}]` : id} ${gapAbove(items[i - 1], item)}`
    })
  expect(lines(drawn("p:t1"))).toEqual([
    "new-arc 0",
    "section 4",
    "[t1] 0",
    "[diff] 0",
    "[shell] 0",
    "kid 2",
    "t2 1",
  ])
  const opened = (items: readonly Item[]) =>
    items.flatMap((item) =>
      item.kind === "card" && item.open ? [item.open] : []
    )
  expect(opened(drawn("p:t1"))).toEqual([{ folded: false }])
  // Folded, they stand nowhere else either.
  const shut = drawn("p:t1", [blockKey("p:t1")])
  expect(lines(shut)).toEqual([
    "new-arc 0",
    "section 4",
    "[t1] 0",
    "kid 2",
    "t2 1",
  ])
  expect(opened(shut)).toEqual([{ folded: true }])
  // With no Pane beside its Agent there is nothing to fold.
  expect(lines(drawn("p:t2"))[4]).toBe("[t2] 2")
  expect(opened(drawn("p:t2"))).toEqual([{}])
  expect(drawn().some(inBlock)).toBe(false)
  // Under the pointer the block is whole wherever its card is drawn, and
  // goes with the focus, while the cards keep their order.
  expect(lines(stillOf(drawn("p:t2"), drawn("p:t1")))).toEqual(
    lines(drawn("p:t1"))
  )
  expect(lines(stillOf(drawn("p:t1"), drawn("p:t2")))).toEqual(
    lines(drawn("p:t2"))
  )
  // A Pane that comes meanwhile waits, as it would move the cards below,
  // and one that leaves the Group for the section "Panes" keeps its place.
  const row = (id: string) => (item: Item) =>
    item.kind === "piece" && item.piece.kind === "pane"
      ? item.piece.pane.id === id
      : false
  const whole = drawn("p:t1")
  const less = whole.filter((item) => !row("shell")(item))
  expect(stillOf(less, whole).some(row("shell"))).toBe(false)
  const loose = whole.map((item): Item =>
    row("shell")(item) && item.kind === "piece" && item.piece.kind === "pane"
      ? {
          ...item,
          region: "region:section:Panes",
          piece: { kind: "pane", key: item.piece.key, pane: item.piece.pane },
        }
      : item
  )
  expect(stillOf(whole, loose).findIndex(row("shell"))).toBe(
    whole.findIndex(row("shell"))
  )
  // So it is as its Task goes to another section, and its card waits.
  const ended = drawn("p:t1").map((item) =>
    inBlock(item) ? { ...item, region: "elsewhere" } : item
  )
  const waits = stillOf(drawn("p:t1"), ended)
  expect(lines(waits)).toEqual(lines(drawn("p:t1")))
  expect(new Set(waits.filter(inBlock).map((item) => item.region)).size).toBe(1)
})
