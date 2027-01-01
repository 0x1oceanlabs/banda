import type { ProjectId } from "@banda/contract"
import { expect, test } from "vitest"
import type { Workspaces } from "../tiling/model"
import { onEmptyNew, spareNews } from "./one-new"

const NEW = { thread: null, harness: "", title: "" }
const NONE: ReadonlySet<string> = new Set()

/** Workspaces of one Group each, by its Panes' args; the last in focus. */
function of(...groups: [string, object][][]): Workspaces {
  return {
    list: groups.map((panes, at) => ({
      id: `w${at}`,
      columns: panes.map(([id, args]) => ({
        id: `c-${id}`,
        group: `g${at}`,
        entries: [
          {
            id,
            project: "p1" as ProjectId,
            pane:
              "line" in args
                ? { kind: "terminal.terminal", args: {} }
                : { kind: "agents.task", args: { ...NEW, ...args } },
          },
        ],
        active: 0,
      })),
      focus: 0,
    })),
    current: groups.length - 1,
  } as unknown as Workspaces
}

test("of the empty News the one in focus stays, else the last, and those in windows of their own", () => {
  const two = of([["a", {}]], [["b", { arc: true, first: true }]])
  expect(spareNews(two, NONE)).toEqual(["a"])
  expect(spareNews({ ...two, current: 0 }, NONE)).toEqual(["b"])
  expect(spareNews(two, new Set(["a"]))).toEqual([])
  const started: [string, object][] = [["t", { thread: "t1" }]]
  expect(spareNews(of([["a", {}]], [["b", {}]], started), NONE)).toEqual(["a"])
  expect(spareNews(of([["a", {}]], started), NONE)).toEqual([])
})

test("a New with anything of its Person's in it is no empty one: words, a file, its place, account or model chosen, its folder, a first message on its way, a Pane beside it", () => {
  for (const held of [
    { draft: "d1" },
    { scratch: "p2" },
    { ask: "go" },
    { kept: true },
    { harness: "second" },
    { wanted: { name: "Second", harness: "fake" } },
    { copy: false },
  ]) {
    expect(spareNews(of([["a", held]], [["b", {}]]), NONE)).toEqual([])
    expect(onEmptyNew(of([["a", held]]))).toBe(false)
  }
  const beside: [string, object][] = [
    ["a", {}],
    ["t", { line: true }],
  ]
  expect(spareNews(of(beside, [["b", {}]]), NONE)).toEqual([])
  expect(onEmptyNew(of(beside))).toBe(false)
  expect(onEmptyNew(of([["a", {}]]))).toBe(true)
  // How it opened, what its frame keeps, and the command its folder would be
  // made by are none of its Person's.
  const own = { arc: true, first: true, details: false, scratchCommand: "c" }
  expect(onEmptyNew(of([["a", own]]))).toBe(true)
})
