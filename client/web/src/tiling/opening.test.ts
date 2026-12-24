import { newId, type ProjectId } from "@banda/contract"
import type { Closed } from "@banda/contract/workspaces"
import type { PaneState } from "@banda/ui/pane"
import { describe, expect, test } from "vitest"
import { identityOf, leads } from "../registry"
import { TILING_ACTIONS, type Tiling } from "./actions"
import { keptOf, viewOf } from "./arrange"
import { besideIn, cardOf, closedIn as closedBy } from "./card"
import { NO_FACTS } from "./engine"
import { type Column, type Entry, focused, type Workspaces } from "./model"
import {
  apart,
  apartThere,
  openingFrom,
  openingHere,
  reopening,
} from "./opening"
import { hear, look, predict, unseen } from "./unheard"

/** As the card reads it, by the registry's identity. */
const closedIn = (state: Workspaces) => closedBy(state, identityOf)

const project = newId() as string as ProjectId

const entry = (id: string, kind: string, args = {}): Entry => ({
  id,
  project,
  pane: { kind, args } as PaneState,
})

const column = (id: string, entries: Entry[], group?: string): Column => ({
  id,
  entries,
  active: 0,
  ...(group !== undefined && { group }),
})

const kept = (group: string, kind: string, args = {}): Closed =>
  ({ group, project, kind, args }) as Closed

/** One workspace of `columns`, the focus in the column at `focus`. */
const workspaces = (
  columns: Column[],
  closed: Closed[],
  focus = 0
): Workspaces => ({
  list: [{ id: "w", columns, focus, closed }],
  current: 0,
})

const thread = (id: string) => entry(id, "agents.task", { thread: id })

test("what the Group in focus closed last comes back by one call, and another Group's does not", () => {
  const state = workspaces(
    [column("a", [thread("t")], "g"), column("b", [thread("u")], "h")],
    [kept("h", "browser.browser", { url: "https://banda.so" })]
  )
  expect(closedIn(state)).toBeUndefined()
  expect(reopening(state)).toBeUndefined()
  const there = { ...state, list: [{ ...state.list[0], focus: 1 }] }
  expect(closedIn(there)?.kind).toBe("browser.browser")
  expect(reopening(there)).toEqual({
    command: { method: "workspaces.reopen", params: { group: "h" } },
  })
  // And its key is its own only then: with none to bring back it goes
  // on to the Pane, as to a terminal's program.
  const key = TILING_ACTIONS.find(({ id }) => id === "pane.reopen")
  const drawing = (drawn: Workspaces) => ({ drawn: () => drawn }) as Tiling
  expect(key?.when?.(drawing(state))).toBe(false)
  expect(key?.when?.(drawing(there))).toBe(true)
})

test("a Pane in no Group has none to bring back", () => {
  const state = workspaces(
    [column("a", [entry("x", "browser.browser")])],
    [kept("g", "browser.browser")]
  )
  expect(closedIn(state)).toBeUndefined()
})

test("nothing comes back while a Pane that is the same one by its kind stands, whatever its other args", () => {
  // Changes is one Pane of a Project by its kind (`identity`), which the
  // engine does not know: it keeps the one closed by all its args.
  const closed = [kept("g", "git.diff", { file: "a.ts" })]
  const alone = workspaces([column("a", [thread("t")], "g")], closed)
  expect(closedIn(alone)?.kind).toBe("git.diff")
  const again = workspaces(
    [
      column("a", [thread("t")], "g"),
      column("b", [entry("d", "git.diff", { file: "b.ts" })]),
    ],
    closed
  )
  expect(closedIn(again)).toBeUndefined()
  expect(reopening(again)).toBeUndefined()
  // One in another Task's card is not in this one's sight (#5465).
  const anothers = workspaces(
    [
      column("a", [thread("t")], "g"),
      column("b", [thread("u")], "h"),
      column("c", [entry("d", "git.diff", { file: "a.ts" })], "h"),
    ],
    closed
  )
  expect(closedIn(anothers)?.kind).toBe("git.diff")
})

test("in the new window's card, + opens a Diff shown in another Task's Group again in this one; one in its own Group gets the focus (#3245)", () => {
  const placing = { flow: "row" as const, scratch: () => false }
  const diff = { kind: "git.diff", args: { scope: "changes" } } as PaneState
  const state = workspaces(
    [
      column("a", [thread("t")], "g"),
      column("b", [thread("u")], "h"),
      column("c", [entry("d", "git.diff", { scope: "changes" })], "h"),
    ],
    []
  )
  // The old window's road goes to the one there.
  const there = openingFrom(state, project, diff, placing, "t", "group")
  expect(there && "list" in there && focused(there)?.id).toBe("d")
  // The card's opens it again, beside this Agent.
  const here = openingHere(state, project, diff, placing, "t", "group")
  expect(here).toMatchObject({
    command: {
      method: "workspaces.open",
      params: { kind: "git.diff", again: true, from: "t" },
    },
  })
  // From the Task whose Group shows it, it is the one there.
  const own = openingHere(state, project, diff, placing, "u", "group")
  expect(own && "list" in own && focused(own)?.id).toBe("d")
})

