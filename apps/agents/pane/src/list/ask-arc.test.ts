/** The Person's words sent to an Arc from the Banda menu. */
import type { ProjectId } from "@banda/contract"
import { arcsIn, type Started } from "@banda/ui/hooks/use-item"
import type { WindowApi } from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { beforeEach, expect, test, vi } from "vitest"
import { lastFirst, wroteTo } from "../thread/wrote-to"
import { askArc } from "./ask-arc"
import { arcRow } from "./sources"

const told = vi.hoisted(() => ({
  toast: Object.assign(vi.fn(), { error: vi.fn() }),
}))
vi.mock("@banda/ui/components/sonner", () => told)
const drafted = vi.hoisted(() => vi.fn())
vi.mock("../thread/ask-about", () => ({ draftIn: drafted }))
beforeEach(() => vi.clearAllMocks())

const project = "p1" as ProjectId
const task = (id: string, more: Partial<Listed> = {}): Listed => ({
  id,
  title: id,
  mark: "rest",
  changed: 0,
  pane: { kind: "agents.task", args: {} },
  ...more,
})
const arc = (id: string, place: string, more: Partial<Listed> = {}) =>
  task(id, { arc: { place }, ...more })
const names = (arcs: readonly Started[]) => arcs.map(({ listed }) => listed.id)

test("the Person's own Arcs that take words now, in their order, the one last written to first", () => {
  const arcs = arcsIn({
    [project]: [
      arc("late", "b"),
      task("plain"),
      arc("early", "a"),
      arc("old", "0", { archived: true }),
      arc("far", "0", { away: true }),
      arc("theirs", "0", { arc: { place: "0", of: "m" as never } }),
      arc("read", "0", { manages: false }),
    ],
  })
  expect(names(arcs)).toEqual(["early", "late"])
  expect(names(lastFirst(arcs, {}))).toEqual(["early", "late"])
  const wrote = { early: true, late: true, plain: true } as const
  expect(names(lastFirst(arcs, wrote))).toEqual(["late", "early"])
})

test("the row names the Arc, and Tab any other; with no Arc or no words there is none", () => {
  const arcs = [arc("Banda ARC", "a"), arc("Home", "b")].map((listed) => ({
    project,
    listed,
  }))
  expect(arcRow([], "hi")).toBeUndefined()
  expect(arcRow(arcs, "")).toBeUndefined()
  const row = arcRow(arcs, "hi")
  // Never in the place of another that was picked.
  expect(row).toMatchObject({
    id: "agents.ask.arc.Banda ARC",
    byHand: true,
    title: "Ask Banda ARC",
    detail: "“hi”",
    verb: "Send",
    acts: [
      { title: "Ask Banda ARC", key: { code: "Enter" } },
      { title: "Ask Home" },
    ],
  })
})

test("it is sent once and said so; refused, the words wait in the Arc's message box", async () => {
  const commandAt = vi.fn(async () => ({}))
  const open = vi.fn()
  const window = {
    machines: () => [{ named: { name: "arc" } }],
    sessionOf: () => ({ commandAt }),
    open,
  } as unknown as WindowApi
  const to = { project, listed: arc("a1", "a") }
  await askArc(window, to, "hi")
  expect(commandAt).toHaveBeenCalledExactlyOnceWith(
    "agents.send",
    {
      thread: "a1",
      text: "hi",
      from: { machine: "arc", here: true },
      steer: true,
    },
    project,
    expect.any(String),
    { once: true }
  )
  expect(told.toast).toHaveBeenCalledExactlyOnceWith("Sent to a1")
  expect(wroteTo.read()).toEqual({ a1: true })
  expect(open).not.toHaveBeenCalled()

  commandAt.mockRejectedValueOnce(new Error("no"))
  await askArc(window, to, "again")
  expect(drafted).toHaveBeenCalledExactlyOnceWith(project, "a1", "again")
  expect(open).toHaveBeenCalledOnce()
  expect(told.toast.error).toHaveBeenCalledOnce()
})
