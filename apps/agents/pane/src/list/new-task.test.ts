/** A new Task looked into from the Banda menu. */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { HarnessView } from "@banda/contract/harnesses"
import type { FindProps, MenuRow, WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import type { Group } from "../composer/where"
import { newRows, newTaskIn, OFFERS, type Picked } from "./new-task"

const id = (one: string) => one as ProjectId
const project = (name: string, source?: string) =>
  ({ id: name, name, folder: `/${name}`, source }) as unknown as ProjectSummary
const harness = (name: string) =>
  ({ id: name, name, enabled: true }) as unknown as HarnessView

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
const known = (groups: Group[], more = {}) => ({
  places: placesOf(groups),
  harnesses: [harness("claude"), harness("codex")],
  starts: "codex",
  ...more,
})
const both = [here, arc]
const picking = (more: Partial<Picked> = {}): Picked => ({
  project: id("banda"),
  ask: "",
  ...more,
})
const named = (rows: MenuRow[]) =>
  rows.map(({ title, aside }) => (aside ? `${title}: ${String(aside)}` : title))
/** What Enter on the first row of `rows` asks for. */
function started(rows: MenuRow[]) {
  const run = vi.fn()
  rows[0]!.run?.({ run } as unknown as WindowApi)
  return run.mock.calls[0]
}

test("it says where it starts and on which Agent, its machine's own unless one is picked, and starts once it is asked something", () => {
  expect(named(newRows(picking(), known(both)))).toEqual([
    "Project: banda",
    "Agent: codex",
    "Machine: mac",
  ])
  const ask = "Fix it"
  const asked = newRows(picking({ ask, harness: "claude" }), known(both))
  expect(asked[0]).toMatchObject({ title: "“Fix it”", verb: "Start" })
  expect(started(asked)).toEqual([
    "task.new",
    { project: "banda", ask, harness: "claude" },
  ])
  // None picked, or one that machine has not: it is that machine's to say.
  for (const harness of [undefined, "gone"])
    expect(started(newRows(picking({ ask, harness }), known(both)))).toEqual([
      "task.new",
      { project: "banda", ask },
    ])
})

test("a pick holds while its machine has not said its Agents, and nothing untrue is said of them", () => {
  const silent = known(both, { harnesses: undefined, starts: undefined })
  const rows = newRows(picking({ ask: "Fix it", harness: "claude" }), silent)
  expect(named(rows)).toContain("Agent")
  expect(started(rows)![1]).toMatchObject({ harness: "claude" })
  const none = known(both, { harnesses: [] })
  expect(named(newRows(picking(), none))).toContain("Agent: None is set up")
})

test("with one machine it asks for none; in no Project it says so", () => {
  const rows = newRows(picking({ project: id("m0") }), known([here]))
  expect(named(rows)).toEqual(["Project: No Project", "Agent: codex"])
})

test("a pick leads into it anew, on that Project's machine, with the words kept", () => {
  const picked = picking({ ask: "Fix it" })
  const projects = OFFERS.project(picked, known(both))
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
  expect(OFFERS.machine(picked, known(both))[1]!.inside?.on).toBe("banda-arc")
  const agents = OFFERS.agent(picked, known(both))
  expect(agents.map(({ title, chosen }) => [title, chosen])).toEqual([
    ["claude", false],
    ["codex", true],
  ])
})

test("a machine it cannot go to says why, and changes nothing", async () => {
  const away = known([here, { ...arc, away: true }])
  const row = OFFERS.machine(picking(), away)[1]!
  expect(row).toMatchObject({ title: "arc", aside: "away" })
  await expect(row.here?.()).rejects.toThrow("Not on arc: away")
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