test("in the card, the Diff this Task's Group has is the one, though another Task's stands first; a Pane in no Group opens as before (#3245)", () => {
  const placing = { flow: "row" as const, scratch: () => false }
  const diff = { kind: "git.diff", args: { scope: "changes" } } as PaneState
  const state = workspaces(
    [
      column("b", [thread("u")], "h"),
      column("c", [entry("d", "git.diff", { scope: "changes" })], "h"),
      column("a", [thread("t")], "g"),
      column("e", [entry("d2", "git.diff", { scope: "changes" })], "g"),
    ],
    []
  )
  const mine = openingHere(state, project, diff, placing, "t", "group")
  expect(mine && "list" in mine && focused(mine)?.id).toBe("d2")
  const loose = workspaces(
    [column("x", [entry("l", "browser.browser")]), ...state.list[0].columns],
    []
  )
  // As the old road: to the first one there is.
  const away = openingHere(loose, project, diff, placing, "l", "group")
  expect(away && "list" in away && focused(away)?.id).toBe("d")
})

test("what a tab of the panel opens stands in its own tile, and from the Thread beside it, so a click splits nothing (#2742, row 40)", () => {
  const placing = { flow: "row" as const, scratch: () => false }
  const file = { kind: "files.file", args: { path: "a.ts" } } as PaneState
  const state = workspaces(
    [
      column("a", [thread("t")], "g"),
      column("b", [entry("x", "files.files"), entry("z", "git.diff")], "g"),
    ],
    []
  )
  const place = (from: string, at?: "group" | "below") => {
    const step = openingHere(state, project, file, placing, from, at)
    const command = step && "command" in step ? step.command : undefined
    if (command?.method !== "workspaces.open") throw step
    return command.params.place
  }
  for (const at of [undefined, "group", "below"] as const) {
    expect(place("x", at)).toEqual({ to: "stack", column: "b", index: 1 })
    expect(place("t", at)).toBeUndefined()
  }
})

test("the lower tile's + opens under its last Pane, in this Task's Group, though another Task shows the same (#2742, row 40)", () => {
  const placing = { flow: "row" as const, scratch: () => false }
  const diff = { kind: "git.diff", args: { scope: "changes" } } as PaneState
  const state = workspaces(
    [
      column("a", [thread("t")], "g"),
      column("b", [entry("x", "files.files")], "g"),
      column("c", [entry("y", "files.file")], "g"),
      column("d", [thread("u")], "h"),
      column("e", [entry("d1", "git.diff", { scope: "changes" })], "h"),
    ],
    []
  )
  expect(
    openingHere(state, project, diff, placing, "y", "below")
  ).toMatchObject({
    command: {
      method: "workspaces.open",
      params: {
        kind: "git.diff",
        place: { to: "stack", column: "c", index: 1 },
      },
    },
  })
})

