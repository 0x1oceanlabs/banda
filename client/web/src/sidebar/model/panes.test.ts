import type { ProjectId, ProjectSummary } from "@banda/contract"
import { DEFAULT_SIDEBAR } from "@banda/contract/sidebar"
import type { Listed, Lists } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { sidebarOf } from "./drawn"
import type { Item } from "./flat"
import { type Open, panesOf } from "./panes"
import { stillOf } from "./still"

const P = "p" as ProjectId
const project = { id: P, name: "site", trusted: true } as ProjectSummary
const task = { id: "t1", title: "Pick a colour" } as Listed
const lists: Lists = { [P]: [task] }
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
