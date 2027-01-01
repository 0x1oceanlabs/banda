import type { Listed, Lists } from "../pane"
import { createElement } from "react"
import { renderToString } from "react-dom/server"
import { expect, test } from "vitest"
import {
  ItemsContext,
  ItemsWholeContext,
  startedBy,
  titleElsewhere,
  useNoArcYet,
  useNothingDone,
} from "./use-item"

const task = (id: string, more: Partial<Listed> = {}): Listed => ({
  id,
  title: id,
  mark: "rest",
  changed: 1,
  pane: { kind: "agents.task", args: { thread: id } },
  ...more,
})
const lists = (all: Record<string, Listed[]>) => all as unknown as Lists

test("what a Thread's Agent started is found in every Project, but not what another App lists on one; none before the Thread itself is listed", () => {
  const all = {
    p1: [
      task("lead"),
      task("mine", { parent: "lead" }),
      task("another's", { parent: "other" }),
      task("its browser", { parent: "lead", on: "agent" }),
    ],
    p2: [task("elsewhere", { parent: "lead" })],
  }
  expect(
    startedBy(lists(all), "lead")?.map(({ project, listed }) => [
      project,
      listed.id,
    ])
  ).toEqual([
    ["p1", "mine"],
    ["p2", "elsewhere"],
  ])
  expect(startedBy(lists(all), "mine")).toEqual([])
  expect(startedBy(lists({ p2: all.p2 }), "lead")).toBeUndefined()
})

test("the title of another machine's Task is found by its ID, in whichever Project lists it; not of one of the machine that asks, nor of what another App lists on one, nor of one archived", () => {
  const all = lists({
    p1: [
      task("t1", { on: "agent", title: "its browser", host: "boxb" }),
      task("t3"),
      task("archived", { archived: true, host: "boxb" }),
    ],
    p2: [task("t1", { title: "The docs", host: "boxb", away: true })],
  })
  expect(titleElsewhere(all, "t1", undefined)).toBe("The docs")
  for (const none of ["t3", "archived", "gone"])
    expect(titleElsewhere(all, none, undefined)).toBeUndefined()
  // As a Pane of boxb reads it: its own Tasks are not elsewhere, and this
  // machine's are.
  expect(titleElsewhere(all, "t1", "boxb")).toBeUndefined()
  expect(titleElsewhere(all, "t3", "boxb")).toBe("t3")
})

test("no one knows whether the Person has an Arc until a Project is listed, as in a window that just started", () => {
  const Said = () => String(useNoArcYet())
  const said = (all: Lists) =>
    renderToString(
      createElement(
        ItemsContext,
        { value: { get: () => all, subscribe: () => () => undefined } },
        createElement(Said)
      )
    )
  expect(said({})).toBe("undefined")
  expect(said(lists({ p1: [] }))).toBe("true")
  expect(said(lists({ p1: [task("t1")] }))).toBe("true")
  expect(said(lists({ p1: [task("t1", { arc: {} })] }))).toBe("false")
  expect(renderToString(createElement(Said))).toBe("undefined")
})

test("whether nothing is done yet is said only once every list was read, as the next may have a finished Task", () => {
  const says = (
    whole: boolean,
    all: Record<string, Listed[]>,
    none = false
  ) => {
    let said: boolean | undefined
    const Reads = () => {
      said = useNothingDone(none)
      return null
    }
    const of = <T>(value: T) => ({
      get: () => value,
      subscribe: () => () => undefined,
    })
    renderToString(
      createElement(
        ItemsContext,
        { value: of(lists(all)) },
        createElement(
          ItemsWholeContext,
          { value: of(whole) },
          createElement(Reads)
        )
      )
    )
    return said
  }
  expect(says(false, { p1: [] })).toBeUndefined()
  expect(says(true, { p1: [] })).toBe(true)
  expect(says(true, { p1: [], p2: [task("a", { finished: true })] })).toBe(
    false
  )
  // With no Project here, another machine's are asked all the same.
  expect(says(false, {}, true)).toBe(true)
  expect(says(false, { p2: [task("a", { finished: true })] }, true)).toBe(false)
})