describe("Follow's file in sight beside the tree (#4635)", () => {
  const G = newId()
  const tree = entry(newId(), "files.files")
  const diff = entry(newId(), "git.diff")
  const task = entry(newId(), "agents.task", { thread: "t" })
  const file = (path: string, more = {}) =>
    entry(newId(), "files.file", { path, ...more })
  const agent = column(newId(), [task], G)
  const tile = (...entries: Entry[]) => column(newId(), entries, G)

  /** The card once Follow went to a.ts, asked thrice as the Frame does, by
   * the engine's own model: each tile's tabs, the front one starred, and
   * the Pane in focus. */
  const followed = (columns: Column[], focus = 0, sides = true) => {
    const start = workspaces(columns, [], focus)
    const list = [{ ...start.list[0], id: newId() }]
    const state = { ...start, list }
    let seen = hear(unseen(viewOf(state)), keptOf(state), 1)
    const wanted = { kind: "files.file", args: { path: "a.ts", line: 2 } }
    const asked = () => {
      const step = apart(seen.state, project, wanted, tree.id, sides)
      if (step)
        seen =
          "command" in step
            ? predict(seen, newId(), step, NO_FACTS).seen
            : look(seen, viewOf(step))
    }
    asked()
    asked()
    asked()
    expect(apart(seen.state, project, wanted, tree.id, sides)).toBeUndefined()
    const { workspace, ...shown } = besideIn(seen.state, leads)
    const card = cardOf(workspace, leads, false, shown)
    return {
      tiles: card?.tiles.map(({ panes, front }) =>
        panes.map(
          ({ pane: { kind, args } }, at) =>
            `${at === front ? "*" : ""}${[args.path ?? kind, args.line].join(" ").trim()}`
        )
      ),
      focus: focused(seen.state)?.pane.kind,
    }
  }

  test("the panel splits for it, and the focus stays", () => {
    expect(followed([agent, tile(tree)])).toEqual({
      tiles: [["*files.files"], ["*a.ts 2"]],
      focus: "agents.task",
    })
    expect(followed([agent, tile(tree)], 1).focus).toBe("files.files")
  })

  test("a tab of the tree's own tile that shows it goes below", () => {
    const own = tile(tree, diff, file("a.ts"))
    expect(followed([agent, own])).toEqual({
      tiles: [["*files.files", "git.diff"], ["*a.ts 2"]],
      focus: "agents.task",
    })
    expect(followed([agent, own, tile(entry(newId(), "x"))]).tiles).toEqual([
      ["*files.files", "git.diff"],
      ["x", "*a.ts 2"],
    ])
  })

  test("a file in the other tile takes its place, and its view stays as the Person set it; one in the tree's own tile is left be, and so is another Task's", () => {
    const wrapped = file("b.ts", { line: 9, wrap: true })
    expect(followed([agent, tile(tree, file("c.ts")), tile(wrapped)])).toEqual({
      tiles: [["*files.files", "c.ts"], ["*a.ts 2"]],
      focus: "agents.task",
    })
    const step = apart(
      workspaces([agent, tile(tree), tile(wrapped)], []),
      project,
      { kind: "files.file", args: { path: "a.ts", line: 2 } },
      tree.id,
      true
    )
    expect(step).toMatchObject({
      command: { params: { args: { path: "a.ts", line: 2, wrap: true } } },
    })
    const theirs = file("a.ts", { line: 2 })
    const H = newId()
    const columns = [
      agent,
      tile(tree),
      column(newId(), [entry(newId(), "agents.task", { thread: "u" })], H),
      column(newId(), [theirs], H),
    ]
    expect(followed(columns).tiles).toEqual([["*files.files"], ["*a.ts 2"]])
  })

  test("in the other tile, the upper too, it comes to the front, never over the Pane the Person is in", () => {
    const lower = tile(diff, file("a.ts"))
    expect(followed([agent, tile(tree), lower])).toEqual({
      tiles: [["*files.files"], ["git.diff", "*a.ts 2"]],
      focus: "agents.task",
    })
    expect(followed([agent, tile(tree), lower], 2)).toEqual({
      tiles: [["*files.files"], ["*git.diff", "a.ts 2"]],
      focus: "git.diff",
    })
    expect(followed([agent, tile(tree), tile(diff)]).tiles).toEqual([
      ["*files.files"],
      ["git.diff", "*a.ts 2"],
    ])
    expect(followed([agent, tile(diff), tile(tree)]).tiles).toEqual([
      ["git.diff", "*a.ts 2"],
      ["*files.files"],
    ])
  })

  test("the file it goes to is one tab, not two: from the tree's own tile it goes over to the other's files", () => {
    const own = tile(tree, file("a.ts"))
    expect(followed([agent, own, tile(file("b.ts"))]).tiles).toEqual([
      ["*files.files"],
      ["b.ts", "*a.ts 2"],
    ])
  })

  test("in no card, the file of the tree's own Group that shows the same takes the line, else the last one there goes on", () => {
    const [a, b] = [file("a.ts"), file("b.ts")]
    const theirs = column(newId(), [file("a.ts")], newId())
    const taken = (path: string, ...columns: Column[]) => {
      const command = apartThere(
        workspaces(columns, []),
        project,
        { kind: "files.file", args: { path, line: 2 } },
        tree.id
      )?.command
      return command?.method === "workspaces.update"
        ? command.params.pane
        : undefined
    }
    expect(taken("a.ts", theirs, tile(tree, a, b))).toBe(a.id)
    expect(taken("c.ts", tile(tree), tile(a, b), theirs)).toBe(b.id)
    expect(taken("a.ts", tile(tree), theirs)).toBeUndefined()
  })

  test("nothing opens while the tree is behind another tab, its panel hidden, or in no Task's card", () => {
    const behind = [["*git.diff", "files.files"]]
    expect(followed([agent, tile(diff, tree)]).tiles).toEqual(behind)
    const hides = { ...agent, whole: true as const }
    expect(followed([hides, tile(tree)]).tiles).toEqual([["*files.files"]])
    const alone = [column(newId(), [tree])]
    expect(followed(alone).tiles).toEqual([["*files.files"]])
    // In a narrow window the card draws one side.
    expect(followed([agent, tile(tree)], 0, false).tiles).toEqual([
      ["*files.files"],
    ])
    // A file already in the other tile goes on, seen or not.
    const lower = tile(file("b.ts"))
    expect(followed([agent, tile(diff, tree), lower]).tiles).toEqual([
      ["*git.diff", "files.files"],
      ["*a.ts 2"],
    ])
  })
})
