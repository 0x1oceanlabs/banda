/** A new Task looked into from the Banda menu. */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { HarnessView } from "@banda/contract/harnesses"
import type { FindProps, MenuRow, Source, WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import type { Group } from "../composer/where"
import { newRows, newTaskIn, type Picked } from "./new-task"

const id = (one: string) => one as ProjectId
const project = (name: string, source?: string) =>
  ({ id: name, name, folder: `/${name}`, source }) as unknown as ProjectSummary
const harness = (name: string, enabled = true) =>
  ({ id: name, name, enabled }) as unknown as HarnessView
const all = [harness("claude"), harness("codex"), harness("off", false)]

const here: Group = {
  away: false,
  machine: id("m0"),
  projects: [project("banda", "s1"), project("site")],
}
const arc: Group = {
  host: "arc",
  named: { name: "arc", icon: "server" },
  away: false,
  machine: id("m1"),
  projects: [project("banda-arc", "s1")],
}
const placesOf = (groups: Group[]) => ({
  groups,
  mine: groups[0],
  machine: id("m0"),
  projectOf: (one: ProjectId) => here.projects.find(({ id }) => id === one),
  nameOf: ({ named }: Group) =>
    named ?? ({ name: "mac", icon: "laptop" } as const),
})
const rowsOf = (more: Partial<Picked> = {}, groups = [here, arc]) =>
  newRows({ project: id("banda"), ask: "", ...more }, placesOf(groups), all)
const named = (rows: MenuRow[]) =>
  rows.map(({ title, aside }) => (aside ? `${title}: ${String(aside)}` : title))
/** The rows of the list row `title` leads to. */
function inList(rows: MenuRow[], title: string): MenuRow[] {
  const { Find } = rows.find((row) => row.title === title)!.inside as Source
  return listed(Find as never)
}
vi.mock("react", async (real) => ({
  ...(await real<typeof import("react")>()),
  useLayoutEffect: (run: () => void) => run(),
}))
function listed(Find: (props: FindProps) => null): MenuRow[] {
  let rows: readonly MenuRow[] = []
  Find({
    found: (said: readonly MenuRow[]) => void (rows = said),
  } as Partial<FindProps> as FindProps)
  return [...rows]
}

test("it says where it starts and on which Agent, and starts once it is asked something", () => {
  expect(named(rowsOf())).toEqual([
    "Project: banda",
    "Agent: claude",
    "Machine: mac",
  ])
  const run = vi.fn()
  const window = { run } as unknown as WindowApi
  const [start] = rowsOf({ ask: "Fix it", harness: "codex" })
  expect(start).toMatchObject({ title: "“Fix it”", verb: "Start" })
  start!.run?.(window)
  expect(run).toHaveBeenLastCalledWith("task.new", {
    project: "banda",
    ask: "Fix it",
    harness: "codex",
  })
  // One that is not on that machine leaves it to its first.
  const [other] = rowsOf({ ask: "Fix it", harness: "gone" })
  other!.run?.(window)
  expect(run).toHaveBeenLastCalledWith("task.new", {
    project: "banda",
    ask: "Fix it",
  })
})

test("with one machine it asks for none; in no Project it says so", () => {
  expect(named(rowsOf({ project: id("m0") }, [here]))).toEqual([
    "Project: No Project",
    "Agent: claude",
  ])
})

test("a pick leads into it anew, on that Project's machine, with the words kept", () => {
  const rows = rowsOf({ ask: "Fix it" })
  const projects = inList(rows, "Project")
  expect(projects.map(({ title, chosen }) => [title, chosen])).toEqual([
    ["No Project", false],
    ["banda", true],
    ["site", false],
  ])
  const site = projects[2]!.inside!
  expect([site.id, site.on, site.words?.()]).toEqual([
    "agents.new",
    "site",
    "Fix it",
  ])
  const machines = inList(rows, "Machine")
  expect(machines[1]!.inside?.on).toBe("banda-arc")
  expect(inList(rows, "Agent").map(({ title }) => title)).toEqual([
    "claude",
    "codex",
  ])
})

test("a machine it cannot go to says why, and changes nothing", async () => {
  const [, away] = inList(rowsOf({}, [here, { ...arc, away: true }]), "Machine")
  expect(away).toMatchObject({ title: "arc", aside: "away" })
  await expect(away!.here?.()).rejects.toThrow("Not on arc: away")
})

test("it keeps the words typed last", () => {
  const source = newTaskIn({ project: id("banda"), ask: "one" })
  const { props } = (
    source.Find as (props: FindProps) => {
      props: { typed: (words: string) => void }
    }
  )({} as FindProps)
  props.typed("two")
  expect(source.words?.()).toBe("two")
})
